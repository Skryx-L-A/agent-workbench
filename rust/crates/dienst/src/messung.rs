//! The measurement of a local server in a thread of its own (contract `dienst`, Nachtrag "Messung im eigenen Faden (29.11.2026)").
//!
//! The fallback of a start by the human (`rueckfall.rs`) needs the list of the harness; for `pi` and `opencode` on a local route it
//! is a measurement of the target (`modellwahl::lokal::messen`, up to 2 s per step, two steps). The loop never measures: it puts the
//! start aside ([`Messstart`]), measures in a thread with `std::thread`, and goes on with the start when the thread hands the result
//! over the wake socket (`weck.rs`). In the meantime the loop serves every other client and session.
//!
//! The order of the checks stays: DI-L1 and `worker_ohne_modell` before the measurement, the fallback and the rule "tragfaehig" after
//! it, then contract 1, then the start file. A start whose viewer is gone when the result comes ends without a session and without a
//! start file; its identifier was never taken, because the identifier is taken only at the start file. The end of the service does not
//! wait for a thread of a measurement: the thread holds no state of the loop, and its result goes nowhere.

use einstellungen::Einstellungen;
use serde_json::Value;
use start::{Startanfrage, Startform};

use crate::anfordern::Ziel;
use crate::dienst::{Dienst, sendbar};
use crate::rueckfall::{Gemessen, Messung};
use crate::starten::{Abgelehnt, SITZUNGEN_MAX};
use crate::weck::Botschaft;

/// A start between the checks before the fallback and the result of its measurement: what the way of `Starten` needs to go on.
#[derive(Debug)]
pub(crate) struct Messstart {
    pub(crate) ziel: Ziel,
    pub(crate) start: Value,
    pub(crate) anfrage: Startanfrage,
    pub(crate) einst: Einstellungen,
    pub(crate) worker: Option<(String, String)>,
    pub(crate) alt: Option<String>,
    pub(crate) zusage: Option<String>,
}

impl Dienst {
    /// Puts the start `m` aside and measures in a thread; the result comes back as [`Botschaft::Messung`]. At most
    /// [`SITZUNGEN_MAX`] measurements run at the same time: a further start is `zu_viele_sitzungen` (it could not start anyway, more
    /// sessions than that never run). A thread that cannot be made gives `programm_nicht_startbar`.
    pub(crate) fn messung_starten(&mut self, m: Messstart, messung: Messung) {
        if self.messend.len() + self.stufen_messend.len() >= SITZUNGEN_MAX {
            return self.ziel_ablehnen(&m.ziel, &Abgelehnt::fest("zu_viele_sitzungen"));
        }
        self.messung_folge += 1;
        let nr = self.messung_folge;
        let wecker = self.wecker.clone();
        let faden = std::thread::Builder::new()
            .name("messung".to_owned())
            .spawn(move || {
                // the loop is gone (the end of the service): the result goes nowhere
                let _ = wecker.senden(Botschaft::Messung(nr, Box::new(messung.messen())));
            });
        if faden.is_err() {
            return self.ziel_ablehnen(&m.ziel, &Abgelehnt::fest("programm_nicht_startbar"));
        }
        self.messend.insert(nr, m);
    }

    /// The result of the measurement `nr`. A start whose viewer is gone or closing ends here, without a session and without a
    /// start file; a continued session that another start continued in the meantime is `schon_fortgesetzt` (DI-L3 point 2). Else the
    /// way of `Starten` goes on with the fallback.
    pub(crate) fn messung_da(&mut self, nr: u64, gemessen: Gemessen) {
        if let Some(wartend) = self.stufen_messend.remove(&nr) {
            return self.stufe_gemessen(wartend, &gemessen);
        }
        let Some(mut m) = self.messend.remove(&nr) else {
            return;
        };
        if !self.ziel_offen(&m.ziel) {
            // Nachtrag 29.11.2026: a viewer that sent the same start identifier meanwhile takes the start over
            let Some(ziel) = self.start_uebergeben(&m.ziel) else {
                return;
            };
            m.ziel = ziel;
        }
        // Nachtrag 30.11.2026, point 5: the measurement of a start at an open local route replaces the list of its pair
        if let Some(route) = m
            .einst
            .route(m.anfrage.route())
            .filter(|r| crate::namen::offen(r))
            && crate::namen::lokal_gemessen(m.anfrage.harness())
            && let Some(z) = route.ziel()
        {
            let paar = (
                route.schluessel().to_owned(),
                m.anfrage.harness().to_owned(),
            );
            if self.namen.ersetzen(paar, z.clone(), gemessen.clone()) {
                self.startwahl_senden(None, true);
            }
        }
        if let Err(a) = self.noch_startbar_fuer(m.worker.as_ref(), &m.anfrage, m.alt.as_deref()) {
            return self.ziel_ablehnen(&m.ziel, &a);
        }
        self.starten_ab_rueckfall(m, Some(gemessen));
    }

    /// Whether the answer of a start still has someone to go to: a viewer that is connected and not closing, or the run of an
    /// orchestrator (its checks follow in [`Dienst::noch_startbar_fuer`]).
    fn ziel_offen(&self, ziel: &Ziel) -> bool {
        match ziel {
            Ziel::Betrachter(nr, _) => sendbar(self.betrachter.get(nr)),
            Ziel::Meldung(_) => true,
        }
    }
}
