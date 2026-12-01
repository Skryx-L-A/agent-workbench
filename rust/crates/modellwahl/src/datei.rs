//! The lists of `copilot` the holder lays down (contract `modellwahl`, section 1, "Ort"; contract `halter`, section 4,
//! "Modellliste ablegen"), one per target of the holder (decision of the orchestrator, 29.11.2026):
//! `<heim>/.local/state/agent-workbench/halter/modellwahl/copilot-<ziel>.json`. The name of a target passes [`ziel_gilt`];
//! the target of a route is a bound network target of it ([`route_ziele`]), whose host names the target of the holder
//! (contract 8, section 12, `halter_ziel`).
//!
//! Reader rule: the folder `modellwahl` is opened without following a link and is a folder of the own uid with exactly
//! 0700; the file is opened without following a link (and without blocking, so a FIFO in its place cannot hold the
//! reader) and is a regular file of the own uid with exactly 0600. Any other state, a fault of reading, a file larger
//! than [`DATEI_MAX`] or an invalid list is `None`: "nicht geprueft".

use std::io::Read;
use std::path::{Path, PathBuf};

use rustix::fs::{FileType, Mode, OFlags, RawMode, fstat, openat};

use einstellungen::{Route, Zugriff};

use crate::{ANBIETER_COPILOT, Liste, TEIL_MAX, TOKEN_PRAEFIXE, WOERTER};

/// The levels of the folder below the home; the last one is the folder of the lists.
pub const ORDNER: [&str; 5] = [".local", "state", "agent-workbench", "halter", "modellwahl"];
/// The end of the name of the file "zuletzt angefragt" of the holder; a target name never ends with it.
pub const ZULETZT_ENDE: &str = ".zuletzt";
/// Largest file in bytes (200 entries of the longest form fit well below it).
pub const DATEI_MAX: u64 = 262_144;

/// `true` if `ziel` (the name of a target of the holder) may stand in a file name, the rule of the holder (contract
/// `modellwahl`, section 1, "Ort"): the form `^[a-z0-9][a-z0-9._-]{0,63}$` (no `/`, no NUL, no capital, no dot at the
/// start), no `..`, no end [`ZULETZT_ENDE`], no start of [`TOKEN_PRAEFIXE`], no word of [`WOERTER`] and no part between
/// two of `.`, `_`, `-` longer than [`TEIL_MAX`].
#[must_use]
pub fn ziel_gilt(ziel: &str) -> bool {
    let b = ziel.as_bytes();
    (1..=64).contains(&b.len())
        && b.iter().enumerate().all(|(i, c)| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || (i > 0 && b"._-".contains(c))
        })
        && !ziel.contains("..")
        && !ziel.ends_with(ZULETZT_ENDE)
        && !TOKEN_PRAEFIXE.iter().any(|p| ziel.starts_with(p))
        && !WOERTER.iter().any(|w| ziel.contains(w))
        && ziel.split(['.', '_', '-']).all(|t| t.len() <= TEIL_MAX)
}

/// The file of the list of the target `ziel` (`copilot-<ziel>.json`), `None` if the name breaks [`ziel_gilt`].
#[must_use]
pub fn datei(ziel: &str) -> Option<String> {
    ziel_gilt(ziel).then(|| format!("{ANBIETER_COPILOT}-{ziel}.json"))
}

/// The path of the list of `copilot` of the target `ziel` below `heim`, `None` if the name breaks [`ziel_gilt`].
#[must_use]
pub fn copilot_pfad(heim: &Path, ziel: &str) -> Option<PathBuf> {
    let d = datei(ziel)?;
    Some(
        ORDNER
            .iter()
            .fold(heim.to_path_buf(), |p, e| p.join(e))
            .join(d),
    )
}

/// The targets of the holder for `route`: the host of each bound network target (`kopf-einsetzen` with
/// `schluessel: true`, no subdomain form), the target the list of the model path names as `halter_ziel` (contract 8,
/// section 12); in the order of the route, each once.
#[must_use]
pub fn route_ziele(route: &Route) -> Vec<&str> {
    let mut ziele: Vec<&str> = Vec::new();
    for z in route.netzziele() {
        if z.zugriff() == Zugriff::KopfEinsetzen
            && z.schluessel()
            && !z.ist_unterdomaene()
            && !ziele.contains(&z.host())
        {
            ziele.push(z.host());
        }
    }
    ziele
}

/// The rule of the folder after `fstat`: a folder of `uid` with exactly 0700.
#[must_use]
pub fn ordner_gilt(modus: RawMode, eigner: u32, uid: u32) -> bool {
    FileType::from_raw_mode(modus) == FileType::Directory
        && eigner == uid
        && modus & 0o7777 == 0o700
}

/// The rule of the file after `fstat`: a regular file of `uid` with exactly 0600.
#[must_use]
pub fn datei_gilt(modus: RawMode, eigner: u32, uid: u32) -> bool {
    FileType::from_raw_mode(modus) == FileType::RegularFile
        && eigner == uid
        && modus & 0o7777 == 0o600
}

/// The list of `copilot` of the target `ziel` below `heim` for the reader of `uid`, `None` for "nicht geprueft" (see
/// the module; also for a name that breaks [`ziel_gilt`]).
#[must_use]
pub fn copilot_lesen(heim: &Path, ziel: &str, uid: u32) -> Option<Liste> {
    let name = datei(ziel)?;
    let ordner = OFlags::RDONLY
        .union(OFlags::DIRECTORY)
        .union(OFlags::CLOEXEC);
    let oben = ORDNER[..4]
        .iter()
        .fold(heim.to_path_buf(), |p, e| p.join(e));
    let oben = openat(rustix::fs::CWD, &oben, ordner, Mode::empty()).ok()?;
    let d = openat(
        &oben,
        ORDNER[4],
        ordner.union(OFlags::NOFOLLOW),
        Mode::empty(),
    )
    .ok()?;
    let st = fstat(&d).ok()?;
    if !ordner_gilt(st.st_mode, st.st_uid, uid) {
        return None;
    }
    let f = openat(
        &d,
        name.as_str(),
        OFlags::RDONLY
            .union(OFlags::NOFOLLOW)
            .union(OFlags::NONBLOCK)
            .union(OFlags::NOCTTY)
            .union(OFlags::CLOEXEC),
        Mode::empty(),
    )
    .ok()?;
    let st = fstat(&f).ok()?;
    if !datei_gilt(st.st_mode, st.st_uid, uid) {
        return None;
    }
    let mut bytes = Vec::new();
    std::fs::File::from(f)
        .take(DATEI_MAX + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if u64::try_from(bytes.len()).ok()? > DATEI_MAX {
        return None;
    }
    crate::lesen(&bytes)
        .ok()
        .filter(|l| l.harness == "copilot" && l.anbieter == ANBIETER_COPILOT)
}
