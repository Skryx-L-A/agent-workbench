//! Part b: the write path through the write gate and the decision point (contract `braind`, section 7).
//!
//! Owned by part b alone. Origin is always `mensch`; the decision point is asked as the kind `brain_mensch`. An upload
//! calls no model (A58): this part has no port to a model path at all.

pub mod hochladen;
pub mod stelle;
pub mod tor;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::rechte::forgejo::Datei;
use crate::rechte::{self, ForgejoRaeume, RaumEintrag};
use crate::typen::{Feldwert, Schreibart, grenzen};
use crate::{
    Einheit, Fehlercode, Freigabestand, Hochgeladen, Hochladen, Lage, Rechte, Rolle,
    SchreibAnfrage, Schreibergebnis, Schreibweg, Sitzungsdaten, Urteil, Weise,
};

/// The answer of the write gate (contract `schreibtor`, section 6).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Torantwort {
    /// `schreiben` with class and customer.
    Schreiben {
        /// The class for `datenklasse`.
        klasse: String,
        /// The customer for `kunde`.
        kunde: Option<String>,
    },
    /// `freigabe-noetig` with the tool (`brain_schreiben` or `brain_senken`).
    FreigabeNoetig {
        /// The class of the bound result.
        klasse: String,
        /// The customer of the bound result.
        kunde: Option<String>,
        /// The tool the gate computed.
        werkzeug: String,
    },
    /// `abgelehnt` with the code of the gate.
    Abgelehnt(String),
}

/// The write gate. The real one is [`tor::EchtesTor`]; the tests of part b also use a fake.
pub trait Schreibtor: Send + Sync {
    /// One call of the gate: request, context and situation as JSON objects of contract `schreibtor`, section 3. `stand`
    /// is the settings as they are now; the caller hands them in with every call, so a change of the file counts at once
    /// (contract `braind`, 10.3) and the gate holds no copy.
    fn entscheide(
        &self,
        stand: &Lage,
        anfrage: &Value,
        kontext: &Value,
        lage: &Value,
    ) -> Torantwort;
}

/// The answer of the decision point to `mcp.anfragen` (contract 6, version 2, section 4.3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stellenantwort {
    /// `ohne_freigabe` with the deciding person.
    OhneFreigabe {
        /// The pseudonym of the deciding person.
        entscheidend: String,
    },
    /// `offen` with the key of the request.
    Offen {
        /// The key of the request.
        kennung: String,
    },
    /// Refused with the code of the decision point.
    Abgelehnt(String),
}

/// The decision point, kind `brain_mensch`.
pub trait Stelle: Send + Sync {
    /// The pseudonym of a key (contract 9, section 2; contract, section 14, need 4).
    ///
    /// # Errors
    ///
    /// [`Fehlercode::StelleStumm`].
    fn pseudonym(&self, kennung: &str) -> Result<String, Fehlercode>;

    /// `mcp.anfragen` for the server `brain`.
    ///
    /// # Errors
    ///
    /// [`Fehlercode::StelleStumm`].
    fn anfragen(
        &self,
        person: &str,
        werkzeug: &str,
        argumente: &Value,
    ) -> Result<Stellenantwort, Fehlercode>;

    /// `mcp.stand` of a request of this kind.
    ///
    /// # Errors
    ///
    /// [`Fehlercode::NichtGefunden`], [`Fehlercode::StelleStumm`].
    fn stand(&self, kennung: &str) -> Result<Freigabestand, Fehlercode>;

    /// `mcp.einloesen`: the answer of the decision point (it names `werkzeug` and `zweite_person`) and the deciding person.
    ///
    /// # Errors
    ///
    /// [`Fehlercode::NichtGefunden`], [`Fehlercode::StelleStumm`].
    fn einloesen(&self, kennung: &str) -> Result<(Value, String), Fehlercode>;
}

/// Where a note lies: the class of the place (rule A32), which the write gate reads as `lage.ort`. `stand` is the settings of
/// the call, so a change of the file counts at once (contract `braind`, section 7 and 10.3).
pub trait Orte: Send + Sync {
    /// The class of the place of `raum` and `pfad`, or `None` when no place has a class.
    fn ortsklasse(&self, stand: &Lage, raum: &str, pfad: &str) -> Option<String>;
}

/// The places of the settings (contract 2, version 3, field `orte`): the highest class of all entries that hold the path. The
/// places of the program.
#[derive(Clone, Copy, Debug, Default)]
pub struct OrteDerEinstellungen;

impl Orte for OrteDerEinstellungen {
    fn ortsklasse(&self, stand: &Lage, raum: &str, pfad: &str) -> Option<String> {
        einstellungen::ortsklasse(&stand.orte, raum, pfad).map(|o| o.klasse().to_owned())
    }
}

/// A set of places in which no place has a class: `auto` gives the class of the default level. Only for tests of other
/// parts; the program reads the places of the settings ([`OrteDerEinstellungen`]).
#[derive(Clone, Copy, Debug, Default)]
pub struct OhneOrte;

impl Orte for OhneOrte {
    fn ortsklasse(&self, _stand: &Lage, _raum: &str, _pfad: &str) -> Option<String> {
        None
    }
}

/// The tool of a lowering (contract `schreibtor`, section 2a).
const SENKEN: &str = "brain_senken";

/// How long a request that waits for a second person is held in memory.
const OFFEN_FRIST: Duration = Duration::from_hours(24);

/// The most requests held at the same time.
const OFFEN_MAX: usize = 4096;

/// A request that waits at the decision point for a second person. The decision point returns no request, so `braind` holds
/// it in memory until the person redeems it (a restart drops it).
#[derive(Clone)]
struct Offen {
    pseudonym: String,
    anfrage: SchreibAnfrage,
    klasse: String,
    kunde: Option<String>,
    werkzeug: String,
    seit: Instant,
}

/// What the decision point approved, for the second call of the gate.
struct Freigabe {
    klasse: String,
    kunde: Option<String>,
    werkzeug: String,
    zweite_person: bool,
    entscheidend: String,
}

/// The state a write is checked against: the room, the old note.
struct Vorbereitet {
    eintrag: RaumEintrag,
    bestand: Option<Bestand>,
}

/// The old note.
struct Bestand {
    einheit: Einheit,
    text: String,
    sha256: String,
}

/// The write path with gate, decision point and Forgejo.
pub struct Torweg {
    tor: Box<dyn Schreibtor>,
    stelle: Arc<dyn Stelle>,
    rechte: Arc<ForgejoRaeume>,
    orte: Box<dyn Orte>,
    uhr: Box<dyn Fn() -> Instant + Send + Sync>,
    offene: Mutex<HashMap<String, Offen>>,
}

impl Torweg {
    /// Builds the write path. `rechte` holds the client of Forgejo and the roles; `stelle` is the decision point.
    #[must_use]
    pub fn neu(
        tor: Box<dyn Schreibtor>,
        stelle: Arc<dyn Stelle>,
        rechte: Arc<ForgejoRaeume>,
        orte: Box<dyn Orte>,
    ) -> Self {
        Self {
            tor,
            stelle,
            rechte,
            orte,
            uhr: Box::new(Instant::now),
            offene: Mutex::new(HashMap::new()),
        }
    }

    /// Replaces the clock; the tests of the time limit use it.
    #[must_use]
    pub fn mit_uhr(mut self, uhr: Box<dyn Fn() -> Instant + Send + Sync>) -> Self {
        self.uhr = uhr;
        self
    }

    fn sperre(&self) -> MutexGuard<'_, HashMap<String, Offen>> {
        self.offene.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The request that waits under `kennung` for this person, if there is one and it is not too old.
    fn offen_holen(&self, kennung: &str, pseudonym: &str) -> Result<Offen, Fehlercode> {
        let jetzt = (self.uhr)();
        let mut o = self.sperre();
        o.retain(|_, e| jetzt.saturating_duration_since(e.seit) < OFFEN_FRIST);
        match o.get(kennung) {
            Some(e) if e.pseudonym == pseudonym => Ok(e.clone()),
            _ => Err(Fehlercode::NichtGefunden),
        }
    }

    /// Holds a request that waits for a second person.
    fn offen_merken(&self, kennung: &str, offen: Offen) {
        let jetzt = (self.uhr)();
        let mut o = self.sperre();
        o.retain(|_, e| jetzt.saturating_duration_since(e.seit) < OFFEN_FRIST);
        if o.len() >= OFFEN_MAX
            && let Some(aelteste) = o.iter().min_by_key(|(_, e)| e.seit).map(|(k, _)| k.clone())
        {
            o.remove(&aelteste);
        }
        o.insert(kennung.to_owned(), offen);
    }

    /// The role and the repository of the person in a room; no role is a missing room.
    fn raum(&self, sitzung: &Sitzungsdaten, raum: &str) -> Result<RaumEintrag, Fehlercode> {
        self.rechte
            .raum(sitzung, raum)?
            .ok_or(Fehlercode::NichtGefunden)
    }

    /// The old note, or `None` when there is none.
    fn bestand(
        &self,
        sitzung: &Sitzungsdaten,
        raum: &str,
        pfad: &str,
    ) -> Result<Option<Bestand>, Fehlercode> {
        match self.rechte.notiz(sitzung, raum, pfad) {
            Ok(n) => {
                let text = String::from_utf8(n.roh.clone()).map_err(|_| Fehlercode::Intern)?;
                Ok(Some(Bestand {
                    sha256: formate::kette::sha256_hex(&n.roh),
                    einheit: n.einheit,
                    text,
                }))
            }
            Err(Fehlercode::NichtGefunden) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Checks everything that comes before the gate: the role, the old note, the right to read it, the protected places, the
    /// state. The order is the one of the contract: no role is 404, a role to read only is 403 (but for a note that exists,
    /// the person must be able to read it first, else 404).
    fn vorbereiten(
        &self,
        lage: &Lage,
        sitzung: &Sitzungsdaten,
        anfrage: &SchreibAnfrage,
    ) -> Result<Vorbereitet, Fehlercode> {
        let eintrag = self.raum(sitzung, &anfrage.raum)?;
        let anlegen = anfrage.art == Schreibart::Anlegen;
        if anlegen && eintrag.rolle == Rolle::Lesen {
            return Err(Fehlercode::SchreibrechtFehlt);
        }
        if anlegen {
            if ist_geschuetzt(lage, &anfrage.raum, &anfrage.pfad)
                || hochladen::ist_begleitnotiz(&anfrage.pfad)
            {
                return Err(Fehlercode::ZielGesperrt);
            }
            let bestand = self.bestand(sitzung, &anfrage.raum, &anfrage.pfad)?;
            if bestand.is_some() {
                return Err(Fehlercode::ZielVorhanden);
            }
            return Ok(Vorbereitet {
                eintrag,
                bestand: None,
            });
        }
        let bestand = self.bestand(sitzung, &anfrage.raum, &anfrage.pfad)?;
        let Some(alt) = bestand else {
            return Err(Fehlercode::NichtGefunden);
        };
        // The person must be able to read the note (R2); else it does not exist for her.
        let urteil = self
            .rechte
            .pruefe(lage, sitzung, &alt.einheit, &Weise::Lesen)?;
        if urteil != Urteil::Frei {
            return Err(Fehlercode::NichtGefunden);
        }
        if eintrag.rolle == Rolle::Lesen {
            return Err(Fehlercode::SchreibrechtFehlt);
        }
        if ist_geschuetzt(lage, &anfrage.raum, &anfrage.pfad) {
            return Err(Fehlercode::ZielGesperrt);
        }
        if anfrage.vorher_sha256.as_deref() != Some(alt.sha256.as_str()) {
            return Err(Fehlercode::StandVeraltet);
        }
        Ok(Vorbereitet {
            eintrag,
            bestand: Some(alt),
        })
    }

    /// One call of the gate for a write of a person.
    fn tor_fragen(
        &self,
        stand: &Lage,
        sitzung: &Sitzungsdaten,
        anfrage: &SchreibAnfrage,
        v: &Vorbereitet,
        freigabe: Option<&Freigabe>,
    ) -> Torantwort {
        let ziel = match &v.bestand {
            Some(b) => json!({
                "vorhanden": true,
                "sha256": b.sha256,
                "klasse": feldwert_json(&b.einheit.klasse),
                "kunde": feldwert_json(&b.einheit.kunde),
            }),
            None => json!({ "vorhanden": false }),
        };
        let lage_json = json!({
            "ziel": ziel,
            "ort": self.orte.ortsklasse(stand, &anfrage.raum, &anfrage.pfad),
            "kennzeichen": [],
            "erkannt": { "klasse": null, "kunden": [] },
            "erbe": null,
        });
        let kontext = kontext_json(&sitzung.person.pseudonym, freigabe);
        self.tor
            .entscheide(stand, &anfrage_json(anfrage), &kontext, &lage_json)
    }

    /// The write of one request: checks, gate, and then the write or the way of the decision point.
    fn ausfuehren(
        &self,
        lage: &Lage,
        sitzung: &Sitzungsdaten,
        anfrage: &SchreibAnfrage,
        freigabe: Option<&Freigabe>,
    ) -> Result<Schreibergebnis, Fehlercode> {
        let v = self.vorbereiten(lage, sitzung, anfrage)?;
        match self.tor_fragen(lage, sitzung, anfrage, &v, freigabe) {
            Torantwort::Schreiben { klasse, kunde } => {
                if let Some(f) = freigabe
                    && (f.klasse != klasse || f.kunde != kunde)
                {
                    return Err(Fehlercode::TorAbgelehnt);
                }
                self.schreibe_notiz(sitzung, anfrage, &v, &klasse, kunde.as_deref())
            }
            Torantwort::FreigabeNoetig {
                klasse,
                kunde,
                werkzeug,
            } => {
                if freigabe.is_some() || werkzeug != SENKEN {
                    return Err(Fehlercode::TorAbgelehnt);
                }
                self.senken(lage, sitzung, anfrage, &klasse, kunde, &werkzeug)
            }
            Torantwort::Abgelehnt(grund) => Err(tor_fehler(&grund)),
        }
    }

    /// A lowering: asks the decision point as the kind `brain_mensch` (E6). Without a duty of a second person the person
    /// decides herself and the gate is called a second time; with the duty the request waits.
    fn senken(
        &self,
        lage: &Lage,
        sitzung: &Sitzungsdaten,
        anfrage: &SchreibAnfrage,
        klasse: &str,
        kunde: Option<String>,
        werkzeug: &str,
    ) -> Result<Schreibergebnis, Fehlercode> {
        let argumente = json!({
            "anfrage": anfrage_json(anfrage),
            "ergebnis": { "klasse": klasse, "kunde": kunde },
        });
        let pseudonym = &sitzung.person.pseudonym;
        match self.stelle.anfragen(pseudonym, werkzeug, &argumente)? {
            Stellenantwort::OhneFreigabe { entscheidend } => {
                if !rechte::pseudonym_form(&entscheidend) {
                    return Err(Fehlercode::StelleStumm);
                }
                let f = Freigabe {
                    klasse: klasse.to_owned(),
                    kunde,
                    werkzeug: werkzeug.to_owned(),
                    zweite_person: false,
                    entscheidend,
                };
                self.ausfuehren(lage, sitzung, anfrage, Some(&f))
            }
            Stellenantwort::Offen { kennung } => {
                self.offen_merken(
                    &kennung,
                    Offen {
                        pseudonym: pseudonym.clone(),
                        anfrage: anfrage.clone(),
                        klasse: klasse.to_owned(),
                        kunde,
                        werkzeug: werkzeug.to_owned(),
                        seit: (self.uhr)(),
                    },
                );
                Ok(Schreibergebnis::Offen { kennung })
            }
            Stellenantwort::Abgelehnt(_) => Err(Fehlercode::TorAbgelehnt),
        }
    }

    /// The request and the situation for the gate for the companion note of an upload. The detection of the content is empty
    /// (A58); nothing here calls a model.
    fn upload_json(&self, stand: &Lage, anfrage: &Hochladen, notiz_pfad: &str) -> (Value, Value) {
        let mut a = json!({ "art": "anlegen", "ziel": notiz_pfad, "inhalt": "" });
        if let Some(obj) = a.as_object_mut() {
            if anfrage.klasse != "auto" {
                obj.insert("klasse".to_owned(), json!(anfrage.klasse));
            }
            if let Some(k) = &anfrage.kunde {
                obj.insert("kunde".to_owned(), json!(k));
            }
            if let Some(g) = &anfrage.grund {
                obj.insert("grund".to_owned(), json!(g));
            }
        }
        let lage = json!({
            "ziel": { "vorhanden": false },
            "ort": self.orte.ortsklasse(stand, &anfrage.raum, notiz_pfad),
            "kennzeichen": [],
            "erkannt": { "klasse": null, "kunden": [] },
            "erbe": null,
        });
        (a, lage)
    }

    /// Writes the note with the class and the customer of the gate: one commit as the person.
    fn schreibe_notiz(
        &self,
        sitzung: &Sitzungsdaten,
        anfrage: &SchreibAnfrage,
        v: &Vorbereitet,
        klasse: &str,
        kunde: Option<&str>,
    ) -> Result<Schreibergebnis, Fehlercode> {
        let alt = v.bestand.as_ref().map(|b| b.text.as_str());
        let neu = rechte::notiz_bauen(alt, anfrage.inhalt.as_deref(), klasse, kunde)
            .ok_or(Fehlercode::AnfrageUngueltig)?;
        let sha256 = formate::kette::sha256_hex(neu.as_bytes());
        let datei = Datei {
            pfad: anfrage.pfad.clone(),
            inhalt: neu.into_bytes(),
            vorher_sha256: v.bestand.as_ref().map(|b| b.sha256.clone()),
        };
        let nachricht = format!("{} {}", art_wort(anfrage.art), anfrage.pfad);
        self.rechte.mit_token(sitzung, |t| {
            self.rechte.forgejo.schreibe(
                t,
                &v.eintrag.voll_name,
                std::slice::from_ref(&datei),
                &nachricht,
            )
        })?;
        Ok(Schreibergebnis::Geschrieben {
            raum: anfrage.raum.clone(),
            pfad: anfrage.pfad.clone(),
            klasse: klasse.to_owned(),
            kunde: kunde.map(str::to_owned),
            sha256,
        })
    }
}

impl Schreibweg for Torweg {
    fn schreiben(
        &self,
        lage: &Lage,
        sitzung: &Sitzungsdaten,
        anfrage: &SchreibAnfrage,
    ) -> Result<Schreibergebnis, Fehlercode> {
        form_pruefen(anfrage)?;
        self.ausfuehren(lage, sitzung, anfrage, None)
    }

    fn vorpruefen(
        &self,
        lage: &Lage,
        sitzung: &Sitzungsdaten,
        anfrage: &SchreibAnfrage,
    ) -> Result<(), Fehlercode> {
        form_pruefen(anfrage)?;
        let v = self.vorbereiten(lage, sitzung, anfrage)?;
        match self.tor_fragen(lage, sitzung, anfrage, &v, None) {
            Torantwort::Schreiben { .. } => Ok(()),
            Torantwort::FreigabeNoetig { werkzeug, .. } if werkzeug == SENKEN => Ok(()),
            Torantwort::FreigabeNoetig { .. } => Err(Fehlercode::TorAbgelehnt),
            Torantwort::Abgelehnt(grund) => Err(tor_fehler(&grund)),
        }
    }

    fn hochladen(
        &self,
        lage: &Lage,
        sitzung: &Sitzungsdaten,
        anfrage: &Hochladen,
        koerper: &[u8],
    ) -> Result<Hochgeladen, Fehlercode> {
        if koerper.len() > grenzen::KOERPER_HOCHLADEN {
            return Err(Fehlercode::KoerperZuGross);
        }
        let eintrag = self.raum(sitzung, &anfrage.raum)?;
        if eintrag.rolle == Rolle::Lesen {
            return Err(Fehlercode::SchreibrechtFehlt);
        }
        if !rechte::pfad_gut(&anfrage.pfad, false)
            || !hochladen::dateiart_passt(&anfrage.pfad, koerper)
        {
            return Err(Fehlercode::Dateiart);
        }
        let notiz_pfad = hochladen::begleitnotiz(&anfrage.pfad);
        if ist_geschuetzt(lage, &anfrage.raum, &anfrage.pfad)
            || ist_geschuetzt(lage, &anfrage.raum, &notiz_pfad)
        {
            return Err(Fehlercode::ZielGesperrt);
        }
        if let Some(g) = &anfrage.grund {
            grund_pruefen(g)?;
        }
        if self.bestand(sitzung, &anfrage.raum, &notiz_pfad)?.is_some() {
            return Err(Fehlercode::ZielVorhanden);
        }
        let (a, lage_json) = self.upload_json(lage, anfrage, &notiz_pfad);
        let kontext = kontext_json(&sitzung.person.pseudonym, None);
        let (klasse, kunde) = match self.tor.entscheide(lage, &a, &kontext, &lage_json) {
            Torantwort::Schreiben { klasse, kunde } => (klasse, kunde),
            Torantwort::FreigabeNoetig { .. } => return Err(Fehlercode::TorAbgelehnt),
            Torantwort::Abgelehnt(grund) => return Err(tor_fehler(&grund)),
        };
        let notiz = rechte::notiz_bauen(None, Some(""), &klasse, kunde.as_deref())
            .ok_or(Fehlercode::Intern)?;
        let dateien = [
            Datei {
                pfad: anfrage.pfad.clone(),
                inhalt: koerper.to_vec(),
                vorher_sha256: None,
            },
            Datei {
                pfad: notiz_pfad.clone(),
                inhalt: notiz.into_bytes(),
                vorher_sha256: None,
            },
        ];
        let nachricht = format!("hochladen {}", anfrage.pfad);
        self.rechte.mit_token(sitzung, |t| {
            self.rechte
                .forgejo
                .schreibe(t, &eintrag.voll_name, &dateien, &nachricht)
        })?;
        Ok(Hochgeladen {
            raum: anfrage.raum.clone(),
            pfad: anfrage.pfad.clone(),
            begleitnotiz: notiz_pfad,
            klasse,
            kunde,
        })
    }

    fn freigabe_stand(
        &self,
        sitzung: &Sitzungsdaten,
        kennung: &str,
    ) -> Result<Freigabestand, Fehlercode> {
        self.offen_holen(kennung, &sitzung.person.pseudonym)?;
        self.stelle.stand(kennung)
    }

    fn freigabe_einloesen(
        &self,
        lage: &Lage,
        sitzung: &Sitzungsdaten,
        kennung: &str,
    ) -> Result<Schreibergebnis, Fehlercode> {
        let offen = self.offen_holen(kennung, &sitzung.person.pseudonym)?;
        let (antwort, entscheidend) = self.stelle.einloesen(kennung)?;
        if !rechte::pseudonym_form(&entscheidend) {
            return Err(Fehlercode::StelleStumm);
        }
        // The approval is spent now: the request does not wait any longer.
        self.sperre().remove(kennung);
        let werkzeug = antwort
            .get("werkzeug")
            .and_then(Value::as_str)
            .map_or_else(|| offen.werkzeug.clone(), str::to_owned);
        // Without the answer of the decision point the second person is assumed (stricter for the gate).
        let zweite_person = antwort
            .get("zweite_person")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let f = Freigabe {
            klasse: offen.klasse,
            kunde: offen.kunde,
            werkzeug,
            zweite_person,
            entscheidend,
        };
        self.ausfuehren(lage, sitzung, &offen.anfrage, Some(&f))
    }
}

/// The word of a kind of write for the message of the commit.
fn art_wort(art: Schreibart) -> &'static str {
    match art {
        Schreibart::Anlegen => "anlegen",
        Schreibart::Aendern => "aendern",
        Schreibart::Umklassieren => "umklassieren",
    }
}

/// A field of the front matter as the gate gets it: no text goes as the empty text, which no class and no customer has.
fn feldwert_json(f: &Feldwert) -> Value {
    match f {
        Feldwert::Fehlt => Value::Null,
        Feldwert::Text(t) => Value::String(t.clone()),
        Feldwert::KeinText => Value::String(String::new()),
    }
}

/// The request of the person as the gate gets it; it holds only what the person sent.
fn anfrage_json(a: &SchreibAnfrage) -> Value {
    let mut o = serde_json::Map::new();
    o.insert("art".to_owned(), json!(art_wort(a.art)));
    o.insert("ziel".to_owned(), json!(a.pfad));
    if let Some(i) = &a.inhalt {
        o.insert("inhalt".to_owned(), json!(i));
    }
    if let Some(v) = &a.vorher_sha256 {
        o.insert("vorher_sha256".to_owned(), json!(v));
    }
    if let Some(k) = &a.klasse {
        o.insert("klasse".to_owned(), json!(k));
    }
    if let Some(k) = a.kunde.json() {
        o.insert("kunde".to_owned(), k);
    }
    if let Some(g) = &a.grund {
        o.insert("grund".to_owned(), json!(g));
    }
    Value::Object(o)
}

/// The context of a call of the gate: always the origin `mensch`, never a session or a route (section 7).
fn kontext_json(person: &str, freigabe: Option<&Freigabe>) -> Value {
    let f = freigabe.map_or(Value::Null, |f| {
        json!({
            "klasse": f.klasse,
            "kunde": f.kunde,
            "werkzeug": f.werkzeug,
            "zweite_person": f.zweite_person,
        })
    });
    json!({
        "herkunft": "mensch",
        "sitzung": null,
        "route": null,
        "freigabe": f,
        "person": person,
        "entscheidend": freigabe.map(|f| f.entscheidend.clone()),
    })
}

/// The error for a refusal of the gate (contract `schreibtor`, section 4).
fn tor_fehler(grund: &str) -> Fehlercode {
    match grund {
        "anfrage-ungueltig" | "ziel-fehlt" | "ziel-ungueltig" => Fehlercode::AnfrageUngueltig,
        "klasse-unbekannt" | "kunde-unbekannt" => Fehlercode::TorKlasseUnbekannt,
        "grund-fehlt" => Fehlercode::TorGrundFehlt,
        "ziel-vorhanden" => Fehlercode::ZielVorhanden,
        "ziel-nicht-vorhanden" => Fehlercode::NichtGefunden,
        "stand-abweichend" => Fehlercode::StandVeraltet,
        "ziel-gesperrt" => Fehlercode::ZielGesperrt,
        _ => Fehlercode::TorAbgelehnt,
    }
}

/// The form of the reason of a person (contract `schreibtor`, 3.1): 8 to 500 characters, no control character, the first and
/// the last character no space.
fn grund_pruefen(grund: &str) -> Result<(), Fehlercode> {
    let n = grund.chars().count();
    let gut = (8..=500).contains(&n)
        && !grund.chars().any(|c| c <= '\u{1f}' || c == '\u{7f}')
        && !grund.starts_with(' ')
        && !grund.ends_with(' ');
    if gut {
        Ok(())
    } else {
        Err(Fehlercode::AnfrageUngueltig)
    }
}

/// Whether a hex text has 64 lower hex digits.
fn hex64(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

/// The form of a request of a person (contract `schreibtor`, 3.1), checked again here. A path that does not fit is a
/// missing note for a change of an existing note and an invalid request for a new one.
fn form_pruefen(a: &SchreibAnfrage) -> Result<(), Fehlercode> {
    let ungueltig = Fehlercode::AnfrageUngueltig;
    if !rechte::pfad_gut(&a.pfad, true) {
        return Err(if a.art == Schreibart::Anlegen {
            ungueltig
        } else {
            Fehlercode::NichtGefunden
        });
    }
    let klasse_gewaehlt = a.klasse.as_deref().is_some_and(|k| k != "auto");
    match a.art {
        Schreibart::Anlegen | Schreibart::Aendern => {
            let Some(inhalt) = &a.inhalt else {
                return Err(ungueltig);
            };
            if inhalt.len() > grenzen::NOTIZ || rechte::beginnt_mit_block(inhalt) {
                return Err(ungueltig);
            }
            let vorher_gut = if a.art == Schreibart::Anlegen {
                a.vorher_sha256.is_none()
            } else {
                a.vorher_sha256.as_deref().is_some_and(hex64)
            };
            if !vorher_gut
                || (!klasse_gewaehlt && (a.kunde.gegeben() || a.grund.is_some()))
                || a.klasse.as_deref() == Some("")
            {
                return Err(ungueltig);
            }
        }
        Schreibart::Umklassieren => {
            if a.inhalt.is_some()
                || !klasse_gewaehlt
                || !a.kunde.gegeben()
                || !a.vorher_sha256.as_deref().is_some_and(hex64)
            {
                return Err(ungueltig);
            }
        }
    }
    if let Some(g) = &a.grund {
        grund_pruefen(g)?;
    }
    Ok(())
}

/// Whether a path lies in a protected place of the configuration (the folder of the sources, the notes of the sessions). A
/// pattern is compared in lower case with the path and with `room/path`; `*` stands for any characters, a pattern without it
/// names a path or a folder.
fn ist_geschuetzt(lage: &Lage, raum: &str, pfad: &str) -> bool {
    let voll = format!("{raum}/{pfad}");
    lage.konfig
        .geschuetzt
        .iter()
        .any(|m| trifft(m, pfad) || trifft(m, &voll))
}

/// One pattern against one path.
fn trifft(muster: &str, pfad: &str) -> bool {
    let m = muster.trim_start_matches('/').to_lowercase();
    let p = pfad.to_lowercase();
    if m.is_empty() {
        return false;
    }
    if m.contains('*') {
        return glob(m.as_bytes(), p.as_bytes());
    }
    let ordner = m.trim_end_matches('/');
    p == ordner || p.starts_with(&format!("{ordner}/"))
}

/// A match with `*` for any run of bytes.
fn glob(muster: &[u8], text: &[u8]) -> bool {
    let (mut m, mut t) = (0usize, 0usize);
    let mut stern: Option<usize> = None;
    let mut rueck = 0usize;
    while t < text.len() {
        if m < muster.len() && muster[m] == b'*' {
            stern = Some(m);
            m += 1;
            rueck = t;
        } else if m < muster.len() && muster[m] == text[t] {
            m += 1;
            t += 1;
        } else if let Some(s) = stern {
            m = s + 1;
            rueck += 1;
            t = rueck;
        } else {
            return false;
        }
    }
    while m < muster.len() && muster[m] == b'*' {
        m += 1;
    }
    m == muster.len()
}
