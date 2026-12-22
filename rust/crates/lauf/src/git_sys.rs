//! What the git folder of an agent ([`crate::git_ordner`], [`crate::git_holen`], [`crate::git_person`]) needs of the system, under
//! Unix. `crate::sys::windows::git` has the same names for Windows; the order and every verdict stand in the three modules and are
//! the same on both systems.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::Read;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use rustix::fs::{FlockOperation, Mode, OFlags};

pub(crate) use crate::dateien::{
    datei_anlegen, datei_neu, eigener_ordner_0700 as eigener_ordner, ordner_neu,
};
use crate::fehler::{BuendelGrund, Fehler, PersonGrund};
use crate::git_holen::Ende;
use crate::git_ordner::{Abweisung, EINRICHTUNG};
use crate::konfig_form::{Ausfuhrtor, Konfig};

/// The program git of every call of the host: a fixed path, never `git` from `PATH`.
pub const GIT: &str = "/usr/bin/git";

/// The whole environment of every git call of the host and of `einrichtung-pruefen` (contract 1, point 6): a fixed `PATH`,
/// the C locale, the fixed values of the environment of the hook of the export gate (contract `export-tor`, 13.3) and no object
/// fetched on demand. Nothing of the own environment goes through.
pub const UMGEBUNG: [(&str, &str); 9] = [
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

/// Git with nothing but its environment and the folder `/`.
pub(crate) fn git_leer() -> Command {
    let mut c = Command::new(GIT);
    c.env_clear().envs(UMGEBUNG).current_dir("/");
    c
}

/// The setting of `core.hooksPath` for every git call of the host: `/dev/null`, no folder.
pub(crate) fn ohne_hooks() -> OsString {
    OsString::from(crate::git_ordner::OHNE_HOOKS)
}

/// Before the first git call: nothing to make here.
#[allow(
    clippy::unnecessary_wraps,
    reason = "the same signature as under Windows"
)]
pub(crate) fn vorbereiten(_zustand: &Path, _kind: &Path) -> Result<(), PersonGrund> {
    Ok(())
}

/// The path as git names it: as it stands.
pub(crate) fn fuer_git(pfad: &Path) -> OsString {
    pfad.as_os_str().to_owned()
}

/// The path with every link resolved.
pub(crate) fn aufgeloest(pfad: &Path) -> std::io::Result<PathBuf> {
    fs::canonicalize(pfad)
}

/// The bytes git wrote as a text of the system.
#[allow(
    clippy::unnecessary_wraps,
    reason = "the same signature as under Windows"
)]
pub(crate) fn aus_bytes(b: &[u8]) -> Option<OsString> {
    Some(OsStr::from_bytes(b).to_owned())
}

/// The account of the agent that the hook folder does not belong to: the one of the key, else the own one.
#[allow(
    clippy::unnecessary_wraps,
    reason = "the same signature as under Windows"
)]
pub(crate) fn konto(tor: &Ausfuhrtor) -> Option<u32> {
    Some(
        tor.konto
            .unwrap_or_else(|| rustix::process::getuid().as_raw()),
    )
}

/// The hook folder of the key: an absolute path without a control character, `"`, `\`, `#`, `;` and a space at
/// either end, a folder (no link) that the account does not own.
#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "a uid here, a SID under Windows"
)]
pub(crate) fn hookordner_pruefen(h: &str, konto: &u32) -> Result<PathBuf, Fehler> {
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
        Ok(m) if m.is_dir() && m.uid() != *konto => Ok(pfad),
        _ => Err(Fehler::HookpfadFehlt),
    }
}

/// The `config` of the person is a plain file of the own user.
pub(crate) fn config_eigen(config: &Path) -> bool {
    let konto = rustix::process::getuid().as_raw();
    fs::symlink_metadata(config).is_ok_and(|m| m.is_file() && m.uid() == konto)
}

/// Neither the group nor others may write the git folder of the person or its `config`.
pub(crate) fn config_rechte(git: &Path, config: &Path) -> bool {
    [git, config]
        .iter()
        .all(|ort| fs::symlink_metadata(ort).is_ok_and(|m| m.mode() & 0o022 == 0))
}

/// The lock `pfad`, made when it is missing, taken at once or not at all.
pub(crate) fn sperre_nehmen(pfad: &Path) -> Result<fs::File, PersonGrund> {
    let sperre = rustix::fs::open(
        pfad,
        OFlags::RDWR
            .union(OFlags::CREATE)
            .union(OFlags::NOFOLLOW)
            .union(OFlags::CLOEXEC)
            .union(OFlags::NONBLOCK),
        Mode::RUSR.union(Mode::WUSR),
    )
    .map_err(|_| PersonGrund::Eintrag)?;
    match rustix::fs::flock(&sperre, FlockOperation::NonBlockingLockExclusive) {
        Ok(()) => Ok(sperre.into()),
        Err(rustix::io::Errno::WOULDBLOCK) => Err(PersonGrund::Belegt),
        Err(_) => Err(PersonGrund::Eintrag),
    }
}

fn ungefolgt(pfad: &Path) -> rustix::io::Result<fs::File> {
    rustix::fs::open(
        pfad,
        OFlags::RDONLY
            .union(OFlags::NOFOLLOW)
            .union(OFlags::CLOEXEC)
            .union(OFlags::NONBLOCK),
        Mode::empty(),
    )
    .map(fs::File::from)
}

/// A small file as UTF-8, read without following a link, at most `max` bytes.
pub(crate) fn klein_lesen(pfad: &Path, max: u64) -> Option<String> {
    let mut roh = Vec::new();
    ungefolgt(pfad)
        .ok()?
        .take(max + 1)
        .read_to_end(&mut roh)
        .ok()?;
    if u64::try_from(roh.len()).ok()? > max {
        return None;
    }
    String::from_utf8(roh).ok()
}

/// The bundle, opened once and never through a link: a plain file with one name, judged at the descriptor.
pub(crate) fn buendel_oeffnen(pfad: &Path) -> Result<fs::File, BuendelGrund> {
    let datei = ungefolgt(pfad).map_err(|_| BuendelGrund::Art)?;
    let m = datei.metadata().map_err(|_| BuendelGrund::Art)?;
    if !m.is_file() {
        return Err(BuendelGrund::Art);
    }
    if m.nlink() != 1 {
        return Err(BuendelGrund::Verweise);
    }
    Ok(datei)
}

/// The folder for the bundle, made anew. The short enclosure binds it writable, so it needs no right for `_container`.
pub(crate) fn ausgabe_anlegen(pfad: &Path, _container: Option<&str>) -> std::io::Result<()> {
    ordner_neu(pfad)
}

/// The folder for the bundle is one of the own user.
pub(crate) fn ausgabe_gut(pfad: &Path) -> bool {
    eigener_ordner(pfad)
}

/// git writes its packs read-only, and on some systems such a file cannot be removed: takes that away in the folder `packs`. Only
/// for a quarantine, where no name is one of the agent.
pub(crate) fn schreibschutz_weg(packs: &Path) {
    for p in fs::read_dir(packs).into_iter().flatten().flatten() {
        if p.file_type().is_ok_and(|t| t.is_file()) {
            let _ = fs::set_permissions(p.path(), fs::Permissions::from_mode(0o600));
        }
    }
}

/// Removes the folder with everything in it, never through a link.
pub(crate) fn baum_loeschen(pfad: &Path) -> bool {
    fs::remove_dir_all(pfad).is_ok()
}

/// 32 hexadecimal digits from the randomness of the system.
pub(crate) fn zufall() -> Option<String> {
    crate::marke::zufall_kennung()
}

/// The own configuration of this build.
pub(crate) fn konfig() -> Result<Konfig, Fehler> {
    let ort = crate::konfig::pfad().ok_or(Fehler::KonfigFehlt)?;
    crate::konfig::lesen_datei(&ort)
}

/// Test switch: this process ends like after a hard end.
pub(crate) fn hartes_ende() {
    let _ = rustix::process::kill_process(rustix::process::getpid(), rustix::process::Signal::KILL);
}

/// `einrichtung-pruefen` of the export gate (contract `export-tor`, 13.4) for `repo`, in the trampoline `kind` with a
/// cleared environment and [`UMGEBUNG`]; good only with exit code 0, else the reason of the code that the gate names. Paths that
/// are no UTF-8 fail (the trampoline reads text). A refusal carries what the helper said ([`Abweisung`]).
#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "a uid here, a SID under Windows"
)]
pub(crate) fn einrichtung_pruefen(
    kind: &Path,
    hookordner: &Path,
    repo: &Path,
    konto: &u32,
    _container: Option<&str>,
) -> Result<(), Abweisung> {
    use std::os::unix::process::ExitStatusExt;

    let (Some(h), Some(r)) = (hookordner.to_str(), repo.to_str()) else {
        return Err(Abweisung::ohne_antwort("pfad ohne UTF-8"));
    };
    let k = konto.to_string();
    Command::new(kind)
        .env_clear()
        .envs(UMGEBUNG)
        .current_dir("/")
        .args([EINRICHTUNG, h, r, k.as_str()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .output()
        .map_err(|e| Abweisung::ohne_antwort(&format!("start: {e}")))
        .and_then(|a| {
            if a.status.success() {
                Ok(())
            } else {
                let ende = a.status.code().map_or_else(
                    || format!("signal={}", a.status.signal().unwrap_or(0)),
                    |n| format!("rc={n}"),
                );
                Err(Abweisung::nach_ende(&ende, &a.stderr))
            }
        })
}

/// Runs `befehl` in a process group of its own until `frist` and gives its standard output to `lesen` in pieces; when that returns
/// `true`, it has enough and the call ends there. At the limit the whole group gets SIGKILL: git has children of its own.
pub(crate) fn mit_frist(
    mut befehl: Command,
    frist: Duration,
    mut lesen: impl FnMut(&[u8]) -> bool,
) -> Ende {
    let Ok(mut kind) = befehl.stdout(Stdio::piped()).process_group(0).spawn() else {
        return Ende::Schlecht;
    };
    let aus = kind.stdout.take().map(std::os::fd::OwnedFd::from);
    let bereit = aus.as_ref().is_some_and(|fd| {
        rustix::fs::fcntl_getfl(fd)
            .and_then(|f| rustix::fs::fcntl_setfl(fd, f.union(OFlags::NONBLOCK)))
            .is_ok()
    });
    let mut puffer = vec![0_u8; 65_536];
    let mut genug = |fd: &Option<std::os::fd::OwnedFd>| {
        while let Some(Ok(n @ 1..)) = fd.as_ref().map(|f| rustix::io::read(f, &mut puffer)) {
            if lesen(&puffer[..n]) {
                return true;
            }
        }
        false
    };
    let bis = Instant::now() + frist;
    let ende = loop {
        if !bereit {
            break Ende::Schlecht;
        }
        if genug(&aus) {
            break Ende::Gut;
        }
        match kind.try_wait() {
            Ok(Some(s)) => {
                // what it wrote between the last read and its end
                genug(&aus);
                return if s.success() {
                    Ende::Gut
                } else {
                    Ende::Schlecht
                };
            }
            Ok(None) if Instant::now() < bis => std::thread::sleep(Duration::from_millis(5)),
            Ok(None) => break Ende::Frist,
            Err(_) => break Ende::Schlecht,
        }
    };
    // not waited for yet, so the number still belongs to it
    if let Some(p) = i32::try_from(kind.id())
        .ok()
        .and_then(rustix::process::Pid::from_raw)
    {
        let _ = rustix::process::kill_process_group(p, rustix::process::Signal::KILL);
    }
    let _ = kind.wait();
    ende
}
