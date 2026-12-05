//! Steps 4, the lock of `auto`, 4a and 4b of contract 1 ("Ablauf vor dem exec"): the pure checks of the start against the
//! settings, the route and the default of the firm, and the check of the model list of a worker. On every system: the Unix order
//! (`ablauf.rs`) and the Windows order (`ablauf_win.rs`) call the same checks in the same order, and only the readers of the
//! default and the source of the list differ. No check here opens a file, starts a child or touches the folder mark.

use einstellungen::{Einstellungen, Route, Routenart, Ziel};
use start::{Pfadform, Startdatei, Startform};

use crate::fehler::Fehler;
use crate::konfig_form::Konfig;
use crate::ziele::admin::{Bezug, Firmenstand, Tripel};

/// The source of the list of step 4b: the start, its route, the configuration and the time of the choice.
pub type Quelle<'a> = &'a dyn Fn(&Startdatei, &Route, &Konfig, i64) -> Option<modellwahl::Liste>;

/// What steps 4 to 4b give the later steps.
#[derive(Debug)]
pub struct Geprueft {
    /// The start file, read and checked against the settings.
    pub start: Startdatei,
    /// Step 4b: the measured list names more than `off` for the model of the start (contract 1, "Startform `pi` mit
    /// `reasoning`"). Only with a source of the list; without one there is no measurement and the value is `false`.
    pub denkt: bool,
}

/// The entries of `modellklassen` for stage 16a of step 4: the effective selection of the level `firma` in the company
/// default (contract `regelebenen`, section 15.20; this program has no pseudonym, so no group or person narrows it). Without
/// `admin`, without a company default or with wrong rights there is no entry, and the gate keeps its safe default. An
/// invalid company default gives no entry either; step 4b ends that start with `lauf.vorgabe_unsicher` anyway. A value of
/// `modellklassen` that cannot be read blocks every start with a customer (fail closed).
fn modellklassen(admin: Option<Bezug<'_>>) -> Result<Vec<start::Modelleintrag>, ()> {
    let Some(Bezug {
        firma: Firmenstand::Da(stand),
        ..
    }) = admin
    else {
        return Ok(Vec::new());
    };
    let liste = regelebenen::modellklassen::wirksam(stand, None).map_err(|_| ())?;
    Ok(liste
        .into_iter()
        .map(|m| start::Modelleintrag {
            anbieter: m.anbieter,
            modell: m.modell,
            klassen: m.klassen,
            sichere_vorgabe: m.sichere_vorgabe,
        })
        .collect())
}

/// Steps 4, the lock of `auto`, 4a and 4b in this order. `bytes` is the text of the start file (step 2), `pfadform` the path
/// rule of `arbeitsordner` of the system that reads it, `einst` and `konfig` come from step 3. `vorgabe` reads the default of
/// the firm, for every route. `wahl` is the source of the list of step 4b, only for a worker (`None` without `--worker`: no list
/// is read and no clock is asked). `jetzt_ms` is the clock of the choice, asked only with `wahl`. `admin` carries the bytes of
/// the settings file and the state of the company default for the values of the admins ([`crate::ziele::admin::pruefen`]),
/// read by [`crate::ziele::firma`]; both orders pass it, only unit tests of other steps pass `None`, and then the values of
/// the admins are not compared.
///
/// # Errors
/// 65 with the `start.*` code (step 4); 69 `lauf.modell_auto`; 78 `lauf.ziel_fehlt` or 65 `start.schluessel_fehlt` (step 4a);
/// the codes of the reader `vorgabe`, of [`crate::ziele::schnitt::pruefen`] and of [`crate::ziele::admin::pruefen`]; the codes
/// of [`modellwahl_pruefen`]; 70 `lauf.intern` when the route of a checked start is missing.
// eight inputs: the checks of steps 4 to 4b each take one, and the readers stay outside so that the checks open no file
#[allow(clippy::too_many_arguments)]
pub fn pruefen(
    bytes: &[u8],
    pfadform: Pfadform,
    einst: &Einstellungen,
    konfig: &Konfig,
    vorgabe: impl FnOnce() -> Result<Einstellungen, Fehler>,
    admin: Option<Bezug<'_>>,
    wahl: Option<Quelle<'_>>,
    jetzt_ms: impl FnOnce() -> Option<i64>,
) -> Result<Geprueft, Fehler> {
    // step 4
    let start = start::lesen_datei_nach(bytes, pfadform).map_err(Fehler::Start)?;
    let eintraege = modellklassen(admin);
    let art = start::pruefen_mit(&start, einst, eintraege.as_deref().map_err(|&()| ()))
        .map_err(Fehler::Start)?;
    // step 4, lock of auto (contract 1, "Sperre auto"; decision of the orchestrator, 29.11.2026): this program builds the argv
    // of every harness, so no model that carries auto as a part of its own reaches it, whether it came from the start, the
    // settings (stage 15 makes a model of the route the model of the start), the page or the service; before step 4a, so
    // no child and no file exist yet
    if modellwahl::fuehrt_auto(start.modell()) {
        return Err(Fehler::ModellAuto);
    }
    let route = einst.route(start.route()).ok_or(Fehler::Intern)?;
    // step 4a
    ziel_pruefen(art, route, start.modell())?;
    // the route table only from the default of the firm; the user may strike, never add or change (A45)
    let vorgabe = vorgabe()?;
    crate::ziele::schnitt::pruefen(&vorgabe, einst)?;
    // the values of the admins (contract 2, "Vergleich in Schritt 4b"): the list without asking, the efforts of the start and
    // the targets of the telemetry against the Soll of the loader; right after the route table and before the model list
    if let Some(bezug) = admin {
        let tripel = Tripel {
            harness: start.harness(),
            route: start.route(),
            modell: start.modell(),
        };
        crate::ziele::admin::pruefen(bezug, einst, &vorgabe, tripel)?;
    }
    // step 4b, only for a worker: the model and the effort passed on are waehlbar after the list of contract modellwahl;
    // before step 5, so no child and no file exist yet and the folder mark stays untouched
    let denkt = match wahl {
        Some(quelle) => modellwahl_pruefen(&start, einst, route, konfig, jetzt_ms(), quelle)?,
        None => false,
    };
    Ok(Geprueft { start, denkt })
}

/// Step 4b of the model list (contract 1, "Modell oder Effort beim Worker nicht waehlbar"; contract `modellwahl`, section
/// 4): the rule "waehlbar" for the model of the start and the effort passed on, at `jetzt_ms` (`None`: the clock is
/// unusable, so nothing is checked). Returns whether the model thinks ([`modellwahl::Eintrag::denkt`]). No fallback, no
/// other model or effort; no child and no file.
///
/// # Errors
/// 69, `lauf.modellwahl_nicht_geprueft`, `lauf.modell_nicht_waehlbar` or `lauf.effort_nicht_waehlbar`.
pub fn modellwahl_pruefen(
    start: &Startdatei,
    einst: &Einstellungen,
    route: &Route,
    konfig: &Konfig,
    jetzt_ms: Option<i64>,
    quelle: Quelle<'_>,
) -> Result<bool, Fehler> {
    let jetzt = jetzt_ms.ok_or(Fehler::ModellwahlNichtGeprueft)?;
    let liste = quelle(start, route, konfig, jetzt);
    let modell = Some(start.modell()).filter(|m| !m.is_empty());
    match modellwahl::lage(
        liste.as_ref(),
        start.harness(),
        modell,
        start::effort(start, einst),
        jetzt,
    ) {
        modellwahl::Lage::Waehlbar => Ok(liste
            .as_ref()
            .zip(modell)
            .and_then(|(l, m)| l.eintrag(m))
            .is_some_and(modellwahl::Eintrag::denkt)),
        modellwahl::Lage::NichtGeprueft => Err(Fehler::ModellwahlNichtGeprueft),
        modellwahl::Lage::KeineWaehlbar | modellwahl::Lage::ModellNichtWaehlbar => {
            Err(Fehler::ModellNichtWaehlbar)
        }
        modellwahl::Lage::EffortNichtWaehlbar => Err(Fehler::EffortNichtWaehlbar),
    }
}

/// The model of the call at a local route (contract 1, "Lokale Route ohne Modell"; decision of 30.11.2026): the model of
/// the route, and at a route without one the model of the start. `None` when neither names a model: the empty text of a
/// start without a model is no model.
#[must_use]
pub fn lokales_modell<'a>(route: &'a Route, start_modell: &'a str) -> Option<&'a str> {
    route
        .modell()
        .or_else(|| Some(start_modell).filter(|m| !m.is_empty()))
}

/// Step 4a: a local route has `ziel` (stage 18 of contract 2; without it, settings of version 1, 78 `lauf.ziel_fehlt`),
/// and the call has a model ([`lokales_modell`]; without one 65 `start.schluessel_fehlt`, the code step 4 gives a start of
/// `pi` or `opencode` without a model). A cloud route passes. alt: the route had both `ziel` and `modell`.
///
/// # Errors
/// `lauf.ziel_fehlt` or `start.schluessel_fehlt`.
pub fn ziel_pruefen(art: Routenart, route: &Route, start_modell: &str) -> Result<(), Fehler> {
    if art != Routenart::Lokal {
        return Ok(());
    }
    lokal_teile(route, start_modell).map(|_| ())
}

/// Target and model of the call at a local route, or the error of step 4a ([`ziel_pruefen`]).
///
/// # Errors
/// `lauf.ziel_fehlt` or `start.schluessel_fehlt`.
pub fn lokal_teile<'a>(
    route: &'a Route,
    start_modell: &'a str,
) -> Result<(&'a Ziel, &'a str), Fehler> {
    let ziel = route.ziel().ok_or(Fehler::ZielFehlt)?;
    let modell =
        lokales_modell(route, start_modell).ok_or(Fehler::Start(start::Fehler::SchluesselFehlt))?;
    Ok((ziel, modell))
}
