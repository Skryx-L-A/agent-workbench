//! The kinds of line of the point (contract 6, section 7). A line here carries its fields without
//! `fassung`, `vorher` and `zeit`; the shell adds them through [`verketten`] when it writes the lines of one event.

use formate::kette::{Fehler, kanonisch, sha256_hex, zeit_text};
use serde_json::{Value, json};

use crate::start::Sicht;
use crate::{Aufrufer, Code};

/// The end of a request in a line `mcp.schreibaufruf`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ende {
    /// Redeemed by the hub after a release.
    Eingeloest,
    /// Refused by a human.
    Abgelehnt,
    /// The deadline passed.
    Abgelaufen,
    /// The option "release per write call" is off for the server.
    OhneFreigabe,
}

impl Ende {
    /// The text of the field `ergebnis`.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Self::Eingeloest => "eingeloest",
            Self::Abgelehnt => "abgelehnt",
            Self::Abgelaufen => "abgelaufen",
            Self::OhneFreigabe => "ohne_freigabe",
        }
    }
}

/// The fields of a line `mcp.schreibaufruf` (section 7.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schreibaufruf {
    /// Request identifier.
    pub anfrage: String,
    /// `digest` of the call.
    pub digest: String,
    /// Pseudonym of the deciding human, or `None`.
    pub entscheidend: Option<String>,
    /// End of the request.
    pub ergebnis: Ende,
    /// Pseudonym of the person of the run.
    pub person: String,
    /// Server key.
    pub server: String,
    /// Session identifier, `None` for a request of `brain_mensch` outside of every session (version 2, section 4).
    pub sitzung: Option<String>,
    /// Tool name.
    pub werkzeug: String,
    /// Time of the request in milliseconds.
    pub zeit_anfrage_ms: i64,
    /// Time of the decision in milliseconds, or `None`.
    pub zeit_entscheidung_ms: Option<i64>,
}

/// The fields of a line `protokoll.einsicht` (version 2, section 7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Einsichtzeile {
    /// The request, `None` for a look without one (rule `rolle`).
    pub antrag: Option<String>,
    /// `erlaubt`, `abgeholt`, `abgelaufen` or `verfallen`.
    pub ergebnis: &'static str,
    /// The month `JJJJ-MM`.
    pub monat: String,
    /// Pseudonym of the person who looks.
    pub person: String,
    /// The source.
    pub quelle: String,
    /// The purpose, a key of the list, or `None`.
    pub zweck: Option<String>,
    /// Pseudonym of the second person, or `None`.
    pub zweiter: Option<String>,
}

/// One line of the point, without `fassung`, `vorher` and `zeit`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Protokollzeile {
    /// `mcp.schreibaufruf`: one line per request at its end.
    Schreibaufruf(Schreibaufruf),
    /// `sitzung.gestartet`.
    SitzungGestartet(Sicht),
    /// `sitzung.abgelehnt` with the code.
    SitzungAbgelehnt(Code, Sicht),
    /// `vorgang.abgelehnt`: the request identifier of the input (when it holds the form), the caller, the code
    /// and the name of the operation.
    VorgangAbgelehnt {
        /// Request identifier of the input, or `None`.
        anfrage: Option<String>,
        /// Kind of the caller.
        aufrufer: Aufrufer,
        /// Code of the refusal.
        grund: Code,
        /// Name of the operation.
        vorgang: &'static str,
    },
    /// `protokoll.einsicht`: a look into a month of a source (version 2, sections 4.6 and 7). Never the account of the person,
    /// only her pseudonym.
    Einsicht(Einsichtzeile),
    /// `entwurf.abgenommen`: a human accepted a result (section 17).
    EntwurfAbgenommen {
        /// Pseudonym of the human, from the proof.
        handelnd: String,
        /// sha256 of the result.
        inhalt: String,
    },
    /// `hersteller.zugang`: an access of the maker was granted, ended or ran out (version 2, sections 4.1 and 7).
    HerstellerZugang {
        /// The end of the access in milliseconds, `None` without a deadline.
        bis_ms: Option<i64>,
        /// `gewaehrt`, `beendet` or `abgelaufen`.
        ergebnis: &'static str,
        /// `befristet` or `dauerhaft`.
        fall: &'static str,
        /// Pseudonym of the person who granted or ended it; `None` exactly for `abgelaufen`.
        person: Option<String>,
        /// The access `hz-<laden_ms>-<n>`.
        zugang: String,
    },
    /// `hersteller.zugriff`: one allowed request of the program of the maker (version 2, section 4.1).
    HerstellerZugriff {
        /// The access `hz-<laden_ms>-<n>`.
        zugang: String,
    },
    /// `pflicht.aenderung`: a request to loosen a duty, or its end without a second admin (version 2, section 4.5).
    PflichtAenderung {
        /// The request `an-<laden_ms>-<n>`.
        antrag: String,
        /// `antrag` or `abgelaufen`.
        ergebnis: &'static str,
        /// Pseudonym of the requester.
        person: String,
        /// Name of the duty.
        pflicht: String,
        /// The value asked for.
        wert: bool,
        /// Pseudonym of the second person, or `None`.
        zweiter: Option<String>,
    },
    /// `regel.geaendert`: an effective change of a duty in the rule file of the level `firma` (version 2, section 4.5;
    /// contract 5, section 6.6). Both hashes are sha256 over RFC 8785 of the whole file before and after.
    RegelGeaendert {
        /// sha256 of the file before.
        alt: String,
        /// The request of a loosening, `None` for a tightening by one admin.
        antrag: Option<String>,
        /// Pseudonym of the acting admin (the requester of a loosening).
        handelnd: String,
        /// sha256 of the file after.
        neu: String,
        /// Name of the duty.
        pflicht: String,
        /// Pseudonym of the second admin, `None` without a request.
        zweiter: Option<String>,
    },
}

/// The fields of a start line.
fn sitzung_zeile(aktionsname: &str, ergebnis: &str, grund: Option<&str>, s: &Sicht) -> Value {
    json!({
        "aktionsname": aktionsname,
        "ergebnis": ergebnis,
        "grund": grund,
        "harness": s.harness,
        "kunde": s.kunde,
        "route": s.route,
        "sitzung": s.sitzung,
    })
}

impl Protokollzeile {
    /// The value of the field `aktionsname`.
    #[must_use]
    pub fn aktionsname(&self) -> &'static str {
        match self {
            Self::Schreibaufruf(_) => "mcp.schreibaufruf",
            Self::SitzungGestartet(_) => "sitzung.gestartet",
            Self::SitzungAbgelehnt(..) => "sitzung.abgelehnt",
            Self::VorgangAbgelehnt { .. } => "vorgang.abgelehnt",
            Self::EntwurfAbgenommen { .. } => "entwurf.abgenommen",
            Self::Einsicht(_) => "protokoll.einsicht",
            Self::HerstellerZugang { .. } => "hersteller.zugang",
            Self::HerstellerZugriff { .. } => "hersteller.zugriff",
            Self::PflichtAenderung { .. } => "pflicht.aenderung",
            Self::RegelGeaendert { .. } => "regel.geaendert",
        }
    }

    /// The fields of the line without `fassung`, `vorher` and `zeit`.
    ///
    /// # Errors
    /// `zeit_ungueltig` when a time of the line lies outside of 1970 up to 9999.
    #[allow(
        clippy::too_many_lines,
        reason = "one arm per kind of line, each a plain JSON object"
    )]
    pub fn felder(&self) -> Result<Value, Fehler> {
        Ok(match self {
            Self::Schreibaufruf(s) => json!({
                "aktionsname": self.aktionsname(),
                "anfrage": s.anfrage,
                "digest": s.digest,
                "entscheidend": s.entscheidend,
                "ergebnis": s.ergebnis.text(),
                "person": s.person,
                "server": s.server,
                "sitzung": s.sitzung,
                "werkzeug": s.werkzeug,
                "zeit_anfrage": zeit_text(s.zeit_anfrage_ms)?,
                "zeit_entscheidung": s.zeit_entscheidung_ms.map(zeit_text).transpose()?,
            }),
            Self::SitzungGestartet(sicht) => {
                sitzung_zeile(self.aktionsname(), "gestartet", None, sicht)
            }
            Self::SitzungAbgelehnt(code, sicht) => {
                sitzung_zeile(self.aktionsname(), "abgelehnt", Some(code.code()), sicht)
            }
            Self::VorgangAbgelehnt {
                anfrage,
                aufrufer,
                grund,
                vorgang,
            } => json!({
                "aktionsname": self.aktionsname(),
                "anfrage": anfrage,
                "aufrufer": aufrufer.text(),
                "ergebnis": "abgelehnt",
                "grund": grund.code(),
                "vorgang": vorgang,
            }),
            Self::Einsicht(e) => json!({
                "aktionsname": self.aktionsname(),
                "antrag": e.antrag,
                "ergebnis": e.ergebnis,
                "monat": e.monat,
                "person": e.person,
                "quelle": e.quelle,
                "zweck": e.zweck,
                "zweiter": e.zweiter,
            }),
            Self::EntwurfAbgenommen { handelnd, inhalt } => json!({
                "aktionsname": self.aktionsname(),
                "ergebnis": "abgenommen",
                "handelnd": handelnd,
                "inhalt": inhalt,
            }),
            Self::HerstellerZugang {
                bis_ms,
                ergebnis,
                fall,
                person,
                zugang,
            } => json!({
                "aktionsname": self.aktionsname(),
                "bis": bis_ms.map(zeit_text).transpose()?,
                "ergebnis": ergebnis,
                "fall": fall,
                "person": person,
                "zugang": zugang,
            }),
            Self::HerstellerZugriff { zugang } => json!({
                "aktionsname": self.aktionsname(),
                "ergebnis": "erlaubt",
                "zugang": zugang,
            }),
            Self::PflichtAenderung {
                antrag,
                ergebnis,
                person,
                pflicht,
                wert,
                zweiter,
            } => json!({
                "aktionsname": self.aktionsname(),
                "antrag": antrag,
                "ergebnis": ergebnis,
                "person": person,
                "pflicht": pflicht,
                "wert": wert,
                "zweiter": zweiter,
            }),
            Self::RegelGeaendert {
                alt,
                antrag,
                handelnd,
                neu,
                pflicht,
                zweiter,
            } => json!({
                "aktionsname": self.aktionsname(),
                "alt": alt,
                "antrag": antrag,
                "code": null,
                "ebene": "firma",
                "ergebnis": "geaendert",
                "handelnd": handelnd,
                "neu": neu,
                "pflicht": pflicht,
                "ziel": null,
                "zweiter": zweiter,
            }),
        })
    }

    /// The bytes of the line (RFC 8785, without the line feed) with `fassung` 2, `vorher` and `zeit`.
    ///
    /// # Errors
    /// `zeit_ungueltig` when a time lies outside of 1970 up to 9999.
    pub fn text(&self, vorher: &str, zeit_ms: i64) -> Result<String, Fehler> {
        let mut wert = self.felder()?;
        if let Value::Object(felder) = &mut wert {
            felder.insert("fassung".to_owned(), json!(2));
            felder.insert("vorher".to_owned(), json!(vorher));
            felder.insert("zeit".to_owned(), json!(zeit_text(zeit_ms)?));
        }
        kanonisch(&wert)
    }
}

/// The lines of one event as one sequence of texts: the first line follows `vorher`, every further line the
/// sha256 of the line before it. The shell writes them in one write call; the sha256 of the last text is the
/// `vorher` of the next event.
///
/// # Errors
/// `zeit_ungueltig` when a time lies outside of 1970 up to 9999.
pub fn verketten(
    zeilen: &[Protokollzeile],
    vorher: &str,
    zeit_ms: i64,
) -> Result<Vec<String>, Fehler> {
    let mut letzte = vorher.to_owned();
    let mut texte = Vec::with_capacity(zeilen.len());
    for zeile in zeilen {
        let text = zeile.text(&letzte, zeit_ms)?;
        letzte = sha256_hex(text.as_bytes());
        texte.push(text);
    }
    Ok(texte)
}
