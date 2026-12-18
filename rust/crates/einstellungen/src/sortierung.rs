//! Version 3 of contract 2 (addendum 18.12.2026): the optional field `llm_sortierung`, the option "LLM-Sortierung" of the
//! brain search (A138).
//!
//! The field is an object with the switch `an`, the route of the registry `route` and the optional values `tiefe` and
//! `frist_ms`. Absent means off. The field names no model: the model of the route comes from the registry of the service
//! (A13, A29). Every violation maps to a stage that exists already, so the field adds no stage of its own.

use crate::Fehler;
use crate::aufbau::{Befund, kennung, pflicht, unbekannte};
use crate::json::{Wert, feld};
use crate::typen::Route;

const FELDER: [&str; 4] = ["an", "route", "tiefe", "frist_ms"];

/// The default depth: the first 30 hits after the mix go to the route (measured with depth 30, 19.11.2026).
pub const TIEFE_VORGABE: u32 = 30;
/// The smallest depth: one candidate has no order.
pub const TIEFE_MIN: u32 = 2;
/// The largest depth: the search asks every stage for at most 50 hits.
pub const TIEFE_MAX: u32 = 50;
/// The default deadline of one call: 8000 ms (0 of 240 calls above it, 19.11.2026).
pub const FRIST_VORGABE_MS: u64 = 8_000;
/// The shortest deadline.
pub const FRIST_MIN_MS: u64 = 500;
/// The longest deadline: a search waits at most one minute for the order.
pub const FRIST_MAX_MS: u64 = 60_000;

/// The option "LLM-Sortierung" (field `llm_sortierung`, contract 2, version 3, addendum 18.12.2026).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LlmSortierung {
    pub(crate) an: bool,
    pub(crate) route: String,
    pub(crate) tiefe: u32,
    pub(crate) frist_ms: u64,
}

impl LlmSortierung {
    /// Whether the search orders its first hits through the route. `false` keeps the order of the mix.
    #[must_use]
    pub fn an(&self) -> bool {
        self.an
    }

    /// The route of the registry that orders the hits. The model of the route is no value of this file.
    #[must_use]
    pub fn route(&self) -> &str {
        &self.route
    }

    /// The number of hits after the mix that go to the route at most; [`TIEFE_VORGABE`] when absent.
    #[must_use]
    pub fn tiefe(&self) -> u32 {
        self.tiefe
    }

    /// The deadline of one call in milliseconds; [`FRIST_VORGABE_MS`] when absent.
    #[must_use]
    pub fn frist_ms(&self) -> u64 {
        self.frist_ms
    }
}

/// The optional field `llm_sortierung`: stages 3, 5, 6, 8, 9 and 32. Stage 14 needs the routes and is checked by
/// [`querverweise`]. Absent gives `None`: the option is off.
pub(crate) fn feld_lesen(felder: &[(String, Wert)], befund: &mut Befund) -> Option<LlmSortierung> {
    let wert = feld(felder, "llm_sortierung")?;
    let Wert::Objekt(objekt) = wert else {
        befund.melde(Fehler::TypFalsch);
        return None;
    };
    unbekannte(objekt, &FELDER, befund);
    let an = match pflicht(objekt, "an", befund) {
        Some(Wert::Bool(an)) => *an,
        Some(_) => {
            befund.melde(Fehler::TypFalsch);
            false
        }
        None => false,
    };
    let route = kennung(objekt, "route", befund)
        .unwrap_or_default()
        .to_owned();
    let tiefe = zahl(
        objekt,
        "tiefe",
        TIEFE_MIN.into(),
        TIEFE_MAX.into(),
        Fehler::Anzahl,
        befund,
    )
    .and_then(|t| u32::try_from(t).ok())
    .unwrap_or(TIEFE_VORGABE);
    let frist_ms = zahl(
        objekt,
        "frist_ms",
        FRIST_MIN_MS,
        FRIST_MAX_MS,
        Fehler::FristBereich,
        befund,
    )
    .unwrap_or(FRIST_VORGABE_MS);
    Some(LlmSortierung {
        an,
        route,
        tiefe,
        frist_ms,
    })
}

/// An optional integer from `von` to `bis`; outside the range the stage of `bereich`, another type stage 6. `None` when
/// absent or violating the form.
fn zahl(
    felder: &[(String, Wert)],
    name: &str,
    von: u64,
    bis: u64,
    bereich: Fehler,
    befund: &mut Befund,
) -> Option<u64> {
    let Wert::Ganzzahl(text) = feld(felder, name)? else {
        befund.melde(Fehler::TypFalsch);
        return None;
    };
    let wert = text
        .parse::<i128>()
        .ok()
        .and_then(|w| u64::try_from(w).ok())
        .filter(|w| (von..=bis).contains(w));
    if wert.is_none() {
        befund.melde(bereich);
    }
    wert
}

/// Stage 14 of the field: the route must stand in `routen`.
pub(crate) fn querverweise(
    sortierung: Option<&LlmSortierung>,
    routen: &[Route],
    befund: &mut Befund,
) {
    if let Some(s) = sortierung
        && !routen.iter().any(|r| r.schluessel == s.route)
    {
        befund.melde(Fehler::RouteUnbekannt);
    }
}
