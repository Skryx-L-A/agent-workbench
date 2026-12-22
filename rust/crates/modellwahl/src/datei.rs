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
//!
//! Under Windows (holder contract, section 2.2a, "Rechte der Modellliste"; decision of the orchestrator, 01.12.2026) the holder lays
//! the list of an account down in `%ProgramData%\agent-workbench\halter\modellwahl\<SID>\copilot-<ziel>.json` ([`windows_ordner`],
//! [`windows_datei`]), owned by its service account with the account as the one reader. The reader opens the folder and the file as
//! that account without following a reparse point and judges each at its handle before it reads (`winsys::fremd_oeffnen`,
//! `winsys::fremd_lesen`): owner the service SID of `NT SERVICE\wb-halter` ([`HALTER_DIENST`]), a protected list without an
//! inherited entry, the own account the one reader, with the right to read and no right to write. Any other state is `None`, as
//! under Unix. Only the system calls are behind `cfg(windows)`; the paths and the check of the bytes ([`liste_aus`]) are built on
//! every system.

#[cfg(unix)]
use std::io::Read;
use std::path::{Path, PathBuf};

#[cfg(unix)]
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
#[cfg(unix)]
#[must_use]
pub fn ordner_gilt(modus: RawMode, eigner: u32, uid: u32) -> bool {
    FileType::from_raw_mode(modus) == FileType::Directory
        && eigner == uid
        && modus & 0o7777 == 0o700
}

/// The rule of the file after `fstat`: a regular file of `uid` with exactly 0600.
#[cfg(unix)]
#[must_use]
pub fn datei_gilt(modus: RawMode, eigner: u32, uid: u32) -> bool {
    FileType::from_raw_mode(modus) == FileType::RegularFile
        && eigner == uid
        && modus & 0o7777 == 0o600
}

/// The list of `copilot` of the target `ziel` below `heim` for the reader of `uid`, `None` for "nicht geprueft" (see
/// the module; also for a name that breaks [`ziel_gilt`]).
#[cfg(unix)]
#[must_use]
pub fn copilot_lesen(heim: &Path, ziel: &str, uid: u32) -> Option<Liste> {
    liste_aus(&bytes_lesen(heim, &datei(ziel)?, uid)?)
}

/// The file of the list of the gateway of the company of the target `ziel` (`pi-<ziel>.json`, contract `modellwahl`, section
/// 3, "Gateway über den Halter"), `None` if the name breaks [`ziel_gilt`].
#[must_use]
pub fn gateway_datei(ziel: &str) -> Option<String> {
    ziel_gilt(ziel).then(|| format!("pi-{ziel}.json"))
}

/// The list of the gateway of the target `ziel` below `heim` for the reader of `uid`: the same rules of folder and file as
/// [`copilot_lesen`], then [`gateway_liste_aus`]; `None` for "nicht geprueft".
#[cfg(unix)]
#[must_use]
pub fn gateway_lesen(heim: &Path, ziel: &str, uid: u32) -> Option<Liste> {
    gateway_liste_aus(&bytes_lesen(heim, &gateway_datei(ziel)?, uid)?)
}

/// The list of the gateway in the bytes of a file of the holder: a valid list ([`crate::lesen`]) of the harness `pi`, the
/// provider [`crate::ANBIETER_LOKAL`] and the source of `GET /v1/models`, as the own query of the holder writes it (holder
/// contract, addendum "Gateway-Schlüssel im Halter"); any other bytes are `None`.
#[must_use]
pub fn gateway_liste_aus(bytes: &[u8]) -> Option<Liste> {
    crate::lesen(bytes).ok().filter(|l| {
        l.harness == "pi" && l.anbieter == crate::ANBIETER_LOKAL && l.quelle == crate::QUELLE_V1
    })
}

/// The bytes of the file `name` in the folder of the lists below `heim` for the reader of `uid`: the levels above the
/// folder followed, the folder and the file opened without following a link and checked with `fstat` ([`ordner_gilt`],
/// [`datei_gilt`]), at most [`DATEI_MAX`] bytes; `None` at any fault.
#[cfg(unix)]
fn bytes_lesen(heim: &Path, name: &str, uid: u32) -> Option<Vec<u8>> {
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
        name,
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
    Some(bytes)
}

/// The list of `copilot` in the bytes of a file of the holder: a valid list ([`crate::lesen`]) of the harness `copilot` and the
/// provider [`ANBIETER_COPILOT`]; any other bytes are `None` ("nicht geprueft").
#[must_use]
pub fn liste_aus(bytes: &[u8]) -> Option<Liste> {
    crate::lesen(bytes)
        .ok()
        .filter(|l| l.harness == "copilot" && l.anbieter == ANBIETER_COPILOT)
}

// ---- The place of the list under Windows (holder contract, section 2.2a, "Rechte der Modellliste") -----------------------------

/// The levels of the folder of the lists below `%ProgramData%`, before the folder of the account.
pub const ORDNER_WINDOWS: [&str; 3] = ["agent-workbench", "halter", "modellwahl"];

/// The name of the virtual service account of the holder, `NT SERVICE\wb-halter`: its service SID owns every list under Windows
/// (holder contract, section 2.2: "sie folgt aus dem Namen: `S-1-5-80-…`").
pub const HALTER_DIENST: &str = "wb-halter";

/// `true` if `sid` has the form of the SID of a person as the holder takes it in `konten` (holder contract, section 2.2a): `S-1-5-21-`
/// or `S-1-12-1-`, then exactly four numbers of 1 to 10 digits without a leading zero (but `0`), each at most 4294967295, separated
/// by `-` (the rule `personen_sid` of the holder). So the name of the folder holds no `\`, no `:` and no `..`.
#[must_use]
pub fn sid_gilt(sid: &str) -> bool {
    let Some(rest) = sid
        .strip_prefix("S-1-5-21-")
        .or_else(|| sid.strip_prefix("S-1-12-1-"))
    else {
        return false;
    };
    let teile: Vec<&str> = rest.split('-').collect();
    teile.len() == 4
        && teile.iter().all(|t| {
            (1..=10).contains(&t.len())
                && t.bytes().all(|c| c.is_ascii_digit())
                && (t.len() == 1 || !t.starts_with('0'))
                && t.parse::<u32>().is_ok()
        })
}

/// The level `<programmdaten>\agent-workbench` (the first entry of [`ORDNER_WINDOWS`]), which the reader checks with
/// `winsys::eltern_oeffnen` before the folder of the lists (decision of the orchestrator, 01.12.2026: every user of the level
/// wants no reparse point and the owner the administrators or `SYSTEM`). `None` for a `programmdaten` that is empty or ends
/// with `\`.
#[must_use]
pub fn windows_ebene(programmdaten: &str) -> Option<String> {
    if programmdaten.is_empty() || programmdaten.ends_with('\\') {
        return None;
    }
    Some(format!("{programmdaten}\\{}", ORDNER_WINDOWS[0]))
}

/// The folder of the lists of the account `sid` below `programmdaten` (`%ProgramData%` as the system names it, never from the
/// environment): `<programmdaten>\agent-workbench\halter\modellwahl\<sid>`. `None` for a SID that breaks [`sid_gilt`] and for a
/// `programmdaten` that is empty or ends with `\`.
#[must_use]
pub fn windows_ordner(programmdaten: &str, sid: &str) -> Option<String> {
    if programmdaten.is_empty() || programmdaten.ends_with('\\') || !sid_gilt(sid) {
        return None;
    }
    let mut pfad = programmdaten.to_owned();
    for e in ORDNER_WINDOWS.iter().chain([&sid]) {
        pfad.push('\\');
        pfad.push_str(e);
    }
    Some(pfad)
}

/// The file of the list of the target `ziel` in the folder `ordner` of [`windows_ordner`]: `<ordner>\copilot-<ziel>.json`, `None` if
/// the name breaks [`ziel_gilt`].
#[must_use]
pub fn windows_datei(ordner: &str, ziel: &str) -> Option<String> {
    datei(ziel).map(|d| format!("{ordner}\\{d}"))
}

/// The list of `copilot` of the target `ziel` in the folder `ordner` of [`windows_ordner`], read as the own account: the folder and
/// the file are judged with `winsys::fremd_oeffnen` and `winsys::fremd_lesen` with `halter` as owner (see the module), the file is read
/// to at most [`DATEI_MAX`] bytes and checked with [`liste_aus`]. `None` for every fault: "nicht geprueft".
#[cfg(windows)]
#[must_use]
pub fn copilot_lesen_windows(ordner: &str, ziel: &str, halter: &winsys::Sid) -> Option<Liste> {
    let pfad = windows_datei(ordner, ziel)?;
    winsys::fremd_oeffnen(Path::new(ordner), winsys::Art::Ordner, halter).ok()?;
    let bytes = winsys::fremd_lesen(Path::new(&pfad), halter, DATEI_MAX).ok()?;
    liste_aus(&bytes)
}
