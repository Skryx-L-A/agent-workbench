//! The model of a worker by stage (contract `modellwahl`, section 12; contract `regelebenen`, section 15.22; A29 and A87; decision
//! of the orchestrator, 17.12.2026).
//!
//! The field `modell` of a `worker.anfordern` may be `stufe:<name>` instead of a model. The service resolves it here, before the
//! request goes to the authority, so the authority checks the concrete route and class (A170: never a higher class of route). The
//! stages, the switch `modellwahl.nach_preis` and the prices `kosten.preise` come from the level `firma` of the settings; the rule
//! `modellwahl::stufe::waehlen` chooses. This module holds no stage name and no model name (A29).
//!
//! SECURITY, fail closed: a value of the level `firma` that fails its line of the catalogue, a settings file that cannot be read,
//! an unknown stage and a stage without a start-able pair each refuse the request with a fixed code; nothing starts.

use std::path::Path;

use modellwahl::Lage;
use modellwahl::stufe::{Preis, Stufe, StufenFehler, waehlen};
use regelebenen::Stand;
use regelebenen::katalog::{self, KOSTEN_PREISE, MODELLWAHL_NACH_PREIS, MODELLWAHL_STUFEN};
use serde_json::Value;

use crate::anfordern::{abgelehnt_zeile, worker_start};
use crate::dienst::Dienst;
use crate::rueckfall::{Gemessen, Messung};
use crate::starten::{SITZUNGEN_MAX, start_form};
use crate::stelle::{Anforderung, Fuer};
use crate::weck::Botschaft;

/// The code of a value of the level `firma` that fails its line of the catalogue (as `regelebenen::kosten::Kostenfehler`).
const WERT_UNGUELTIG: &str = "ebenen.wert_ungueltig";
/// The code of a settings file that cannot be read (as `Starten`).
const EINST_UNLESBAR: &str = "einst_unlesbar";
/// The code of a request whose orchestrator is gone or whose start structure has no form (as `worker.anfordern`).
const START_FORM: &str = "start_form";

/// What the resolution of a request by stage gives.
#[derive(Debug)]
pub(crate) enum Aufloesung {
    /// The model of the stage.
    Modell(String),
    /// The measurement of a local server that the rule "waehlbar" needs first (the loop never measures).
    Messen(Box<Messung>),
}

/// A request by stage that waits for the measurement of its local server.
#[derive(Debug)]
pub(crate) struct Wartend {
    name: String,
    sitzung: String,
    anforderung: Anforderung,
}

/// The settings of the choice by stage, read from the level `firma` (15.22): the stages in their order, the switch and the prices.
#[derive(Debug, PartialEq)]
pub(crate) struct Stufenwahl {
    stufen: Vec<Stufe>,
    nach_preis: bool,
    /// The value of `kosten.preise` (`{}` or the closed form of the catalogue).
    preise: Value,
}

/// The value of `schluessel` on the level `firma`, its default without a value; `Err` for a value outside its line of the catalogue.
/// Only the level `firma` counts; all three keys have the direction `nur_firma`.
fn firmenwert(stand: &Stand, schluessel: &str) -> Result<Value, &'static str> {
    let e = katalog::eintrag(schluessel).ok_or(WERT_UNGUELTIG)?;
    match stand.werte.firma.get(schluessel) {
        None => Ok(e.vorgabe.wert()),
        Some(w) if katalog::wert_gueltig(e, w, &stand.klassen, &stand.gruppen) => Ok(w.clone()),
        Some(_) => Err(WERT_UNGUELTIG),
    }
}

/// The text at `schluessel` of an object that passed its line of the catalogue (empty for any other form, never reached).
fn text<'a>(o: &'a Value, schluessel: &str) -> &'a str {
    o.get(schluessel)
        .and_then(Value::as_str)
        .unwrap_or_default()
}

impl Stufenwahl {
    /// Reads the three keys from the level `firma` of `stand`.
    ///
    /// # Errors
    ///
    /// `ebenen.wert_ungueltig` if one of the three values fails its line of the catalogue (stage 7 of 15.4).
    pub(crate) fn lesen(stand: &Stand) -> Result<Self, &'static str> {
        let stufen = firmenwert(stand, MODELLWAHL_STUFEN)?;
        let nach_preis = firmenwert(stand, MODELLWAHL_NACH_PREIS)?;
        let preise = firmenwert(stand, KOSTEN_PREISE)?;
        let stufen = stufen
            .as_array()
            .into_iter()
            .flatten()
            .map(|s| Stufe {
                name: text(s, "name").to_owned(),
                eintraege: s
                    .get("eintraege")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .map(|x| (text(x, "route").to_owned(), text(x, "modell").to_owned()))
                    .collect(),
            })
            .collect();
        Ok(Stufenwahl {
            stufen,
            nach_preis: nach_preis == Value::Bool(true),
            preise,
        })
    }

    /// The price of `modell` on `route` in `kosten.preise`, `None` without an entry. The switch `kosten.mitschreiben` does not
    /// matter: it decides whether costs are written, not what a model costs.
    fn preis(&self, route: &str, modell: &str) -> Option<Preis> {
        let eintrag = self
            .preise
            .get("routen")?
            .get(route)?
            .as_array()?
            .iter()
            .find(|m| text(m, "modell") == modell)?;
        let preis = |feld: &str| u32::try_from(eintrag.get(feld)?.as_i64()?).ok();
        Some(Preis {
            ein: preis("preis_ein")?,
            aus: preis("preis_aus")?,
        })
    }

    /// The stage `name`, `None` without one.
    fn stufe(&self, name: &str) -> Option<&Stufe> {
        self.stufen.iter().find(|s| s.name == name)
    }

    /// The pair of the stage `name`, see `modellwahl::stufe::waehlen`.
    pub(crate) fn waehlen(
        &self,
        name: &str,
        waehlbar: impl Fn(&str, &str) -> bool,
    ) -> Result<(&str, &str), StufenFehler> {
        waehlen(
            name,
            &self.stufen,
            self.nach_preis,
            |r, m| self.preis(r, m),
            waehlbar,
        )
    }
}

impl Dienst {
    /// The model that `stufe:<name>` of the request `a` of the orchestrator `fuer` stands for, or the measurement it needs first.
    ///
    /// The rule "waehlbar" for a pair is the one a direct start of the worker with that model passes (contract `modellwahl`,
    /// section 12.3): the worker starts on the route of its orchestrator, so only a pair of that route counts (A170: it inherits the
    /// route, never a higher class); the model is the fixed model of the route, if the route has one (stage 15 of contract 1); it
    /// carries no `auto` part; the start the worker would get passes the check of its form; and for a harness with a list (`copilot`,
    /// `pi`, `opencode`) the rule of section 4 holds with the effort that start passes on (`start::effort`).
    ///
    /// - `claude` has no list.
    /// - `copilot` reads the list of the holder below `lauf.modellwahl_heim`; without that folder or a valid list no pair is waehlbar.
    /// - `pi` and `opencode` on a local route with a target need a measurement of the target. The loop never measures: without
    ///   `gemessen` the answer is [`Aufloesung::Messen`], and the caller measures in a thread and asks again with its result.
    ///   On a route without a target they have no list, so no pair is waehlbar there (the start itself would end as "nicht
    ///   geprueft").
    ///
    /// # Errors
    ///
    /// The code of the refusal: `start_form`, `einst_unlesbar`, `ebenen.wert_ungueltig`, `modellwahl.stufe_unbekannt` or
    /// `modellwahl.stufe_leer`.
    pub(crate) fn stufe_aufloesen(
        &self,
        name: &str,
        fuer: &Fuer,
        a: &Anforderung,
        gemessen: Option<&Gemessen>,
    ) -> Result<Aufloesung, &'static str> {
        let wahl = Stufenwahl::lesen(&self.ebenen.stand)?;
        let stufe = wahl.stufe(name).ok_or(StufenFehler::Unbekannt.code())?;
        // a stage with no pair on the route of the orchestrator is empty, and nothing is measured for it
        if !stufe.eintraege.iter().any(|(r, _)| *r == fuer.route) {
            return Err(StufenFehler::Leer.code());
        }
        let lauf = self.cfg.lauf.as_ref().ok_or(EINST_UNLESBAR)?;
        let einst =
            crate::starten::einstellungen_laden(&lauf.einstellungen).ok_or(EINST_UNLESBAR)?;
        let route = einst.route(&fuer.route).ok_or(StufenFehler::Leer.code())?;
        let orchestrator = self
            .finde(&fuer.sitzung)
            .and_then(|k| self.sitzungen[k].angaben.start.as_ref())
            .ok_or(START_FORM)?;
        let heim = lauf.modellwahl_heim.as_deref().map(Path::new);
        let eigene;
        let (liste, jetzt) = if modellwahl::anbieter(&a.harness).is_none() {
            (None, crate::rueckfall::jetzt_ms())
        } else if crate::namen::lokal_gemessen(&a.harness) && route.ziel().is_some() {
            let Some(g) = gemessen else {
                // the folder is read for `copilot` only; the measurement of a local server does not use it
                let heim = heim.unwrap_or_else(|| Path::new(""));
                return Messung::neu(&a.harness, route, heim)
                    .map(|m| Aufloesung::Messen(Box::new(m)))
                    .ok_or(START_FORM);
            };
            (g.liste.as_ref(), g.jetzt)
        } else {
            let jetzt = crate::rueckfall::jetzt_ms();
            eigene = heim.and_then(|h| crate::rueckfall::liste(&a.harness, route, h, jetzt));
            (eigene.as_ref(), jetzt)
        };
        let waehlbar = |r: &str, m: &str| {
            if r != fuer.route
                || modellwahl::fuehrt_auto(m)
                || route.modell().is_some_and(|fest| fest != m)
            {
                return false;
            }
            let mut mit_modell = a.clone();
            m.clone_into(&mut mit_modell.modell);
            let Some(anfrage) = worker_start(orchestrator, fuer, &mit_modell)
                .and_then(|start| start_form(&start).ok())
            else {
                return false;
            };
            modellwahl::anbieter(&a.harness).is_none()
                || modellwahl::lage(
                    liste,
                    &a.harness,
                    Some(m),
                    start::effort(&anfrage, &einst),
                    jetzt,
                ) == Lage::Waehlbar
        };
        wahl.waehlen(name, waehlbar)
            .map(|(_, modell)| Aufloesung::Modell(modell.to_owned()))
            .map_err(StufenFehler::code)
    }

    /// One step of a request by stage: resolve it with the measurement `gemessen` (none at the first step). The model replaces
    /// `stufe:<name>` and the request goes to the authority; a measurement is started in a thread and the request waits for it
    /// ([`Self::stufe_gemessen`]); a failure ends the request with its code.
    pub(crate) fn stufe_weiter(
        &mut self,
        name: &str,
        fuer: Fuer,
        mut anforderung: Anforderung,
        gemessen: Option<&Gemessen>,
    ) {
        match self.stufe_aufloesen(name, &fuer, &anforderung, gemessen) {
            Ok(Aufloesung::Modell(modell)) => {
                anforderung.modell = modell;
                self.anforderung_senden(fuer, anforderung);
            }
            Ok(Aufloesung::Messen(messung)) => {
                let wartend = Wartend {
                    name: name.to_owned(),
                    sitzung: fuer.sitzung.clone(),
                    anforderung,
                };
                self.stufe_messen(wartend, *messung);
            }
            Err(code) => self.meldung_antworten(&fuer.sitzung, &abgelehnt_zeile(code)),
        }
    }

    /// Puts the request aside and measures in a thread; the result comes back as `Botschaft::Messung` (`messung.rs`). At most
    /// `SITZUNGEN_MAX` measurements run at the same time, those of starts and of stages together; a further request is
    /// `zu_viele_sitzungen`. A thread that cannot be made gives `programm_nicht_startbar`.
    fn stufe_messen(&mut self, wartend: Wartend, messung: Messung) {
        if self.messend.len() + self.stufen_messend.len() >= SITZUNGEN_MAX {
            return self
                .meldung_antworten(&wartend.sitzung, &abgelehnt_zeile("zu_viele_sitzungen"));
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
            return self.meldung_antworten(
                &wartend.sitzung,
                &abgelehnt_zeile("programm_nicht_startbar"),
            );
        }
        self.stufen_messend.insert(nr, wartend);
    }

    /// The result of the measurement of a request by stage. The orchestrator may have ended meanwhile: then no answer reaches it
    /// and nothing is sent to the authority. The load of the orchestrator is read again.
    pub(crate) fn stufe_gemessen(&mut self, wartend: Wartend, gemessen: &Gemessen) {
        let Some(fuer) = self.fuer(&wartend.sitzung) else {
            return self.meldung_antworten(&wartend.sitzung, &abgelehnt_zeile(START_FORM));
        };
        self.stufe_weiter(&wartend.name, fuer, wartend.anforderung, Some(gemessen));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn stand(firma: &Value) -> Stand {
        let mut s = Stand::default();
        for (k, v) in firma.as_object().expect("object") {
            s.werte.firma.insert(k.clone(), v.clone());
        }
        s
    }

    fn stufen() -> Value {
        json!([
            {"name": "alpha", "eintraege": [{"route": "r", "modell": "m1"}, {"route": "r", "modell": "m2"}]},
            {"name": "beta", "eintraege": [{"route": "r", "modell": "m3"}]}
        ])
    }

    fn preise() -> Value {
        json!({"waehrung": "EUR", "einheit": 9, "routen": {"r": [
            {"modell": "m1", "preis_ein": 30, "preis_aus": 150},
            {"modell": "m2", "preis_ein": 0, "preis_aus": 0},
            {"modell": "m3", "preis_ein": 1, "preis_aus": 1}]}})
    }

    fn alle(_: &str, _: &str) -> bool {
        true
    }

    #[test]
    fn without_values_there_is_no_stage() {
        let w = Stufenwahl::lesen(&Stand::default()).expect("defaults");
        assert_eq!(w.waehlen("alpha", alle), Err(StufenFehler::Unbekannt));
        assert!(!w.nach_preis);
    }

    #[test]
    fn a87_the_four_cases_from_the_settings() {
        let aus = stand(&json!({"modellwahl.stufen": stufen(), "kosten.preise": preise()}));
        let w = Stufenwahl::lesen(&aus).expect("valid");
        assert_eq!(w.waehlen("alpha", alle), Ok(("r", "m1")));
        let an = stand(
            &json!({"modellwahl.stufen": stufen(), "kosten.preise": preise(),
                               "modellwahl.nach_preis": true}),
        );
        let w = Stufenwahl::lesen(&an).expect("valid");
        assert_eq!(w.waehlen("alpha", alle), Ok(("r", "m2")));
        // the stage below is chosen only when it is named
        assert_eq!(w.waehlen("beta", alle), Ok(("r", "m3")));
        // the stage "alpha" with no pair waehlbar does not fall to "beta"
        assert_eq!(
            w.waehlen("alpha", |_, m| m == "m3"),
            Err(StufenFehler::Leer)
        );
    }

    #[test]
    fn the_price_is_read_without_the_switch_of_the_costs() {
        let s = stand(
            &json!({"modellwahl.stufen": stufen(), "kosten.preise": preise(),
                              "modellwahl.nach_preis": true, "kosten.mitschreiben": false}),
        );
        let w = Stufenwahl::lesen(&s).expect("valid");
        assert_eq!(w.waehlen("alpha", alle), Ok(("r", "m2")));
        assert_eq!(w.preis("r", "m1"), Some(Preis { ein: 30, aus: 150 }));
        assert_eq!(w.preis("r", "m9"), None);
        assert_eq!(w.preis("x", "m1"), None);
    }

    #[test]
    fn a_value_outside_the_catalogue_refuses() {
        for firma in [
            json!({"modellwahl.stufen": "alpha"}),
            json!({"modellwahl.stufen": [{"name": "A", "eintraege": []}]}),
            json!({"modellwahl.nach_preis": "an"}),
            json!({"kosten.preise": []}),
        ] {
            assert_eq!(
                Stufenwahl::lesen(&stand(&firma)),
                Err("ebenen.wert_ungueltig"),
                "{firma}"
            );
        }
    }

    #[test]
    fn a_value_on_a_group_or_a_person_does_not_count() {
        let mut s = Stand::default();
        let mut gruppe = serde_json::Map::new();
        gruppe.insert("modellwahl.stufen".to_owned(), stufen());
        s.werte.gruppen.insert("g-eins".to_owned(), gruppe);
        let w = Stufenwahl::lesen(&s).expect("defaults");
        assert_eq!(w.waehlen("alpha", alle), Err(StufenFehler::Unbekannt));
    }
}
