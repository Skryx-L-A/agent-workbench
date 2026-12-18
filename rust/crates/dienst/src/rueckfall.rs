//! The fallback of a start by the human (contract `dienst`, Nachtrag "Modellwahl beim Start (28.11.2026)", point 3; contract
//! `modellwahl`, section 5).
//!
//! A start without the mark of a worker (no `orchestrator`) takes in the lagen 1 to 4 of the rule "waehlbar" the first fallback that
//! holds (rule "tragfaehig", point 5): (a) the model of the route, else the one of the start, without an effort, or with the neutral
//! effort when an entry of the limit matches harness and class of the route, after a fixed table per harness; else (b) the first entry
//! of the list that is available and waehlbar with the effort of the fallback and passes stage 18; else the start ends with
//! `modellwahl.kein_waehlbares_modell` and no start file. The service decides before it writes the start file, writes it in the form
//! of the fallback at once and keeps the note for the list. A worker never takes the fallback: its `lauf` gets `--worker` and stops in
//! step 4b.
//!
//! SECURITY, fail closed towards the rules of the admins: the fallback never names the way without a model and never a name with
//! `auto` as a part of its own (`modellwahl::fuehrt_auto`), and the start in the form of the fallback goes through the whole check of
//! contract 1 afterwards (stage 15 `start.modell_route`, stage 18 `start.effort_grenze`); a refusal there is the answer. The fallback
//! runs only with `lauf.modellwahl` and only for a harness that has a list (`copilot`, `pi`, `opencode`), with one exception: a start
//! whose model carries `auto` as a part of its own is a start without a waehlbar model for every harness (point 3a, Nachtrag
//! 29.11.2026): only way (b), else the end. It never goes on as it came.

use einstellungen::Einstellungen;
use modellwahl::{Entscheid, Lage, Verfuegbar, Weg};
use serde_json::{Value, json};
use start::{Startanfrage, Startform};

use crate::starten::{Abgelehnt, start_form, start_pruefen, text_zu};

/// The end of a start by the human without a fallback that holds (point 5): no start file; the note of the lage is the `grund`.
pub(crate) const KEIN_WAEHLBARES_MODELL: &str = "modellwahl.kein_waehlbares_modell";

/// The note of a fallback for the list (field `modellwahl` of the `Sitzungsliste`): the note of contract `modellwahl`, section 5,
/// the way, and whether the model is the choice of the workbench (way (b)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Hinweis {
    pub(crate) code: &'static str,
    pub(crate) weg: Weg,
    pub(crate) werkbank: bool,
}

impl Hinweis {
    /// The field `modellwahl` of an entry of the `Sitzungsliste`: `{"hinweis": <note>, "weg": "ohne_effort" | "neutraler_effort"}`,
    /// with `"wahl": "werkbank"` after way (b).
    pub(crate) fn feld(self) -> Value {
        let mut f = json!({"hinweis": self.code, "weg": self.weg.wort()});
        if self.werkbank {
            f["wahl"] = json!("werkbank");
        }
        f
    }
}

/// Way (a) holds after the fixed table of contract `modellwahl`, section 5, rule "tragfaehig" point 1: `copilot` no (measured 400
/// with CLI 1.0.88), `pi` yes, `opencode` yes. Only a measurement entered in section 8 of that contract changes the row of `copilot`.
pub(crate) fn a_tragfaehig(harness: &str) -> bool {
    matches!(harness, "pi" | "opencode")
}

/// The time of the rule in Unix ms; a clock before 1970 gives the smallest time, so every list is from the future ("nicht
/// geprueft").
pub(crate) fn jetzt_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_millis()).ok())
        .unwrap_or(i64::MIN)
}

/// The list of the harness for the start (`modellwahl::liste_fuer`): for `copilot` the file of the holder below `heim` for the own
/// uid, for `pi` and `opencode` on a local route the measurement of its target. Not under Unix there is no reader: "nicht geprueft".
pub(crate) fn liste(
    harness: &str,
    route: &einstellungen::Route,
    heim: &std::path::Path,
    jetzt: i64,
) -> Option<modellwahl::Liste> {
    // The service passes no key file of the route: it does not hold one. A local server that asks for a key for GET /models
    // stays "nicht geprueft" here (fail closed), as before (contract `modellwahl`, section 3, "Schluessel der Route").
    #[cfg(unix)]
    let liste = modellwahl::liste_fuer(
        harness,
        route,
        heim,
        rustix::process::getuid().as_raw(),
        None,
        jetzt,
    );
    #[cfg(not(unix))]
    let liste = {
        let _ = (harness, route, heim, jetzt);
        None
    };
    liste
}

/// The field `modelle` of a route without a model in `Startwahl` (contract `dienst`, DI12 point 10, Nachtrag 29.11.2026): per harness
/// of the kind of the route whose list is read without a measurement (`copilot`, the file of the holder below `heim`), the names
/// of its list that are waehlbar now (`modellwahl::lage`, lage 5, without an effort), in the order of the list. Never a name with
/// `auto` as a part of its own (the reader never calls one waehlbar). A local server is never asked here: at an open local route
/// (`namen::offen`) `pi` and `opencode` take the names of the last finished measurement of their pair from `gemessen` (Nachtrag
/// 30.11.2026, points 2 and 3); at any other route they have no entry.
pub(crate) fn modelle_der_route(
    route: &einstellungen::Route,
    heim: &std::path::Path,
    gemessen: &crate::namen::Namen,
) -> Value {
    let jetzt = jetzt_ms();
    let offen = crate::namen::offen(route);
    let eintraege: Vec<Value> = crate::starten::HARNESS
        .iter()
        .filter(|(h, _, art)| {
            *art == route.art()
                && modellwahl::anbieter(h).is_some()
                && (offen || !crate::namen::lokal_gemessen(h))
        })
        .map(|(h, _, _)| {
            if crate::namen::lokal_gemessen(h) {
                return json!({"harness": h, "namen": gemessen.namen(route, h, jetzt)});
            }
            let l = liste(h, route, heim, jetzt);
            let namen: Vec<&str> = l
                .as_ref()
                .map(|l| {
                    l.modelle()
                        .iter()
                        .map(modellwahl::Eintrag::modell)
                        .filter(|m| {
                            modellwahl::lage(Some(l), h, Some(m), None, jetzt) == Lage::Waehlbar
                        })
                        .collect()
                })
                .unwrap_or_default();
            json!({"harness": h, "namen": namen})
        })
        .collect();
    json!(eintraege)
}

/// The list of a start and the time of the rule it was read at (the time of the start of a measurement).
#[derive(Debug, Clone)]
pub(crate) struct Gemessen {
    pub(crate) liste: Option<modellwahl::Liste>,
    pub(crate) jetzt: i64,
}

/// The measurement of a local server for the list of a start (Nachtrag "Messung im eigenen Faden (29.11.2026)"): `pi` and `opencode`
/// on a local route with a target. It holds copies of its inputs, so it runs in a thread of its own; the loop decides with its
/// result as it would with a list read in the loop.
#[derive(Debug)]
pub(crate) struct Messung {
    harness: String,
    route: einstellungen::Route,
    heim: std::path::PathBuf,
    jetzt: i64,
}

impl Messung {
    /// The measurement of `harness` at `route` for the names of `Startwahl` (Nachtrag 30.11.2026, point 1), with the time of the
    /// rule now; `None` for a harness without a local measurement or a route without a target.
    pub(crate) fn neu(
        harness: &str,
        route: &einstellungen::Route,
        heim: &std::path::Path,
    ) -> Option<Messung> {
        modellwahl::lokal::Lokal::aus(harness)?;
        route.ziel()?;
        Some(Messung {
            harness: harness.to_owned(),
            route: route.clone(),
            heim: heim.to_path_buf(),
            jetzt: jetzt_ms(),
        })
    }

    /// Measures (`modellwahl::liste_fuer`, up to 2 s per step, two steps).
    pub(crate) fn messen(&self) -> Gemessen {
        Gemessen {
            liste: liste(&self.harness, &self.route, &self.heim, self.jetzt),
            jetzt: self.jetzt,
        }
    }
}

/// The measurement the list of `anfrage` needs, or `None` when the list is read without one (the file of `copilot`) or there is
/// none (a harness without a list, a route the settings do not know, a cloud route of `pi` or `opencode`).
pub(crate) fn messung_fuer(
    anfrage: &Startanfrage,
    einst: &Einstellungen,
    heim: &std::path::Path,
) -> Option<Messung> {
    let harness = anfrage.harness();
    modellwahl::lokal::Lokal::aus(harness)?;
    // only a local route has a target (contract 2: a cloud route with `ziel` is invalid), so the target alone decides
    let route = einst
        .route(anfrage.route())
        .filter(|r| r.ziel().is_some())?;
    Some(Messung {
        harness: harness.to_owned(),
        route: route.clone(),
        heim: heim.to_path_buf(),
        jetzt: jetzt_ms(),
    })
}

/// A matching entry of the limit (contract `modellwahl`, section 5, "Grenze"): an entry of the block `effort` for the harness and for
/// the class of the route or every class, whatever model it names.
fn grenze_passt(einst: &Einstellungen, harness: &str, route: &einstellungen::Route) -> bool {
    einst
        .effort_grenzen()
        .iter()
        .any(|g| g.harness() == harness && g.klasse().is_none_or(|k| k == route.klasse()))
}

/// The effort of the start file of the fallback (version 2): `ohne_effort` leaves it out (`copilot`: the value `weglassen` of
/// contract 1, so the CLI gets no `--reasoning-effort`; `pi` and `opencode`: no effort); `neutraler_effort` gives the neutral effort
/// of the harness explicitly (`none`, `off`; `opencode` has none and gets no entry).
fn effort_von(harness: &str, weg: Weg) -> Value {
    match weg {
        Weg::OhneEffort if harness == "copilot" => json!(start::EFFORT_WEGLASSEN),
        Weg::OhneEffort => Value::Null,
        Weg::NeutralerEffort => {
            modellwahl::neutraler_effort(harness).map_or(Value::Null, |e| json!(e))
        }
    }
}

/// The start structure `start` with `modell` and, in version 2, the effort of the way.
fn in_form(start: &Value, fassung: u8, harness: &str, modell: &str, weg: Weg) -> Value {
    let mut neu = start.clone();
    neu["modell"] = json!(modell);
    if fassung == 2 {
        neu["effort"] = effort_von(harness, weg);
    }
    neu
}

/// The effort the rule "waehlbar" sees for a start: the effort passed on (`start::effort`), and for the form `weglassen` the effort
/// the CLI then sends itself, `start::COPILOT_OHNE_OPTION` (`medium`; contract `modellwahl`, rule "tragfaehig" point 2; contract 1,
/// stage 18 checks the same value).
fn effort_der_regel<'a>(a: &'a Startanfrage, einst: &'a Einstellungen) -> Option<&'a str> {
    if a.effort() == Some(start::EFFORT_WEGLASSEN) {
        return Some(start::COPILOT_OHNE_OPTION);
    }
    start::effort(a, einst)
}

/// Way (b): the first entry of the list in its order that is available, waehlbar with the effort of the fallback and whose start
/// passes the check of contract 1 (stage 18); with a fixed model of the route only that one counts. Never in lage 1.
#[allow(clippy::too_many_arguments)] // the inputs of the rule, each named by the contract
fn werkbank_wahl(
    liste: Option<&modellwahl::Liste>,
    lage: Lage,
    start: &Value,
    fassung: u8,
    harness: &str,
    route: &einstellungen::Route,
    weg: Weg,
    einst: &Einstellungen,
    jetzt: i64,
) -> Option<Value> {
    let l = liste.filter(|_| lage != Lage::NichtGeprueft)?;
    l.modelle()
        .iter()
        .filter(|e| e.verfuegbar() == Verfuegbar::Ja)
        .filter(|e| route.modell().is_none_or(|m| m == e.modell()))
        .find_map(|e| {
            let neu = in_form(start, fassung, harness, e.modell(), weg);
            let a = start_form(&neu).ok()?;
            // the choice of the shared reader with this entry as the only one that counts: never a name with `auto` as a part
            let waehlbar = modellwahl::wahl_der_werkbank(
                Some(l),
                harness,
                Some(e.modell()),
                effort_der_regel(&a, einst),
                jetzt,
            ) == Some(e.modell());
            (waehlbar && start_pruefen(&a, einst).is_ok()).then_some(neu)
        })
}

/// The start in the form of the fallback for the start structure `start` (its form already checked as `anfrage`), or the start
/// as it came with no note (`Ok(None)`), or the end without a fallback that holds (`Err`: `modellwahl.kein_waehlbares_modell`, the
/// note of the lage as `grund`). `heim` is `lauf.modellwahl.heim`. A start without a model (the way of contract 1 without a model),
/// a harness without a list and a route the settings do not know stay as they came; the check of contract 1 decides about them.
/// A start whose model, or whose fallback model (the fixed one of the route), carries `auto` as a part of its own
/// (`modellwahl::fuehrt_auto`) is a start without a waehlbar model, for every harness: way (b), else the end; never way (a) and
/// never as it came (point 3a, Nachtrag 29.11.2026). Version 1 has no field `effort`: only the model changes, and "Lauf starten"
/// passes its own effort on (`copilot`: `none`).
pub(crate) fn entscheiden(
    anfrage: &Startanfrage,
    start: &Value,
    einst: &Einstellungen,
    heim: &std::path::Path,
    gemessen: Option<Gemessen>,
) -> Result<Option<(Value, Hinweis)>, Abgelehnt> {
    let harness = anfrage.harness();
    let modell = (!anfrage.modell_waehlt_cli()).then(|| anfrage.modell());
    // SECURITY, fail closed: a model with `auto` as a part of its own is never waehlbar (contract `modellwahl`, section 4); such a
    // start is one without a waehlbar model, also for a harness without a list, which then has no way (b) and ends
    let ohne_wahl = modell.is_some_and(modellwahl::fuehrt_auto);
    if modellwahl::anbieter(harness).is_none() && !ohne_wahl {
        return Ok(None);
    }
    let Some(route) = einst.route(anfrage.route()) else {
        return Ok(None);
    };
    let Gemessen { liste, jetzt } = gemessen.unwrap_or_else(|| {
        let jetzt = jetzt_ms();
        Gemessen {
            liste: liste(harness, route, heim, jetzt),
            jetzt,
        }
    });
    let lage = modellwahl::lage(
        liste.as_ref(),
        harness,
        modell,
        start::effort(anfrage, einst),
        jetzt,
    );
    let grenze = grenze_passt(einst, harness, route);
    let Entscheid::Rueckfall {
        weg,
        modell,
        hinweis,
    } = modellwahl::entscheiden(lage, false, modell, route.modell(), grenze)
    else {
        return Ok(None);
    };
    // never a model with `auto` as a part (contract `modellwahl`, section 5 (c)): neither the one of the start nor the fixed one of
    // the route takes way (a); way (b) never gives such a name, so a fixed one of the route ends
    let ohne_wahl = ohne_wahl || modellwahl::fuehrt_auto(&modell);
    let fassung = anfrage.fassung();
    let hinweis_von = |werkbank| Hinweis {
        code: hinweis,
        weg,
        werkbank,
    };
    // SECURITY, fail closed (Nachtrag 30.11.2026, point 5): at an open local route "Lauf starten" passes the model of the start
    // without a check, so way (a) holds there only in lage 4 (the model is in the measurement, only the effort does not fit)
    let a_hier = !crate::namen::offen(route) || lage == Lage::EffortNichtWaehlbar;
    if a_tragfaehig(harness) && !ohne_wahl && a_hier {
        return Ok(Some((
            in_form(start, fassung, harness, &modell, weg),
            hinweis_von(false),
        )));
    }
    let wahl = werkbank_wahl(
        liste.as_ref(),
        lage,
        start,
        fassung,
        harness,
        route,
        weg,
        einst,
        jetzt,
    );
    match wahl {
        Some(neu) => Ok(Some((neu, hinweis_von(true)))),
        // SECURITY, fail closed: no fallback holds, so the start ends before anything is written
        None => Err(Abgelehnt {
            grund: hinweis.to_owned(),
            code: KEIN_WAEHLBARES_MODELL.to_owned(),
            text: text_zu(KEIN_WAEHLBARES_MODELL).to_owned(),
        }),
    }
}

/// Whether a start by the human ends without `lauf.modellwahl` (Nachtrag 30.11.2026, point 6): `pi` or `opencode` on an open local
/// route. Without the key there is no measurement and no check, and "Lauf starten" would pass any model of the start (fail closed).
pub(crate) fn ohne_messung_gesperrt(anfrage: &Startanfrage, einst: &Einstellungen) -> bool {
    crate::namen::lokal_gemessen(anfrage.harness())
        && einst
            .route(anfrage.route())
            .is_some_and(crate::namen::offen)
}

/// The result of the fallback for the way of `Starten`: the decision, or the measurement it waits for.
#[derive(Debug)]
pub(crate) enum Vorlauf {
    /// The start (in the form of the fallback or as it came) and the note, or the refusal.
    Fertig(Result<(Startanfrage, Option<Hinweis>), Abgelehnt>),
    /// The list is a measurement of a local server: the loop runs it in a thread and decides with its result.
    Messen(Messung),
}

impl crate::dienst::Dienst {
    /// Points 3 and 5 for the way of `Starten`: a worker (`worker`) and a service without `lauf.modellwahl` keep the start; otherwise
    /// the start in the form of the fallback, checked again with stages 1 to 13 (a refusal is the answer), and its note, or the end
    /// `modellwahl.kein_waehlbares_modell` before any start file. Without `gemessen` a start whose list is a measurement gets
    /// [`Vorlauf::Messen`]; with the result of that measurement (`gemessen`) it decides.
    pub(crate) fn rueckfall(
        &self,
        anfrage: &Startanfrage,
        start: &Value,
        einst: &Einstellungen,
        worker: bool,
        gemessen: Option<Gemessen>,
    ) -> Vorlauf {
        let heim = self
            .cfg
            .lauf
            .as_ref()
            .and_then(|l| l.modellwahl_heim.as_deref());
        if heim.is_none() && !worker && ohne_messung_gesperrt(anfrage, einst) {
            return Vorlauf::Fertig(Err(Abgelehnt {
                grund: "modellwahl.nicht_geprueft".to_owned(),
                code: KEIN_WAEHLBARES_MODELL.to_owned(),
                text: text_zu(KEIN_WAEHLBARES_MODELL).to_owned(),
            }));
        }
        let (Some(heim), false) = (heim, worker) else {
            return Vorlauf::Fertig(Ok((anfrage.clone(), None)));
        };
        let heim = std::path::Path::new(heim);
        if gemessen.is_none()
            && let Some(m) = messung_fuer(anfrage, einst, heim)
        {
            return Vorlauf::Messen(m);
        }
        Vorlauf::Fertig(match entscheiden(anfrage, start, einst, heim, gemessen) {
            Ok(Some((neu, hinweis))) => start_form(&neu).map(|a| (a, Some(hinweis))),
            Ok(None) => Ok((anfrage.clone(), None)),
            Err(a) => Err(a),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Point 5: the fixed table of way (a).
    #[test]
    fn a_ist_tragfaehig_nach_der_tabelle() {
        assert!(!a_tragfaehig("copilot"));
        assert!(a_tragfaehig("pi") && a_tragfaehig("opencode"));
        assert!(!a_tragfaehig("claude"));
    }

    #[test]
    fn der_effort_des_rueckfalls_je_harness_und_weg() {
        assert_eq!(effort_von("copilot", Weg::OhneEffort), json!("weglassen"));
        assert_eq!(effort_von("pi", Weg::OhneEffort), Value::Null);
        assert_eq!(effort_von("opencode", Weg::OhneEffort), Value::Null);
        assert_eq!(effort_von("copilot", Weg::NeutralerEffort), json!("none"));
        assert_eq!(effort_von("pi", Weg::NeutralerEffort), json!("off"));
        assert_eq!(effort_von("opencode", Weg::NeutralerEffort), Value::Null);
    }

    #[test]
    fn das_feld_der_liste() {
        let mut h = Hinweis {
            code: "modellwahl.nicht_geprueft",
            weg: Weg::NeutralerEffort,
            werkbank: false,
        };
        assert_eq!(
            h.feld(),
            json!({"hinweis": "modellwahl.nicht_geprueft", "weg": "neutraler_effort"})
        );
        h.werkbank = true;
        assert_eq!(
            h.feld(),
            json!({"hinweis": "modellwahl.nicht_geprueft", "weg": "neutraler_effort", "wahl": "werkbank"})
        );
    }
}
