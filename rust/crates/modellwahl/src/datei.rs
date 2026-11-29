//! The list of `copilot` the holder lays down (contract `modellwahl`, section 1, "Ort"; contract `halter`, section 4,
//! "Modellliste ablegen"): `<heim>/.local/state/agent-workbench/halter/modellwahl/copilot-copilot.json`.
//!
//! Reader rule: the folder `modellwahl` is opened without following a link and is a folder of the own uid with exactly
//! 0700; the file is opened without following a link (and without blocking, so a FIFO in its place cannot hold the
//! reader) and is a regular file of the own uid with exactly 0600. Any other state, a fault of reading, a file larger
//! than [`DATEI_MAX`] or an invalid list is `None`: "nicht geprueft".

use std::io::Read;
use std::path::{Path, PathBuf};

use rustix::fs::{FileType, Mode, OFlags, RawMode, fstat, openat};

use crate::{ANBIETER_COPILOT, Liste};

/// The levels of the folder below the home; the last one is the folder of the lists.
pub const ORDNER: [&str; 5] = [".local", "state", "agent-workbench", "halter", "modellwahl"];
/// The file of the list of `copilot` (`<harness>-<anbieter>.json`).
pub const DATEI: &str = "copilot-copilot.json";
/// Largest file in bytes (200 entries of the longest form fit well below it).
pub const DATEI_MAX: u64 = 262_144;

/// The path of the list of `copilot` below `heim`.
#[must_use]
pub fn copilot_pfad(heim: &Path) -> PathBuf {
    ORDNER
        .iter()
        .fold(heim.to_path_buf(), |p, e| p.join(e))
        .join(DATEI)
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

/// The list of `copilot` below `heim` for the reader of `uid`, `None` for "nicht geprueft" (see the module).
#[must_use]
pub fn copilot_lesen(heim: &Path, uid: u32) -> Option<Liste> {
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
        DATEI,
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
