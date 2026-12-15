//! Step 6g of "Lauf starten" (contract 1, section "Git-Ordner eines verknüpften Worktrees"), only with the key `ausfuhrtor`
//! of the own configuration. A working folder in a repository then starts only as a linked worktree of a bare common git
//! folder. "Lauf starten" lays out the folders that the enclosure binds read-only, writes the fixed bytes of the
//! configuration of the worktree, sets the keys of the session in the common configuration and lets `einrichtung-pruefen`
//! of the export gate check the worktree of the agent and every worktree of the human. Every git call of this step runs
//! with a cleared environment, the values of [`UMGEBUNG`] and the settings of [`FESTE_WERTE`]; `einrichtung-pruefen` runs
//! in the trampoline with the same environment ([`EINRICHTUNG`]). Without the key, and without a `.git` from the working
//! folder up to `/`, nothing changes.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use rustix::fs::{Mode, OFlags};

use crate::fehler::Fehler;
use crate::konfig_form::Ausfuhrtor;

/// The program git of every call of this step: a fixed path, never `git` from `PATH`.
pub const GIT: &str = "/usr/bin/git";

/// The whole environment of every git call of this step and of `einrichtung-pruefen` (contract 1, point 6): a fixed `PATH`,
/// the C locale and the fixed values of the environment of the hook of the export gate (contract `export-tor`, 13.3). Nothing
/// of the own environment goes through.
pub const UMGEBUNG: [(&str, &str); 8] = [
    ("PATH", "/usr/bin:/bin"),
    ("LC_ALL", "C"),
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_CONFIG_GLOBAL", "/dev/null"),
    ("GIT_ALLOW_PROTOCOL", "https:ssh"),
    ("GIT_PROXY_COMMAND", ""),
    ("GIT_TERMINAL_PROMPT", "0"),
    ("GIT_OPTIONAL_LOCKS", "0"),
];

/// The settings on the command line of every git call of this step, after `--no-replace-objects`: those of the hook of the
/// export gate (contract `export-tor`, 13.3). No hook and no fsmonitor of the repository runs.
pub const FESTE_WERTE: [&str; 5] = [
    "core.hooksPath=/dev/null",
    "core.fsmonitor=false",
    "protocol.ext.allow=never",
    "core.sshCommand=ssh",
    "core.gitProxy=",
];

/// The variables that end the start with `lauf.git_umgebung`: they name another repository, work tree, index or object
/// folder. Every name that begins with [`GIT_CONFIG`] counts as well.
pub const GIT_VARIABLEN: [&str; 5] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_COMMON_DIR",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
];

/// The prefix of the variables of the configuration (`GIT_CONFIG`, `GIT_CONFIG_COUNT`, `GIT_CONFIG_KEY_<n>`,
/// `GIT_CONFIG_GLOBAL`, `GIT_CONFIG_NOSYSTEM` and every other).
pub const GIT_CONFIG: &str = "GIT_CONFIG";

/// The first argument of the trampoline in the role of `einrichtung-pruefen`: `werkbank-lauf-kind --einrichtung
/// <hookordner> <repo> <konto>` ([`einrichtung`]).
pub const EINRICHTUNG: &str = "--einrichtung";

/// The key of `<git>/config` that records the branch of the admin folder `<name>` at its first set-up:
/// `werkbank.<name>.zweig` (contract 1, point 6). The enclosure binds the file read-only; only this branch gets the tracking
/// of the session.
#[must_use]
pub fn zweig_schluessel(name: &str) -> String {
    format!("werkbank.{name}.zweig")
}

/// The folders of the common git folder that the enclosure binds read-only and that "Lauf starten" lays out empty when they
/// are missing (contract 1, point 5).
pub const ORDNER: [&str; 3] = ["hooks", "info", "modules"];

/// The fixed bytes of `<git>/worktrees/<name>/config.worktree` (contract 1, point 6) for the hook folder `h`.
#[must_use]
pub fn sitzungs_konfig(h: &str) -> String {
    format!(
        "[core]\n\thooksPath = {h}\n[gc]\n\treflogExpire = never\n\treflogExpireUnreachable = never\n[repack]\n\
         \tupdateServerInfo = false\n"
    )
}

/// Whether a name of [`GIT_VARIABLEN`] or one that begins with [`GIT_CONFIG`] is among `namen`.
#[must_use]
pub fn umgebung_gesetzt(namen: &[OsString]) -> bool {
    namen.iter().any(|n| {
        let n = n.as_bytes();
        n.starts_with(GIT_CONFIG.as_bytes()) || GIT_VARIABLEN.iter().any(|v| n == v.as_bytes())
    })
}

/// A git call of this step: [`GIT`] with a cleared environment, [`UMGEBUNG`], the folder `/` and [`FESTE_WERTE`] in front of
/// `args`. Standard input is closed, standard error discarded.
#[must_use]
pub fn git_befehl(args: &[&OsStr]) -> Command {
    let mut c = Command::new(GIT);
    c.env_clear()
        .envs(UMGEBUNG)
        .current_dir("/")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .arg("--no-replace-objects");
    for w in FESTE_WERTE {
        c.arg("-c").arg(w);
    }
    c.args(args);
    c
}

/// Runs [`git_befehl`]: the exit code and standard output, `None` when git does not start or ends by a signal.
fn git(args: &[&OsStr]) -> Option<(i32, Vec<u8>)> {
    let aus = git_befehl(args).output().ok()?;
    Some((aus.status.code()?, aus.stdout))
}

fn os(s: &str) -> &OsStr {
    OsStr::new(s)
}

/// `--<name>=<pfad>` as one argument.
fn option(name: &str, pfad: &Path) -> OsString {
    let mut o = OsString::from(format!("--{name}="));
    o.push(pfad);
    o
}

/// The value of `schluessel` in the file `datei` alone (`git config --file`, never an included file): `Ok(None)` when it is
/// missing, `Err` when git cannot read the file or the value.
fn wert(datei: &Path, art: Option<&str>, schluessel: &str) -> Result<Option<String>, ()> {
    let f = option("file", datei);
    let mut args: Vec<&OsStr> = vec![os("config"), f.as_os_str()];
    if let Some(a) = art {
        args.push(os(a));
    }
    args.extend([os("--get"), os(schluessel)]);
    match git(&args) {
        Some((0, aus)) => String::from_utf8(aus)
            .map(|t| Some(t.strip_suffix('\n').unwrap_or(&t).to_owned()))
            .map_err(|_| ()),
        Some((1, _)) => Ok(None),
        _ => Err(()),
    }
}

/// The step: the git folder for the description and the hint line, `Ok(None)` without the key or without a repository.
///
/// # Errors
/// `lauf.git_umgebung`, `lauf.git_nicht_nackt`, `lauf.hookpfad_fehlt`, `lauf.git_zweig_fremd`,
/// `lauf.mensch_hookpfad_fehlt` (each 69).
pub fn einrichten(
    tor: Option<&Ausfuhrtor>,
    namen: &[OsString],
    arbeitsordner: &Path,
    kind: &Path,
) -> Result<Option<Einrichtung>, Fehler> {
    let Some(tor) = tor else {
        return Ok(None);
    };
    let Some(lage) = agent_einrichten(tor, namen, arbeitsordner, kind)? else {
        return Ok(None);
    };
    menschen_pruefen(&lage, arbeitsordner, kind)?;
    Ok(Some(Einrichtung {
        ordner: einschluss::GitOrdner {
            ordner: lage.git,
            name: lage.name,
        },
        hinweis: lage.hinweis,
    }))
}

/// What the step gives the start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Einrichtung {
    /// The git folder for the description.
    pub ordner: einschluss::GitOrdner,
    /// At most one hint line for standard error before the hand-over: `HEAD` names another branch than the first set-up, so
    /// no tracking was set. The start goes on as without it.
    pub hinweis: Option<String>,
}

/// What the part of the agent found and set up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Eingerichtet {
    /// The common git folder `<git>`.
    pub git: PathBuf,
    /// The name of the admin folder `<git>/worktrees/<name>`.
    pub name: String,
    /// The hook folder of the key.
    pub hookordner: PathBuf,
    /// The account of `einrichtung-pruefen`.
    pub konto: u32,
    /// The hint line of [`Einrichtung::hinweis`].
    pub hinweis: Option<String>,
}

/// Everything of the step except the worktrees of the human ([`menschen_pruefen`]): the environment, the key, the search
/// for `.git`, the rule of the bare folder, the folders, the branch, the fixed bytes, the keys of the session and
/// `einrichtung-pruefen` for the working folder. `Ok(None)` when no `.git` lies in the working folder or above it.
///
/// # Errors
/// As [`einrichten`], without `lauf.mensch_hookpfad_fehlt`.
pub fn agent_einrichten(
    tor: &Ausfuhrtor,
    namen: &[OsString],
    arbeitsordner: &Path,
    kind: &Path,
) -> Result<Option<Eingerichtet>, Fehler> {
    if umgebung_gesetzt(namen) {
        return Err(Fehler::GitUmgebung);
    }
    let konto = tor
        .konto
        .unwrap_or_else(|| rustix::process::getuid().as_raw());
    let hookordner = hookordner_pruefen(&tor.hookordner, konto)?;
    let Some(fund) = suchen(arbeitsordner) else {
        return Ok(None);
    };
    let punkt_git = match fund {
        Fund::Hier(m) if m.is_dir() => return Err(Fehler::GitNichtNackt(hookordner)),
        Fund::Hier(m) if m.is_file() => arbeitsordner.join(".git"),
        Fund::Hier(_) | Fund::Oben => return Err(Fehler::HookpfadFehlt),
    };
    let (git, name) = verwaltung_lesen(&punkt_git).ok_or(Fehler::HookpfadFehlt)?;
    let verwaltung = git.join("worktrees").join(&name);
    if !nackt(&git) {
        return Err(Fehler::GitNichtNackt(hookordner));
    }
    for datei in [git.join("config"), git.join("config.worktree")] {
        if bindet_ein(&datei)? {
            return Err(Fehler::HookpfadFehlt);
        }
    }
    for o in ORDNER {
        ordner_anlegen(&git.join(o))?;
    }
    let zweig = zweig_lesen(&verwaltung);
    let (verfolgen, hinweis) = zweig_binden(&git, &name, zweig.as_deref(), arbeitsordner)?;
    fest_schreiben(
        &verwaltung.join("config.worktree"),
        sitzungs_konfig(&tor.hookordner).as_bytes(),
    )?;
    sitzung_setzen(&git.join("config"), verfolgen.as_deref())?;
    if !einrichtung_pruefen(kind, &hookordner, arbeitsordner, konto) {
        return Err(Fehler::HookpfadFehlt);
    }
    Ok(Some(Eingerichtet {
        git,
        name,
        hookordner,
        konto,
        hinweis,
    }))
}

/// The keys of the session in `<git>/config` (contract 1, point 6) and, for `verfolgen`, the tracking of that branch. The
/// tracking is the only use of the branch.
///
/// # Errors
/// `lauf.hookpfad_fehlt` when git cannot set a key.
pub fn sitzung_setzen(gemeinsam: &Path, verfolgen: Option<&str>) -> Result<(), Fehler> {
    for (k, w) in [
        ("extensions.worktreeConfig", "true"),
        ("branch.autoSetupMerge", "false"),
        ("push.default", "current"),
        ("push.autoSetupRemote", "false"),
    ] {
        setzen(gemeinsam, k, w)?;
    }
    if let Some(z) = verfolgen {
        setzen(gemeinsam, &format!("branch.{z}.remote"), "origin")?;
        setzen(
            gemeinsam,
            &format!("branch.{z}.merge"),
            &format!("refs/heads/{z}"),
        )?;
    }
    Ok(())
}

/// The branch whose tracking the keys of the session carry, and the hint line (contract 1, point 6; decision of the
/// orchestrator, 14.12.2026). `zweig` is the branch that `HEAD` of the admin folder names, `None` for a detached `HEAD` or
/// another form. A branch that another worktree has checked out ends the start. The first set-up of the admin folder `name`
/// records the branch in `<git>/config` ([`zweig_schluessel`]), which the agent cannot write; a later `HEAD` on another
/// branch, or on none, starts without any tracking and with the hint line, so the tracking of another branch never changes.
fn zweig_binden(
    git: &Path,
    name: &str,
    zweig: Option<&str>,
    arbeitsordner: &Path,
) -> Result<(Option<String>, Option<String>), Fehler> {
    if let Some(z) = zweig
        && let Some(worktree) = ausgecheckt(git, z, arbeitsordner)?
    {
        return Err(Fehler::GitZweigFremd {
            zweig: z.to_owned(),
            worktree,
        });
    }
    let gemeinsam = git.join("config");
    let schluessel = zweig_schluessel(name);
    match (wert(&gemeinsam, None, &schluessel), zweig) {
        (Err(()), _) | (Ok(None), None) => Err(Fehler::HookpfadFehlt),
        (Ok(None), Some(z)) => {
            setzen(&gemeinsam, &schluessel, z)?;
            Ok((Some(z.to_owned()), None))
        }
        (Ok(Some(angelegt)), Some(z)) if angelegt == z => Ok((Some(angelegt), None)),
        (Ok(Some(angelegt)), z) => Ok((
            None,
            Some(format!(
                "lauf.git_zweig: {}, HEAD: {}, keine Verfolgung gesetzt",
                zeile(&angelegt),
                z.map_or_else(|| "-".to_owned(), zeile)
            )),
        )),
    }
}

/// A text for one line on standard error: every control character as `?`.
fn zeile(t: &str) -> String {
    t.chars()
        .map(|c| if c.is_control() { '?' } else { c })
        .collect()
}

/// The worktree other than the working folder that has `zweig` checked out (`git worktree list`, read outside the
/// enclosure: the `HEAD` of another worktree lies in the read-only `<git>/worktrees`), also an old one whose folder is gone.
fn ausgecheckt(git: &Path, zweig: &str, arbeitsordner: &Path) -> Result<Option<PathBuf>, Fehler> {
    let eigen = fs::canonicalize(arbeitsordner).map_err(|_| Fehler::HookpfadFehlt)?;
    let voll = format!("refs/heads/{zweig}");
    Ok(worktrees(git)
        .ok_or(Fehler::HookpfadFehlt)?
        .into_iter()
        .find(|e| {
            !e.bare
                && e.zweig.as_deref() == Some(voll.as_str())
                && !fs::canonicalize(&e.pfad).is_ok_and(|w| w == eigen)
        })
        .map(|e| e.pfad))
}

/// Every worktree of `git worktree list` other than the bare folder and the working folder: `core.hooksPath` in its own
/// configuration (`config --worktree`) names the hook folder, and `einrichtung-pruefen` passes. "Lauf starten" never changes
/// such a worktree.
///
/// # Errors
/// `lauf.mensch_hookpfad_fehlt` with the first worktree that fails; `lauf.hookpfad_fehlt` when git cannot list them.
pub fn menschen_pruefen(
    lage: &Eingerichtet,
    arbeitsordner: &Path,
    kind: &Path,
) -> Result<(), Fehler> {
    let soll = fs::canonicalize(&lage.hookordner).map_err(|_| Fehler::HookpfadFehlt)?;
    let eigen = fs::canonicalize(arbeitsordner).map_err(|_| Fehler::HookpfadFehlt)?;
    for e in worktrees(&lage.git).ok_or(Fehler::HookpfadFehlt)? {
        if e.bare || fs::canonicalize(&e.pfad).is_ok_and(|w| w == eigen) {
            continue;
        }
        let worktree = e.pfad;
        let gut = mensch_hookpfad(&worktree).is_some_and(|h| h == soll)
            && einrichtung_pruefen(kind, &lage.hookordner, &worktree, lage.konto);
        if !gut {
            return Err(Fehler::MenschHookpfadFehlt {
                worktree,
                hookordner: lage.hookordner.clone(),
            });
        }
    }
    Ok(())
}

/// The hook folder of the key: an absolute path that the fixed bytes can carry as it is (no control character, no `"`, `\`,
/// `#` or `;`, no space at either end), a folder (no link) that the account does not own.
fn hookordner_pruefen(h: &str, konto: u32) -> Result<PathBuf, Fehler> {
    let pfad = PathBuf::from(h);
    let form = pfad.is_absolute()
        && h.trim() == h
        && !h
            .chars()
            .any(|c| c.is_control() || matches!(c, '"' | '\\' | '#' | ';'));
    if !form {
        return Err(Fehler::HookpfadFehlt);
    }
    match fs::symlink_metadata(&pfad) {
        Ok(m) if m.is_dir() && m.uid() != konto => Ok(pfad),
        _ => Err(Fehler::HookpfadFehlt),
    }
}

/// Where the search found `.git`.
#[derive(Debug)]
enum Fund {
    /// In the working folder itself, with the kind of the entry (not followed).
    Hier(fs::Metadata),
    /// In a folder above the working folder, or the search could not look (fail closed).
    Oben,
}

/// `.git` (file, folder or anything else) in the working folder and every folder above it up to `/`; `None` when there is
/// none. An entry that cannot be looked at counts as found above.
fn suchen(arbeitsordner: &Path) -> Option<Fund> {
    for (i, o) in arbeitsordner.ancestors().enumerate() {
        match fs::symlink_metadata(o.join(".git")) {
            Ok(m) if i == 0 => return Some(Fund::Hier(m)),
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                ) => {}
            Ok(_) | Err(_) => return Some(Fund::Oben),
        }
    }
    None
}

/// The file `.git` of a linked worktree: `gitdir: <git>/worktrees/<name>` and one LF, the path absolute. The common git folder
/// and the name.
fn verwaltung_lesen(punkt_git: &Path) -> Option<(PathBuf, String)> {
    let text = klein_lesen(punkt_git, 4096)?;
    let pfad = text.strip_prefix("gitdir: ")?.strip_suffix('\n')?;
    let v = Path::new(pfad);
    if !v.is_absolute() || pfad.contains('\n') {
        return None;
    }
    let name = v.file_name()?.to_str()?.to_owned();
    let worktrees = v.parent()?;
    if worktrees.file_name()? != "worktrees" {
        return None;
    }
    Some((worktrees.parent()?.to_path_buf(), name))
}

/// A small file as UTF-8, read without following a link, at most `max` bytes.
fn klein_lesen(pfad: &Path, max: u64) -> Option<String> {
    let fd = rustix::fs::open(
        pfad,
        OFlags::RDONLY
            .union(OFlags::NOFOLLOW)
            .union(OFlags::CLOEXEC)
            .union(OFlags::NONBLOCK),
        Mode::empty(),
    )
    .ok()?;
    let mut roh = Vec::new();
    fs::File::from(fd)
        .take(max + 1)
        .read_to_end(&mut roh)
        .ok()?;
    if u64::try_from(roh.len()).ok()? > max {
        return None;
    }
    String::from_utf8(roh).ok()
}

/// The rule of the bare folder (contract 1, point 1): `core.bare` is true in `<git>/config.worktree`, and `<git>/config`
/// carries neither `core.bare=true` nor `core.worktree`. Each file is read alone, without an included file, so no place the
/// agent writes enters the verdict.
fn nackt(git: &Path) -> bool {
    let haupt = git.join("config.worktree");
    let gemeinsam = git.join("config");
    let bare_haupt = wert(&haupt, Some("--type=bool"), "core.bare");
    let bare_gemeinsam = wert(&gemeinsam, Some("--type=bool"), "core.bare");
    let worktree = wert(&gemeinsam, None, "core.worktree");
    match (bare_haupt, bare_gemeinsam, worktree) {
        (Ok(Some(h)), Ok(g), Ok(None)) => h == "true" && g.as_deref() != Some("true"),
        _ => false,
    }
}

/// Whether the file carries `include.*` or `includeIf.*`: an included file could give another hook path after the start.
fn bindet_ein(datei: &Path) -> Result<bool, Fehler> {
    let f = option("file", datei);
    match git(&[os("config"), f.as_os_str(), os("--name-only"), os("--list")]) {
        Some((0, aus)) => Ok(aus.split(|b| *b == b'\n').any(|n| {
            let n = n.to_ascii_lowercase();
            n.starts_with(b"include.") || n.starts_with(b"includeif.")
        })),
        _ => Err(Fehler::HookpfadFehlt),
    }
}

/// An empty folder with the mode 0700 when nothing is at `pfad`; what is there stays (the starter checks its kind).
fn ordner_anlegen(pfad: &Path) -> Result<(), Fehler> {
    match fs::DirBuilder::new().mode(0o700).create(pfad) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(_) => Err(Fehler::HookpfadFehlt),
    }
}

/// The branch that `HEAD` of the admin folder names (`ref: refs/heads/<zweig>` and one LF), checked by `git
/// check-ref-format`. `None` for a detached `HEAD` and for every other form.
fn zweig_lesen(verwaltung: &Path) -> Option<String> {
    let text = klein_lesen(&verwaltung.join("HEAD"), 1024)?;
    let zweig = text.strip_prefix("ref: refs/heads/")?.strip_suffix('\n')?;
    let voll = format!("refs/heads/{zweig}");
    let gut = !zweig.is_empty()
        && !zweig.starts_with('-')
        && !zweig.chars().any(char::is_control)
        && matches!(git(&[os("check-ref-format"), os(&voll)]), Some((0, _)));
    gut.then(|| zweig.to_owned())
}

/// Writes `inhalt` as a new file next to `ziel` (mode 0600, made exclusively, never through a link: [`dateien::datei_neu`]),
/// renames it to `ziel` and reads `ziel` back: other bytes end the step. Nothing else writes the file; a leftover of the same
/// name ends the step as well (fail closed).
///
/// [`dateien::datei_neu`]: crate::dateien::datei_neu
fn fest_schreiben(ziel: &Path, inhalt: &[u8]) -> Result<(), Fehler> {
    let ordner = ziel.parent().ok_or(Fehler::HookpfadFehlt)?;
    let neu = ordner.join(format!(
        ".config.worktree.lauf-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos())
    ));
    if crate::dateien::datei_neu(&neu, inhalt)
        .and_then(|()| fs::rename(&neu, ziel))
        .is_err()
    {
        let _ = fs::remove_file(&neu);
        return Err(Fehler::HookpfadFehlt);
    }
    let max = u64::try_from(inhalt.len()).map_err(|_| Fehler::HookpfadFehlt)?;
    match klein_lesen(ziel, max) {
        Some(t) if t.as_bytes() == inhalt => Ok(()),
        _ => Err(Fehler::HookpfadFehlt),
    }
}

/// `git config --file <datei> <schluessel> <wert>`.
fn setzen(datei: &Path, schluessel: &str, wert: &str) -> Result<(), Fehler> {
    let f = option("file", datei);
    match git(&[os("config"), f.as_os_str(), os(schluessel), os(wert)]) {
        Some((0, _)) => Ok(()),
        _ => Err(Fehler::HookpfadFehlt),
    }
}

/// One entry of `git worktree list --porcelain -z`.
struct Eintrag {
    /// The folder of the worktree as git names it.
    pfad: PathBuf,
    /// Whether the entry is the bare folder.
    bare: bool,
    /// The checked out branch with its full name (`refs/heads/<zweig>`), `None` when detached.
    zweig: Option<String>,
}

/// The worktrees of `git worktree list --porcelain -z` of the common folder.
fn worktrees(git: &Path) -> Option<Vec<Eintrag>> {
    let d = option("git-dir", git);
    let (rc, aus) = self::git(&[
        d.as_os_str(),
        os("worktree"),
        os("list"),
        os("--porcelain"),
        os("-z"),
    ])?;
    if rc != 0 {
        return None;
    }
    let mut liste: Vec<Eintrag> = Vec::new();
    for feld in aus.split(|b| *b == 0) {
        if let Some(p) = feld.strip_prefix(b"worktree ") {
            liste.push(Eintrag {
                pfad: PathBuf::from(OsStr::from_bytes(p)),
                bare: false,
                zweig: None,
            });
        } else if feld == b"bare" {
            liste.last_mut()?.bare = true;
        } else if let Some(z) = feld.strip_prefix(b"branch ") {
            liste.last_mut()?.zweig = Some(String::from_utf8_lossy(z).into_owned());
        }
    }
    Some(liste)
}

/// `core.hooksPath` of the own configuration of the worktree (`config --worktree`), resolved; `None` when it is missing or
/// git cannot read it. The search for the repository stops at the worktree.
fn mensch_hookpfad(worktree: &Path) -> Option<PathBuf> {
    let mut c = git_befehl(&[
        os("config"),
        os("--worktree"),
        os("--type=path"),
        os("--get"),
        os("core.hooksPath"),
    ]);
    c.current_dir(worktree);
    if let Some(oben) = worktree.parent() {
        c.env("GIT_CEILING_DIRECTORIES", oben);
    }
    let aus = c.output().ok()?;
    if !aus.status.success() {
        return None;
    }
    let text = String::from_utf8(aus.stdout).ok()?;
    fs::canonicalize(text.strip_suffix('\n')?).ok()
}

/// `einrichtung-pruefen` of the export gate (contract `export-tor`, 13.4) for `repo`, in the trampoline `kind` with a
/// cleared environment and [`UMGEBUNG`]; true only for exit code 0. Paths that are no UTF-8 fail (the trampoline reads text).
fn einrichtung_pruefen(kind: &Path, hookordner: &Path, repo: &Path, konto: u32) -> bool {
    let (Some(h), Some(r)) = (hookordner.to_str(), repo.to_str()) else {
        return false;
    };
    let k = konto.to_string();
    Command::new(kind)
        .env_clear()
        .envs(UMGEBUNG)
        .current_dir("/")
        .args([EINRICHTUNG, h, r, k.as_str()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// The trampoline in the role of `einrichtung-pruefen` for "Lauf starten" (`<hookordner> <repo> <konto>`), in the environment
/// that "Lauf starten" gave it: the answer of the export gate on its two streams, its exit code; 64 for another form.
#[must_use]
pub fn einrichtung(args: &[String]) -> i32 {
    use exporttor::programm::Anschluss;
    let [h, r, k] = args else {
        return 64;
    };
    let aus =
        exporttor::hook::Gebaut.einrichtung_pruefen(Path::new(h), Path::new(r), OsStr::new(k));
    let _ = std::io::stdout().write_all(aus.stdout.as_bytes());
    let _ = std::io::stderr().write_all(aus.stderr.as_bytes());
    i32::from(aus.rc)
}

#[cfg(test)]
mod tests;
