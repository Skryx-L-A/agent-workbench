//! Settings by levels in a run (contract, "L4 und L10 im Dienst", DI-E1 and DI-E2 of the Nachtrag 27.11.2026; contract `regelebenen`,
//! section 15). The rules are those of the crate `regelebenen`; this module holds what the service owns: the state of one run, the
//! mapping of accounts to pseudonyms, the stages 0 to 4 of the writing way with the stage 2a of a loosening (G4, 15.12.7), the reload
//! after a write (DI-E2 point 3) and the account in `Einstellungen` for an admin (15.13).
//!
//! SECURITY: who is admin comes only from `stand.admins`, which the service builds from the list of accounts of the Firmenvorgabe through
//! the system and the decision point; an account without a pseudonym is no admin (fail closed). A viewer without a pseudonym changes
//! nothing. No account reaches `setzen`, `sicht`, a line or a message to a viewer who is no admin. The service never writes the
//! Firmenvorgabe: it hands the whole new content to the writing helper and takes it as its state only after an answer without a code,
//! then from the file read again with the check of the start. It never hands a changed list `admins` to the helper (G3). A loosening
//! of a value of `werte` from the view needs a second admin; until the confirmation exists the service refuses it (G4).

use regelebenen::identitaet::{self, Identitaetsfehler};
use regelebenen::katalog::LESEKLASSEN;
use regelebenen::vorgabe::{self, Firmenvorgabe, Vorgabefehler};
use regelebenen::{Pruefung, Stand, Werte, Zeile};
use serde_json::{Map, Value, json};

/// Locked after an unknown outcome (stage 0a, DI-E2 point 4).
pub(crate) const ZUSTAND_UNKLAR: &str = "firmenvorgabe.zustand_unklar";
/// Stage 3: `connect` to the helper failed, nothing was sent.
pub(crate) const HELFER_NICHT_ERREICHBAR: &str = "firmenvorgabe.helfer_nicht_erreichbar";
/// Stage 1 (and a viewer without a pseudonym).
pub(crate) const NICHT_BEFUGT: &str = "ebenen.nicht_befugt";
/// Stage 2a (G4, `regelebenen` 15.12.7): a loosening from the view while the Firmenvorgabe names only one admin; the IT loosens with
/// system rights.
pub(crate) const LOCKERUNG_EIN_ADMIN: &str = "ebenen.lockerung_ein_admin";
/// Stage 2a: a loosening with a second admin; the confirmation by the second admin is not built yet, so the service refuses.
pub(crate) const LOCKERUNG_OHNE_BESTAETIGUNG: &str = "ebenen.lockerung_ohne_bestaetigung";

/// The fields of `EinstellungSetzen` besides `art` (15.9): exactly these four.
pub(crate) const FELDER: [&str; 4] = ["schluessel", "wert", "bereich", "ebene"];

/// What the start found in `lauf.firmenvorgabe` (DI-E2 point 5): the sha256 of the loaded bytes or the code of the check.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Vorgabestand {
    /// The loaded file; [`Firmenvorgabe::fehlt`] when the check failed.
    pub(crate) geladen: Firmenvorgabe,
    /// The code of the check, `None` when loaded.
    pub(crate) code: Option<&'static str>,
    /// Locked after `firmenvorgabe.zustand_unklar` until the end of the service (DI-E2 point 4).
    pub(crate) gesperrt: bool,
}

/// The settings of one run of the service.
#[derive(Debug, Clone, Default)]
pub(crate) struct Ebenen {
    /// `None` without `lauf.firmenvorgabe`: then there is no Firmenvorgabe and no admin.
    pub(crate) vorgabe: Option<Vorgabestand>,
    /// The state that `setzen` and `sicht` see (15.3); the values live in the process only (`regelebenen` OPEN 1).
    pub(crate) stand: Stand,
    /// Account to pseudonym, as the service mapped them (15.2); used only for the account in `Einstellungen` of an admin (15.13).
    pub(crate) zuordnung: Vec<(String, String)>,
    /// The bytes of the settings file of `lauf.einstellungen`, for the notices of `pflichten::datei` (`regelebenen` 15.19.2, decision
    /// P3); `None` without the file.
    pub(crate) einstellungsdatei: Option<Vec<u8>>,
    /// The file of the identity service as applied (`regelebenen` 15.23); `None` when the Firmenvorgabe asks for none.
    pub(crate) identitaet: Option<Identitaetsstand>,
    /// The folder of the chain for the lines `admin.notfall` (`lauf.protokoll`; contract 5, section 6.16); `None` without one, then
    /// the list of accounts gives no right in an emergency (fail closed).
    pub(crate) notfall_ordner: Option<String>,
}

/// What the file of the identity service gave the state (`regelebenen` 15.23.4). The service reads the file at the start and again
/// before a check of a right once [`IDENTITAET_TAKT_MS`] have passed or the file has expired ([`Ebenen::identitaet_faellig`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Identitaetsstand {
    /// The admins of the valid file, as pseudonyms; empty without one. With a valid file they are the only admins (rule 7).
    pub(crate) zusatz: Vec<String>,
    /// The admins of the list of accounts of the Firmenvorgabe, as pseudonyms: they count only without a valid file (rule 7).
    pub(crate) liste: Vec<String>,
    /// The admins of the list while there is no valid file: each use of their right writes `admin.notfall` first (rule 7).
    pub(crate) notfall: Vec<String>,
    /// The emergency admins whose last request wrote its line: only they count where the service checks a right without a
    /// request of the person (the view after a change of another, the cost watch).
    pub(crate) notfall_frei: Vec<String>,
    /// The pseudonyms with the role `freigabe` from the valid file (rule 8).
    pub(crate) freigabe: Vec<String>,
    /// Platform id of the account (`uid-<uid>`, `sid-<SID>`) to its pseudonym, for every account of the valid file the system
    /// confirmed; the service finds the measured account of a release here (rule 8).
    pub(crate) konten: Vec<(String, String)>,
    /// The pseudonyms with the role `einsicht` from the file.
    pub(crate) einsicht: Vec<String>,
    /// `gueltig_bis` of the valid file in milliseconds since 1970; `None` without one.
    pub(crate) bis: Option<i64>,
    /// The code of the file (`identitaet.fehlt`, `identitaet.ungueltig`, `identitaet.abgelaufen`), `None` when it is valid.
    pub(crate) code: Option<&'static str>,
    /// The last valid file, for the members of the teams (15.23.4, rule 6); never for a right.
    pub(crate) letzte: Option<identitaet::Identitaet>,
    /// When the service read the file last, in milliseconds since 1970.
    pub(crate) gelesen_ms: i64,
}

/// The service reads the file of the identity service again before a check of a right when this much time has passed since the last
/// read (10 s; the connector of the company renews it at least every 5 minutes, `regelebenen` 15.23.2).
pub(crate) const IDENTITAET_TAKT_MS: i64 = 10_000;

/// The kind of the line when the list of accounts gives a right in an emergency (contract 5, section 6.16; `regelebenen` 15.23.4
/// rule 7).
pub(crate) const NOTFALL: &str = "admin.notfall";
/// The source of the chain of [`NOTFALL`] (contract 5, section 6.16).
pub(crate) const NOTFALL_QUELLE: &str = "admin";

/// The outcome of a change for the viewer who sent it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Ergebnis {
    /// The code of the refusal (`grund`), `None` when taken.
    pub(crate) grund: Option<String>,
    /// The audit line (15.6), `None` for a viewer without a pseudonym (there is no actor to name).
    pub(crate) zeile: Option<Value>,
}

/// A change of `leseklassen` at the level `firma` that passed the stages 0 to 2 and goes to the helper (stage 3 and 4).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Ersetzen {
    /// The request of DI-E1 point 4 as bytes.
    pub(crate) anfrage: Vec<u8>,
    /// The content sent (the new state after an answer without a code).
    inhalt: Value,
    /// The check of `setzen` on a copy, with the line.
    pruefung: Pruefung,
    /// The copy of the state with the new value.
    neu: Stand,
}

/// What a change does next.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Schritt {
    /// Decided in the service.
    Fertig(Ergebnis),
    /// The way to the helper.
    Helfer(Box<Ersetzen>),
}

/// What came back from the helper (DI-E1 point 5). Under Windows there is no helper: only [`Ausgang::NichtErreichbar`] occurs.
#[cfg_attr(not(unix), allow(dead_code))]
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Ausgang {
    /// `connect` failed; nothing was sent (stage 3).
    NichtErreichbar,
    /// One JSON object came back.
    Antwort(Value),
    /// No answer in time or the connection broke after sending.
    Unklar,
}

/// `wer` of an entry of `leseklassen` with `ebene` `nutzer`.
fn nutzer(x: &Value) -> Option<&str> {
    if x.get("ebene").and_then(Value::as_str) == Some("nutzer") {
        x.get("wer").and_then(Value::as_str)
    } else {
        None
    }
}

/// `true` for a code of the form `firmenvorgabe.<name>` with `name` from `[a-z_]`.
fn helfercode(c: &str) -> bool {
    c.strip_prefix("firmenvorgabe.")
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'))
}

/// `true` for a sha256 as 64 lower case hex digits.
fn sha_form(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The answer of the helper: `Ok(sha256)` for exactly `{"code": null, "sha256": <hex>}`, `Err(code)` for exactly
/// `{"code": "firmenvorgabe.<name>", "sha256": null}`, `None` for any other form (DI-E1 point 5).
fn antwort_lesen(v: &Value) -> Option<Result<String, String>> {
    let o = v.as_object()?;
    if o.len() != 2 || !o.contains_key("code") || !o.contains_key("sha256") {
        return None;
    }
    match (&o["code"], &o["sha256"]) {
        (Value::Null, Value::String(s)) if sha_form(s) => Some(Ok(s.clone())),
        (Value::String(c), Value::Null) if helfercode(c) => Some(Err(c.clone())),
        _ => None,
    }
}

impl Ebenen {
    /// The state of a run: `klassen` from the settings file (contract 2), `gruppen` (the service passes none: the stored company file of
    /// `regelebenen` 3.1 has no place in the service yet, so an entry of a group in `leseklassen` is a load error), no stored values,
    /// and the Firmenvorgabe of the start. `pseudonym` maps an account to the
    /// pseudonym of its person (system, then the decision point); an account without one is no admin, and an account in `leseklassen`
    /// without one is `firmenvorgabe.ladefehler` when `zuordnen` is true. Without `zuordnen` (no decision point, `lauf.stelle`
    /// missing) nothing maps: no admin, nobody reads (Nachtrag 27.11.2026 in DI-E2). The values of the field `werte` reach the state
    /// all the same, checked as with `zuordnen`; an invalid value is `firmenvorgabe.ladefehler` (Nachtrag "Arbeitskopie nach E4"
    /// point 3a). alt: "and the code stays that of the file", the state stayed empty without `zuordnen`.
    pub(crate) fn laden(
        geprueft: Option<Result<Firmenvorgabe, Vorgabefehler>>,
        klassen: Vec<String>,
        gruppen: Vec<(String, Vec<String>)>,
        zuordnen: bool,
        mut pseudonym: impl FnMut(&str) -> Option<String>,
    ) -> Self {
        let leer = Stand {
            klassen: klassen.clone(),
            gruppen: gruppen.clone(),
            ..Stand::default()
        };
        let Some(geprueft) = geprueft else {
            return Self {
                vorgabe: None,
                stand: leer,
                zuordnung: Vec::new(),
                einstellungsdatei: None,
                identitaet: None,
                notfall_ordner: None,
            };
        };
        let (geladen, mut code) = match geprueft {
            Ok(fv) => (fv, None),
            Err(f) => (Firmenvorgabe::fehlt(), Some(f.text())),
        };
        let mut zuordnung = Vec::new();
        let mut stand = leer.clone();
        if code.is_none() && zuordnen {
            for k in geladen.konten() {
                if let Some(p) = pseudonym(k) {
                    zuordnung.push((k.to_owned(), p));
                }
            }
            let nach = |k: &str| {
                zuordnung
                    .iter()
                    .find(|(x, _)| x == k)
                    .map(|(_, p)| p.clone())
            };
            match geladen.stand(klassen, gruppen, Werte::default(), nach) {
                Ok(s) => stand = s,
                Err(f) => {
                    code = Some(f.text());
                    zuordnung.clear();
                }
            }
        } else if code.is_none() {
            // only `werte`: admins and `leseklassen` need the mapping to a pseudonym; without it no admin gets one
            let nur_werte = Firmenvorgabe {
                leseklassen: Vec::new(),
                ..geladen.clone()
            };
            match nur_werte.stand(klassen, gruppen, Werte::default(), |_| None) {
                Ok(mut s) => {
                    // nobody reads without the mapping, as before: no entry `leseklassen` at all
                    s.werte.firma.remove(LESEKLASSEN);
                    stand = s;
                }
                Err(f) => code = Some(f.text()),
            }
        }
        let geladen = if code.is_none() {
            geladen
        } else {
            Firmenvorgabe::fehlt()
        };
        Self {
            vorgabe: Some(Vorgabestand {
                geladen,
                code,
                gesperrt: false,
            }),
            stand,
            zuordnung,
            einstellungsdatei: None,
            identitaet: None,
            notfall_ordner: None,
        }
    }

    /// The state when the line of the chain cannot be written or the chain cannot be read (contract, Nachtrag 04.12.2026, DI-P3;
    /// contract 5, section 6.10): the Firmenvorgabe does not count, as after a failed check at the start. No admin, no value of the
    /// company, the code `firmenvorgabe.protokoll`.
    pub(crate) fn protokoll_fehlt(klassen: Vec<String>) -> Self {
        Self {
            vorgabe: Some(Vorgabestand {
                geladen: Firmenvorgabe::fehlt(),
                code: Some(crate::vorgabezeile::PROTOKOLL),
                gesperrt: false,
            }),
            stand: Stand {
                klassen,
                ..Stand::default()
            },
            zuordnung: Vec::new(),
            einstellungsdatei: None,
            identitaet: None,
            notfall_ordner: None,
        }
    }

    /// The field `dienst.firmenvorgabe` of the answer to `Zustand` (DI-E2 point 5); `None` without `lauf.firmenvorgabe`.
    pub(crate) fn zustand(&self) -> Option<Value> {
        self.vorgabe.as_ref().map(|v| {
            json!({
                "sha256": if v.code.is_none() { v.geladen.sha256.clone() } else { None },
                "code": v.code,
                "gesperrt": v.gesperrt,
            })
        })
    }

    /// The code of the check at the start, for the line `wb-dienst: firmenvorgabe nicht geladen: <code>` (DI-E2 point 2).
    pub(crate) fn startcode(&self) -> Option<&'static str> {
        self.vorgabe.as_ref().and_then(|v| v.code)
    }

    /// The fixed codes of the notices of the loaded Firmenvorgabe, unchanged from `regelebenen` (OPEN 11), for one line each on stderr;
    /// empty without a loaded file.
    pub(crate) fn hinweise(&self) -> Vec<&'static str> {
        self.vorgabe
            .as_ref()
            .map(|v| v.geladen.hinweise.iter().map(|h| h.text()).collect())
            .unwrap_or_default()
    }

    /// `true` if `wer` is an admin (15.2); never without a pseudonym, never through an expired file of the identity service
    /// (`regelebenen` 15.23.4, rule 1).
    pub(crate) fn ist_admin(&self, wer: Option<&str>) -> bool {
        wer.is_some_and(|w| {
            self.stand.ist_admin(w)
                && !self.aus_abgelaufener_datei(w, crate::stelle::wanduhr_ms())
                && (!self.ist_notfall(w)
                    || self
                        .identitaet
                        .as_ref()
                        .is_some_and(|i| i.notfall_frei.iter().any(|p| p == w)))
        })
    }

    /// `true` if `wer` is an admin only through the list of accounts while there is no valid file (rule 7).
    fn ist_notfall(&self, wer: &str) -> bool {
        self.identitaet
            .as_ref()
            .is_some_and(|i| i.notfall.iter().any(|p| p == wer))
    }

    /// Rule 7 of `regelebenen` 15.23.4 (Nachtrag 18.12.2026): before the list of accounts gives `wer` a right in an emergency, the
    /// line `admin.notfall` goes into the chain (contract 5, section 6.16), with the pseudonym and the code of the file only.
    /// `true` when the line stands; `false` for anyone who is no emergency admin and when the line cannot be written (no right,
    /// fail closed).
    pub(crate) fn notfall_nutzen(&mut self, wer: Option<&str>, jetzt_ms: i64) -> bool {
        let Some(w) = wer.filter(|w| self.stand.ist_admin(w) && self.ist_notfall(w)) else {
            return false;
        };
        let grund = self
            .identitaet
            .as_ref()
            .and_then(|i| i.code)
            .unwrap_or(Identitaetsfehler::Fehlt.text());
        let zeile =
            json!({"aktionsname": NOTFALL, "ergebnis": "erlaubt", "grund": grund, "wer": w});
        let geschrieben = self.notfall_ordner.as_deref().is_some_and(|o| {
            formate::kette::anhaengen_zeile(
                std::path::Path::new(o),
                NOTFALL_QUELLE,
                jetzt_ms,
                &zeile,
            )
            .is_ok()
        });
        if let Some(i) = self.identitaet.as_mut() {
            i.notfall_frei.retain(|p| p != w);
            if geschrieben {
                i.notfall_frei.push(w.to_owned());
            }
        }
        geschrieben
    }

    /// Rule 8 of `regelebenen` 15.23.4 (Nachtrag 18.12.2026), before the service builds the proof of a release (DI-L6): with the
    /// option `freigaberolle` only an account with the role `freigabe` may release. `konto` is the measured account of the viewer,
    /// `jetzt_ms` the wall clock (an expired file gives no role).
    ///
    /// # Errors
    /// `dienst.vorgabe_ungueltig` when a Firmenvorgabe is configured (`lauf.firmenvorgabe`) but did not load or does not count: a
    /// broken file never switches the option off (decision of 18.12.2026, fail closed); without `lauf.firmenvorgabe` as before.
    /// `dienst.freigaberolle_fehlt` when the option is on and the account lacks the role or nobody has it.
    pub(crate) fn freigabe_pruefen(
        &mut self,
        konto: &str,
        jetzt_ms: i64,
    ) -> Result<(), &'static str> {
        if self.vorgabe.as_ref().is_some_and(|v| v.code.is_some()) {
            return Err(identitaet::VORGABE_UNGUELTIG);
        }
        self.identitaet_frist(jetzt_ms);
        let abb = self
            .vorgabe
            .as_ref()
            .filter(|v| v.code.is_none())
            .and_then(|v| v.geladen.identitaet.as_deref());
        let (freigabe, wer) = self.identitaet.as_ref().map_or((&[][..], None), |i| {
            (
                &i.freigabe[..],
                i.konten
                    .iter()
                    .find(|(k, _)| k == konto)
                    .map(|(_, p)| p.as_str()),
            )
        });
        identitaet::freigabe_pruefen(abb, freigabe, wer.unwrap_or_default())
    }

    /// `true` if `wer` is an admin only through the file of the identity service and that file has expired at `jetzt_ms`.
    fn aus_abgelaufener_datei(&self, wer: &str, jetzt_ms: i64) -> bool {
        self.identitaet.as_ref().is_some_and(|i| {
            i.bis.is_some_and(|b| jetzt_ms >= b) && i.zusatz.iter().any(|p| p == wer)
        })
    }

    /// The file of the identity service at the start (`regelebenen` 15.23.4), after [`Ebenen::laden`] and only with a loaded
    /// Firmenvorgabe whose field `identitaet` asks for the file. `bytes` is `None` when it is missing or failed the check of the
    /// reader. A missing, invalid or expired file gives no rights; the list of accounts counts as before. A key in `teams` that is no
    /// group (the service carries no groups yet) makes the Firmenvorgabe invalid: `identitaet.team_unbekannt`, as after a failed check.
    /// `pseudonym` maps an account with the platform id of the file to its pseudonym, `None` for another platform id. Returns the
    /// code of the file for one line on stderr, `None` when it is valid or not asked for.
    pub(crate) fn identitaet_laden(
        &mut self,
        bytes: Option<&[u8]>,
        jetzt_ms: i64,
        pseudonym: impl FnMut(&str, &str) -> Option<String>,
    ) -> Option<&'static str> {
        self.identitaet_anwenden(bytes, jetzt_ms, pseudonym).0
    }

    /// `true` when the file asks to be read again before a check of a right: [`IDENTITAET_TAKT_MS`] after the last read, or at the
    /// end of the valid file.
    pub(crate) fn identitaet_faellig(&self, jetzt_ms: i64) -> bool {
        self.identitaet.as_ref().is_some_and(|i| {
            jetzt_ms - i.gelesen_ms >= IDENTITAET_TAKT_MS || i.bis.is_some_and(|b| jetzt_ms >= b)
        })
    }

    /// Reads the file again in the run (`regelebenen` 15.23.4, rule 1): the rights of the old file go, those of the new one come; a
    /// missing, invalid or expired file leaves no right from any earlier file, also for a running session at its next check. Returns
    /// the code of the file when it changed and the lines `identitaet.rolle` of the changed roles (pseudonyms only).
    pub(crate) fn identitaet_auffrischen(
        &mut self,
        bytes: Option<&[u8]>,
        jetzt_ms: i64,
        pseudonym: impl FnMut(&str, &str) -> Option<String>,
    ) -> (Option<&'static str>, Vec<Value>) {
        let vorher = self.identitaet.as_ref().and_then(|i| i.code);
        let (code, zeilen) = self.identitaet_anwenden(bytes, jetzt_ms, pseudonym);
        ((code != vorher).then_some(code).flatten(), zeilen)
    }

    fn identitaet_anwenden(
        &mut self,
        bytes: Option<&[u8]>,
        jetzt_ms: i64,
        pseudonym: impl FnMut(&str, &str) -> Option<String>,
    ) -> (Option<&'static str>, Vec<Value>) {
        let Some(abb) = self
            .vorgabe
            .as_ref()
            .filter(|v| v.code.is_none())
            .and_then(|v| v.geladen.identitaet.clone())
        else {
            return (None, Vec::new());
        };
        let vorher = self.identitaet.take();
        let alt = identitaet::Rollen {
            admins: self.stand.admins.clone(),
            einsicht: vorher
                .as_ref()
                .map(|i| i.einsicht.clone())
                .unwrap_or_default(),
            freigabe: vorher
                .as_ref()
                .map(|i| i.freigabe.clone())
                .unwrap_or_default(),
            notfall: Vec::new(),
        };
        // the list of accounts of the Firmenvorgabe, kept from the first application on: with a valid file it is not in the state
        let liste = vorher
            .as_ref()
            .map_or_else(|| self.stand.admins.clone(), |v| v.liste.clone());
        let frei = vorher
            .as_ref()
            .map(|v| v.notfall_frei.clone())
            .unwrap_or_default();
        self.stand.admins.clone_from(&liste);
        let letzte = vorher.and_then(|v| v.letzte);
        let aktuell = identitaet::pruefen(bytes, jetzt_ms);
        let mut konten: Vec<(String, String)> = Vec::new();
        let mut pseudonym = pseudonym;
        let mit_merken = |konto: &str, id: &str| {
            let p = pseudonym(konto, id);
            if let Some(p) = &p
                && !konten.iter().any(|(k, _)| k == id)
            {
                konten.push((id.to_owned(), p.clone()));
            }
            p
        };
        match identitaet::anwenden(
            &mut self.stand,
            &abb,
            aktuell.as_ref().ok(),
            letzte.as_ref(),
            mit_merken,
        ) {
            Ok(r) => {
                let code = aktuell.as_ref().err().map(|f| f.text());
                let zeilen = identitaet::wechsel(&alt, &r);
                let bis = aktuell.as_ref().ok().map(|d| d.gueltig_bis_ms);
                let gueltig = aktuell.is_ok();
                self.identitaet = Some(Identitaetsstand {
                    zusatz: if gueltig { r.admins } else { Vec::new() },
                    notfall_frei: frei.into_iter().filter(|p| r.notfall.contains(p)).collect(),
                    notfall: r.notfall,
                    liste,
                    einsicht: r.einsicht,
                    freigabe: r.freigabe,
                    konten,
                    bis,
                    code,
                    letzte: aktuell.ok().or(letzte),
                    gelesen_ms: jetzt_ms,
                });
                (code, zeilen)
            }
            Err(f) => {
                self.stand = Stand {
                    klassen: self.stand.klassen.clone(),
                    gruppen: self.stand.gruppen.clone(),
                    ..Stand::default()
                };
                self.zuordnung.clear();
                if let Some(v) = self.vorgabe.as_mut() {
                    v.geladen = Firmenvorgabe::fehlt();
                    v.code = Some(f.text());
                }
                (None, Vec::new())
            }
        }
    }

    /// Rule 1 of `regelebenen` 15.23.4 before a change: from `gueltig_bis` on, the admins of the file lose the right and the role
    /// `einsicht` goes. Returns `identitaet.abgelaufen` once, at the moment the file expires.
    pub(crate) fn identitaet_frist(&mut self, jetzt_ms: i64) -> Option<&'static str> {
        let i = self.identitaet.as_mut()?;
        if i.bis.is_none_or(|b| jetzt_ms < b) {
            return None;
        }
        i.zusatz.clear();
        self.stand.admins.clone_from(&i.liste);
        i.notfall.clone_from(&i.liste);
        i.notfall_frei.clear();
        i.einsicht.clear();
        i.freigabe.clear();
        i.bis = None;
        i.code = Some(Identitaetsfehler::Abgelaufen.text());
        i.code
    }

    /// The message `Einstellungen` of version 2 for `wer` (15.10). For an admin every pseudonym of an entry of `leseklassen` with
    /// `ebene` `nutzer` becomes the account of the mapping (15.13); a pseudonym without an account stays. For anyone else nothing is
    /// replaced. A viewer without a pseudonym sees the view of nobody: only the values of the company and the defaults.
    pub(crate) fn nachricht(&self, wer: Option<&str>) -> Value {
        let admin = self.ist_admin(wer);
        let mut werte = regelebenen::sicht(&self.stand, wer.unwrap_or_default()).als_wert();
        if admin
            && let Some(liste) = werte
                .get_mut(LESEKLASSEN)
                .and_then(|e| e.get_mut("wert"))
                .and_then(Value::as_array_mut)
        {
            for x in liste.iter_mut() {
                if x.get("ebene").and_then(Value::as_str) != Some("nutzer") {
                    continue;
                }
                let ps = x.get("wer").and_then(Value::as_str).unwrap_or_default();
                if let Some((konto, _)) = self.zuordnung.iter().find(|(_, p)| p == ps) {
                    x["wer"] = Value::String(konto.clone());
                }
            }
        }
        let mut m = json!({"art": "Einstellungen", "fassung": 2, "admin": admin, "werte": werte});
        if admin {
            let hinweise = self.pflichtenhinweise();
            if !hinweise.is_empty() {
                m["pflichtenhinweise"] = Value::Array(hinweise);
            }
        }
        m
    }

    /// The notices of the duty file for the field `pflichtenhinweise` of `Einstellungen` (contract `dienst`, Nachtrag 04.12.2026:
    /// Hinweise der Pflichtendatei): `{"code": "ebenen.kunde_unbekannt", "index": i}` per customer without a counterpart, in the order of
    /// `pflichten::datei`. Empty without the settings file and when the duty file fails: an error is no notice.
    pub(crate) fn pflichtenhinweise(&self) -> Vec<Value> {
        let Some(datei) = self.einstellungsdatei.as_deref() else {
            return Vec::new();
        };
        regelebenen::pflichten::datei(datei, &self.stand)
            .map(|p| {
                p.kunde_unbekannt
                    .into_iter()
                    .map(|i| json!({"code": regelebenen::pflichten::KUNDE_UNBEKANNT, "index": i}))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// `true` for the writing way of DI-E1: `ebene` `firma` with `schluessel` `leseklassen` or a key of `werte` of the Firmenvorgabe
    /// (`regelebenen` 15.12.6, `vorgabe::ist_firmenwert`). alt: only `leseklassen`; every other key of `firma` stayed in the process.
    pub(crate) fn schreibweg(e: &Map<String, Value>) -> bool {
        e.get("ebene").and_then(Value::as_str) == Some("firma")
            && e.get("schluessel")
                .and_then(Value::as_str)
                .is_some_and(|k| k == LESEKLASSEN || vorgabe::ist_firmenwert(k))
    }

    /// `EinstellungSetzen` of the viewer with pseudonym `wer` ("L4 und L10 im Dienst" point 1, DI-E1 point 3). The form (exactly the
    /// four fields of 15.9) is checked before. `wert_ps` is the value with every account mapped (stage 0), only for the writing way.
    ///
    /// - Another key or level: `setzen` on the state; a viewer without a pseudonym gets `ebenen.nicht_befugt` and changes nothing.
    /// - The writing way: 0a locked, 1 no admin, 2 `setzen` on a copy, 2a a loosening of `leseklassen` or of a key of `werte` (G4),
    ///   then the request to the helper. Only `leseklassen` carries accounts, so only there `wert_ps` counts; any other key is
    ///   checked with `wert`.
    pub(crate) fn setzen(
        &mut self,
        wer: Option<&str>,
        e: &Map<String, Value>,
        wert_ps: &Value,
    ) -> Schritt {
        let feld = |k: &str| e.get(k).cloned().unwrap_or(Value::Null);
        let (bereich, ebene, schluessel, wert) = (
            feld("bereich"),
            feld("ebene"),
            feld("schluessel"),
            feld("wert"),
        );
        if let Some(code) = self.identitaet_frist(crate::stelle::wanduhr_ms()) {
            use std::io::Write;
            let _ = writeln!(std::io::stderr(), "wb-dienst: identitaet: {code}");
        }
        if !Self::schreibweg(e) {
            let Some(w) = wer else {
                return Schritt::Fertig(Ergebnis {
                    grund: Some(NICHT_BEFUGT.to_owned()),
                    zeile: None,
                });
            };
            let mut probe = self.stand.clone();
            if self.ist_notfall(w) {
                // rule 7: first without the right of the list; only when that is refused does the emergency right count, after its line
                probe.admins.retain(|p| p != w);
            }
            let mut p = regelebenen::setzen(&mut probe, w, &bereich, &ebene, &schluessel, &wert);
            if p.code.is_none() {
                probe.admins.clone_from(&self.stand.admins);
                self.stand = probe;
            } else if self.ist_notfall(w)
                && self.notfall_nutzen(Some(w), crate::stelle::wanduhr_ms())
            {
                p = regelebenen::setzen(&mut self.stand, w, &bereich, &ebene, &schluessel, &wert);
            }
            return Schritt::Fertig(Ergebnis {
                grund: p.code.map(|c| c.text().to_owned()),
                zeile: Some(p.zeile.als_wert()),
            });
        }
        let gesperrt = self.vorgabe.as_ref().is_some_and(|v| v.gesperrt);
        let Some(w) = wer else {
            return Schritt::Fertig(Ergebnis {
                grund: Some(
                    if gesperrt {
                        ZUSTAND_UNKLAR
                    } else {
                        NICHT_BEFUGT
                    }
                    .to_owned(),
                ),
                zeile: None,
            });
        };
        let leseklassen = schluessel.as_str() == Some(LESEKLASSEN);
        let wert_setzen = if leseklassen { wert_ps } else { &wert };
        let mut neu = self.stand.clone();
        let pruefung = regelebenen::setzen(&mut neu, w, &bereich, &ebene, &schluessel, wert_setzen);
        let abgelehnt = |zeile: Zeile, code: &'static str| {
            Schritt::Fertig(Ergebnis {
                grund: Some(code.to_owned()),
                zeile: Some(zeile.mit_code(code).als_wert()),
            })
        };
        if gesperrt {
            return abgelehnt(pruefung.zeile, ZUSTAND_UNKLAR);
        }
        if !self.ist_admin(Some(w)) {
            return abgelehnt(pruefung.zeile, NICHT_BEFUGT);
        }
        if let Some(c) = pruefung.code {
            return Schritt::Fertig(Ergebnis {
                grund: Some(c.text().to_owned()),
                zeile: Some(pruefung.zeile.als_wert()),
            });
        }
        // stage 2a (G4): a loosening from the view needs a second admin; with one admin only the way of the IT remains. It holds
        // for `leseklassen` as well (Nachtrag 16.12.2026), with pseudonyms on both sides; alt: only a key of `werte`. A key without a
        // line of the catalogue counts as a loosening (fail closed); `setzen` has refused such a key before.
        let k = schluessel.as_str().unwrap_or_default();
        let lockert = regelebenen::katalog::eintrag(k).is_none_or(|e| {
            regelebenen::katalog::lockert_firma(e, self.stand.werte.firma.get(k), Some(wert_setzen))
        });
        if lockert {
            let code = if self.stand.admins.len() < 2 {
                LOCKERUNG_EIN_ADMIN
            } else {
                LOCKERUNG_OHNE_BESTAETIGUNG
            };
            return abgelehnt(pruefung.zeile, code);
        }
        let geladen = self.vorgabe.as_ref().map(|v| &v.geladen);
        let (Some(inhalt), Some(basis)) = (
            geladen.and_then(|g| inhalt_neu(&g.inhalt, &schluessel, &wert)),
            geladen.and_then(|g| g.sha256.clone()),
        ) else {
            // an admin exists only with a loaded file; without one this is stage 1
            return abgelehnt(pruefung.zeile, NICHT_BEFUGT);
        };
        let anfrage = json!({"art": "Ersetzen", "fassung": 1, "basis": basis, "inhalt": inhalt});
        Schritt::Helfer(Box::new(Ersetzen {
            anfrage: serde_json::to_vec(&anfrage).unwrap_or_default(),
            inhalt,
            pruefung,
            neu,
        }))
    }

    /// Stage 3 and 4 (DI-E1 point 5): the outcome of the helper. An answer without a code makes the sent content the new state and its
    /// sha256 the new basis; a code of the helper goes on unchanged; no answer, a broken connection or another form is
    /// `firmenvorgabe.zustand_unklar` and locks. `firmenvorgabe.zustand_unklar` of the helper locks as well.
    pub(crate) fn helfer_ausgang(&mut self, e: Ersetzen, ausgang: &Ausgang) -> Ergebnis {
        let Ersetzen {
            inhalt,
            pruefung,
            neu,
            ..
        } = e;
        let code = match ausgang {
            Ausgang::NichtErreichbar => Err(HELFER_NICHT_ERREICHBAR.to_owned()),
            Ausgang::Unklar => Err(ZUSTAND_UNKLAR.to_owned()),
            Ausgang::Antwort(v) => {
                antwort_lesen(v).unwrap_or_else(|| Err(ZUSTAND_UNKLAR.to_owned()))
            }
        };
        match code {
            Ok(sha) => {
                // the accounts the admin typed join the mapping: the sent list (accounts) and the new state (pseudonyms) stand in the
                // same order, entry by entry (stage 0 maps one entry to one entry)
                let konten = inhalt.get(LESEKLASSEN).and_then(Value::as_array);
                let pseudonyme = neu.werte.firma.get(LESEKLASSEN).and_then(Value::as_array);
                if let (Some(k), Some(p)) = (konten, pseudonyme) {
                    for (k, p) in k.iter().zip(p) {
                        if let (Some(k), Some(p)) = (nutzer(k), nutzer(p))
                            && !self.zuordnung.iter().any(|(x, _)| x == k)
                        {
                            self.zuordnung.push((k.to_owned(), p.to_owned()));
                        }
                    }
                }
                self.stand = neu;
                if let Some(v) = self.vorgabe.as_mut() {
                    v.geladen.leseklassen = inhalt
                        .get(LESEKLASSEN)
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default();
                    v.geladen.werte = inhalt
                        .get(vorgabe::WERTE)
                        .and_then(Value::as_object)
                        .cloned()
                        .unwrap_or_default();
                    v.geladen.inhalt = inhalt;
                    v.geladen.sha256 = Some(sha);
                }
                Ergebnis {
                    grund: None,
                    zeile: Some(pruefung.zeile.als_wert()),
                }
            }
            Err(c) => {
                if c == ZUSTAND_UNKLAR
                    && let Some(v) = self.vorgabe.as_mut()
                {
                    v.gesperrt = true;
                }
                let mut zeile = pruefung.zeile.als_wert();
                zeile["aktionsname"] = json!("regel.abgelehnt");
                zeile["ergebnis"] = json!("abgelehnt");
                zeile["code"] = json!(c);
                Ergebnis {
                    grund: Some(c),
                    zeile: Some(zeile),
                }
            }
        }
    }

    /// DI-E2 point 3 (Nachtrag 16.12.2026): the state from the file the thread read again after a write, with the check of the start
    /// ([`Ebenen::laden`] with the same classes and groups). What the file does not carry stays: the levels of the groups and the
    /// persons, the values of `firma` that the loaded file did not carry, the display names of the groups and the settings file. A
    /// load error leaves `self` as it was.
    ///
    /// # Errors
    /// The code of the check, for example `firmenvorgabe.datei_unsicher` or `firmenvorgabe.ladefehler`.
    pub(crate) fn neu_laden(&mut self, n: Neugeladen) -> Result<(), &'static str> {
        let Neugeladen {
            geprueft,
            zuordnung,
            zuordnen,
        } = n;
        let mut neu = Self::laden(
            Some(geprueft),
            self.stand.klassen.clone(),
            self.stand.gruppen.clone(),
            zuordnen,
            |k| {
                zuordnung
                    .iter()
                    .find(|(x, _)| x == k)
                    .map(|(_, p)| p.clone())
            },
        );
        if let Some(code) = neu.startcode() {
            return Err(code);
        }
        // a key the old file carried came from the file; it goes, and the file read again says what stands
        let aus_der_datei = |k: &str| {
            self.vorgabe
                .as_ref()
                .is_some_and(|v| v.geladen.werte.contains_key(k))
        };
        let mut firma: Map<String, Value> = self
            .stand
            .werte
            .firma
            .iter()
            .filter(|(k, _)| k.as_str() != LESEKLASSEN && !aus_der_datei(k))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        firma.extend(std::mem::take(&mut neu.stand.werte.firma));
        neu.stand.werte.firma = firma;
        neu.stand.werte.gruppen = std::mem::take(&mut self.stand.werte.gruppen);
        neu.stand.werte.nutzer = std::mem::take(&mut self.stand.werte.nutzer);
        neu.stand.gruppennamen = std::mem::take(&mut self.stand.gruppennamen);
        neu.einstellungsdatei = self.einstellungsdatei.take();
        // the file of the identity service stays applied while the reloaded Firmenvorgabe still asks for it (15.23.4)
        neu.notfall_ordner = self.notfall_ordner.take();
        if let Some(mut i) = self.identitaet.take()
            && neu
                .vorgabe
                .as_ref()
                .is_some_and(|v| v.geladen.identitaet.is_some())
        {
            // the list of the reloaded file; with a valid file of the identity service only its admins count (rule 7)
            i.liste = std::mem::take(&mut neu.stand.admins);
            if i.bis.is_some() {
                neu.stand.admins.clone_from(&i.zusatz);
            } else {
                neu.stand.admins.clone_from(&i.liste);
                i.notfall.clone_from(&i.liste);
                i.notfall_frei.retain(|p| i.liste.contains(p));
            }
            neu.identitaet = Some(i);
        }
        *self = neu;
        Ok(())
    }

    /// Stage 4 and the reload (DI-E1 point 5, DI-E2 point 3): [`Ebenen::helfer_ausgang`], and after an answer without a code the state
    /// from the file read again ([`Ebenen::neu_laden`]). A load error of the reload leaves the state of before the change (fail
    /// closed for the change, not for the service), gives one line `wb-dienst: firmenvorgabe nicht neu geladen: <code>` on stderr and
    /// a refusal with that code. The file then is no longer the basis of the service: the next change gets `firmenvorgabe.veraltet`
    /// until a load succeeds. Without `neu` (no file to read) the state of `helfer_ausgang` stays.
    pub(crate) fn nach_dem_helfer(
        &mut self,
        e: Ersetzen,
        ausgang: &Ausgang,
        neu: Option<Neugeladen>,
    ) -> Ergebnis {
        let vorher = (
            self.stand.clone(),
            self.vorgabe.clone(),
            self.zuordnung.clone(),
        );
        let r = self.helfer_ausgang(e, ausgang);
        let Some(neu) = neu else {
            return r;
        };
        if r.grund.is_some() {
            return r;
        }
        match self.neu_laden(neu) {
            Ok(()) => r,
            Err(code) => {
                (self.stand, self.vorgabe, self.zuordnung) = vorher;
                {
                    use std::io::Write;
                    let _ = writeln!(
                        std::io::stderr(),
                        "wb-dienst: firmenvorgabe nicht neu geladen: {code}"
                    );
                }
                let zeile = r.zeile.map(|mut z| {
                    z["aktionsname"] = json!("regel.abgelehnt");
                    z["ergebnis"] = json!("abgelehnt");
                    z["code"] = json!(code);
                    z
                });
                Ergebnis {
                    grund: Some(code.to_owned()),
                    zeile,
                }
            }
        }
    }

    /// The accounts of `wert` (a value of `leseklassen` as the admin typed it) mapped with `pseudonym` (stage 0): every `wer` of an
    /// entry with `ebene` `nutzer` becomes its pseudonym; an account without one and a pseudonym in its place become `null`, which
    /// `setzen` refuses. Anything that is no list stays as it is.
    pub(crate) fn wert_zuordnen(
        wert: &Value,
        mut pseudonym: impl FnMut(&str) -> Option<String>,
    ) -> Value {
        let Some(liste) = wert.as_array() else {
            return wert.clone();
        };
        Value::Array(
            liste
                .iter()
                .map(|x| {
                    let mut x = x.clone();
                    if let Some(o) = x.as_object_mut()
                        && o.get("ebene").and_then(Value::as_str) == Some("nutzer")
                    {
                        let p = o
                            .get("wer")
                            .and_then(Value::as_str)
                            .filter(|k| vorgabe::ist_konto(k))
                            .and_then(&mut pseudonym);
                        o.insert("wer".to_owned(), p.map_or(Value::Null, Value::String));
                    }
                    x
                })
                .collect(),
        )
    }
}

/// The content to the helper (DI-E1 point 4): the loaded content with `neu` at `schluessel`. `leseklassen` has its own field
/// ([`vorgabe::inhalt_mit`]); any other key goes into the field `werte` (`regelebenen` 15.12.6), which the content then always
/// carries, and `null` takes the key out. `None` without a loaded object or without a text as the key.
fn inhalt_neu(geladen: &Value, schluessel: &Value, neu: &Value) -> Option<Value> {
    let k = schluessel.as_str()?;
    if k == LESEKLASSEN {
        return vorgabe::inhalt_mit(geladen, neu);
    }
    let mut o: Map<String, Value> = geladen.as_object()?.clone();
    let mut werte = o
        .get(vorgabe::WERTE)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    if neu.is_null() {
        werte.remove(k);
    } else {
        werte.insert(k.to_owned(), neu.clone());
    }
    o.insert(vorgabe::WERTE.to_owned(), Value::Object(werte));
    Some(Value::Object(o))
}

/// Where the thread reads the Firmenvorgabe again after a write (DI-E2 point 3): the path of `lauf.firmenvorgabe`, the owner the
/// check expects (the same as at the start) and the mapping the service holds already.
#[derive(Debug, Clone)]
pub(crate) struct Quelle {
    /// The path of `lauf.firmenvorgabe`.
    pub(crate) pfad: String,
    /// The owner of the check (helper user, or the own user in the test mode).
    pub(crate) eigner: crate::firmenvorgabe::Eigner,
    /// Account to pseudonym as [`Ebenen::zuordnung`] holds it; only an account without an entry goes to the decision point.
    pub(crate) bekannt: Vec<(String, String)>,
}

/// The file as the thread read it again after a write: the check of the start and each account of the file with its pseudonym.
pub(crate) struct Neugeladen {
    /// The check of the path, as at the start (`firmenvorgabe::pruefen`).
    pub(crate) geprueft: Result<Firmenvorgabe, Vorgabefehler>,
    /// Account to pseudonym over the system and the decision point; empty without a decision point.
    pub(crate) zuordnung: Vec<(String, String)>,
    /// `true` with a decision point (`lauf.stelle`), as `zuordnen` of [`Ebenen::laden`].
    pub(crate) zuordnen: bool,
}

/// The reading of [`Neugeladen`] in the thread: the check of the path and the mapping of every account of the file, from the known
/// mapping or else over the system and the decision point. It waits for the decision point, so it never runs in the loop.
fn neu_lesen(q: &Quelle, stelle: Option<&crate::stelle::Ort>) -> Neugeladen {
    let geprueft = crate::firmenvorgabe::pruefen(&q.pfad, q.eigner);
    let mut zuordnung = Vec::new();
    if let (Ok(fv), Some(ort)) = (&geprueft, stelle) {
        for k in fv.konten() {
            let p = q
                .bekannt
                .iter()
                .find(|(x, _)| x == k)
                .map(|(_, p)| p.clone())
                .or_else(|| {
                    crate::firmenvorgabe::kennung_von(k)
                        .and_then(|kennung| crate::stelle::pseudonym(ort, &kennung))
                });
            if let Some(p) = p {
                zuordnung.push((k.to_owned(), p));
            }
        }
    }
    Neugeladen {
        geprueft,
        zuordnung,
        zuordnen: stelle.is_some(),
    }
}

/// Stage 3 and 4 on the socket of the helper (DI-E1 point 4 and 5): one connection, the request, `shutdown(SHUT_WR)`, then at most
/// 10 s from the connect for exactly one JSON object. Under Windows there is no helper: always [`Ausgang::NichtErreichbar`].
pub(crate) fn helfer_fragen(
    pfad: Option<&str>,
    anfrage: &[u8],
    frist: std::time::Duration,
) -> Ausgang {
    #[cfg(unix)]
    {
        helfer_unix(pfad, anfrage, frist)
    }
    #[cfg(not(unix))]
    {
        let _ = (pfad, anfrage, frist);
        Ausgang::NichtErreichbar
    }
}

#[cfg(unix)]
fn helfer_unix(pfad: Option<&str>, anfrage: &[u8], frist: std::time::Duration) -> Ausgang {
    use std::io::{Read, Write};
    use std::os::unix::net::UnixStream;
    let Some(pfad) = pfad else {
        return Ausgang::NichtErreichbar;
    };
    let ab = std::time::Instant::now();
    let Ok(mut s) = UnixStream::connect(pfad) else {
        return Ausgang::NichtErreichbar;
    };
    let rest = |ab: std::time::Instant| frist.checked_sub(ab.elapsed()).filter(|d| !d.is_zero());
    let Some(d) = rest(ab) else {
        return Ausgang::Unklar;
    };
    // the time to read is set before the writing side closes: macOS refuses `SO_RCVTIMEO` on a socket after `shutdown` (measured
    // 28.11.2026, the test `antwort_ohne_code_und_mit_code`); later the remaining time is set again where the system allows it
    if s.set_write_timeout(Some(d)).is_err()
        // mutants: helfer_zeit_zuerst
        || s.set_read_timeout(Some(d)).is_err()
        || s.write_all(anfrage).is_err()
        || s.shutdown(std::net::Shutdown::Write).is_err()
    {
        return Ausgang::Unklar;
    }
    let mut roh = Vec::new();
    let mut stueck = [0u8; 4096];
    // every read through `frist` until the end `ab + frist`, again after `EINTR`; the end of the time is `TimedOut`. Where the
    // system refuses the remaining time (after `shutdown`, see above), the limit set before stays
    let mut leser = frist::Strom::neu(&s, ab + frist);
    loop {
        match leser.read(&mut stueck) {
            Ok(0) => break,
            Ok(n) if roh.len() + n <= 4096 => roh.extend_from_slice(&stueck[..n]),
            _ => return Ausgang::Unklar,
        }
    }
    // exactly one JSON object and one line end (`regelebenen` 15.12.2)
    let Some(ohne) = roh.strip_suffix(b"\n") else {
        return Ausgang::Unklar;
    };
    regelebenen::json::streng_lesen(ohne).map_or(Ausgang::Unklar, Ausgang::Antwort)
}

/// A job of the thread of the writing way: the stage 0 (accounts to pseudonyms over the system and the decision point) and the
/// stages 3 and 4 (the helper). The loop never waits for either.
pub(crate) enum Auftrag {
    /// Stage 0 for the change `ereignis` of viewer `nr`.
    Zuordnen {
        nr: u64,
        ereignis: Map<String, Value>,
    },
    /// Stages 3 and 4 for the change of viewer `nr`; with `quelle` the thread reads the file again after an answer without a code.
    Ersetzen {
        nr: u64,
        ersetzen: Box<Ersetzen>,
        quelle: Option<Quelle>,
    },
}

/// What the thread hands back to the loop.
pub(crate) enum Rueck {
    /// Stage 0 done: the value with pseudonyms.
    Zugeordnet {
        nr: u64,
        ereignis: Map<String, Value>,
        wert_ps: Value,
    },
    /// Stages 3 and 4 done; `neu` is the file read again (DI-E2 point 3), only after an answer without a code and with a `quelle`.
    Ersetzt {
        nr: u64,
        ersetzen: Box<Ersetzen>,
        ausgang: Ausgang,
        neu: Option<Neugeladen>,
    },
}

/// Most time from the connect to the answer of the helper (DI-E1 point 5).
pub(crate) const HELFER_FRIST: std::time::Duration = std::time::Duration::from_secs(10);

/// The thread of the writing way: jobs in, answers into a queue that the loop takes in each turn (like `stelle::Faden`).
pub(crate) struct Faden {
    tx: std::sync::mpsc::Sender<Auftrag>,
    eingang: std::sync::Arc<std::sync::Mutex<std::collections::VecDeque<Rueck>>>,
}

impl Faden {
    /// Starts the thread with the decision point (for stage 0; without it no account maps) and the socket of the helper.
    pub(crate) fn starten(stelle: Option<crate::stelle::Ort>, helfer: Option<String>) -> Self {
        let (tx, rx) = std::sync::mpsc::channel::<Auftrag>();
        let eingang = std::sync::Arc::new(std::sync::Mutex::new(std::collections::VecDeque::new()));
        let ziel = std::sync::Arc::clone(&eingang);
        std::thread::spawn(move || {
            for a in rx {
                let r = match a {
                    Auftrag::Zuordnen { nr, ereignis } => {
                        let wert = ereignis.get("wert").cloned().unwrap_or(Value::Null);
                        let wert_ps = Ebenen::wert_zuordnen(&wert, |konto| {
                            let kennung = crate::firmenvorgabe::kennung_von(konto)?;
                            crate::stelle::pseudonym(stelle.as_ref()?, &kennung)
                        });
                        Rueck::Zugeordnet {
                            nr,
                            ereignis,
                            wert_ps,
                        }
                    }
                    Auftrag::Ersetzen {
                        nr,
                        ersetzen,
                        quelle,
                    } => {
                        let ausgang =
                            helfer_fragen(helfer.as_deref(), &ersetzen.anfrage, HELFER_FRIST);
                        let ersetzt = matches!(&ausgang, Ausgang::Antwort(v) if matches!(antwort_lesen(v), Some(Ok(_))));
                        let neu = quelle
                            .filter(|_| ersetzt)
                            .map(|q| neu_lesen(&q, stelle.as_ref()));
                        Rueck::Ersetzt {
                            nr,
                            ersetzen,
                            ausgang,
                            neu,
                        }
                    }
                };
                if let Ok(mut q) = ziel.lock() {
                    q.push_back(r);
                }
            }
        });
        Self { tx, eingang }
    }

    /// Hands a job to the thread; `false` when the thread is gone.
    pub(crate) fn auftrag(&self, a: Auftrag) -> bool {
        self.tx.send(a).is_ok()
    }

    /// Every answer that came in, in order.
    pub(crate) fn abholen(&self) -> Vec<Rueck> {
        self.eingang
            .lock()
            .map(|mut q| q.drain(..).collect())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests;
