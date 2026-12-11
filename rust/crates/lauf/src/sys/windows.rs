//! "Lauf starten" under Windows (contract 1, "Plattformen in Fassung 1"): the order of [`crate::ablauf_win`] against the system
//! [`Echt`], whose every call goes through `winsys` (step 4b through `modellwahl`). Steps 0 to 6b run, then steps 6c and 6d with
//! the grants, the helpers of steps 7a and 7b in their jobs, and the starter of step 8, whose exit code ends the program. The
//! only files of its own are those of the folder mark of step 5b. alt: the start ended at the grants of step 6d
//! (`crate::plattform::luecke`) and started no child.
//!
//! Each step lays its calls of the system into functions of its own below [`Echt`], in a section of its own before the tests,
//! so that steps built side by side touch different places.

use std::ffi::OsString;
use std::path::Path;

use crate::ablauf_win::{Meldeweg, Oeffnen, WinSystem};

/// The whole program under Windows. `args` are the arguments without the program name, `namen` the names of the own
/// environment. Returns the end: the fault before the starter, or the exit code of the starter.
#[must_use]
pub fn lauf<I>(args: &[OsString], namen: I) -> crate::ablauf_win::uebergabe::Ende
where
    I: IntoIterator<Item = OsString>,
{
    crate::ablauf_win::lauf(&Echt, args, namen)
}

/// The system of the start under Windows: every call goes through `winsys`, none of them holds `unsafe` here.
#[derive(Debug, Clone, Copy, Default)]
pub struct Echt;

impl WinSystem for Echt {
    type Klient = Klient;
    type Datei = std::fs::File;
    type LaufOrdner = std::fs::File;

    fn verbinden(&self, pfad: &Path) -> Option<Klient> {
        meldung_verbinden(pfad)
    }

    fn startdatei_oeffnen(&self, pfad: &Path) -> Result<std::fs::File, Oeffnen> {
        startdatei_oeffnen(pfad)
    }

    fn programmdaten(&self) -> Option<String> {
        programmdaten()
    }

    fn eigene_sid(&self) -> Option<String> {
        eigene_sid()
    }

    fn systemlaufwerk_global(&self) -> bool {
        systemlaufwerk_global()
    }

    fn ebene_oeffnen(&self, pfad: &Path) -> Result<(), Oeffnen> {
        winsys::eltern_oeffnen(pfad).map(drop).map_err(oeffnen_von)
    }

    fn verwaltet_oeffnen(&self, pfad: &Path, leser: &str) -> Result<std::fs::File, Oeffnen> {
        verwaltet_oeffnen(pfad, leser)
    }

    fn lauf_ordner_oeffnen(&self, pfad: &Path, leser: &str) -> Result<std::fs::File, Oeffnen> {
        lauf_ordner_oeffnen(pfad, leser)
    }

    fn einstellungen_oeffnen(&self, pfad: &Path) -> Option<std::fs::File> {
        einstellungen_oeffnen(pfad)
    }

    fn firmenvorgabe(
        &self,
        pfad: &str,
    ) -> Result<Option<regelebenen::vorgabe::Firmenvorgabe>, regelebenen::vorgabe::Vorgabefehler>
    {
        // the delivered build: there is no test mode of the reader under Windows (decision of the orchestrator, 04.12.2026)
        vorgabe_leser::pruefen_oder_fehlt(pfad, vorgabe_leser::Eigner::helfer())
    }

    fn jetzt_ms(&self) -> Option<i64> {
        jetzt_ms()
    }

    fn modellliste(
        &self,
        harness: &str,
        route: &einstellungen::Route,
        schluessel: Option<&Path>,
        jetzt_ms: i64,
    ) -> Option<modellwahl::Liste> {
        modellliste(harness, route, schluessel, jetzt_ms)
    }
}

// ---- Steps 1 and 2: the report and the start file --------------------------------------------------------------------------

/// The connection of the report: the `AF_UNIX` client of `winsys`.
#[derive(Debug)]
pub struct Klient(winsys::UnixKlient);

impl Meldeweg for Klient {
    fn schreiben(&mut self, zeile: &[u8]) {
        // best effort: a service that is gone changes nothing about the code
        let _ = self.0.schreiben(zeile, crate::ablauf_win::MELDEN_FRIST);
    }
}

/// Step 1: connects to the socket of the service; `winsys` checks its parent folder first (own like 0700, not redirected).
fn meldung_verbinden(pfad: &Path) -> Option<Klient> {
    winsys::UnixKlient::verbinden(pfad).ok().map(Klient)
}

/// Step 2: the start file as an own file (`winsys::eigen_oeffnen` with `Art::Datei`, open for reading).
fn startdatei_oeffnen(pfad: &Path) -> Result<std::fs::File, Oeffnen> {
    winsys::eigen_oeffnen(pfad, winsys::Art::Datei, true).map_err(oeffnen_von)
}

/// The refusal of step 2 for an error of `winsys`. An error the check does not name (no system, an error of another call) is
/// an error of the system, so the file counts as unreadable; both end with 66.
fn oeffnen_von(f: winsys::Fehler) -> Oeffnen {
    match f {
        winsys::Fehler::Fremd => Oeffnen::Fremd,
        winsys::Fehler::Offen => Oeffnen::Offen,
        winsys::Fehler::Umgelenkt => Oeffnen::Umgelenkt,
        winsys::Fehler::Art => Oeffnen::Art,
        winsys::Fehler::Form => Oeffnen::Form,
        winsys::Fehler::Fehlt => Oeffnen::Fehlt,
        winsys::Fehler::Volume => Oeffnen::Volume,
        _ => Oeffnen::Os,
    }
}

// ---- Step 3: the own configuration, the settings file and the default of the firm ------------------------------------------

/// Step 3: `%ProgramData%` from `winsys::programmdaten` (the raw value of the registry with the drive of the folder of Windows),
/// never from the environment (decision of the orchestrator, 02.12.2026). alt: "from `SHGetKnownFolderPath`"; that call follows
/// `%SystemDrive%` of the process (measured in a VM, 02.12.2026).
fn programmdaten() -> Option<String> {
    winsys::programmdaten()
        .ok()?
        .into_os_string()
        .into_string()
        .ok()
}

/// Before step 3: the logon session has no own target for the drive of the system (`winsys::systemlaufwerk_eigen` is
/// `Ok(false)`); every error counts as an own target (fail closed).
fn systemlaufwerk_global() -> bool {
    matches!(winsys::systemlaufwerk_eigen(), Ok(false))
}

/// Step 3: the text of the own SID (`TokenUser` of the token of the process).
fn eigene_sid() -> Option<String> {
    winsys::eigene_sid().ok().map(|s| s.text())
}

/// Step 3 and step 4a: a file kept by the administrators that the person `leser` only reads (`winsys::verwaltet_oeffnen` with
/// `Art::Datei`). A `leser` without the form of a SID is an error of the system.
fn verwaltet_oeffnen(pfad: &Path, leser: &str) -> Result<std::fs::File, Oeffnen> {
    let leser = winsys::Sid::aus_text(leser).map_err(|_| Oeffnen::Os)?;
    winsys::verwaltet_oeffnen(pfad, winsys::Art::Datei, &leser).map_err(oeffnen_von)
}

/// Step 3: the folder of the person `lauf\<SID>`, kept by the administrators, the person `leser` only reads
/// (`winsys::verwaltet_oeffnen` with `Art::Ordner`). The handle shares no deletion; the order holds it through step 6a.
fn lauf_ordner_oeffnen(pfad: &Path, leser: &str) -> Result<std::fs::File, Oeffnen> {
    let leser = winsys::Sid::aus_text(leser).map_err(|_| Oeffnen::Os)?;
    winsys::verwaltet_oeffnen(pfad, winsys::Art::Ordner, &leser).map_err(oeffnen_von)
}

/// Step 3: the settings file, opened like under Unix (`ablauf.rs`, `einstellungen_lesen`).
fn einstellungen_oeffnen(pfad: &Path) -> Option<std::fs::File> {
    std::fs::File::open(pfad).ok()
}

// ---- Step 4b: the clock and the model list of a worker ---------------------------------------------------------------------

/// Step 4b: the system clock in milliseconds since 1970, as under Unix (`ablauf.rs`, `jetzt_ms`).
fn jetzt_ms() -> Option<i64> {
    let d = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    i64::try_from(d.as_millis()).ok()
}

/// Step 4b: the list of the harness in the Windows form of `modellwahl::liste_fuer` (for `copilot` the file of the holder below
/// `%ProgramData%` with the reader rule of the own account; for `pi` and `opencode` the measurement of the local target).
fn modellliste(
    harness: &str,
    route: &einstellungen::Route,
    schluessel: Option<&Path>,
    jetzt_ms: i64,
) -> Option<modellwahl::Liste> {
    modellwahl::liste_fuer(harness, route, schluessel, jetzt_ms)
}

// ---- Steps 5 to 5d: the working folder and the folder mark (`crate::ordnerschritte`, `crate::marke_win`) -----------------

impl crate::ordnerschritte::OrdnerSystem for Echt {
    type Griff = std::fs::File;
    type Ablage = Ablage;

    fn arbeitsordner_oeffnen(
        &self,
        pfad: &Path,
    ) -> Result<std::fs::File, crate::ordnerschritte::Verweigert> {
        winsys::ordner_oeffnen(pfad).map_err(verweigert_von)
    }

    fn nicht_umgelenkt(&self, pfad: &Path, griff: &std::fs::File) -> bool {
        winsys::nicht_umgelenkt(pfad, griff).is_ok()
    }

    fn endpfad(&self, griff: &std::fs::File) -> Option<String> {
        winsys::kanonisch(griff).ok()
    }

    fn ablage(&self, zustand: &Path) -> Option<Ablage> {
        winsys::eigen_oeffnen(zustand, winsys::Art::Ordner, true)
            .ok()
            .map(|griff| Ablage {
                ordner: zustand.to_path_buf(),
                _griff: griff,
            })
    }

    fn zufall(&self) -> Option<String> {
        let mut b = [0u8; 16];
        getrandom::fill(&mut b).ok()?;
        Some(crate::marke_regel::hex(&b))
    }
}

/// The refusal of step 5 for an error of `winsys::ordner_oeffnen`: a redirection the open sees is one (69), every other error
/// a missing folder (65).
fn verweigert_von(f: winsys::Fehler) -> crate::ordnerschritte::Verweigert {
    use crate::ordnerschritte::Verweigert;
    match f {
        winsys::Fehler::Umgelenkt => Verweigert::Umgelenkt,
        _ => Verweigert::Fehlt,
    }
}

/// The state folder of the marks, held open by `winsys::eigen_oeffnen` (an own folder of the person, no reparse point); the
/// handle shares no deletion, so the folder cannot be renamed or replaced while the mark is written. The files in it are own
/// files of the person: opened with `winsys::eigen_oeffnen` and made with `winsys::eigen_anlegen` (a protected list of the
/// person alone, never over an existing entry). A file that `std` made would take the entries of the folder and fail that
/// check.
#[derive(Debug)]
pub struct Ablage {
    ordner: std::path::PathBuf,
    _griff: std::fs::File,
}

/// An error of `winsys` as an error of `std`: the order of the mark only tells "broken" from "missing" and "taken".
fn io_von(f: winsys::Fehler) -> std::io::Error {
    std::io::Error::other(f.text())
}

impl crate::marke_win::Ablage for Ablage {
    fn sperrdatei(&self) -> std::io::Result<std::fs::File> {
        let p = self.ordner.join(crate::marke_win::SPERR_DATEI);
        match winsys::eigen_oeffnen(&p, winsys::Art::Datei, true) {
            Err(winsys::Fehler::Fehlt) => match winsys::eigen_anlegen(&p, winsys::Art::Datei) {
                // another start made it at the same moment
                Err(winsys::Fehler::Besteht) => {
                    winsys::eigen_oeffnen(&p, winsys::Art::Datei, true).map_err(io_von)
                }
                r => r.map_err(io_von),
            },
            r => r.map_err(io_von),
        }
    }

    fn liste(&self) -> std::io::Result<Option<std::fs::File>> {
        let p = self.ordner.join(crate::marke_win::MARKEN_DATEI);
        match winsys::eigen_oeffnen(&p, winsys::Art::Datei, true) {
            Ok(d) => Ok(Some(d)),
            Err(winsys::Fehler::Fehlt) => Ok(None),
            Err(f) => Err(io_von(f)),
        }
    }

    fn anlegen(&self, name: &str) -> std::io::Result<Option<std::fs::File>> {
        match winsys::eigen_anlegen(&self.ordner.join(name), winsys::Art::Datei) {
            Ok(d) => Ok(Some(d)),
            Err(winsys::Fehler::Besteht) => Ok(None),
            Err(f) => Err(io_von(f)),
        }
    }

    fn umbenennen(&self, name: &str) -> std::io::Result<()> {
        std::fs::rename(
            self.ordner.join(name),
            self.ordner.join(crate::marke_win::MARKEN_DATEI),
        )
    }

    fn weg(&self, name: &str) {
        let _ = std::fs::remove_file(self.ordner.join(name));
    }
}

// ---- Step 6a: the enclosure file -------------------------------------------------------------------------------------------

impl einschluss::konfig_windows::Ordner for Echt {
    type Griff = std::fs::File;

    fn oeffnen(
        &self,
        pfad: &str,
    ) -> Result<std::fs::File, einschluss::konfig_windows::OrdnerFehler> {
        winsys::ordner_oeffnen(Path::new(pfad)).map_err(ordner_fehler_von)
    }

    fn nicht_umgelenkt(
        &self,
        pfad: &str,
        griff: &std::fs::File,
    ) -> Result<(), einschluss::konfig_windows::OrdnerFehler> {
        winsys::nicht_umgelenkt(Path::new(pfad), griff).map_err(ordner_fehler_von)
    }
}

impl crate::einschlussdatei::EinschlussSystem for Echt {
    type Einschluss = std::fs::File;

    fn einschluss_oeffnen(&self) -> Result<std::fs::File, crate::einschlussdatei::Grund> {
        einschluss_oeffnen()
    }

    fn wurzeln(
        &self,
    ) -> Result<einschluss::konfig_windows::Wurzeln, crate::einschlussdatei::Grund> {
        geschuetzte_wurzeln()
    }

    fn schutz_endpfad(&self, pfad: &str) -> Option<String> {
        geschuetzt_endpfad(pfad)
    }
}

/// Stage 11, the second form: the final path of the protected folder `pfad` from its handle opened through the global DOS
/// devices (`winsys::global_ordner_oeffnen`, then `winsys::kanonisch`). The handle is closed when the function returns. alt:
/// opened by `winsys::ordner_oeffnen`, through the DOS devices of the logon session (decision of the orchestrator, 02.12.2026,
/// condition 2).
fn geschuetzt_endpfad(pfad: &str) -> Option<String> {
    let griff = winsys::global_ordner_oeffnen(Path::new(pfad)).ok()?;
    winsys::kanonisch(&griff).ok()
}

/// Stages 12 and 13 for an error of `winsys`: a missing entry or one that is no folder is stage 12, a redirection stage 13,
/// every other error one of the system (fail closed).
fn ordner_fehler_von(f: winsys::Fehler) -> einschluss::konfig_windows::OrdnerFehler {
    use einschluss::konfig_windows::OrdnerFehler;
    match f {
        winsys::Fehler::Fehlt | winsys::Fehler::Art => OrdnerFehler::Fehlt,
        winsys::Fehler::Umgelenkt => OrdnerFehler::Umgelenkt,
        _ => OrdnerFehler::System,
    }
}

/// Step 6a: the enclosure file of the person at `%ProgramData%\agent-workbench\lauf\<own SID>\einschluss.json` (F1), opened with
/// `winsys::verwaltet_oeffnen` and the own SID as the reader: kept by the administrators, not redirected, the person reads only.
fn einschluss_oeffnen() -> Result<std::fs::File, crate::einschlussdatei::Grund> {
    use crate::einschlussdatei::Grund;
    let programmdaten = winsys::programmdaten().map_err(|_| Grund::Ort)?;
    let programmdaten = programmdaten.to_str().ok_or(Grund::Ort)?;
    let sid = winsys::eigene_sid().map_err(|_| Grund::Ort)?;
    let pfad = crate::einschlussdatei::ort(programmdaten, &sid.text()).ok_or(Grund::Ort)?;
    winsys::verwaltet_oeffnen(Path::new(&pfad), winsys::Art::Datei, &sid)
        .map_err(|_| Grund::Oeffnen)
}

/// The protected folders of stage 11 as the system names them (`winsys::profilordner`, `winsys::windows_ordner`,
/// `winsys::programme_ordner`), never from the environment; each one says in `winsys` how it gets there and what was measured.
fn geschuetzte_wurzeln()
-> Result<einschluss::konfig_windows::Wurzeln, crate::einschlussdatei::Grund> {
    let text = |p: Result<std::path::PathBuf, winsys::Fehler>| {
        p.ok()
            .and_then(|p| p.to_str().map(str::to_owned))
            .ok_or(crate::einschlussdatei::Grund::Wurzeln)
    };
    Ok(einschluss::konfig_windows::Wurzeln {
        profilordner: text(winsys::profilordner())?,
        windows_ordner: text(winsys::windows_ordner())?,
        programme_ordner: text(winsys::programme_ordner())?,
    })
}

// ---- Step 6b: the working folder against the project roots and the data folders (`crate::arbeitsordner_win`) ------------

impl crate::arbeitsordner_win::ArbeitsordnerSystem for Echt {
    fn gleich_ordinal(&self, a: &str, b: &str) -> bool {
        winsys::pfad_gleich_ordinal(a, b)
    }

    fn datenordner(&self) -> Result<[String; 2], crate::datenordner::DatenordnerFehler> {
        crate::datenordner::datenordner()
    }

    fn schluessel(&self, griff: &std::fs::File) -> Option<String> {
        winsys::ordner_schluessel_von(griff).ok()
    }
}

// ---- Steps 6c and 6d: the control pipe of the platform service and the profile ----------------------------------------------

/// The connection of step 6c: the SID of the platform service, which every request checks as the owner of the pipe instance
/// before the first byte goes out (`winsys::steuer_anfrage`, time limit 3 s).
pub struct Steuer {
    besitzer: winsys::Sid,
}

impl crate::ablauf_win::steuer::Steuerweg for Steuer {
    fn anfrage(&mut self, zeile: &[u8]) -> Option<Vec<u8>> {
        winsys::steuer_anfrage(winsys::STEUER_PIPE, &self.besitzer, zeile).ok()
    }
}

impl crate::ablauf_win::steuer::SteuerSystem for Echt {
    type Steuer = Steuer;

    fn steuer_oeffnen(&self) -> Option<Steuer> {
        winsys::konto_sid(winsys::PLATTFORM_KONTO)
            .ok()
            .map(|besitzer| Steuer { besitzer })
    }

    fn profil(&self, schluessel: &str) -> Option<crate::ablauf_win::steuer::Projekt> {
        let ich = winsys::eigene_sid().ok()?;
        let name = winsys::appcontainer_name(&ich, schluessel).ok()?;
        let sid = winsys::profil_anlegen(&name).ok()?;
        Some(crate::ablauf_win::steuer::Projekt {
            name,
            sid: sid.text(),
        })
    }
}

// ---- Steps 7a and 7b: the helpers of the session in their own jobs ---------------------------------------------------------

/// A helper of the session, held in its job with `KILL_ON_JOB_CLOSE`: dropping it ends every process of the job.
pub struct Hilfe {
    _job: winsys::HilfsJob,
}

impl crate::ablauf_win::hilfe::HilfeSystem for Echt {
    type Hilfe = Hilfe;

    fn hilfe_starten(
        &self,
        programm: &Path,
        args: &[String],
        umgebung: &[(String, String)],
        frist: std::time::Duration,
    ) -> Result<(Hilfe, Vec<u8>), crate::ablauf_win::hilfe::Ausfall> {
        hilfe_starten(programm, args, umgebung, frist)
    }

    fn schein_zufall(&self) -> Option<[u8; crate::schein::ZUFALL_BYTES]> {
        let mut b = [0u8; crate::schein::ZUFALL_BYTES];
        getrandom::fill(&mut b).ok()?;
        Some(b)
    }
}

/// The start of a helper (`winsys::im_job_starten`): an empty environment except `SystemRoot`, taken from the system and never
/// from the own environment (Winsock needs it; derived, measured in the VM set), and `umgebung` (the ticket of the run for the
/// model path), standard input empty, standard error discarded, standard output a pipe whose first line a thread reads within
/// `frist`. When the limit passes, the job is dropped and ends the helper; the thread then reads the end of the pipe and ends
/// too.
fn hilfe_starten(
    programm: &Path,
    args: &[String],
    umgebung: &[(String, String)],
    frist: std::time::Duration,
) -> Result<(Hilfe, Vec<u8>), crate::ablauf_win::hilfe::Ausfall> {
    use crate::ablauf_win::hilfe::{Ausfall, erste_zeile};
    use std::process::Stdio;
    let system = winsys::windows_ordner().map_err(|_| Ausfall::NichtBereit)?;
    let mut befehl = std::process::Command::new(programm);
    befehl
        .args(args)
        .env_clear()
        .env("SystemRoot", system)
        .envs(umgebung.iter().map(|(n, w)| (n, w)))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut job = winsys::im_job_starten(&mut befehl).map_err(|e| match e {
        winsys::Fehler::Fehlt => Ausfall::Fehlt,
        _ => Ausfall::NichtBereit,
    })?;
    let aus = job.kind().stdout.take().ok_or(Ausfall::NichtBereit)?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(erste_zeile(aus));
    });
    match rx.recv_timeout(frist) {
        Ok(Some(zeile)) => Ok((Hilfe { _job: job }, zeile)),
        _ => Err(Ausfall::NichtBereit),
    }
}

impl crate::ablauf_win::uebergabe::StarterSystem for Echt {
    type Starter = std::process::Child;

    fn starter_starten(
        &self,
        argv: &[String],
        ordner: &Path,
        umgebung: &[(String, String)],
    ) -> Option<std::process::Child> {
        let (programm, rest) = argv.split_first()?;
        std::process::Command::new(programm)
            .args(rest)
            .current_dir(ordner)
            .env_clear()
            .envs(umgebung.iter().map(|(n, w)| (n, w)))
            .spawn()
            .ok()
    }

    fn starter_warten(&self, mut starter: std::process::Child) -> Option<i32> {
        starter.wait().ok()?.code()
    }
}

// ---- Step 6d, the grants, and the places of step 8 ----------------------------------------------------------------------------

impl crate::ablauf_win::sitzung::SitzungSystem for Echt {
    fn ordner_freigeben(&self, sid: &str, arbeitsordner: &Path, programmordner: &[&Path]) -> bool {
        winsys::Sid::aus_text(sid)
            .and_then(|s| winsys::freigaben_setzen(&s, arbeitsordner, programmordner))
            .is_ok()
    }

    fn fenster_freigeben(&self, sid: &str) -> bool {
        winsys::Sid::aus_text(sid)
            .and_then(|s| winsys::fensterfreigabe_setzen(&s))
            .is_ok()
    }

    fn plaetze(&self, sid: &str) -> Option<crate::ablauf_win::sitzung::Plaetze> {
        plaetze(sid)
    }

    fn programm_da(&self, pfad: &Path) -> bool {
        programm_da(pfad)
    }

    fn eintrag_da(&self, pfad: &Path) -> bool {
        eintrag_da(pfad)
    }
}

/// `FILE_ATTRIBUTE_REPARSE_POINT`: a link, a junction or any other reparse point.
const REPARSE: u32 = 0x400;

/// Whether `pfad` is a regular file and no reparse point, read without following one (`symlink_metadata`, std only).
fn programm_da(pfad: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    std::fs::symlink_metadata(pfad).is_ok_and(|m| m.is_file() && m.file_attributes() & REPARSE == 0)
}

/// Whether anything stands at `pfad`, read without following a link; only `NotFound` counts as missing (fail closed).
fn eintrag_da(pfad: &Path) -> bool {
    match std::fs::symlink_metadata(pfad) {
        Ok(_) => true,
        Err(e) => e.kind() != std::io::ErrorKind::NotFound,
    }
}

/// The places of the environment of the agent: the folder of Windows, the folder of the app container `sid` and
/// `%LOCALAPPDATA%` of the person, each from `winsys` and never from the own environment.
fn plaetze(sid: &str) -> Option<crate::ablauf_win::sitzung::Plaetze> {
    let text = |p: std::path::PathBuf| p.into_os_string().into_string().ok();
    let sid = winsys::Sid::aus_text(sid).ok()?;
    Some(crate::ablauf_win::sitzung::Plaetze {
        system: text(winsys::windows_ordner().ok()?)?,
        container: text(winsys::containerordner(&sid).ok()?)?,
        lokal: text(winsys::lokale_appdaten().ok()?)?,
    })
}

#[cfg(test)]
mod tests_vm;

#[cfg(test)]
mod tests_6a {
    use einschluss::konfig_windows::OrdnerFehler;

    use super::ordner_fehler_von;

    /// Every error of `winsys` has its answer for stages 12 and 13.
    #[test]
    fn every_error_of_winsys_has_its_stage() {
        use winsys::Fehler as W;
        for (w, o) in [
            (W::Fehlt, OrdnerFehler::Fehlt),
            (W::Art, OrdnerFehler::Fehlt),
            (W::Umgelenkt, OrdnerFehler::Umgelenkt),
            (W::Form, OrdnerFehler::System),
            (W::Fremd, OrdnerFehler::System),
            (W::Offen, OrdnerFehler::System),
            (W::Os(5), OrdnerFehler::System),
            (W::System, OrdnerFehler::System),
            (W::Volume, OrdnerFehler::System),
        ] {
            assert_eq!(ordner_fehler_von(w), o, "{w:?}");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use super::{oeffnen_von, verweigert_von};
    use crate::ablauf_win::Oeffnen;
    use crate::ablauf_win::uebergabe::Ende;
    use crate::fehler::Fehler;
    use crate::ordnerschritte::Verweigert;

    /// The program of [`super::lauf`] for the cases below, each of which ends with a fault before the starter.
    fn lauf(args: &[OsString], namen: Vec<OsString>) -> Fehler {
        match super::lauf(args, namen) {
            Ende::Fehler(f) => f,
            Ende::Agent(code) => panic!("no starter in these cases, ended with {code}"),
        }
    }

    /// Every error of `winsys::ordner_oeffnen` has its refusal of step 5: a redirection ends with 69, every other error with 65.
    #[test]
    fn every_error_of_winsys_has_its_refusal_of_step_5() {
        use winsys::Fehler as W;
        for (w, v, code) in [
            (W::Umgelenkt, Verweigert::Umgelenkt, 69),
            (W::Fehlt, Verweigert::Fehlt, 65),
            (W::Art, Verweigert::Fehlt, 65),
            (W::Form, Verweigert::Fehlt, 65),
            (W::Fremd, Verweigert::Fehlt, 65),
            (W::Offen, Verweigert::Fehlt, 65),
            (W::Os(5), Verweigert::Fehlt, 65),
            (W::System, Verweigert::Fehlt, 65),
            (W::Volume, Verweigert::Fehlt, 65),
        ] {
            assert_eq!(verweigert_von(w), v, "{w:?}");
            assert_eq!(v.fehler().exitcode(), code, "{w:?}");
        }
    }

    fn os(w: &[&str]) -> Vec<OsString> {
        w.iter().map(OsString::from).collect()
    }

    const START: &str = r"C:\heim\beispiel\start.json";
    const SOCKEL: &str = r"C:\heim\beispiel\meldung.sock";

    #[test]
    fn step_0_ends_with_a_tls_variable() {
        let f = lauf(&os(&[START]), os(&["PATH", "SSL_CERT_FILE"]));
        assert_eq!(f, Fehler::TlsUmgebung);
        assert_eq!(f.zeile(), "lauf.tls_umgebung: TLS-Umgebung gesetzt\n");
    }

    #[test]
    fn step_1_ends_with_a_wrong_call() {
        for schlecht in [
            &[][..],
            &[START, START][..],
            &["--meldung", r"heim\relativ.sock", START][..],
            &["--worker", START][..],
        ] {
            let f = lauf(&os(schlecht), os(&["PATH"]));
            assert_eq!(f, Fehler::Aufruf, "{schlecht:?}");
            assert_eq!(f.exitcode(), 64);
        }
    }

    /// The socket of the example does not exist (its folder is missing), so the report cannot connect: 69, and the start file
    /// is never opened.
    #[test]
    fn with_the_report_and_no_listener_step_1_ends_with_69() {
        for args in [
            &["--meldung", SOCKEL, START][..],
            &["--meldung", SOCKEL, "--worker", START][..],
        ] {
            let f = lauf(&os(args), os(&["PATH"]));
            assert_eq!(f, Fehler::MeldungFehlt, "{args:?}");
            assert_eq!(f.exitcode(), 69);
            assert_eq!(
                f.zeile(),
                "lauf.meldung_fehlt: Meldung an den Dienst nicht moeglich\n"
            );
        }
    }

    /// The start file of the example does not exist: step 2 ends with 66 `lauf.datei_unlesbar`.
    #[test]
    fn without_the_report_a_missing_start_file_ends_step_2_with_66() {
        let f = lauf(&os(&[START]), os(&["PATH"]));
        assert_eq!(f, Fehler::DateiUnlesbar);
        assert_eq!(f.exitcode(), 66);
        assert_eq!(f.zeile(), "lauf.datei_unlesbar: Startdatei nicht lesbar\n");
    }

    /// Every error of `winsys` has its refusal of step 2.
    #[test]
    fn every_error_of_winsys_has_its_refusal() {
        use winsys::Fehler as W;
        for (w, o) in [
            (W::Fremd, Oeffnen::Fremd),
            (W::Offen, Oeffnen::Offen),
            (W::Umgelenkt, Oeffnen::Umgelenkt),
            (W::Art, Oeffnen::Art),
            (W::Form, Oeffnen::Form),
            (W::Fehlt, Oeffnen::Fehlt),
            (W::Os(5), Oeffnen::Os),
            (W::System, Oeffnen::Os),
            (W::Besteht, Oeffnen::Os),
            (W::Zurueckgelesen, Oeffnen::Os),
            (W::Volume, Oeffnen::Volume),
        ] {
            assert_eq!(oeffnen_von(w), o, "{w:?}");
        }
    }
}
