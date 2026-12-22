//! The settings in a run inside the loop ("L4 und L10 im Dienst", DI-E1; Nachtrag 27.11.2026): `EinstellungSetzen`, the message
//! `Einstellungen` of version 2 per viewer and the answers of the thread of the writing way. The rules are in `ebenen.rs` and the
//! crate `regelebenen`; here the service only hands them in and sends the results.

use serde_json::{Map, Value, json};

use crate::dienst::Dienst;
use crate::ebenen::{Auftrag, Ebenen, Ergebnis, FELDER, Quelle, Rueck, Schritt};

impl Dienst {
    /// The message `Einstellungen` of version 2 for viewer `nr` (15.10), with `t` like every message of the service.
    pub(crate) fn einstellungen_nachricht(&mut self, nr: u64) -> Value {
        self.identitaet_auffrischen();
        let wer = self.betrachter.get(&nr).and_then(|b| b.pseudonym.clone());
        // `regelebenen` 15.23.4 rule 7: the view of an admin through the list in an emergency only after the line `admin.notfall`
        self.ebenen
            .notfall_nutzen(wer.as_deref(), crate::stelle::wanduhr_ms());
        let mut m = self.ebenen.nachricht(wer.as_deref());
        m["t"] = json!(self.jetzt());
        m
    }

    /// The content of `Einstellungen` per viewer, without `t`: to see after a change whose view changed.
    fn sichten(&self) -> Vec<(u64, Value)> {
        self.betrachter
            .iter()
            .map(|(nr, b)| (*nr, self.ebenen.nachricht(b.pseudonym.as_deref())))
            .collect()
    }

    /// `EinstellungSetzen` in a run ("L4 und L10 im Dienst" point 1): exactly the four fields of 15.9 besides `art` (else
    /// `ereignis_ungueltig`), then `setzen` with the pseudonym of the viewer. The writing way of DI-E1 waits in its own queue, one
    /// change after the other.
    pub(crate) fn einstellung_setzen(&mut self, nr: u64, objekt: &Map<String, Value>) {
        let form =
            objekt.len() == FELDER.len() + 1 && FELDER.iter().all(|k| objekt.contains_key(*k));
        if !form {
            return self.ablehnen(nr, &json!({"grund": "ereignis_ungueltig"}));
        }
        self.identitaet_auffrischen();
        if Ebenen::schreibweg(objekt) {
            self.ebenen_warten.push_back((nr, objekt.clone()));
            return self.ebenen_weiter();
        }
        let wer = self.betrachter.get(&nr).and_then(|b| b.pseudonym.clone());
        let vorher = self.sichten();
        if let Schritt::Fertig(r) = self.ebenen.setzen(wer.as_deref(), objekt, &Value::Null) {
            self.ebenen_ergebnis(nr, &r, &vorher);
        }
    }

    /// The next change of the writing way, when none is under way. Stage 0 maps the accounts only for an admin of an unlocked service;
    /// for anyone else every account becomes `null` and the service ends at stage 0a or 1 without asking the decision point.
    fn ebenen_weiter(&mut self) {
        while self.ebenen_im_flug.is_none() {
            let Some((nr, e)) = self.ebenen_warten.pop_front() else {
                return;
            };
            let wer = self.betrachter.get(&nr).and_then(|b| b.pseudonym.clone());
            let gesperrt = self.ebenen.vorgabe.as_ref().is_some_and(|v| v.gesperrt);
            // rule 7: a change of the writing way always needs the right of an admin; in an emergency its line comes first
            self.ebenen
                .notfall_nutzen(wer.as_deref(), crate::stelle::wanduhr_ms());
            if self.ebenen.ist_admin(wer.as_deref()) && !gesperrt {
                if let Some(f) = &self.vorgabe_faden
                    && f.auftrag(Auftrag::Zuordnen { nr, ereignis: e })
                {
                    self.ebenen_im_flug = Some(nr);
                }
                continue;
            }
            let wert_ps = Ebenen::wert_zuordnen(e.get("wert").unwrap_or(&Value::Null), |_| None);
            self.ebenen_schritt(nr, &e, &wert_ps);
        }
    }

    /// Stages 0a to 2 with the mapped value; the way to the helper goes to the thread.
    fn ebenen_schritt(&mut self, nr: u64, e: &Map<String, Value>, wert_ps: &Value) {
        let wer = self.betrachter.get(&nr).and_then(|b| b.pseudonym.clone());
        let vorher = self.sichten();
        match self.ebenen.setzen(wer.as_deref(), e, wert_ps) {
            Schritt::Fertig(r) => self.ebenen_ergebnis(nr, &r, &vorher),
            Schritt::Helfer(ersetzen) => {
                // DI-E2 point 3: after an answer without a code the thread reads the file again, with the check of the start
                let quelle = self
                    .cfg
                    .lauf
                    .as_ref()
                    .and_then(|l| l.firmenvorgabe.clone())
                    .map(|pfad| Quelle {
                        pfad,
                        eigner: crate::firmenvorgabe::eigner(self.cfg.pruefmodus),
                        bekannt: self.ebenen.zuordnung.clone(),
                    });
                if let Some(f) = &self.vorgabe_faden
                    && f.auftrag(Auftrag::Ersetzen {
                        nr,
                        ersetzen,
                        quelle,
                    })
                {
                    self.ebenen_im_flug = Some(nr);
                } else {
                    let r = Ergebnis {
                        grund: Some(crate::ebenen::HELFER_NICHT_ERREICHBAR.to_owned()),
                        zeile: None,
                    };
                    self.ebenen_ergebnis(nr, &r, &vorher);
                }
            }
        }
    }

    /// The answers of the thread of the writing way, in each turn of the loop.
    pub(crate) fn ebenen_runde(&mut self) {
        let rueck = self
            .vorgabe_faden
            .as_ref()
            .map(crate::ebenen::Faden::abholen)
            .unwrap_or_default();
        for r in rueck {
            self.ebenen_im_flug = None;
            match r {
                Rueck::Zugeordnet {
                    nr,
                    ereignis,
                    wert_ps,
                } => {
                    if self.betrachter.contains_key(&nr) {
                        self.ebenen_schritt(nr, &ereignis, &wert_ps);
                    }
                }
                Rueck::Ersetzt {
                    nr,
                    ersetzen,
                    ausgang,
                    neu,
                } => {
                    // the state follows the file also when the sender is gone; after a write it is the file read again
                    let vorher = self.sichten();
                    let r = self.ebenen.nach_dem_helfer(*ersetzen, &ausgang, neu);
                    self.ebenen_ergebnis(nr, &r, &vorher);
                }
            }
        }
        self.ebenen_weiter();
    }

    /// The line on stderr (only pseudonyms and checksums, 15.6), the refusal to the sender, or a new `Einstellungen` to every viewer
    /// whose view changed (15.9). After a reload (DI-E2 point 3) the views are those of the file read again.
    fn ebenen_ergebnis(&mut self, nr: u64, r: &Ergebnis, vorher: &[(u64, Value)]) {
        if let Some(z) = &r.zeile {
            use std::io::Write;
            let _ = writeln!(std::io::stderr(), "wb-dienst: regel {z}");
        }
        if let Some(g) = &r.grund {
            if self.betrachter.contains_key(&nr) {
                self.ablehnen(nr, &json!({"grund": g}));
            }
            return;
        }
        for (n, neu) in self.sichten() {
            if vorher.iter().any(|(m, alt)| *m == n && *alt == neu) {
                continue;
            }
            let m = self.einstellungen_nachricht(n);
            self.nachricht_an(n, &m, None);
        }
        // a new value of a deadline of the company level changes `Fristen` for every viewer
        self.fristen_senden(None);
    }

    /// The pseudonym of viewer `nr` came from the decision point: a new `Einstellungen` if its view changed.
    pub(crate) fn pseudonym_da(&mut self, nr: u64, pseudonym: Option<String>) {
        let Some(b) = self.betrachter.get_mut(&nr) else {
            return;
        };
        let alt = self.ebenen.nachricht(b.pseudonym.as_deref());
        b.pseudonym = pseudonym;
        let neu = self.ebenen.nachricht(b.pseudonym.as_deref());
        if self.cfg.lauf.is_some() && alt != neu {
            let m = self.einstellungen_nachricht(nr);
            self.nachricht_an(nr, &m, None);
        }
    }
}
