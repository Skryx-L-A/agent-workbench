use einstellungen::{Einstellungen, Routenart};

use crate::Fehler;
use crate::form::{Startform, harness_art};

/// Checks a start against the settings file: stages 14 to 18 of contract 1.
///
/// # Errors
/// Returns `start.route_unbekannt`, `start.modell_route`, `start.kunde_unbekannt`,
/// `start.harness_route_unvertraeglich` or `start.effort_grenze`, in this order, for the first violated stage.
pub fn pruefen<S: Startform>(
    start: &S,
    einstellungen: &Einstellungen,
) -> Result<Routenart, Fehler> {
    let route = einstellungen
        .route(start.route())
        .ok_or(Fehler::RouteUnbekannt)?;
    if route
        .modell()
        .is_some_and(|modell| modell != start.modell())
    {
        return Err(Fehler::ModellRoute);
    }
    if start
        .kunde()
        .is_some_and(|kunde| einstellungen.kunde(kunde).is_none())
    {
        return Err(Fehler::KundeUnbekannt);
    }
    let art = harness_art(start.harness()).ok_or(Fehler::HarnessUnbekannt)?;
    if art != route.art() {
        return Err(Fehler::HarnessRouteUnvertraeglich);
    }
    let erlaubt = einstellungen.efforts(start.harness(), start.route(), start.modell());
    let in_grenze = match gewaehlt(start, einstellungen) {
        // without a model the CLI sends its own effort: valid only while no effort can be chosen
        _ if start.modell_waehlt_cli() => erlaubt.is_empty(),
        // a left-out effort is checked as what the CLI then sends: valid while no effort can be chosen or that one is allowed
        Some(EFFORT_WEGLASSEN) => erlaubt.is_empty() || erlaubt.contains(&COPILOT_OHNE_OPTION),
        Some(effort) => erlaubt.contains(&effort),
        // the fallback stands for a start without an effort: valid while no effort can be chosen
        None => rueckfall(start.harness())
            .is_none_or(|effort| erlaubt.is_empty() || erlaubt.contains(&effort)),
    };
    if !in_grenze {
        return Err(Fehler::EffortGrenze);
    }
    Ok(art)
}

/// The effort "Lauf starten" passes on to the harness (contract 1, "Effort immer ausdrücklich"; decision of the
/// orchestrator, 28 November 2026): the `effort` of the start; without one the default of the admins for harness, route and
/// model (contract 2, `effort.grenzen[].vorgabe`); without that `none` for `copilot`, and `None` for every other
/// harness. A start without a model (contract 1, "copilot ohne Modell") passes on no effort at all, not even `none`. Reason: without an option the Copilot CLI sends `medium` itself, so the limit must see what is really sent.
/// A start with the effort [`EFFORT_WEGLASSEN`] (contract 1, "Effort weglassen") passes on no effort either.
/// [`pruefen`] checks the same value in stage 18.
#[must_use]
pub fn effort<'a, S: Startform>(start: &'a S, einstellungen: &'a Einstellungen) -> Option<&'a str> {
    if start.modell_waehlt_cli() || start.effort() == Some(EFFORT_WEGLASSEN) {
        return None;
    }
    gewaehlt(start, einstellungen).or_else(|| rueckfall(start.harness()))
}

/// The effort of the line `lauf.harness` (contract 1, "Effort weglassen"): [`EFFORT_WEGLASSEN`] for a start that leaves
/// the effort out, so the line shows the form; otherwise the effort passed on ([`effort`]).
#[must_use]
pub fn effort_angabe<'a, S: Startform>(
    start: &'a S,
    einstellungen: &'a Einstellungen,
) -> Option<&'a str> {
    if start.effort() == Some(EFFORT_WEGLASSEN) {
        return Some(EFFORT_WEGLASSEN);
    }
    effort(start, einstellungen)
}

/// The effort of the start, or else the default of the admins.
fn gewaehlt<'a, S: Startform>(start: &'a S, einstellungen: &'a Einstellungen) -> Option<&'a str> {
    start
        .effort()
        .or_else(|| einstellungen.effort_vorgabe(start.harness(), start.route(), start.modell()))
}

/// The effort of a harness without an effort and without a default: `none` for `copilot`, whose CLI then sends no
/// effort at all (measured with 1.0.88 and 1.0.117).
fn rueckfall(harness: &str) -> Option<&'static str> {
    (harness == "copilot").then_some(COPILOT_RUECKFALL)
}

/// The effort `copilot` gets without an effort and without a default.
pub const COPILOT_RUECKFALL: &str = "none";

/// The value of `effort` that leaves the effort out (contract 1, "Effort weglassen"; decision of the orchestrator,
/// 28.11.2026): only for `copilot` with a model; the argv then carries `--model <modell>` and no `--reasoning-effort`.
/// It is no effort value of any harness, so stage 13a refuses it for every other harness.
pub const EFFORT_WEGLASSEN: &str = "weglassen";

/// The effort the Copilot CLI sends itself without `--reasoning-effort` (contract 1, "Effort weglassen"; decision of the
/// orchestrator, 28.11.2026): `medium`, measured with CLI 1.0.88 and an account (request `reasoning_effort: medium`). Stage 18
/// checks [`EFFORT_WEGLASSEN`] as this value; a new measurement changes it here and in `spec/start/bau-faelle.py`.
pub const COPILOT_OHNE_OPTION: &str = "medium";
