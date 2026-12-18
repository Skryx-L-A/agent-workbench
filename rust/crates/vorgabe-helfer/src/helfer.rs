//! The order of the stages H1 to H12, with H10a to H10c, for one connection (contract 15.12.3 and 15.12.7). Exactly one code,
//! the one of the first stage that fails. H1 to H5 run before one byte of the request is read: the request is read only
//! through the closure `lesen`, and only after H5.

use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::antrag::{self, Antraege, Antrag};
use crate::code::Code;
use crate::ersetzen;
use crate::form::{self, Auftrag, Bestaetigung};
use crate::json;
use crate::konten::Konten;
use crate::sys::{Art, Dateien, Meta};

/// Folder of the company default (contract 15.12.4).
pub const ORDNER: &str = "/etc/werkbank/vorgabe";
/// Name of the company default in its folder.
pub const NAME: &str = "firmenvorgabe.json";
/// Name of the system user of the helper.
pub const HELFERNUTZER: &str = "werkbank-vorgabe";
/// Most bytes of a request (H6).
pub const GRENZE_ANFRAGE: usize = 1_048_576;
/// Most bytes of the valid file; a longer file is a load error (H4).
pub use regelebenen::vorgabe::GRENZE_DATEI;
/// uid of root, the owner of every parent folder.
pub use regelebenen::vorgabe::ROOT;
/// Write permission for group or others (H3).
pub use regelebenen::vorgabe::UNSICHER;

/// Where the file lies and who owns it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Orte {
    /// The folder of the helper.
    pub ordner: PathBuf,
    /// The name of the file in the folder.
    pub name: String,
    /// Every parent folder that must belong to root without `& 022`, from the nearest to `/`.
    pub eltern: Vec<PathBuf>,
    /// uid of `werkbank-vorgabe`, the owner of folder and file.
    pub helfer_uid: u32,
    /// uid of the account of the service, the one peer besides root that may loosen (H10a, G4). `None`: no peer counts as the
    /// service (fail closed).
    pub dienst_uid: Option<u32>,
}

/// Every parent of `pfad` up to `/`, the nearest first.
#[must_use]
pub fn eltern_von(pfad: &Path) -> Vec<PathBuf> {
    pfad.ancestors().skip(1).map(Path::to_path_buf).collect()
}

impl Orte {
    /// The fixed places of the delivered program with the uid of `werkbank-vorgabe`. The service has no account of its own: it
    /// runs under the account of the person (contract `dienst`, DI2; package, decision 4), so its uid is the uid of an admin, and
    /// nothing the helper measures at the peer tells it from another process of that admin. There is therefore no statement of an
    /// account of the service, and no peer counts as the service (`dienst_uid` `None`, fail closed); only root loosens.
    #[must_use]
    pub fn fest(helfer_uid: u32) -> Orte {
        Orte {
            ordner: PathBuf::from(ORDNER),
            name: NAME.to_owned(),
            eltern: eltern_von(Path::new(ORDNER)),
            helfer_uid,
            dienst_uid: None,
        }
    }
}

/// H10a: `true` if the peer with `uid` may loosen: root (uid 0) or the account of the service (`dienst`). The uid is the measured
/// one (`SO_PEERCRED`); nothing of the request counts.
#[must_use]
pub fn darf_lockern(uid: u32, dienst: Option<u32>) -> bool {
    uid == ROOT || dienst == Some(uid)
}

/// The measured peer of one connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Partner {
    /// uid from `SO_PEERCRED`, `None` if it cannot be determined.
    pub uid: Option<u32>,
    /// `true` if the peer runs in the unit of a run, or if that cannot be checked (fail closed).
    pub eingeschlossen: bool,
}

/// Why the request could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lesefehler {
    /// More than [`GRENZE_ANFRAGE`] bytes (H6).
    ZuGross,
    /// Not complete within the deadline (H7).
    Frist,
    /// The connection broke (counts as H8, the request has no form).
    Abbruch,
}

/// What a request without a code gave besides a replacement by `Ersetzen` (contract 15.12.7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mehr {
    /// `Beantragen` was taken: the id, the sha256 of the new bytes and the end of the deadline in ms. The file is unchanged.
    Beantragt {
        /// The id of the request.
        antrag: String,
        /// sha256 (hex, lower case) of the bytes the helper writes for the content of the request.
        neu: String,
        /// The end of the deadline in ms since 1970.
        bis_ms: u64,
    },
    /// `Bestaetigen` replaced the file with the content of the request `antrag`; `sha256` of [`Ergebnis`] names the new bytes.
    Bestaetigt {
        /// The id of the used request.
        antrag: String,
    },
    /// `Offene`: the entries of the open requests against the valid file ([`antrag::Antrag::eintrag`]).
    Offene(Vec<Value>),
}

/// The outcome of one request: a code, or the sha256 of the new bytes, or what [`Mehr`] names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ergebnis {
    /// The code of the first failed stage, `None` without one.
    pub code: Option<Code>,
    /// sha256 (hex, lower case) of the new bytes, only when the file was replaced (`Ersetzen`, `Bestaetigen`).
    pub sha256: Option<String>,
    /// Only for `Beantragen`, `Bestaetigen` and `Offene` without a code; `None` for `Ersetzen` and for every refusal.
    pub mehr: Option<Mehr>,
}

impl Ergebnis {
    /// The answer to the client, one JSON object and one line end: exactly `code` and `sha256` for a refusal, for
    /// `Ersetzen` and for `Bestaetigen`; with `antrag`, `bis_ms` and `neu` besides for a taken `Beantragen`; with `antraege`
    /// besides for `Offene`. A refusal has the same form for every kind of request, since H1 to H5 come before the request.
    #[must_use]
    pub fn antwort(&self) -> Vec<u8> {
        let code = self
            .code
            .map_or_else(|| "null".to_owned(), |c| format!("\"{}\"", c.text()));
        let sha = self
            .sha256
            .as_ref()
            .map_or_else(|| "null".to_owned(), |s| format!("\"{s}\""));
        let text = match &self.mehr {
            Some(Mehr::Beantragt {
                antrag,
                neu,
                bis_ms,
            }) => format!(
                "{{\"antrag\": \"{antrag}\", \"bis_ms\": {bis_ms}, \"code\": {code}, \"neu\": \"{neu}\", \"sha256\": {sha}}}\n"
            ),
            Some(Mehr::Offene(liste)) => format!(
                "{{\"antraege\": {}, \"code\": {code}, \"sha256\": {sha}}}\n",
                Value::Array(liste.clone())
            ),
            Some(Mehr::Bestaetigt { .. }) | None => {
                format!("{{\"code\": {code}, \"sha256\": {sha}}}\n")
            }
        };
        text.into_bytes()
    }

    /// The one line to the journal: no account, no uid, no content; the id of a request is none of these.
    #[must_use]
    pub fn zeile(&self) -> String {
        match (self.code, &self.mehr) {
            (Some(c), _) => format!("werkbank-vorgabe: abgelehnt: {}", c.text()),
            (None, None) => "werkbank-vorgabe: ersetzt".to_owned(),
            (None, Some(Mehr::Beantragt { antrag, .. })) => {
                format!("werkbank-vorgabe: beantragt: {antrag}")
            }
            (None, Some(Mehr::Bestaetigt { antrag })) => {
                format!("werkbank-vorgabe: bestaetigt und ersetzt: {antrag}")
            }
            (None, Some(Mehr::Offene(_))) => "werkbank-vorgabe: offene".to_owned(),
        }
    }
}

/// H3 for one entry, by the rule of the library (`regelebenen::vorgabe::sicher`).
fn sicher(m: &Meta, art: Art, eigner: u32) -> bool {
    regelebenen::vorgabe::sicher(&m.angabe(), art, eigner)
}

/// H3: every parent, the folder and the file, the last two at their open descriptors. Returns the open folder and the
/// open file.
///
/// # Errors
/// [`Code::DateiUnsicher`].
pub fn sicher_oeffnen<D: Dateien>(orte: &Orte, d: &D) -> Result<(OwnedFd, OwnedFd), Code> {
    for e in &orte.eltern {
        let m = d.lstat(e).map_err(|_| Code::DateiUnsicher)?;
        if !sicher(&m, Art::Ordner, ROOT) {
            return Err(Code::DateiUnsicher);
        }
    }
    let ordner = d
        .ordner_oeffnen(&orte.ordner)
        .map_err(|_| Code::DateiUnsicher)?;
    let m = d.fstat(ordner.as_fd()).map_err(|_| Code::DateiUnsicher)?;
    if !sicher(&m, Art::Ordner, orte.helfer_uid) {
        return Err(Code::DateiUnsicher);
    }
    let datei = d
        .oeffnen(ordner.as_fd(), &orte.name)
        .map_err(|_| Code::DateiUnsicher)?;
    let m = d.fstat(datei.as_fd()).map_err(|_| Code::DateiUnsicher)?;
    if !sicher(&m, Art::Datei, orte.helfer_uid) {
        return Err(Code::DateiUnsicher);
    }
    Ok((ordner, datei))
}

fn ersetzt(sha256: String, mehr: Option<Mehr>) -> Ergebnis {
    Ergebnis {
        code: None,
        sha256: Some(sha256),
        mehr,
    }
}

/// H11 and H12: replaces the file in the open folder with the bytes of `inhalt`; returns their sha256.
fn schreiben<D: Dateien>(
    d: &D,
    ordner: BorrowedFd<'_>,
    name: &str,
    alt: &[u8],
    inhalt: &Value,
) -> Result<String, Code> {
    let neu = json::bytes_der(inhalt);
    ersetzen::ersetzen(d, ordner, name, alt, &neu)?;
    Ok(formate::kette::sha256_hex(&neu))
}

/// H10c (contract 15.12.7): the open request that `b` confirms, if the peer `uid` may confirm it at `jetzt_ms` against the valid
/// file with the sha256 `basis` and the admins `admins`. A request that can never be confirmed any more is dropped; a request
/// that passes is taken out, so that it is used at most once, also when a later stage fails.
fn bestaetigung_pruefen<K: Konten>(
    antraege: &mut Antraege,
    b: &Bestaetigung,
    uid: u32,
    jetzt_ms: u64,
    basis: &str,
    admins: &[String],
    k: &K,
) -> Result<Antrag, Code> {
    let a = antraege
        .finden(&b.antrag)
        .cloned()
        .ok_or(Code::AntragUnbekannt)?;
    if jetzt_ms >= a.bis_ms {
        antraege.entfernen(&a.kennung);
        return Err(Code::AntragAbgelaufen);
    }
    if a.uid == uid {
        return Err(Code::EigeneBestaetigung);
    }
    if a.basis != b.basis || a.neu != b.neu {
        return Err(Code::AntragAnders);
    }
    antraege.entfernen(&a.kennung);
    if a.basis != basis {
        return Err(Code::AntragVeraltet);
    }
    if !admins.iter().any(|n| k.uid(n) == Some(a.uid)) {
        return Err(Code::AntragstellerNichtAdmin);
    }
    Ok(a)
}

#[allow(clippy::too_many_lines)]
fn ablauf<D, K, L, U>(
    orte: &Orte,
    d: &D,
    k: &K,
    partner: Partner,
    antraege: &mut Antraege,
    uhr: U,
    lesen: L,
) -> Result<Ergebnis, Code>
where
    D: Dateien,
    K: Konten,
    L: FnOnce() -> Result<Vec<u8>, Lesefehler>,
    U: Fn() -> u64,
{
    // H1
    let uid = partner.uid.ok_or(Code::PartnerUnbekannt)?;
    let konto = k.konto(uid).ok_or(Code::PartnerUnbekannt)?;
    // H2
    if partner.eingeschlossen {
        return Err(Code::PartnerEingeschlossen);
    }
    // H3
    let (ordner, datei) = sicher_oeffnen(orte, d)?;
    // H4
    let alt = d
        .lesen(datei.as_fd(), GRENZE_DATEI + 1)
        .map_err(|_| Code::Ladefehler)?;
    drop(datei);
    let geladen = regelebenen::vorgabe::laden(&alt).map_err(|_| Code::Ladefehler)?;
    // H5, against the valid file
    if !geladen.admins.iter().any(|a| k.uid(a) == Some(uid)) {
        return Err(Code::PartnerNichtAdmin);
    }
    // H6 to H8: only now the first byte of the request
    let roh = lesen().map_err(|f| match f {
        Lesefehler::ZuGross => Code::AnfrageZuGross,
        Lesefehler::Frist => Code::AnfrageFrist,
        Lesefehler::Abbruch => Code::AnfrageUngueltig,
    })?;
    if roh.len() > GRENZE_ANFRAGE {
        return Err(Code::AnfrageZuGross);
    }
    let auftrag = json::streng_lesen(&roh)
        .and_then(form::auftrag)
        .ok_or(Code::AnfrageUngueltig)?;
    let basis = formate::kette::sha256_hex(&alt);
    match auftrag {
        Auftrag::Ersetzen(a) => {
            // H9
            if a.basis != basis {
                return Err(Code::Veraltet);
            }
            // H10: `admins` stays, only `leseklassen` and `werte` change, every value of `werte` after the catalogue
            form::aenderung_pruefen(&geladen.inhalt, &a.inhalt)?;
            // H10a: a loosening only from root or the service; any other admin only narrows or makes a request (G4)
            if form::lockert(&geladen.inhalt, &a.inhalt) && !darf_lockern(uid, orte.dienst_uid) {
                return Err(Code::LockerungNichtBefugt);
            }
            // H11 and H12
            schreiben(d, ordner.as_fd(), &orte.name, &alt, &a.inhalt).map(|sha| ersetzt(sha, None))
        }
        Auftrag::Beantragen(a) => {
            // H9 and H10 as for `Ersetzen`
            if a.basis != basis {
                return Err(Code::Veraltet);
            }
            form::aenderung_pruefen(&geladen.inhalt, &a.inhalt)?;
            // H10b: only a loosening needs a request; nothing is written
            if !form::lockert(&geladen.inhalt, &a.inhalt) {
                return Err(Code::AntragOhneLockerung);
            }
            let neu = formate::kette::sha256_hex(&json::bytes_der(&a.inhalt));
            let n = antraege.stellen(uid, &konto, a, neu, uhr())?;
            Ok(Ergebnis {
                code: None,
                sha256: None,
                mehr: Some(Mehr::Beantragt {
                    antrag: n.kennung,
                    neu: n.neu,
                    bis_ms: n.bis_ms,
                }),
            })
        }
        Auftrag::Bestaetigen(b) => {
            // H10c: two different admins of the valid file, the request named exactly, in its deadline, once
            let a = bestaetigung_pruefen(antraege, &b, uid, uhr(), &basis, &geladen.admins, k)?;
            // H10 again: the request was made against the same bytes; H10a does not apply, two admins decided
            form::aenderung_pruefen(&geladen.inhalt, &a.inhalt)?;
            // H11 and H12
            let sha = schreiben(d, ordner.as_fd(), &orte.name, &alt, &a.inhalt)?;
            Ok(ersetzt(sha, Some(Mehr::Bestaetigt { antrag: a.kennung })))
        }
        Auftrag::Offene => Ok(Ergebnis {
            code: None,
            sha256: None,
            mehr: Some(Mehr::Offene(antraege.offene(&basis, uhr()))),
        }),
    }
}

/// One request from the measured `partner` with the open requests `antraege` and the clock `uhr` (ms since 1970; the program
/// passes [`antrag::jetzt_ms`], a test its own time). `lesen` reads the request; it is called only after H5, at most once.
pub fn bearbeiten_mit<D, K, L, U>(
    orte: &Orte,
    d: &D,
    k: &K,
    partner: Partner,
    antraege: &mut Antraege,
    uhr: U,
    lesen: L,
) -> Ergebnis
where
    D: Dateien,
    K: Konten,
    L: FnOnce() -> Result<Vec<u8>, Lesefehler>,
    U: Fn() -> u64,
{
    ablauf(orte, d, k, partner, antraege, uhr, lesen).unwrap_or_else(|c| Ergebnis {
        code: Some(c),
        sha256: None,
        mehr: None,
    })
}

/// One request from the measured `partner` without open requests, with the system clock: [`bearbeiten_mit`] with a store that
/// ends with the call. A request made here is lost after the answer.
pub fn bearbeiten<D, K, L>(orte: &Orte, d: &D, k: &K, partner: Partner, lesen: L) -> Ergebnis
where
    D: Dateien,
    K: Konten,
    L: FnOnce() -> Result<Vec<u8>, Lesefehler>,
{
    bearbeiten_mit(
        orte,
        d,
        k,
        partner,
        &mut Antraege::neu(0),
        antrag::jetzt_ms,
        lesen,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feste_orte_mit_allen_eltern() {
        let o = Orte::fest(990);
        assert_eq!(o.ordner, PathBuf::from("/etc/werkbank/vorgabe"));
        assert_eq!(o.name, "firmenvorgabe.json");
        assert_eq!(
            o.eltern,
            vec![
                PathBuf::from("/etc/werkbank"),
                PathBuf::from("/etc"),
                PathBuf::from("/")
            ]
        );
        assert_eq!(o.helfer_uid, 990);
        assert_eq!(o.dienst_uid, None, "no peer counts as the service");
        assert_eq!(
            (GRENZE_ANFRAGE, GRENZE_DATEI, UNSICHER, ROOT),
            (1_048_576, 1_048_576, 0o022, 0)
        );
        assert_eq!(HELFERNUTZER, "werkbank-vorgabe");
    }

    #[test]
    fn nur_root_und_der_dienst_lockern() {
        assert!(darf_lockern(0, None));
        assert!(darf_lockern(0, Some(1005)));
        assert!(darf_lockern(1005, Some(1005)));
        assert!(!darf_lockern(1001, None), "no statement: fail closed");
        assert!(!darf_lockern(1001, Some(1005)));
        assert!(!darf_lockern(1005, None));
    }

    #[test]
    fn antwort_und_zeile() {
        let ok = Ergebnis {
            code: None,
            sha256: Some("ab".into()),
            mehr: None,
        };
        assert_eq!(ok.antwort(), b"{\"code\": null, \"sha256\": \"ab\"}\n");
        assert_eq!(ok.zeile(), "werkbank-vorgabe: ersetzt");
        let nein = Ergebnis {
            code: Some(Code::PartnerNichtAdmin),
            sha256: None,
            mehr: None,
        };
        assert_eq!(
            nein.antwort(),
            b"{\"code\": \"firmenvorgabe.partner_nicht_admin\", \"sha256\": null}\n"
        );
        assert_eq!(
            nein.zeile(),
            "werkbank-vorgabe: abgelehnt: firmenvorgabe.partner_nicht_admin"
        );
    }

    #[test]
    fn sicher_verlangt_art_eigner_und_modus() {
        let m = |art, uid, modus| Meta {
            art,
            uid,
            modus,
            ino: 1,
        };
        assert!(sicher(&m(Art::Datei, 5, 0o644), Art::Datei, 5));
        assert!(sicher(&m(Art::Datei, 5, 0o755), Art::Datei, 5));
        assert!(!sicher(&m(Art::Datei, 5, 0o664), Art::Datei, 5), "group");
        assert!(!sicher(&m(Art::Datei, 5, 0o646), Art::Datei, 5), "others");
        assert!(!sicher(&m(Art::Datei, 6, 0o644), Art::Datei, 5), "owner");
        assert!(!sicher(&m(Art::Verweis, 5, 0o644), Art::Datei, 5), "link");
        assert!(!sicher(&m(Art::Ordner, 5, 0o755), Art::Datei, 5), "kind");
    }
}
