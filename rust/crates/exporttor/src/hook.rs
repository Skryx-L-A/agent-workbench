//! The calls that need the repository and the account (contract section 13): the hook `pre-push` (13.3) and the start check
//! `einrichtung-pruefen` (13.4); the command `push` of a human (13.6) is in [`crate::mensch`] and builds its git calls here, the
//! hook `pre-commit` (A77 before the commit) in [`crate::vorcommit`].
//!
//! **Where the hook finds its files (build note of 13.3).** The hook folder holds, next to `pre-push`, the file `hook.json` that
//! the product writes. It names the account of the agent and the absolute paths of the options, the duty file, the file of the
//! session (project and customer), the approval and the used approvals. The hook finds the folder through `core.hooksPath`,
//! the value git started it with. Before every run it checks the folder and `hook.json` with the same rights as the start
//! check; a red check or a missing `hook.json` ends the hook with a refusal (fail closed). No path comes from the environment
//! (principle 8), and no other git setting is read: an agent can change every setting but `core.hooksPath` and `include.*`
//! with `git config` (rank 2 of the push stage of the gate covers only those).
//!
//! **What the hook reads from git.** Author and committer with `%an`, `%ae`, `%cn` and `%ce` and the message with `%B`, never
//! through a `.mailmap`; the contents with `git cat-file` (no filter, no text conversion); every git call with
//! `--no-replace-objects` (a replace ref of the agent would show other objects than the push sends) and with the fixed
//! environment of [`git_befehl`], so no program from the configuration of the agent starts (contract 13.3); the main branch
//! of the remote outside every repository.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{Value, json};

use crate::aufruf::PushAufruf;
use crate::ausgabe::Ausgang;
use crate::code::Code;
use crate::eingabe::{Eingabe, Seite};
use crate::entscheid::{Entscheid, Ergebnis, entscheide_mit};
use crate::form::{objekt, schluessel_gueltig};
use crate::optionen::Optionen;
use crate::programm::{
    Anschluss, DATEI_GRENZE, GRENZE, datei_lesen, verbrauch_eintragen, verbraucht_lesen,
};
use crate::zielrepo::{normalform, ssh_teile};

/// The name of the file of the hook folder that names the files of the hook.
pub const HOOK_JSON: &str = "hook.json";

/// The connection of the delivered program: the hook and the start check over git and the file system.
#[derive(Debug, Clone, Copy, Default)]
pub struct Gebaut;

impl Anschluss for Gebaut {
    fn hook_pre_push(&self, remote: &OsStr, url: &OsStr, stdin: &mut dyn Read) -> Ausgang {
        hook(remote, url, stdin).unwrap_or_else(Ausgang::fehler)
    }

    fn hook_pre_commit(&self) -> Ausgang {
        crate::vorcommit::hook_pre_commit(Path::new("."))
    }

    fn push(&self, aufruf: &PushAufruf) -> Ausgang {
        crate::mensch::push(aufruf)
    }

    fn einrichtung_pruefen(&self, hookordner: &Path, repo: &Path, konto: &OsStr) -> Ausgang {
        let Some(konto) = konto.to_str().and_then(konto_lesen) else {
            return Ausgang::aufruf();
        };
        match einrichtung(hookordner, repo, konto) {
            Ok(()) => Ausgang {
                rc: 0,
                stdout: "{\"entscheidung\":\"erlaubt\",\"code\":null}\n".to_owned(),
                stderr: String::new(),
            },
            Err(code) => Ausgang {
                rc: code.rc(),
                stdout: format!(
                    "{{\"entscheidung\":\"abgelehnt\",\"code\":\"{}\"}}\n",
                    code.text()
                ),
                stderr: format!("wb-export-tor: {}\n", code.text()),
            },
        }
    }
}

/// An account under POSIX: the decimal user id, without sign and without a leading zero.
pub(crate) fn konto_lesen(text: &str) -> Option<u32> {
    let gut = !text.is_empty()
        && text.bytes().all(|b| b.is_ascii_digit())
        && (text == "0" || !text.starts_with('0'));
    if gut { text.parse().ok() } else { None }
}

// ---------------------------------------------------------------------------------------------------------------------------
// Rights

/// Whether an entry with owner `besitzer` and mode `modus` is writable for `konto`: the account owns it, or group or others may
/// write. A folder with the sticky bit is not writable for others in this sense when `klebrig_ok` is set (only the owner of an
/// entry renames or deletes it there).
fn schreibbar(besitzer: u32, modus: u32, konto: u32, klebrig_ok: bool) -> bool {
    besitzer == konto || (modus & 0o022 != 0 && !(klebrig_ok && modus & 0o1000 != 0))
}

/// Owner and mode of an entry after following its links. Without POSIX rights the check is not built (Windows: OPEN of the
/// contract): `None`, and every entry counts as writable (fail closed). One function with the platform choice inside:
/// cargo-mutants reads the source as text and does not evaluate `cfg`.
pub(crate) fn rechte(pfad: &Path) -> Option<(u32, u32)> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let m = std::fs::metadata(pfad).ok()?;
        Some((m.uid(), m.mode()))
    }
    #[cfg(not(unix))]
    {
        let _ = pfad;
        None
    }
}

/// The files of the hook folder that the start check and every run of a hook check: the two hooks and `hook.json`.
pub const HOOK_DATEIEN: [&str; 3] = ["pre-push", "pre-commit", HOOK_JSON];

/// The hook folder, resolved, after the checks of the first two rows of 13.4 for `konto`: the folder, every folder above it
/// (whoever may rename a parent can put another folder in its place), each file of [`HOOK_DATEIEN`] with the folder it
/// resolves into. `Err(et.hook_fehlt)` when an entry is missing or one of the files is no file,
/// `Err(et.hookordner_schreibbar)` when one is writable for the account or its rights cannot be read.
pub(crate) fn ordner_pruefen(hookordner: &Path, konto: u32) -> Result<PathBuf, Code> {
    let ordner = std::fs::canonicalize(hookordner).map_err(|_| Code::HookFehlt)?;
    if !ordner.is_dir() {
        return Err(Code::HookFehlt);
    }
    let mut zu_pruefen: Vec<(PathBuf, bool)> = vec![(ordner.clone(), false)];
    for name in HOOK_DATEIEN {
        let datei = std::fs::canonicalize(ordner.join(name)).map_err(|_| Code::HookFehlt)?;
        if !datei.is_file() {
            return Err(Code::HookFehlt);
        }
        if let Some(eltern) = datei.parent() {
            zu_pruefen.push((eltern.to_path_buf(), false));
        }
        zu_pruefen.push((datei, false));
    }
    zu_pruefen.extend(ordner.ancestors().skip(1).map(|p| (p.to_path_buf(), true)));
    for (pfad, oben) in &zu_pruefen {
        let Some((besitzer, modus)) = rechte(pfad) else {
            return Err(Code::HookordnerSchreibbar);
        };
        if schreibbar(besitzer, modus, konto, *oben) {
            return Err(Code::HookordnerSchreibbar);
        }
    }
    Ok(ordner)
}

// ---------------------------------------------------------------------------------------------------------------------------
// git

/// The protocols the git calls of the hook may use: the forms that have a normal form (contract section 7, point 1).
const PROTOKOLLE: [&str; 2] = ["https", "ssh"];

/// The settings every git call of the hook gets on its command line, after `--no-replace-objects`: no hook, no fsmonitor, no
/// `ext::`, the plain `ssh` and no proxy for `git://` (contract 13.3, fixed environment). A setting on the command line beats
/// the configuration of the repository, which the agent writes.
const FESTE_WERTE: [&str; 5] = [
    "core.hooksPath=/dev/null",
    "core.fsmonitor=false",
    "protocol.ext.allow=never",
    "core.sshCommand=ssh",
    "core.gitProxy=",
];

/// Where a git call runs.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Ort<'a> {
    /// In the repository of `ordner` (`None`: the current folder); with `ohne_repo_variablen` the variables that name another
    /// repository are dropped.
    Repo {
        ordner: Option<&'a Path>,
        ohne_repo_variablen: bool,
    },
    /// In `ordner`, a folder of the product outside every repository: git reads no configuration of a repository, not even
    /// `url.<…>.insteadOf` (`GIT_CEILING_DIRECTORIES` stops the search above it).
    Ausserhalb(&'a Path),
    /// In `ordner`, the throwaway repository of the command `push` (contract 13.6): the variables that name another repository
    /// are dropped, and with `hookordner` the push runs the hook of that folder (`-c core.hooksPath` after the fixed values).
    Wegwerf {
        ordner: &'a Path,
        hookordner: Option<&'a Path>,
    },
}

/// Which configuration files a git call reads besides the repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ebenen {
    /// Neither the system nor the user (`GIT_CONFIG_NOSYSTEM=1`, `GIT_CONFIG_GLOBAL=/dev/null`): every call but one.
    Fest,
    /// System and user as for the push itself: to read which `core.sshCommand` git took for the push (that call reads a key
    /// and starts no program; with less it would miss an ssh command of the user and map the wrong host), and for `fetch` and
    /// `push` of the command `push` in its throwaway repository, whose caller is a human (contract 13.6).
    WieDerPush,
}

/// The one place that builds a git call of the hook: a fixed environment and the settings of [`FESTE_WERTE`] in front of
/// `args`. From the environment it drops every `GIT_CONFIG*`, `GIT_SSH`, `GIT_SSH_COMMAND` and `GIT_PROXY_COMMAND` (with
/// [`Ort::Ausserhalb`] or `ohne_repo_variablen` also the variables that name a repository) and sets `GIT_ALLOW_PROTOCOL` to
/// [`PROTOKOLLE`], narrowed by a list the caller already set, never widened. `GIT_PROXY_COMMAND` is set empty: git reads it
/// before `core.gitProxy`, and the first value of `core.gitProxy` wins, so the command line alone does not override the
/// repository (measured). `ssh` names the ssh program for this call instead of `ssh` from `PATH`.
pub(crate) fn git_befehl(
    ort: Ort<'_>,
    ebenen: Ebenen,
    ssh: Option<&str>,
    args: &[&OsStr],
) -> Command {
    let mut befehl = Command::new("git");
    befehl.arg("--no-replace-objects");
    for w in FESTE_WERTE {
        befehl.arg("-c").arg(w);
    }
    if let Ort::Wegwerf {
        hookordner: Some(h),
        ..
    } = ort
    {
        let mut wert = OsString::from("core.hooksPath=");
        wert.push(h);
        befehl.arg("-c").arg(wert);
    }
    befehl.args(args);
    let ohne_repo_variablen = match ort {
        Ort::Repo {
            ordner,
            ohne_repo_variablen,
        } => {
            if let Some(o) = ordner {
                befehl.current_dir(o);
            }
            ohne_repo_variablen
        }
        Ort::Ausserhalb(o) => {
            befehl.current_dir(o);
            if let Some(oben) = o.parent() {
                befehl.env("GIT_CEILING_DIRECTORIES", oben);
            }
            true
        }
        Ort::Wegwerf { ordner, .. } => {
            befehl.current_dir(ordner);
            true
        }
    };
    for (name, _) in std::env::vars_os() {
        if entfernen(&name.to_string_lossy(), ohne_repo_variablen) {
            befehl.env_remove(&name);
        }
    }
    if ebenen == Ebenen::Fest {
        befehl
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null");
    }
    let vorher = std::env::var("GIT_ALLOW_PROTOCOL").ok();
    befehl
        .env("GIT_ALLOW_PROTOCOL", protokolle(vorher.as_deref()))
        .env("GIT_PROXY_COMMAND", "")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0");
    if let Some(s) = ssh {
        befehl.env("GIT_SSH_COMMAND", s);
    }
    befehl
}

/// The value of `GIT_ALLOW_PROTOCOL` for git: [`PROTOKOLLE`], and with a list of the caller only those in both.
fn protokolle(vorher: Option<&str>) -> String {
    PROTOKOLLE
        .iter()
        .filter(|p| vorher.is_none_or(|v| v.split(':').any(|x| x == **p)))
        .copied()
        .collect::<Vec<_>>()
        .join(":")
}

/// Runs git (see [`git_befehl`]) in the repository of `ordner` (or the current folder) and returns stdout when it ends
/// with 0; `einrichtung` also drops the variables that name another repository.
pub(crate) fn git(
    ordner: Option<&Path>,
    args: &[&OsStr],
    ohne_repo_variablen: bool,
) -> Option<Vec<u8>> {
    let ort = Ort::Repo {
        ordner,
        ohne_repo_variablen,
    };
    ausfuehren(git_befehl(ort, Ebenen::Fest, None, args), None)
}

/// Runs `befehl` with `eingabe` on stdin (else none) and returns stdout when it ends with 0 and both streams were complete.
pub(crate) fn ausfuehren(mut befehl: Command, eingabe: Option<Vec<u8>>) -> Option<Vec<u8>> {
    befehl
        .stdin(if eingabe.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut kind = befehl.spawn().ok()?;
    let schreiber = match (eingabe, kind.stdin.take()) {
        (Some(e), Some(mut ein)) => Some(std::thread::spawn(move || ein.write_all(&e).is_ok())),
        _ => None,
    };
    let mut aus = Vec::new();
    let gelesen = kind
        .stdout
        .take()
        .map(|mut s| s.read_to_end(&mut aus).is_ok());
    let geschrieben = schreiber.is_none_or(|s| s.join().unwrap_or(false));
    let status = kind.wait().ok()?;
    (status.success() && gelesen == Some(true) && geschrieben).then_some(aus)
}

/// Whether the variable `name` stays away from git: every `GIT_CONFIG*` in any case, the ssh and proxy programs of the
/// caller (the call names its own), and with `ohne_repo_variablen` the variables that name another repository.
fn entfernen(name: &str, ohne_repo_variablen: bool) -> bool {
    let repo_variable = [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_COMMON_DIR",
        "GIT_INDEX_FILE",
        "GIT_OBJECT_DIRECTORY",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    ]
    .contains(&name);
    let programm = ["GIT_SSH", "GIT_SSH_COMMAND", "GIT_PROXY_COMMAND"].contains(&name);
    name.to_ascii_uppercase().starts_with("GIT_CONFIG")
        || programm
        || (ohne_repo_variablen && repo_variable)
}

/// The last value of `git config --show-scope --get-all` (lines `<scope>` TAB `<value>`) that does not come from the command
/// line: the value of the repository, not the fixed one of [`FESTE_WERTE`]; with `ohne_system` also none of the scope
/// `system`.
fn letzter_wert(aus: &str, ohne_system: bool) -> Option<String> {
    aus.lines()
        .filter_map(|z| z.split_once('\t'))
        .rfind(|(scope, _)| *scope != "command" && !(ohne_system && *scope == "system"))
        .map(|(_, wert)| wert.to_owned())
}

pub(crate) fn os(s: &str) -> &OsStr {
    OsStr::new(s)
}

/// One line of the output of git without its line end, as UTF-8.
pub(crate) fn zeile(aus: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(aus).ok()?;
    let text = text.strip_suffix('\n').unwrap_or(text);
    (!text.is_empty() && !text.contains('\n')).then(|| text.to_owned())
}

/// `core.hooksPath` of the repository in `ordner` as git expands it, resolved against the top of the work tree: the last value
/// of the repository (the starter sets it per work tree), never the fixed `/dev/null` of the command line.
pub(crate) fn hookpfad(ordner: &Path, ohne_repo_variablen: bool) -> Option<PathBuf> {
    let aus = git(
        Some(ordner),
        &[
            os("config"),
            os("--show-scope"),
            os("--type=path"),
            os("--get-all"),
            os("core.hooksPath"),
        ],
        ohne_repo_variablen,
    )?;
    let wert = letzter_wert(std::str::from_utf8(&aus).ok()?, false).filter(|w| !w.is_empty())?;
    let wert = PathBuf::from(wert);
    if wert.is_absolute() {
        return Some(wert);
    }
    let oben = arbeitsbaum(ordner, ohne_repo_variablen)?;
    Some(oben.join(wert))
}

/// The top of the work tree, resolved.
pub(crate) fn arbeitsbaum(ordner: &Path, ohne_repo_variablen: bool) -> Option<PathBuf> {
    let aus = git(
        Some(ordner),
        &[os("rev-parse"), os("--show-toplevel")],
        ohne_repo_variablen,
    )?;
    std::fs::canonicalize(zeile(&aus)?).ok()
}

// ---------------------------------------------------------------------------------------------------------------------------
// Start check

/// The three rows of 13.4 in their order. `hook.json` must name the same account as the call.
fn einrichtung(hookordner: &Path, repo: &Path, konto: u32) -> Result<(), Code> {
    let ordner = ordner_pruefen(hookordner, konto)?;
    let datei = HookDatei::lesen(&ordner)?;
    if datei.konto != konto {
        return Err(Code::HookFehlt);
    }
    let pfad = hookpfad(repo, true).ok_or(Code::HookpfadFalsch)?;
    match std::fs::canonicalize(pfad) {
        Ok(p) if p == ordner => Ok(()),
        _ => Err(Code::HookpfadFalsch),
    }
}

// ---------------------------------------------------------------------------------------------------------------------------
// hook.json

/// The file `hook.json` of the hook folder (strict JSON, at most 16 MiB):
/// `{"fassung": 1, "konto": "<uid>", "optionen": "<pfad>", "pflichten": "<pfad>"` and optionally `"sitzung"`, `"freigabe"`,
/// `"verbraucht"`, `"entwurf"` (each a path or `null`) and `"fremde_ziele"``}`. Every path is absolute. Only
/// `"fremde_ziele": "erlauben"` lets a push to a target that is no target repository pass; a missing key or any other value
/// refuses it. `entwurf` is the state file of the draft of the session (contract 10.3, stage 17).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HookDatei {
    pub(crate) konto: u32,
    fremde_ziele: bool,
    optionen: PathBuf,
    pub(crate) pflichten: PathBuf,
    pub(crate) sitzung: Option<PathBuf>,
    freigabe: Option<PathBuf>,
    verbraucht: Option<PathBuf>,
    entwurf: Option<PathBuf>,
}

impl HookDatei {
    /// Reads `hook.json` from the resolved hook folder; `et.hook_fehlt` when it is missing or not valid.
    pub(crate) fn lesen(ordner: &Path) -> Result<Self, Code> {
        let roh = datei_lesen(&ordner.join(HOOK_JSON), DATEI_GRENZE).ok_or(Code::HookFehlt)?;
        Self::aus_bytes(&roh).ok_or(Code::HookFehlt)
    }

    fn aus_bytes(roh: &[u8]) -> Option<Self> {
        let wert = crate::json::lesen(roh).ok()?;
        let o = objekt(
            &wert,
            &["fassung", "konto", "optionen", "pflichten"],
            &[
                "sitzung",
                "freigabe",
                "verbraucht",
                "entwurf",
                "fremde_ziele",
            ],
        )?;
        if o["fassung"].as_u64() != Some(1) {
            return None;
        }
        let pfad = |v: &Value| -> Option<PathBuf> {
            let p = PathBuf::from(v.as_str()?);
            p.is_absolute().then_some(p)
        };
        let wahlweise = |k: &str| -> Option<Option<PathBuf>> {
            match o.get(k) {
                None | Some(Value::Null) => Some(None),
                Some(v) => pfad(v).map(Some),
            }
        };
        Some(Self {
            konto: konto_lesen(o["konto"].as_str()?)?,
            fremde_ziele: o.get("fremde_ziele").and_then(Value::as_str) == Some("erlauben"),
            optionen: pfad(&o["optionen"])?,
            pflichten: pfad(&o["pflichten"])?,
            sitzung: wahlweise("sitzung")?,
            freigabe: wahlweise("freigabe")?,
            verbraucht: wahlweise("verbraucht")?,
            entwurf: wahlweise("entwurf")?,
        })
    }

    pub(crate) fn pfade(&self) -> impl Iterator<Item = &PathBuf> {
        [&self.optionen, &self.pflichten]
            .into_iter()
            .chain(self.sitzung.iter())
            .chain(self.freigabe.iter())
            .chain(self.verbraucht.iter())
            .chain(self.entwurf.iter())
    }
}

/// `pfad` resolved as far as it exists: the path itself, else its folder with the last name.
fn aufgeloest(pfad: &Path) -> PathBuf {
    if let Ok(p) = std::fs::canonicalize(pfad) {
        return p;
    }
    match (pfad.parent(), pfad.file_name()) {
        (Some(e), Some(n)) => {
            std::fs::canonicalize(e).map_or_else(|_| pfad.to_path_buf(), |e| e.join(n))
        }
        _ => pfad.to_path_buf(),
    }
}

/// Whether `pfad` lies in `baum`, as written (without `..`) or resolved.
pub(crate) fn unter(pfad: &Path, baum: &Path) -> bool {
    pfad.components().any(|c| c == Component::ParentDir)
        || pfad.starts_with(baum)
        || aufgeloest(pfad).starts_with(baum)
}

/// A file that may be missing: `Ok(None)` when it does not exist, `Err` when it exists and cannot be read in full.
pub(crate) fn wahlweise_lesen(pfad: Option<&PathBuf>) -> Result<Option<Vec<u8>>, Code> {
    let Some(p) = pfad else {
        return Ok(None);
    };
    match std::fs::symlink_metadata(p) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        _ => datei_lesen(p, DATEI_GRENZE).map(Some).ok_or(Code::Eingabe),
    }
}

/// The session: `{"projekt": <schluessel>, "kunde": <schluessel> | null}`.
pub(crate) fn sitzung_lesen(roh: &[u8]) -> Option<(String, Option<String>)> {
    let wert = crate::json::lesen(roh).ok()?;
    let o = objekt(&wert, &["projekt", "kunde"], &[])?;
    let projekt = o["projekt"].as_str().filter(|s| schluessel_gueltig(s))?;
    let kunde = match &o["kunde"] {
        Value::Null => None,
        Value::String(s) if schluessel_gueltig(s) => Some(s.clone()),
        _ => return None,
    };
    Some((projekt.to_owned(), kunde))
}

// ---------------------------------------------------------------------------------------------------------------------------
// The hook

/// One line of stdin: `<lokaler ref> <lokaler hash> <remote ref> <remote hash>`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct RefZeile {
    lokal: String,
    remote_ref: String,
    remote: String,
}

/// Whether `h` is 40 or 64 lower-case hex digits.
fn hash_form(h: &str) -> bool {
    (h.len() == 40 || h.len() == 64)
        && h.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn null_hash(h: &str) -> bool {
    h.bytes().all(|b| b == b'0')
}

/// The lines of stdin; `None` for any line that is not of the form.
fn ref_zeilen(text: &str) -> Option<Vec<RefZeile>> {
    text.lines()
        .filter(|z| !z.is_empty())
        .map(|z| match z.split(' ').collect::<Vec<_>>()[..] {
            [_, lokal, remote_ref, remote]
                if hash_form(lokal)
                    && hash_form(remote)
                    && lokal.len() == remote.len()
                    && !remote_ref.is_empty() =>
            {
                Some(RefZeile {
                    lokal: lokal.to_owned(),
                    remote_ref: remote_ref.to_owned(),
                    remote: remote.to_owned(),
                })
            }
            _ => None,
        })
        .collect()
}

/// What the hook knows about the remote and the session for every line.
struct Lage {
    /// The URL the core checks: for ssh the host after `ssh -G` (see [`pruef_url`]).
    pruef_url: String,
    projekt: Option<String>,
    kunde: Option<String>,
    freigabe: Value,
    /// The branch HEAD of the remote points to; `None` when the remote does not name it.
    hauptzweig: Option<String>,
    /// The commits of this repository that a ref of the remote points to, as the remote names its refs (contract 13.3, OPEN
    /// 21); empty when the remote did not answer (fail closed: every pushed commit counts as new).
    am_remote: Vec<String>,
}

/// The refs of the remote as the remote says it (`git ls-remote --symref`), never from a local ref: the text of the answer.
/// git runs in `ausserhalb`, a folder of the product outside every repository, so no `url.<…>.insteadOf` of the agent leads
/// the query to another remote than the push (contract 13.3). Only https and ssh are asked; over ssh only when `befehl`, the
/// ssh program git takes for the push, is one trusted program without arguments: an argument such as `-o HostName` could lead
/// the push to another host than the query, and an argument of the agent must not run with the rights of a human. `None`
/// otherwise and when the query fails (then the pushed branch counts as the main branch and every pushed commit as new, fail
/// closed).
fn remote_lesen(url: &str, ausserhalb: &Path, befehl: Option<&[String]>) -> Option<String> {
    let ssh = match abfrage_weg(url, befehl)? {
        Abfrage::Https => None,
        Abfrage::Ssh(programm) => Some(programm),
    };
    let args = [os("ls-remote"), os("--symref"), os(url)];
    let befehl = git_befehl(Ort::Ausserhalb(ausserhalb), Ebenen::Fest, ssh, &args);
    String::from_utf8(ausfuehren(befehl, None)?).ok()
}

/// One query of the remote (see [`remote_lesen`]) for its main branch and for the commits of this repository its refs point to;
/// without an answer neither (fail closed).
fn remote_befragen(
    url: &str,
    ausserhalb: &Path,
    befehl: Option<&[String]>,
) -> (Option<String>, Vec<String>) {
    let antwort = remote_lesen(url, ausserhalb, befehl);
    let am_remote = antwort
        .as_deref()
        .and_then(remote_hashes)
        .and_then(|h| lokale_commits(&h))
        .unwrap_or_default();
    (antwort.as_deref().and_then(hauptzweig_aus), am_remote)
}

/// The branch HEAD of the remote points to, from the answer of [`remote_lesen`].
fn hauptzweig_aus(text: &str) -> Option<String> {
    text.lines().find_map(|z| {
        z.strip_prefix("ref: refs/heads/")?
            .strip_suffix("\tHEAD")
            .map(str::to_owned)
    })
}

/// The hashes the remote names in the answer of [`remote_lesen`] for `HEAD`, `refs/heads/…` and `refs/tags/…` (also the line
/// `…^{}` of a peeled tag), each once: lines `<hash>` TAB `<ref>`, besides the lines `ref: …` of a symbolic ref. Lines of
/// another namespace (`refs/pull/…` of forks, `refs/changes/…`, `refs/merge-requests/…`, anything else) bound nothing and
/// are ignored, not refused: a commit that hangs only there is a commit nobody of this history decided on (contract 13.3).
/// `None` when a line has another form (the answer is unreadable, fail closed), also a line that is ignored.
fn remote_hashes(text: &str) -> Option<BTreeSet<String>> {
    let mut hashes = BTreeSet::new();
    for z in text.lines() {
        if z.starts_with("ref: ") {
            continue;
        }
        let (hash, name) = z.split_once('\t')?;
        if !hash_form(hash) || name.is_empty() {
            return None;
        }
        if name == "HEAD" || name.starts_with("refs/heads/") || name.starts_with("refs/tags/") {
            hashes.insert(hash.to_owned());
        }
    }
    Some(hashes)
}

/// Of `hashes`, those that are a commit in this repository (`git cat-file --batch-check`); an object the repository does
/// not have, or that is no commit, bounds nothing. `None` when git fails or answers in another form.
fn lokale_commits(hashes: &BTreeSet<String>) -> Option<Vec<String>> {
    if hashes.is_empty() {
        return Some(Vec::new());
    }
    let eingabe: String = hashes.iter().flat_map(|h| [h.as_str(), "\n"]).collect();
    let args = [
        os("cat-file"),
        os("--batch-check=%(objectname) %(objecttype)"),
    ];
    let ort = Ort::Repo {
        ordner: None,
        ohne_repo_variablen: false,
    };
    let aus = ausfuehren(
        git_befehl(ort, Ebenen::Fest, None, &args),
        Some(eingabe.into_bytes()),
    )?;
    check_commits(&String::from_utf8(aus).ok()?, hashes)
}

/// The answer of `git cat-file --batch-check` in the form of [`lokale_commits`]: one line per asked hash, in order,
/// `<hash> <type>` or `<hash> missing`; the hashes of the commits.
fn check_commits(text: &str, hashes: &BTreeSet<String>) -> Option<Vec<String>> {
    let zeilen: Vec<&str> = text.lines().collect();
    if zeilen.len() != hashes.len() {
        return None;
    }
    let mut commits = Vec::new();
    for (z, h) in zeilen.iter().zip(hashes) {
        let (hash, art) = z.split_once(' ')?;
        if hash != h {
            return None;
        }
        if art == "commit" {
            commits.push(hash.to_owned());
        }
    }
    Some(commits)
}

/// The way [`remote_lesen`] asks the remote.
#[derive(Debug, PartialEq, Eq)]
enum Abfrage<'a> {
    Https,
    /// Over ssh with this one trusted program.
    Ssh(&'a str),
}

/// How [`remote_lesen`] asks the remote at `url`; `None` when it does not ask (another kind of URL, or ssh without
/// exactly one program in `befehl`).
fn abfrage_weg<'a>(url: &str, befehl: Option<&'a [String]>) -> Option<Abfrage<'a>> {
    match (ssh_teile(url), befehl) {
        (Some(_), Some([programm])) => Some(Abfrage::Ssh(programm.as_str())),
        (None, _) if ist_https(url) => Some(Abfrage::Https),
        _ => None,
    }
}

/// Whether `url` starts with `https://`, in any case.
pub(crate) fn ist_https(url: &str) -> bool {
    url.get(..8)
        .is_some_and(|s| s.eq_ignore_ascii_case("https://"))
}

/// Whether the object `hash` is a commit in this repository.
fn ist_commit(hash: &str) -> bool {
    git(
        None,
        &[
            os("cat-file"),
            os("-e"),
            OsStr::new(&format!("{hash}^{{commit}}")),
        ],
        false,
    )
    .is_some()
}

/// The commit a pushed object stands for (an annotated tag is peeled).
fn commit_von(hash: &str) -> Option<String> {
    let aus = git(
        None,
        &[
            os("rev-parse"),
            os("--verify"),
            os("--quiet"),
            OsStr::new(&format!("{hash}^{{commit}}")),
        ],
        false,
    )?;
    zeile(&aus).filter(|h| hash_form(h))
}

/// The most tag objects in one chain the hook follows; a longer chain is no input (fail closed).
const TAG_TIEFE: usize = 16;

/// The tag objects from `hash` down to the first object that is no tag, innermost first, each as an entry of `commits`
/// (contract 6.2, T1): the message, the tagger as author and committer (empty without a tagger); and the names in the head lines
/// `tag <name>` of these objects (D3). Both empty for a commit. `None` when git cannot read an object, a tag is no UTF-8, has no
/// name, or the chain is longer than [`TAG_TIEFE`].
fn tag_kette(hash: &str) -> Option<(Vec<Value>, Vec<String>)> {
    let mut aus = Vec::new();
    let mut namen = Vec::new();
    let mut h = hash.to_owned();
    for _ in 0..=TAG_TIEFE {
        let art = zeile(&git(
            None,
            &[os("cat-file"), os("-t"), OsStr::new(&h)],
            false,
        )?)?;
        if art != "tag" {
            aus.reverse();
            namen.reverse();
            return Some((aus, namen));
        }
        let roh = git(None, &[os("cat-file"), os("tag"), OsStr::new(&h)], false)?;
        let (objekt, eintrag, name) = tag_lesen(&h, std::str::from_utf8(&roh).ok()?)?;
        aus.push(eintrag);
        namen.push(name);
        h = objekt;
    }
    None
}

/// One tag object as `git cat-file tag` prints it: the object it points to, its entry for `commits` and its name.
fn tag_lesen(hash: &str, text: &str) -> Option<(String, Value, String)> {
    let (kopf, nachricht) = text.split_once("\n\n").unwrap_or((text, ""));
    let mut objekt = None;
    let mut name = None;
    let mut wer = json!({"name": "", "mail": ""});
    for z in kopf.lines() {
        if let Some(o) = z.strip_prefix("object ") {
            objekt = Some(o.to_owned()).filter(|o| hash_form(o));
        } else if let Some(n) = z.strip_prefix("tag ") {
            name = Some(n.to_owned());
        } else if let Some(t) = z.strip_prefix("tagger ") {
            // `Name <mail> <time> <zone>`: the name before ` <`, the address up to the last `>`.
            let (name, rest) = t.split_once(" <").unwrap_or(("", t));
            let mail = rest.rsplit_once('>').map_or("", |(m, _)| m);
            wer = json!({"name": name, "mail": mail});
        }
    }
    Some((
        objekt?,
        json!({"hash": hash, "nachricht": nachricht, "autor": wer, "committer": wer}),
        name?,
    ))
}

/// The new commits from old to new (`git log` with the raw forms of author, committer and message), and the commits at their
/// border (the commits the remote already has, from which the trees are compared). The commits of `ausser` go to git on
/// stdin (`--stdin`), so a remote with many refs does not reach the limit of the command line.
fn neue_commits(kopf: &str, ausser: &[String]) -> Option<(Vec<Value>, Vec<String>)> {
    let ohne: String = ausser
        .iter()
        .flat_map(|h| ["^", h.as_str(), "\n"])
        .collect();
    let commits = log_lesen(&[kopf.into(), "--stdin".into()], Some(ohne.clone()))?;
    let args = [os("rev-list"), os("--boundary"), os(kopf), os("--stdin")];
    let ort = Ort::Repo {
        ordner: None,
        ohne_repo_variablen: false,
    };
    let aus = ausfuehren(
        git_befehl(ort, Ebenen::Fest, None, &args),
        Some(ohne.into_bytes()),
    )?;
    let grenze = String::from_utf8(aus).ok()?;
    let grenze = grenze
        .lines()
        .filter_map(|z| z.strip_prefix('-'))
        .map(str::to_owned)
        .collect();
    Some((commits, grenze))
}

/// `git log` over `revisionen` from old to new, with the raw forms `%an`, `%ae`, `%cn`, `%ce` and `%B` (never `%aN` and the
/// like, never a `.mailmap`); `eingabe` goes to stdin (with `--stdin` among `revisionen`).
fn log_lesen(revisionen: &[OsString], eingabe: Option<String>) -> Option<Vec<Value>> {
    let mut args: Vec<OsString> = vec![
        "-c".into(),
        "log.showSignature=false".into(),
        "-c".into(),
        "i18n.logOutputEncoding=UTF-8".into(),
        "log".into(),
        "--no-mailmap".into(),
        "--no-color".into(),
        "--reverse".into(),
        "--format=%H%x00%an%x00%ae%x00%cn%x00%ce%x00%B%x00".into(),
    ];
    args.extend(revisionen.iter().cloned());
    let refs: Vec<&OsStr> = args.iter().map(OsString::as_os_str).collect();
    let ort = Ort::Repo {
        ordner: None,
        ohne_repo_variablen: false,
    };
    commits_lesen(&ausfuehren(
        git_befehl(ort, Ebenen::Fest, None, &refs),
        eingabe.map(String::into_bytes),
    )?)
}

/// The output of `git log` with the format of [`log_lesen`]: records of six fields, each ended by NUL; git ends each
/// record with a line end, so the hash of every record after the first starts with one.
fn commits_lesen(aus: &[u8]) -> Option<Vec<Value>> {
    let text = std::str::from_utf8(aus).ok()?;
    let teile: Vec<&str> = text.split('\0').collect();
    let (rest, felder) = teile.split_last()?;
    if !rest.trim_matches('\n').is_empty() || felder.len() % 6 != 0 {
        return None;
    }
    felder
        .chunks(6)
        .map(|c| {
            let hash = c[0].strip_prefix('\n').unwrap_or(c[0]);
            hash_form(hash).then(|| {
                json!({
                    "hash": hash,
                    "nachricht": c[5],
                    "autor": {"name": c[1], "mail": c[2]},
                    "committer": {"name": c[3], "mail": c[4]},
                })
            })
        })
        .collect()
}

/// One changed path: what happened and the object of the content in the pushed tree (`None` for a deleted path).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Aenderung {
    pub(crate) art: &'static str,
    pub(crate) objekt: Option<(String, bool)>,
}

/// The output of `git diff-tree -r -z --raw`: `:<mode> <mode> <hash> <hash> <status>` NUL `<pfad>` NUL, repeated. The first
/// entry of a path wins.
fn diff_lesen(aus: &[u8], ziel: &mut BTreeMap<Vec<u8>, Aenderung>) -> Option<()> {
    for (pfad, a) in diff_eintraege(aus)? {
        ziel.entry(pfad).or_insert(a);
    }
    Some(())
}

/// Every entry of the output of `git diff-tree -r -z --raw` (and of `git diff-index --raw -z`, which has the same form), in
/// its order, a path as often as it comes.
pub(crate) fn diff_eintraege(aus: &[u8]) -> Option<Vec<(Vec<u8>, Aenderung)>> {
    let mut eintraege = Vec::new();
    let mut teile = aus.split(|b| *b == 0);
    while let Some(kopf) = teile.next() {
        if kopf.is_empty() {
            continue;
        }
        let kopf = std::str::from_utf8(kopf).ok()?;
        let pfad = teile.next()?.to_vec();
        let f: Vec<&str> = kopf.strip_prefix(':')?.split(' ').collect();
        let [_, modus, _, hash, status] = f[..] else {
            return None;
        };
        let geloescht = status == "D";
        let art = match status {
            "A" => "neu",
            "D" => "geloescht",
            _ => "geaendert",
        };
        let objekt = (!geloescht).then(|| (hash.to_owned(), modus == "160000"));
        eintraege.push((pfad, Aenderung { art, objekt }));
    }
    Some(eintraege)
}

/// The output of `git ls-tree -r -z`: `<mode> <type> <hash>` TAB `<pfad>` NUL, repeated; every path is new.
fn baum_lesen(aus: &[u8], ziel: &mut BTreeMap<Vec<u8>, Aenderung>) -> Option<()> {
    for eintrag in aus.split(|b| *b == 0).filter(|e| !e.is_empty()) {
        let tab = eintrag.iter().position(|b| *b == b'\t')?;
        let kopf = std::str::from_utf8(&eintrag[..tab]).ok()?;
        let [modus, _, hash] = kopf.split(' ').collect::<Vec<_>>()[..] else {
            return None;
        };
        ziel.insert(
            eintrag[tab + 1..].to_vec(),
            Aenderung {
                art: "neu",
                objekt: Some((hash.to_owned(), modus == "160000")),
            },
        );
    }
    Some(())
}

/// The changes of the push in the repository of `ordner` (`None`: the current folder): the difference of the trees from every
/// border commit to the head with full content. Without a border every file of the head is new.
fn aenderungen(
    ordner: Option<&Path>,
    kopf: &str,
    grenze: &[String],
) -> Option<BTreeMap<Vec<u8>, Aenderung>> {
    let mut pfade: BTreeMap<Vec<u8>, Aenderung> = BTreeMap::new();
    if grenze.is_empty() {
        let aus = git(
            ordner,
            &[os("ls-tree"), os("-r"), os("-z"), os(kopf)],
            false,
        )?;
        baum_lesen(&aus, &mut pfade)?;
    }
    for g in grenze {
        let aus = git(
            ordner,
            &[
                os("diff-tree"),
                os("-r"),
                os("-z"),
                os("--no-renames"),
                os("--no-textconv"),
                os("--no-ext-diff"),
                os("--raw"),
                os(g),
                os(kopf),
            ],
            false,
        )?;
        diff_lesen(&aus, &mut pfade)?;
    }
    Some(pfade)
}

/// The changes of one input: each path with its change.
type Schicht = Vec<(Vec<u8>, Aenderung)>;

/// The versions of the paths that the new commits wrote and that the difference of the trees does not show (contract 13.3,
/// every commit on its own): each commit against each of its parents (`-m`, also a merge), a root commit against nothing.
/// Returned in layers: layer `i` holds the `i`-th such version of each path, so no path stands twice in one input.
fn fassungen(commits: &[Value], schon: &BTreeMap<Vec<u8>, Aenderung>) -> Option<Vec<Schicht>> {
    let mut je_pfad: BTreeMap<Vec<u8>, Vec<Aenderung>> = BTreeMap::new();
    for c in commits {
        let aus = git(
            None,
            &[
                os("diff-tree"),
                os("-r"),
                os("-z"),
                os("-m"),
                os("--root"),
                os("--no-commit-id"),
                os("--no-renames"),
                os("--no-textconv"),
                os("--no-ext-diff"),
                os("--raw"),
                os(c["hash"].as_str()?),
            ],
            false,
        )?;
        for (pfad, a) in diff_eintraege(&aus)? {
            schicht_einordnen(&mut je_pfad, schon, pfad, a);
        }
    }
    Some(schichten(je_pfad))
}

/// Keeps a written version (not a deletion) of `pfad` once, unless the difference of the trees already holds it.
fn schicht_einordnen(
    je_pfad: &mut BTreeMap<Vec<u8>, Vec<Aenderung>>,
    schon: &BTreeMap<Vec<u8>, Aenderung>,
    pfad: Vec<u8>,
    a: Aenderung,
) {
    if a.objekt.is_none() || schon.get(&pfad).is_some_and(|s| s.objekt == a.objekt) {
        return;
    }
    let liste = je_pfad.entry(pfad).or_default();
    if !liste.iter().any(|x| x.objekt == a.objekt) {
        liste.push(a);
    }
}

/// Layer `i` holds the `i`-th version of each path.
fn schichten(je_pfad: BTreeMap<Vec<u8>, Vec<Aenderung>>) -> Vec<Schicht> {
    let mut aus: Vec<Schicht> = Vec::new();
    for (pfad, liste) in je_pfad {
        for (i, a) in liste.into_iter().enumerate() {
            if aus.len() <= i {
                aus.push(Vec::new());
            }
            aus[i].push((pfad.clone(), a));
        }
    }
    aus
}

/// The changes as the input names them, with full content read from the repository. The sizes of the blobs are read first
/// (`git cat-file --batch-check`); when they add up to more than [`GRENZE`] bytes no content is read and the answer is
/// `et.eingabe_gross` (contract 13.3, OPEN 17). A size that cannot be read is `et.eingabe` (fail closed).
fn als_json(ordner: Option<&Path>, pfade: Vec<(Vec<u8>, Aenderung)>) -> Result<Vec<Value>, Code> {
    let blobs: Vec<&str> = pfade
        .iter()
        .filter_map(|(_, a)| a.objekt.as_ref())
        .filter(|(_, gitlink)| !gitlink)
        .map(|(h, _)| h.as_str())
        .collect();
    groessen_pruefen(groessen_summe(ordner, &blobs).ok_or(Code::Eingabe)?, GRENZE)?;
    let mut inhalte = inhalte_lesen(ordner, &blobs)
        .ok_or(Code::Eingabe)?
        .into_iter();
    pfade
        .into_iter()
        .map(|(pfad, a)| {
            let pfad = String::from_utf8(pfad).ok()?;
            let inhalt = match a.objekt {
                None => Value::Null,
                // A submodule: its content is the hash of its commit.
                Some((h, true)) => json!({"text": h}),
                Some((_, false)) => {
                    let b = inhalte.next()?;
                    match String::from_utf8(b) {
                        Ok(t) => json!({"text": t}),
                        Err(e) => json!({"hex": hex(e.as_bytes())}),
                    }
                }
            };
            Some(json!({"pfad": pfad, "art": a.art, "inhalt": inhalt}))
        })
        .collect::<Option<Vec<Value>>>()
        .ok_or(Code::Eingabe)
}

/// `et.eingabe_gross` when the contents add up to more than `grenze` bytes. The input as JSON is never smaller than its contents,
/// so nothing that the check of the finished input lets pass is refused here.
pub(crate) fn groessen_pruefen(summe: usize, grenze: usize) -> Result<(), Code> {
    if summe > grenze {
        return Err(Code::EingabeGross);
    }
    Ok(())
}

/// The sum of the sizes of the blobs `hashes`, with `git cat-file --batch-check`; no content is read. `None` when git fails or
/// names a blob in another form.
pub(crate) fn groessen_summe(ordner: Option<&Path>, hashes: &[&str]) -> Option<usize> {
    if hashes.is_empty() {
        return Some(0);
    }
    let eingabe: Vec<u8> = hashes
        .iter()
        .flat_map(|h| format!("{h}\n").into_bytes())
        .collect();
    let ort = Ort::Repo {
        ordner,
        ohne_repo_variablen: false,
    };
    let befehl = git_befehl(
        ort,
        Ebenen::Fest,
        None,
        &[os("cat-file"), os("--batch-check")],
    );
    let aus = ausfuehren(befehl, Some(eingabe))?;
    check_lesen(&aus, hashes)
}

/// The output of `git cat-file --batch-check` for `hashes`: per blob `<hash> blob <groesse>` LF and nothing after. The sum of the
/// sizes; `None` for any other line, another hash, a missing line, a further line or a sum beyond `usize`.
fn check_lesen(aus: &[u8], hashes: &[&str]) -> Option<usize> {
    let text = std::str::from_utf8(aus).ok()?;
    let mut zeilen = text.split('\n');
    let mut summe: usize = 0;
    for h in hashes {
        let [hash, "blob", groesse] = zeilen.next()?.split(' ').collect::<Vec<_>>()[..] else {
            return None;
        };
        if hash != *h {
            return None;
        }
        summe = summe.checked_add(groesse.parse::<usize>().ok()?)?;
    }
    (zeilen.next() == Some("") && zeilen.next().is_none()).then_some(summe)
}

fn hex(b: &[u8]) -> String {
    use std::fmt::Write as _;
    b.iter()
        .fold(String::with_capacity(b.len() * 2), |mut s, x| {
            let _ = write!(s, "{x:02x}");
            s
        })
}

/// The contents of the blobs, in their order, read with `git cat-file --batch` (no filter, no text conversion).
pub(crate) fn inhalte_lesen(ordner: Option<&Path>, hashes: &[&str]) -> Option<Vec<Vec<u8>>> {
    if hashes.is_empty() {
        return Some(Vec::new());
    }
    let eingabe: Vec<u8> = hashes
        .iter()
        .flat_map(|h| format!("{h}\n").into_bytes())
        .collect();
    let ort = Ort::Repo {
        ordner,
        ohne_repo_variablen: false,
    };
    let befehl = git_befehl(ort, Ebenen::Fest, None, &[os("cat-file"), os("--batch")]);
    let aus = ausfuehren(befehl, Some(eingabe))?;
    batch_lesen(&aus, hashes)
}

/// The output of `git cat-file --batch` for `hashes`: per blob `<hash> blob <groesse>` LF, the content, LF; nothing after.
fn batch_lesen(aus: &[u8], hashes: &[&str]) -> Option<Vec<Vec<u8>>> {
    let mut rest = aus;
    let mut inhalte = Vec::with_capacity(hashes.len());
    for h in hashes {
        let ende = rest.iter().position(|b| *b == b'\n')?;
        let kopf = std::str::from_utf8(&rest[..ende]).ok()?;
        let [hash, "blob", groesse] = kopf.split(' ').collect::<Vec<_>>()[..] else {
            return None;
        };
        let groesse: usize = groesse.parse().ok()?;
        if hash != *h || rest.len() < ende + 1 + groesse + 1 || rest[ende + 1 + groesse] != b'\n' {
            return None;
        }
        inhalte.push(rest[ende + 1..ende + 1 + groesse].to_vec());
        rest = &rest[ende + 2 + groesse..];
    }
    rest.is_empty().then_some(inhalte)
}

/// Whether the remote hash bounds the new commits: not the zero hash (a new ref) and a commit of this repository
/// (`bekannt`). The refs the remote names bound them in any case (contract 13.3).
fn remote_als_grenze(remote: &str, bekannt: bool) -> bool {
    !null_hash(remote) && bekannt
}

/// The only element of `v`; `None` for none or more than one (fail closed).
fn genau_einer(v: Vec<Value>) -> Option<Value> {
    if v.len() != 1 {
        return None;
    }
    v.into_iter().next()
}

/// The places of the ssh program that the hook trusts for `ssh -G`: a system folder whose file the agent cannot write.
const SYSTEM_SSH: [&str; 4] = [
    "/usr/bin/ssh",
    "/bin/ssh",
    "/usr/local/bin/ssh",
    "C:\\Windows\\System32\\OpenSSH\\ssh.exe",
];

/// The URL the core checks (contract 13.3, H2): for a remote over ssh the host as `ssh -G` resolves it with `befehl`, the
/// program and arguments that git takes and that [`ssh_befehl`] trusts; every other remote as git hands it over. A remote over
/// ssh without a trusted program, or that `ssh -G` does not resolve, gets a form without normal form, so it counts as a
/// target repository (fail closed).
fn pruef_url(url: &str, befehl: Option<&[String]>) -> String {
    let Some((host, port, pfad)) = ssh_teile(url) else {
        return url.to_owned();
    };
    befehl
        .and_then(|befehl| ssh_hostname(befehl, host, port))
        .map_or_else(
            || format!("nicht-abbildbar://{url}"),
            |h| format!("ssh://{h}/{pfad}"),
        )
}

/// The ssh program and its arguments as git would start it: `GIT_SSH_COMMAND`, else `core.sshCommand`, else `GIT_SSH`, else
/// `ssh` from `PATH`. `None` when a `GIT_CONFIG*` variable other than `GIT_CONFIG_NOSYSTEM` reached the hook (git may have read another `core.sshCommand`),
/// when the command holds a shell character, when the program is not one of [`SYSTEM_SSH`] or the account could write it,
/// and when an argument is `-F`, `-J` or a proxy option.
fn ssh_befehl(
    umgebung: &[(String, String)],
    sshcommand: Option<&str>,
    konto: u32,
) -> Option<Vec<String>> {
    let wert = |n: &str| {
        umgebung
            .iter()
            .find(|(k, _)| k == n)
            .map(|(_, v)| v.as_str())
    };
    // GIT_CONFIG_NOSYSTEM only drops a source; the reading of core.sshCommand follows it (see `sshcommand`).
    if umgebung.iter().any(|(k, _)| {
        k.to_ascii_uppercase().starts_with("GIT_CONFIG") && k != "GIT_CONFIG_NOSYSTEM"
    }) {
        return None;
    }
    let woerter: Vec<String> = if let Some(b) = wert("GIT_SSH_COMMAND").or(sshcommand) {
        befehl_woerter(b)?
    } else if let Some(p) = wert("GIT_SSH") {
        vec![p.to_owned()]
    } else {
        vec![im_path(wert("PATH")?)?.to_string_lossy().into_owned()]
    };
    let (programm, args) = woerter.split_first()?;
    (vertrautes_ssh(Path::new(programm), konto) && args_erlaubt(args)).then_some(woerter)
}

/// Whether git ran without the system configuration (`GIT_CONFIG_NOSYSTEM` set, in any value: git reads it as a boolean,
/// and a value it would read as false only makes the hook ignore the system scope too, so it maps less, never more).
fn ohne_systemkonfiguration(umgebung: &[(String, String)]) -> bool {
    umgebung.iter().any(|(k, _)| k == "GIT_CONFIG_NOSYSTEM")
}

/// The `core.sshCommand` that git took for the push in the repository of `ordner` (`None`: the current folder): read with
/// [`Ebenen::WieDerPush`], the last value of system, user and repository (see [`letzter_wert`]); with `GIT_CONFIG_NOSYSTEM`
/// in the environment of the push none of the system.
fn sshcommand(ordner: Option<&Path>, umgebung: &[(String, String)]) -> Option<String> {
    let ort = Ort::Repo {
        ordner,
        ohne_repo_variablen: false,
    };
    let args = [
        os("config"),
        os("--show-scope"),
        os("--get-all"),
        os("core.sshCommand"),
    ];
    let aus = ausfuehren(git_befehl(ort, Ebenen::WieDerPush, None, &args), None)?;
    letzter_wert(
        &String::from_utf8(aus).ok()?,
        ohne_systemkonfiguration(umgebung),
    )
}

/// The words of a command without any shell character; `None` with one.
fn befehl_woerter(befehl: &str) -> Option<Vec<String>> {
    if befehl.contains(|c: char| "$`\\'\";|&<>()*?[]{}~#!\n".contains(c)) {
        return None;
    }
    let woerter: Vec<String> = befehl.split_whitespace().map(str::to_owned).collect();
    (!woerter.is_empty()).then_some(woerter)
}

/// The first file `ssh` in the folders of `path`.
fn im_path(path: &str) -> Option<PathBuf> {
    std::env::split_paths(path)
        .map(|d| d.join("ssh"))
        .find(|p| p.is_file())
}

/// Whether `programm` is one of [`SYSTEM_SSH`] after resolving links, and neither it nor its folder is writable for `konto`.
fn vertrautes_ssh(programm: &Path, konto: u32) -> bool {
    let Ok(echt) = std::fs::canonicalize(programm) else {
        return false;
    };
    let bekannt = SYSTEM_SSH
        .iter()
        .filter_map(|s| std::fs::canonicalize(s).ok())
        .any(|s| s == echt);
    bekannt
        && [Some(echt.as_path()), echt.parent()]
            .into_iter()
            .flatten()
            .all(|p| rechte(p).is_some_and(|(b, m)| !schreibbar(b, m, konto, false)))
}

/// Arguments without another configuration file (`-F`), a jump host (`-J`) or a proxy command (`-o ProxyCommand`,
/// `-o ProxyJump`, in any case and form).
fn args_erlaubt(args: &[String]) -> bool {
    let mut vorher_o = false;
    for a in args {
        let klein = a.to_ascii_lowercase();
        let option = if vorher_o {
            Some(klein.as_str())
        } else {
            klein.strip_prefix("-o")
        };
        if a.starts_with("-F") || a.starts_with("-J") {
            return false;
        }
        if let Some(o) = option.filter(|o| !o.is_empty()) {
            let o = o.trim_start();
            if o.starts_with("proxycommand") || o.starts_with("proxyjump") {
                return false;
            }
        }
        vorher_o = a == "-o";
    }
    !vorher_o
}

/// The host that `ssh -G` names for `host` (and `port`) with the program and arguments of `befehl`; `None` when ssh fails
/// or its output does not name exactly one host.
fn ssh_hostname(befehl: &[String], host: &str, port: Option<&str>) -> Option<String> {
    let (programm, args) = befehl.split_first()?;
    let mut c = Command::new(programm);
    c.args(args).arg("-G");
    if let Some(p) = port {
        c.args(["-p", p]);
    }
    let aus = c
        .arg("--")
        .arg(host)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !aus.status.success() {
        return None;
    }
    hostname_lesen(&String::from_utf8(aus.stdout).ok()?)
}

/// The one line `hostname <name>` of the output of `ssh -G`; `None` without one, with two or with an empty name.
fn hostname_lesen(text: &str) -> Option<String> {
    let mut namen = text.lines().filter_map(|z| z.strip_prefix("hostname "));
    let name = namen.next()?.trim();
    (namen.next().is_none() && !name.is_empty() && !name.contains(char::is_whitespace))
        .then(|| name.to_owned())
}

/// Stage 8 of the hook after the core: a target that is no target repository is refused with `et.ziel_nicht_eingetragen`,
/// unless `hook.json` allows foreign targets.
fn nachstufe_8(e: Entscheid, fremde_ziele: bool) -> Entscheid {
    if e.ergebnis != Ergebnis::NichtEingetragen || fremde_ziele {
        return e;
    }
    Entscheid {
        ergebnis: Ergebnis::Abgelehnt,
        code: Some(Code::ZielNichtEingetragen),
        funde: Vec::new(),
        anzahl: 0,
        weitere: 0,
        ausgeschlossen: None,
        uebernommen: None,
        freigabe: None,
    }
}

/// Stage 17 of the hook after the core and stage 8: an open working folder (`offen`) refuses with `et.entwurf_offen`, before the
/// marking of single files (`et.entwurf`) and stage 18; an earlier stage keeps its refusal.
fn nachstufe_17(e: Entscheid, offen: bool) -> Entscheid {
    let spaeter = matches!(
        e.code,
        None | Some(Code::Entwurf | Code::Identitaet | Code::Trailer)
    );
    if !offen || !spaeter {
        return e;
    }
    Entscheid {
        ergebnis: Ergebnis::Abgelehnt,
        code: Some(Code::EntwurfOffen),
        funde: Vec::new(),
        anzahl: 0,
        weitere: 0,
        ausgeschlossen: None,
        uebernommen: None,
        freigabe: None,
    }
}

/// The stages of the hook after the core: stage 8, then stage 17.
fn nachstufen(e: Entscheid, datei: &HookDatei) -> Entscheid {
    nachstufe_17(nachstufe_8(e, datei.fremde_ziele), stufe_17_offen(datei))
}

/// Stage 17 of the hook: whether the state of the draft of the session refuses the whole push (contract 10.3, state `offen`).
fn stufe_17_offen(datei: &HookDatei) -> bool {
    datei
        .entwurf
        .as_deref()
        .is_some_and(|p| entwurf_offen(p, datei.konto))
        && entwurf_sperrt(datei_lesen(&datei.pflichten, DATEI_GRENZE))
}

/// Whether stage 17 is on for the duty file: `entwurfsmarkierung` and `entwurf_sperrt`. A file that cannot be read or is not
/// valid counts as on; the core refuses it at its own stage first.
fn entwurf_sperrt(roh: Option<Vec<u8>>) -> bool {
    roh.and_then(|r| crate::pflichten::Pflichten::laden(&r).ok())
        .is_none_or(|p| p.entwurfsmarkierung && p.entwurf_sperrt)
}

/// Whether the state file `pfad` of the draft of the session refuses the push (contract 10.3, state `offen`): its folder must be
/// a folder that is not of the account of the agent (`konto`, root is always allowed) with exactly the mode 0711; then only a
/// missing file (`ENOENT`, without following a link) is no state. Every other answer refuses (fail closed). The hook never reads
/// the file. Under other systems than Unix the folder cannot be checked: always refused.
fn entwurf_offen(pfad: &Path, konto: u32) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt as _;
        let ordner_gut = pfad
            .parent()
            .and_then(|o| std::fs::symlink_metadata(o).ok())
            .is_some_and(|m| {
                m.is_dir() && (m.uid() == 0 || m.uid() != konto) && (m.mode() & 0o7777) == 0o711
            });
        let fehlt = matches!(
            std::fs::symlink_metadata(pfad),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound
        );
        !ordner_gut || !fehlt
    }
    #[cfg(not(unix))]
    {
        let _ = (pfad, konto);
        true
    }
}

/// The input of `pruefe` for one line of stdin (contract 13.3), as JSON.
fn eingabe_fuer(z: &RefZeile, lage: &Lage) -> Result<Vec<Value>, Code> {
    // A branch without `refs/heads/`; every other ref (a tag, `refs/for/main`) by its full name, which the core treats as a ref
    // without a branch (contract 9.1, Z1).
    let ast = z.remote_ref.strip_prefix("refs/heads/").map(str::to_owned);
    let zweig = ast.clone().unwrap_or_else(|| z.remote_ref.clone());
    // Without the word of the remote every branch counts as its main branch (fail closed).
    let hauptzweig = lage
        .hauptzweig
        .clone()
        .or(ast)
        .unwrap_or_else(|| "main".to_owned());
    let mut schichten_json: Vec<Vec<Value>> = Vec::new();
    let (mut commits, aenderungen) = if null_hash(&z.lokal) {
        // Deleting a ref writes as well: one commit that stands for the delete, with the zero hash and no identity.
        let leer = json!({"name": "", "mail": ""});
        (
            vec![json!({"hash": z.lokal, "nachricht": "", "autor": leer, "committer": leer})],
            Vec::new(),
        )
    } else {
        let kopf = commit_von(&z.lokal).ok_or(Code::Eingabe)?;
        // Bounded by the refs of the remote as the remote names them, and by the old hash of the line, which git took from the
        // remote as well; a local ref never bounds (contract 13.3, OPEN 21).
        let mut ausser = lage.am_remote.clone();
        if remote_als_grenze(&z.remote, ist_commit(&z.remote)) {
            ausser.push(z.remote.clone());
        }
        let (commits, grenze) = neue_commits(&kopf, &ausser).ok_or(Code::Eingabe)?;
        if commits.is_empty() {
            // No new commit (a branch made at a commit the remote has): the head itself stands for the push.
            let kopf_commit = log_lesen(&["-1".into(), kopf.clone().into()], None)
                .and_then(genau_einer)
                .ok_or(Code::Eingabe)?;
            (vec![kopf_commit], Vec::new())
        } else {
            let pfade = aenderungen(None, &kopf, &grenze).ok_or(Code::Eingabe)?;
            for s in fassungen(&commits, &pfade).ok_or(Code::Eingabe)? {
                schichten_json.push(als_json(None, s)?);
            }
            let haupt = als_json(None, pfade.into_iter().collect())?;
            (commits, haupt)
        }
    };
    // An annotated tag: each tag object of the chain after the commits, the pushed object last (contract 6.2, T1). A name in the
    // head of a tag object that differs from the name of the ref is checked as a ref name of its own (D3).
    let mut tagnamen: BTreeSet<String> = BTreeSet::new();
    if !null_hash(&z.lokal) {
        let (eintraege, namen) = tag_kette(&z.lokal).ok_or(Code::Eingabe)?;
        commits.extend(eintraege);
        tagnamen.extend(namen.iter().map(|n| format!("refs/tags/{n}")));
        tagnamen.remove(&zweig);
    }
    let eingabe = |zweig: &str, aenderungen: Vec<Value>| {
        json!({
            "fassung": 1,
            "seite": "push",
            "projekt": lage.projekt,
            "kunde": lage.kunde,
            "ziel": {"url": lage.pruef_url, "zweig": zweig, "hauptzweig": hauptzweig},
            "commits": commits,
            "aenderungen": aenderungen,
            "freigabe": lage.freigabe,
        })
    };
    // The difference of the trees first, then each layer of the versions in between (contract 13.3, every commit on its own),
    // then the difference once more under each other name of a tag object.
    let weitere: Vec<Value> = tagnamen
        .iter()
        .map(|n| eingabe(n, aenderungen.clone()))
        .collect();
    Ok(std::iter::once(aenderungen)
        .chain(schichten_json)
        .map(|a| eingabe(&zweig, a))
        .chain(weitere)
        .collect())
}

/// The hook: the files of `hook.json`, then one decision per line of stdin. The first refusal or error answers; without one,
/// the answer of the line that used an approval, else of the last line.
fn hook(remote: &OsStr, url: &OsStr, stdin: &mut dyn Read) -> Result<Ausgang, Code> {
    let (Some(_), Some(url)) = (remote.to_str(), url.to_str()) else {
        return Err(Code::Eingabe);
    };
    let baum = arbeitsbaum(Path::new("."), false).ok_or(Code::Intern)?;
    let ordner_roh = hookpfad(Path::new("."), false).ok_or(Code::HookpfadFalsch)?;
    // The account comes from hook.json; whether hook.json may be trusted is the check of its rights.
    let ordner = std::fs::canonicalize(&ordner_roh).map_err(|_| Code::HookFehlt)?;
    let datei = HookDatei::lesen(&ordner)?;
    ordner_pruefen(&ordner, datei.konto)?;
    if datei.pfade().any(|p| unter(p, &baum)) {
        return Err(Code::HookordnerSchreibbar);
    }
    let optionen = datei_lesen(&datei.optionen, DATEI_GRENZE)
        .and_then(|roh| Optionen::laden(&roh).ok())
        .ok_or(Code::VorgabeUngueltig)?;
    // The duty file is required in hook.json even where the core would not read it (fail closed); its content counts at stage 9.
    if !datei.pflichten.is_file() {
        return Err(Code::PflichtenUngueltig);
    }
    let roh = begrenzt_lesen(stdin, GRENZE).ok_or(Code::Eingabe)?;
    let zeilen = String::from_utf8(roh)
        .ok()
        .and_then(|t| ref_zeilen(&t))
        .ok_or(Code::Eingabe)?;
    let verbraucht_roh = wahlweise_lesen(datei.verbraucht.as_ref())?;
    let verbraucht = match verbraucht_roh {
        None => Vec::new(),
        Some(_) => datei
            .verbraucht
            .as_deref()
            .and_then(verbraucht_lesen)
            .ok_or(Code::Eingabe)?,
    };
    let freigabe = match wahlweise_lesen(datei.freigabe.as_ref())? {
        None => Value::Null,
        Some(b) => crate::json::lesen(&b).map_err(|_| Code::Eingabe)?,
    };
    // An approval without a list of used ones could pass again: refused, whether hook.json names no list or the file is
    // missing (contract 6.1 and 13.3, F1 and F2, fail closed).
    if !freigabe.is_null() && verbraucht_roh.is_none() {
        return Err(Code::Eingabe);
    }
    let (befehl, pruef_url) = ssh_und_ziel(url, datei.konto);
    // Project and customer: the session wins; without one the mapping of the remote (13.3), the customer then unknown.
    let (projekt, kunde) = match wahlweise_lesen(datei.sitzung.as_ref())? {
        Some(b) => {
            let (p, k) = sitzung_lesen(&b).ok_or(Code::Eingabe)?;
            (Some(p), k)
        }
        None => (
            normalform(&pruef_url).and_then(|n| {
                optionen
                    .repo_projekte
                    .iter()
                    .find(|(k, _)| n.gleich(k))
                    .map(|(_, p)| p.clone())
            }),
            None,
        ),
    };
    let (hauptzweig, am_remote) = remote_befragen(url, &ordner, befehl.as_deref());
    let lage = Lage {
        pruef_url,
        projekt,
        kunde,
        freigabe,
        hauptzweig,
        am_remote,
    };
    let pflichten = datei.pflichten.clone();
    let eingaben = zeilen.iter().flat_map(|z| match eingabe_fuer(z, &lage) {
        Ok(v) => v.into_iter().map(Ok).collect::<Vec<_>>(),
        Err(c) => vec![Err(c)],
    });
    let entscheide = eingaben.map(|wert| -> Result<Entscheid, Code> {
        let bytes = eingabe_bytes(&wert?, GRENZE)?;
        let eingabe = Eingabe::lesen(&bytes, Seite::Push)?;
        drop(bytes);
        let e = entscheide_mit(
            &eingabe,
            &optionen,
            || datei_lesen(&pflichten, DATEI_GRENZE),
            &verbraucht,
        );
        Ok(nachstufen(e, &datei))
    });
    // No line: git sends nothing, and the gate has nothing to decide.
    let entscheid = antwort_waehlen(entscheide)?.unwrap_or(Entscheid {
        ergebnis: Ergebnis::NichtEingetragen,
        code: None,
        funde: Vec::new(),
        anzahl: 0,
        weitere: 0,
        ausgeschlossen: None,
        uebernommen: None,
        freigabe: None,
    });
    // The used approval is entered before git sends anything: a failed push needs a new approval (contract 6.3).
    if let Some(kennung) = &entscheid.freigabe {
        let pfad = datei.verbraucht.as_deref().ok_or(Code::Eingabe)?;
        verbrauch_eintragen(pfad, kennung)?;
    }
    Ok(Ausgang::entschieden(&entscheid))
}

/// The ssh program git takes for the push (see [`ssh_befehl`], from the environment of the hook) and the URL the core checks
/// (see [`pruef_url`]).
fn ssh_und_ziel(url: &str, konto: u32) -> (Option<Vec<String>>, String) {
    let umgebung: Vec<(String, String)> = std::env::vars_os()
        .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)))
        .collect();
    let sshcommand = sshcommand(None, &umgebung);
    let befehl = ssh_befehl(&umgebung, sshcommand.as_deref(), konto);
    let pruef_url = pruef_url(url, befehl.as_deref());
    (befehl, pruef_url)
}

/// At most `grenze` bytes from `ein`; `None` when it holds more or cannot be read.
fn begrenzt_lesen(ein: &mut dyn Read, grenze: usize) -> Option<Vec<u8>> {
    let mut roh = Vec::new();
    if ein.take(grenze as u64 + 1).read_to_end(&mut roh).is_err() || roh.len() > grenze {
        return None;
    }
    Some(roh)
}

/// The input as JSON bytes; `et.eingabe_gross` beyond `grenze` bytes.
fn eingabe_bytes(wert: &Value, grenze: usize) -> Result<Vec<u8>, Code> {
    let bytes = serde_json::to_vec(wert).map_err(|_| Code::Intern)?;
    if bytes.len() > grenze {
        return Err(Code::EingabeGross);
    }
    Ok(bytes)
}

/// The answer over the decisions of all lines, read in order: the first error or refusal ends it; without one the
/// decision that used an approval, else the last; `None` without a line.
fn antwort_waehlen(
    entscheide: impl Iterator<Item = Result<Entscheid, Code>>,
) -> Result<Option<Entscheid>, Code> {
    let mut antwort: Option<Entscheid> = None;
    for e in entscheide {
        let e = e?;
        if e.ergebnis == Ergebnis::Abgelehnt {
            return Ok(Some(e));
        }
        if antwort.as_ref().is_none_or(|a| a.freigabe.is_none()) {
            antwort = Some(e);
        }
    }
    Ok(antwort)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fremde_ziele_in_hook_json() {
        let basis = r#""fassung":1,"konto":"7","optionen":"/o","pflichten":"/p""#;
        let lies = |zusatz: &str| HookDatei::aus_bytes(format!("{{{basis}{zusatz}}}").as_bytes());
        assert!(
            lies(r#","fremde_ziele":"erlauben""#)
                .expect("form")
                .fremde_ziele
        );
        for z in [
            "",
            r#","fremde_ziele":"ablehnen""#,
            r#","fremde_ziele":null"#,
            r#","fremde_ziele":true"#,
            r#","fremde_ziele":"Erlauben""#,
        ] {
            assert!(!lies(z).expect("form").fremde_ziele, "{z}");
        }
    }

    #[test]
    fn stufe_8_nach_dem_kern() {
        let aus = ent(Ergebnis::NichtEingetragen, Some("fg-1"));
        let n = nachstufe_8(aus.clone(), false);
        assert_eq!(n.ergebnis, Ergebnis::Abgelehnt);
        assert_eq!(n.code, Some(Code::ZielNichtEingetragen));
        assert_eq!(n.freigabe, None);
        assert_eq!(nachstufe_8(aus.clone(), true), aus);
        for e in [ent(Ergebnis::Erlaubt, None), ent(Ergebnis::Abgelehnt, None)] {
            assert_eq!(nachstufe_8(e.clone(), false), e);
            assert_eq!(nachstufe_8(e.clone(), true), e);
        }
        assert_eq!(Code::ZielNichtEingetragen.rc(), 1);
    }

    fn aend(art: &'static str, h: Option<&str>) -> Aenderung {
        Aenderung {
            art,
            objekt: h.map(|h| (h.to_owned(), false)),
        }
    }

    #[test]
    fn fassungen_in_schichten() {
        let mut schon = BTreeMap::new();
        schon.insert(b"a".to_vec(), aend("geaendert", Some("a3")));
        let mut je = BTreeMap::new();
        for (pfad, h) in [
            ("a", Some("a1")),
            ("a", Some("a2")),
            ("a", Some("a3")),
            ("a", Some("a1")),
            ("b", Some("b1")),
            ("c", None),
        ] {
            schicht_einordnen(&mut je, &schon, pfad.as_bytes().to_vec(), aend("neu", h));
        }
        let s = schichten(je);
        assert_eq!(
            s,
            vec![
                vec![
                    (b"a".to_vec(), aend("neu", Some("a1"))),
                    (b"b".to_vec(), aend("neu", Some("b1")))
                ],
                vec![(b"a".to_vec(), aend("neu", Some("a2")))],
            ]
        );
        assert_eq!(
            schichten(BTreeMap::new()),
            Vec::<Vec<(Vec<u8>, Aenderung)>>::new()
        );
        let mut nur_geloescht = BTreeMap::new();
        nur_geloescht.insert(b"a".to_vec(), aend("geloescht", None));
        let mut je = BTreeMap::new();
        schicht_einordnen(
            &mut je,
            &nur_geloescht,
            b"a".to_vec(),
            aend("neu", Some("a1")),
        );
        assert_eq!(je.len(), 1);
    }

    #[test]
    fn diff_eintraege_behalten_jede_zeile() {
        let a = "1".repeat(40);
        let b = "2".repeat(40);
        let z = "0".repeat(40);
        let aus = format!(
            ":100644 100644 {a} {b} M\0x\0:100644 100644 {a} {a} M\0x\0:100644 000000 {a} {z} D\0y\0"
        );
        let e = diff_eintraege(aus.as_bytes()).expect("form");
        assert_eq!(e.len(), 3);
        assert_eq!(
            e[0],
            (
                b"x".to_vec(),
                Aenderung {
                    art: "geaendert",
                    objekt: Some((b.clone(), false))
                }
            )
        );
        assert_eq!(
            e[1],
            (
                b"x".to_vec(),
                Aenderung {
                    art: "geaendert",
                    objekt: Some((a.clone(), false))
                }
            )
        );
        assert_eq!(
            e[2],
            (
                b"y".to_vec(),
                Aenderung {
                    art: "geloescht",
                    objekt: None
                }
            )
        );
    }

    #[test]
    fn woerter_eines_ssh_befehls() {
        assert_eq!(
            befehl_woerter("/usr/bin/ssh  -o  A=b"),
            Some(vec![
                "/usr/bin/ssh".to_owned(),
                "-o".to_owned(),
                "A=b".to_owned()
            ])
        );
        assert_eq!(befehl_woerter("   "), None);
        for b in [
            "ssh $X",
            "ssh `x`",
            "ssh \\x",
            "ssh 'x'",
            "ssh \"x\"",
            "ssh;x",
            "ssh|x",
            "ssh&x",
            "ssh>x",
            "ssh<x",
            "ssh(x)",
            "ssh *",
            "ssh ?",
            "ssh [x]",
            "ssh {x}",
            "~/ssh",
            "ssh #",
            "ssh !",
            "ssh\nx",
        ] {
            assert_eq!(befehl_woerter(b), None, "{b}");
        }
    }

    #[test]
    fn erlaubte_ssh_argumente() {
        let a = |v: &[&str]| args_erlaubt(&v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>());
        assert!(a(&[]));
        assert!(a(&[
            "-o",
            "HostName=h.example",
            "-p",
            "22",
            "-oBatchMode=yes",
            "-v"
        ]));
        for v in [
            &["-F", "/x"][..],
            &["-F/x"],
            &["-J", "h"],
            &["-Jh"],
            &["-o", "ProxyCommand=nc %h"],
            &["-o", "proxyjump=h"],
            &["-oProxyCommand=x"],
            &["-o", " ProxyJump h"],
            &["-o"],
        ] {
            assert!(!a(v), "{v:?}");
        }
    }

    #[test]
    fn hostname_aus_ssh_g() {
        assert_eq!(
            hostname_lesen("user git\nhostname h.example\nport 22\n").as_deref(),
            Some("h.example")
        );
        for t in [
            "",
            "port 22\n",
            "hostname \n",
            "hostname a\nhostname b\n",
            "hostname a b\n",
            "xhostname a\n",
        ] {
            assert_eq!(hostname_lesen(t), None, "{t:?}");
        }
    }

    fn u(v: &[(&str, &str)]) -> Vec<(String, String)> {
        v.iter()
            .map(|(k, w)| ((*k).to_owned(), (*w).to_owned()))
            .collect()
    }

    /// A fresh repository in the temporary folder, `git` run there with a fixed identity; removed by the caller.
    fn testrepo(name: &str) -> (PathBuf, impl Fn(&[&str]) -> String) {
        let ordner =
            std::env::temp_dir().join(format!("wb-exporttor-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        std::fs::create_dir_all(&ordner).expect("folder");
        let o = ordner.clone();
        let g = move |args: &[&str]| {
            let aus = Command::new("git")
                .args(args)
                .current_dir(&o)
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_AUTHOR_NAME", "Test")
                .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
                .env("GIT_COMMITTER_NAME", "Test")
                .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
                .output()
                .expect("git");
            assert!(aus.status.success(), "git {args:?}");
            String::from_utf8(aus.stdout)
                .expect("utf-8")
                .trim_end()
                .to_owned()
        };
        g(&["init", "-q", "-b", "main"]);
        (ordner, g)
    }

    #[test]
    fn aenderungen_im_testrepo() {
        let (ordner, g) = testrepo("aenderungen");
        let schreibe =
            |pfad: &str, text: &str| std::fs::write(ordner.join(pfad), text).expect("file");
        schreibe("a", "1\n");
        schreibe("weg", "x\n");
        schreibe("alt", "r\n");
        g(&["add", "a", "weg", "alt"]);
        g(&["commit", "-q", "-m", "eins"]);
        let basis = g(&["rev-parse", "HEAD"]);
        // A changed file, a deletion and a rename (with --no-renames: the old path deleted, the new one new).
        schreibe("a", "2\n");
        g(&["rm", "-q", "weg"]);
        g(&["mv", "alt", "umbenannt"]);
        g(&["add", "a"]);
        g(&["commit", "-q", "-m", "zwei"]);
        let kopf = g(&["rev-parse", "HEAD"]);
        let blob = |pfad: &str| Some((g(&["rev-parse", &format!("HEAD:{pfad}")]), false));
        let aend = |art: &'static str, objekt| Aenderung { art, objekt };
        let soll: BTreeMap<Vec<u8>, Aenderung> = [
            (b"a".to_vec(), aend("geaendert", blob("a"))),
            (b"alt".to_vec(), aend("geloescht", None)),
            (b"umbenannt".to_vec(), aend("neu", blob("umbenannt"))),
            (b"weg".to_vec(), aend("geloescht", None)),
        ]
        .into_iter()
        .collect();
        assert_eq!(
            aenderungen(Some(&ordner), &kopf, std::slice::from_ref(&basis)),
            Some(soll)
        );
        let alle = aenderungen(Some(&ordner), &kopf, &[]).expect("tree");
        assert_eq!(
            alle.keys().cloned().collect::<Vec<_>>(),
            vec![b"a".to_vec(), b"umbenannt".to_vec()]
        );
        assert!(alle.values().all(|a| a.art == "neu"));
        assert_eq!(aenderungen(Some(&ordner), &kopf, &["0".repeat(40)]), None);
        let _ = std::fs::remove_dir_all(&ordner);
    }

    #[test]
    fn sshcommand_im_testrepo() {
        let (ordner, g) = testrepo("sshcommand");
        g(&["config", "core.sshCommand", "/usr/bin/ssh -o A=eins"]);
        assert_eq!(
            sshcommand(Some(&ordner), &[]).as_deref(),
            Some("/usr/bin/ssh -o A=eins")
        );
        g(&[
            "config",
            "--add",
            "core.sshCommand",
            "/usr/bin/ssh -o A=zwei",
        ]);
        assert_eq!(
            sshcommand(Some(&ordner), &u(&[("GIT_CONFIG_NOSYSTEM", "1")])).as_deref(),
            Some("/usr/bin/ssh -o A=zwei")
        );
        let _ = std::fs::remove_dir_all(&ordner);
    }

    #[test]
    fn ohne_system_nur_mit_der_variable() {
        assert!(ohne_systemkonfiguration(&u(&[
            ("A", "1"),
            ("GIT_CONFIG_NOSYSTEM", "1")
        ])));
        assert!(!ohne_systemkonfiguration(&u(&[
            ("GIT_CONFIG_NOSYSTEMX", "1"),
            ("git_config_nosystem", "1")
        ])));
        assert!(!ohne_systemkonfiguration(&[]));
    }

    #[test]
    fn sshcommand_nach_scope() {
        let aus = "system\t/usr/bin/ssh -o A=s\nglobal\t/usr/bin/ssh -o A=g\nlocal\t/usr/bin/ssh -o A=l\n";
        assert_eq!(
            letzter_wert(aus, false).as_deref(),
            Some("/usr/bin/ssh -o A=l")
        );
        assert_eq!(
            letzter_wert(aus, true).as_deref(),
            Some("/usr/bin/ssh -o A=l")
        );
        let nur_system = "global\t/usr/bin/ssh -o A=g\nsystem\t/usr/bin/ssh -o A=s\n";
        assert_eq!(
            letzter_wert(nur_system, false).as_deref(),
            Some("/usr/bin/ssh -o A=s")
        );
        assert_eq!(
            letzter_wert(nur_system, true).as_deref(),
            Some("/usr/bin/ssh -o A=g")
        );
        assert_eq!(letzter_wert("system\t/usr/bin/ssh\n", true), None);
        assert_eq!(letzter_wert("", false), None);
        assert_eq!(letzter_wert("ohne-tab\n", false), None);
        // The fixed value of the command line never counts; the value of the repository before it does.
        let mit_fest = "local\t/x/hooks\ncommand\t/dev/null\n";
        assert_eq!(letzter_wert(mit_fest, false).as_deref(), Some("/x/hooks"));
        assert_eq!(letzter_wert("command\tssh\n", false), None);
    }

    #[test]
    fn protokolle_nur_enger() {
        assert_eq!(protokolle(None), "https:ssh");
        assert_eq!(protokolle(Some("https")), "https");
        assert_eq!(protokolle(Some("ssh:file:ext")), "ssh");
        assert_eq!(protokolle(Some("file:ext")), "");
        assert_eq!(protokolle(Some("")), "");
        assert_eq!(protokolle(Some("ext:ssh:https")), "https:ssh");
        assert!(ist_https("https://h.example/x"));
        assert!(ist_https("HTTPS://h.example/x"));
        for u in ["http://h.example/x", "https:/x", "ext::x", "", "git://h/x"] {
            assert!(!ist_https(u), "{u}");
        }
    }

    #[test]
    fn abfrage_nur_https_und_ssh_mit_einem_programm() {
        let eins = [String::from("/usr/bin/ssh")];
        let zwei = [String::from("/usr/bin/ssh"), String::from("-v")];
        for befehl in [None, Some(&eins[..]), Some(&zwei[..])] {
            assert_eq!(
                abfrage_weg("https://h.example/x.git", befehl),
                Some(Abfrage::Https)
            );
        }
        for url in ["ssh://git@h.example/x.git", "git@h.example:x.git"] {
            assert_eq!(
                abfrage_weg(url, Some(&eins)),
                Some(Abfrage::Ssh("/usr/bin/ssh")),
                "{url}"
            );
            assert_eq!(abfrage_weg(url, Some(&zwei)), None, "{url}");
            assert_eq!(abfrage_weg(url, Some(&[])), None, "{url}");
            assert_eq!(abfrage_weg(url, None), None, "{url}");
        }
        for url in [
            "git://h.example/x.git",
            "http://h.example/x.git",
            "/srv/x.git",
            "file:///srv/x.git",
        ] {
            for befehl in [None, Some(&eins[..])] {
                assert_eq!(abfrage_weg(url, befehl), None, "{url}");
            }
        }
    }

    /// The variables of a built call: name and value, `None` for a removed one.
    fn variablen(b: &Command) -> BTreeMap<String, Option<String>> {
        b.get_envs()
            .map(|(k, v)| {
                (
                    k.to_string_lossy().into_owned(),
                    v.map(|v| v.to_string_lossy().into_owned()),
                )
            })
            .collect()
    }

    #[test]
    fn jeder_aufruf_fest() {
        let befehl = git_befehl(
            Ort::Repo {
                ordner: None,
                ohne_repo_variablen: false,
            },
            Ebenen::Fest,
            None,
            &[os("status")],
        );
        let args: Vec<String> = befehl
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            args,
            [
                "--no-replace-objects",
                "-c",
                "core.hooksPath=/dev/null",
                "-c",
                "core.fsmonitor=false",
                "-c",
                "protocol.ext.allow=never",
                "-c",
                "core.sshCommand=ssh",
                "-c",
                "core.gitProxy=",
                "status"
            ]
        );
        let fest = git_befehl(
            Ort::Repo {
                ordner: None,
                ohne_repo_variablen: false,
            },
            Ebenen::Fest,
            None,
            &[],
        );
        let v = variablen(&fest);
        let wert = |n: &str| v.get(n).cloned().flatten();
        assert_eq!(wert("GIT_CONFIG_NOSYSTEM").as_deref(), Some("1"));
        assert_eq!(wert("GIT_CONFIG_GLOBAL").as_deref(), Some("/dev/null"));
        assert_eq!(wert("GIT_PROXY_COMMAND").as_deref(), Some(""));
        assert_eq!(wert("GIT_TERMINAL_PROMPT").as_deref(), Some("0"));
        assert_eq!(wert("GIT_OPTIONAL_LOCKS").as_deref(), Some("0"));
        assert!(wert("GIT_ALLOW_PROTOCOL").is_some());
        assert!(wert("GIT_SSH_COMMAND").is_none());
        assert!(wert("GIT_CEILING_DIRECTORIES").is_none());
        assert_eq!(fest.get_current_dir(), None);
        // Reading the ssh command of the push: system and user stay, the rest is fixed as well.
        let push = variablen(&git_befehl(
            Ort::Repo {
                ordner: None,
                ohne_repo_variablen: false,
            },
            Ebenen::WieDerPush,
            None,
            &[],
        ));
        assert!(!push.contains_key("GIT_CONFIG_NOSYSTEM"));
        assert!(!push.contains_key("GIT_CONFIG_GLOBAL"));
        assert_eq!(
            push.get("GIT_PROXY_COMMAND").cloned().flatten().as_deref(),
            Some("")
        );
        // Outside every repository: in the folder, the search stops above it, and the ssh of the call.
        let ordner = Path::new("/ein/ordner");
        let aussen = git_befehl(
            Ort::Ausserhalb(ordner),
            Ebenen::Fest,
            Some("/usr/bin/ssh"),
            &[],
        );
        assert_eq!(aussen.get_current_dir(), Some(ordner));
        let a = variablen(&aussen);
        assert_eq!(
            a.get("GIT_CEILING_DIRECTORIES")
                .cloned()
                .flatten()
                .as_deref(),
            Some("/ein")
        );
        assert_eq!(
            a.get("GIT_SSH_COMMAND").cloned().flatten().as_deref(),
            Some("/usr/bin/ssh")
        );
        assert_eq!(
            a.get("GIT_CONFIG_NOSYSTEM").cloned().flatten().as_deref(),
            Some("1")
        );
    }

    #[test]
    fn ssh_programm_und_umgebung() {
        // A GIT_CONFIG variable: git may have read another core.sshCommand.
        assert_eq!(
            ssh_befehl(
                &u(&[("GIT_CONFIG_COUNT", "1"), ("PATH", "/usr/bin")]),
                None,
                4242
            ),
            None
        );
        assert_eq!(
            ssh_befehl(
                &u(&[("git_config_parameters", "x")]),
                Some("/usr/bin/ssh"),
                4242
            ),
            None
        );
        // A program outside the system folders.
        assert_eq!(
            ssh_befehl(
                &u(&[("GIT_SSH_COMMAND", "/tmp/ssh")]),
                Some("/usr/bin/ssh"),
                4242
            ),
            None
        );
        assert_eq!(ssh_befehl(&u(&[("GIT_SSH", "/tmp/ssh")]), None, 4242), None);
        assert_eq!(ssh_befehl(&u(&[]), Some("ssh -o A=b"), 4242), None);
        assert_eq!(ssh_befehl(&u(&[]), None, 4242), None);
        assert_eq!(
            ssh_befehl(&u(&[("PATH", "/gibt/es/nicht")]), None, 4242),
            None
        );
        assert_eq!(
            pruef_url("https://h.example/a.git", None),
            "https://h.example/a.git"
        );
        assert_eq!(
            pruef_url("ssh://git@h.example/a.git", None),
            "nicht-abbildbar://ssh://git@h.example/a.git"
        );
    }

    /// A stand-in for ssh in a folder of its own: it answers every call with one line `hostname <its arguments joined with
    /// _>`, and with rc 1 when its first argument is `--fehler`. The tests hand it to `ssh_hostname` and `pruef_url`
    /// directly; the trust check never sees it.
    ///
    /// A child shell writes the file. This process never holds a handle to write it, so no test that forks in parallel can
    /// inherit one; with such a handle open, Linux refuses to start the file (`ETXTBSY`, "Text file busy").
    #[cfg(unix)]
    fn ssh_ersatz() -> String {
        let ordner = std::env::temp_dir().join(format!("wb-exporttor-ssh-{}", std::process::id()));
        let _ = std::fs::create_dir(&ordner);
        let datei = ordner.join("ssh");
        if !datei.is_file() {
            let neu = ordner
                .join(format!("ssh-{:?}", std::thread::current().id()).replace(['(', ')'], ""));
            let geschrieben = Command::new("/bin/sh")
                .args([
                    "-c",
                    "printf '%s' \"$1\" > \"$2\" && chmod 755 \"$2\"",
                    "sh",
                    "#!/bin/sh\n[ \"$1\" = --fehler ] && exit 1\necho \"hostname $(echo \"$*\" | tr ' ' _)\"\n",
                ])
                .arg(&neu)
                .status()
                .expect("sh");
            assert!(geschrieben.success(), "stand-in");
            let _ = std::fs::rename(&neu, &datei);
        }
        datei.to_string_lossy().into_owned()
    }

    #[cfg(unix)]
    #[test]
    fn ssh_g_ueber_einen_ersatz() {
        let e = ssh_ersatz();
        let mit = |args: &[&str]| {
            std::iter::once(e.clone())
                .chain(args.iter().map(|a| (*a).to_owned()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            ssh_hostname(&mit(&[]), "a.example", Some("2222")).as_deref(),
            Some("-G_-p_2222_--_a.example")
        );
        assert_eq!(
            ssh_hostname(&mit(&["-v"]), "a.example", None).as_deref(),
            Some("-v_-G_--_a.example")
        );
        assert_eq!(ssh_hostname(&mit(&["--fehler"]), "a.example", None), None);
        assert_eq!(ssh_hostname(&[], "a.example", None), None);
        assert_eq!(
            pruef_url(
                "ssh://git@a.example.invalid:2222/team/produkt.git",
                Some(&mit(&[]))
            ),
            "ssh://-G_-p_2222_--_a.example.invalid/team/produkt.git"
        );
        assert_eq!(
            pruef_url(
                "git@a.example.invalid:team/produkt.git",
                Some(&mit(&["-v"]))
            ),
            "ssh://-v_-G_--_a.example.invalid/team/produkt.git"
        );
        assert_eq!(
            pruef_url("ssh://a.example.invalid/x", Some(&mit(&["--fehler"]))),
            "nicht-abbildbar://ssh://a.example.invalid/x"
        );
        assert_eq!(
            pruef_url("https://a.example.invalid/x", Some(&mit(&[]))),
            "https://a.example.invalid/x"
        );
        // The stand-in is no program of the system: the hook would never hand it over.
        assert_eq!(ssh_befehl(&u(&[("GIT_SSH", e.as_str())]), None, 4242), None);
    }

    #[test]
    fn ssh_des_systems() {
        if !Path::new("/usr/bin/ssh").is_file() {
            return;
        }
        let soll = Some(vec!["/usr/bin/ssh".to_owned()]);
        assert_eq!(
            ssh_befehl(&u(&[("PATH", "/gibt/es/nicht:/usr/bin")]), None, 4242),
            soll
        );
        assert_eq!(
            ssh_befehl(
                &u(&[("GIT_CONFIG_NOSYSTEM", "1"), ("PATH", "/usr/bin")]),
                None,
                4242
            ),
            soll
        );
        assert_eq!(
            ssh_befehl(
                &u(&[("GIT_CONFIG_NOSYSTEMX", "1"), ("PATH", "/usr/bin")]),
                None,
                4242
            ),
            None
        );
        assert_eq!(
            ssh_befehl(&u(&[("GIT_SSH", "/usr/bin/ssh")]), None, 4242),
            soll
        );
        assert_eq!(ssh_befehl(&u(&[]), Some("/usr/bin/ssh"), 4242), soll);
        assert_eq!(
            ssh_befehl(
                &u(&[("GIT_SSH_COMMAND", "/usr/bin/ssh")]),
                Some("/tmp/ssh"),
                4242
            ),
            soll
        );
        assert_eq!(ssh_befehl(&u(&[]), Some("/usr/bin/ssh -F /x"), 4242), None);
        // The owner of the program is never the account (inside a user namespace root shows as another id).
        let besitzer = rechte(Path::new("/usr/bin/ssh")).map_or(0, |(b, _)| b);
        assert!(!vertrautes_ssh(Path::new("/usr/bin/ssh"), besitzer));
        assert!(!vertrautes_ssh(Path::new("/gibt/es/nicht/ssh"), 4242));
        // Where ssh -G itself fails (in a user namespace the files of root under /etc/ssh show another owner, and ssh refuses
        // them), the hook maps nothing and the target counts as registered (fail closed).
        let g_geht = Command::new("/usr/bin/ssh")
            .args(["-G", "a.example"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        let url = "ssh://git@alias.example.invalid:2222/team/produkt.git";
        let befehl = ssh_befehl(
            &u(&[]),
            Some("/usr/bin/ssh -o HostName=git.example.invalid"),
            4242,
        );
        assert!(befehl.is_some());
        assert_eq!(
            pruef_url(url, befehl.as_deref()),
            if g_geht {
                "ssh://git.example.invalid/team/produkt.git".to_owned()
            } else {
                format!("nicht-abbildbar://{url}")
            }
        );
        assert_eq!(
            ssh_hostname(
                &[
                    "/usr/bin/ssh".to_owned(),
                    "-o".to_owned(),
                    "HostName=h.example".to_owned()
                ],
                "a.example",
                Some("22")
            )
            .as_deref(),
            g_geht.then_some("h.example")
        );
        assert_eq!(
            ssh_hostname(
                &[
                    "/usr/bin/ssh".to_owned(),
                    "-o".to_owned(),
                    "Unbekannt=1".to_owned()
                ],
                "a.example",
                None
            ),
            None
        );
    }

    #[test]
    fn grenze_und_kopf() {
        let null = "0".repeat(40);
        let h = "1".repeat(40);
        assert!(!remote_als_grenze(&null, true));
        assert!(!remote_als_grenze(&null, false));
        assert!(!remote_als_grenze(&h, false));
        assert!(remote_als_grenze(&h, true));
        assert_eq!(genau_einer(vec![]), None);
        assert_eq!(genau_einer(vec![json!(1)]), Some(json!(1)));
        assert_eq!(genau_einer(vec![json!(1), json!(2)]), None);
    }

    #[test]
    fn umgebung_fuer_git() {
        for n in [
            "GIT_CONFIG",
            "GIT_CONFIG_COUNT",
            "git_config_parameters",
            "Git_Config_Global",
        ] {
            assert!(entfernen(n, false), "{n}");
            assert!(entfernen(n, true), "{n}");
        }
        for n in [
            "GIT_DIR",
            "GIT_WORK_TREE",
            "GIT_COMMON_DIR",
            "GIT_INDEX_FILE",
            "GIT_OBJECT_DIRECTORY",
        ] {
            assert!(!entfernen(n, false), "{n}");
            assert!(entfernen(n, true), "{n}");
        }
        for n in ["GIT_SSH", "GIT_SSH_COMMAND", "GIT_PROXY_COMMAND"] {
            assert!(entfernen(n, false), "{n}");
            assert!(entfernen(n, true), "{n}");
        }
        for n in [
            "HOME",
            "PATH",
            "GIT_AUTHOR_NAME",
            "XGIT_CONFIG",
            "GIT_SSH_VARIANT",
        ] {
            assert!(!entfernen(n, false), "{n}");
            assert!(!entfernen(n, true), "{n}");
        }
    }

    #[test]
    fn git_scheitert_ohne_ergebnis() {
        assert!(git(None, &[os("--version")], false).is_some());
        let falsch = git(
            None,
            &[
                os("rev-parse"),
                os("--verify"),
                os("--quiet"),
                os("refs/heads/gibt-es-nicht-xyz"),
            ],
            false,
        );
        assert_eq!(falsch, None);
        assert!(!ist_commit(&"0".repeat(40)));
    }

    #[test]
    fn eine_zeile() {
        assert_eq!(zeile(b"abc\n").as_deref(), Some("abc"));
        assert_eq!(zeile(b"abc").as_deref(), Some("abc"));
        for t in [&b""[..], b"\n", b"a\nb\n", b"a\nb", b"\xff\n"] {
            assert_eq!(zeile(t), None, "{t:?}");
        }
    }

    #[test]
    fn antwort_von_ls_remote() {
        let (a, b, c) = ("a".repeat(40), "b".repeat(40), "c".repeat(64));
        let text = format!(
            "ref: refs/heads/main\tHEAD\n{a}\tHEAD\n{a}\trefs/heads/main\n{b}\trefs/tags/v1\n{c}\trefs/tags/v1^{{}}\n"
        );
        assert_eq!(hauptzweig_aus(&text).as_deref(), Some("main"));
        let hashes = remote_hashes(&text).expect("readable");
        assert_eq!(
            hashes.into_iter().collect::<Vec<_>>(),
            [a.clone(), b.clone(), c.clone()]
        );
        // Only HEAD, refs/heads/ and refs/tags/ bound the new commits; other namespaces (pull requests of forks, changes,
        // merge requests, notes) are ignored, not refused.
        let pull = "d".repeat(40);
        let neu = "e".repeat(40);
        let mr = "f".repeat(40);
        let notiz = "1".repeat(40);
        let zweig = "2".repeat(40);
        let fremd = format!(
            "{a}\tHEAD\n{pull}\trefs/pull/1/head\n{neu}\trefs/changes/01/1/1\n{mr}\trefs/merge-requests/3/head\n{notiz}\trefs/notes/commits\n{zweig}\trefs/heads/x\n"
        );
        let mut erwartet = vec![a.clone(), zweig.clone()];
        erwartet.sort();
        assert_eq!(
            remote_hashes(&fremd)
                .expect("readable")
                .into_iter()
                .collect::<Vec<_>>(),
            erwartet
        );
        // A peeled tag counts, and a name of another namespace with the form of a prefix does not.
        let getaggt = format!(
            "{b}\trefs/tags/v1\n{c}\trefs/tags/v1^{{}}\n{pull}\trefs/heads\n{neu}\trefs/tagsx/y\n"
        );
        assert_eq!(
            remote_hashes(&getaggt)
                .expect("readable")
                .into_iter()
                .collect::<Vec<_>>(),
            [b.clone(), c.clone()]
        );
        // An ignored line is still read: the form of its hash decides whether the answer is readable.
        assert_eq!(
            remote_hashes(&format!("{}\trefs/pull/1/head\n", "A".repeat(40))),
            None
        );
        // An empty remote names nothing; no symbolic HEAD names no main branch.
        assert_eq!(remote_hashes(""), Some(BTreeSet::new()));
        assert_eq!(hauptzweig_aus(&format!("{a}\tHEAD\n")), None);
        assert_eq!(hauptzweig_aus("ref: refs/tags/x\tHEAD\n"), None);
        // Another form makes the whole answer unreadable (fail closed).
        for falsch in [
            format!("{a}\trefs/heads/main\nunsinn\n"),
            format!("{a} refs/heads/main\n"),
            format!("{}\trefs/heads/main\n", "A".repeat(40)),
            format!("{}\trefs/heads/main\n", "a".repeat(39)),
            format!("{a}\t\n"),
        ] {
            assert_eq!(remote_hashes(&falsch), None, "{falsch}");
        }
    }

    #[test]
    fn nur_lokale_commits_grenzen() {
        let (a, b, c) = ("a".repeat(40), "b".repeat(40), "c".repeat(40));
        let hashes: BTreeSet<String> = [a.clone(), b.clone(), c.clone()].into();
        let text = format!("{a} commit\n{b} missing\n{c} tag\n");
        assert_eq!(check_commits(&text, &hashes), Some(vec![a.clone()]));
        assert_eq!(
            check_commits(&format!("{a} commit\n{b} commit\n{c} commit\n"), &hashes),
            Some(vec![a.clone(), b.clone(), c.clone()])
        );
        assert_eq!(
            check_commits(&format!("{b} missing\n{c} blob\n{a} tree\n"), &hashes),
            None
        );
        assert_eq!(
            check_commits(&format!("{a} missing\n{b} missing\n{c} missing\n"), &hashes),
            Some(vec![])
        );
        // One line too few or too many, a line without type, or another hash: no answer.
        for falsch in [
            format!("{a} commit\n{b} commit\n"),
            format!("{a} commit\n{b} commit\n{c} commit\n{c} commit\n"),
            format!("{a} commit\n{b}\n{c} commit\n"),
            format!("{a} commit\n{a} commit\n{c} commit\n"),
        ] {
            assert_eq!(check_commits(&falsch, &hashes), None, "{falsch}");
        }
        assert_eq!(lokale_commits(&BTreeSet::new()), Some(Vec::new()));
    }

    #[test]
    fn batch_ausgabe() {
        let a = "1".repeat(40);
        let b = "2".repeat(40);
        let gut = format!("{a} blob 3\nx\ny\n{b} blob 0\n\n");
        assert_eq!(
            batch_lesen(gut.as_bytes(), &[&a, &b]),
            Some(vec![b"x\ny".to_vec(), Vec::new()])
        );
        for schlecht in [
            format!("{a} blob 3\nx\ny"),
            format!("{a} blob 3\nx\nyz"),
            format!("{a} blob 4\nx\ny\n"),
            format!("{a} blob 2\nx\ny\n"),
            format!("{a} blob 3\nx\ny\nmehr"),
            format!("{b} blob 3\nx\ny\n"),
            format!("{a} tree 3\nx\ny\n"),
            format!("{a} blob x\nx\ny\n"),
            format!("{a} blob 3"),
        ] {
            assert_eq!(
                batch_lesen(schlecht.as_bytes(), &[&a]),
                None,
                "{schlecht:?}"
            );
        }
        assert_eq!(batch_lesen(b"", &[]), Some(Vec::new()));
    }

    #[test]
    fn groessen_aus_batch_check() {
        let a = "1".repeat(40);
        let b = "2".repeat(40);
        let gut = format!("{a} blob 3\n{b} blob 5\n");
        assert_eq!(check_lesen(gut.as_bytes(), &[&a, &b]), Some(8));
        assert_eq!(check_lesen(b"", &[]), Some(0));
        assert_eq!(
            check_lesen(format!("{a} blob 0\n").as_bytes(), &[&a]),
            Some(0)
        );
        let max = usize::MAX;
        assert_eq!(
            check_lesen(format!("{a} blob {max}\n").as_bytes(), &[&a]),
            Some(max)
        );
        for schlecht in [
            format!("{a} blob 3\n"),
            format!("{a} blob 3\n{b} blob 5\nmehr\n"),
            format!("{a} blob 3\n{b} blob 5\n\n"),
            format!("{a} blob 3\n{b} blob 5"),
            format!("{a} blob 3\n{a} blob 5\n"),
            format!("{a} blob 3\n{b} missing\n"),
            format!("{a} blob 3\n{b} tree 5\n"),
            format!("{a} blob 3\n{b} blob -5\n"),
            format!("{a} blob 3\n{b} blob x\n"),
            format!("{a} blob 3 \n{b} blob 5\n"),
            format!("{a} blob {max}\n{b} blob 1\n"),
            String::new(),
        ] {
            assert_eq!(
                check_lesen(schlecht.as_bytes(), &[&a, &b]),
                None,
                "{schlecht:?}"
            );
        }
        assert_eq!(check_lesen(b"\xff\n", &[&a]), None);
    }

    #[test]
    fn die_grenze_der_summe() {
        assert_eq!(groessen_pruefen(0, 0), Ok(()));
        assert_eq!(groessen_pruefen(4, 4), Ok(()));
        assert_eq!(groessen_pruefen(3, 4), Ok(()));
        assert_eq!(groessen_pruefen(5, 4), Err(Code::EingabeGross));
        assert_eq!(groessen_pruefen(1, 0), Err(Code::EingabeGross));
        assert_eq!(
            groessen_pruefen(usize::MAX, GRENZE),
            Err(Code::EingabeGross)
        );
        assert_eq!(groessen_pruefen(GRENZE, GRENZE), Ok(()));
        assert_eq!(
            groessen_pruefen(GRENZE + 1, GRENZE),
            Err(Code::EingabeGross)
        );
    }

    #[test]
    fn grosse_blobs_werden_vor_dem_lesen_abgelehnt() {
        let (ordner, g) = testrepo("groesse");
        let schreibe = |name: &str, n: usize| {
            std::fs::write(ordner.join(name), vec![b'a'; n]).expect("file");
            g(&["hash-object", "-w", name])
        };
        let klein = schreibe("klein", 2);
        let halb_1 = schreibe("halb1", GRENZE / 2);
        let halb_2 = schreibe("halb2", GRENZE / 2 + 1);
        let gross = schreibe("gross", GRENZE + 1);
        let eintrag = |pfad: &str, hash: &str, gitlink: bool| {
            (
                pfad.as_bytes().to_vec(),
                Aenderung {
                    art: "neu",
                    objekt: Some((hash.to_owned(), gitlink)),
                },
            )
        };
        let aus = |l: Vec<(Vec<u8>, Aenderung)>| als_json(Some(&ordner), l);
        // A small blob is read and named in the input.
        let ok = aus(vec![eintrag("klein", &klein, false)]).expect("small");
        assert_eq!(ok.len(), 1);
        assert_eq!(ok[0]["inhalt"], json!({"text": "aa"}));
        // One blob beyond the limit; two blobs that are small alone and beyond the limit together (the sum counts).
        assert_eq!(
            aus(vec![eintrag("gross", &gross, false)]),
            Err(Code::EingabeGross)
        );
        assert_eq!(
            aus(vec![
                eintrag("halb1", &halb_1, false),
                eintrag("halb2", &halb_2, false)
            ]),
            Err(Code::EingabeGross)
        );
        // A path that stands twice counts twice, like its content in the input.
        assert_eq!(
            aus(vec![
                eintrag("a", &halb_2, false),
                eintrag("b", &halb_2, false)
            ]),
            Err(Code::EingabeGross)
        );
        // A submodule has no blob; a blob that does not exist cannot be measured (fail closed).
        let sub = aus(vec![eintrag("sub", &"3".repeat(40), true)]).expect("gitlink");
        assert_eq!(sub[0]["inhalt"], json!({"text": "3".repeat(40)}));
        assert_eq!(
            aus(vec![eintrag("x", &"0".repeat(40), false)]),
            Err(Code::Eingabe)
        );
        let _ = std::fs::remove_dir_all(&ordner);
    }

    struct Kaputt;
    impl Read for Kaputt {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("kaputt"))
        }
    }

    #[test]
    fn stdin_begrenzt() {
        assert_eq!(begrenzt_lesen(&mut &b"abcd"[..], 4), Some(b"abcd".to_vec()));
        assert_eq!(begrenzt_lesen(&mut &b"abc"[..], 4), Some(b"abc".to_vec()));
        assert_eq!(begrenzt_lesen(&mut &b"abcde"[..], 4), None);
        assert_eq!(begrenzt_lesen(&mut &b"abcdef"[..], 4), None);
        assert_eq!(begrenzt_lesen(&mut Kaputt, 4), None);
    }

    #[test]
    fn eingabe_an_der_grenze() {
        let w = json!("ab");
        assert_eq!(eingabe_bytes(&w, 4), Ok(b"\"ab\"".to_vec()));
        assert_eq!(eingabe_bytes(&w, 5), Ok(b"\"ab\"".to_vec()));
        assert_eq!(eingabe_bytes(&w, 3), Err(Code::EingabeGross));
        assert_eq!(eingabe_bytes(&w, 2), Err(Code::EingabeGross));
    }

    fn ent(ergebnis: Ergebnis, freigabe: Option<&str>) -> Entscheid {
        Entscheid {
            ergebnis,
            code: (ergebnis == Ergebnis::Abgelehnt).then_some(Code::Agentendatei),
            funde: Vec::new(),
            anzahl: 0,
            weitere: 0,
            ausgeschlossen: None,
            uebernommen: None,
            freigabe: freigabe.map(str::to_owned),
        }
    }

    #[test]
    fn antwort_ueber_alle_zeilen() {
        let erlaubt = ent(Ergebnis::Erlaubt, None);
        let frei = ent(Ergebnis::Erlaubt, Some("fg-1"));
        let nein = ent(Ergebnis::Abgelehnt, None);
        let aus = ent(Ergebnis::NichtEingetragen, None);
        let w = |v: Vec<Result<Entscheid, Code>>| antwort_waehlen(v.into_iter());
        assert_eq!(w(vec![]), Ok(None));
        assert_eq!(
            w(vec![Ok(erlaubt.clone()), Ok(nein.clone()), Ok(aus.clone())]),
            Ok(Some(nein.clone()))
        );
        assert_eq!(
            w(vec![Ok(nein.clone()), Err(Code::Eingabe)]),
            Ok(Some(nein.clone()))
        );
        assert_eq!(
            w(vec![Ok(erlaubt.clone()), Err(Code::Eingabe), Ok(nein)]),
            Err(Code::Eingabe)
        );
        assert_eq!(
            w(vec![Ok(erlaubt.clone()), Ok(aus.clone())]),
            Ok(Some(aus.clone()))
        );
        assert_eq!(
            w(vec![Ok(aus.clone()), Ok(frei.clone()), Ok(erlaubt.clone())]),
            Ok(Some(frei.clone()))
        );
        assert_eq!(w(vec![Ok(frei.clone()), Ok(erlaubt)]), Ok(Some(frei)));
    }

    #[cfg(unix)]
    #[test]
    fn pfade_unter_dem_baum() {
        let wurzel =
            std::env::temp_dir().join(format!("wb-exporttor-unter-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&wurzel);
        std::fs::create_dir_all(wurzel.join("baum")).expect("tree");
        let wurzel = std::fs::canonicalize(&wurzel).expect("root");
        let baum = wurzel.join("baum");
        std::os::unix::fs::symlink(&baum, wurzel.join("link")).expect("link");
        std::fs::write(baum.join("da"), b"x").expect("file");
        assert!(unter(&wurzel.join("link/da"), &baum));
        assert!(unter(&wurzel.join("link/neu"), &baum));
        assert_eq!(aufgeloest(&wurzel.join("link/neu")), baum.join("neu"));
        assert_eq!(aufgeloest(&wurzel.join("link/da")), baum.join("da"));
        assert_eq!(
            aufgeloest(&wurzel.join("fehlt/neu")),
            wurzel.join("fehlt/neu")
        );
        assert!(!unter(&wurzel.join("anderswo"), &baum));
        assert!(unter(&wurzel.join("baum/x"), &baum));
        assert!(unter(Path::new("/a/../b"), Path::new("/c")));
        assert!(!unter(Path::new("/a/b"), Path::new("/c")));
        // A missing optional file is none; one below a file is an error.
        assert_eq!(wahlweise_lesen(Some(&wurzel.join("fehlt"))), Ok(None));
        assert_eq!(
            wahlweise_lesen(Some(&baum.join("da/x"))),
            Err(Code::Eingabe)
        );
        assert_eq!(
            wahlweise_lesen(Some(&baum.join("da"))),
            Ok(Some(b"x".to_vec()))
        );
        assert_eq!(wahlweise_lesen(None), Ok(None));
        let _ = std::fs::remove_dir_all(&wurzel);
    }

    #[test]
    fn konto_nur_dezimal() {
        assert_eq!(konto_lesen("0"), Some(0));
        assert_eq!(konto_lesen("501"), Some(501));
        assert_eq!(konto_lesen("4294967295"), Some(u32::MAX));
        for t in ["", "05", "+5", "-5", "5a", " 5", "4294967296", "x"] {
            assert_eq!(konto_lesen(t), None, "{t}");
        }
    }

    #[test]
    fn schreibbar_nach_besitzer_und_modus() {
        assert!(!schreibbar(0, 0o755, 501, false));
        assert!(schreibbar(501, 0o555, 501, false));
        assert!(schreibbar(0, 0o775, 501, false));
        assert!(schreibbar(0, 0o757, 501, false));
        assert!(schreibbar(0, 0o1777, 501, false));
        assert!(!schreibbar(0, 0o1777, 501, true));
        assert!(schreibbar(0, 0o777, 501, true));
        assert!(schreibbar(501, 0o1755, 501, true));
        assert!(!schreibbar(0, 0o1755, 501, true));
    }

    #[test]
    fn hook_datei_form() {
        let gut = br#"{"fassung":1,"konto":"501","optionen":"/a/o.json","pflichten":"/a/p.json"}"#;
        let d = HookDatei::aus_bytes(gut).expect("valid");
        assert_eq!(d.konto, 501);
        assert_eq!(d.optionen, PathBuf::from("/a/o.json"));
        assert_eq!(d.pflichten, PathBuf::from("/a/p.json"));
        assert_eq!((d.sitzung, d.freigabe, d.verbraucht), (None, None, None));
        assert_eq!(d.entwurf, None);
        let voll = br#"{"fassung":1,"konto":"7","optionen":"/o","pflichten":"/p","sitzung":"/s","freigabe":null,"verbraucht":"/v","entwurf":"/z/s-1.json"}"#;
        let d = HookDatei::aus_bytes(voll).expect("valid");
        assert_eq!(d.sitzung, Some(PathBuf::from("/s")));
        assert_eq!(d.freigabe, None);
        assert_eq!(d.verbraucht, Some(PathBuf::from("/v")));
        assert_eq!(d.entwurf, Some(PathBuf::from("/z/s-1.json")));
        assert_eq!(d.pfade().count(), 5);
        for schlecht in [
            &br#"{"fassung":2,"konto":"501","optionen":"/o","pflichten":"/p"}"#[..],
            br#"{"fassung":1,"konto":"x","optionen":"/o","pflichten":"/p"}"#,
            br#"{"fassung":1,"konto":501,"optionen":"/o","pflichten":"/p"}"#,
            br#"{"fassung":1,"konto":"501","optionen":"o","pflichten":"/p"}"#,
            br#"{"fassung":1,"konto":"501","optionen":"/o","pflichten":"p"}"#,
            br#"{"fassung":1,"konto":"501","optionen":"/o","pflichten":"/p","sitzung":"s"}"#,
            br#"{"fassung":1,"konto":"501","optionen":"/o","pflichten":"/p","freigabe":"f"}"#,
            br#"{"fassung":1,"konto":"501","optionen":"/o","pflichten":"/p","verbraucht":1}"#,
            br#"{"fassung":1,"konto":"501","optionen":"/o","pflichten":"/p","entwurf":"z.json"}"#,
            br#"{"fassung":1,"konto":"501","optionen":"/o"}"#,
            br#"{"fassung":1,"konto":"501","optionen":"/o","pflichten":"/p","x":1}"#,
            br#"{"fassung":1,"konto":"501","optionen":"/o","optionen":"/o","pflichten":"/p"}"#,
            b"[]",
        ] {
            assert_eq!(
                HookDatei::aus_bytes(schlecht),
                None,
                "{}",
                String::from_utf8_lossy(schlecht)
            );
        }
    }

    fn entscheid(ergebnis: Ergebnis, code: Option<Code>) -> Entscheid {
        Entscheid {
            ergebnis,
            code,
            funde: Vec::new(),
            anzahl: 0,
            weitere: 0,
            ausgeschlossen: None,
            uebernommen: None,
            freigabe: None,
        }
    }

    /// Stage 17 of the hook: an open working folder refuses what would pass and what a later stage refuses; an earlier stage
    /// keeps its refusal.
    #[test]
    fn nachstufe_17_vor_der_marke_und_stufe_18() {
        let offen = Some(Code::EntwurfOffen);
        for (e, soll) in [
            (entscheid(Ergebnis::Erlaubt, None), offen),
            (entscheid(Ergebnis::NichtEingetragen, None), offen),
            (entscheid(Ergebnis::Abgelehnt, Some(Code::Entwurf)), offen),
            (
                entscheid(Ergebnis::Abgelehnt, Some(Code::Identitaet)),
                offen,
            ),
            (entscheid(Ergebnis::Abgelehnt, Some(Code::Trailer)), offen),
            (
                entscheid(Ergebnis::Abgelehnt, Some(Code::Geheimnis)),
                Some(Code::Geheimnis),
            ),
            (
                entscheid(Ergebnis::Abgelehnt, Some(Code::ZielNichtEingetragen)),
                Some(Code::ZielNichtEingetragen),
            ),
        ] {
            let vorher = e.code;
            assert_eq!(nachstufe_17(e.clone(), false), e, "closed: unchanged");
            let n = nachstufe_17(e, true);
            assert_eq!(n.code, soll, "{vorher:?}");
            if soll == offen {
                assert_eq!(n, entscheid(Ergebnis::Abgelehnt, offen));
            }
        }
    }

    #[test]
    fn entwurf_sperrt_nur_mit_markierung_und_sperre() {
        let pf = |m: bool, s: bool| {
            Some(
                format!(
                    r#"{{"entwurf_sperrt":{s},"entwurfsmarkierung":{m},"fassung":1,"ki_kennzeichnung":{{}}}}"#
                )
                .into_bytes(),
            )
        };
        assert!(entwurf_sperrt(pf(true, true)));
        assert!(!entwurf_sperrt(pf(true, false)));
        assert!(!entwurf_sperrt(pf(false, true)));
        assert!(!entwurf_sperrt(pf(false, false)));
        assert!(entwurf_sperrt(None), "not readable: on");
        assert!(entwurf_sperrt(Some(b"{}".to_vec())), "not valid: on");
    }

    /// The state file of the draft (contract 10.3): only `ENOENT` in a folder that is not of the agent, with exactly the mode
    /// 0711, is no state; every other answer refuses.
    #[cfg(unix)]
    #[test]
    fn entwurf_offen_nur_ohne_datei_im_richtigen_ordner() {
        use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
        let o = std::env::temp_dir().join(format!("et-entwurf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&o);
        let z = o.join("zustand");
        std::fs::create_dir_all(&z).expect("folder");
        let modus = |p: &Path, m: u32| {
            std::fs::set_permissions(p, std::fs::Permissions::from_mode(m)).expect("mode");
        };
        modus(&z, 0o711);
        let ich = std::fs::metadata(&z).expect("meta").uid();
        let anderes = ich.wrapping_add(1);
        let datei = z.join("s-1.json");
        assert!(!entwurf_offen(&datei, anderes), "no file: no state");
        assert!(entwurf_offen(&datei, ich), "a folder of the agent");
        std::fs::write(&datei, "{}").expect("write");
        assert!(entwurf_offen(&datei, anderes), "a file");
        std::fs::remove_file(&datei).expect("remove");
        std::fs::create_dir(&datei).expect("folder");
        assert!(entwurf_offen(&datei, anderes), "any other kind");
        std::fs::remove_dir(&datei).expect("remove");
        std::os::unix::fs::symlink(o.join("fehlt"), &datei).expect("link");
        assert!(
            entwurf_offen(&datei, anderes),
            "a dangling link is no ENOENT"
        );
        std::fs::remove_file(&datei).expect("remove");
        for m in [0o700, 0o755, 0o751, 0o713, 0o1711] {
            modus(&z, m);
            assert!(entwurf_offen(&datei, anderes), "{m:o}");
        }
        modus(&z, 0o711);
        std::os::unix::fs::symlink(&z, o.join("link")).expect("link");
        assert!(
            entwurf_offen(&o.join("link/s-1.json"), anderes),
            "the folder is no link"
        );
        std::fs::write(o.join("datei"), "").expect("write");
        assert!(
            entwurf_offen(&o.join("datei/s-1.json"), anderes),
            "the folder is no file"
        );
        assert!(entwurf_offen(Path::new("/"), anderes), "no folder above");
        let _ = std::fs::remove_dir_all(&o);
    }

    #[test]
    fn sitzung_form() {
        assert_eq!(
            sitzung_lesen(br#"{"projekt":"p1","kunde":null}"#),
            Some(("p1".to_owned(), None))
        );
        assert_eq!(
            sitzung_lesen(br#"{"projekt":"p1","kunde":"k-1"}"#),
            Some(("p1".to_owned(), Some("k-1".to_owned())))
        );
        for t in [
            &br#"{"projekt":null,"kunde":null}"#[..],
            br#"{"projekt":"P1","kunde":null}"#,
            br#"{"projekt":"p1","kunde":"K"}"#,
            br#"{"projekt":"p1","kunde":1}"#,
            br#"{"projekt":"p1"}"#,
        ] {
            assert_eq!(sitzung_lesen(t), None);
        }
    }

    #[test]
    fn ref_zeilen_form() {
        let a = "a".repeat(40);
        let n = "0".repeat(40);
        let z = ref_zeilen(&format!("refs/heads/x {a} refs/heads/y {n}\n\n")).expect("valid");
        assert_eq!(
            z,
            vec![RefZeile {
                lokal: a.clone(),
                remote_ref: "refs/heads/y".to_owned(),
                remote: n.clone()
            }]
        );
        assert_eq!(ref_zeilen(""), Some(Vec::new()));
        let b = "b".repeat(64);
        for t in [
            format!("x {a} refs/heads/y"),
            format!("x {a} refs/heads/y {n} z"),
            format!("x {a} refs/heads/y {b}"),
            format!("x {} refs/heads/y {n}", "A".repeat(40)),
            format!("x {} refs/heads/y {n}", "g".repeat(40)),
            format!("x {} refs/heads/y {}", "a".repeat(39), "0".repeat(39)),
            format!("x {a}  {n}"),
        ] {
            assert_eq!(ref_zeilen(&t), None, "{t}");
        }
        assert!(hash_form(&b));
        assert!(null_hash(&n));
        assert!(!null_hash(&a));
    }

    #[test]
    fn unter_dem_baum() {
        let baum = Path::new("/nirgends/baum");
        assert!(unter(Path::new("/nirgends/baum/x.json"), baum));
        assert!(unter(Path::new("/nirgends/baum"), baum));
        assert!(unter(Path::new("/a/../nirgends/baum/x"), baum));
        assert!(!unter(Path::new("/nirgends/baumx/y"), baum));
        assert!(!unter(Path::new("/nirgends/anders/y"), baum));
    }

    #[test]
    fn commits_aus_dem_log() {
        let h1 = "1".repeat(40);
        let h2 = "2".repeat(40);
        let aus = format!("{h1}\0A\0a@x\0C\0c@x\0Z1\n\nB\n\0\n{h2}\0D\0d@x\0E\0e@x\0Z2\n\0\n");
        let c = commits_lesen(aus.as_bytes()).expect("valid");
        assert_eq!(c.len(), 2);
        assert_eq!(c[0]["hash"], h1.as_str());
        assert_eq!(c[0]["nachricht"], "Z1\n\nB\n");
        assert_eq!(c[0]["autor"], json!({"name": "A", "mail": "a@x"}));
        assert_eq!(c[0]["committer"], json!({"name": "C", "mail": "c@x"}));
        assert_eq!(c[1]["hash"], h2.as_str());
        assert_eq!(commits_lesen(b""), Some(Vec::new()));
        assert_eq!(commits_lesen(b"\n"), Some(Vec::new()));
        assert_eq!(
            commits_lesen(format!("{h1}\0A\0a\0C\0c\0\n").as_bytes()),
            None
        );
        assert_eq!(commits_lesen(b"xyz\0A\0a\0C\0c\0M\0\n"), None);
        assert_eq!(
            commits_lesen(format!("{h1}\0A\0a\0C\0c\0M\0x").as_bytes()),
            None
        );
        assert_eq!(commits_lesen(&[0xff, 0]), None);
    }

    #[test]
    fn diff_und_baum() {
        let h = "e".repeat(40);
        let n = "0".repeat(40);
        let aus = format!(
            ":000000 100644 {n} {h} A\0neu.txt\0:100644 000000 {h} {n} D\0weg.txt\0:100644 100644 {h} {h} M\0alt.txt\0:000000 160000 {n} {h} A\0sub\0"
        );
        let mut m = BTreeMap::new();
        diff_lesen(aus.as_bytes(), &mut m).expect("valid");
        assert_eq!(
            m[&b"neu.txt".to_vec()],
            Aenderung {
                art: "neu",
                objekt: Some((h.clone(), false))
            }
        );
        assert_eq!(
            m[&b"weg.txt".to_vec()],
            Aenderung {
                art: "geloescht",
                objekt: None
            }
        );
        assert_eq!(
            m[&b"alt.txt".to_vec()],
            Aenderung {
                art: "geaendert",
                objekt: Some((h.clone(), false))
            }
        );
        assert_eq!(
            m[&b"sub".to_vec()],
            Aenderung {
                art: "neu",
                objekt: Some((h.clone(), true))
            }
        );
        // A second border does not overwrite what the first one found.
        diff_lesen(
            format!(":100644 100644 {h} {h} M\0neu.txt\0").as_bytes(),
            &mut m,
        )
        .expect("valid");
        assert_eq!(m[&b"neu.txt".to_vec()].art, "neu");
        assert_eq!(diff_lesen(b"x\0p\0", &mut m), None);
        assert_eq!(diff_lesen(b":1 2 3 4\0p\0", &mut m), None);
        assert_eq!(
            diff_lesen(format!(":0 1 {n} {h} A").as_bytes(), &mut BTreeMap::new()),
            None
        );
        let mut b = BTreeMap::new();
        baum_lesen(
            format!("100644 blob {h}\ta/b.txt\0160000 commit {h}\tmod\0").as_bytes(),
            &mut b,
        )
        .expect("valid");
        assert_eq!(
            b[&b"a/b.txt".to_vec()],
            Aenderung {
                art: "neu",
                objekt: Some((h.clone(), false))
            }
        );
        assert_eq!(
            b[&b"mod".to_vec()],
            Aenderung {
                art: "neu",
                objekt: Some((h.clone(), true))
            }
        );
        assert_eq!(baum_lesen(b"100644 blob x", &mut b), None);
        assert_eq!(baum_lesen(b"100644 blob\tx\0", &mut b), None);
        assert_eq!(hex(&[0, 0xab, 0x10]), "00ab10");
    }
}
