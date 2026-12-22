//! What the git folder of an agent needs of the system under Windows (contract windows-einschluss, addendum "Eigener Git-Ordner des
//! Agenten"): the same names as `crate::git_sys` under Unix, for the order in `crate::git_ordner`, `crate::git_holen` and
//! `crate::git_person`, and the calls of [`crate::ablauf_win::git::GitSystem`]. Rights, reparse points and the deletion of trees
//! are the business of `winsys`.

use std::ffi::OsString;
use std::fs;
use std::io::{Error, ErrorKind, Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel, sync_channel};
use std::time::{Duration, Instant};

use winsys::Art;

use crate::fehler::{BuendelGrund, Fehler, PersonGrund};
use crate::git_holen::Ende;
use crate::git_kurz::{Ausgabe, FEHLER_MAX, Lauf};
use crate::git_ordner::{AGENTEN, Abweisung};
use crate::konfig_form::{Ausfuhrtor, Konfig};
use crate::ordnerschritte::ohne_vorsatz;

/// The fixed values of the environment of every git call of the host, as under Unix but for `GIT_CONFIG_GLOBAL` ([`leere_datei`]),
/// `PATH` and `SystemRoot`, which come from the system.
const UMGEBUNG: [(&str, &str); 7] = [
    ("LC_ALL", "C"),
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_ALLOW_PROTOCOL", "https:ssh"),
    ("GIT_PROXY_COMMAND", ""),
    ("GIT_TERMINAL_PROMPT", "0"),
    ("GIT_OPTIONAL_LOCKS", "0"),
    ("GIT_NO_LAZY_FETCH", "1"),
];

/// The name of the empty, read-only configuration that the installer lays into the product folder, for `GIT_CONFIG_GLOBAL` of every
/// git call of the host (decision of the orchestrator, 16.12.2026): `<Produktordner>\leer.gitconfig`.
pub(crate) const LEERE_KONFIG: &str = "leer.gitconfig";

/// The empty configuration [`LEERE_KONFIG`] of the product, once [`vorbereiten`] found it.
static LEERE_DATEI: OnceLock<PathBuf> = OnceLock::new();

/// The name below the program of git that `core.hooksPath` of every git call of the host names (decision of the orchestrator,
/// 16.12.2026): below a file no folder can come into being, so no hook can lie there.
pub(crate) const KEINE_HOOKS: &str = "keine-hooks";

/// `FILE_ATTRIBUTE_REPARSE_POINT`: a link, a junction or any other reparse point.
const REPARSE: u32 = 0x400;

/// `FILE_FLAG_OPEN_REPARSE_POINT`: the entry itself is opened, never the target of a reparse point.
const UNGEFOLGT: u32 = 0x0020_0000;

/// Git for Windows at its fixed place below the folder of the programs, which the system names; never `git` from `PATH`. `None` when
/// the system does not name the folder of the programs or the folder of Windows: without the latter git would have no `PATH`, no
/// `SystemRoot`, no own working folder and no `GIT_CEILING_DIRECTORIES` (fail closed, decision of the orchestrator, 16.12.2026).
pub(crate) fn git_programm() -> Option<PathBuf> {
    programm_aus(
        winsys::programme_ordner().ok(),
        winsys::windows_ordner().ok().as_deref(),
    )
}

/// [`git_programm`] from the two folders as the system named them.
fn programm_aus(programme: Option<PathBuf>, windows: Option<&Path>) -> Option<PathBuf> {
    windows?;
    Some(programme?.join(r"Git\cmd\git.exe"))
}

/// Git with nothing but its environment and the folder of Windows. Before each call both checks run again: the program of git
/// ([`hookleer`]) and the empty configuration of the product ([`leere_konfig`]). Without a place of git, without a folder of
/// Windows, before [`vorbereiten`] found the empty configuration, and when a check fails, the program has no name and does not
/// start.
pub(crate) fn git_leer() -> Command {
    let leer = LEERE_DATEI.get().filter(|l| leere_konfig(l).is_ok());
    leer_mit(
        git_programm().filter(|g| hookleer(g).is_ok()),
        winsys::windows_ordner().ok().as_deref(),
        leer.map(PathBuf::as_path),
    )
}

/// [`git_leer`] with the program, the folder of Windows and the empty configuration: without any of them, a command with no name,
/// which does not start.
fn leer_mit(programm: Option<PathBuf>, windows: Option<&Path>, leer: Option<&Path>) -> Command {
    let (programm, ort) = match (programm, windows, leer) {
        (Some(p), Some(w), Some(l)) => (p, Some((w, l))),
        _ => (PathBuf::new(), None),
    };
    let mut c = Command::new(programm);
    c.env_clear().envs(UMGEBUNG);
    if let Some((w, leer)) = ort {
        let mut path = w.join("System32").into_os_string();
        path.push(";");
        path.push(w);
        c.env("PATH", path).env("SystemRoot", w).current_dir(w);
        // a call without `--git-dir` (the clone) looks for no repository above the folder of Windows: every account may make
        // `C:\.git`
        if let Some(wurzel) = w.ancestors().last() {
            c.env("GIT_CEILING_DIRECTORIES", wurzel);
        }
        // the empty file of the product, never `NUL` or `/dev/null` (neither is measured; `C:\dev\null` is a folder any account
        // may make)
        c.env("GIT_CONFIG_GLOBAL", fuer_git(leer));
    }
    c
}

/// Before the first git call: the folder of the records, the program of git ([`hookleer`]) and the empty configuration of the
/// product ([`leere_konfig`]) in the product folder of the trampoline `kind` (`uebergabe::produktordner`, the place of every program
/// of the product). No folder or file of the person for git any more.
///
/// # Errors
/// [`PersonGrund::Eintrag`] for the folder of the records; [`PersonGrund::GitProgramm`]; [`PersonGrund::LeereKonfig`].
pub(crate) fn vorbereiten(zustand: &Path, kind: &Path) -> Result<(), PersonGrund> {
    let ordner = zustand.join(AGENTEN);
    match ordner_neu(&ordner) {
        Err(e) if e.kind() != ErrorKind::AlreadyExists => return Err(PersonGrund::Eintrag),
        _ => {}
    }
    if !eigener_ordner(&ordner) {
        return Err(PersonGrund::Eintrag);
    }
    hookleer(&git_programm().ok_or(PersonGrund::GitProgramm)?)?;
    let leer = crate::ablauf_win::uebergabe::produktordner(kind)
        .map(|p| Path::new(&p).join(LEERE_KONFIG))
        .ok_or(PersonGrund::LeereKonfig)?;
    leere_konfig(&leer)?;
    // a second start in this process names the same product
    if LEERE_DATEI.get().is_some_and(|l| *l != leer) {
        return Err(PersonGrund::LeereKonfig);
    }
    let _ = LEERE_DATEI.set(leer);
    Ok(())
}

/// The program of git is a regular file and no reparse point, and nothing stands below it at [`KEINE_HOOKS`], where
/// `core.hooksPath` points: only "not found" and "not a folder" count as nothing (fail closed). As the export gate checks its
/// own hook path.
///
/// # Errors
/// [`PersonGrund::GitProgramm`].
pub(crate) fn hookleer(git: &Path) -> Result<(), PersonGrund> {
    use std::os::windows::fs::MetadataExt;
    let datei =
        fs::symlink_metadata(git).is_ok_and(|m| m.is_file() && m.file_attributes() & REPARSE == 0);
    let darunter = match fs::symlink_metadata(git.join(KEINE_HOOKS)) {
        Ok(_) => true,
        Err(e) => !matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory),
    };
    if datei && !darunter {
        Ok(())
    } else {
        Err(PersonGrund::GitProgramm)
    }
}

/// The empty configuration of the product: opened without following a reparse point, on the open handle a regular file of 0
/// bytes that is no reparse point, and only `SYSTEM` and the administrators own it and may write it
/// (`winsys::gitordner::nur_verwaltung_schreibt`), as a file of the installer in the protected product folder.
///
/// # Errors
/// [`PersonGrund::LeereKonfig`].
pub(crate) fn leere_konfig(pfad: &Path) -> Result<(), PersonGrund> {
    use std::os::windows::fs::MetadataExt;
    let gut = fs::OpenOptions::new()
        .read(true)
        .custom_flags(UNGEFOLGT)
        .open(pfad)
        .and_then(|d| d.metadata())
        .is_ok_and(|m| m.is_file() && m.file_attributes() & REPARSE == 0 && m.len() == 0)
        && winsys::gitordner::nur_verwaltung_schreibt(pfad, Art::Datei) == Ok(true);
    if gut {
        Ok(())
    } else {
        Err(PersonGrund::LeereKonfig)
    }
}

/// The setting of `core.hooksPath` for every git call of the host: [`KEINE_HOOKS`] below the program of git ([`git_programm`]).
/// Without a place of git, no path; git does not start then ([`git_leer`]).
pub(crate) fn ohne_hooks() -> OsString {
    let mut w = OsString::from("core.hooksPath=");
    if let Some(g) = git_programm() {
        w.push(fuer_git(&g.join(KEINE_HOOKS)));
    }
    w
}

/// The path as git names it: `/` between the segments.
pub(crate) fn fuer_git(pfad: &Path) -> OsString {
    match pfad.to_str() {
        Some(t) => t.replace('\\', "/").into(),
        None => pfad.as_os_str().to_owned(),
    }
}

/// The path with every link resolved, without the prefix `\\?\`; a share, a volume without a letter and a drive root are refused.
pub(crate) fn aufgeloest(pfad: &Path) -> std::io::Result<PathBuf> {
    let echt = fs::canonicalize(pfad)?;
    echt.to_str()
        .and_then(ohne_vorsatz)
        .map(PathBuf::from)
        .ok_or_else(|| Error::from(ErrorKind::InvalidInput))
}

/// The bytes git wrote as a text of the system: UTF-8, else `None`.
pub(crate) fn aus_bytes(b: &[u8]) -> Option<OsString> {
    std::str::from_utf8(b).ok().map(OsString::from)
}

/// The account of the hook folder is never this one: the own SID. The key `konto` of the test build names a uid and has no meaning
/// here.
pub(crate) fn konto(_tor: &Ausfuhrtor) -> Option<winsys::Sid> {
    winsys::eigene_sid().ok()
}

/// The hook folder of the key: a local Windows path without `"`, `#`, `;` and a space at either end, a folder that is not redirected
/// and that the person does not own. Who may write it is the check of the export gate ([`einrichtung_pruefen`]).
pub(crate) fn hookordner_pruefen(h: &str, konto: &winsys::Sid) -> Result<PathBuf, Fehler> {
    let form = winpfad::ist_windows_pfad(h)
        && h.trim() == h
        && !h
            .chars()
            .any(|c| c.is_control() || matches!(c, '"' | '#' | ';'));
    if !form {
        return Err(Fehler::HookpfadFehlt);
    }
    let pfad = PathBuf::from(h);
    let besitzer = winsys::nicht_umgelenkt_oeffnen(&pfad, Art::Ordner)
        .and_then(|g| winsys::deskriptor(&g))
        .map(|d| d.besitzer);
    if besitzer.is_ok_and(|b| b != *konto) {
        Ok(pfad)
    } else {
        Err(Fehler::HookpfadFehlt)
    }
}

/// The `config` of the person is a plain file of the person, of `SYSTEM` or of the administrators.
pub(crate) fn config_eigen(config: &Path) -> bool {
    fs::symlink_metadata(config).is_ok_and(|m| m.is_file())
        && winsys::gitordner::eigner_vertraut(config, Art::Datei) == Ok(true)
}

/// Only the person, `SYSTEM` and the administrators may write the git folder of the person and its `config`.
pub(crate) fn config_rechte(git: &Path, config: &Path) -> bool {
    use winsys::gitordner::nur_person_schreibt;
    nur_person_schreibt(git, Art::Ordner) == Ok(true)
        && nur_person_schreibt(config, Art::Datei) == Ok(true)
}

fn io_von(f: winsys::Fehler) -> Error {
    match f {
        winsys::Fehler::Besteht => ErrorKind::AlreadyExists.into(),
        winsys::Fehler::Fehlt => ErrorKind::NotFound.into(),
        f => Error::other(f.text()),
    }
}

/// A new folder of the person alone.
pub(crate) fn ordner_neu(pfad: &Path) -> std::io::Result<()> {
    winsys::eigen_anlegen(pfad, Art::Ordner)
        .map(drop)
        .map_err(io_von)
}

/// The folder belongs to the person alone and is not redirected.
pub(crate) fn eigener_ordner(pfad: &Path) -> bool {
    winsys::eigen_oeffnen(pfad, Art::Ordner, false)
        .and_then(|g| winsys::nicht_umgelenkt(pfad, &g))
        .is_ok()
}

/// A new file of the person alone, never over an existing entry.
pub(crate) fn datei_anlegen(pfad: &Path) -> std::io::Result<fs::File> {
    winsys::eigen_anlegen(pfad, Art::Datei).map_err(io_von)
}

/// A new file with its content.
pub(crate) fn datei_neu(pfad: &Path, inhalt: &[u8]) -> std::io::Result<()> {
    let mut d = datei_anlegen(pfad)?;
    d.write_all(inhalt)?;
    d.sync_all()
}

/// The lock `pfad`, made when it is missing, taken at once or not at all.
pub(crate) fn sperre_nehmen(pfad: &Path) -> Result<fs::File, PersonGrund> {
    let datei = match winsys::eigen_anlegen(pfad, Art::Datei) {
        Ok(d) => d,
        Err(_) => {
            winsys::eigen_oeffnen(pfad, Art::Datei, true).map_err(|_| PersonGrund::Eintrag)?
        }
    };
    match datei.try_lock() {
        Ok(()) => Ok(datei),
        Err(fs::TryLockError::WouldBlock) => Err(PersonGrund::Belegt),
        Err(fs::TryLockError::Error(_)) => Err(PersonGrund::Eintrag),
    }
}

/// A small file as UTF-8, read without following a reparse point, at most `max` bytes.
pub(crate) fn klein_lesen(pfad: &Path, max: u64) -> Option<String> {
    let datei = fs::OpenOptions::new()
        .read(true)
        .custom_flags(UNGEFOLGT)
        .open(pfad)
        .ok()?;
    if !datei.metadata().ok()?.is_file() {
        return None;
    }
    let mut roh = Vec::new();
    datei.take(max + 1).read_to_end(&mut roh).ok()?;
    if u64::try_from(roh.len()).ok()? > max {
        return None;
    }
    String::from_utf8(roh).ok()
}

/// The bundle, opened without sharing writing or deletion, judged at the handle (point 6 of the addendum). A handle whose final
/// path is not `pfad` (the folder for the bundle became a junction after [`ausgabe_gut`]) is the reason `pfad`.
pub(crate) fn buendel_oeffnen(pfad: &Path) -> Result<fs::File, BuendelGrund> {
    match winsys::gitordner::buendel_oeffnen(pfad) {
        Ok((datei, true)) => Ok(datei),
        Ok((_, false)) => Err(BuendelGrund::Verweise),
        Err(winsys::Fehler::Umgelenkt) => Err(BuendelGrund::Pfad),
        Err(_) => Err(BuendelGrund::Art),
    }
}

/// The folder for the bundle, made anew: the app container of the project adds files to it and changes what it made.
pub(crate) fn ausgabe_anlegen(pfad: &Path, container: Option<&str>) -> std::io::Result<()> {
    let sid = container
        .and_then(|c| winsys::Sid::aus_text(c).ok())
        .ok_or_else(|| Error::from(ErrorKind::InvalidInput))?;
    winsys::eigen_anlegen_mit_schreiber(pfad, &sid)
        .map(drop)
        .map_err(io_von)
}

/// The folder for the bundle is a folder of the person and not redirected.
pub(crate) fn ausgabe_gut(pfad: &Path) -> bool {
    let person = winsys::eigene_sid().ok();
    person.is_some()
        && winsys::nicht_umgelenkt_oeffnen(pfad, Art::Ordner)
            .and_then(|g| winsys::deskriptor(&g))
            .map(|d| d.besitzer)
            .ok()
            == person
}

/// Nothing to do: [`baum_loeschen`] deletes a file without regard to its read-only attribute.
pub(crate) fn schreibschutz_weg(_packs: &Path) {}

/// Removes the folder of the person with everything in it through handles, never through a reparse point and without regard to the
/// read-only attribute of the packs (point 8 of the addendum).
pub(crate) fn baum_loeschen(pfad: &Path) -> bool {
    winsys::besessen_loeschen(pfad).is_ok()
}

/// 32 hexadecimal digits from the randomness of the system.
pub(crate) fn zufall() -> Option<String> {
    crate::ordnerschritte::OrdnerSystem::zufall(&super::Echt)
}

/// The own configuration for `holen --buendel`, closed like a start until the way is measured.
pub(crate) fn konfig() -> Result<Konfig, Fehler> {
    let konfig = konfig_der_person()?;
    crate::ablauf_win::ausfuhrtor_absagen(&konfig, crate::ablauf_win::git::offen())?;
    Ok(konfig)
}

/// The own configuration of the person, as step 3 reads it.
fn konfig_der_person() -> Result<Konfig, Fehler> {
    use crate::ablauf_win::{konfig_lesen, ort, personenordner_oeffnen};
    let ort = ort(&super::Echt).ok_or(Fehler::OrtFremd)?;
    let ordner = personenordner_oeffnen(&super::Echt, ort)?;
    konfig_lesen(&super::Echt, &ordner.ort)
}

/// Test switch: this process ends like after a hard end.
pub(crate) fn hartes_ende() {
    std::process::abort();
}

/// `einrichtung-pruefen` of the export gate for `repo`, the person and the app container of the project (contract `export-tor`,
/// 13.4), in this process: the gate clears the environment of each of its git calls itself.
pub(crate) fn einrichtung_pruefen(
    _kind: &Path,
    hookordner: &Path,
    repo: &Path,
    konto: &winsys::Sid,
    container: Option<&str>,
) -> Result<(), Abweisung> {
    use exporttor::programm::Anschluss;
    let aus = exporttor::hook::Gebaut.einrichtung_pruefen(
        hookordner,
        repo,
        konto.text().as_ref(),
        container.map(str::as_ref),
    );
    if aus.rc == 0 {
        Ok(())
    } else {
        Err(Abweisung::nach_ende(
            &format!("rc={}", aus.rc),
            aus.stderr.as_bytes(),
        ))
    }
}

/// Runs `befehl` in a job of its own until `frist` and gives its standard output to `lesen` in pieces; when that returns `true`, it
/// has enough and the call ends there. The end of the job ends the call with its children: git has some of its own.
pub(crate) fn mit_frist(
    mut befehl: Command,
    frist: Duration,
    mut lesen: impl FnMut(&[u8]) -> bool,
) -> Ende {
    let bis = Instant::now() + frist;
    let Ok(mut job) = winsys::im_job_starten(befehl.stdout(Stdio::piped())) else {
        return Ende::Schlecht;
    };
    let Some(mut aus) = job.kind().stdout.take() else {
        return Ende::Schlecht;
    };
    // the reader ends with the pipe, at the latest when the job is dropped
    let (senden, stuecke) = sync_channel::<Vec<u8>>(4);
    std::thread::spawn(move || {
        let mut puffer = vec![0_u8; 65_536];
        while let Ok(n @ 1..) = aus.read(&mut puffer) {
            if senden.send(puffer[..n].to_vec()).is_err() {
                break;
            }
        }
    });
    loop {
        match stuecke.recv_timeout(bis.saturating_duration_since(Instant::now())) {
            Ok(s) if lesen(&s) => return Ende::Gut,
            Ok(_) => {}
            Err(RecvTimeoutError::Timeout) => return Ende::Frist,
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    match warten(&mut job, bis) {
        Warten::Ende(Some(0)) => Ende::Gut,
        Warten::Ende(_) => Ende::Schlecht,
        Warten::Frist => Ende::Frist,
    }
}

/// The end of a process within its time.
enum Warten {
    /// It ended with this code.
    Ende(Option<i32>),
    /// It still runs.
    Frist,
}

fn warten(job: &mut winsys::HilfsJob, bis: Instant) -> Warten {
    loop {
        match job.kind().try_wait() {
            Ok(Some(s)) => return Warten::Ende(s.code()),
            Ok(None) if Instant::now() < bis => std::thread::sleep(Duration::from_millis(5)),
            Ok(None) => return Warten::Frist,
            Err(_) => return Warten::Ende(None),
        }
    }
}

/// A stream read to its end in a thread of its own as `art` says ([`crate::git_kurz::lesen`]): `None` when it goes beyond its limit
/// or cannot be read. Beyond the limit the thread stops reading and closes its end of the pipe.
fn strom(quelle: impl Read + Send + 'static, art: Ausgabe) -> Receiver<Option<Vec<u8>>> {
    let (senden, aus) = channel();
    std::thread::spawn(move || {
        let _ = senden.send(crate::git_kurz::lesen(quelle, art));
    });
    aus
}

impl crate::ablauf_win::git::GitSystem for super::Echt {
    fn tor_offen(&self) -> bool {
        crate::ablauf_win::git::offen()
    }

    fn git_melden(&self, text: &str) {
        let _ = std::io::stderr().write_all(text.as_bytes());
    }

    fn git_einrichten(
        &self,
        e: &crate::ablauf_win::git::Eingabe<'_>,
    ) -> Result<Option<crate::git_ordner::Einrichtung>, Fehler> {
        let namen: Vec<OsString> = std::env::vars_os().map(|(n, _)| n).collect();
        let harness: Vec<&Path> = e.konfig.harness.values().map(PathBuf::as_path).collect();
        crate::git_ordner::einrichten(
            e.konfig.ausfuhrtor.as_ref(),
            e.angaben,
            &namen,
            e.arbeitsordner,
            &crate::git_ordner::Orte {
                heim: &e.konfig.heim,
                zustand: &e.konfig.zustand,
                kind: &e.konfig.programme.kind,
                harness: &harness,
                grenzen: crate::git_holen::Grenzen::eigene(),
                container: Some(e.sid),
            },
        )
    }

    fn objekte_freigeben(&self, sid: &str, objekte: &Path, setzen: bool) -> bool {
        winsys::Sid::aus_text(sid)
            .and_then(|s| {
                if setzen {
                    winsys::gitordner::objekte_freigeben(&s, objekte)
                } else {
                    winsys::gitordner::objekte_entziehen(&s, objekte)
                }
            })
            .is_ok()
    }

    fn git_programm(&self) -> Option<String> {
        git_programm()?.to_str().map(str::to_owned)
    }

    fn git_zufall(&self) -> Option<String> {
        zufall()
    }

    /// The streams of the starter are pipes of this program; the agent in the enclosure gets copies of them from the system, as any
    /// console program without handles of its own (derived, case `win-g-ablauf`).
    fn kurz_starten(
        &self,
        argv: &[String],
        ordner: &Path,
        umgebung: &[(String, String)],
        frist: Duration,
        ausgabe: Ausgabe,
    ) -> Option<Lauf> {
        let bis = Instant::now() + frist;
        let mut befehl = crate::ablauf_win::uebergabe::starter_befehl(argv, ordner, umgebung)?;
        befehl
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut job = winsys::im_job_starten(&mut befehl).ok()?;
        let aus = strom(job.kind().stdout.take()?, ausgabe);
        let fehler = strom(job.kind().stderr.take()?, Ausgabe::Hoechstens(FEHLER_MAX));
        let Warten::Ende(code) = warten(&mut job, bis) else {
            return None;
        };
        // nothing of the run may hold the pipes any more
        drop(job);
        let rest = || {
            bis.saturating_duration_since(Instant::now())
                .max(Duration::from_secs(1))
        };
        Some(Lauf {
            code,
            aus: aus.recv_timeout(rest()).ok()??,
            fehler: fehler.recv_timeout(rest()).ok()??,
        })
    }
}

/// `einschluss-loeschen`: takes the entry of the app container `sid` back from the object folder that the record of the agent in
/// `arbeitsordner` names. `true` when there is nothing to take back: no own configuration, no record, a full copy.
#[must_use]
pub fn objekte_zuruecknehmen(sid: &str, arbeitsordner: &Path) -> bool {
    let konfig = match konfig_der_person() {
        Ok(k) => k,
        // without an own configuration no start made an agent
        Err(Fehler::KonfigFehlt) => return true,
        Err(_) => return false,
    };
    match crate::git_ordner::objekte_des_agenten(&konfig.zustand, arbeitsordner) {
        Ok(None) => true,
        Ok(Some(objekte)) => {
            use crate::ablauf_win::git::GitSystem;
            super::Echt.objekte_freigeben(sid, &objekte, false)
        }
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests;
