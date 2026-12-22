//! Changing a duty in the core (contract 6, version 2, section 4.5; A09; model `fassung2/bau-faelle.mjs`): `pflicht.aendern`,
//! the confirmation of a request of a duty in `antrag.bestaetigen`, and its run-out in stage 1.
//!
//! Tightening (`true`) holds at once. Loosening (`false`) by one person never changes anything: it becomes a request with a
//! line `pflicht.aenderung`, the own confirmation is refused with `stelle.selbe_person` and a line, and only a second admin
//! makes it effective. An effective change is the line `regel.geaendert` and the new rule file in the result; the shell writes
//! the file after the line.

use serde_json::{Value, json};

use super::einsicht::{ist_nonce, sha};
use super::{ANFRAGE_MAX, Lauf, Pruefung, Schritt, feld, ist_nachweis};
use crate::einsicht::{Antragszustand, Rolle};
use crate::pflicht::PflichtAntrag;
use crate::start::Sicht;
use crate::{Antwort, Code, Protokollzeile, form};

fn ist_pflicht(v: &Value) -> bool {
    v.as_str().is_some_and(form::kennung)
}

fn ist_wert(v: &Value) -> bool {
    v.is_boolean()
}

/// The input of `pflicht.aendern` (version 2, section 4, stage 3): `nachweis`, `nonce`, `pflicht` (a key) and `wert`.
pub(super) const AENDERN: [(&str, Pruefung); 4] = [
    ("nachweis", ist_nachweis),
    ("nonce", ist_nonce),
    ("pflicht", ist_pflicht),
    ("wert", ist_wert),
];

/// The line `pflicht.aenderung` of a request.
fn aenderung(kennung: String, a: &PflichtAntrag, ergebnis: &'static str) -> Protokollzeile {
    Protokollzeile::PflichtAenderung {
        antrag: kennung,
        ergebnis,
        person: a.antragsteller.clone(),
        pflicht: a.pflicht.clone(),
        wert: a.wert,
        zweiter: a.zweiter.clone(),
    }
}

impl Lauf<'_> {
    /// The number n of a request of a duty of this state, or `None`.
    pub(super) fn pflicht_nummer(&self, kennung: &str) -> Option<u64> {
        let n: u64 = kennung.rsplit('-').next()?.parse().ok()?;
        (self.z.antrag_kennung(n) == kennung && self.z.pflicht_antraege.contains_key(&n))
            .then_some(n)
    }

    /// Notes the old value of the request of a duty `n` before a change.
    fn merke_pflicht_antrag(&mut self, n: u64) {
        let alt = self.z.pflicht_antraege.get(&n).cloned();
        self.rueck.pflicht_antraege.push((n, alt));
    }

    /// Stage 1 for one open request of a duty whose deadline came: it runs out with the line `pflicht.aenderung` `abgelaufen`;
    /// nothing changes.
    pub(super) fn pflicht_ablaufen(&mut self, n: u64, kennung: String) {
        self.merke_pflicht_antrag(n);
        if let Some(a) = self.z.pflicht_antraege.get_mut(&n) {
            a.zustand = Antragszustand::Abgelaufen;
            let zeile = aenderung(kennung, a, "abgelaufen");
            self.zeilen.push(zeile);
        }
    }

    /// An effective change: the line `regel.geaendert` with the sha256 of the file before and after, the duty in the file and
    /// the new file in the result. `false` when the duty is not in the file; then nothing changed.
    fn regel_schreiben(
        &mut self,
        pflicht: &str,
        wert: bool,
        handelnd: String,
        zweiter: Option<String>,
        antrag: Option<String>,
    ) -> bool {
        let Some(datei) = self.z.regeldatei.as_mut() else {
            return false;
        };
        if self.rueck.regeldatei.is_none() {
            self.rueck.regeldatei = Some(datei.clone());
        }
        let alt = datei.sha256();
        if !datei.setzen(pflicht, wert) {
            return false;
        }
        self.zeilen.push(Protokollzeile::RegelGeaendert {
            alt,
            antrag,
            handelnd,
            neu: datei.sha256(),
            pflicht: pflicht.to_owned(),
            zweiter,
        });
        self.datei = Some(datei.text());
        true
    }

    /// `pflicht.aendern`, stage 4 (version 2, section 4.5): 1. the duty is known (without a rule file no duty is); 2. proof;
    /// 3. nonce once; 4. role `admin`; 5. the value differs; 6. no open request for the same duty. Then tightening holds at
    /// once (`regel.geaendert`), loosening becomes the request `an-<laden_ms>-<n>` with the line `pflicht.aenderung`.
    pub(super) fn pflicht_aendern(mut self, eingabe: &Value) -> Schritt {
        let pflicht = feld(eingabe, "pflicht").to_owned();
        let wert = eingabe.get("wert").and_then(Value::as_bool) == Some(true);
        let Some(jetzt_wert) = self.z.regeldatei.as_ref().and_then(|d| d.pflicht(&pflicht)) else {
            return self.nein(Code::PFLICHT_UNBEKANNT, Sicht::default());
        };
        let nonce = feld(eingabe, "nonce").to_owned();
        let herausforderung =
            json!({"art": "pflicht.aendern", "nonce": nonce, "pflicht": pflicht, "wert": wert});
        let person = match self.person(eingabe, &herausforderung) {
            Ok(p) => p,
            Err(code) => return self.nein(code, Sicht::default()),
        };
        if let Err(code) = self.nonce_nehmen(&nonce) {
            return self.nein(code, Sicht::default());
        }
        if !self.z.rollen.hat(&person, &[Rolle::Admin]) {
            return self.nein(Code::ROLLE_FEHLT, Sicht::default());
        }
        if jetzt_wert == wert {
            return self.nein(Code::PFLICHT_UNVERAENDERT, Sicht::default());
        }
        if self
            .z
            .pflicht_antraege
            .values()
            .any(|a| a.zustand == Antragszustand::Offen && a.pflicht == pflicht)
        {
            return self.nein(Code::ANTRAG_LAEUFT, Sicht::default());
        }
        if wert {
            if !self.regel_schreiben(&pflicht, true, person, None, None) {
                return self.nein(Code::PFLICHT_UNBEKANNT, Sicht::default());
            }
            return self.fertig(Antwort::Geaendert {
                antrag: None,
                pflicht,
                wert: true,
            });
        }
        if self.z.antrag_zaehler >= ANFRAGE_MAX {
            return self.nein(Code::AnfragenErschoepft, Sicht::default());
        }
        self.z.antrag_zaehler += 1;
        let n = self.z.antrag_zaehler;
        let a = PflichtAntrag {
            antragsteller: person,
            pflicht,
            wert: false,
            zweiter: None,
            zustand: Antragszustand::Offen,
            bis: self.jetzt.saturating_add(self.z.einsicht.antrag_frist_ms),
        };
        let kennung = self.z.antrag_kennung(n);
        let antwort = Antwort::AntragOffen {
            antrag: kennung.clone(),
            frist_bis_ms: a.bis,
        };
        self.zeilen.push(aenderung(kennung, &a, "antrag"));
        self.merke_pflicht_antrag(n);
        self.z.pflicht_antraege.insert(n, a);
        self.fertig(antwort)
    }

    /// `antrag.bestaetigen` of a request of a duty (version 2, section 4.5): 2. run out, or no longer open; 3. proof over the
    /// request and its content; 4. not the requester (`stelle.selbe_person`: one person alone never loosens); 5. role `admin`.
    /// Then the change holds: the line `regel.geaendert` with both persons and the new rule file.
    pub(super) fn pflicht_bestaetigen(mut self, eingabe: &Value, n: u64) -> Schritt {
        let kennung = self.z.antrag_kennung(n);
        let Some(a) = self.z.pflicht_antraege.get(&n).cloned() else {
            return self.nein(Code::ANTRAG_UNBEKANNT, Sicht::default());
        };
        match a.zustand {
            Antragszustand::Offen => {}
            Antragszustand::Abgelaufen => {
                return self.nein(Code::ANTRAG_ABGELAUFEN, Sicht::default());
            }
            _ => return self.nein(Code::BereitsEntschieden, Sicht::default()),
        }
        let herausforderung = json!({
            "antrag": kennung, "art": "antrag.bestaetigen", "inhalt_sha256": sha(&a.inhalt()),
        });
        let person = match self.person(eingabe, &herausforderung) {
            Ok(p) => p,
            Err(code) => return self.nein(code, Sicht::default()),
        };
        if person == a.antragsteller {
            return self.nein(Code::SELBE_PERSON, Sicht::default());
        }
        if !self.z.rollen.hat(&person, &[Rolle::Admin]) {
            return self.nein(Code::ROLLE_FEHLT, Sicht::default());
        }
        if !self.regel_schreiben(
            &a.pflicht,
            a.wert,
            a.antragsteller.clone(),
            Some(person.clone()),
            Some(kennung.clone()),
        ) {
            return self.nein(Code::PFLICHT_UNBEKANNT, Sicht::default());
        }
        self.merke_pflicht_antrag(n);
        if let Some(eintrag) = self.z.pflicht_antraege.get_mut(&n) {
            eintrag.zweiter = Some(person);
            eintrag.zustand = Antragszustand::Bestaetigt;
        }
        self.fertig(Antwort::Geaendert {
            antrag: Some(kennung),
            pflicht: a.pflicht,
            wert: a.wert,
        })
    }
}
