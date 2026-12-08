//! Step 7b of "Lauf starten" under Windows (contract windows-einschluss, step 7b and "Weiterleiter und Sitzungsports"; contract
//! `modellweg`, section 17a.3): the model path of the session in a job of its own, listening itself on its session port, which
//! it names in its ready line `{"bereit":true,"port":<n>}`. There is no forwarder under Windows.
//!
//! Only the local route has a model path under Windows (mode `openai-lokal`). The exit of a cloud route (mode 2) is not built;
//! a cloud route ends in step 7b with 69 (fail closed). The exit will start beside [`modellweg_starten`] as a function of its
//! own through the same start of a helper ([`super::hilfe::starten`] with [`super::hilfe::Bereitform::MitPort`]).

use std::path::Path;

use einstellungen::{Route, Routenart, Schema, Ziel};

use super::hilfe::{Bereitform, HilfeSystem, starten};
use crate::fehler::Fehler;

/// The base address of the local route, as `--ziel` of the model path takes it (the same text as under Unix).
#[must_use]
pub fn ziel_text(ziel: &Ziel) -> String {
    let schema = match ziel.schema() {
        Schema::Http => "http",
        Schema::Https => "https",
    };
    format!("{schema}://{}:{}{}", ziel.host(), ziel.port(), ziel.pfad())
}

/// What step 7b needs from the checked start and the own configuration.
pub struct Modellweg<'a> {
    /// The program of the model path (`programme.modellweg` of `lauf.json`).
    pub programm: &'a Path,
    /// The route of the start file, as the settings name it.
    pub route: &'a Route,
    /// The key of the route in the start file.
    pub route_name: &'a str,
    /// The model of the start file (taken at a local route without a model of its own).
    pub start_modell: &'a str,
    /// The session of the start file.
    pub sitzung: &'a str,
    /// The protocol folder (`protokoll` of `lauf.json`).
    pub protokoll: &'a Path,
    /// The key file of the route (`schluessel` of `lauf.json` for the key of the route), if the configuration names one.
    pub schluessel: Option<&'a Path>,
    /// The ticket of the run ([`schein_ziehen`]), for `WB_MODELLWEG_SCHEIN` of the check part; never in argv.
    pub schein: &'a str,
}

/// The ticket of the run (contract `modellweg`, 17a.3, "Herkunft des Scheins"): drawn once per run from 32 bytes of
/// randomness of the system ([`HilfeSystem::schein_zufall`]) and held only in memory. The model path gets it in
/// `WB_MODELLWEG_SCHEIN` ([`modellweg_starten`]), the harness in its variables ([`super::uebergabe::umgebung`]).
///
/// # Errors
/// `lauf.einschluss_fehlt` (69) when the system gives no randomness: without a ticket the check part refuses every request.
pub fn schein_ziehen<S: HilfeSystem>(sys: &S) -> Result<String, Fehler> {
    let zufall = sys.schein_zufall().ok_or(Fehler::EinschlussFehlt)?;
    Ok(crate::schein::aus_zufall(&zufall))
}

/// The arguments of the model path in mode `openai-lokal` under Windows (contract `modellweg`, section 4, and 17a.3): the Unix
/// form without `--socket` and `--socket-rechte`. `None` without target, model or key file (the same check as step 4a), and
/// for every route that is not local.
#[must_use]
pub fn modellweg_argumente(m: &Modellweg<'_>) -> Option<Vec<String>> {
    if m.route.art() != Routenart::Lokal {
        return None;
    }
    let (ziel, modell) = crate::route_pruefung::lokal_teile(m.route, m.start_modell).ok()?;
    let schluessel = m.schluessel?;
    let text = |p: &Path| p.to_string_lossy().into_owned();
    Some(vec![
        "--betriebsart".to_owned(),
        "openai-lokal".to_owned(),
        "--sitzung".to_owned(),
        m.sitzung.to_owned(),
        "--route".to_owned(),
        m.route_name.to_owned(),
        "--protokoll".to_owned(),
        text(m.protokoll),
        "--ziel".to_owned(),
        ziel_text(ziel),
        "--modell".to_owned(),
        modell.to_owned(),
        "--schluessel-datei".to_owned(),
        text(schluessel),
    ])
}

/// Step 7b: the model path in its job with the ticket of the run in `WB_MODELLWEG_SCHEIN`, ready with its session port within
/// 10 s. Returns the helper and the port.
///
/// # Errors
/// `lauf.einschluss_fehlt` (69) for every fault (contract windows-einschluss, step 7b): a cloud route (the exit is not built),
/// a route without target, model or key file, a ticket out of form, a missing program, no ready line with a port.
pub fn modellweg_starten<S: HilfeSystem>(
    sys: &S,
    m: &Modellweg<'_>,
) -> Result<(S::Hilfe, u16), Fehler> {
    let args = modellweg_argumente(m).ok_or(Fehler::EinschlussFehlt)?;
    let umgebung = crate::schein::modellweg_umgebung(m.schein).ok_or(Fehler::EinschlussFehlt)?;
    let g = starten(sys, m.programm, &args, &umgebung, Bereitform::MitPort)
        .map_err(|_| Fehler::EinschlussFehlt)?;
    let port = g.port.ok_or(Fehler::EinschlussFehlt)?;
    Ok((g.hilfe, port))
}

#[cfg(test)]
mod tests;
