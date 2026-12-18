//! The field `git` of the start file of a session and the folder of its agent (contract 1, sections "Feld `git`" and "Eigener Git-Ordner
//! des Agenten", point 2; OPEN 62; contract `dienst`, Nachtrag 15.12.2026 "Feld `git` der Startdatei einer Sitzung").
//!
//! The service is the only writer of the field. It writes it only when step 6g of "Lauf starten" runs: the own configuration of
//! "Lauf starten" carries the key `ausfuhrtor`, the start has version 2, and a `.git` lies in the folder the person chose or above it.
//! In every other case the key is absent and the file is byte for byte the one written before the field existed.
//!
//! - `repo`: the folder that holds the `.git`, found from the chosen folder (`arbeitsordner` of the start structure) upwards.
//! - `name`: the name of the agent: `a-` and 32 hex characters of the hash over the chosen folder and 16 bytes of the random of the
//!   system, made new at the first start of an agent and stored in `<lauf.agenten>/<sha256 of the chosen folder>.name` until the end of
//!   its life. Every later start, the fetch and the end of the life take the stored name, also after a restart of the service. So two
//!   agents one after the other for the same chosen folder never share `refs/agenten/<name>/`. The view never names it.
//! - `arbeitsordner` of the start FILE: not the chosen folder but the folder of the agent `<lauf.agenten>/<name>`, which the service makes
//!   empty (0700) outside every repository and outside every place of the enclosure. The view keeps seeing the chosen folder.
//! - `grundzweig`: the branch the work tree of the person stands on, read by git with the fixed environment of the host calls of
//!   "Lauf starten". From the second start on it is the branch of the record of the agent in the state folder, so a later move of the
//!   person to another branch does not end the start. `HEAD` on no branch ends the start with [`OHNE_ZWEIG`].
//!
//! At the end of the life of an agent (`Loeschen`) [`agent_entfernen`] removes its anchor `refs/agenten/<name>/basis` in the repository
//! of the person, its folder and its record. The branches below `refs/agenten/<name>/zweige/` stay.
//!
//! Under Windows step 6g is not built; the field is never written and nothing is removed there.

#[cfg(unix)]
use std::path::{Path, PathBuf};

use crate::startdatei::Startdatei as Dienststart;
use crate::starten::Abgelehnt;
use start::Startform as _;

/// The refusal when `HEAD` of the work tree of the person stands on no branch.
pub(crate) const OHNE_ZWEIG: &str = "git_ohne_zweig";
/// The refusal when git cannot say which branch the work tree stands on.
pub(crate) const NICHT_LESBAR: &str = "git_nicht_lesbar";
/// The refusal when the service cannot make the folder of the agent: no `lauf.agenten`, it is no folder of the own user with mode 0700,
/// or it overlaps a place of the service or of the enclosure.
pub(crate) const KEIN_AGENTENORDNER: &str = "git_agentenordner";
/// The refusal of a second start for the same chosen folder while a session of it runs (a limit of the pilot).
pub(crate) const AGENT_LAEUFT: &str = "git_agent_laeuft";
/// `Loeschen` is refused: the anchor of the agent in the repository of the person cannot be removed (repository gone, no rights).
#[cfg(unix)]
pub(crate) const ANKER_NICHT_ENTFERNT: &str = "agent_anker_nicht_entfernt";
/// `Loeschen` is refused: the folder or the record of the agent cannot be removed.
#[cfg(unix)]
pub(crate) const ORDNER_NICHT_ENTFERNT: &str = "agent_ordner_nicht_entfernt";
/// `Loeschen` is refused: the work of the agent is not in the repository of the person yet and the service cannot fetch it (a bundle that
/// `holen --buendel` does not take, or no bundle although the record says "not fetched"). Nothing is removed.
pub(crate) const NICHT_GEHOLT: &str = "agent_nicht_geholt";
/// The interim answer of `Loeschen`: the work of the agent is fetched in a thread of the service; the deletion goes on when the call ends
/// (the new list), or ends with [`NICHT_GEHOLT`].
pub(crate) const WIRD_GEHOLT: &str = "agent_wird_geholt";
/// The reason in the list of a session whose "Lauf starten" ended hard (signal) and whose bundle the service could not fetch afterwards:
/// the code of "Lauf starten" for it, passed on.
pub(crate) const BUENDEL: &str = "lauf.git_buendel";
/// `Loeschen` with the field `verlust` is refused: the service offered no stand of a loss for this session before (the field is never the
/// first step).
pub(crate) const VERLUST_OHNE_ANGEBOT: &str = "verlust_ohne_angebot";
/// `Loeschen` with the field `verlust` is refused: the field names another stand than the one the service offered last, or the stand
/// changed since then. Nothing is removed.
pub(crate) const VERLUST_STAND_FALSCH: &str = "verlust_stand_falsch";
/// The code of the line in the log of the service when the person accepted the loss of the work of an agent.
pub(crate) const VERLUST_ANGENOMMEN: &str = "agent_verlust_angenommen";

/// What the field `git` of the start file says, and the folder of the agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GitFeld {
    pub(crate) repo: String,
    pub(crate) name: String,
    pub(crate) grundzweig: String,
    /// The folder of the agent: the `arbeitsordner` of the start file.
    pub(crate) arbeitsordner: String,
}

/// The bytes of a start file with the field `git` set and the working folder of the agent: `bytes` is what `start::schreiben` gives for
/// a start without the field. The field goes in its place of the writer (after `berater`, before `marker`), and the result must read
/// back with the crate `start` to exactly the same values and to exactly the same bytes; else `None` and no start (fail closed: a form of
/// the crate that the service does not know leaves the field out of the file and ends in `lauf.git_aufbau grund=angaben`, never in a
/// start without the gate).
pub(crate) fn einsetzen(bytes: Vec<u8>, git: &GitFeld) -> Option<Vec<u8>> {
    use einstellungen::json::text_schreiben;
    let alt = start::lesen_datei(&bytes).ok()?.arbeitsordner().to_owned();
    let text = String::from_utf8(bytes).ok()?;
    if !text.ends_with('}') {
        return None;
    }
    let vorher = format!("\"arbeitsordner\":{}", text_schreiben(&alt));
    let nachher = format!("\"arbeitsordner\":{}", text_schreiben(&git.arbeitsordner));
    if text.matches(&vorher).count() != 1 {
        return None;
    }
    let text = text.replacen(&vorher, &nachher, 1);
    let feld = format!(
        ",\"git\":{{\"repo\":{},\"name\":{},\"grundzweig\":{}}}",
        text_schreiben(&git.repo),
        text_schreiben(&git.name),
        text_schreiben(&git.grundzweig),
    );
    // a text in the file has no bare `"`, so the first `,"marker":{` is the key
    let stelle = text.find(",\"marker\":{").unwrap_or_else(|| text.len() - 1);
    let neu = format!("{}{}{}", &text[..stelle], feld, &text[stelle..]);
    let gelesen = start::lesen_datei(neu.as_bytes()).ok()?;
    let g = gelesen.git()?;
    let gleich = g.repo() == git.repo
        && g.name() == git.name
        && g.grundzweig() == git.grundzweig
        && gelesen.arbeitsordner() == git.arbeitsordner;
    (gleich && start::schreiben(&gelesen) == neu.as_bytes()).then(|| neu.into_bytes())
}

/// The field for a start and the folder of the agent (made empty, 0700), or `None` when step 6g does not run for it. `arbeitsordner` is
/// the folder the person chose. Under Windows step 6g is not built, so there it is always `None`.
///
/// # Errors
/// [`OHNE_ZWEIG`] when `HEAD` of the work tree stands on no branch, [`NICHT_LESBAR`] when git cannot read it, [`KEIN_AGENTENORDNER`] when
/// the folder of the agent cannot be made.
#[cfg_attr(not(unix), allow(unused_variables, clippy::unnecessary_wraps))]
pub(crate) fn feld_bestimmen(
    cfg: &Dienststart,
    fassung: u8,
    arbeitsordner: &str,
) -> Result<Option<GitFeld>, Abgelehnt> {
    #[cfg(unix)]
    {
        unix_feld(cfg, fassung, arbeitsordner)
    }
    #[cfg(not(unix))]
    {
        Ok(None)
    }
}

/// Removes what the agent of the chosen folder `arbeitsordner` left at the host: the anchor in the repository of the person, the folder of
/// the agent, its record and, last, its stored name. Nothing to do (and no error) when no name is stored; without a folder only the record
/// and the name go. The branches below `refs/agenten/<name>/zweige/` stay.
///
/// # Errors
/// [`ANKER_NICHT_ENTFERNT`] (nothing is removed then) or [`ORDNER_NICHT_ENTFERNT`].
#[cfg_attr(not(unix), allow(unused_variables, clippy::unnecessary_wraps))]
pub(crate) fn agent_entfernen(
    cfg: &Dienststart,
    fassung: u8,
    arbeitsordner: &str,
) -> Result<(), &'static str> {
    #[cfg(unix)]
    {
        unix_entfernen(cfg, fassung, arbeitsordner)
    }
    #[cfg(not(unix))]
    {
        Ok(())
    }
}

/// What goes lost for one agent when the person accepts the loss (decision of the orchestrator, 15.12.2026): the end of its life stands
/// with [`NICHT_GEHOLT`] (a hard end while the harness ran: no bundle, the record says `geholt: false`) or with [`ANKER_NICHT_ENTFERNT`]
/// because the repository of the person is gone.
#[cfg_attr(not(unix), allow(dead_code))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Verlust {
    /// `agent_nicht_geholt` or `agent_anker_nicht_entfernt`.
    pub(crate) grund: &'static str,
    /// The folder of the agent `<lauf.agenten>/<name>`: it goes with all that lies in it.
    pub(crate) ordner: String,
    /// The commits of the agent that did not reach the repository of the person; `None` when the service does not know it. It never
    /// reads the clone of the agent on the host (only "Lauf starten" does, in its short enclosure): the number is known only as 0, when the
    /// record says `geholt: true`.
    pub(crate) commits: Option<u64>,
    /// The chosen folder of the agent (the key of the end of its life; never in an answer).
    pub(crate) gewaehlt: String,
}

impl Verlust {
    /// The number for the answer and the log: the number, or `unbekannt`.
    pub(crate) fn commits_text(&self) -> String {
        self.commits
            .map_or_else(|| "unbekannt".to_owned(), |n| format!("{n}"))
    }
}

/// The loss the person can accept for the agent of the chosen folder `gewaehlt`, or `None` when its end of life stands for no such
/// reason (or step 6g does not run, or no agent of that folder lives). Only files are looked at; nothing is called.
#[cfg_attr(not(unix), allow(unused_variables))]
pub(crate) fn verlust_bestimmen(cfg: &Dienststart, fassung: u8, gewaehlt: &str) -> Option<Verlust> {
    #[cfg(unix)]
    {
        unix_verlust(cfg, fassung, gewaehlt)
    }
    #[cfg(not(unix))]
    {
        None
    }
}

/// The identifier of the stand of the losses `verluste` of the session `sitzung`: `v-` and 16 hex characters of SHA-256 over the
/// session, and for each agent its reason, its folder and the number of its commits. Another stand has another identifier.
pub(crate) fn verlust_kennung(sitzung: &str, verluste: &[Verlust]) -> String {
    use std::fmt::Write as _;
    let mut daten = format!("verlust\0{sitzung}\0");
    for v in verluste {
        let _ = write!(daten, "{}\0{}\0{}\0", v.grund, v.ordner, v.commits_text());
    }
    format!("v-{}", &formate::kette::sha256_hex(daten.as_bytes())[..16])
}

/// The field `verlust` of the answer: the identifier of the stand and, for each agent, what goes lost.
pub(crate) fn verlust_feld(kennung: &str, verluste: &[Verlust]) -> serde_json::Value {
    let agenten: Vec<serde_json::Value> = verluste
        .iter()
        .map(|v| {
            let commits = v
                .commits
                .map_or_else(|| serde_json::json!("unbekannt"), |n| serde_json::json!(n));
            serde_json::json!({"grund": v.grund, "ordner": v.ordner, "commits": commits})
        })
        .collect();
    serde_json::json!({"kennung": kennung, "agenten": agenten})
}

/// The end of the life of the agent of `gewaehlt` with the loss accepted: as [`agent_entfernen`] without the fetch (the caller does not
/// ask for it), and without the anchor when the repository of the person is gone. When the repository is there, its anchor goes as
/// always, and a failure there ends it with [`ANKER_NICHT_ENTFERNT`]. The branches below `refs/agenten/<name>/zweige/` and the
/// repository of the person stay untouched.
///
/// # Errors
/// [`ANKER_NICHT_ENTFERNT`] or [`ORDNER_NICHT_ENTFERNT`].
#[cfg_attr(not(unix), allow(unused_variables, clippy::unnecessary_wraps))]
pub(crate) fn agent_entfernen_mit_verlust(
    cfg: &Dienststart,
    fassung: u8,
    gewaehlt: &str,
) -> Result<(), &'static str> {
    #[cfg(unix)]
    {
        unix_entfernen_mit(cfg, fassung, gewaehlt, true)
    }
    #[cfg(not(unix))]
    {
        Ok(())
    }
}

/// One line in the log of the service (its standard error) for an accepted loss: the code, the session, the reason and the number of the
/// commits; no path, no name, no content.
pub(crate) fn log_verlust(sitzung: &str, v: &Verlust) {
    use std::io::Write;
    let _ = writeln!(
        std::io::stderr(),
        "wb-dienst: {VERLUST_ANGENOMMEN} {sitzung} {} commits {}",
        v.grund,
        v.commits_text()
    );
}

/// The version of the start structure `start` as the service stored it (0 when it names none).
pub(crate) fn fassung_von(start: &serde_json::Value) -> u8 {
    start
        .get("fassung")
        .and_then(serde_json::Value::as_u64)
        .and_then(|f| u8::try_from(f).ok())
        .unwrap_or(0)
}

/// The call `<lauf.programm> holen --buendel <pfad>` that the service has to make for an agent (contract `start`, point 12, "Nachholen"):
/// when "Lauf starten" ended hard between the bundle and the fetch, the bundle lies in `<zustand>/agenten/<key>/ausgabe/<name>.bundle`.
/// The call runs in a thread of its own ([`Holen::ausfuehren`] never in the loop of the service): it may take up to [`HOLEN_FRIST`].
#[cfg(unix)]
#[derive(Debug, Clone)]
pub(crate) struct Holen {
    agent: String,
    programm: String,
    env: Vec<(String, String)>,
    buendel: PathBuf,
}

/// Under Windows step 6g is not built: no call is ever prepared.
#[cfg(not(unix))]
#[derive(Debug, Clone)]
pub(crate) enum Holen {}

impl Holen {
    /// The folder of the agent the call is for: the key of the jobs of the service.
    #[cfg_attr(not(unix), allow(clippy::unused_self))]
    pub(crate) fn agent(&self) -> &str {
        #[cfg(unix)]
        {
            &self.agent
        }
        #[cfg(not(unix))]
        {
            match *self {}
        }
    }

    /// Makes the call and waits for it, at most [`HOLEN_FRIST`] (standard error goes to the log of the service). Blocks: a thread calls it.
    /// `kinder` holds the pid of the child while it runs: the hunt of the subreaper (`waisen.rs`) leaves it out, because it would
    /// collect the ended child before this thread reads its end (`ECHILD`).
    ///
    /// # Errors
    /// `()` for every exit code other than 0, the end of the frist and a call that does not start.
    #[cfg_attr(not(unix), allow(clippy::unused_self))]
    pub(crate) fn ausfuehren(&self, kinder: &std::sync::Mutex<Vec<u32>>) -> Result<(), ()> {
        #[cfg(unix)]
        {
            holen_aufrufen(&self.programm, &self.env, &self.buendel, kinder)
        }
        #[cfg(not(unix))]
        {
            let _ = kinder;
            match *self {}
        }
    }
}

/// Whether the service has to fetch the work of the agent of the chosen folder `gewaehlt`, and with which call: `Ok(None)` when step
/// 6g does not run, there is no folder of the agent, or no bundle lies there (and, with `vor_ende`, the record does not say "not
/// fetched"). `vor_ende`: the check before the end of the life of the agent; a record that says `geholt: false` without a bundle is
/// an error then, because the work lies only in the folder of the agent. The check only looks at files; it never calls anything.
///
/// # Errors
/// `()` when a place cannot be looked at, the bundle is no regular file or, with `vor_ende`, the work is not fetched and cannot be.
#[cfg_attr(not(unix), allow(unused_variables, clippy::unnecessary_wraps))]
pub(crate) fn nachholen_vorbereiten(
    cfg: &Dienststart,
    fassung: u8,
    gewaehlt: &str,
    vor_ende: bool,
) -> Result<Option<Holen>, ()> {
    #[cfg(unix)]
    {
        unix_vorbereiten(cfg, fassung, gewaehlt, vor_ende)
    }
    #[cfg(not(unix))]
    {
        Ok(None)
    }
}

/// What the start needs: the configuration of "Lauf starten" and the folder of the agents.
#[cfg(unix)]
struct Lage {
    konfig: Konfig,
    /// `lauf.agenten`, `None` without the key.
    wurzel: Option<PathBuf>,
}

/// Whether step 6g runs for a start of version `fassung`: version 2 and the key `ausfuhrtor` in the configuration of "Lauf starten".
/// `None` otherwise.
#[cfg(unix)]
fn lage(cfg: &Dienststart, fassung: u8) -> Option<Lage> {
    if fassung != 2 {
        return None;
    }
    let lauf = cfg.lauf.as_ref()?;
    let konfig = konfig_pfad(cfg.pruefmodus, lauf).and_then(|p| konfig_lesen(&p))?;
    if !konfig.ausfuhrtor {
        return None;
    }
    Some(Lage {
        konfig,
        wurzel: lauf.agenten.as_deref().map(PathBuf::from),
    })
}

/// The ending of the file that keeps the name of the agent of a chosen folder: `<lauf.agenten>/<sha256 of the chosen folder>.name`. A
/// name of an agent has no `.`, so the file is never the folder of an agent.
#[cfg(unix)]
const NAME_ENDUNG: &str = "name";
/// The length of a name: `a-` and 32 hex characters.
#[cfg_attr(not(unix), allow(dead_code))]
const NAME_LAENGE: usize = 34;

/// The key of the chosen folder `gewaehlt`: the sha256 of its path. It names the file of the stored name; it never depends on the name.
#[cfg(unix)]
fn ordner_schluessel(gewaehlt: &str) -> String {
    formate::kette::sha256_hex(gewaehlt.as_bytes())
}

/// The file of the stored name of the agent of the chosen folder `gewaehlt` in the folder of the agents `wurzel`.
#[cfg(unix)]
fn name_datei(wurzel: &Path, gewaehlt: &str) -> PathBuf {
    wurzel.join(format!("{}.{NAME_ENDUNG}", ordner_schluessel(gewaehlt)))
}

/// 16 bytes of the random of the system: `/dev/urandom` under Unix, `ProcessPrng` (through `getrandom`) under Windows, none elsewhere.
/// `None` when the source fails.
#[cfg_attr(not(unix), allow(dead_code))]
fn zufall() -> Option<[u8; 16]> {
    #[cfg(unix)]
    {
        use std::io::Read;
        let mut b = [0_u8; 16];
        std::fs::File::open("/dev/urandom")
            .and_then(|mut f| f.read_exact(&mut b))
            .ok()?;
        Some(b)
    }
    #[cfg(windows)]
    {
        crate::sys::zufall_16()
    }
    #[cfg(not(any(unix, windows)))]
    {
        None
    }
}

/// A new name for an agent of the chosen folder `gewaehlt`: `a-` and the first 32 hex characters of SHA-256 over the path, a NUL byte
/// (no path holds one) and 16 bytes of the random of the system ([`zufall`]). `None` when the random cannot be read (fail closed: no
/// start). It builds under Unix and Windows; under Windows step 6g is not built, so nothing calls it there yet.
#[cfg_attr(not(unix), allow(dead_code))]
fn name_neu(gewaehlt: &str) -> Option<String> {
    let zufall = zufall()?;
    let mut daten = Vec::with_capacity(gewaehlt.len() + 1 + zufall.len());
    daten.extend_from_slice(gewaehlt.as_bytes());
    daten.push(0);
    daten.extend_from_slice(&zufall);
    Some(format!("a-{}", &formate::kette::sha256_hex(&daten)[..32]))
}

/// `a-` and 32 lower-case hex characters.
#[cfg_attr(not(unix), allow(dead_code))]
fn ist_name(text: &str) -> bool {
    text.len() == NAME_LAENGE
        && text
            .strip_prefix("a-")
            .is_some_and(|h| h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
}

/// The stored name of the agent of the chosen folder `gewaehlt`; `Ok(None)` when there is none (no agent of that folder lives).
///
/// # Errors
/// `()` when the file is a link, no regular file, not of the own user, not exactly a name, or cannot be read (fail closed).
#[cfg(unix)]
fn name_lesen(wurzel: &Path, gewaehlt: &str) -> Result<Option<String>, ()> {
    use rustix::fs::{FileType, Mode, OFlags};
    use std::io::Read;
    let fd = match rustix::fs::open(
        name_datei(wurzel, gewaehlt),
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK,
        Mode::empty(),
    ) {
        Ok(fd) => fd,
        Err(rustix::io::Errno::NOENT) => return Ok(None),
        Err(_) => return Err(()),
    };
    let st = rustix::fs::fstat(&fd).map_err(|_| ())?;
    if FileType::from_raw_mode(st.st_mode) != FileType::RegularFile
        || st.st_uid != rustix::process::geteuid().as_raw()
        || usize::try_from(st.st_size).ok() != Some(NAME_LAENGE)
    {
        return Err(());
    }
    let mut text = String::new();
    std::fs::File::from(fd)
        .take(64)
        .read_to_string(&mut text)
        .map_err(|_| ())?;
    ist_name(&text).then_some(Some(text)).ok_or(())
}

/// Stores `name` for the chosen folder `gewaehlt`: a new file `<key>.name.neu` (exclusive, mode 0600, never through a link), `fsync`,
/// `rename` onto the file of the name, `fsync` of the folder. A rest `.neu` of an earlier crash is removed first.
#[cfg(unix)]
fn name_schreiben(wurzel: &Path, gewaehlt: &str, name: &str) -> Result<(), ()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let ziel = name_datei(wurzel, gewaehlt);
    let neu = wurzel.join(format!("{}.{NAME_ENDUNG}.neu", ordner_schluessel(gewaehlt)));
    match std::fs::remove_file(&neu) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return Err(()),
    }
    let mut datei = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&neu)
        .map_err(|_| ())?;
    datei.write_all(name.as_bytes()).map_err(|_| ())?;
    datei.sync_all().map_err(|_| ())?;
    drop(datei);
    std::fs::rename(&neu, &ziel).map_err(|_| ())?;
    std::fs::File::open(wurzel)
        .and_then(|o| o.sync_all())
        .map_err(|_| ())
}

/// Removes the stored name of the agent of the chosen folder `gewaehlt` (the last step of the end of its life). No file is no error.
#[cfg(unix)]
fn name_entfernen(wurzel: &Path, gewaehlt: &str) -> Result<(), ()> {
    match std::fs::remove_file(name_datei(wurzel, gewaehlt)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(()),
    }
}

/// The stored name of the agent of the chosen folder `gewaehlt` and its folder `<lauf.agenten>/<name>`; `Ok(None)` without
/// `lauf.agenten` or without a stored name.
///
/// # Errors
/// `()` when the stored name cannot be read ([`name_lesen`]).
#[cfg(unix)]
fn gespeichert(lage: &Lage, gewaehlt: &str) -> Result<Option<(String, PathBuf)>, ()> {
    let Some(wurzel) = lage.wurzel.as_deref() else {
        return Ok(None);
    };
    Ok(name_lesen(wurzel, gewaehlt)?.map(|n| {
        let agent = wurzel.join(&n);
        (n, agent)
    }))
}

/// The first folder of `gewaehlt` upwards (itself included) that holds a `.git`.
#[cfg(unix)]
fn repo_von(gewaehlt: &str) -> Option<&Path> {
    Path::new(gewaehlt).ancestors().find(|o| punkt_git_da(o))
}

#[cfg(unix)]
fn unix_feld(cfg: &Dienststart, fassung: u8, gewaehlt: &str) -> Result<Option<GitFeld>, Abgelehnt> {
    let Some(lage) = lage(cfg, fassung) else {
        return Ok(None);
    };
    let Some(repo) = repo_von(gewaehlt).and_then(Path::to_str) else {
        return Ok(None);
    };
    let kein = || Abgelehnt::fest(KEIN_AGENTENORDNER);
    let wurzel = lage.wurzel.as_deref().ok_or_else(kein)?;
    if !agentenort_gut(cfg, &lage.konfig, wurzel) {
        return Err(kein());
    }
    // the stored name of the agent of this chosen folder; at the first start of an agent a new one, stored below before its folder
    let (name, neu) = match name_lesen(wurzel, gewaehlt) {
        Ok(Some(name)) => (name, false),
        Ok(None) => (name_neu(gewaehlt).ok_or_else(kein)?, true),
        Err(()) => return Err(kein()),
    };
    let agent = wurzel.join(&name);
    let agent_text = agent.to_str().ok_or_else(kein)?;
    // the zweig first: a start that ends here leaves no name and no folder behind
    let grundzweig = match eintrag_zweig(agent_text, &name, lage.konfig.zustand.as_deref()) {
        Some(zweig) => zweig,
        None => zweig_lesen(Path::new(repo)).map_err(Abgelehnt::fest)?,
    };
    if neu {
        // a new name never takes over a folder that is there
        match std::fs::symlink_metadata(&agent) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            _ => return Err(kein()),
        }
        name_schreiben(wurzel, gewaehlt, &name).map_err(|()| kein())?;
    }
    agentenordner_anlegen(&agent).map_err(|()| kein())?;
    Ok(Some(GitFeld {
        repo: repo.to_owned(),
        name,
        grundzweig,
        arbeitsordner: agent_text.to_owned(),
    }))
}

#[cfg(unix)]
fn unix_entfernen(cfg: &Dienststart, fassung: u8, gewaehlt: &str) -> Result<(), &'static str> {
    unix_entfernen_mit(cfg, fassung, gewaehlt, false)
}

/// The repository of the person is gone for the chosen folder `gewaehlt`: no folder from it upwards holds a `.git` (every look says
/// "not there"), or the `.git` of a linked work tree names a common git folder that is not there. A place that cannot be looked at is
/// no "gone" (fail closed: the anchor is tried and the loss is not offered).
#[cfg(unix)]
fn repo_weg(gewaehlt: &str) -> bool {
    use std::io::ErrorKind::{NotADirectory, NotFound};
    let Some(repo) = repo_von(gewaehlt) else {
        return true;
    };
    gemeinsamer_ordner(repo).is_some_and(|g| {
        matches!(std::fs::symlink_metadata(g), Err(e) if matches!(e.kind(), NotFound | NotADirectory))
    })
}

#[cfg(unix)]
fn unix_verlust(cfg: &Dienststart, fassung: u8, gewaehlt: &str) -> Option<Verlust> {
    use std::io::ErrorKind::{NotADirectory, NotFound};
    let lage = lage(cfg, fassung)?;
    let (name, agent) = gespeichert(&lage, gewaehlt).ok()??;
    // without its folder no work of the agent can go lost; the end of its life needs no acceptance then
    if !std::fs::symlink_metadata(&agent).is_ok_and(|m| m.is_dir()) {
        return None;
    }
    let agent_text = agent.to_str()?;
    let zustand = lage.konfig.zustand.as_deref();
    let geholt = zustand.and_then(|z| eintrag_geholt(agent_text, z));
    // the case of `nachholen_vorbereiten` before the end: no bundle, and the record says "not fetched"
    let ohne_buendel = zustand.is_some_and(|z| {
        let hash = formate::kette::sha256_hex(agent_text.as_bytes());
        let buendel = z
            .join(EINTRAEGE)
            .join(&hash)
            .join(AUSGABE)
            .join(format!("{name}.bundle"));
        matches!(std::fs::symlink_metadata(buendel), Err(e) if matches!(e.kind(), NotFound | NotADirectory))
    });
    let grund = if ohne_buendel && geholt == Some(false) {
        NICHT_GEHOLT
    } else if repo_weg(gewaehlt) {
        ANKER_NICHT_ENTFERNT
    } else {
        return None;
    };
    Some(Verlust {
        grund,
        ordner: agent_text.to_owned(),
        commits: (geholt == Some(true)).then_some(0),
        gewaehlt: gewaehlt.to_owned(),
    })
}

/// [`unix_entfernen`]; `verlust`: the person accepted the loss, and a repository that is gone ([`repo_weg`]) leaves out the anchor.
#[cfg(unix)]
fn unix_entfernen_mit(
    cfg: &Dienststart,
    fassung: u8,
    gewaehlt: &str,
    verlust: bool,
) -> Result<(), &'static str> {
    use std::os::fd::AsFd;
    let Some(lage) = lage(cfg, fassung) else {
        return Ok(());
    };
    // no stored name: no agent of this chosen folder lives, there is nothing to remove, and no error
    let (name, agent) = match gespeichert(&lage, gewaehlt) {
        Ok(Some(x)) => x,
        Ok(None) => return Ok(()),
        Err(()) => return Err(ORDNER_NICHT_ENTFERNT),
    };
    let wurzel = agent.parent().ok_or(ORDNER_NICHT_ENTFERNT)?;
    let da = match std::fs::symlink_metadata(&agent) {
        Ok(_) => true,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Err(_) => return Err(ORDNER_NICHT_ENTFERNT),
    };
    // without a folder (a start that ended before it, or a second try after the folder went) only the record and the name remain
    if da {
        // the work is fetched before (`nachholen_vorbereiten` and a thread of the service); here only what remains is removed. The
        // anchor first: it is the part that can fail for a reason outside the service, and a failure leaves everything as it is. With
        // the loss accepted and the repository gone there is no anchor to remove (decision of the orchestrator, 15.12.2026)
        if !(verlust && repo_weg(gewaehlt)) {
            let repo = repo_von(gewaehlt).ok_or(ANKER_NICHT_ENTFERNT)?;
            anker_entfernen(repo, &name).map_err(|()| ANKER_NICHT_ENTFERNT)?;
        }
        // the folder of the agent, through the descriptor of the folder of the agents
        let fd = rustix::fs::openat(
            rustix::fs::CWD,
            wurzel,
            crate::loeschen::ORDNER_OFFEN,
            rustix::fs::Mode::empty(),
        )
        .map_err(|_| ORDNER_NICHT_ENTFERNT)?;
        let st = rustix::fs::fstat(&fd).map_err(|_| ORDNER_NICHT_ENTFERNT)?;
        if st.st_uid != crate::sys::euid() {
            return Err(ORDNER_NICHT_ENTFERNT);
        }
        if !crate::loeschen::ordner_entfernen(fd.as_fd(), &name) {
            return Err(ORDNER_NICHT_ENTFERNT);
        }
        if std::fs::symlink_metadata(&agent).is_ok() {
            return Err(ORDNER_NICHT_ENTFERNT);
        }
    }
    // the record of "Lauf starten" for this folder: without it a later agent in a new folder of the same name would be taken for a
    // later start of this one
    if let (Some(zustand), Some(agent_text)) = (lage.konfig.zustand.as_deref(), agent.to_str()) {
        let hash = formate::kette::sha256_hex(agent_text.as_bytes());
        for endung in ["json", "neu", "sperre"] {
            let datei = zustand.join(EINTRAEGE).join(format!("{hash}.{endung}"));
            match std::fs::remove_file(&datei) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => return Err(ORDNER_NICHT_ENTFERNT),
            }
        }
    }
    // the name goes last: a failure before leaves it, and the next try finds the same agent; the next start makes a new one
    name_entfernen(wurzel, gewaehlt).map_err(|()| ORDNER_NICHT_ENTFERNT)
}

#[cfg(unix)]
fn unix_vorbereiten(
    cfg: &Dienststart,
    fassung: u8,
    gewaehlt: &str,
    vor_ende: bool,
) -> Result<Option<Holen>, ()> {
    use std::io::ErrorKind::{NotADirectory, NotFound};
    let Some(lage) = lage(cfg, fassung) else {
        return Ok(None);
    };
    // the stored name: no name, no agent and nothing to fetch
    let Some((name, agent)) = gespeichert(&lage, gewaehlt)? else {
        return Ok(None);
    };
    let (Some(agent), Some(zustand), Some(lauf)) = (
        agent.to_str(),
        lage.konfig.zustand.as_deref(),
        cfg.lauf.as_ref(),
    ) else {
        return Ok(None);
    };
    match std::fs::symlink_metadata(agent) {
        Ok(_) => {}
        Err(e) if matches!(e.kind(), NotFound | NotADirectory) => return Ok(None),
        Err(_) => return Err(()),
    }
    let hash = formate::kette::sha256_hex(agent.as_bytes());
    let buendel = zustand
        .join(EINTRAEGE)
        .join(&hash)
        .join(AUSGABE)
        .join(format!("{name}.bundle"));
    match std::fs::symlink_metadata(&buendel) {
        Ok(m) if m.is_file() => {
            return Ok(Some(Holen {
                agent: agent.to_owned(),
                programm: lauf.programm.clone(),
                env: lauf.env.clone(),
                buendel,
            }));
        }
        Err(e) if matches!(e.kind(), NotFound | NotADirectory) => {}
        Ok(_) | Err(_) => return Err(()),
    }
    // no bundle: with `vor_ende` the record must not say "not fetched" (a hard end during the harness leaves no bundle, and the work
    // then lies only in the folder of the agent; the next start of "Lauf starten" fetches it)
    if vor_ende && eintrag_geholt(agent, zustand) == Some(false) {
        return Err(());
    }
    Ok(None)
}

/// The field `geholt` of the record of the agent whose folder is `agent`, when there is a record in the form of "Lauf starten".
#[cfg(unix)]
fn eintrag_geholt(agent: &str, zustand: &Path) -> Option<bool> {
    let hash = formate::kette::sha256_hex(agent.as_bytes());
    let datei = zustand.join(EINTRAEGE).join(format!("{hash}.json"));
    let m = std::fs::symlink_metadata(&datei).ok()?;
    if !m.is_file() || m.len() > KONFIG_MAX {
        return None;
    }
    let wert: serde_json::Value = serde_json::from_slice(&std::fs::read(&datei).ok()?).ok()?;
    wert.get("geholt")?.as_bool()
}

/// The call `<programm> holen --buendel <buendel>` with the environment of `lauf.env` (the one the sessions get), started in `/` and
/// waited for at most [`HOLEN_FRIST`]; standard error goes to the log of the service. `Ok` only for exit code 0.
#[cfg(unix)]
fn holen_aufrufen(
    programm: &str,
    env: &[(String, String)],
    buendel: &Path,
    kinder: &std::sync::Mutex<Vec<u32>>,
) -> Result<(), ()> {
    use std::process::{Command, Stdio};
    let mut kind = Command::new(programm)
        .env_clear()
        .envs(env.iter().map(|(k, v)| (k, v)))
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .args(["holen", "--buendel"])
        .arg(buendel)
        .spawn()
        .map_err(|e| log_holen(&format!("does not start ({:?})", e.kind())))?;
    let pid = kind.id();
    if let Ok(mut g) = kinder.lock() {
        g.push(pid);
    }
    let ergebnis = holen_warten(&mut kind);
    if let Ok(mut g) = kinder.lock() {
        g.retain(|p| *p != pid);
    }
    ergebnis
}

/// Waits for the child of the call, at most [`HOLEN_FRIST`]; the child is killed and collected when the frist is over.
#[cfg(unix)]
fn holen_warten(kind: &mut std::process::Child) -> Result<(), ()> {
    let ende = std::time::Instant::now() + HOLEN_FRIST;
    loop {
        match kind.try_wait() {
            Ok(Some(status)) => {
                return status
                    .success()
                    .then_some(())
                    .ok_or_else(|| log_holen(&format!("ended with {status}")));
            }
            Ok(None) if std::time::Instant::now() < ende => {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            other => {
                let _ = kind.kill();
                let _ = kind.wait();
                log_holen(if other.is_ok() {
                    "frist over"
                } else {
                    "cannot be waited for"
                });
                return Err(());
            }
        }
    }
}

/// One line on the standard error of the service for a failed call `holen --buendel` (no path, no content).
#[cfg(unix)]
fn log_holen(was: &str) {
    use std::io::Write;
    let _ = writeln!(std::io::stderr(), "wb-dienst: holen --buendel: {was}");
}

/// How long the service waits for `holen --buendel`: more than the 120 s of every step of "Lauf starten".
#[cfg(unix)]
const HOLEN_FRIST: std::time::Duration = std::time::Duration::from_secs(150);

/// The folder of the agents `wurzel` is fit to hold a working folder of an agent: a real folder of the own user with mode 0700 (no link),
/// outside every work tree, and without an overlap with a place of the service (socket folder, sessions, conversations, target lists,
/// runtime, draft state, chain, markers, settings, Bestand) or of "Lauf starten" (home, state folder, folders of the sessions, runtime,
/// conversations, program folders). A place that cannot be judged counts as an overlap (fail closed).
#[cfg(unix)]
fn agentenort_gut(cfg: &Dienststart, konfig: &Konfig, wurzel: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let Ok(m) = std::fs::symlink_metadata(wurzel) else {
        return false;
    };
    if !m.is_dir() || m.uid() != rustix::process::geteuid().as_raw() || m.mode() & 0o777 != 0o700 {
        return false;
    }
    let Ok(echt) = std::fs::canonicalize(wurzel) else {
        return false;
    };
    // `lauf.agenten` names a real folder: no link anywhere in its path
    if echt != wurzel {
        return false;
    }
    if echt.ancestors().any(punkt_git_da) {
        return false;
    }
    let mut fremd: Vec<PathBuf> = konfig.orte.clone();
    fremd.push(PathBuf::from(&cfg.ordner));
    if let Some(l) = cfg.lauf.as_ref() {
        for p in [
            &l.sitzungen,
            &l.gespraeche,
            &l.ziellisten,
            &l.laufzeit,
            &l.entwurf,
            &l.protokoll,
            &l.marker_ordner,
            &l.bestand,
        ]
        .into_iter()
        .flatten()
        {
            fremd.push(PathBuf::from(p));
        }
        fremd.push(PathBuf::from(&l.einstellungen));
    }
    fremd.iter().all(|f| {
        let f = std::fs::canonicalize(f).unwrap_or_else(|_| f.clone());
        !ueberlappt(&echt, &f)
    })
}

/// One path contains the other (or both are the same).
#[cfg(unix)]
fn ueberlappt(a: &Path, b: &Path) -> bool {
    a.starts_with(b) || b.starts_with(a)
}

/// Makes the folder of the agent `agent` when it is missing (0700, never replacing anything). An existing one must be a real folder of
/// the own user with mode 0700: the agent's clone of an earlier start lies there, and "Lauf starten" judges whether it is the first start.
#[cfg(unix)]
fn agentenordner_anlegen(agent: &Path) -> Result<(), ()> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
    match std::fs::DirBuilder::new().mode(0o700).create(agent) {
        Ok(()) => {
            // the umask may have narrowed the mode, never widened it; make the mode exact
            std::fs::set_permissions(agent, std::fs::Permissions::from_mode(0o700))
                .map_err(|_| ())?;
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(_) => return Err(()),
    }
    let m = std::fs::symlink_metadata(agent).map_err(|_| ())?;
    let gut =
        m.is_dir() && m.uid() == rustix::process::geteuid().as_raw() && m.mode() & 0o777 == 0o700;
    gut.then_some(()).ok_or(())
}

/// The most bytes of `lauf.json`, as in "Lauf starten".
#[cfg(unix)]
const KONFIG_MAX: u64 = 65_536;
/// The configuration of the delivered build.
#[cfg(unix)]
const KONFIG_PFAD: &str = "/etc/werkbank/lauf.json";
/// The fixed program of every git call, as in "Lauf starten".
#[cfg(unix)]
const GIT: &str = "/usr/bin/git";
/// The folder of the records of the agents in the state folder of "Lauf starten" (`<zustand>/agenten/<sha256>.json`; also the folder of
/// the bundles `<zustand>/agenten/<sha256>/ausgabe/<name>.bundle`).
#[cfg(unix)]
const EINTRAEGE: &str = "agenten";
/// The folder of the bundles of an agent below `<zustand>/agenten/<sha256>`.
#[cfg(unix)]
const AUSGABE: &str = "ausgabe";
/// The environment of every git call: the one of the host calls of "Lauf starten" (contract 1, point 6), nothing of our own.
#[cfg(unix)]
const UMGEBUNG: [(&str, &str); 9] = [
    ("PATH", "/usr/bin:/bin"),
    ("LC_ALL", "C"),
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_CONFIG_GLOBAL", "/dev/null"),
    ("GIT_ALLOW_PROTOCOL", "https:ssh"),
    ("GIT_PROXY_COMMAND", ""),
    ("GIT_TERMINAL_PROMPT", "0"),
    ("GIT_OPTIONAL_LOCKS", "0"),
    ("GIT_NO_LAZY_FETCH", "1"),
];
/// The settings on the command line of every git call, as in "Lauf starten".
#[cfg(unix)]
const FESTE_WERTE: [&str; 9] = [
    "core.hooksPath=/dev/null",
    "core.fsmonitor=false",
    "protocol.ext.allow=never",
    "core.sshCommand=ssh",
    "core.gitProxy=",
    "credential.helper=",
    "core.askPass=",
    "gc.auto=0",
    "maintenance.auto=false",
];

/// What the service needs of the own configuration of "Lauf starten".
#[cfg(unix)]
struct Konfig {
    /// The key `ausfuhrtor` is there: step 6g runs.
    ausfuhrtor: bool,
    /// The state folder, where the records of the agents lie.
    zustand: Option<PathBuf>,
    /// The places of "Lauf starten" that no folder of an agent may overlap: `heim`, `zustand`, `sitzungen`, `gespraeche`, `laufzeit`
    /// and every folder of `programmordner`.
    orte: Vec<PathBuf>,
}

/// Where the configuration of "Lauf starten" stands: the file of the test aid `lauf.laufkonfig`, in the test mode `lauf.json` beside
/// the program, else the file of the delivered build.
#[cfg(unix)]
fn konfig_pfad(pruefmodus: bool, lauf: &crate::startdatei::Lauf) -> Option<PathBuf> {
    if let Some(p) = lauf.laufkonfig.as_deref() {
        return Some(PathBuf::from(p));
    }
    if pruefmodus {
        let programm = std::fs::canonicalize(&lauf.programm).ok()?;
        return Some(programm.parent()?.join("lauf.json"));
    }
    Some(PathBuf::from(KONFIG_PFAD))
}

/// The file as "Lauf starten" takes it: a regular file that no other user may write, owned by root or by the own user, up to
/// 64 KiB. Every fault is `None`: no key, so no field; "Lauf starten" reads the file again with the full check and ends a start in a
/// repository without the field with `lauf.git_aufbau grund=angaben` (fail closed).
#[cfg(unix)]
fn konfig_lesen(pfad: &Path) -> Option<Konfig> {
    use serde_json::Value;
    use std::io::Read;
    use std::os::unix::fs::MetadataExt;
    let datei = std::fs::File::open(pfad).ok()?;
    let m = datei.metadata().ok()?;
    let eigen = rustix::process::geteuid().as_raw();
    if !m.is_file() || m.mode() & 0o022 != 0 || (m.uid() != 0 && m.uid() != eigen) {
        return None;
    }
    let mut roh = Vec::new();
    datei.take(KONFIG_MAX + 1).read_to_end(&mut roh).ok()?;
    if u64::try_from(roh.len()).ok()? > KONFIG_MAX {
        return None;
    }
    let wert: Value = serde_json::from_slice(&roh).ok()?;
    let pfad_von = |k: &str| {
        wert.get(k)
            .and_then(Value::as_str)
            .filter(|z| z.starts_with('/'))
            .map(PathBuf::from)
    };
    let mut orte: Vec<PathBuf> = ["heim", "zustand", "sitzungen", "gespraeche", "laufzeit"]
        .iter()
        .filter_map(|k| pfad_von(k))
        .collect();
    if let Some(liste) = wert.get("programmordner").and_then(Value::as_array) {
        orte.extend(
            liste
                .iter()
                .filter_map(Value::as_str)
                .filter(|z| z.starts_with('/'))
                .map(PathBuf::from),
        );
    }
    Some(Konfig {
        ausfuhrtor: wert.get("ausfuhrtor").is_some_and(Value::is_object),
        zustand: pfad_von("zustand"),
        orte,
    })
}

/// `.git` (file, folder or anything else) lies in `ordner`; a place that cannot be looked at counts as one (fail closed), as in
/// "Lauf starten".
#[cfg(unix)]
fn punkt_git_da(ordner: &Path) -> bool {
    use std::io::ErrorKind::{NotADirectory, NotFound};
    !matches!(std::fs::symlink_metadata(ordner.join(".git")), Err(e) if matches!(e.kind(), NotFound | NotADirectory))
}

/// The branch of the record of the agent in the state folder, when there is one for this folder and this name. The record is the file
/// `<zustand>/agenten/<sha256 of the folder of the agent>.json` of "Lauf starten" (point 1); a record in another form counts as none,
/// and "Lauf starten" ends the start on it.
#[cfg(unix)]
fn eintrag_zweig(agent: &str, name: &str, zustand: Option<&Path>) -> Option<String> {
    use serde_json::Value;
    let hash = formate::kette::sha256_hex(agent.as_bytes());
    let datei = zustand?.join(EINTRAEGE).join(format!("{hash}.json"));
    let m = std::fs::symlink_metadata(&datei).ok()?;
    if !m.is_file() || m.len() > KONFIG_MAX {
        return None;
    }
    let wert: Value = serde_json::from_slice(&std::fs::read(&datei).ok()?).ok()?;
    let eigener = wert.get("agent").and_then(Value::as_str) == Some(agent)
        && wert.get("name").and_then(Value::as_str) == Some(name);
    eigener
        .then(|| wert.get("grundzweig")?.as_str().map(str::to_owned))
        .flatten()
}

/// The git folder whose `HEAD` is the one of the work tree `repo`: `<repo>/.git`, or the folder that the file `.git` of a linked
/// work tree names (`gitdir: <absolute path>` and one LF).
#[cfg(unix)]
fn kopf_ordner(repo: &Path) -> Option<PathBuf> {
    let punkt_git = repo.join(".git");
    let m = std::fs::symlink_metadata(&punkt_git).ok()?;
    if m.is_dir() {
        return Some(punkt_git);
    }
    if !m.is_file() || m.len() > 4096 {
        return None;
    }
    let text = std::fs::read_to_string(&punkt_git).ok()?;
    let pfad = text.strip_prefix("gitdir: ")?.strip_suffix('\n')?;
    (pfad.starts_with('/') && !pfad.contains('\n')).then(|| PathBuf::from(pfad))
}

/// The common git folder of the work tree `repo`: `<repo>/.git`, or, for a linked work tree, the folder above `worktrees/<name>` that its
/// file `.git` names.
#[cfg(unix)]
fn gemeinsamer_ordner(repo: &Path) -> Option<PathBuf> {
    let kopf = kopf_ordner(repo)?;
    if kopf == repo.join(".git") {
        return Some(kopf);
    }
    let worktrees = kopf.parent()?;
    worktrees
        .ends_with("worktrees")
        .then(|| worktrees.parent().map(Path::to_path_buf))?
}

/// One git call with the fixed values of the host calls of "Lauf starten": `/usr/bin/git`, start in `/`, a cleared environment with
/// [`UMGEBUNG`], [`FESTE_WERTE`], an explicit git folder; nothing of our own environment goes through. The exit code (`None` for a
/// signal) and standard output; `None` when git does not start.
#[cfg(unix)]
fn git(git_ordner: &Path, args: &[&str]) -> Option<(Option<i32>, Vec<u8>)> {
    use std::ffi::OsString;
    use std::process::{Command, Stdio};
    let mut ordner = OsString::from("--git-dir=");
    ordner.push(git_ordner);
    let mut befehl = Command::new(GIT);
    befehl
        .env_clear()
        .envs(UMGEBUNG)
        .current_dir("/")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .arg("--no-replace-objects");
    for wert in FESTE_WERTE {
        befehl.arg("-c").arg(wert);
    }
    let aus = befehl.arg(ordner).args(args).output().ok()?;
    Some((aus.status.code(), aus.stdout))
}

/// The branch the work tree `repo` stands on, without `refs/heads/`.
#[cfg(unix)]
fn zweig_lesen(repo: &Path) -> Result<String, &'static str> {
    let git_ordner = kopf_ordner(repo).ok_or(NICHT_LESBAR)?;
    let (code, aus) = git(&git_ordner, &["symbolic-ref", "-q", "HEAD"]).ok_or(NICHT_LESBAR)?;
    match code {
        Some(0) => String::from_utf8(aus)
            .ok()
            .and_then(|t| {
                t.strip_suffix('\n')
                    .and_then(|z| z.strip_prefix("refs/heads/"))
                    .filter(|z| !z.is_empty() && !z.contains('\n'))
                    .map(str::to_owned)
            })
            .ok_or(NICHT_LESBAR),
        // `-q`: a `HEAD` that names no branch is exit code 1 without a message
        Some(1) => Err(OHNE_ZWEIG),
        _ => Err(NICHT_LESBAR),
    }
}

/// Removes the anchor `refs/agenten/<name>/basis` in the repository of the person `repo`. No anchor (a full copy has none) is no error.
/// The branches below `refs/agenten/<name>/zweige/` are not touched.
#[cfg(unix)]
fn anker_entfernen(repo: &Path, name: &str) -> Result<(), ()> {
    let git_ordner = gemeinsamer_ordner(repo).ok_or(())?;
    let anker = format!("refs/agenten/{name}/basis");
    let (code, aus) = git(
        &git_ordner,
        &["for-each-ref", "--format=%(objectname)", &anker],
    )
    .ok_or(())?;
    if code != Some(0) {
        return Err(());
    }
    if aus.is_empty() {
        return Ok(());
    }
    let (code, _) = git(&git_ordner, &["update-ref", "-d", &anker]).ok_or(())?;
    (code == Some(0)).then_some(()).ok_or(())
}

/// The name of an agent under Unix and Windows: the source of the random builds on both systems.
#[cfg(all(test, any(unix, windows)))]
mod tests_name {
    use super::{ist_name, name_neu, zufall};

    #[test]
    fn ein_neuer_name_hat_die_form_und_ist_jedes_mal_ein_anderer() {
        let a = name_neu("/srv/projekt").expect("random");
        let b = name_neu("/srv/projekt").expect("random");
        assert!(ist_name(&a) && ist_name(&b), "{a} {b}");
        assert_ne!(a, b);
        // two draws of the random differ
        assert_ne!(zufall(), zufall());
        for falsch in [
            "",
            "a-",
            "b-0123456789abcdef0123456789abcdef",
            "a-0123456789ABCDEF0123456789abcdef",
        ] {
            assert!(!ist_name(falsch), "{falsch}");
        }
        assert!(ist_name("a-0123456789abcdef0123456789abcdef"));
    }
}

#[cfg(all(test, unix))]
mod tests {
    #![allow(clippy::many_single_char_names)]
    use super::*;
    use crate::starten::{start_form, startdatei_inhalt, startdatei_inhalt_git};
    use serde_json::json;
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;

    /// A fresh folder of the test, by its real path: under macOS `/tmp` is a link to `/private/tmp`, and the folder of the agents
    /// must name a real folder with no link in its path ([`agentenort_gut`]), so every place below it is built from the real path.
    fn temp(name: &str) -> PathBuf {
        let p = PathBuf::from(format!("/tmp/dienst-gf-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).expect("dir");
        std::fs::canonicalize(&p).expect("real path")
    }

    /// A git call of the test with its own identity and none of the configuration of the user.
    fn git(ordner: &Path, args: &[&str]) {
        let aus = Command::new(GIT)
            .env_clear()
            .envs([
                ("PATH", "/usr/bin:/bin"),
                ("GIT_CONFIG_GLOBAL", "/dev/null"),
                ("GIT_CONFIG_NOSYSTEM", "1"),
                ("GIT_AUTHOR_NAME", "t"),
                ("GIT_AUTHOR_EMAIL", "t@example.invalid"),
                ("GIT_COMMITTER_NAME", "t"),
                ("GIT_COMMITTER_EMAIL", "t@example.invalid"),
            ])
            .current_dir(ordner)
            .args(args)
            .output()
            .expect("git starts");
        assert!(
            aus.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&aus.stderr)
        );
    }

    /// A repository with one commit on `main`.
    fn repo(name: &str) -> PathBuf {
        let o = temp(name);
        git(&o, &["init", "-q", "-b", "main"]);
        git(&o, &["commit", "-q", "--allow-empty", "-m", "x"]);
        o
    }

    fn anfrage() -> start::Startanfrage {
        start_form(
            &json!({"fassung": 2, "harness": "claude", "modell": "m", "route": "cloud-beispiel",
            "kunde": null, "arbeitsordner": "/tmp/p", "effort": null, "name": null}),
        )
        .expect("request")
    }

    fn feld() -> GitFeld {
        GitFeld {
            repo: "/srv/person".to_owned(),
            name: "a-0123456789abcdef0123456789abcdef".to_owned(),
            grundzweig: "feature/x".to_owned(),
            arbeitsordner: "/var/agenten/a-0123456789abcdef0123456789abcdef".to_owned(),
        }
    }

    #[test]
    fn das_feld_geht_in_die_datei_und_der_leser_nimmt_es_an() {
        let ohne = startdatei_inhalt(&anfrage(), "s-4", None, None).expect("bytes");
        let mit =
            startdatei_inhalt_git(&anfrage(), "s-4", None, None, Some(&feld())).expect("bytes");
        assert!(!String::from_utf8_lossy(&ohne).contains("\"git\""));
        assert_ne!(ohne, mit);
        let gelesen = start::lesen_datei(&mit).expect("the reader takes it");
        let g = gelesen.git().expect("field");
        assert_eq!(
            (g.repo(), g.name(), g.grundzweig()),
            (
                "/srv/person",
                "a-0123456789abcdef0123456789abcdef",
                "feature/x"
            )
        );
        // the same start file without the field reads without it, and writes back to the same bytes
        assert!(start::lesen_datei(&ohne).expect("without").git().is_none());
    }

    #[test]
    fn das_feld_steht_auch_mit_marker_an_seinem_platz() {
        let marker =
            start::Marker::neu(vec!["A-1".to_owned(), "B-2".to_owned()], "/tmp/m").expect("marker");
        let mit =
            startdatei_inhalt_git(&anfrage(), "s-4", Some(&marker), Some("s-1"), Some(&feld()))
                .expect("bytes");
        let gelesen = start::lesen_datei(&mit).expect("the reader takes it");
        assert_eq!(gelesen.marker(), Some(&marker));
        assert_eq!(gelesen.fortsetzung_von(), Some("s-1"));
        assert_eq!(
            gelesen.git().map(start::GitAngaben::grundzweig),
            Some("feature/x")
        );
        assert_eq!(start::schreiben(&gelesen), mit);
    }

    #[test]
    fn ein_feld_gegen_die_form_gibt_keine_datei() {
        for aendern in [
            |g: &mut GitFeld| g.grundzweig = "HEAD".to_owned(),
            |g: &mut GitFeld| g.grundzweig = "a..b".to_owned(),
            |g: &mut GitFeld| g.name = "Gross".to_owned(),
            |g: &mut GitFeld| g.name = "a".repeat(65),
            |g: &mut GitFeld| g.repo = "relativ".to_owned(),
            |g: &mut GitFeld| g.repo = "/srv/../person".to_owned(),
            |g: &mut GitFeld| g.arbeitsordner = "agent".to_owned(),
            |g: &mut GitFeld| g.arbeitsordner = "/srv/../agent".to_owned(),
        ] {
            let mut g = feld();
            aendern(&mut g);
            assert_eq!(
                startdatei_inhalt_git(&anfrage(), "s-4", None, None, Some(&g)),
                None,
                "{g:?}"
            );
        }
    }

    #[test]
    fn eine_anfrage_der_fassung_1_nimmt_das_feld_nicht() {
        let eins = start_form(
            &json!({"fassung": 1, "harness": "claude", "modell": "m", "route": "cloud-beispiel",
            "kunde": null, "arbeitsordner": "/tmp/p"}),
        )
        .expect("request");
        assert_eq!(
            startdatei_inhalt_git(&eins, "s-4", None, None, Some(&feld())),
            None
        );
        assert!(startdatei_inhalt_git(&eins, "s-4", None, None, None).is_some());
    }

    #[test]
    fn die_ansicht_kann_das_feld_nie_setzen() {
        let a = start_form(
            &json!({"fassung": 2, "harness": "claude", "modell": "m", "route": "cloud-beispiel",
            "kunde": null, "arbeitsordner": "/tmp/p", "effort": null, "name": null,
            "git": {"repo": "/srv/person", "name": "a-1", "grundzweig": "main"}}),
        )
        .expect_err("refused");
        assert_eq!(a.code, "start.schluessel_unbekannt");
    }

    #[test]
    fn der_zweig_kommt_von_git_und_ein_abgetrennter_kopf_ist_keiner() {
        let o = repo("zweig");
        assert_eq!(zweig_lesen(&o), Ok("main".to_owned()));
        git(&o, &["checkout", "-q", "-b", "feature/x"]);
        assert_eq!(zweig_lesen(&o), Ok("feature/x".to_owned()));
        git(&o, &["checkout", "-q", "--detach"]);
        assert_eq!(zweig_lesen(&o), Err(OHNE_ZWEIG));
        // no repository there
        assert_eq!(zweig_lesen(&temp("leer")), Err(NICHT_LESBAR));
        let _ = std::fs::remove_dir_all(&o);
    }

    #[test]
    fn ein_verknuepfter_arbeitsbaum_nennt_seinen_eigenen_zweig() {
        let o = repo("haupt");
        let zweit = temp("zweit");
        std::fs::remove_dir_all(&zweit).expect("remove");
        git(
            &o,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "zwei",
                zweit.to_str().expect("utf8"),
            ],
        );
        assert!(zweit.join(".git").is_file());
        assert_eq!(zweig_lesen(&zweit), Ok("zwei".to_owned()));
        assert_eq!(zweig_lesen(&o), Ok("main".to_owned()));
        let _ = std::fs::remove_dir_all(&o);
        let _ = std::fs::remove_dir_all(&zweit);
    }

    #[test]
    fn git_erbt_keine_variable_des_eigenen_prozesses() {
        // the call names its git folder and clears the environment: a `GIT_DIR` of our own process changes nothing. The test sets
        // none (no unsafe code, no shared state); the fixed list is what is checked.
        assert!(UMGEBUNG.iter().all(|(n, _)| !n.starts_with("GIT_DIR")));
        assert!(FESTE_WERTE.contains(&"credential.helper="));
        assert!(FESTE_WERTE.contains(&"core.askPass="));
        assert_eq!(
            UMGEBUNG.iter().find(|(n, _)| *n == "GIT_NO_LAZY_FETCH"),
            Some(&("GIT_NO_LAZY_FETCH", "1"))
        );
    }

    #[test]
    fn die_datei_der_konfiguration_zaehlt_nur_unter_den_regeln_von_lauf() {
        let o = temp("konfig");
        let schreiben = |name: &str, text: &str, modus: u32| {
            let p = o.join(name);
            std::fs::write(&p, text).expect("write");
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(modus)).expect("mode");
            p
        };
        let gut = schreiben(
            "gut.json",
            r#"{"ausfuhrtor":{"hookordner":"/h"},"zustand":"/z"}"#,
            0o600,
        );
        let k = konfig_lesen(&gut).expect("read");
        assert!(k.ausfuhrtor);
        assert_eq!(k.zustand, Some(PathBuf::from("/z")));
        // the key is an object: a text, `null` or `true` is no gate
        for text in [
            r#"{"ausfuhrtor":"x"}"#,
            r#"{"ausfuhrtor":null}"#,
            r#"{"ausfuhrtor":true}"#,
            "{}",
        ] {
            let p = schreiben("form.json", text, 0o600);
            assert!(!konfig_lesen(&p).expect("read").ausfuhrtor, "{text}");
        }
        // a relative state folder counts as none
        let p = schreiben("rel.json", r#"{"zustand":"z"}"#, 0o600);
        assert_eq!(konfig_lesen(&p).expect("read").zustand, None);
        // every fault is none: others may write, no JSON, too big, missing, a folder
        let offen = schreiben("offen.json", r#"{"ausfuhrtor":{}}"#, 0o666);
        assert!(konfig_lesen(&offen).is_none());
        let gruppe = schreiben("gruppe.json", r#"{"ausfuhrtor":{}}"#, 0o620);
        assert!(konfig_lesen(&gruppe).is_none());
        assert!(konfig_lesen(&schreiben("kaputt.json", "{", 0o600)).is_none());
        let gross = format!("{{\"x\":\"{}\"}}", "a".repeat(70_000));
        assert!(konfig_lesen(&schreiben("gross.json", &gross, 0o600)).is_none());
        assert!(konfig_lesen(&o.join("gibt-es-nicht.json")).is_none());
        assert!(konfig_lesen(&o).is_none());
        let _ = std::fs::remove_dir_all(&o);
    }

    #[test]
    fn der_ort_der_konfiguration_folgt_dem_pruefmodus() {
        let lauf = |programm: &str, konfig: Option<&str>| {
            let mut start = json!({
                "socket": {"ordner": "/tmp/x"},
                "betrachter": {"person": "a", "raum": "r", "ansicht": "fenster"},
                "anfang": {"personen": {"a": {}}},
                "lauf": {"programm": programm, "einstellungen": "/e", "groesse": [80, 24],
                    "env": {"LC_ALL": "C.UTF-8", "PATH": "/usr/bin:/bin", "TERM": "xterm-256color"}},
                "pruefmodus": true
            });
            if let Some(k) = konfig {
                start["lauf"]["laufkonfig"] = json!(k);
            }
            crate::startdatei::pruefen(&start)
                .expect("start file")
                .lauf
                .expect("lauf")
        };
        let o = temp("ort");
        let programm = o.join("lauf");
        std::fs::write(&programm, "").expect("write");
        let p = programm.to_str().expect("utf8");
        assert_eq!(
            konfig_pfad(true, &lauf(p, Some("/k/lauf.json"))),
            Some(PathBuf::from("/k/lauf.json"))
        );
        assert_eq!(
            konfig_pfad(true, &lauf(p, None)),
            Some(
                std::fs::canonicalize(&o)
                    .expect("canonical")
                    .join("lauf.json")
            )
        );
        // the delivered build reads the file of the installation and never the one beside the program
        assert_eq!(
            konfig_pfad(false, &lauf(p, None)),
            Some(PathBuf::from(KONFIG_PFAD))
        );
        let _ = std::fs::remove_dir_all(&o);
    }

    #[test]
    fn der_zweig_des_agenten_folgt_dem_eintrag_von_lauf() {
        let z = temp("zustand");
        let (agent, name) = ("/var/agenten/a-x", "a-x");
        let hash = formate::kette::sha256_hex(agent.as_bytes());
        // without a record: no branch yet (git says it)
        assert_eq!(eintrag_zweig(agent, name, Some(&z)), None);
        let datei = z.join(EINTRAEGE).join(format!("{hash}.json"));
        std::fs::create_dir_all(datei.parent().expect("parent")).expect("dir");
        let eintrag = |agent: &str, name: &str| {
            json!({"fassung": 1, "agent": agent, "git": "/srv/person/.git", "name": name, "grundzweig": "alt",
                "basis": "0".repeat(40), "form": "geteilt"})
        };
        std::fs::write(&datei, eintrag(agent, name).to_string()).expect("write");
        assert_eq!(eintrag_zweig(agent, name, Some(&z)), Some("alt".to_owned()));
        // a record of another folder or of another name counts as none; so does a record that is no JSON, and a missing state folder
        std::fs::write(&datei, eintrag("/var/agenten/anderer", name).to_string()).expect("write");
        assert_eq!(eintrag_zweig(agent, name, Some(&z)), None);
        std::fs::write(&datei, eintrag(agent, "a-fremd").to_string()).expect("write");
        assert_eq!(eintrag_zweig(agent, name, Some(&z)), None);
        std::fs::write(&datei, "{").expect("write");
        assert_eq!(eintrag_zweig(agent, name, Some(&z)), None);
        assert_eq!(eintrag_zweig(agent, name, None), None);
        // a record that is a link is not followed
        std::fs::remove_file(&datei).expect("remove");
        std::fs::write(z.join("echt.json"), eintrag(agent, name).to_string()).expect("write");
        std::os::unix::fs::symlink(z.join("echt.json"), &datei).expect("link");
        assert_eq!(eintrag_zweig(agent, name, Some(&z)), None);
        let _ = std::fs::remove_dir_all(&z);
    }

    /// A start file of the service in the test mode with the configuration of `lauf` at `konfig` and the folder of the agents `agenten`.
    fn cfg(konfig: &Path, agenten: Option<&Path>, ordner: &str) -> crate::startdatei::Startdatei {
        let mut start = json!({
            "socket": {"ordner": ordner},
            "betrachter": {"person": "a", "raum": "r", "ansicht": "fenster"},
            "anfang": {"personen": {"a": {}}},
            "lauf": {"programm": "/p", "einstellungen": "/e", "groesse": [80, 24], "laufkonfig": konfig,
                "env": {"LC_ALL": "C.UTF-8", "PATH": "/usr/bin:/bin", "TERM": "xterm-256color"}},
            "pruefmodus": true
        });
        if let Some(a) = agenten {
            start["lauf"]["agenten"] = json!(a);
        }
        crate::startdatei::pruefen(&start).expect("start file")
    }

    /// The world of a start with step 6g: a repository `person`, the folder of the agents (0700) and a configuration with the key.
    fn welt(name: &str, konfig: &serde_json::Value) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
        let o = temp(name);
        let person = o.join("person");
        std::fs::create_dir_all(&person).expect("dir");
        git(&person, &["init", "-q", "-b", "main"]);
        git(&person, &["commit", "-q", "--allow-empty", "-m", "x"]);
        let agenten = o.join("daten/agenten");
        std::fs::create_dir_all(&agenten).expect("dir");
        std::fs::set_permissions(&agenten, std::fs::Permissions::from_mode(0o700)).expect("mode");
        let k = o.join("lauf.json");
        std::fs::write(&k, konfig.to_string()).expect("write");
        std::fs::set_permissions(&k, std::fs::Permissions::from_mode(0o600)).expect("mode");
        let sock = o.join("sock");
        std::fs::create_dir_all(&sock).expect("dir");
        (o, person, agenten, k)
    }

    fn mit_tor(zustand: &Path) -> serde_json::Value {
        json!({"ausfuhrtor": {"hookordner": "/srv/hooks"}, "zustand": zustand, "heim": "/srv/heim",
            "programmordner": ["/opt/programme"]})
    }

    #[test]
    fn der_ordner_des_agenten_entsteht_leer_mit_0700_und_ist_der_arbeitsordner() {
        let o0 = temp("agent-zustand");
        let (o, person, agenten, k) = welt("agent-ordner", &mit_tor(&o0));
        let c = cfg(&k, Some(&agenten), o.join("sock").to_str().expect("utf8"));
        let unter = person.join("unter");
        std::fs::create_dir_all(&unter).expect("dir");
        let g = feld_bestimmen(&c, 2, unter.to_str().expect("utf8"))
            .expect("no refusal")
            .expect("field");
        assert_eq!(g.repo, person.to_str().expect("utf8"));
        assert_eq!(g.grundzweig, "main");
        assert_eq!(Path::new(&g.arbeitsordner), agenten.join(&g.name));
        let m = std::fs::symlink_metadata(&g.arbeitsordner).expect("meta");
        assert!(m.is_dir());
        assert_eq!(m.permissions().mode() & 0o777, 0o700);
        assert_eq!(std::fs::read_dir(&g.arbeitsordner).expect("dir").count(), 0);
        // the same chosen folder gives the same folder; another chosen folder another one
        let noch = feld_bestimmen(&c, 2, unter.to_str().expect("utf8"))
            .expect("no refusal")
            .expect("field");
        assert_eq!(noch, g);
        let anders = feld_bestimmen(&c, 2, person.to_str().expect("utf8"))
            .expect("no refusal")
            .expect("field");
        assert_ne!(anders.arbeitsordner, g.arbeitsordner);
        // without the key, in version 1 and outside a repository: no field and no folder
        let leer = temp("agent-leer");
        assert_eq!(
            feld_bestimmen(&c, 1, unter.to_str().expect("utf8")),
            Ok(None)
        );
        assert_eq!(
            feld_bestimmen(&c, 2, leer.to_str().expect("utf8")),
            Ok(None)
        );
        let _ = std::fs::remove_dir_all(&o);
        let _ = std::fs::remove_dir_all(&o0);
        let _ = std::fs::remove_dir_all(&leer);
    }

    #[test]
    fn der_name_ist_gespeichert_und_ein_neuer_agent_desselben_ordners_hat_einen_neuen() {
        let zustand = temp("name-zustand");
        let (o, person, agenten, k) = welt("agent-name", &mit_tor(&zustand));
        let c = cfg(&k, Some(&agenten), o.join("sock").to_str().expect("utf8"));
        let p = person.to_str().expect("utf8");
        let erst = feld_bestimmen(&c, 2, p)
            .expect("no refusal")
            .expect("field");
        assert!(ist_name(&erst.name), "{}", erst.name);
        // not the hash of the chosen folder alone (the derivation before)
        let alt = format!("a-{}", &formate::kette::sha256_hex(p.as_bytes())[..32]);
        assert_ne!(erst.name, alt);
        // stored by the key of the chosen folder (mode 0600), and every later start takes it
        let datei = agenten.join(format!("{}.name", formate::kette::sha256_hex(p.as_bytes())));
        assert_eq!(std::fs::read_to_string(&datei).expect("stored"), erst.name);
        let m = std::fs::symlink_metadata(&datei).expect("meta");
        assert_eq!(m.permissions().mode() & 0o777, 0o600);
        assert_eq!(
            feld_bestimmen(&c, 2, p)
                .expect("no refusal")
                .expect("field"),
            erst
        );
        // the end of the life removes the name last; the next agent of the same folder has a new name and a new folder
        assert_eq!(agent_entfernen(&c, 2, p), Ok(()));
        assert!(!datei.exists());
        assert!(!Path::new(&erst.arbeitsordner).exists());
        let zweit = feld_bestimmen(&c, 2, p)
            .expect("no refusal")
            .expect("field");
        assert!(ist_name(&zweit.name), "{}", zweit.name);
        assert_ne!(zweit.name, erst.name);
        assert_ne!(zweit.arbeitsordner, erst.arbeitsordner);
        // a stored name of a wrong form or behind a link: no start, no removal, no fetch (fail closed)
        let gut = std::fs::read(&datei).expect("stored");
        let ziel = o.join("ziel");
        std::fs::write(&ziel, &gut).expect("write");
        for falsch in [0, 1, 2] {
            std::fs::remove_file(&datei).expect("remove");
            match falsch {
                0 => std::fs::write(&datei, format!("a-{}", "g".repeat(32))).expect("write"),
                1 => std::fs::write(&datei, format!("{}\n", zweit.name)).expect("write"),
                _ => std::os::unix::fs::symlink(&ziel, &datei).expect("link"),
            }
            assert_eq!(
                feld_bestimmen(&c, 2, p).expect_err("refused").code,
                KEIN_AGENTENORDNER,
                "{falsch}"
            );
            assert_eq!(agent_entfernen(&c, 2, p), Err(ORDNER_NICHT_ENTFERNT));
            assert!(nachholen_vorbereiten(&c, 2, p, true).is_err());
            assert!(Path::new(&zweit.arbeitsordner).exists());
        }
        std::fs::remove_file(&datei).expect("remove");
        std::fs::write(&datei, &gut).expect("write");
        assert_eq!(
            feld_bestimmen(&c, 2, p)
                .expect("no refusal")
                .expect("field"),
            zweit
        );
        // a start that ends before the folder (a head on no branch) stores no name
        let un = person.join("andere");
        std::fs::create_dir_all(&un).expect("dir");
        git(&person, &["checkout", "-q", "--detach"]);
        let u = un.to_str().expect("utf8");
        assert_eq!(
            feld_bestimmen(&c, 2, u).expect_err("refused").code,
            OHNE_ZWEIG
        );
        assert!(!name_datei(&agenten, u).exists());
        let _ = std::fs::remove_dir_all(&o);
        let _ = std::fs::remove_dir_all(&zustand);
    }

    #[test]
    fn ein_untauglicher_ort_der_agenten_beendet_den_start() {
        let o0 = temp("ort-zustand");
        let (o, person, agenten, k) = welt("agent-ort", &mit_tor(&o0));
        let sock = o.join("sock");
        let p = person.to_str().expect("utf8");
        let weg =
            |c: &crate::startdatei::Startdatei| feld_bestimmen(c, 2, p).expect_err("refused").code;
        // no `lauf.agenten`
        assert_eq!(
            weg(&cfg(&k, None, sock.to_str().expect("utf8"))),
            KEIN_AGENTENORDNER
        );
        // missing, a file, a link, another mode
        let fehlt = o.join("fehlt");
        assert_eq!(
            weg(&cfg(&k, Some(&fehlt), sock.to_str().expect("utf8"))),
            KEIN_AGENTENORDNER
        );
        let link = o.join("link");
        std::os::unix::fs::symlink(&agenten, &link).expect("link");
        assert_eq!(
            weg(&cfg(&k, Some(&link), sock.to_str().expect("utf8"))),
            KEIN_AGENTENORDNER
        );
        // a link above the folder (as `/tmp` under macOS): the folder itself is real, but its path is no real path
        let oben = o.join("oben");
        std::os::unix::fs::symlink(o.join("daten"), &oben).expect("link");
        assert_eq!(
            weg(&cfg(
                &k,
                Some(&oben.join("agenten")),
                sock.to_str().expect("utf8")
            )),
            KEIN_AGENTENORDNER
        );
        std::fs::set_permissions(&agenten, std::fs::Permissions::from_mode(0o750)).expect("mode");
        assert_eq!(
            weg(&cfg(&k, Some(&agenten), sock.to_str().expect("utf8"))),
            KEIN_AGENTENORDNER
        );
        std::fs::set_permissions(&agenten, std::fs::Permissions::from_mode(0o700)).expect("mode");
        // inside a repository
        let im_repo = person.join("agenten");
        std::fs::create_dir_all(&im_repo).expect("dir");
        std::fs::set_permissions(&im_repo, std::fs::Permissions::from_mode(0o700)).expect("mode");
        assert_eq!(
            weg(&cfg(&k, Some(&im_repo), sock.to_str().expect("utf8"))),
            KEIN_AGENTENORDNER
        );
        // overlapping a place of the service or of "Lauf starten": the socket folder, the state folder, the home, a program folder
        for (name, konfig) in [
            (
                "zustand",
                json!({"ausfuhrtor": {"hookordner": "/h"}, "zustand": agenten}),
            ),
            (
                "zustand-darueber",
                json!({"ausfuhrtor": {"hookordner": "/h"}, "zustand": o.join("daten")}),
            ),
            (
                "heim",
                json!({"ausfuhrtor": {"hookordner": "/h"}, "heim": agenten}),
            ),
            (
                "programmordner",
                json!({"ausfuhrtor": {"hookordner": "/h"}, "programmordner": [agenten]}),
            ),
            (
                "gespraeche",
                json!({"ausfuhrtor": {"hookordner": "/h"}, "gespraeche": agenten}),
            ),
        ] {
            let datei = o.join(format!("{name}.json"));
            std::fs::write(&datei, konfig.to_string()).expect("write");
            std::fs::set_permissions(&datei, std::fs::Permissions::from_mode(0o600)).expect("mode");
            assert_eq!(
                weg(&cfg(&datei, Some(&agenten), sock.to_str().expect("utf8"))),
                KEIN_AGENTENORDNER,
                "{name}"
            );
        }
        assert_eq!(
            weg(&cfg(&k, Some(&agenten), agenten.to_str().expect("utf8"))),
            KEIN_AGENTENORDNER
        );
        // the gegenprobe: the same world with a good place starts
        assert!(
            feld_bestimmen(&cfg(&k, Some(&agenten), sock.to_str().expect("utf8")), 2, p)
                .expect("no refusal")
                .is_some()
        );
        // a head on no branch: no folder is made
        git(&person, &["checkout", "-q", "--detach"]);
        let vorher = std::fs::read_dir(&agenten).expect("dir").count();
        let c = cfg(&k, Some(&agenten), sock.to_str().expect("utf8"));
        let un = person.join("andere");
        std::fs::create_dir_all(&un).expect("dir");
        assert_eq!(
            feld_bestimmen(&c, 2, un.to_str().expect("utf8"))
                .expect_err("refused")
                .code,
            OHNE_ZWEIG
        );
        assert_eq!(std::fs::read_dir(&agenten).expect("dir").count(), vorher);
        let _ = std::fs::remove_dir_all(&o);
        let _ = std::fs::remove_dir_all(&o0);
    }

    /// The anchor `refs/agenten/<name>/basis` and a branch below `zweige/` in `person`.
    fn anker_setzen(person: &Path, name: &str) {
        git(
            person,
            &["update-ref", &format!("refs/agenten/{name}/basis"), "HEAD"],
        );
        git(
            person,
            &[
                "update-ref",
                &format!("refs/agenten/{name}/zweige/arbeit"),
                "HEAD",
            ],
        );
    }

    fn refs(person: &Path) -> String {
        let aus = Command::new(GIT)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .current_dir(person)
            .args(["for-each-ref", "--format=%(refname)", "refs/agenten"])
            .output()
            .expect("git");
        String::from_utf8(aus.stdout).expect("utf8")
    }

    #[test]
    fn am_lebensende_gehen_anker_ordner_und_eintrag_und_die_zweige_bleiben() {
        let zustand = temp("ende-zustand");
        let (o, person, agenten, k) = welt("agent-ende", &mit_tor(&zustand));
        let c = cfg(&k, Some(&agenten), o.join("sock").to_str().expect("utf8"));
        let p = person.to_str().expect("utf8");
        let g = feld_bestimmen(&c, 2, p)
            .expect("no refusal")
            .expect("field");
        anker_setzen(&person, &g.name);
        std::fs::write(Path::new(&g.arbeitsordner).join("datei"), "x").expect("write");
        let hash = formate::kette::sha256_hex(g.arbeitsordner.as_bytes());
        let eintraege = zustand.join("agenten");
        std::fs::create_dir_all(&eintraege).expect("dir");
        for e in ["json", "sperre"] {
            std::fs::write(eintraege.join(format!("{hash}.{e}")), "x").expect("write");
        }
        // another agent (another chosen folder) stays untouched
        let unter = person.join("unter");
        std::fs::create_dir_all(&unter).expect("dir");
        let anders = feld_bestimmen(&c, 2, unter.to_str().expect("utf8"))
            .expect("no refusal")
            .expect("field");
        assert_ne!(anders.arbeitsordner, g.arbeitsordner);
        assert_eq!(agent_entfernen(&c, 2, p), Ok(()));
        assert!(
            !Path::new(&g.arbeitsordner).exists(),
            "the folder of the agent is gone"
        );
        assert!(
            Path::new(&anders.arbeitsordner).exists(),
            "the other agent stays"
        );
        assert!(!eintraege.join(format!("{hash}.json")).exists());
        assert!(!eintraege.join(format!("{hash}.sperre")).exists());
        let rest = refs(&person);
        assert!(!rest.contains("/basis"), "{rest}");
        assert!(
            rest.contains(&format!("refs/agenten/{}/zweige/arbeit", g.name)),
            "{rest}"
        );
        // a second time there is nothing to do, and it is no error
        assert_eq!(agent_entfernen(&c, 2, p), Ok(()));
        // a chosen folder without an agent, version 1 and a configuration without the key: nothing to do
        assert_eq!(agent_entfernen(&c, 1, p), Ok(()));
        let _ = std::fs::remove_dir_all(&o);
        let _ = std::fs::remove_dir_all(&zustand);
    }

    #[test]
    fn ein_anker_der_nicht_weg_geht_ist_ein_eigener_code_und_nichts_wird_entfernt() {
        let zustand = temp("anker-zustand");
        let (o, person, agenten, k) = welt("agent-anker", &mit_tor(&zustand));
        let c = cfg(&k, Some(&agenten), o.join("sock").to_str().expect("utf8"));
        let p = person.to_str().expect("utf8");
        let g = feld_bestimmen(&c, 2, p)
            .expect("no refusal")
            .expect("field");
        anker_setzen(&person, &g.name);
        // no rights: the folder of the refs cannot be written
        let refs_ordner = person.join(".git/refs/agenten");
        std::fs::set_permissions(&refs_ordner, std::fs::Permissions::from_mode(0o500))
            .expect("mode");
        let un_ordner = refs_ordner.join(&g.name);
        std::fs::set_permissions(&un_ordner, std::fs::Permissions::from_mode(0o500)).expect("mode");
        let r = agent_entfernen(&c, 2, p);
        // restore before any assertion, so the folders can be removed again
        std::fs::set_permissions(&un_ordner, std::fs::Permissions::from_mode(0o700)).expect("mode");
        std::fs::set_permissions(&refs_ordner, std::fs::Permissions::from_mode(0o700))
            .expect("mode");
        assert_eq!(r, Err(ANKER_NICHT_ENTFERNT));
        assert!(
            Path::new(&g.arbeitsordner).exists(),
            "the folder stays when the anchor stays"
        );
        assert!(refs(&person).contains("/basis"));
        // the repository is gone: the same code
        std::fs::remove_dir_all(person.join(".git")).expect("remove");
        assert_eq!(agent_entfernen(&c, 2, p), Err(ANKER_NICHT_ENTFERNT));
        assert!(Path::new(&g.arbeitsordner).exists());
        let _ = std::fs::remove_dir_all(&o);
        let _ = std::fs::remove_dir_all(&zustand);
    }

    #[test]
    fn der_anker_eines_verknuepften_arbeitsbaums_geht_im_gemeinsamen_ordner_weg() {
        let o = repo("anker-haupt");
        let zweit = temp("anker-zweit");
        std::fs::remove_dir_all(&zweit).expect("remove");
        git(
            &o,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "zwei",
                zweit.to_str().expect("utf8"),
            ],
        );
        anker_setzen(&o, "a-x");
        assert_eq!(
            gemeinsamer_ordner(&zweit).and_then(|p| std::fs::canonicalize(p).ok()),
            std::fs::canonicalize(o.join(".git")).ok()
        );
        assert_eq!(anker_entfernen(&zweit, "a-x"), Ok(()));
        assert!(!refs(&o).contains("/basis"));
        assert!(refs(&o).contains("zweige/arbeit"));
        // no anchor (a full copy): no error
        assert_eq!(anker_entfernen(&zweit, "a-x"), Ok(()));
        // no repository
        assert_eq!(anker_entfernen(&temp("anker-leer"), "a-x"), Err(()));
        let _ = std::fs::remove_dir_all(&o);
        let _ = std::fs::remove_dir_all(&zweit);
    }

    #[test]
    fn die_wurzel_ist_der_erste_ordner_mit_punkt_git() {
        let o = repo("wurzel");
        let tief = o.join("a/b");
        std::fs::create_dir_all(&tief).expect("dir");
        let wurzel = |p: &Path| {
            p.ancestors()
                .find(|x| punkt_git_da(x))
                .map(Path::to_path_buf)
        };
        assert_eq!(wurzel(&tief), Some(o.clone()));
        assert_eq!(wurzel(&o), Some(o.clone()));
        // a folder outside any repository: none below `/tmp` (no `.git` in `/tmp` or `/`)
        let aussen = temp("aussen");
        assert_eq!(wurzel(&aussen), None);
        let _ = std::fs::remove_dir_all(&o);
        let _ = std::fs::remove_dir_all(&aussen);
    }

    #[test]
    fn ein_verlust_gilt_nur_fuer_die_zwei_gruende_und_seine_kennung_folgt_dem_stand() {
        let zustand = temp("verlust-zustand");
        let (o, person, agenten, k) = welt("agent-verlust", &mit_tor(&zustand));
        let c = cfg(&k, Some(&agenten), o.join("sock").to_str().expect("utf8"));
        let p = person.to_str().expect("utf8");
        // no agent of the folder: no loss
        assert_eq!(verlust_bestimmen(&c, 2, p), None);
        let g = feld_bestimmen(&c, 2, p)
            .expect("no refusal")
            .expect("field");
        // an agent with the repository there and no record: nothing stands, no loss
        assert_eq!(verlust_bestimmen(&c, 2, p), None);
        let hash = formate::kette::sha256_hex(g.arbeitsordner.as_bytes());
        let satz = zustand.join(EINTRAEGE).join(format!("{hash}.json"));
        std::fs::create_dir_all(satz.parent().expect("parent")).expect("dir");
        std::fs::write(&satz, json!({"geholt": false}).to_string()).expect("write");
        let v = verlust_bestimmen(&c, 2, p).expect("loss");
        assert_eq!(
            (v.grund, v.ordner.as_str(), v.commits, v.gewaehlt.as_str()),
            (NICHT_GEHOLT, g.arbeitsordner.as_str(), None, p)
        );
        // a bundle lies there: it can be fetched, so there is no loss
        let buendel = zustand
            .join(EINTRAEGE)
            .join(&hash)
            .join(AUSGABE)
            .join(format!("{}.bundle", g.name));
        std::fs::create_dir_all(buendel.parent().expect("parent")).expect("dir");
        std::fs::write(&buendel, "b").expect("write");
        assert_eq!(verlust_bestimmen(&c, 2, p), None);
        std::fs::remove_file(&buendel).expect("remove");
        // the repository is gone; with `geholt: true` no commit is missing, and the number is 0
        std::fs::write(&satz, json!({"geholt": true}).to_string()).expect("write");
        assert_eq!(verlust_bestimmen(&c, 2, p), None);
        let weg = o.join("person-weg");
        std::fs::rename(&person, &weg).expect("move");
        let w = verlust_bestimmen(&c, 2, p).expect("loss");
        assert_eq!((w.grund, w.commits), (ANKER_NICHT_ENTFERNT, Some(0)));
        assert_eq!(w.commits_text(), "0");
        assert_eq!(v.commits_text(), "unbekannt");
        // version 1 has no agent
        assert_eq!(verlust_bestimmen(&c, 1, p), None);
        // the identifier: the same stand the same, another session, reason or number another one
        let kennung = verlust_kennung("s-1", std::slice::from_ref(&v));
        assert_eq!(kennung.len(), 18);
        assert!(kennung.starts_with("v-"));
        assert_eq!(verlust_kennung("s-1", std::slice::from_ref(&v)), kennung);
        assert_ne!(verlust_kennung("s-2", std::slice::from_ref(&v)), kennung);
        assert_ne!(verlust_kennung("s-1", std::slice::from_ref(&w)), kennung);
        assert_ne!(verlust_kennung("s-1", &[]), kennung);
        assert_eq!(
            verlust_feld(&kennung, std::slice::from_ref(&w)),
            json!({"kennung": kennung, "agenten": [{"grund": ANKER_NICHT_ENTFERNT, "ordner": g.arbeitsordner, "commits": 0}]})
        );
        // with the loss accepted and the repository gone, the end of the life leaves out the anchor; without it, it stands
        assert_eq!(agent_entfernen(&c, 2, p), Err(ANKER_NICHT_ENTFERNT));
        assert!(Path::new(&g.arbeitsordner).exists());
        assert_eq!(agent_entfernen_mit_verlust(&c, 2, p), Ok(()));
        assert!(!Path::new(&g.arbeitsordner).exists());
        assert!(!satz.exists());
        assert!(!name_datei(&agenten, p).exists());
        let _ = std::fs::remove_dir_all(&o);
        let _ = std::fs::remove_dir_all(&zustand);
    }

    #[test]
    fn mit_angenommenem_verlust_geht_der_anker_eines_vorhandenen_repos_wie_immer() {
        let zustand = temp("verlust-anker-zustand");
        let (o, person, agenten, k) = welt("agent-verlust-anker", &mit_tor(&zustand));
        let c = cfg(&k, Some(&agenten), o.join("sock").to_str().expect("utf8"));
        let p = person.to_str().expect("utf8");
        let g = feld_bestimmen(&c, 2, p)
            .expect("no refusal")
            .expect("field");
        anker_setzen(&person, &g.name);
        assert!(!repo_weg(p));
        assert_eq!(agent_entfernen_mit_verlust(&c, 2, p), Ok(()));
        let rest = refs(&person);
        assert!(!rest.contains("/basis"), "{rest}");
        assert!(
            rest.contains(&format!("refs/agenten/{}/zweige/arbeit", g.name)),
            "{rest}"
        );
        // a linked work tree whose common git folder is gone counts as gone; one that cannot be read does not
        let zweit = temp("verlust-zweit");
        std::fs::write(
            zweit.join(".git"),
            format!("gitdir: {}/fehlt/worktrees/x\n", o.display()),
        )
        .expect("write");
        assert!(repo_weg(zweit.to_str().expect("utf8")));
        std::fs::write(zweit.join(".git"), "kein verweis\n").expect("write");
        assert!(!repo_weg(zweit.to_str().expect("utf8")));
        let _ = std::fs::remove_dir_all(&o);
        let _ = std::fs::remove_dir_all(&zustand);
        let _ = std::fs::remove_dir_all(&zweit);
    }
}
