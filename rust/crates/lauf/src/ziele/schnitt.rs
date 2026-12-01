//! The intersection rule of the default of the firm for the route table (A45; contract 2, addendum "Vorgabe der Firma"), on
//! every system: the readers of the default differ (`ziele::vorgabe` under Unix through descriptors, `ablauf_win::vorgabe_lesen`
//! under Windows with `verwaltet_oeffnen`), the rule is one.
//!
//! The settings file of the user may only strike routes and targets, never add or change one. Every route of the user
//! must stand in the default under its key with the same kind, class (name and rank), target, switch
//! `eingeschraenktes_token` and, when the default fixes one, the same model. Every network target of it (host, port,
//! kind of access, key binding) must stand at that route of the default, and each of its method and path pairs must
//! stand there at the same target.

use einstellungen::{Einstellungen, Netzziel, Route};

use crate::fehler::Fehler;

/// The intersection rule: every route of the settings of the user `nutzer` against the route with the same key in the
/// default. Striking a route, a target, a path or a key binding holds.
///
/// # Errors
/// `lauf.vorgabe_kaputt` when a route of the default fixes a model that carries `auto` as a part of its own
/// (`modellwahl::fuehrt_auto`; contract 2, "Vorgabe der Firma"; decision of the orchestrator, 29.11.2026): such a default is
/// invalid as a whole, also when the user strikes that route (fail closed). `lauf.vorgabe_route_fremd` when the default
/// has no route of a key of the user; `lauf.vorgabe_route_abweichend` when
/// kind, class (its name or its rank in `klassen`) or target differ, or the default fixes a model the user does not
/// keep; `lauf.vorgabe_schalter` when the switch `eingeschraenktes_token` differs; `lauf.vorgabe_erweitert` when a
/// target of the user is missing at that route of the default, has another kind of access, binds the key where the
/// default does not, or has a method and path pair the default target lacks.
pub fn pruefen(vorgabe: &Einstellungen, nutzer: &Einstellungen) -> Result<(), Fehler> {
    if vorgabe
        .routen()
        .iter()
        .any(|r| r.modell().is_some_and(modellwahl::fuehrt_auto))
    {
        return Err(Fehler::VorgabeKaputt);
    }
    for route in nutzer.routen() {
        let v = vorgabe
            .route(route.schluessel())
            .ok_or(Fehler::VorgabeRouteFremd)?;
        route_pruefen(v, route)?;
    }
    Ok(())
}

/// One route of the user `n` against its route `v` of the default.
fn route_pruefen(v: &Route, n: &Route) -> Result<(), Fehler> {
    let modell_gut = v.modell().is_none_or(|m| n.modell() == Some(m));
    if n.art() != v.art()
        || n.klasse() != v.klasse()
        || n.rang() != v.rang()
        || n.ziel() != v.ziel()
        || !modell_gut
    {
        return Err(Fehler::VorgabeRouteAbweichend);
    }
    if n.eingeschraenktes_token() != v.eingeschraenktes_token() {
        return Err(Fehler::VorgabeSchalter);
    }
    for z in n.netzziele() {
        let gut = v
            .netzziele()
            .iter()
            .find(|vz| gleiches_ziel(z, vz))
            .is_some_and(|vz| innerhalb(z, vz));
        if !gut {
            return Err(Fehler::VorgabeErweitert);
        }
    }
    Ok(())
}

fn gleiches_ziel(nutzer: &Netzziel, vorgabe: &Netzziel) -> bool {
    nutzer.host() == vorgabe.host()
        && nutzer.ist_unterdomaene() == vorgabe.ist_unterdomaene()
        && nutzer.port() == vorgabe.port()
}

/// Whether one target of the user stays inside its counterpart of the default: the same kind of access, a key only
/// where the default binds one (striking the binding narrows the target), and every method and path pair of the user
/// stands at the default target.
fn innerhalb(nutzer: &Netzziel, vorgabe: &Netzziel) -> bool {
    nutzer.zugriff() == vorgabe.zugriff()
        && (!nutzer.schluessel() || vorgabe.schluessel())
        && nutzer.pfade().iter().all(|p| {
            vorgabe
                .pfade()
                .iter()
                .any(|v| v.methode() == p.methode() && v.pfad() == p.pfad())
        })
}
