//! Steps 6d (the grants) to 8 of "Lauf starten" under Windows in the order of contract windows-einschluss ("Ablauf in „Lauf
//! starten“ unter Windows", "Freigaben" and addendum "Vorprobe V1", points 1 and 2): after `projekt_neu` and the profile
//! ([`super::steuer`]) the grants of the project, then the search process (step 7a, [`super::hilfe`]), the model path (step 7b,
//! [`super::modellweg`]) and the argv and the environment of the starter (step 8, [`super::uebergabe`]).
//!
//! The grants come in one call ([`SitzungSystem::ordner_freigeben`], `winsys::freigaben_setzen`): the working folder Modify
//! with inheritance and the parent chains of the working folder and of the folder of the app container `(RA,S)` without
//! inheritance; every program folder and every parent only its chain needs are checked and never written; the certificate
//! stores of the person get `KEY_READ` for the container (an error there is 69 `lauf.einschluss_fehlt` with `os=`). Then the grant of
//! window station and desktop ([`SitzungSystem::fenster_freigeben`]), in the thread that starts the starter, before step 8a.
//! A checked folder the container may not use is 69 `lauf.programmordner_gesperrt`, every other fault of the grants 69
//! `lauf.einschluss_fehlt`, and no helper starts then. Stand bis 11.12.2026: every program folder got RX with inheritance,
//! the parents of its chain `(RA,S)`, and every fault of the grants was 69 `lauf.einschluss_fehlt`.
//!
//! This module holds no `unsafe` and no call of the system; every call goes through the trait.

use std::path::Path;

use super::hilfe::HilfeSystem;
use super::steuer::Projekt;
use crate::fehler::{Fehler, Schritt};

/// The places of the system that the environment of the agent names ([`super::uebergabe::Orte`]), owned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plaetze {
    /// The folder of Windows (`winsys::windows_ordner`), never from the environment.
    pub system: String,
    /// The folder of the app container (`winsys::containerordner`, `GetAppContainerFolderPath`).
    pub container: String,
    /// `%LOCALAPPDATA%` of the person (`winsys::lokale_appdaten`).
    pub lokal: String,
    /// The path of the own program (`std::env::current_exe`, `GetModuleFileNameW`), never from the environment: the product
    /// folder of the folder `lib\rg` at the front of `PATH` hangs off it ([`super::uebergabe::rg_ordner`]).
    pub programm: String,
}

/// The calls of the system of the grants of step 6d and of the places of step 8.
pub trait SitzungSystem {
    /// Step 6d: the grants of the project for the app container SID `sid` (`winsys::freigaben_setzen`): `arbeitsordner`
    /// Modify with inheritance, each of `leseordner` RX with inheritance, and the parent chains of them and of the folder of
    /// the container `(RA,S)` without inheritance; each of `programmordner` and every parent only its chain needs are checked
    /// and never written; then `KEY_READ` with inheritance on the certificate stores of the person (contract
    /// windows-einschluss, addendum "Zertifikatsspeicher der Person"). Step 6d passes no reading folder; step 8 passes `konfig` ([`harnessordner_anlegen`]). Stand bis
    /// 11.12.2026: each of `programmordner` got RX with inheritance, and `false` stood for every error; `konfig` went as a
    /// program folder.
    ///
    /// # Errors
    /// [`Fehler::ProgrammordnerGesperrt`] when the container does not get its rights on a checked folder
    /// (`winsys::Fehler::NichtFreigegeben`); [`Fehler::EinschlussFehlt`] for every other error, also for a SID out of form.
    fn ordner_freigeben(
        &self,
        sid: &str,
        arbeitsordner: &Path,
        programmordner: &[&Path],
        leseordner: &[&Path],
    ) -> Result<(), Fehler>;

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

    /// Step 8, `pi`: the sha256 in lower-case hex of the file `pfad`, opened without following a reparse point and checked on
    /// the open handle to be a regular file; at most `crate::gate::HUELLE_MAX` bytes. `None` for every error.
    fn summe(&self, pfad: &Path) -> Option<String>;

    /// Step 8, `opencode`: opens the program `pfad` for reading, without following a reparse point and with the share mode
    /// read only, so nobody may write, rename or delete it while it is open; checks on the open handle that it is a regular
    /// file of at most `crate::gate::OPENCODE_MAX` bytes, and gives the open file with the sha256 of exactly that handle in
    /// lower-case hex (`winsys::sha256_strom`). `None` for every error.
    fn programm_oeffnen(&self, pfad: &Path) -> Option<(Programmgriff, String)>;

    /// Step 8, `pi` and `opencode`: makes the session folder `pfad` new, never over an existing entry, with the own user as owner and only
    /// entry (`winsys::eigen_anlegen`), and checks on the open handle that no folder on its way is redirected
    /// (`winsys::nicht_umgelenkt`).
    fn sitzungsordner_anlegen(&self, pfad: &Path) -> Anlage;

    /// Step 8: makes the hold file `pfad` ([`HALTEDATEI`]) in the new session folder, never over an existing entry, with the own
    /// user as owner and only entry (`winsys::eigen_anlegen`), and gives it open: the handle reads and writes and shares only
    /// reading, never writing or deletion, and is not inherited. `None` for every error.
    fn halter_anlegen(&self, pfad: &Path) -> Option<Haltegriff>;

    /// The match of [`verwaiste_raeumen`]: opens the hold file `pfad` for reading with no sharing at all and without following
    /// a reparse point, and closes it again at once ([`Haltezustand`]).
    fn halter_pruefen(&self, pfad: &Path) -> Haltezustand;

    /// The match of [`verwaiste_raeumen`]: the names of the entries of the folder `pfad`, without `.` and `..` and without names
    /// that are not Unicode. `None` when the folder cannot be read.
    fn sitzungsordner_namen(&self, pfad: &Path) -> Option<Vec<String>>;

    /// Step 8, `pi` and `opencode`: makes the folder `pfad` (`inhalt` `None`) or the file `pfad` with the bytes `inhalt`, new, never over an
    /// existing entry, with the own user as owner and the app container `sid` as its only reader
    /// (`winsys::eigen_anlegen_mit_leser`): the container reads, and never writes, deletes, renames or changes the list.
    /// `false` for every error.
    fn leser_anlegen(&self, pfad: &Path, sid: &str, inhalt: Option<&[u8]>) -> bool;

    /// Step 8, `pi`: makes the folder `konfig` at `pfad` new, never over an existing entry, with the own user as owner and the
    /// app container `sid` as its only reader that may also make folders in it and remove them again
    /// (`winsys::eigen_anlegen_mit_unterordnern`): the lock folders `<name>.lock` of `pi`. The container never adds a file to
    /// the folder, and never writes, deletes or renames an entry it did not make. `false` for every error.
    fn konfig_anlegen(&self, pfad: &Path, sid: &str) -> bool;

    /// Step 8, `opencode`: makes the folder `pfad` new, never over an existing entry, with the own user as owner and the app
    /// container `sid` as a writer (`winsys::eigen_anlegen_mit_schreiber`): the container adds files and folders and changes and
    /// removes what it made, and never deletes or renames an entry it did not make, or changes the list. `false` for every error.
    fn schreiber_anlegen(&self, pfad: &Path, sid: &str) -> bool;

    /// Step 8, the cache of `opencode`: whether `pfad` is missing, or an empty folder that is no reparse point, read without
    /// following a link. `false` for every other state and for every error (fail closed).
    fn leer_oder_fehlt(&self, pfad: &Path) -> bool;

    /// Removes the file or the empty folder `pfad`, best effort, never recursive and never through a reparse point.
    fn entfernen(&self, pfad: &Path);

    /// Removes the session folder `pfad` with everything below it (`winsys::besessen_loeschen`): only through handles, only when
    /// the own user owns it with a protected list and it is not redirected (the grants give it an entry of the capability of the
    /// app container, so it is no own folder in the sense of `winsys::eigen_loeschen`); every entry below is opened relative to
    /// the handle of its folder, and a reparse point below goes as itself, never its target. `false` when the removal failed and
    /// something may be left.
    fn sitzung_entfernen(&self, pfad: &Path) -> bool;

    /// Writes one line on standard error that the session folder `pfad` stays (best effort).
    fn rest_melden(&self, pfad: &Path);
}

/// What making the session folder of step 8 gives ([`SitzungSystem::sitzungsordner_anlegen`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anlage {
    /// The folder is new.
    Neu,
    /// An entry stands at the path already: 73 `lauf.sitzung_belegt`, as under Unix.
    Besteht,
    /// The folder came into being, but a folder on its way is redirected: 69 `lauf.einschluss_fehlt`.
    Umgelenkt,
    /// Every other error: 70 `lauf.intern`.
    Fehler,
}

/// The name of the folder of the files of the harness in the session folder, as under Unix (`<sitzungen>/<sitzung>/konfig`).
pub const KONFIG_ORDNER: &str = "konfig";
/// The provider file of `pi` in [`KONFIG_ORDNER`], read by `pi` from `PI_CODING_AGENT_DIR`.
pub const PI_ANBIETER_DATEI: &str = "models.json";
/// The MCP file of `pi` in [`KONFIG_ORDNER`], read by `pi` from `PI_CODING_AGENT_DIR`.
pub const PI_MCP_DATEI: &str = "mcp.json";

/// The hold file in the session folder (`<sitzungen>\<sitzung>\lauf.halt`): the start makes it right after the session folder and
/// holds it open, sharing neither writing nor deletion, until it removes the folder or ends ([`SitzungSystem::halter_anlegen`]).
/// The system closes the handle with the end of the process, also a hard one; a later start that can open the file with no
/// sharing at all knows that the start of that folder has ended ([`verwaiste_raeumen`]). The container has no entry on it.
pub const HALTEDATEI: &str = "lauf.halt";

/// The hold file of a session folder, open while the start runs ([`HALTEDATEI`]); dropping it closes the handle.
#[derive(Debug)]
pub struct Haltegriff {
    /// The open file; it is only held, never read or written.
    _datei: Option<std::fs::File>,
}

impl Haltegriff {
    /// The hold of the open file `datei`.
    #[must_use]
    pub fn offen(datei: std::fs::File) -> Self {
        Self {
            _datei: Some(datei),
        }
    }

    /// A hold without a file, for the stand-ins of the tests.
    #[cfg(test)]
    #[must_use]
    pub fn attrappe() -> Self {
        Self { _datei: None }
    }
}

/// What the check of the hold file of a session folder found ([`SitzungSystem::halter_pruefen`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Haltezustand {
    /// The file opened for reading with no sharing at all, is a regular file and no reparse point: no handle is open on it, so
    /// the start that made it has ended.
    Tot,
    /// The open failed with a sharing violation: a start holds the file.
    Belegt,
    /// Every other result: the file is missing, is no regular file or a reparse point, or another error (fail closed).
    Unklar,
}

/// The entries a start of `pi` or `opencode` made under `<sitzungen>`, in the order they were made; [`raeumen`] removes them
/// backwards. The hold file ([`HALTEDATEI`]) is no part: it goes with the session folder once its hold is closed.
#[derive(Debug)]
pub struct Harnessordner {
    /// The folder of the files: `PI_CODING_AGENT_DIR` of `pi`, `XDG_CONFIG_HOME` of `opencode`.
    pub konfig: String,
    /// The entries made, first the session folder.
    pub teile: Vec<String>,
    /// The open hold file of the session folder; [`raeumen`] closes it first. `None` once closed, and for a folder of an ended
    /// start ([`verwaiste_raeumen`]).
    pub halter: std::cell::RefCell<Option<Haltegriff>>,
}

/// Closes the hold of `h` ([`HALTEDATEI`]), then removes the entries of `h` backwards (files, then [`KONFIG_ORDNER`], then the session folder), then the session folder with
/// what is left below it ([`SitzungSystem::sitzung_entfernen`]): the folders the container made in a `konfig` with lock folders
/// keep `konfig` and the session folder otherwise. A fault of a removal changes no code; when the removal of the session folder
/// fails, its line goes to standard error ([`rest_melden`]). After a fault in step 8 once the session folder exists (no process of
/// the container ran yet), and after the end of the starter only when no process of the job of the run can live any more
/// (`uebergabe::uebergeben`).
pub fn raeumen<S: SitzungSystem>(sys: &S, h: &Harnessordner) {
    // the hold closes first: a file held without shared deletion cannot go, and the folder with it
    drop(h.halter.take());
    for t in h.teile.iter().rev() {
        sys.entfernen(Path::new(t));
    }
    if let Some(sitzung) = h.teile.first()
        && !sys.sitzung_entfernen(Path::new(sitzung))
    {
        sys.rest_melden(Path::new(sitzung));
    }
}

/// The session folder of `h` stays: after the end of the starter while a process of the job of the run may still live, or when
/// its removal failed ([`raeumen`]). One line on standard error names it ([`SitzungSystem::rest_melden`]); the code of the start
/// stays.
pub fn rest_melden<S: SitzungSystem>(sys: &S, h: &Harnessordner) {
    if let Some(sitzung) = h.teile.first() {
        sys.rest_melden(Path::new(sitzung));
    }
}

/// Whether `name` has the form of a session (`^[a-z0-9][a-z0-9._-]{0,63}$`, as the start file and the starter take it); the
/// folder of the exit of a cloud route (`<sitzung>+ausgang`, [`super::modellweg`]) and every other entry have another form.
#[must_use]
pub fn sitzungsname(name: &str) -> bool {
    let b = name.as_bytes();
    let erlaubt = |c: &u8| c.is_ascii_lowercase() || c.is_ascii_digit();
    b.first().is_some_and(erlaubt)
        && b.len() <= 64
        && b.iter()
            .all(|c| erlaubt(c) || matches!(*c, b'.' | b'_' | b'-'))
}

/// The match at each start (decision of the orchestrator, 13.12.2026): removes every session folder below `sitzungen` whose start
/// has ended without removing it (a hard end of `lauf`): only an entry with the form of a session ([`sitzungsname`]) counts, and
/// only when its hold file opens with no sharing at all ([`Haltezustand::Tot`]); then [`raeumen`] removes the folder with all
/// below it, or names it on standard error when that fails. A held file ([`Haltezustand::Belegt`]) is a start that runs, and
/// its folder stays without a line. Every other state ([`Haltezustand::Unklar`]: no hold file, a reparse point, another error)
/// leaves the folder and names it on standard error (fail closed). A folder that cannot be listed changes nothing. Once the
/// hold of a start is closed no process of its run lives any more: the starter and the agent lie in the job of that start,
/// which closes with it ([`super::uebergabe::StarterSystem::starter_starten`]).
pub fn verwaiste_raeumen<S: SitzungSystem>(sys: &S, sitzungen: &Path) {
    let (Some(namen), Some(wurzel)) = (sys.sitzungsordner_namen(sitzungen), sitzungen.to_str())
    else {
        return;
    };
    for name in namen.iter().filter(|n| sitzungsname(n)) {
        let ordner = format!(r"{wurzel}\{name}");
        match sys.halter_pruefen(Path::new(&format!(r"{ordner}\{HALTEDATEI}"))) {
            Haltezustand::Tot => raeumen(
                sys,
                &Harnessordner {
                    konfig: format!(r"{ordner}\{KONFIG_ORDNER}"),
                    teile: vec![ordner],
                    halter: std::cell::RefCell::new(None),
                },
            ),
            Haltezustand::Belegt => {}
            Haltezustand::Unklar => sys.rest_melden(Path::new(&ordner)),
        }
    }
}

/// The line of [`rest_melden`] for the session folder `pfad`, with LF.
#[must_use]
pub fn rest_zeile(pfad: &Path) -> String {
    format!("lauf: session folder stays: {}\n", pfad.display())
}

/// The program of `opencode`, held open from its check ([`opencode_fassung_pruefen`]) to the end of the start: while the handle
/// is open, nobody may write, rename or delete the file (share mode read only), so the starter starts the file that was checked
/// (decision of the orchestrator, 13.12.2026).
#[derive(Debug)]
pub struct Programmgriff {
    /// The open file; it is only held, never read again, and closes when the hold ends.
    _datei: Option<std::fs::File>,
}

impl Programmgriff {
    /// The hold of the open file `datei`.
    #[must_use]
    pub fn offen(datei: std::fs::File) -> Self {
        Self {
            _datei: Some(datei),
        }
    }

    /// A hold without a file, for the stand-ins of the tests.
    #[cfg(test)]
    #[must_use]
    pub fn attrappe() -> Self {
        Self { _datei: None }
    }
}

/// Step 8, the fixed version of `opencode` under Windows (contract 1, section opencode; decision of the orchestrator,
/// 13.12.2026): the program `programm` of the configuration, opened once ([`SitzungSystem::programm_oeffnen`]), must have the
/// sha256 `crate::gate::OPENCODE_WINDOWS_SHA256`. The open file comes back and stays open up to the end of the start, so the
/// file that was checked is the file the starter starts. Every other harness: no check, `None`.
///
/// # Errors
/// 69 `lauf.harness_fehlt` (`schritt=8.opencode_fassung`) when the program cannot be opened or read, is no regular file, is
/// larger than the limit or has another sha256.
pub fn opencode_fassung_pruefen<S: SitzungSystem>(
    sys: &S,
    harness: &str,
    programm: &Path,
) -> Result<Option<Programmgriff>, Fehler> {
    if harness != einschluss::HARNESS_OPENCODE {
        return Ok(None);
    }
    match sys.programm_oeffnen(programm) {
        Some((griff, summe)) if summe == crate::gate::OPENCODE_WINDOWS_SHA256 => Ok(Some(griff)),
        _ => Err(Fehler::HarnessFehlt.im_schritt(Schritt::OpencodeFassung)),
    }
}

/// Step 8, the gate of `pi` under Windows (contract `gate`, section 8; contract 1, "Einrichtung des Gate"): the gate program
/// ([`super::uebergabe::gate_programm`]) and the shell ([`super::uebergabe::pi_huelle`]) of the product folder must be
/// regular files without a reparse point, and the shell must have the sha256 `crate::gate::PI_HUELLE_SHA256`. The recall shell
/// is fail-safe: `true` only when it is such a file with the sha256 `crate::gate::PI_RECALL_SHA256`. Every other harness: no
/// check, `false`.
///
/// # Errors
/// 69 `lauf.harness_fehlt` when the gate program or the shell fails the check (A165).
pub fn pi_gate_pruefen<S: SitzungSystem>(
    sys: &S,
    harness: &str,
    kind: &Path,
) -> Result<bool, Fehler> {
    use super::uebergabe::{gate_programm, pi_huelle, pi_recall};
    if harness != einschluss::HARNESS_PI {
        return Ok(false);
    }
    let gut = |pfad: &str, summe: &str| {
        let p = Path::new(pfad);
        sys.programm_da(p) && sys.summe(p).is_some_and(|s| s == summe)
    };
    let programm = gate_programm(kind).ok_or(Fehler::HarnessFehlt)?;
    let huelle = pi_huelle(kind).ok_or(Fehler::HarnessFehlt)?;
    if !sys.programm_da(Path::new(&programm)) || !gut(&huelle, crate::gate::PI_HUELLE_SHA256) {
        return Err(Fehler::HarnessFehlt);
    }
    Ok(pi_recall(kind).is_some_and(|r| gut(&r, crate::gate::PI_RECALL_SHA256)))
}

/// Step 8, the folder `konfig` of the session for `pi` and `opencode` ([`harnessordner_anlegen`]): for `pi` its provider file
/// with the session port `port` and its MCP file with the search tool `such`; for both the entries of the protection of their
/// configuration (`crate::harness::konfigschutz`), in a folder of the session outside the folder of the container, read-only
/// for the container. Every other harness: nothing, `None`.
///
/// # Errors
/// 69 `lauf.harness_fehlt` when a file has no text; the codes of [`harnessordner_anlegen`].
pub fn harness_dateien<S: SitzungSystem>(
    sys: &S,
    e: &Eingabe<'_>,
    port: u16,
    such: &[String],
) -> Result<Option<Harnessordner>, Fehler> {
    use start::Startform;
    let harness = e.start.harness();
    let dateien: Vec<(&str, String)> = match harness {
        einschluss::HARNESS_PI => vec![
            (
                PI_ANBIETER_DATEI,
                super::uebergabe::pi_anbieter(e.start.modell(), e.denkt, port)
                    .ok_or(Fehler::HarnessFehlt)?,
            ),
            (
                PI_MCP_DATEI,
                super::uebergabe::pi_mcp(such).ok_or(Fehler::HarnessFehlt)?,
            ),
        ],
        einschluss::HARNESS_OPENCODE => Vec::new(),
        _ => return Ok(None),
    };
    harnessordner_anlegen(
        sys,
        &HarnessDateien {
            harness,
            sitzungen: &e.konfig.sitzungen,
            sitzung: e.start.sitzung(),
            sid: &e.projekt.sid,
            dateien: &dateien,
            arbeitsordner: e.arbeitsordner,
            programmordner: e.programmordner,
        },
    )
    .map(Some)
}

/// The session folder `<sitzungen>\<sitzung>` of a harness and its folder `konfig` in it. `None` when `sitzungen` is no text.
#[must_use]
pub fn sitzung_orte(sitzungen: &Path, sitzung: &str) -> Option<(String, String)> {
    let ordner = format!(r"{}\{sitzung}", sitzungen.to_str()?);
    let konfig = format!(r"{ordner}\{KONFIG_ORDNER}");
    Some((ordner, konfig))
}

/// The folder `konfig` of a `pi` start ([`sitzung_orte`], the same as in [`harnessordner_anlegen`]), named in the options of
/// Bun; `None` for every other harness.
///
/// # Errors
/// 70 `lauf.intern` when `sitzungen` is no text.
fn pi_konfig(harness: &str, sitzungen: &Path, sitzung: &str) -> Result<Option<String>, Fehler> {
    if harness != einschluss::HARNESS_PI {
        return Ok(None);
    }
    sitzung_orte(sitzungen, sitzung)
        .map(|(_, k)| Some(k))
        .ok_or(Fehler::Intern)
}

/// What step 8 writes for a harness and where.
pub struct HarnessDateien<'a> {
    /// The harness of the start file; its entry of `crate::harness::konfigschutz` adds empty files and folders.
    pub harness: &'a str,
    /// `sitzungen` of the own configuration.
    pub sitzungen: &'a Path,
    /// The session of the start file.
    pub sitzung: &'a str,
    /// The app container SID of step 6d, the reader of the files.
    pub sid: &'a str,
    /// The files of the harness in `konfig`, `(name, text)`: for `pi` the provider file
    /// ([`super::uebergabe::pi_anbieter`]) and the MCP file ([`super::uebergabe::pi_mcp`]).
    pub dateien: &'a [(&'a str, String)],
    /// The working folder of step 6d.
    pub arbeitsordner: &'a str,
    /// The program folders of step 6d.
    pub programmordner: &'a [String],
}

/// Step 8, the folder of the files of a harness under Windows (contract 1, "pi unter Windows: Anbieterdatei und
/// Suchwerkzeug", "rg aus dem Produkt", "konfig von pi", "Konfigurationsorte unter Windows"): the session folder
/// `<sitzungen>\<sitzung>` for the own user alone, then `konfig` in it, the files of the harness, the files of its protection,
/// its empty folders, its placeholder folders and its placeholder files in that, in this order (a placeholder file may lie in
/// a placeholder folder), each with the app container as its only reader ([`SitzungSystem::leser_anlegen`]). For a harness
/// with lock folders (`sperrordner`, `pi`) `konfig` itself lets the container make folders in it and remove them again
/// ([`SitzungSystem::konfig_anlegen`]); for every other harness it is read-only like its contents. The folder lies outside the
/// folder of the container, so the agent reads the files and cannot change, replace, rename or add any. Then the grants once
/// more with `konfig` as a reading folder ([`SitzungSystem::ordner_freigeben`]): RX with inheritance for the container on
/// `konfig` and `(RA,S)` for the capability on its parents, written like the work folder, since `konfig` is a folder of the
/// person in its own profile and no program folder. A fault after the session folder exists removes what was made
/// ([`raeumen`]).
///
/// # Errors
/// 73 `lauf.sitzung_belegt` when the session folder stands already; 69 `lauf.einschluss_fehlt` when it is redirected or the
/// grants fail, 69 `lauf.programmordner_gesperrt` when the container does not get its rights on a program folder; 70
/// `lauf.intern` for every other fault of making an entry.
pub fn harnessordner_anlegen<S: SitzungSystem>(
    sys: &S,
    d: &HarnessDateien<'_>,
) -> Result<Harnessordner, Fehler> {
    let (sitzung, konfig) = sitzung_orte(d.sitzungen, d.sitzung).ok_or(Fehler::Intern)?;
    match sys.sitzungsordner_anlegen(Path::new(&sitzung)) {
        Anlage::Neu => {}
        Anlage::Besteht => return Err(Fehler::SitzungBelegt),
        Anlage::Umgelenkt => return Err(Fehler::EinschlussFehlt),
        Anlage::Fehler => return Err(Fehler::Intern),
    }
    // the hold file first, before anything else in the folder: without it a hard end would leave a folder no later start may
    // remove ([`verwaiste_raeumen`]), so the start ends here (fail closed)
    let halter = sys.halter_anlegen(Path::new(&format!(r"{sitzung}\{HALTEDATEI}")));
    let ohne_halter = halter.is_none();
    let mut h = Harnessordner {
        konfig: konfig.clone(),
        teile: vec![sitzung],
        halter: std::cell::RefCell::new(halter),
    };
    if ohne_halter {
        raeumen(sys, &h);
        return Err(Fehler::Intern);
    }
    let schutz = crate::harness::konfigschutz(d.harness);
    let mut weiter = || -> Result<(), Fehler> {
        let angelegt = if schutz.is_some_and(|s| s.sperrordner) {
            sys.konfig_anlegen(Path::new(&konfig), d.sid)
        } else {
            sys.leser_anlegen(Path::new(&konfig), d.sid, None)
        };
        if !angelegt {
            return Err(Fehler::Intern);
        }
        h.teile.push(konfig.clone());
        let schutz_dateien = schutz
            .into_iter()
            .flat_map(|s| s.dateien.iter())
            .map(|(name, _, inhalt)| (*name, Some(inhalt.as_bytes())));
        let platzhalter = schutz
            .into_iter()
            .flat_map(|s| s.platzhalter.iter())
            .map(|(name, inhalt)| (*name, Some(inhalt.as_bytes())));
        let leere_ordner = schutz
            .into_iter()
            .flat_map(|s| s.leere_ordner.iter())
            .map(|(name, _)| (*name, None));
        let platzhalter_ordner = schutz
            .into_iter()
            .flat_map(|s| s.platzhalter_ordner.iter())
            .map(|name| (*name, None));
        for (name, inhalt) in d
            .dateien
            .iter()
            .map(|(name, text)| (*name, Some(text.as_bytes())))
            .chain(schutz_dateien)
            .chain(leere_ordner)
        {
            let pfad = format!(r"{konfig}\{name}");
            if !sys.leser_anlegen(Path::new(&pfad), d.sid, inhalt) {
                return Err(Fehler::Intern);
            }
            h.teile.push(pfad);
        }
        // the folders the container writes in, before the placeholder folders that may lie in them (the empty `bin` of the
        // cache of opencode, decision of the orchestrator, 13.12.2026)
        for name in schutz.into_iter().flat_map(|s| s.schreib_ordner.iter()) {
            let pfad = format!(r"{konfig}\{name}");
            if !sys.schreiber_anlegen(Path::new(&pfad), d.sid) {
                return Err(Fehler::Intern);
            }
            h.teile.push(pfad);
        }
        for (name, inhalt) in platzhalter_ordner.chain(platzhalter) {
            let pfad = format!(r"{konfig}\{name}");
            if !sys.leser_anlegen(Path::new(&pfad), d.sid, inhalt) {
                return Err(Fehler::Intern);
            }
            h.teile.push(pfad);
        }
        // `konfig` is a folder of the person, not of the installation: written like the work folder, never checked like a
        // program folder (decision of the orchestrator, 11.12.2026)
        let programme: Vec<&Path> = d.programmordner.iter().map(Path::new).collect();
        sys.ordner_freigeben(
            d.sid,
            Path::new(d.arbeitsordner),
            &programme,
            &[Path::new(&konfig)],
        )
        .map_err(|f| f.im_schritt(Schritt::Freigabe))?;
        Ok(())
    };
    match weiter() {
        Ok(()) => Ok(h),
        Err(f) => {
            raeumen(sys, &h);
            Err(f)
        }
    }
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
        return Err(Fehler::HarnessFehlt.im_schritt(Schritt::Harness));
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
        return Err(Fehler::EinschlussFehlt.im_schritt(Schritt::Opencode));
    }
    Ok(())
}

/// The folder of the programs of the cache of `opencode` in the folder of the container, where `opencode` would look for
/// `rg.exe` without `XDG_CACHE_HOME`: `<folder of the container>\.cache\opencode\bin` (contract `start`, point 11 of
/// "opencode unter Windows").
#[must_use]
pub fn opencode_cache_bin(container: &str) -> String {
    format!(r"{container}\.cache\opencode\bin")
}

/// Step 8, the cache of `opencode` under Windows (contract `start`, point 11 of "opencode unter Windows", addendum 13.12.2026,
/// decision of the orchestrator): the folder of the container stays from start to start of the project, and the session can
/// write in it; an `rg.exe` in [`opencode_cache_bin`] would run in place of the one of the product if `XDG_CACHE_HOME` ever went
/// missing. A start of `opencode` ends unless that folder is missing or empty ([`SitzungSystem::leer_oder_fehlt`]). Other
/// harnesses are not checked.
///
/// # Errors
/// 69 `lauf.einschluss_fehlt` (`schritt=8.opencode_cache`) when the folder is neither missing nor empty, or cannot be read.
pub fn opencode_cache_pruefen<S: SitzungSystem>(
    sys: &S,
    harness: &str,
    container: &str,
) -> Result<(), Fehler> {
    if harness == einschluss::HARNESS_OPENCODE
        && !sys.leer_oder_fehlt(Path::new(&opencode_cache_bin(container)))
    {
        return Err(Fehler::EinschlussFehlt.im_schritt(Schritt::OpencodeCache));
    }
    Ok(())
}

/// Step 6d, the grants, after `projekt_neu` and the profile: first the folders (`arbeitsordner`, the final path of step 5,
/// and the program folders of the enclosure file), then window station and desktop. The window grant never comes without
/// the folder grants.
///
/// # Errors
/// `lauf.programmordner_gesperrt` (69) when the container does not get its rights on a program folder or a parent of only its
/// chain; `lauf.einschluss_fehlt` (69) when either call fails otherwise.
pub fn freigaben_setzen<S: SitzungSystem>(
    sys: &S,
    sid: &str,
    arbeitsordner: &str,
    programmordner: &[String],
) -> Result<(), Fehler> {
    let programme: Vec<&Path> = programmordner.iter().map(Path::new).collect();
    sys.ordner_freigeben(sid, Path::new(arbeitsordner), &programme, &[])
        .map_err(|f| f.im_schritt(Schritt::Freigabe))?;
    if !sys.fenster_freigeben(sid) {
        return Err(Fehler::EinschlussFehlt.im_schritt(Schritt::Fenster));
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
    /// The folder key of step 6b, 64 lower-case hex characters: the field `<ordner>` of the starter in the form `geerbt`
    /// (contract `dienst`, section 21a point 5, Nachtrag 30.11.2026, point 2), never the path of the working folder.
    pub ordnerschluessel: &'a str,
    /// The program folders of the enclosure file of step 6a, the folders of `PATH`.
    pub programmordner: &'a [String],
    /// Step 4b: the model of the start thinks (`route_pruefung::Geprueft::denkt`); the provider file of `pi` says so.
    pub denkt: bool,
    /// The randomness of the mark of loading of `pi` (32 lower-case hex characters), drawn apart from that of the search pipe.
    pub marke: Option<&'a str>,
}

/// `pi`: the mark of loading of the shell of its gate ([`super::uebergabe::Marke`]) in the temp folder `<container>\Temp`
/// of the agent, with the one-time value `wert`. `None` for every other harness.
///
/// # Errors
/// 69 `lauf.einschluss_fehlt` for `pi` without randomness of the form of 32 lower-case hex characters: without the mark
/// no start of `pi` goes on.
pub fn pi_marke(
    harness: &str,
    wert: Option<&str>,
    container: &str,
    sitzung: &str,
) -> Result<Option<super::uebergabe::Marke>, Fehler> {
    if harness != "pi" {
        return Ok(None);
    }
    let wert = wert
        .filter(|w| super::hilfe::such_pipe(w).is_some())
        .ok_or(Fehler::EinschlussFehlt)?;
    Ok(Some(super::uebergabe::Marke {
        pfad: format!(r"{container}\Temp\wb-gate-{wert}"),
        wert: wert.to_owned(),
        sitzung: sitzung.to_owned(),
    }))
}

/// What steps 7a to 8 leave for the start of the starter: its argv and environment, and the two helpers of the session in
/// their jobs, held until the starter ends (dropping a helper ends it). The model path ends before the search process, as
/// after a fault in step 8. A cloud route leaves its session folder and the copy of its CA in `reste`, which the end of the
/// session removes after the helpers ([`super::modellweg::sitzung_raeumen`]).
pub struct Gestartet<H, M> {
    /// The argv of the starter in the form `geerbt`.
    pub argv: Vec<String>,
    /// The environment of the agent.
    pub umgebung: Vec<(String, String)>,
    /// The name of the search pipe of the session; `opencode` gets it in the command of its search tool.
    pub such_pipe: String,
    /// The model path of step 7b (the exit on a cloud route).
    pub modellweg: H,
    /// The search process of step 7a.
    pub suche: H,
    /// The session folder and the copy of the CA of a cloud route; `None` for a local route.
    pub reste: Option<super::modellweg::Sitzungsreste<M>>,
    /// `pi` and `opencode`: the session folder with their files ([`harnessordner_anlegen`]), removed after the end of the
    /// starter ([`raeumen`]).
    pub harnessordner: Option<Harnessordner>,
    /// `pi`: the mark of loading of the shell of its gate ([`pi_marke`]), for which the start waits after the start of the
    /// starter.
    pub marke: Option<super::uebergabe::Marke>,
    /// `opencode`: its program, open since its check ([`opencode_fassung_pruefen`]); the start holds it while the starter runs.
    pub opencode_programm: Option<Programmgriff>,
}

/// Step 7b: the model path of a local route ([`super::modellweg::modellweg_starten`]) or the exit of a cloud route
/// ([`super::modellweg::ausgang_starten`]), with the ticket of the run. Returns the helper, its session port and, for a cloud
/// route, the certificate of the CA for step 8 and the session folder.
///
/// # Errors
/// 69 `lauf.einschluss_fehlt` for every fault of either start and for a route of another kind.
#[allow(clippy::type_complexity)]
fn schritt_7b<S>(
    sys: &S,
    e: &Eingabe<'_>,
    schein: &str,
) -> Result<
    (
        S::Hilfe,
        u16,
        Option<(Vec<u8>, super::modellweg::Sitzungsreste<S::Marke>)>,
    ),
    Fehler,
>
where
    S: HilfeSystem + super::modellweg::AusgangSystem,
{
    use start::Startform;
    let start = e.start;
    let k = e.konfig;
    Ok(match e.route.art() {
        einstellungen::Routenart::Lokal => {
            let (h, port) = super::modellweg::modellweg_starten(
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
                    schein,
                },
            )?;
            (h, port, None)
        }
        einstellungen::Routenart::Cloud => {
            let g = super::modellweg::ausgang_starten(
                sys,
                &super::modellweg::Ausgang {
                    programm: &k.programme.modellweg,
                    route: e.route,
                    route_name: start.route(),
                    sitzung: start.sitzung(),
                    protokoll: &k.protokoll,
                    sitzungen: &k.sitzungen,
                    ca_zulassung: &k.ca_zulassung,
                    schein,
                },
            )?;
            (g.hilfe, g.port, Some((g.ca_zertifikat, g.reste)))
        }
        _ => return Err(super::modellweg::stelle("route")),
    })
}

/// Steps 7a, 7b and 8 in order: the search process with the pipe from `zufall` and the SID of step 6d, the ticket of the run,
/// the model path of a local route or the exit of a cloud route with the route of the start and the ticket, then the argv of
/// the agent and of the starter and the environment with the session port of the model path and the same ticket. The first fault ends the chain; a helper started before it ends then with its job.
///
/// # Errors
/// The codes of [`super::hilfe::suche_starten`] (69 `lauf.suche_fehlt`, `lauf.suche_nicht_bereit`) and of
/// [`super::modellweg::schein_ziehen`], [`super::modellweg::modellweg_starten`] and [`super::modellweg::ausgang_starten`] (69
/// `lauf.einschluss_fehlt`, also for a route of another kind and when the copy of the CA cannot be made in step 8); in step 8
/// 69 `lauf.harness_fehlt` for a harness without a program in the configuration or without a form under Windows or without its
/// search tool ([`such_mcp_pruefen`]), for `pi` also without its gate ([`pi_gate_pruefen`]), for `opencode` with another
/// program than that of its fixed sum ([`opencode_fassung_pruefen`], `schritt=8.opencode_fassung`); 69 `lauf.einschluss_fehlt` when
/// the places of the system cannot be read or the home of `opencode` holds a `.opencode` ([`opencode_heim_pruefen`]) or `pi`
/// has no randomness for its mark ([`pi_marke`]) or the own program path has no product folder (the folder
/// `lib\rg` at the front of `PATH`, [`super::uebergabe::rg_ordner`]); for `pi` and `opencode` the codes of [`harnessordner_anlegen`]
/// (73 `lauf.sitzung_belegt`, 69 `lauf.einschluss_fehlt`, 70 `lauf.intern`).
pub fn schritte_7a_bis_8<S>(
    sys: &S,
    e: &Eingabe<'_>,
    zufall: Option<&str>,
) -> Result<Gestartet<S::Hilfe, S::Marke>, Fehler>
where
    S: HilfeSystem + SitzungSystem + super::modellweg::AusgangSystem,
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
    // step 7b: the model path of the local route, or the exit of the cloud route (contract `modellweg`, 17a.10); every other
    // kind of route ends here, so no route runs without the helper of its kind
    let (modellweg, port, cloud) = schritt_7b(sys, e, &schein)?;
    let (ca, mut reste) = cloud.unzip();
    // step 8; after a fault the exit ends with its job and its session folder goes (decision of the orchestrator, 11.12.2026)
    match schritt_8(sys, e, &such_pipe, &schein, port, ca.as_deref()) {
        Ok(s8) => {
            if let Some(r) = reste.as_mut() {
                r.ca_kopie = s8.ca_kopie;
            }
            Ok(Gestartet {
                argv: s8.argv,
                umgebung: s8.umgebung,
                such_pipe,
                modellweg,
                suche,
                reste,
                harnessordner: s8.harnessordner,
                marke: s8.marke,
                opencode_programm: s8.opencode_programm,
            })
        }
        Err(fehler) => {
            drop(modellweg);
            if let Some(r) = reste {
                let _ = super::modellweg::sitzung_raeumen(sys, r);
            }
            Err(fehler)
        }
    }
}

/// The result of [`schritt_8`].
struct Schritt8 {
    /// The argv of the starter in the form `geerbt`.
    argv: Vec<String>,
    /// The environment of the agent.
    umgebung: Vec<(String, String)>,
    /// The path of the copy of the CA certificate for the harness of a cloud route.
    ca_kopie: Option<String>,
    /// `pi` and `opencode`: the session folder with their files.
    harnessordner: Option<Harnessordner>,
    /// `pi`: the mark of loading of the shell of its gate.
    marke: Option<super::uebergabe::Marke>,
    /// `opencode`: its program, open since its check.
    opencode_programm: Option<Programmgriff>,
}

/// Step 8: the argv of the agent and of the starter and the environment with the session port `port` of the model path and the
/// ticket `schein`; for a cloud route with the certificate `ca` of its CA the copy of that certificate for the harness, made as
/// the last call, so no fault comes after it; when it fails, the files of the harness go again ([`raeumen`]). Returns argv,
/// environment, the path of the copy, the session folder of the harness and the mark of `pi`.
///
/// # Errors
/// The codes of step 8 of [`schritte_7a_bis_8`].
fn schritt_8<S>(
    sys: &S,
    e: &Eingabe<'_>,
    such_pipe: &str,
    schein: &str,
    port: u16,
    ca: Option<&[u8]>,
) -> Result<Schritt8, Fehler>
where
    S: SitzungSystem + super::modellweg::AusgangSystem,
{
    use start::Startform;
    let start = e.start;
    let k = e.konfig;
    // the match at each start, for every harness, first in step 8 (decision of the orchestrator, 13.12.2026): the folders of
    // ended starts go before any check of step 8, so a start refused there clears them too
    verwaiste_raeumen(sys, &k.sitzungen);
    let harness = start.harness();
    let effort = start::effort(start, e.einst);
    such_mcp_pruefen(sys, harness, &k.programme.such_mcp)?;
    let recall = pi_gate_pruefen(sys, harness, &k.programme.kind)?;
    let pi_konfig = pi_konfig(harness, &k.sitzungen, start.sitzung())?;
    let programm = k
        .harness
        .get(harness)
        .ok_or_else(|| Fehler::HarnessFehlt.im_schritt(Schritt::Harness))?;
    // the program of opencode: its fixed sum, checked on the handle that stays open up to the end of the start
    let opencode_programm = opencode_fassung_pruefen(sys, harness, programm)?;
    let agent = super::uebergabe::agent_argv(&super::uebergabe::Agent {
        harness,
        programm,
        kind: &k.programme.kind,
        modell: start.modell(),
        effort,
        recall,
        konfig: pi_konfig.as_deref(),
    })
    .ok_or_else(|| Fehler::HarnessFehlt.im_schritt(Schritt::Harness))?;
    let plaetze = sys
        .plaetze(&e.projekt.sid)
        .ok_or_else(|| Fehler::EinschlussFehlt.im_schritt(Schritt::Plaetze))?;
    opencode_heim_pruefen(sys, harness, &plaetze.container)?;
    opencode_cache_pruefen(sys, harness, &plaetze.container)?;
    let marke = pi_marke(harness, e.marke, &plaetze.container, start.sitzung())?;
    // the exit of a cloud route: the copy of its CA for the harness, readable by the container, and the proxy on its port; the
    // copy is made last
    let ca_kopie = ca.map(|_| super::modellweg::ca_kopie_pfad(&plaetze.container, start.sitzung()));
    let ausgang = ca_kopie
        .as_deref()
        .map(|ca_kopie| super::uebergabe::Ausgang { port, ca_kopie });
    // the search tool of the session: `such-mcp.exe` with the pipe of step 7a (contract such-socket/windows, section 6)
    let such = super::uebergabe::such_befehl(&k.programme.such_mcp, such_pipe)
        .ok_or_else(|| Fehler::HarnessFehlt.im_schritt(Schritt::Harness))?;
    // the folder of the delivered rg of the own installation (contract 1, "Suchprogramm rg unter Windows" and point 11, "rg aus
    // dem Produkt"); without it no start, since the harness would find an rg through the program folders
    let rg = super::uebergabe::rg_ordner(&plaetze.programm)
        .ok_or_else(|| Fehler::EinschlussFehlt.im_schritt(Schritt::Plaetze))?;
    let harnessordner = harness_dateien(sys, e, port, &such)?;
    let umgebung = super::uebergabe::umgebung(
        harness,
        &super::uebergabe::Orte {
            system: &plaetze.system,
            container: &plaetze.container,
            lokal: &plaetze.lokal,
            programmordner: e.programmordner,
            rg: &rg,
        },
        port,
        start.modell(),
        effort,
        harnessordner.as_ref().map(|h| h.konfig.as_str()),
        Some(&such),
        schein,
        ausgang.as_ref(),
    );
    let Some(mut umgebung) = umgebung else {
        if let Some(h) = &harnessordner {
            raeumen(sys, h);
        }
        return Err(Fehler::HarnessFehlt.im_schritt(Schritt::Harness));
    };
    if let Some(m) = &marke {
        umgebung.push((super::uebergabe::MARKE_VARIABLE.to_owned(), m.wert.clone()));
    }
    // the field `<ordner>` of the form `geerbt` is the folder key of step 6b (64 lower-case hex characters); the starter refuses a
    // path with exit 64 `wb-dienst: Starter: Aufruf` (measured in the VM on 13.12.2026 with the path of the working folder)
    let argv = super::uebergabe::starter_argv(
        &k.programme.kind,
        &e.projekt.name,
        e.ordnerschluessel,
        start.sitzung(),
        &[port],
        &agent,
    );
    if let Some(z) = ca
        && let Err(fehler) = super::modellweg::ca_kopie_anlegen(
            sys,
            &plaetze.container,
            start.sitzung(),
            &e.projekt.sid,
            z,
        )
    {
        if let Some(h) = &harnessordner {
            raeumen(sys, h);
        }
        return Err(fehler);
    }
    Ok(Schritt8 {
        argv,
        umgebung,
        ca_kopie,
        harnessordner,
        marke,
        opencode_programm,
    })
}
