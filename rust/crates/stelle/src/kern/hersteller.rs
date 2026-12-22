//! The access of the maker in the core (contract 6, version 2, section 4.1; A11; model `fassung2/bau-faelle.mjs`):
//! `hersteller.gewaehren`, `hersteller.beenden`, `hersteller.zugriff` and the end of an access in stage 1.
//!
//! Every access stands in the chain: the grant, the end and the run-out as `hersteller.zugang`, every allowed request of the
//! maker as `hersteller.zugriff`, every refused one as `vorgang.abgelehnt` with the identifier of the access.

use serde_json::{Value, json};

use super::einsicht::ist_nonce;
use super::{ANFRAGE_MAX, Lauf, Pruefung, Schritt, feld, ist_nachweis};
use crate::hersteller::{HOECHSTFRIST_MAX_MS, Herstellerfall, Zugang, Zugangszustand};
use crate::start::Sicht;
use crate::{Antwort, Code, Protokollzeile, ZEIT_MAX, form};

fn ist_frist(v: &Value) -> bool {
    v.is_null() || form::ganzzahl_in(v, 0, HOECHSTFRIST_MAX_MS)
}

fn ist_zugang(v: &Value) -> bool {
    v.as_str().is_some_and(form::zugang)
}

/// The input of `hersteller.gewaehren` (version 2, section 4, stage 3): `frist_ms` (0 up to 30 days or `null`), `nachweis`,
/// `nonce`.
pub(super) const GEWAEHREN: [(&str, Pruefung); 3] = [
    ("frist_ms", ist_frist),
    ("nachweis", ist_nachweis),
    ("nonce", ist_nonce),
];

/// The input of `hersteller.beenden`: `nachweis` and `zugang`.
pub(super) const BEENDEN: [(&str, Pruefung); 2] =
    [("nachweis", ist_nachweis), ("zugang", ist_zugang)];

/// The input of `hersteller.zugriff`: only `zugang`.
pub(super) const ZUGRIFF: [(&str, Pruefung); 1] = [("zugang", ist_zugang)];

/// The line `hersteller.zugang` of an access.
fn zugang_zeile(
    kennung: String,
    g: &Zugang,
    ergebnis: &'static str,
    person: Option<String>,
) -> Protokollzeile {
    Protokollzeile::HerstellerZugang {
        bis_ms: g.bis,
        ergebnis,
        fall: g.fall(),
        person,
        zugang: kennung,
    }
}

impl Lauf<'_> {
    /// Stage 1 for the accesses, by number: an active access whose end came runs out, with a line without a person. Returns
    /// their number.
    pub(super) fn zugaenge_fristen(&mut self) -> u64 {
        let jetzt = self.jetzt;
        let faellig: Vec<u64> = self
            .z
            .zugaenge
            .iter()
            .filter(|(_, g)| {
                g.zustand == Zugangszustand::Aktiv && g.bis.is_some_and(|b| jetzt >= b)
            })
            .map(|(n, _)| *n)
            .collect();
        for &n in &faellig {
            self.merke_zugang(n);
            let kennung = self.z.zugang_kennung(n);
            if let Some(g) = self.z.zugaenge.get_mut(&n) {
                g.zustand = Zugangszustand::Abgelaufen;
                let zeile = zugang_zeile(kennung, g, "abgelaufen", None);
                self.zeilen.push(zeile);
            }
        }
        u64::try_from(faellig.len()).unwrap_or(u64::MAX)
    }

    /// Notes the old value of access `n` before a change.
    fn merke_zugang(&mut self, n: u64) {
        let alt = self.z.zugaenge.get(&n).cloned();
        self.rueck.zugaenge.push((n, alt));
    }

    /// `hersteller.gewaehren`, stage 4 (version 2, section 4.1): 1. case `kein`; 2. deadline 0, `null` without the case
    /// `dauerhaft`, above the longest deadline or past 9999; 3. proof; 4. nonce once; 5. role of `hersteller.rollen`; 6. no other
    /// active access. Then the access `hz-<laden_ms>-<n>` with the line `hersteller.zugang` `gewaehrt`.
    pub(super) fn hersteller_gewaehren(mut self, eingabe: &Value) -> Schritt {
        let regeln = self.z.hersteller.clone();
        if regeln.fall == Herstellerfall::Kein {
            return self.nein(Code::HERSTELLER_AUS, Sicht::default());
        }
        let frist = eingabe.get("frist_ms").and_then(Value::as_i64);
        let frist_gut = match frist {
            None => regeln.fall == Herstellerfall::Dauerhaft,
            Some(f) => {
                f != 0 && f <= regeln.hoechstfrist_ms && self.jetzt.saturating_add(f) <= ZEIT_MAX
            }
        };
        if !frist_gut {
            return self.nein(Code::FristUngueltig, Sicht::default());
        }
        let nonce = feld(eingabe, "nonce").to_owned();
        let herausforderung =
            json!({"art": "hersteller.gewaehren", "frist_ms": frist, "nonce": nonce});
        let person = match self.person(eingabe, &herausforderung) {
            Ok(p) => p,
            Err(code) => return self.nein(code, Sicht::default()),
        };
        if let Err(code) = self.nonce_nehmen(&nonce) {
            return self.nein(code, Sicht::default());
        }
        if !self.z.rollen.hat(&person, &regeln.rollen) {
            return self.nein(Code::ROLLE_FEHLT, Sicht::default());
        }
        if self
            .z
            .zugaenge
            .values()
            .any(|g| g.zustand == Zugangszustand::Aktiv)
        {
            return self.nein(Code::ZUGANG_AKTIV, Sicht::default());
        }
        if self.z.zugang_zaehler >= ANFRAGE_MAX {
            return self.nein(Code::AnfragenErschoepft, Sicht::default());
        }
        self.z.zugang_zaehler += 1;
        let n = self.z.zugang_zaehler;
        let g = Zugang {
            bis: frist.map(|f| self.jetzt + f),
            zustand: Zugangszustand::Aktiv,
        };
        let kennung = self.z.zugang_kennung(n);
        let antwort = Antwort::Gewaehrt {
            zugang: kennung.clone(),
            bis_ms: g.bis,
        };
        self.zeilen
            .push(zugang_zeile(kennung, &g, "gewaehrt", Some(person)));
        self.merke_zugang(n);
        self.z.zugaenge.insert(n, g);
        self.fertig(antwort)
    }

    /// The number n of an access of this state that is still active, or the code of the refusal: unknown, run out, ended.
    fn aktiver_zugang(&self, eingabe: &Value) -> Result<u64, Code> {
        let kennung = feld(eingabe, "zugang");
        let n = kennung
            .rsplit('-')
            .next()
            .and_then(|t| t.parse::<u64>().ok())
            .filter(|n| self.z.zugang_kennung(*n) == kennung)
            .ok_or(Code::ZUGANG_UNBEKANNT)?;
        match self.z.zugaenge.get(&n).map(|g| g.zustand) {
            None => Err(Code::ZUGANG_UNBEKANNT),
            Some(Zugangszustand::Abgelaufen) => Err(Code::ZUGANG_ABGELAUFEN),
            Some(Zugangszustand::Beendet) => Err(Code::ZUGANG_BEENDET),
            Some(Zugangszustand::Aktiv) => Ok(n),
        }
    }

    /// `hersteller.zugriff`, stage 4 (version 2, section 4.1): the access is active, else unknown, run out or ended. Every
    /// allowed request is a line `hersteller.zugriff`.
    pub(super) fn hersteller_zugriff(mut self, eingabe: &Value) -> Schritt {
        let n = match self.aktiver_zugang(eingabe) {
            Ok(n) => n,
            Err(code) => return self.nein(code, Sicht::default()),
        };
        let kennung = self.z.zugang_kennung(n);
        let bis_ms = self.z.zugaenge.get(&n).and_then(|g| g.bis);
        self.zeilen.push(Protokollzeile::HerstellerZugriff {
            zugang: kennung.clone(),
        });
        self.fertig(Antwort::Erlaubt {
            zugang: kennung,
            bis_ms,
        })
    }

    /// `hersteller.beenden`, stage 4 (version 2, section 4.1): the access is active; proof; role of `hersteller.rollen`. Then
    /// the access is ended, with the line `hersteller.zugang` `beendet` and the person. No help of the maker is needed.
    pub(super) fn hersteller_beenden(mut self, eingabe: &Value) -> Schritt {
        let n = match self.aktiver_zugang(eingabe) {
            Ok(n) => n,
            Err(code) => return self.nein(code, Sicht::default()),
        };
        let kennung = self.z.zugang_kennung(n);
        let herausforderung = json!({"art": "hersteller.beenden", "zugang": kennung});
        let person = match self.person(eingabe, &herausforderung) {
            Ok(p) => p,
            Err(code) => return self.nein(code, Sicht::default()),
        };
        if !self.z.rollen.hat(&person, &self.z.hersteller.rollen) {
            return self.nein(Code::ROLLE_FEHLT, Sicht::default());
        }
        self.merke_zugang(n);
        let Some(g) = self.z.zugaenge.get_mut(&n) else {
            return self.nein(Code::ZUGANG_UNBEKANNT, Sicht::default());
        };
        g.zustand = Zugangszustand::Beendet;
        let zeile = zugang_zeile(kennung.clone(), g, "beendet", Some(person));
        self.zeilen.push(zeile);
        self.fertig(Antwort::Beendet { zugang: kennung })
    }
}
