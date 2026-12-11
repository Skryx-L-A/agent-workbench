//! Steps 6d (the grants) to 8 of "Lauf starten" under Windows in the order of contract windows-einschluss ("Ablauf in „Lauf
//! starten“ unter Windows", "Freigaben" and addendum "Vorprobe V1", points 1 and 2): after `projekt_neu` and the profile
//! ([`super::steuer`]) the grants of the project, then the search process (step 7a, [`super::hilfe`]), the model path (step 7b,
//! [`super::modellweg`]) and the argv and the environment of the starter (step 8, [`super::uebergabe`]).
//!
//! The grants come in one call ([`SitzungSystem::ordner_freigeben`], `winsys::freigaben_setzen`): the working folder Modify
//! with inheritance, every program folder RX with inheritance, and the three parent chains (of the working folder, of each
//! program folder and of the folder of the app container) `(RA,S)` without inheritance. Then the grant of window station and
//! desktop ([`SitzungSystem::fenster_freigeben`]), in the thread that starts the starter, before step 8a. Every fault of the
//! grants is 69 `lauf.einschluss_fehlt`, and no helper starts then.
//!
//! This module holds no `unsafe` and no call of the system; every call goes through the trait.

use std::path::Path;

use super::hilfe::HilfeSystem;
use super::steuer::Projekt;
use crate::fehler::Fehler;

/// The places of the system that the environment of the agent names ([`super::uebergabe::Orte`]), owned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plaetze {
    /// The folder of Windows (`winsys::windows_ordner`), never from the environment.
    pub system: String,
    /// The folder of the app container (`winsys::containerordner`, `GetAppContainerFolderPath`).
    pub container: String,
    /// `%LOCALAPPDATA%` of the person (`winsys::lokale_appdaten`).
    pub lokal: String,
}

/// The calls of the system of the grants of step 6d and of the places of step 8.
pub trait SitzungSystem {
    /// Step 6d: the grants of the project for the app container SID `sid` (`winsys::freigaben_setzen`): `arbeitsordner`
    /// Modify with inheritance, each of `programmordner` RX with inheritance, and the parent chains of both and of the folder
    /// of the container `(RA,S)` without inheritance. `false` for every error, also for a SID out of form.
    fn ordner_freigeben(&self, sid: &str, arbeitsordner: &Path, programmordner: &[&Path]) -> bool;

    /// Step 6d, after the folder grants: `READ_CONTROL` on window station and desktop of the session for `sid`
    /// (`winsys::fensterfreigabe_setzen`). `false` for every error.
    fn fenster_freigeben(&self, sid: &str) -> bool;

    /// Step 8: the places of the environment of the agent for the app container `sid`. `None` when one cannot be read.
    fn plaetze(&self, sid: &str) -> Option<Plaetze>;

    /// Step 8, the program of the search tool: whether `pfad` is a regular file, read without following a link, that is no
    /// reparse point of any kind. `false` for every error.
    fn programm_da(&self, pfad: &Path) -> bool;

    /// Step 8, the home of `opencode`: whether anything stands at `pfad`, read without following a link. `false` only when
    /// the system says the entry is missing; every other error counts as an entry (fail closed).
    fn eintrag_da(&self, pfad: &Path) -> bool;
}

/// The harnesses that get the search tool of the session (contract 1, "Programm der Wissenssuche in Schritt 8"); the same
/// three as under Unix (`ablauf::such_mcp_bereit`).
pub const MIT_SUCH_MCP: [&str; 3] = [
    einschluss::HARNESS_PI,
    einschluss::HARNESS_OPENCODE,
    einschluss::HARNESS_COPILOT,
];

/// Step 8, the program of the search tool under Windows: for the harnesses of [`MIT_SUCH_MCP`] `such_mcp` must be there
/// ([`SitzungSystem::programm_da`]). The Windows start has no rule of owner or place for its other programs; a missing one
/// fails when it starts. This check comes before anything is handed over.
///
/// # Errors
/// 69 `lauf.harness_fehlt` when the program is missing.
pub fn such_mcp_pruefen<S: SitzungSystem>(
    sys: &S,
    harness: &str,
    such_mcp: &Path,
) -> Result<(), Fehler> {
    if MIT_SUCH_MCP.contains(&harness) && !sys.programm_da(such_mcp) {
        return Err(Fehler::HarnessFehlt);
    }
    Ok(())
}

/// The folder in the home of `opencode` that it reads even with `OPENCODE_DISABLE_PROJECT_CONFIG=1`:
/// `<folder of the container>\.opencode` ([`einschluss::OPENCODE_HEIM_ORDNER`]); the home is `USERPROFILE`.
#[must_use]
pub fn opencode_heim(container: &str) -> String {
    format!(r"{container}\{}", einschluss::OPENCODE_HEIM_ORDNER)
}

/// Step 8, the home of `opencode` under Windows (contract 1, "Kein zweiter Server mit dem Namen such-mcp"): the folder of the
/// container stays from start to start of the project, and the session can write in it. A `.opencode` there could name a
/// server `such-mcp` of its own, so a start of `opencode` ends when anything stands at [`opencode_heim`]. Other harnesses
/// are not checked.
///
/// # Errors
/// 69 `lauf.einschluss_fehlt` when an entry stands there or cannot be read.
pub fn opencode_heim_pruefen<S: SitzungSystem>(
    sys: &S,
    harness: &str,
    container: &str,
) -> Result<(), Fehler> {
    if harness == einschluss::HARNESS_OPENCODE
        && sys.eintrag_da(Path::new(&opencode_heim(container)))
    {
        return Err(Fehler::EinschlussFehlt);
    }
    Ok(())
}

/// Step 6d, the grants, after `projekt_neu` and the profile: first the folders (`arbeitsordner`, the final path of step 5,
/// and the program folders of the enclosure file), then window station and desktop. The window grant never comes without
/// the folder grants.
///
/// # Errors
/// `lauf.einschluss_fehlt` (69) when either call fails.
pub fn freigaben_setzen<S: SitzungSystem>(
    sys: &S,
    sid: &str,
    arbeitsordner: &str,
    programmordner: &[String],
) -> Result<(), Fehler> {
    let programme: Vec<&Path> = programmordner.iter().map(Path::new).collect();
    if !sys.ordner_freigeben(sid, Path::new(arbeitsordner), &programme) {
        return Err(Fehler::EinschlussFehlt);
    }
    if !sys.fenster_freigeben(sid) {
        return Err(Fehler::EinschlussFehlt);
    }
    Ok(())
}

/// What steps 7a to 8 take from the checked start, the own configuration, the enclosure file and step 6d.
pub struct Eingabe<'a> {
    /// The own configuration of step 3.
    pub konfig: &'a crate::konfig_form::Konfig,
    /// The start file, checked in step 4.
    pub start: &'a start::Startdatei,
    /// The settings of step 3.
    pub einst: &'a einstellungen::Einstellungen,
    /// The route of the start in the settings.
    pub route: &'a einstellungen::Route,
    /// The app container of step 6d.
    pub projekt: &'a Projekt,
    /// The final path of the working folder of step 5, the folder of the starter and of the agent.
    pub arbeitsordner: &'a str,
    /// The program folders of the enclosure file of step 6a, the folders of `PATH`.
    pub programmordner: &'a [String],
}

/// What steps 7a to 8 leave for the start of the starter: its argv and environment, and the two helpers of the session in
/// their jobs, held until the starter ends (dropping a helper ends it). The model path ends before the search process, as
/// after a fault in step 8.
pub struct Gestartet<H> {
    /// The argv of the starter in the form `geerbt`.
    pub argv: Vec<String>,
    /// The environment of the agent.
    pub umgebung: Vec<(String, String)>,
    /// The name of the search pipe of the session; `opencode` gets it in the command of its search tool.
    pub such_pipe: String,
    /// The model path of step 7b.
    pub modellweg: H,
    /// The search process of step 7a.
    pub suche: H,
}

/// Steps 7a, 7b and 8 in order: the search process with the pipe from `zufall` and the SID of step 6d, the ticket of the run,
/// the model path with the route of the start and the ticket, then the argv of the agent and of the starter and the
/// environment with the session port of the model path and the same ticket. The first fault ends the chain; a helper started before it ends then with its job.
///
/// # Errors
/// The codes of [`super::hilfe::suche_starten`] (69 `lauf.suche_fehlt`, `lauf.suche_nicht_bereit`) and of
/// [`super::modellweg::schein_ziehen`] and [`super::modellweg::modellweg_starten`] (69 `lauf.einschluss_fehlt`); in step 8 69 `lauf.harness_fehlt` for a harness
/// without a program in the configuration or without a form under Windows (also `pi`, whose provider file has no place
/// under Windows yet) or without its search tool ([`such_mcp_pruefen`]), and 69 `lauf.einschluss_fehlt` when the places of the
/// system cannot be read or the home of `opencode` holds a `.opencode` ([`opencode_heim_pruefen`]).
pub fn schritte_7a_bis_8<S>(
    sys: &S,
    e: &Eingabe<'_>,
    zufall: Option<&str>,
) -> Result<Gestartet<S::Hilfe>, Fehler>
where
    S: HilfeSystem + SitzungSystem,
{
    use start::Startform;
    let start = e.start;
    let k = e.konfig;
    // step 7a
    let (suche, such_pipe) = super::hilfe::suche_starten(
        sys,
        &super::hilfe::Suche {
            programm: &k.programme.rangkern,
            vault: &k.vault,
            route: start.route(),
            sitzung: start.sitzung(),
            einstellungen: &k.einstellungen,
            protokoll: &k.protokoll,
            paket_sid: &e.projekt.sid,
        },
        zufall,
    )?;
    // The ticket of the run (contract `modellweg`, 17a.3): drawn here once, after step 7a and before step 7b; the same value
    // goes to step 7b and to the environment of step 8, and lives only in memory
    let schein = super::modellweg::schein_ziehen(sys)?;
    // step 7b
    let (modellweg, port) = super::modellweg::modellweg_starten(
        sys,
        &super::modellweg::Modellweg {
            programm: &k.programme.modellweg,
            route: e.route,
            route_name: start.route(),
            start_modell: start.modell(),
            sitzung: start.sitzung(),
            protokoll: &k.protokoll,
            schluessel: k
                .schluessel
                .get(e.route.schluessel())
                .map(std::path::PathBuf::as_path),
            schein: &schein,
        },
    )?;
    // step 8
    let harness = start.harness();
    let effort = start::effort(start, e.einst);
    such_mcp_pruefen(sys, harness, &k.programme.such_mcp)?;
    let programm = k.harness.get(harness).ok_or(Fehler::HarnessFehlt)?;
    let agent = super::uebergabe::agent_argv(&super::uebergabe::Agent {
        harness,
        programm,
        kind: &k.programme.kind,
        modell: start.modell(),
        effort,
    })
    .ok_or(Fehler::HarnessFehlt)?;
    let plaetze = sys.plaetze(&e.projekt.sid).ok_or(Fehler::EinschlussFehlt)?;
    opencode_heim_pruefen(sys, harness, &plaetze.container)?;
    // the search tool of the session: `such-mcp.exe` with the pipe of step 7a (contract such-socket/windows, section 6)
    let such = super::uebergabe::such_befehl(&k.programme.such_mcp, &such_pipe)
        .ok_or(Fehler::HarnessFehlt)?;
    // The folder of the provider file of `pi` has no place under Windows yet (it must be readable by the container and not
    // writable by it): without it `umgebung` gives nothing for `pi`, and the start ends with 69 `lauf.harness_fehlt`.
    let umgebung = super::uebergabe::umgebung(
        harness,
        &super::uebergabe::Orte {
            system: &plaetze.system,
            container: &plaetze.container,
            lokal: &plaetze.lokal,
            programmordner: e.programmordner,
        },
        port,
        start.modell(),
        effort,
        None,
        Some(&such),
        &schein,
    )
    .ok_or(Fehler::HarnessFehlt)?;
    let argv = super::uebergabe::starter_argv(
        &k.programme.kind,
        &e.projekt.name,
        e.arbeitsordner,
        start.sitzung(),
        &[port],
        &agent,
    );
    Ok(Gestartet {
        argv,
        umgebung,
        such_pipe,
        modellweg,
        suche,
    })
}
