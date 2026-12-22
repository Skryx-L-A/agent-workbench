//! The command of the admin `werkbank-gateway` (contract paket, section "werkbank-gateway"; contract 2, section "Vorgabe der
//! Firma"; decision of the orchestrator, 29.11.2026).
//!
//! The address of the gateway of the firm is a matter of the admin. `setzen` writes `ziel` (and `modell`, when given) of the
//! route `lokal` into the default of the firm (`/etc/werkbank/vorgabe.json`) and into the working copy of the user (the
//! settings file that `lauf.json` names), both with the same value, and changes nothing else. Afterwards the working copy
//! passes the check of "Lauf starten" against the default (step 4b, [`vorgabe::pruefen`]).
//!
//! One source for the rule: the new content of both files is read with the reader of contract 2 ([`einstellungen::lesen`])
//! and checked with the intersection rule of `lauf` ([`vorgabe::pruefen`]) before a byte is written. Only the bytes of the
//! two values change; the rest of each file stays byte for byte (checked by reading the new text again and comparing it with
//! the old value tree that differs only in those fields).
//!
//! Every step works on descriptors: each folder from `/` down is opened with `O_NOFOLLOW` and `O_DIRECTORY` relative to the
//! one before and checked with `fstat`; each file is opened with `O_NOFOLLOW` and checked with `fstat` before a byte is read.
//! A new file comes as a temporary file in the same open folder (`O_CREAT|O_EXCL|O_NOFOLLOW`, owner and mode of the old file,
//! `fsync`) and reaches its name by `renameat` relative to that folder. No step opens a path text that the user could
//! redirect. The default is written first, the working copy second; when the second fails, the old default comes back.
//!
//! `raeumen` (postinst after step 2d, only at an upgrade; decision of the orchestrator, 29.11.2026) takes the old fixed model
//! [`ALTMODELL`] of the route [`ALT_ROUTE`] out of the working copy, the same way: only when the default carries no model
//! on that route and the copy carries exactly the old value of the package; any other model stays. Only the bytes of that
//! one field (with the comma before it) go.
//!
//! Two calls of `setzen`, `erneuern` or `raeumen` exclude each other (decision of the orchestrator, 29.11.2026): each takes an exclusive
//! `flock` on [`SPERRE`] before it reads a file, and holds it until its last write. The second call waits at most
//! [`FRIST`] and then ends with [`Code::Belegt`] without writing. `zeigen` takes no lock: each file is replaced atomically,
//! so it reads either the old or the new state of a file.

use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

use einstellungen::json::{self, Wert};
use einstellungen::{Einstellungen, Routenart, Schema};
use rustix::fs::{AtFlags, FileType, FlockOperation, Mode, OFlags};
use rustix::io::Errno;

use crate::dateien::modus_von;
use crate::fehler::Fehler;
use crate::konfig::{self, Konfig};
use crate::ziele::vorgabe;

/// The key of the route whose target and model the command sets.
pub const ROUTE: &str = "lokal";

/// The folder of the data of the package (contract paket): the folder of the user is `<DATEN>/<nutzer>`.
pub const DATEN: &str = "/var/lib/werkbank";

/// The route whose old fixed model `raeumen` takes out of the working copy (decision of the orchestrator, 29.11.2026).
pub const ALT_ROUTE: &str = "copilot";

/// The fixed model that the first-start profile of the old package gave the route [`ALT_ROUTE`].
pub const ALTMODELL: &str = "gpt-6-luna";

/// The first-start profile, the template of the default (postinst step 2d).
pub const VORLAGE: &str = "/usr/share/werkbank/probelauf/erststart.json";

/// The name of the working copy in the folder of the user.
const KOPIE_NAME: &str = "einstellungen.json";

/// The lock file of `setzen` and `erneuern`, next to the default: `root:root` 0600, made without following a link.
pub const SPERRE: &str = "/etc/werkbank/gateway.lock";

/// How long a second call waits for the lock before it ends with [`Code::Belegt`] (as the lock of the folder marks).
pub const FRIST: Duration = Duration::from_secs(5);

/// The pause between two tries of the lock.
const TAKT: Duration = Duration::from_millis(100);

/// The largest file in bytes (the limit of contract 2).
const DATEI_MAX: u64 = 65_536;

/// The exit codes of the command (contract paket, section "werkbank-gateway"). Every code but 0, [`Code::Halb`] and [`Code::Halter`] means:
/// no file changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    /// 64: wrong call.
    Aufruf,
    /// 65: the address or the model breaks the form of the route `lokal` (contract 2), or the model carries `auto`.
    Form,
    /// 66: `lauf.json`, the default, the template or the working copy is missing or broken, or has no route `lokal`.
    Fehlt,
    /// 67: the user is unclear (none in `lauf.json`, `SUDO_USER` or `--nutzer` names another one).
    Nutzer,
    /// 70: writing failed and so did the way back: the default is new, the working copy old.
    Halb,
    /// 72: a link, no regular file or folder, a foreign owner, writable by group or others, or not readable.
    Unsicher,
    /// 74: writing failed; everything is as before.
    Schreiben,
    /// 75: another call of `setzen`, `erneuern` or `raeumen` held the lock longer than [`FRIST`]; nothing read, nothing written
    /// (`EX_TEMPFAIL` of sysexits: a passing state, the call may be repeated).
    Belegt,
    /// 77: not root.
    KeinRoot,
    /// 78: the working copy would not pass the check of `lauf` with the new value either (another deviation).
    Abweichend,
    /// 73: `setzen` wrote the default and the working copy, but `halter.json` could not be brought along (unreadable, unsafe,
    /// without `ziele`, or not writable). The call may be repeated: it reads the default again and tries once more.
    Halter,
}

impl Code {
    /// The exit code.
    #[must_use]
    pub fn wert(self) -> u8 {
        match self {
            Code::Aufruf => 64,
            Code::Form => 65,
            Code::Fehlt => 66,
            Code::Nutzer => 67,
            Code::Halb => 70,
            Code::Unsicher => 72,
            Code::Schreiben => 74,
            Code::Belegt => 75,
            Code::KeinRoot => 77,
            Code::Abweichend => 78,
            Code::Halter => 73,
        }
    }

    /// The fixed sentence of the code (ASCII, no path, no content).
    #[must_use]
    pub fn satz(self) -> &'static str {
        match self {
            Code::Aufruf => {
                "Aufruf: werkbank-gateway setzen [--nutzer <name>] <adresse> [<modell>] | zeigen | erneuern | raeumen"
            }
            Code::Form => {
                "Adresse oder Modell haben nicht die Form der Route lokal (Vertrag 2); nichts geaendert"
            }
            Code::Fehlt => {
                "lauf.json, vorgabe.json, die Vorlage oder die Arbeitskopie fehlt, ist kaputt oder hat keine Route lokal; nichts geaendert"
            }
            Code::Nutzer => {
                "der Nutzer ist nicht eindeutig (lauf.json, SUDO_USER, --nutzer); nichts geaendert"
            }
            Code::Halb => {
                "Schreiben und Rueckgang gescheitert: vorgabe.json ist neu, die Arbeitskopie alt; lauf lehnt jeden Start ab, bis ein Aufruf gelingt"
            }
            Code::Unsicher => {
                "eine Datei oder ein Ordner ist ein Verweis, gehoert einem anderen, ist fuer andere schreibbar oder nicht lesbar; nichts geaendert"
            }
            Code::Schreiben => "Schreiben gescheitert; nichts geaendert",
            Code::Belegt => {
                "ein anderer Aufruf von werkbank-gateway haelt die Sperre; nichts geaendert, bitte wiederholen"
            }
            Code::KeinRoot => "nur als root (sudo werkbank-gateway ...); nichts geaendert",
            Code::Abweichend => {
                "die Arbeitskopie weicht von der Vorgabe ab (Pruefung von lauf); nichts geaendert"
            }
            Code::Halter => {
                "vorgabe.json und Arbeitskopie sind gesetzt, halter.json wurde nicht nachgezogen; ein weiterer Aufruf von setzen holt es nach"
            }
        }
    }
}

/// The places the command works on; [`Orte::auslieferung`] in the delivered build, a folder of the test otherwise.
/// Every path is absolute and taken below `wurzel`: the walk over descriptors starts at `wurzel` and checks it like any
/// folder above the default.
#[derive(Debug, Clone)]
pub struct Orte {
    /// The folder where every walk starts: `/` in the delivered build.
    pub wurzel: PathBuf,
    /// `lauf.json`.
    pub konfig: PathBuf,
    /// The default of the firm.
    pub vorgabe: PathBuf,
    /// The folder of the data of the package.
    pub daten: PathBuf,
    /// The first-start profile.
    pub vorlage: PathBuf,
    /// The owner a root file may have besides root ([`vorgabe::zweiter_eigner`]; `None` in the delivered build).
    pub zweiter: Option<u32>,
    /// Owner and group of a default that `erneuern` makes new (root:root in the delivered build).
    pub neu_eigner: (u32, u32),
    /// The lock file of `setzen` and `erneuern` ([`SPERRE`] in the delivered build).
    pub sperre: PathBuf,
    /// How long a call waits for the lock ([`FRIST`] in the delivered build).
    pub frist: Duration,
}

impl Orte {
    /// The places of the delivered build.
    #[must_use]
    pub fn auslieferung() -> Orte {
        Orte {
            wurzel: PathBuf::from("/"),
            konfig: PathBuf::from(konfig::KONFIG_PFAD),
            vorgabe: PathBuf::from(vorgabe::VORGABE_PFAD),
            daten: PathBuf::from(DATEN),
            vorlage: PathBuf::from(VORLAGE),
            zweiter: None,
            neu_eigner: (0, 0),
            sperre: PathBuf::from(SPERRE),
            frist: FRIST,
        }
    }
}

/// What a call did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ausgang {
    /// Values written; the old target and model of the default.
    Gesetzt {
        /// The old target of the route `lokal` in the default.
        ziel_alt: String,
        /// The old model of the route `lokal` in the default; `None` when the route carries none.
        modell_alt: Option<String>,
    },
    /// The values stood so already; nothing written.
    Unveraendert,
}

/// A file read through descriptors: its open folder, its name, its bytes and owner, group and mode.
#[derive(Debug)]
struct Offen {
    ordner: OwnedFd,
    name: OsString,
    bytes: Vec<u8>,
    uid: u32,
    gid: u32,
    modus: u32,
}

/// The parts of an absolute plain path after `/`: only plain names, no `.`, no `..`.
fn alle_teile(pfad: &Path) -> Result<Vec<&OsStr>, Code> {
    if !pfad.has_root() {
        return Err(Code::Unsicher);
    }
    pfad.components()
        .skip(1)
        .map(|teil| match teil {
            Component::Normal(t) => Ok(t),
            _ => Err(Code::Unsicher),
        })
        .collect()
}

/// The parts of an absolute plain path: the folders and the last name.
fn teile(pfad: &Path) -> Result<(Vec<&OsStr>, &OsStr), Code> {
    let teile = alle_teile(pfad)?;
    let Some((name, ordner)) = teile.split_last() else {
        return Err(Code::Unsicher);
    };
    Ok((ordner.to_vec(), name))
}

fn fehler_von(e: Errno) -> Code {
    if e == Errno::NOENT {
        Code::Fehlt
    } else {
        Code::Unsicher
    }
}

fn oeffnen(ordner: &OwnedFd, name: &OsStr, flags: OFlags) -> Result<OwnedFd, Code> {
    rustix::fs::openat(
        ordner,
        name,
        flags
            .union(OFlags::RDONLY)
            .union(OFlags::NOFOLLOW)
            .union(OFlags::CLOEXEC)
            .union(OFlags::NONBLOCK),
        Mode::empty(),
    )
    .map_err(fehler_von)
}

/// The kind, owner and mode of an open descriptor.
fn art_von(fd: &OwnedFd) -> Result<(FileType, u32, u32, u32), Code> {
    let st = rustix::fs::fstat(fd).map_err(|_| Code::Unsicher)?;
    Ok((
        FileType::from_raw_mode(st.st_mode),
        st.st_uid,
        st.st_gid,
        modus_von(&st),
    ))
}

/// Opens the folders `teile` from `wurzel` down; each, `wurzel` too, must pass the rule of a folder above the default
/// ([`vorgabe::ordner_gut`]).
fn ordner_gehen(wurzel: &Path, teile: &[&OsStr], zweiter: Option<u32>) -> Result<OwnedFd, Code> {
    let mut ordner = rustix::fs::open(
        wurzel,
        OFlags::RDONLY
            .union(OFlags::DIRECTORY)
            .union(OFlags::CLOEXEC),
        Mode::empty(),
    )
    .map_err(|_| Code::Unsicher)?;
    let pruefen = |fd: &OwnedFd, letzter: bool| -> Result<(), Code> {
        let (art, eigner, _, modus) = art_von(fd)?;
        if vorgabe::ordner_gut(art, eigner, modus, zweiter, letzter) {
            Ok(())
        } else {
            Err(Code::Unsicher)
        }
    };
    pruefen(&ordner, teile.is_empty())?;
    for (i, teil) in teile.iter().enumerate() {
        ordner = oeffnen(&ordner, teil, OFlags::DIRECTORY)?;
        pruefen(&ordner, i + 1 == teile.len())?;
    }
    Ok(ordner)
}

/// Reads the file `name` in the open folder `ordner`; `regel` judges kind, owner and mode before a byte is read.
fn datei_lesen(
    ordner: OwnedFd,
    name: &OsStr,
    regel: impl Fn(FileType, u32, u32) -> bool,
) -> Result<Offen, Code> {
    let fd = oeffnen(&ordner, name, OFlags::empty())?;
    let (art, uid, gid, modus) = art_von(&fd)?;
    if !regel(art, uid, modus) {
        return Err(Code::Unsicher);
    }
    let mut bytes = Vec::new();
    File::from(fd)
        .take(DATEI_MAX + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Code::Unsicher)?;
    if bytes.len() as u64 > DATEI_MAX {
        return Err(Code::Unsicher);
    }
    Ok(Offen {
        ordner,
        name: name.to_os_string(),
        bytes,
        uid,
        gid,
        modus,
    })
}

/// Reads a file of root (`lauf.json`, the default, the template) below `wurzel`: the rules of [`vorgabe::lesen_bytes`].
fn root_datei(wurzel: &Path, pfad: &Path, zweiter: Option<u32>) -> Result<Offen, Code> {
    let (ordner_teile, name) = teile(pfad)?;
    let ordner = ordner_gehen(wurzel, &ordner_teile, zweiter)?;
    datei_lesen(ordner, name, |art, eigner, modus| {
        vorgabe::datei_gut(art, eigner, modus, zweiter)
    })
}

/// Reads `lauf.json` with the rules of the default and the reader of `lauf`.
fn konfig_lesen(orte: &Orte) -> Result<Konfig, Code> {
    let datei = root_datei(&orte.wurzel, &orte.konfig, orte.zweiter)?;
    konfig::lesen_text(&datei.bytes).ok_or(Code::Fehlt)
}

/// The form of the name of the person, a part of the path `<daten>/<nutzer>`: `^[a-z_][a-z0-9._-]{0,63}(@[a-z0-9.-]{1,190})?$`
/// (an account of a directory service is `first.last`, possibly with the domain), not `root`. The name has at most one `@`; the
/// first character is never a dot, so the name is neither `.` nor `..` and no part of the path is one.
#[must_use]
pub fn nutzer_form(name: &str) -> bool {
    let (lokal, domaene) = match name.split_once('@') {
        Some((lokal, domaene)) => (lokal, Some(domaene)),
        None => (name, None),
    };
    let mut zeichen = lokal.bytes();
    let erstes_gut = zeichen
        .next()
        .is_some_and(|z| z.is_ascii_lowercase() || z == b'_');
    erstes_gut
        && lokal.len() <= 64
        && zeichen.all(|z| {
            z.is_ascii_lowercase() || z.is_ascii_digit() || matches!(z, b'_' | b'-' | b'.')
        })
        && domaene.is_none_or(|d| {
            (1..=190).contains(&d.len())
                && d.bytes().all(|z| {
                    z.is_ascii_lowercase() || z.is_ascii_digit() || matches!(z, b'-' | b'.')
                })
        })
        && name != "root"
}

/// The user of the package and its uid from `lauf.json`: `einstellungen` is `<daten>/<nutzer>/einstellungen.json` and
/// `sitzungen` is `<daten>/s/<uid>` (postinst step 2a).
///
/// # Errors
/// [`Code::Nutzer`] when either path has another form.
pub fn nutzer_aus(konfig: &Konfig, daten: &Path) -> Result<(String, u32), Code> {
    let name = konfig
        .einstellungen
        .strip_prefix(daten)
        .ok()
        .and_then(|rest| {
            let mut teile = rest.components();
            match (teile.next(), teile.next(), teile.next()) {
                (Some(Component::Normal(n)), Some(Component::Normal(d)), None)
                    if d == KOPIE_NAME =>
                {
                    n.to_str()
                }
                _ => None,
            }
        })
        .filter(|n| nutzer_form(n))
        .ok_or(Code::Nutzer)?;
    let uid = konfig
        .sitzungen
        .strip_prefix(daten.join("s"))
        .ok()
        .and_then(|rest| rest.to_str())
        // decimal digits without a leading zero or sign: the number written back is the same text
        .and_then(|t| t.parse::<u32>().ok().filter(|u| u.to_string() == t))
        .ok_or(Code::Nutzer)?;
    Ok((name.to_string(), uid))
}

/// The choice of the user: `--nutzer` must name the user of `lauf.json`; without it a `SUDO_USER` in the form of postinst
/// step 1 that names another user is a conflict.
///
/// # Errors
/// [`Code::Nutzer`] on a conflict.
pub fn nutzer_waehlen(paket: &str, angabe: Option<&str>, sudo: Option<&str>) -> Result<(), Code> {
    match angabe {
        Some(a) if a == paket => Ok(()),
        Some(_) => Err(Code::Nutzer),
        None => match sudo.filter(|s| nutzer_form(s)) {
            Some(s) if s != paket => Err(Code::Nutzer),
            _ => Ok(()),
        },
    }
}

/// The rule for the folder of the user: a folder owned by `uid` that neither the group nor others may write.
#[must_use]
pub fn nutzerordner_gut(art: FileType, eigner: u32, modus: u32, uid: u32) -> bool {
    art == FileType::Directory && eigner == uid && modus & 0o022 == 0
}

/// The rule for the working copy: a regular file owned by `uid` that neither the group nor others may write.
#[must_use]
pub fn kopie_gut(art: FileType, eigner: u32, modus: u32, uid: u32) -> bool {
    art == FileType::RegularFile && eigner == uid && modus & 0o022 == 0
}

/// The rule for the lock file: a regular file of root (or of the second owner of a test) that neither the group nor others
/// may read or write. A lock file that others may open would let them hold the lock and stop every call of the admin.
#[must_use]
pub fn sperre_gut(art: FileType, eigner: u32, modus: u32, zweiter: Option<u32>) -> bool {
    let fuer_andere = modus & 0o077 != 0;
    vorgabe::datei_gut(art, eigner, modus, zweiter) && !fuer_andere
}

/// The held lock of `setzen` and `erneuern`: the open lock file with its `flock`. It holds as long as the value lives; it is
/// neither `Clone` nor `Copy`. Every function that reads or writes under the lock takes `&Sperre`, so the lock cannot be
/// let go before the last write without the call failing to build.
#[derive(Debug)]
struct Sperre {
    _fd: OwnedFd,
}

/// Takes the exclusive lock of `setzen` and `erneuern`. The folder of [`Orte::sperre`] is opened by the rule of a folder
/// above the default; the lock file in it with `O_CREAT|O_NOFOLLOW` and mode 0600 (a link in its place ends the open, its
/// target is never made or touched), then checked by [`sperre_gut`]. `flock` is tried every [`TAKT`] until
/// [`Orte::frist`] is over.
///
/// # Errors
/// [`Code::Belegt`] when another call holds the lock past the time; [`Code::Unsicher`] for a link, another kind, owner or
/// mode; [`Code::Fehlt`] when the folder is missing; [`Code::Schreiben`] when `flock` fails in another way.
fn sperren(orte: &Orte) -> Result<Sperre, Code> {
    let (ordner_teile, name) = teile(&orte.sperre)?;
    let ordner = ordner_gehen(&orte.wurzel, &ordner_teile, orte.zweiter)?;
    let fd = rustix::fs::openat(
        &ordner,
        name,
        OFlags::RDONLY
            .union(OFlags::CREATE)
            .union(OFlags::NOFOLLOW)
            .union(OFlags::CLOEXEC)
            .union(OFlags::NONBLOCK),
        Mode::from_raw_mode(0o600),
    )
    .map_err(fehler_von)?;
    let (art, eigner, _, modus) = art_von(&fd)?;
    if !sperre_gut(art, eigner, modus, orte.zweiter) {
        return Err(Code::Unsicher);
    }
    let ende = Instant::now() + orte.frist;
    loop {
        // the rest of the time, not a comparison of two instants (as the lock of the folder marks)
        let offen = !ende.saturating_duration_since(Instant::now()).is_zero();
        match rustix::fs::flock(&fd, FlockOperation::NonBlockingLockExclusive) {
            Ok(()) => return Ok(Sperre { _fd: fd }),
            Err(Errno::WOULDBLOCK | Errno::INTR) if offen => std::thread::sleep(TAKT),
            Err(Errno::WOULDBLOCK) => return Err(Code::Belegt),
            Err(_) => return Err(Code::Schreiben),
        }
    }
}

/// Reads the working copy of `nutzer` (uid `uid`) through descriptors: the folders down to `daten` by the rule of the
/// default, then the folder of the user (owned by `uid`, not writable by group or others), then the file (regular, owned
/// by `uid`, not writable by group or others).
fn kopie_lesen(orte: &Orte, nutzer: &str, uid: u32) -> Result<Offen, Code> {
    let ordner_teile = alle_teile(&orte.daten)?;
    let daten = ordner_gehen(&orte.wurzel, &ordner_teile, orte.zweiter)?;
    let ordner = oeffnen(&daten, OsStr::new(nutzer), OFlags::DIRECTORY)?;
    let (art, eigner, _, modus) = art_von(&ordner)?;
    if !nutzerordner_gut(art, eigner, modus, uid) {
        return Err(Code::Unsicher);
    }
    datei_lesen(ordner, OsStr::new(KOPIE_NAME), |art, eigner, modus| {
        kopie_gut(art, eigner, modus, uid)
    })
}

/// The fields of the route `lokal` in the value tree of a settings file.
fn lokal_felder(wert: &mut Wert) -> Option<&mut Vec<(String, Wert)>> {
    route_felder(wert, ROUTE)
}

/// The fields of the route with `schluessel` `route` in the value tree of a settings file.
fn route_felder<'a>(wert: &'a mut Wert, route: &str) -> Option<&'a mut Vec<(String, Wert)>> {
    let Wert::Objekt(felder) = wert else {
        return None;
    };
    let (_, Wert::Liste(routen)) = felder.iter_mut().find(|(n, _)| n == "routen")? else {
        return None;
    };
    routen.iter_mut().find_map(|r| match r {
        Wert::Objekt(f) if json::feld(f, "schluessel") == Some(&Wert::Text(route.into())) => {
            Some(f)
        }
        _ => None,
    })
}

/// `ziel` and `modell` of the route `lokal` as written in the file: `ziel` is a text, `modell` is a text or absent (contract 2,
/// stage 18: a route of kind `lokal` may carry `ziel` without `modell`). A `modell` that is no text gives `None`.
#[must_use]
pub fn lokal_werte(bytes: &[u8]) -> Option<(String, Option<String>)> {
    let mut wert = json::lesen(bytes).ok()?;
    let felder = lokal_felder(&mut wert)?;
    let Some(Wert::Text(z)) = json::feld(felder, "ziel") else {
        return None;
    };
    match json::feld(felder, "modell") {
        Some(Wert::Text(m)) => Some((z.clone(), Some(m.clone()))),
        None => Some((z.clone(), None)),
        Some(_) => None,
    }
}

/// The fixed text that `zeigen` and the journal line print for a route without `modell`. Its brackets are no character of a
/// model name (contract 2, stage 23), so it cannot be taken for one.
pub const KEIN_MODELL: &str = "(kein)";

/// The model as the lines of `zeigen` and of the journal show it: the name, or [`KEIN_MODELL`].
fn modell_text(modell: Option<&str>) -> &str {
    modell.unwrap_or(KEIN_MODELL)
}

/// The text `text` with field `feld` of the route `lokal` set to `neu`, and nothing else changed: each place of the old
/// value is tried, and exactly one must give the old value tree with only this field changed. A field that the route does
/// not carry is not added (only the bytes of an old value change): that ends with [`Code::Fehlt`].
fn feld_ersetzt(text: &[u8], feld: &str, neu: &str) -> Result<Vec<u8>, Code> {
    let mut wert = json::lesen(text).map_err(|_| Code::Fehlt)?;
    let felder = lokal_felder(&mut wert).ok_or(Code::Fehlt)?;
    let Some((_, Wert::Text(alt))) = felder.iter_mut().find(|(n, _)| n == feld) else {
        return Err(Code::Fehlt);
    };
    if alt == neu {
        return Ok(text.to_vec());
    }
    let muster = json::text_schreiben(alt);
    *alt = neu.to_string();
    let ersatz = json::text_schreiben(neu);
    let muster = muster.as_bytes();
    let mut treffer = Vec::new();
    for start in 0..text.len() {
        if text[start..].starts_with(muster) {
            let mut kandidat = text[..start].to_vec();
            kandidat.extend_from_slice(ersatz.as_bytes());
            kandidat.extend_from_slice(&text[start + muster.len()..]);
            if json::lesen(&kandidat).as_ref() == Ok(&wert) {
                treffer.push(kandidat);
            }
        }
    }
    if treffer.len() == 1 {
        Ok(treffer.remove(0))
    } else {
        Err(Code::Fehlt)
    }
}

/// The text `text` with `ziel` and, when given, `modell` of the route `lokal` set.
///
/// # Errors
/// [`Code::Fehlt`] when the file is no JSON, has no route `lokal` with `ziel` as text (and with `modell` as text, when one is
/// given: a route without `modell` takes none), or the old value cannot be found at exactly one place.
pub fn ersetzt(text: &[u8], ziel: &str, modell: Option<&str>) -> Result<Vec<u8>, Code> {
    let text = feld_ersetzt(text, "ziel", ziel)?;
    match modell {
        Some(m) => feld_ersetzt(&text, "modell", m),
        None => Ok(text),
    }
}

/// The text `text` without the field `feld` (with the text value `alt`) of the route `route`, and nothing else changed: the
/// field goes with the comma before it and the whitespace between. Each place of the field is tried, and exactly one must
/// give the old value tree without this field. A field without a comma before it (the first of its object) is not found.
fn feld_entfernt(text: &[u8], route: &str, feld: &str, alt: &str) -> Result<Vec<u8>, Code> {
    let mut wert = json::lesen(text).map_err(|_| Code::Fehlt)?;
    let felder = route_felder(&mut wert, route).ok_or(Code::Fehlt)?;
    let Some(i) = felder
        .iter()
        .position(|(n, w)| n == feld && *w == Wert::Text(alt.into()))
    else {
        return Err(Code::Fehlt);
    };
    felder.remove(i);
    let schluessel = json::text_schreiben(feld);
    let wert_text = json::text_schreiben(alt);
    let leer = |z: &u8| matches!(z, b' ' | b'\t' | b'\n' | b'\r');
    let mut treffer = Vec::new();
    for start in 0..text.len() {
        if !text[start..].starts_with(schluessel.as_bytes()) {
            continue;
        }
        let rest = &text[start + schluessel.len()..];
        let rest = &rest[rest.iter().take_while(|z| leer(z)).count()..];
        let Some(rest) = rest.strip_prefix(b":") else {
            continue;
        };
        let rest = &rest[rest.iter().take_while(|z| leer(z)).count()..];
        if !rest.starts_with(wert_text.as_bytes()) {
            continue;
        }
        let ende = text.len() - rest.len() + wert_text.len();
        let davor = text[..start].iter().rev().take_while(|z| leer(z)).count();
        let Some(komma) = (start - davor).checked_sub(1) else {
            continue;
        };
        if text[komma] != b',' {
            continue;
        }
        let mut kandidat = text[..komma].to_vec();
        kandidat.extend_from_slice(&text[ende..]);
        if json::lesen(&kandidat).as_ref() == Ok(&wert) {
            treffer.push(kandidat);
        }
    }
    if treffer.len() == 1 {
        Ok(treffer.remove(0))
    } else {
        Err(Code::Fehlt)
    }
}

/// The template `vorlage` with `ziel` of the route `lokal` set and without its `modell`, for an old default that carries no
/// model: `erneuern` takes over what the old default says, and a model that only the template carries would make the
/// working copy (without one) deviate from the new default. `None` when the template cannot give that (the field is the
/// first of its object, or not at exactly one place): the template then comes alone.
fn ohne_modell_ersetzt(vorlage: &[u8], ziel: &str) -> Option<Vec<u8>> {
    let neu = ersetzt(vorlage, ziel, None).ok()?;
    match lokal_werte(&neu)?.1 {
        None => Some(neu),
        Some(m) => feld_entfernt(&neu, ROUTE, "modell", &m).ok(),
    }
}

/// The new working copy without the old fixed model, or `None` when the situation is another one (decision of the orchestrator,
/// 29.11.2026). Only when the route [`ALT_ROUTE`] of the default carries no `modell` and that of the working copy carries
/// exactly [`ALTMODELL`]: then only this field goes, and the new copy must pass the check of `lauf` against the default.
/// Any other model stays, someone set it.
///
/// # Errors
/// [`Code::Fehlt`] when a file breaks contract 2 or the field is not at exactly one place with a comma before it;
/// [`Code::Form`] when the default carries a model with `auto`; [`Code::Abweichend`] when the new copy still deviates.
pub fn ohne_altmodell(vorgabe_text: &[u8], kopie_text: &[u8]) -> Result<Option<Vec<u8>>, Code> {
    let ev = einstellungen::lesen(vorgabe_text).map_err(|_| Code::Fehlt)?;
    let ek = einstellungen::lesen(kopie_text).map_err(|_| Code::Fehlt)?;
    let vorgabe_ohne = ev.route(ALT_ROUTE).is_some_and(|r| r.modell().is_none());
    let kopie_alt = ek.route(ALT_ROUTE).and_then(|r| r.modell()) == Some(ALTMODELL);
    if !vorgabe_ohne || !kopie_alt {
        return Ok(None);
    }
    let neu = feld_entfernt(kopie_text, ALT_ROUTE, "modell", ALTMODELL)?;
    let en = einstellungen::lesen(&neu).map_err(|_| Code::Fehlt)?;
    match vorgabe::pruefen(&ev, &en) {
        Ok(()) => Ok(Some(neu)),
        Err(Fehler::VorgabeKaputt) => Err(Code::Form),
        Err(_) => Err(Code::Abweichend),
    }
}

/// Reads a settings file of contract 2 that has a route `lokal` of kind `lokal`.
fn mit_lokal(bytes: &[u8]) -> Result<Einstellungen, Code> {
    let e = einstellungen::lesen(bytes).map_err(|_| Code::Fehlt)?;
    match e.route(ROUTE) {
        Some(r) if r.art() == Routenart::Lokal => Ok(e),
        _ => Err(Code::Fehlt),
    }
}

/// The new content of both files and the check of `lauf` on it.
///
/// # Errors
/// [`Code::Fehlt`] as [`ersetzt`]; [`Code::Form`] when a new file breaks contract 2 or the default carries a model with
/// `auto`; [`Code::Abweichend`] when the new working copy does not pass the check against the new default.
pub fn neu_bilden(
    vorgabe_alt: &[u8],
    kopie_alt: &[u8],
    ziel: &str,
    modell: Option<&str>,
) -> Result<(Vec<u8>, Vec<u8>), Code> {
    mit_lokal(vorgabe_alt)?;
    mit_lokal(kopie_alt)?;
    let vorgabe_neu = ersetzt(vorgabe_alt, ziel, modell)?;
    let kopie_neu = ersetzt(kopie_alt, ziel, modell)?;
    let ev = mit_lokal(&vorgabe_neu).map_err(|_| Code::Form)?;
    let ek = mit_lokal(&kopie_neu).map_err(|_| Code::Form)?;
    match vorgabe::pruefen(&ev, &ek) {
        Ok(()) => Ok((vorgabe_neu, kopie_neu)),
        Err(Fehler::VorgabeKaputt) => Err(Code::Form),
        Err(_) => Err(Code::Abweichend),
    }
}

/// A temporary name next to `name`, unique for this process.
fn temp_name(name: &OsStr) -> OsString {
    let mut t = OsString::from(".");
    t.push(name);
    t.push(format!(".gateway-{}", std::process::id()));
    t
}

/// Writes `inhalt` into a new temporary file in the open folder with owner, group and mode, and syncs it.
fn temp_schreiben(
    ordner: &OwnedFd,
    name: &OsStr,
    inhalt: &[u8],
    eigner: (u32, u32),
    modus: u32,
) -> Result<OsString, Code> {
    let tmp = temp_name(name);
    let fd = rustix::fs::openat(
        ordner,
        tmp.as_os_str(),
        OFlags::WRONLY
            .union(OFlags::CREATE)
            .union(OFlags::EXCL)
            .union(OFlags::NOFOLLOW)
            .union(OFlags::CLOEXEC),
        Mode::from_raw_mode(0o600),
    )
    .map_err(|_| Code::Schreiben)?;
    let mut datei = File::from(fd);
    let gut = datei.write_all(inhalt).is_ok()
        && std::os::unix::fs::fchown(&datei, Some(eigner.0), Some(eigner.1)).is_ok()
        && datei
            .set_permissions(std::fs::Permissions::from_mode(modus & 0o7777))
            .is_ok()
        && datei.sync_all().is_ok();
    if gut {
        Ok(tmp)
    } else {
        weg(ordner, &tmp);
        Err(Code::Schreiben)
    }
}

fn weg(ordner: &OwnedFd, tmp: &OsStr) {
    let _ = rustix::fs::unlinkat(ordner, tmp, AtFlags::empty());
}

/// Moves the temporary file onto its name in the same open folder and syncs the folder.
fn umbenennen(ordner: &OwnedFd, tmp: &OsStr, name: &OsStr) -> Result<(), Code> {
    rustix::fs::renameat(ordner, tmp, ordner, name).map_err(|_| Code::Schreiben)?;
    let _ = rustix::fs::fsync(ordner);
    Ok(())
}

/// Writes the new default and the new working copy (only those whose bytes change): default first, then the working copy;
/// when the second fails, the old default comes back. Only under the lock.
fn paar_schreiben(
    _sperre: &Sperre,
    vorgabe_alt: &Offen,
    vorgabe_neu: &[u8],
    kopie_alt: &Offen,
    kopie_neu: &[u8],
) -> Result<(), Code> {
    let v_aendern = vorgabe_neu != vorgabe_alt.bytes.as_slice();
    let k_aendern = kopie_neu != kopie_alt.bytes.as_slice();
    let tmp_v = if v_aendern {
        Some(temp_schreiben(
            &vorgabe_alt.ordner,
            &vorgabe_alt.name,
            vorgabe_neu,
            (vorgabe_alt.uid, vorgabe_alt.gid),
            vorgabe_alt.modus,
        )?)
    } else {
        None
    };
    let tmp_k = if k_aendern {
        match temp_schreiben(
            &kopie_alt.ordner,
            &kopie_alt.name,
            kopie_neu,
            (kopie_alt.uid, kopie_alt.gid),
            kopie_alt.modus,
        ) {
            Ok(t) => Some(t),
            Err(c) => {
                if let Some(t) = &tmp_v {
                    weg(&vorgabe_alt.ordner, t);
                }
                return Err(c);
            }
        }
    } else {
        None
    };
    if let Some(t) = &tmp_v
        && let Err(c) = umbenennen(&vorgabe_alt.ordner, t, &vorgabe_alt.name)
    {
        weg(&vorgabe_alt.ordner, t);
        if let Some(tk) = &tmp_k {
            weg(&kopie_alt.ordner, tk);
        }
        return Err(c);
    }
    if let Some(tk) = &tmp_k
        && umbenennen(&kopie_alt.ordner, tk, &kopie_alt.name).is_err()
    {
        weg(&kopie_alt.ordner, tk);
        if tmp_v.is_none() {
            return Err(Code::Schreiben);
        }
        let zurueck = temp_schreiben(
            &vorgabe_alt.ordner,
            &vorgabe_alt.name,
            &vorgabe_alt.bytes,
            (vorgabe_alt.uid, vorgabe_alt.gid),
            vorgabe_alt.modus,
        )
        .and_then(|t| {
            umbenennen(&vorgabe_alt.ordner, &t, &vorgabe_alt.name).inspect_err(|_| {
                weg(&vorgabe_alt.ordner, &t);
            })
        });
        return Err(if zurueck.is_ok() {
            Code::Schreiben
        } else {
            Code::Halb
        });
    }
    Ok(())
}

/// The command `setzen`: target (and model) of the route `lokal` in the default and in the working copy of the user of
/// `lauf.json`, both the same. The caller checks root first. The lock ([`sperren`]) comes before the first read and holds
/// until the end of the call.
///
/// # Errors
/// The codes of [`Code`].
pub fn setzen(
    orte: &Orte,
    angabe: Option<&str>,
    sudo: Option<&str>,
    ziel: &str,
    modell: Option<&str>,
) -> Result<Ausgang, Code> {
    let sperre = sperren(orte)?;
    setzen_gesperrt(&sperre, orte, angabe, sudo, ziel, modell)
}

/// `setzen` under the lock: every read and the write.
fn setzen_gesperrt(
    sperre: &Sperre,
    orte: &Orte,
    angabe: Option<&str>,
    sudo: Option<&str>,
    ziel: &str,
    modell: Option<&str>,
) -> Result<Ausgang, Code> {
    let konfig = konfig_lesen(orte)?;
    let (nutzer, uid) = nutzer_aus(&konfig, &orte.daten)?;
    nutzer_waehlen(&nutzer, angabe, sudo)?;
    let vorgabe_alt = root_datei(&orte.wurzel, &orte.vorgabe, orte.zweiter)?;
    let kopie_alt = kopie_lesen(orte, &nutzer, uid)?;
    let (vorgabe_neu, kopie_neu) = neu_bilden(&vorgabe_alt.bytes, &kopie_alt.bytes, ziel, modell)?;
    if vorgabe_neu == vorgabe_alt.bytes && kopie_neu == kopie_alt.bytes {
        return Ok(Ausgang::Unveraendert);
    }
    let (ziel_alt, modell_alt) = lokal_werte(&vorgabe_alt.bytes).ok_or(Code::Fehlt)?;
    paar_schreiben(sperre, &vorgabe_alt, &vorgabe_neu, &kopie_alt, &kopie_neu)?;
    Ok(Ausgang::Gesetzt {
        ziel_alt,
        modell_alt,
    })
}

/// The name of the secret of the personal key of the gateway at the holder, and the `schluessel` of the target in `halter.json`
/// (holder contract, note on the key of the gateway).
pub const HALTER_SCHLUESSEL: &str = "anmeldung.gateway";

/// The file of the holder next to the default: `/etc/werkbank/halter.json` in the delivered build.
const HALTER_NAME: &str = "halter.json";

/// The unit of the holder in the user manager of a person.
const HALTER_EINHEIT: &str = "wb-halter.service";

/// The rules of the target of the gateway: exactly these two, in this order.
const HALTER_PFADE: [&str; 2] = ["GET /v1/models", "POST /v1/chat/completions"];

/// How long one call of `loginctl` or `systemctl` may run before it is ended.
const NEUSTART_FRIST: Duration = Duration::from_secs(20);

/// The longest output of `loginctl list-users` that is read.
const LISTE_MAX: usize = 65_536;

/// The part of the target of the route `lokal` that `halter.json` needs: host, port and the path before `/v1`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GatewayZiel {
    /// The host, in the form of a name of the holder (`^[a-z0-9][a-z0-9._-]{0,63}$`); it is also the name of the target.
    pub host: String,
    /// The port.
    pub port: u16,
    /// The path before `/v1`, empty when there is none.
    pub praefix: String,
}

/// The form of a name of a target of the holder: `^[a-z0-9][a-z0-9._-]{0,63}$`.
fn ist_kennung(text: &str) -> bool {
    let mut zeichen = text.bytes();
    zeichen
        .next()
        .is_some_and(|z| z.is_ascii_lowercase() || z.is_ascii_digit())
        && text.len() <= 64
        && zeichen.all(|z| {
            z.is_ascii_lowercase() || z.is_ascii_digit() || matches!(z, b'.' | b'_' | b'-')
        })
}

/// The target of the gateway in a settings file: the `ziel` of the route `lokal`, when it is `https` and its host is a name
/// of the holder. `None` for `http` (the route of the loopback) and for a host that is no name of the holder: the holder then
/// has no target for the gateway.
#[must_use]
pub fn gateway_ziel(bytes: &[u8]) -> Option<GatewayZiel> {
    let e = mit_lokal(bytes).ok()?;
    let ziel = e.route(ROUTE)?.ziel()?;
    if ziel.schema() != Schema::Https || !ist_kennung(ziel.host()) {
        return None;
    }
    Some(GatewayZiel {
        host: ziel.host().to_owned(),
        port: ziel.port(),
        praefix: ziel.pfad().strip_suffix("/v1")?.to_owned(),
    })
}

/// The value as canonical JSON (RFC 8785) for the texts that `halter.json` holds: keys sorted by their UTF-16 units, no blanks.
/// A number stays as it was read.
fn kanonisch(wert: &Wert, aus: &mut String) {
    match wert {
        Wert::Null => aus.push_str("null"),
        Wert::Bool(b) => aus.push_str(if *b { "true" } else { "false" }),
        Wert::Ganzzahl(z) | Wert::Kommazahl(z) => aus.push_str(z),
        Wert::Text(t) => aus.push_str(&json::text_schreiben(t)),
        Wert::Liste(liste) => {
            aus.push('[');
            for (i, w) in liste.iter().enumerate() {
                if i > 0 {
                    aus.push(',');
                }
                kanonisch(w, aus);
            }
            aus.push(']');
        }
        Wert::Objekt(felder) => {
            let mut sortiert: Vec<&(String, Wert)> = felder.iter().collect();
            sortiert.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
            aus.push('{');
            for (i, (name, w)) in sortiert.into_iter().enumerate() {
                if i > 0 {
                    aus.push(',');
                }
                aus.push_str(&json::text_schreiben(name));
                aus.push(':');
                kanonisch(w, aus);
            }
            aus.push('}');
        }
    }
}

/// The target of the gateway as the value that `halter.json` holds (holder contract, note on the key of the gateway).
fn halter_eintrag(ziel: &GatewayZiel) -> Wert {
    let text = |t: &str| Wert::Text(t.to_owned());
    Wert::Objekt(vec![
        ("host".to_owned(), text(&ziel.host)),
        ("kopf".to_owned(), text("authorization")),
        (
            "pfade".to_owned(),
            Wert::Liste(HALTER_PFADE.iter().map(|p| text(p)).collect()),
        ),
        ("port".to_owned(), Wert::Ganzzahl(ziel.port.to_string())),
        ("praefix".to_owned(), text(&ziel.praefix)),
        ("schluessel".to_owned(), text(HALTER_SCHLUESSEL)),
        ("tls".to_owned(), Wert::Bool(true)),
        ("vorsatz".to_owned(), text("Bearer ")),
    ])
}

/// The new text of `halter.json`: every target whose `schluessel` is [`HALTER_SCHLUESSEL`] goes, then `ziel` comes as the
/// target named by its host. Nothing else changes (accounts, roles and the targets of the clouds stay as they are). A name that
/// a target of another key already carries leaves the target out. Returns the text (canonical, with the line feed) and whether
/// the target of the gateway stands in it.
///
/// # Errors
/// [`Code::Halter`] when `alt` is no JSON of the contract form or has no object `ziele`.
pub fn halter_neu(alt: &[u8], ziel: Option<&GatewayZiel>) -> Result<(Vec<u8>, bool), Code> {
    let mut wert = json::lesen(alt).map_err(|_| Code::Halter)?;
    let Wert::Objekt(felder) = &mut wert else {
        return Err(Code::Halter);
    };
    let Some((_, Wert::Objekt(ziele))) = felder.iter_mut().find(|(n, _)| n == "ziele") else {
        return Err(Code::Halter);
    };
    ziele.retain(|(_, w)| match w {
        Wert::Objekt(f) => {
            json::feld(f, "schluessel") != Some(&Wert::Text(HALTER_SCHLUESSEL.into()))
        }
        _ => true,
    });
    let mut gesetzt = false;
    if let Some(z) = ziel
        && !ziele.iter().any(|(n, _)| *n == z.host)
    {
        ziele.push((z.host.clone(), halter_eintrag(z)));
        gesetzt = true;
    }
    let mut text = String::new();
    kanonisch(&wert, &mut text);
    text.push('\n');
    Ok((text.into_bytes(), gesetzt))
}

/// What the restart of the holders did: one `try-restart` per person with a running user manager.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Neustart {
    /// The calls of `systemctl ... try-restart` that ended with 0.
    pub gut: usize,
    /// The calls that failed or ran past [`NEUSTART_FRIST`].
    pub gescheitert: usize,
}

/// What `setzen` did with `halter.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Halter {
    /// There is no `halter.json` (no holder was set up): nothing to bring along.
    Fehlt,
    /// The file held the right content already; `ziel` tells whether the target of the gateway stands in it.
    Unveraendert {
        /// The target of the gateway stands in the file.
        ziel: bool,
    },
    /// The file was written anew and the holders were restarted.
    Geschrieben {
        /// The target of the gateway stands in the file.
        ziel: bool,
        /// The restarts.
        neustart: Neustart,
    },
}

/// Runs `programm` with `args` (empty environment, no input) and waits at most [`NEUSTART_FRIST`]. `Some((ok, ausgabe))` when it
/// ended in time; `None` when it could not start or was killed after the time.
fn kind_laufen(programm: &Path, args: &[&str]) -> Option<(bool, Vec<u8>)> {
    use std::process::{Command, Stdio};
    let mut kind = Command::new(programm)
        .args(args)
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut ausgabe = kind.stdout.take()?;
    let leser = std::thread::spawn(move || {
        let mut puffer = Vec::new();
        let _ = (&mut ausgabe)
            .take(LISTE_MAX as u64)
            .read_to_end(&mut puffer);
        puffer
    });
    let ende = Instant::now() + NEUSTART_FRIST;
    let status = loop {
        match kind.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) if Instant::now() < ende => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = kind.kill();
                let _ = kind.wait();
                break None;
            }
        }
    };
    let puffer = leser.join().unwrap_or_default();
    status.map(|s| (s.success(), puffer))
}

/// The people with a running user manager, from `loginctl list-users` (columns uid and name) and the file `passwd`: a name that
/// has the form of postinst step 1 ([`nutzer_form`], at most 32 bytes), a uid above 0, and the same pair in `passwd`.
fn nutzer_mit_manager(orte: &Orte, loginctl: &Path, systemctl: &Path) -> Vec<(String, u32)> {
    let Some((true, liste)) = kind_laufen(loginctl, &["list-users", "--no-legend", "--no-pager"])
    else {
        return Vec::new();
    };
    let passwd = std::fs::read_to_string(orte.wurzel.join("etc/passwd")).unwrap_or_default();
    let mut aus: Vec<(String, u32)> = Vec::new();
    for zeile in String::from_utf8_lossy(&liste).lines() {
        let mut spalten = zeile.split_whitespace();
        let (Some(uid), Some(name)) = (spalten.next(), spalten.next()) else {
            continue;
        };
        let Some(uid) = uid
            .parse::<u32>()
            .ok()
            .filter(|u| *u > 0 && u.to_string() == uid)
        else {
            continue;
        };
        let im_passwd = passwd.lines().any(|p| {
            let mut f = p.split(':');
            f.next() == Some(name) && f.nth(1).and_then(|u| u.parse::<u32>().ok()) == Some(uid)
        });
        let einheit = format!("user@{uid}.service");
        if nutzer_form(name)
            && name.len() <= 32
            && im_passwd
            && !aus.iter().any(|(n, _)| n == name)
            && kind_laufen(systemctl, &["is-active", "--quiet", &einheit]).is_some_and(|(ok, _)| ok)
        {
            aus.push((name.to_owned(), uid));
        }
    }
    aus
}

/// `try-restart` of the holder of every person with a running user manager, so that the holder reads `halter.json` anew
/// (`try-restart` never starts a stopped unit). In the delivered build the programs are `/usr/bin/loginctl` and
/// `/usr/bin/systemctl`; below another [`Orte::wurzel`] (the tests) they are the files `usr/bin/loginctl` and `usr/bin/systemctl`
/// below it, and without them nothing is restarted.
fn neustarten(orte: &Orte) -> Neustart {
    let unter = |name: &str| orte.wurzel.join("usr/bin").join(name);
    let (loginctl, systemctl) = (unter("loginctl"), unter("systemctl"));
    let mut neustart = Neustart::default();
    if !loginctl.is_file() || !systemctl.is_file() {
        return neustart;
    }
    for (name, _) in nutzer_mit_manager(orte, &loginctl, &systemctl) {
        let maschine = format!("--machine={name}@");
        let args = ["--user", maschine.as_str(), "try-restart", HALTER_EINHEIT];
        if kind_laufen(&systemctl, &args).is_some_and(|(ok, _)| ok) {
            neustart.gut += 1;
        } else {
            neustart.gescheitert += 1;
        }
    }
    neustart
}

/// Brings `halter.json` (next to the default) in line with the default: the target of the gateway from the route `lokal`.
/// The file is rewritten only when its text changes, atomically in its folder (owner and mode as before); then the holders
/// restart. Only under the lock.
fn halter_gesperrt(_sperre: &Sperre, orte: &Orte) -> Result<Halter, Code> {
    let vorgabe =
        root_datei(&orte.wurzel, &orte.vorgabe, orte.zweiter).map_err(|_| Code::Halter)?;
    let ziel = gateway_ziel(&vorgabe.bytes);
    let pfad = orte.vorgabe.with_file_name(HALTER_NAME);
    let alt = match root_datei(&orte.wurzel, &pfad, orte.zweiter) {
        Ok(o) => o,
        Err(Code::Fehlt) => return Ok(Halter::Fehlt),
        Err(_) => return Err(Code::Halter),
    };
    let (neu, gesetzt) = halter_neu(&alt.bytes, ziel.as_ref())?;
    if neu == alt.bytes {
        return Ok(Halter::Unveraendert { ziel: gesetzt });
    }
    let tmp = temp_schreiben(&alt.ordner, &alt.name, &neu, (alt.uid, alt.gid), alt.modus)
        .map_err(|_| Code::Halter)?;
    umbenennen(&alt.ordner, &tmp, &alt.name).map_err(|_| {
        weg(&alt.ordner, &tmp);
        Code::Halter
    })?;
    Ok(Halter::Geschrieben {
        ziel: gesetzt,
        neustart: neustarten(orte),
    })
}

/// `setzen` and then `halter.json`, under one lock: the default and the working copy first, then the target of the gateway in
/// `halter.json` and the restart of the holders.
///
/// # Errors
/// The codes of [`setzen`]; [`Code::Halter`] when the two files are set but `halter.json` could not be brought along.
pub fn setzen_mit_halter(
    orte: &Orte,
    angabe: Option<&str>,
    sudo: Option<&str>,
    ziel: &str,
    modell: Option<&str>,
) -> Result<(Ausgang, Halter), Code> {
    let sperre = sperren(orte)?;
    let ausgang = setzen_gesperrt(&sperre, orte, angabe, sudo, ziel, modell)?;
    let halter = halter_gesperrt(&sperre, orte)?;
    Ok((ausgang, halter))
}

/// What `zeigen` reads: target and model of the route `lokal` in the default and in the working copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stand {
    /// Target and model of the default (`None`: the route carries no model).
    pub vorgabe: (String, Option<String>),
    /// Target and model of the working copy (`None`: the route carries no model).
    pub kopie: (String, Option<String>),
}

/// The command `zeigen`: reads only.
///
/// # Errors
/// [`Code::Fehlt`], [`Code::Nutzer`] or [`Code::Unsicher`] as [`setzen`].
pub fn zeigen(orte: &Orte) -> Result<Stand, Code> {
    let konfig = konfig_lesen(orte)?;
    let (nutzer, uid) = nutzer_aus(&konfig, &orte.daten)?;
    let v = root_datei(&orte.wurzel, &orte.vorgabe, orte.zweiter)?;
    let k = kopie_lesen(orte, &nutzer, uid)?;
    mit_lokal(&v.bytes)?;
    mit_lokal(&k.bytes)?;
    Ok(Stand {
        vorgabe: lokal_werte(&v.bytes).ok_or(Code::Fehlt)?,
        kopie: lokal_werte(&k.bytes).ok_or(Code::Fehlt)?,
    })
}

/// What `erneuern` did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Erneuert {
    /// The template with target and model of the old default.
    Uebernommen,
    /// The template alone: there was no old default, or its values did not fit the template.
    Vorlage,
    /// The default stood so already.
    Unveraendert,
}

/// The command `erneuern` (postinst step 2d): writes the template as the default and keeps target and model of the route
/// `lokal` of the old default, when it has valid ones that the template takes. Under the lock of `setzen` ([`sperren`]).
///
/// # Errors
/// [`Code::Fehlt`] when the template is missing or broken; [`Code::Unsicher`] when the template, the old default, the lock
/// file or a folder above breaks the rules; [`Code::Schreiben`] when writing fails; [`Code::Belegt`] when another call
/// holds the lock.
pub fn erneuern(orte: &Orte) -> Result<Erneuert, Code> {
    let sperre = sperren(orte)?;
    erneuern_gesperrt(&sperre, orte)
}

/// Writes `neu` as the default `name` in the open folder (`root:root` 0644 in the delivered build). Only under the lock.
fn vorgabe_ersetzen(
    _sperre: &Sperre,
    ordner: &OwnedFd,
    name: &OsStr,
    neu: &[u8],
    eigner: (u32, u32),
) -> Result<(), Code> {
    let tmp = temp_schreiben(ordner, name, neu, eigner, 0o644)?;
    umbenennen(ordner, &tmp, name).inspect_err(|_| weg(ordner, &tmp))
}

/// `erneuern` under the lock: the read of the template and the old default, and the write.
fn erneuern_gesperrt(sperre: &Sperre, orte: &Orte) -> Result<Erneuert, Code> {
    let vorlage = root_datei(&orte.wurzel, &orte.vorlage, orte.zweiter)?;
    mit_lokal(&vorlage.bytes)?;
    let (ordner_teile, name) = teile(&orte.vorgabe)?;
    let ordner = ordner_gehen(&orte.wurzel, &ordner_teile, orte.zweiter)?;
    let alt = match datei_lesen(ordner, name, |art, eigner, modus| {
        vorgabe::datei_gut(art, eigner, modus, orte.zweiter)
    }) {
        Ok(o) => Some(o),
        Err(Code::Fehlt) => None,
        Err(c) => return Err(c),
    };
    let werte = alt
        .as_ref()
        .filter(|o| mit_lokal(&o.bytes).is_ok())
        .and_then(|o| lokal_werte(&o.bytes));
    let uebernommen = werte.and_then(|(z, m)| {
        let neu = match m {
            Some(m) => ersetzt(&vorlage.bytes, &z, Some(&m)).ok()?,
            None => ohne_modell_ersetzt(&vorlage.bytes, &z)?,
        };
        let e = mit_lokal(&neu).ok()?;
        let ohne_auto = !e
            .routen()
            .iter()
            .any(|r| r.modell().is_some_and(modellwahl::fuehrt_auto));
        ohne_auto.then_some(neu)
    });
    let (neu, art) = match uebernommen {
        Some(n) => (n, Erneuert::Uebernommen),
        None => (vorlage.bytes.clone(), Erneuert::Vorlage),
    };
    match alt {
        Some(o) if o.bytes == neu => Ok(Erneuert::Unveraendert),
        Some(o) => {
            vorgabe_ersetzen(sperre, &o.ordner, &o.name, &neu, orte.neu_eigner)?;
            Ok(art)
        }
        None => {
            let ordner = ordner_gehen(&orte.wurzel, &ordner_teile, orte.zweiter)?;
            vorgabe_ersetzen(sperre, &ordner, name, &neu, orte.neu_eigner)?;
            Ok(art)
        }
    }
}

/// What `raeumen` did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Geraeumt {
    /// The field `modell` of the route [`ALT_ROUTE`] is out of the working copy.
    Entfernt,
    /// Another situation: nothing written.
    Belassen,
}

/// The command `raeumen` (postinst after step 2d, only at an upgrade; decision of the orchestrator, 29.11.2026): takes the old
/// fixed model of the route [`ALT_ROUTE`] out of the working copy of the user of `lauf.json` ([`ohne_altmodell`]). Under the
/// lock of `setzen` ([`sperren`]), through descriptors, with owner, group and mode of the old file. The caller checks root
/// first.
///
/// # Errors
/// The codes of [`Code`]; every code means: nothing written.
pub fn raeumen(orte: &Orte, sudo: Option<&str>) -> Result<Geraeumt, Code> {
    let sperre = sperren(orte)?;
    raeumen_gesperrt(&sperre, orte, sudo)
}

/// `raeumen` under the lock: every read and the write.
fn raeumen_gesperrt(sperre: &Sperre, orte: &Orte, sudo: Option<&str>) -> Result<Geraeumt, Code> {
    let konfig = konfig_lesen(orte)?;
    let (nutzer, uid) = nutzer_aus(&konfig, &orte.daten)?;
    nutzer_waehlen(&nutzer, None, sudo)?;
    let v = root_datei(&orte.wurzel, &orte.vorgabe, orte.zweiter)?;
    let k = kopie_lesen(orte, &nutzer, uid)?;
    match ohne_altmodell(&v.bytes, &k.bytes)? {
        Some(neu) => {
            kopie_ersetzen(sperre, &k, &neu)?;
            Ok(Geraeumt::Entfernt)
        }
        None => Ok(Geraeumt::Belassen),
    }
}

/// Writes `neu` as the working copy `alt` in its open folder, with its owner, group and mode. Only under the lock.
fn kopie_ersetzen(_sperre: &Sperre, alt: &Offen, neu: &[u8]) -> Result<(), Code> {
    let tmp = temp_schreiben(&alt.ordner, &alt.name, neu, (alt.uid, alt.gid), alt.modus)?;
    umbenennen(&alt.ordner, &tmp, &alt.name).inspect_err(|_| weg(&alt.ordner, &tmp))
}

/// The line of `setzen` about `halter.json`; empty when there is no file. No path, no key, no content.
fn halter_text(halter: Halter) -> String {
    let ziel = |gesetzt: bool| {
        if gesetzt {
            "Ziel gateway steht drin"
        } else {
            "kein Ziel gateway"
        }
    };
    match halter {
        Halter::Fehlt => String::new(),
        Halter::Unveraendert { ziel: z } => {
            format!("werkbank-gateway: halter.json unveraendert ({})\n", ziel(z))
        }
        Halter::Geschrieben { ziel: z, neustart } => format!(
            "werkbank-gateway: halter.json nachgezogen ({}); Halter neu gestartet: {}, gescheitert: {}\n",
            ziel(z),
            neustart.gut,
            neustart.gescheitert
        ),
    }
}

/// One call of the command: `args` without the program name, `euid` the effective uid, `sudo` the value of `SUDO_USER`.
/// Usage (64) comes before the check of root (77), as with `werkbank-ca-zulassung`; `zeigen` needs no root and takes no
/// lock. The text goes
/// to standard output, also with a code: `zeigen` prints its four lines when the pairs differ (78).
pub fn befehl(
    args: &[OsString],
    orte: &Orte,
    euid: u32,
    sudo: Option<&str>,
) -> (String, Result<(), Code>) {
    let mut text = String::new();
    let ergebnis = befehl_text(args, orte, euid, sudo, &mut text);
    (text, ergebnis)
}

fn befehl_text(
    args: &[OsString],
    orte: &Orte,
    euid: u32,
    sudo: Option<&str>,
    aus: &mut String,
) -> Result<(), Code> {
    let texte: Vec<&str> = args
        .iter()
        .map(|a| a.to_str().ok_or(Code::Aufruf))
        .collect::<Result<_, _>>()?;
    match texte.as_slice() {
        ["zeigen"] => {
            let s = zeigen(orte)?;
            *aus = format!(
                "vorgabe ziel {}\nvorgabe modell {}\narbeitskopie ziel {}\narbeitskopie modell {}\n",
                s.vorgabe.0,
                modell_text(s.vorgabe.1.as_deref()),
                s.kopie.0,
                modell_text(s.kopie.1.as_deref())
            );
            if s.vorgabe == s.kopie {
                Ok(())
            } else {
                Err(Code::Abweichend)
            }
        }
        ["erneuern"] => {
            if euid != 0 {
                return Err(Code::KeinRoot);
            }
            *aus = match erneuern(orte)? {
                Erneuert::Uebernommen => {
                    "vorgabe.json erneuert; ziel und modell der Route lokal uebernommen\n"
                }
                Erneuert::Vorlage => "vorgabe.json erneuert aus der Vorlage\n",
                Erneuert::Unveraendert => "vorgabe.json unveraendert\n",
            }
            .to_string();
            Ok(())
        }
        ["raeumen"] => {
            if euid != 0 {
                return Err(Code::KeinRoot);
            }
            *aus = match raeumen(orte, sudo)? {
                Geraeumt::Entfernt => format!(
                    "werkbank-gateway: altes Modell {ALTMODELL} der Route {ALT_ROUTE} aus der Arbeitskopie entfernt\n"
                ),
                Geraeumt::Belassen => "werkbank-gateway: Arbeitskopie belassen\n".to_string(),
            };
            Ok(())
        }
        ["setzen", rest @ ..] => {
            let (angabe, werte) = match rest {
                ["--nutzer", n, w @ ..] => (Some(*n), w),
                w => (None, w),
            };
            let (ziel, modell) = match werte {
                [z] if !z.starts_with('-') => (*z, None),
                [z, m] if !z.starts_with('-') && !m.starts_with('-') => (*z, Some(*m)),
                _ => return Err(Code::Aufruf),
            };
            if euid != 0 {
                return Err(Code::KeinRoot);
            }
            let (ausgang, halter) = setzen_mit_halter(orte, angabe, sudo, ziel, modell)?;
            *aus = match ausgang {
                Ausgang::Gesetzt {
                    ziel_alt,
                    modell_alt,
                } => format!(
                    "werkbank-gateway: Route lokal gesetzt: ziel {ziel} (vorher {ziel_alt}), modell {} (vorher {}); vorgabe.json und Arbeitskopie gleich\n",
                    modell_text(modell.or(modell_alt.as_deref())),
                    modell_text(modell_alt.as_deref())
                ),
                Ausgang::Unveraendert => {
                    "werkbank-gateway: die Werte stehen schon so; nichts geaendert\n".to_string()
                }
            };
            aus.push_str(&halter_text(halter));
            Ok(())
        }
        _ => Err(Code::Aufruf),
    }
}

#[cfg(test)]
mod tests;
