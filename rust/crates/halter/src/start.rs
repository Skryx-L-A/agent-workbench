//! The start under Linux (section 2.1, "Start und Exitcodes"): steps 1 to 4 after the shielding of step 0, in this
//! order; the first violation ends the holder with its exit code and one line `<code>: <grund>`.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};

use rustix::fs::{
    AtFlags, FileType, Mode, OFlags, RenameFlags, fstat, mkdirat, openat, renameat_with, statat,
};
use rustix::io::Errno;

use crate::ablage::{self, Ablage};
use crate::code::Startfehler;
use crate::konfig::{self, Konfig};
use crate::pruefung::Rolle;

/// The fixed places of the delivered build, and the seams of the test build.
#[derive(Debug, Clone)]
pub struct Orte {
    /// `halter.json`.
    pub konfig: PathBuf,
    /// Required owner of `halter.json` and its folder.
    pub konfig_eigner: u32,
    /// Every parent of the folder of `halter.json` up to `/`, the nearest first; each must pass [`vorfahre_ok`]. The test
    /// build with the seam `WB_HALTER_KONFIG` has none (its folders lie below the build folder of the test).
    pub konfig_eltern: Vec<PathBuf>,
    /// The file of the accounts (`/etc/passwd`).
    pub passwd: PathBuf,
    /// The file of the groups (`/etc/group`), for the role groups (section 2.3a).
    pub gruppen: PathBuf,
    /// The switch of the name services (`/etc/nsswitch.conf`), for the private group (decision of the orchestrator, 28.11.2026).
    pub nsswitch: PathBuf,
    /// The runtime folder, `None`: always `/run/user/<uid>`, never `$XDG_RUNTIME_DIR` (section 2.3).
    pub laufzeit: Option<PathBuf>,
}

impl Orte {
    /// The places of the delivered build.
    #[must_use]
    pub fn fest() -> Self {
        Orte {
            konfig: PathBuf::from("/etc/werkbank/halter.json"),
            konfig_eigner: 0,
            konfig_eltern: eltern_von(Path::new("/etc/werkbank")),
            passwd: PathBuf::from("/etc/passwd"),
            gruppen: PathBuf::from("/etc/group"),
            nsswitch: PathBuf::from("/etc/nsswitch.conf"),
            laufzeit: None,
        }
    }

    /// The places of the test build (feature `pruefbau`): the seams `WB_HALTER_KONFIG`, `WB_HALTER_KONFIG_EIGNER`,
    /// `WB_HALTER_PASSWD`, `WB_HALTER_GROUP`, `WB_HALTER_NSSWITCH` and `WB_HALTER_LAUFZEIT` read through `lies`, valid only with
    /// `WB_TESTUMGEBUNG=1`; a missing seam (or an owner that is no number) keeps the fixed place. Only the test build
    /// calls it, with the environment; the delivered build uses [`Orte::fest`] only.
    #[must_use]
    pub fn aus_naht(lies: impl Fn(&str) -> Option<OsString>) -> Self {
        let mut o = Orte::fest();
        if lies("WB_TESTUMGEBUNG").as_deref() != Some(OsStr::new("1")) {
            return o;
        }
        if let Some(p) = lies("WB_HALTER_KONFIG") {
            o.konfig = PathBuf::from(p);
            o.konfig_eltern = Vec::new();
        }
        if let Some(u) =
            lies("WB_HALTER_KONFIG_EIGNER").and_then(|v| v.to_str()?.parse::<u32>().ok())
        {
            o.konfig_eigner = u;
        }
        if let Some(p) = lies("WB_HALTER_PASSWD") {
            o.passwd = PathBuf::from(p);
        }
        if let Some(p) = lies("WB_HALTER_GROUP") {
            o.gruppen = PathBuf::from(p);
        }
        if let Some(p) = lies("WB_HALTER_NSSWITCH") {
            o.nsswitch = PathBuf::from(p);
        }
        o.laufzeit = lies("WB_HALTER_LAUFZEIT").map(PathBuf::from);
        o
    }
}

/// What the start made.
pub struct Bereit {
    /// The configuration.
    pub konfig: Konfig,
    /// The role groups: gid to role (section 2.3a).
    pub rollen: BTreeMap<u32, Rolle>,
    /// The store.
    pub ablage: Ablage,
    /// The folder of the chain, checked by [`kette_pruefen`].
    pub kette: PathBuf,
    /// The listening socket.
    pub hoerer: UnixListener,
    /// Path of the socket.
    pub socket: PathBuf,
    /// Device, inode and tag of the socket, so that the end removes only the own one.
    pub socket_id: Socketkennung,
    /// The folder `wb-halter`, for the removal relative to it.
    pub ordner: OwnedFd,
}

/// The rule of `halter.json` and its folder after `stat`: of the kind `art`, owned by `eigner`, not writable for group
/// and others. A pure function on the raw fields, so that a test can give every kind and owner (no test can make a file
/// of another owner, and for another kind the open or the read fails too).
#[must_use]
pub fn datei_ok(modus: rustix::fs::RawMode, uid: u32, eigner: u32, art: FileType) -> bool {
    FileType::from_raw_mode(modus) == art && uid == eigner && modus & 0o022 == 0
}

/// Every parent of `pfad` up to `/`, the nearest first.
#[must_use]
pub fn eltern_von(pfad: &Path) -> Vec<PathBuf> {
    pfad.ancestors().skip(1).map(Path::to_path_buf).collect()
}

/// The rule of a parent of the folder of `halter.json` after `lstat` (as `regelebenen::vorgabe::h3`): a folder, no link,
/// owned by root or by `eigner`, not writable for group and others. In the delivered build `eigner` is root.
#[must_use]
pub fn vorfahre_ok(modus: rustix::fs::RawMode, uid: u32, eigner: u32) -> bool {
    FileType::from_raw_mode(modus) == FileType::Directory
        && (uid == 0 || uid == eigner)
        && modus & 0o022 == 0
}

/// Largest `/etc/group` or `/etc/passwd` read for the role groups, in bytes.
pub const KONTEN_MAX: u64 = 1 << 24;

/// The file of the groups or of the accounts as text, at most [`KONTEN_MAX`] bytes.
///
/// # Errors
/// [`Startfehler::Konfig`] if it cannot be read, is no UTF-8 or is bigger.
pub fn text_lesen(pfad: &Path) -> Result<String, Startfehler> {
    let mut t = String::new();
    std::io::Read::read_to_string(
        &mut std::io::Read::take(
            std::fs::File::open(pfad).map_err(|_| Startfehler::Konfig)?,
            KONTEN_MAX + 1,
        ),
        &mut t,
    )
    .map_err(|_| Startfehler::Konfig)?;
    if t.len() as u64 > KONTEN_MAX {
        return Err(Startfehler::Konfig);
    }
    Ok(t)
}

// In this file flags are joined with `union`: `|` and `^` give the same value for disjoint flags (a mutant no test
// could see).

/// Step 2: every parent in `eltern` passes [`vorfahre_ok`]; `halter.json`, owned by `eigner`, not writable for group and
/// others, also its folder; strict and closed,
/// no local server with a token, the own uid in `konten`, and every role group resolved in the file of the groups
/// after section 2.3a (also against the primary groups of the accounts in the file of the accounts).
///
/// # Errors
/// [`Startfehler::Konfig`].
pub fn konfig_lesen(
    pfad: &Path,
    eltern: &[PathBuf],
    eigner: u32,
    eigene_uid: u32,
    gruppen: &Path,
    passwd: &Path,
) -> Result<(Konfig, BTreeMap<u32, Rolle>), Startfehler> {
    for e in eltern {
        let st = statat(rustix::fs::CWD, e, AtFlags::SYMLINK_NOFOLLOW)
            .map_err(|_| Startfehler::Konfig)?;
        if !vorfahre_ok(st.st_mode, st.st_uid, eigner) {
            return Err(Startfehler::Konfig);
        }
    }
    let ordner = pfad.parent().ok_or(Startfehler::Konfig)?;
    let st = statat(rustix::fs::CWD, ordner, AtFlags::SYMLINK_NOFOLLOW)
        .map_err(|_| Startfehler::Konfig)?;
    if !datei_ok(st.st_mode, st.st_uid, eigner, FileType::Directory) {
        return Err(Startfehler::Konfig);
    }
    let fd: OwnedFd = openat(
        rustix::fs::CWD,
        pfad,
        OFlags::RDONLY
            .union(OFlags::NOFOLLOW)
            .union(OFlags::CLOEXEC)
            .union(OFlags::NONBLOCK),
        Mode::empty(),
    )
    .map_err(|_| Startfehler::Konfig)?;
    let st = fstat(&fd).map_err(|_| Startfehler::Konfig)?;
    if !datei_ok(st.st_mode, st.st_uid, eigner, FileType::RegularFile) {
        return Err(Startfehler::Konfig);
    }
    let mut inhalt = Vec::new();
    let mut f = std::fs::File::from(fd);
    std::io::Read::read_to_end(
        &mut std::io::Read::take(&mut f, konfig::GROESSE_MAX as u64 + 1),
        &mut inhalt,
    )
    .map_err(|_| Startfehler::Konfig)?;
    let group = text_lesen(gruppen)?;
    let konten = text_lesen(passwd)?;
    konfig::fuer_start(&inhalt, eigene_uid, &group, &konten).map_err(|_| Startfehler::Konfig)
}

/// The home and the store of `uid` with its private group: `None` without a readable `passwd` or a home in it.
fn ablage_fuer(
    passwd: &Path,
    gruppen: &Path,
    nsswitch: &Path,
    uid: u32,
) -> Option<(PathBuf, Ablage)> {
    let inhalt = std::fs::read_to_string(passwd).ok()?;
    let heim = ablage::heim_aus_passwd(&inhalt, uid)?;
    let gruppe = text_lesen(nsswitch)
        .ok()
        .filter(|n| ablage::nss_nur_dateien(n))
        .and_then(|_| text_lesen(gruppen).ok())
        .and_then(|g| ablage::private_gruppe(&inhalt, &g, uid));
    let a = Ablage::neu(&heim, uid).mit_gruppe(gruppe);
    Some((heim, a))
}

/// The remedy for `halter.ablage_rechte` (decision of the orchestrator, 28.11.2026): `chmod g-w` with the levels above
/// `geheim` that are writable for a group that is not the private group ([`Ablage::gruppen_schreibbar`]), read anew
/// from the places of the start; `None` when there is no such level. Only paths of the store, never a content.
#[must_use]
pub fn ablage_abhilfe(orte: &Orte, uid: u32) -> Option<String> {
    let (_, a) = ablage_fuer(&orte.passwd, &orte.gruppen, &orte.nsswitch, uid)?;
    let pfade = a.gruppen_schreibbar();
    (!pfade.is_empty()).then(|| ablage::chmod_g_w(&pfade))
}

/// Step 3: the home from the file of the accounts and the levels of the store; then the folder of the chain
/// (`halter/protokoll`, 0700) next to `geheim` after [`kette_pruefen`]. A level above `geheim` may be writable for the private group of the
/// account after [`ablage::private_gruppe`], read from `passwd` and `gruppen`, and only when `nsswitch` takes accounts
/// and groups from the files and systemd alone ([`ablage::nss_nur_dateien`]); if `gruppen` or `nsswitch` cannot be
/// read, no group write is allowed.
///
/// # Errors
/// [`Startfehler::AblageRechte`], then [`Startfehler::KetteRechte`].
pub fn ablage_pruefen(
    passwd: &Path,
    gruppen: &Path,
    nsswitch: &Path,
    uid: u32,
) -> Result<(Ablage, PathBuf), Startfehler> {
    let (heim, a) = ablage_fuer(passwd, gruppen, nsswitch, uid).ok_or(Startfehler::AblageRechte)?;
    let geheim = a.oeffnen(true).map_err(|_| Startfehler::AblageRechte)?;
    drop(geheim);
    let halter: PathBuf = ablage::EBENEN[..4]
        .iter()
        .fold(heim.clone(), |p, e| p.join(e));
    let kette = kette_pruefen(&halter, uid)?;
    Ok((a, kette))
}

/// The rule of the folder of the chain after `fstat`: a folder of `uid` with exactly 0700. A pure function on the raw
/// fields, so that a test can give another owner (no test can make a folder of another owner).
#[must_use]
pub fn kette_ordner_ok(modus: rustix::fs::RawMode, eigner: u32, uid: u32) -> bool {
    FileType::from_raw_mode(modus) == FileType::Directory
        && eigner == uid
        && modus & 0o7777 == 0o700
}

/// The rule of a file `halter*.jsonl` in the folder of the chain, looked at without following a link: an ordinary file
/// of `uid`, writable for it.
#[must_use]
pub fn kette_datei_ok(modus: rustix::fs::RawMode, eigner: u32, uid: u32) -> bool {
    FileType::from_raw_mode(modus) == FileType::RegularFile && eigner == uid && modus & 0o200 != 0
}

/// The name of the probe file the start makes and removes again in the folder of the chain.
pub const PROBE: &str = ".halter-schreibprobe";

/// Step 3, chain (decision of the orchestrator, 28.11.2026): the folder `protokoll` below `halter` (the level above
/// `geheim`, already checked with the store). Missing, it is made with 0700. Then it must be a folder, no link, of the
/// own uid with exactly 0700 (no group rule: like `geheim` it is the holder's own folder, made by it), the holder must
/// be able to make and remove a file in it ([`PROBE`]), and every file `halter*.jsonl` in it must be an ordinary file of
/// the own uid, writable for it, no link. Anything else ends the start; the holder never runs without its chain.
///
/// # Errors
/// [`Startfehler::KetteRechte`].
pub fn kette_pruefen(halter: &Path, uid: u32) -> Result<PathBuf, Startfehler> {
    let fehler = Startfehler::KetteRechte;
    let ordner = OFlags::RDONLY
        .union(OFlags::DIRECTORY)
        .union(OFlags::NOFOLLOW)
        .union(OFlags::CLOEXEC);
    let oben = openat(rustix::fs::CWD, halter, ordner, Mode::empty()).map_err(|_| fehler)?;
    match mkdirat(&oben, "protokoll", Mode::from_raw_mode(0o700)) {
        Ok(()) | Err(Errno::EXIST) => {}
        Err(_) => return Err(fehler),
    }
    let ordner_fd = openat(&oben, "protokoll", ordner, Mode::empty()).map_err(|_| fehler)?;
    let st = fstat(&ordner_fd).map_err(|_| fehler)?;
    if !kette_ordner_ok(st.st_mode, st.st_uid, uid) {
        return Err(fehler);
    }
    // a rest of an earlier start goes first; then the probe must be made exclusively and removed
    let _ = rustix::fs::unlinkat(&ordner_fd, PROBE, AtFlags::empty());
    let probe = openat(
        &ordner_fd,
        PROBE,
        OFlags::WRONLY
            .union(OFlags::CREATE)
            .union(OFlags::EXCL)
            .union(OFlags::NOFOLLOW)
            .union(OFlags::CLOEXEC),
        Mode::from_raw_mode(0o600),
    )
    .map_err(|_| fehler)?;
    drop(probe);
    rustix::fs::unlinkat(&ordner_fd, PROBE, AtFlags::empty()).map_err(|_| fehler)?;
    let pfad = halter.join("protokoll");
    for e in std::fs::read_dir(&pfad).map_err(|_| fehler)? {
        let name = e.map_err(|_| fehler)?.file_name();
        let Some(n) = name.to_str() else { continue };
        // exactly the names of `formate` (`halter-<JJJJ-MM>.jsonl`, `halter.anker.jsonl`), case included
        if !(n.starts_with("halter") && Path::new(n).extension() == Some(OsStr::new("jsonl"))) {
            continue;
        }
        let st_datei = statat(&ordner_fd, n, AtFlags::SYMLINK_NOFOLLOW).map_err(|_| fehler)?;
        if !kette_datei_ok(st_datei.st_mode, st_datei.st_uid, uid) {
            return Err(fehler);
        }
    }
    Ok(pfad)
}

/// Step 4: the folder `wb-halter` (0700, own, no link; made if missing) and the socket `halter.sock` (0600), made
/// exclusively. If something lies at the path already, nothing is changed, with one exception (section 2.3, finding F2):
/// a socket of the own uid that refuses a connection (`ECONNREFUSED`, the rest of a holder ended by `SIGKILL` or the OOM
/// killer) is moved aside under a random name ([`BEISEITE`]) and removed there, relative to the folder, only while device
/// and inode of the moved entry are still the ones looked at (Entscheid des Orchestrators, 18.12.2026); then the start goes
/// on. Anything else moved aside goes back under `halter.sock` without replacing an entry there, and the start gives 74. A
/// living holder (the connection succeeds) and every other entry stay and give 74. The new socket gets its tag in
/// `halter.sock.id` ([`socket_kennzeichnen`]).
///
/// # Errors
/// [`Startfehler::PipeBelegt`]; [`Startfehler::Intern`] if the mode, the look at the socket or its tag fails.
pub fn endpunkt(
    laufzeit: &Path,
    uid: u32,
) -> Result<(UnixListener, PathBuf, Socketkennung, OwnedFd), Startfehler> {
    endpunkt_mit(laufzeit, uid, |_, _| {})
}

/// [`endpunkt`] with the seam of the tests: `zwischen` is called with the folder and the random name after the check of a
/// dead socket moved aside and before it is removed or put back; never if nothing lies at the path. [`endpunkt`] passes a
/// call that does nothing.
///
/// # Errors
/// As [`endpunkt`].
pub fn endpunkt_mit(
    laufzeit: &Path,
    uid: u32,
    zwischen: impl FnOnce(&OwnedFd, &str),
) -> Result<(UnixListener, PathBuf, Socketkennung, OwnedFd), Startfehler> {
    let rt = openat(
        rustix::fs::CWD,
        laufzeit,
        OFlags::RDONLY
            .union(OFlags::DIRECTORY)
            .union(OFlags::CLOEXEC),
        Mode::empty(),
    )
    .map_err(|_| Startfehler::PipeBelegt)?;
    match mkdirat(&rt, "wb-halter", Mode::from_raw_mode(0o700)) {
        Ok(()) | Err(Errno::EXIST) => {}
        Err(_) => return Err(Startfehler::PipeBelegt),
    }
    let ordner_fd = openat(
        &rt,
        "wb-halter",
        OFlags::RDONLY
            .union(OFlags::DIRECTORY)
            .union(OFlags::NOFOLLOW)
            .union(OFlags::CLOEXEC),
        Mode::empty(),
    )
    .map_err(|_| Startfehler::PipeBelegt)?;
    let st = fstat(&ordner_fd).map_err(|_| Startfehler::PipeBelegt)?;
    if st.st_uid != uid || st.st_mode & 0o7777 != 0o700 {
        return Err(Startfehler::PipeBelegt);
    }
    let ordner = laufzeit.join("wb-halter");
    let socket = ordner.join("halter.sock");
    if let Ok(alt) = statat(&ordner_fd, "halter.sock", AtFlags::SYMLINK_NOFOLLOW) {
        if !toter_eigener_socket(&alt, uid, &socket) {
            return Err(Startfehler::PipeBelegt);
        }
        // still the same dead socket, moved aside: remove it there relative to the folder, never by following a path
        let paar = crate::suche::geraet_inode(&alt);
        let pruefen = |o: &OwnedFd, n: &str| {
            if statat(o, n, AtFlags::SYMLINK_NOFOLLOW)
                .ok()
                .map(|m| crate::suche::geraet_inode(&m))
                == Some(paar)
            {
                Entfernen::Entfernt
            } else {
                Entfernen::AndererSocket
            }
        };
        if beiseite_entfernen(&ordner_fd, pruefen, zwischen) != Entfernen::Entfernt {
            return Err(Startfehler::PipeBelegt);
        }
    }
    // the folder is 0700: between bind and chmod nobody else reaches the socket
    let hoerer = UnixListener::bind(&socket).map_err(|_| Startfehler::PipeBelegt)?;
    rustix::fs::chmodat(
        &ordner_fd,
        "halter.sock",
        Mode::from_raw_mode(0o600),
        AtFlags::empty(),
    )
    .map_err(|_| Startfehler::Intern)?;
    let id = socket_kennzeichnen(&ordner_fd).map_err(|_| Startfehler::Intern)?;
    Ok((hoerer, socket, id, ordner_fd))
}

/// `true` for a socket of the own uid at `pfad` (described by `st`, looked at without following a link) that refuses a
/// connection: nobody listens there any more. A connection that succeeds, any other error, another kind or another
/// owner is `false`.
fn toter_eigener_socket(st: &rustix::fs::Stat, uid: u32, pfad: &Path) -> bool {
    FileType::from_raw_mode(st.st_mode) == FileType::Socket
        && st.st_uid == uid
        && matches!(
            std::os::unix::net::UnixStream::connect(pfad),
            Err(e) if e.raw_os_error() == Some(Errno::CONNREFUSED.raw_os_error())
        )
}

/// The runtime folder: the seam of the test build, else the fixed `/run/user/<uid>`. The environment is never read: a
/// foreign `XDG_RUNTIME_DIR` must not move the socket (section 2.3, finding F17).
#[must_use]
pub fn laufzeit_ordner(orte: &Orte, uid: u32) -> PathBuf {
    orte.laufzeit
        .clone()
        .unwrap_or_else(|| PathBuf::from(format!("/run/user/{uid}")))
}

/// Steps 2 to 4.
///
/// # Errors
/// The first failed step.
pub fn starten(orte: &Orte, uid: u32) -> Result<Bereit, Startfehler> {
    let (konfig, rollen) = konfig_lesen(
        &orte.konfig,
        &orte.konfig_eltern,
        orte.konfig_eigner,
        uid,
        &orte.gruppen,
        &orte.passwd,
    )?;
    let (ablage, kette) = ablage_pruefen(&orte.passwd, &orte.gruppen, &orte.nsswitch, uid)?;
    let (hoerer, socket, socket_id, ordner) = endpunkt(&laufzeit_ordner(orte, uid), uid)?;
    Ok(Bereit {
        konfig,
        rollen,
        ablage,
        kette,
        hoerer,
        socket,
        socket_id,
        ordner,
    })
}

/// The file next to the socket with its tag: a random value of the holder that bound the socket.
pub const KENNUNG_DATEI: &str = "halter.sock.id";

/// The line when the end leaves a socket with the own device and inode but without the own tag in [`KENNUNG_DATEI`].
pub const FREMD_ZEILE: &str =
    "halter.socket_fremd: Socket nicht entfernt, Kennung fehlt oder weicht ab";

/// The start of the name under which the end moves the entry `halter.sock` aside before it looks at it: this text and 32
/// random small hex digits (Entscheid des Orchestrators, 18.12.2026).
pub const BEISEITE: &str = "halter.sock.weg.";

/// The start of the line when the end could not put a foreign entry back because `halter.sock` is taken again; the name
/// under which the entry stays follows after a space.
pub const VERLEGT_ZEILE: &str = "halter.socket_verlegt: fremder Eintrag nicht zurueckgelegt, halter.sock ist neu belegt; er liegt unter";

/// What the end compares before it removes the socket (Entscheid des Orchestrators, 17.12.2026): device and inode, and the
/// tag in [`KENNUNG_DATEI`]. Device and inode alone are not enough: a file system like ext4 gives a freed inode number to
/// the next file at once, so a socket bound again at the path by another program can carry the same pair.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Socketkennung {
    /// Device and inode of the socket.
    pub geraet_inode: (u64, u64),
    /// The tag: 16 random bytes as 32 small hex digits.
    pub kennung: String,
}

/// What [`socket_entfernen`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entfernen {
    /// The own socket and its tag are removed.
    Entfernt,
    /// No entry lies at the path.
    Fehlt,
    /// Another device or inode: another entry, it is put back and stays.
    AndererSocket,
    /// Same device and inode, but the tag is missing or another one: it is put back and stays, and [`Socketweg`] writes
    /// [`FREMD_ZEILE`].
    AndereKennung,
    /// A foreign entry could not be put back, because `halter.sock` was taken again meanwhile: it stays under this name
    /// (it starts with [`BEISEITE`]), and [`Socketweg`] writes [`VERLEGT_ZEILE`] with the name.
    Verlegt(String),
    /// The entry could not be moved aside (no random value, or the move failed with another error than a missing entry):
    /// nothing is changed.
    Belassen,
}

/// 16 random bytes from `/dev/urandom` as 32 small hex digits.
fn zufall_hex() -> std::io::Result<String> {
    use std::io::Read;
    let mut roh = [0u8; 16];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut roh)?;
    Ok(roh.iter().fold(String::with_capacity(32), |mut t, b| {
        use std::fmt::Write as _;
        let _ = write!(t, "{b:02x}");
        t
    }))
}

/// Gives the socket `halter.sock` in `ordner` its tag: a new random value in [`KENNUNG_DATEI`] (0600, made or emptied, never
/// through a link), and returns it with device and inode of the socket. The folder is 0700 and own, so nobody else writes
/// the file.
///
/// # Errors
/// The look at the socket, the random source or the write failed.
pub fn socket_kennzeichnen(ordner: &OwnedFd) -> std::io::Result<Socketkennung> {
    use std::io::Write;
    let m = statat(ordner, "halter.sock", AtFlags::SYMLINK_NOFOLLOW)?;
    let kennung = zufall_hex()?;
    let fd = openat(
        ordner,
        KENNUNG_DATEI,
        OFlags::WRONLY
            .union(OFlags::CREATE)
            .union(OFlags::TRUNC)
            .union(OFlags::NOFOLLOW)
            .union(OFlags::CLOEXEC),
        Mode::from_raw_mode(0o600),
    )?;
    std::fs::File::from(fd).write_all(kennung.as_bytes())?;
    Ok(Socketkennung {
        geraet_inode: crate::suche::geraet_inode(&m),
        kennung,
    })
}

/// The tag in [`KENNUNG_DATEI`] of `ordner`, read without following a link; `None` if it is missing or unreadable.
fn kennung_lesen(ordner: &OwnedFd) -> Option<String> {
    use std::io::Read;
    let fd = openat(
        ordner,
        KENNUNG_DATEI,
        OFlags::RDONLY
            .union(OFlags::NOFOLLOW)
            .union(OFlags::CLOEXEC),
        Mode::empty(),
    )
    .ok()?;
    let mut text = String::new();
    std::fs::File::from(fd)
        .take(64)
        .read_to_string(&mut text)
        .ok()?;
    Some(text)
}

/// Removes the own socket at the end, relative to the folder `wb-halter` (Entscheid des Orchestrators, 18.12.2026): first
/// the entry `halter.sock` is moved aside atomically under a new random name ([`BEISEITE`]), then that moved entry is
/// checked, and only the moved entry is removed, if device and inode are the own ones and [`KENNUNG_DATEI`] still holds the
/// own tag; then the file of the tag goes too. Anything else is put back under `halter.sock` without replacing an entry
/// there; if the name is taken again, it stays under the random name ([`Entfernen::Verlegt`]). An entry bound at
/// `halter.sock` between the check and the removal is never removed.
#[must_use]
pub fn socket_entfernen(ordner: &OwnedFd, id: &Socketkennung) -> Entfernen {
    socket_entfernen_mit(ordner, id, |_, _| {})
}

/// [`socket_entfernen`] with the seam of the tests: `zwischen` is called once with the folder and the random name, after
/// the check of the moved entry and before it is removed or put back. [`socket_entfernen`] passes a call that does nothing.
#[must_use]
pub fn socket_entfernen_mit(
    ordner: &OwnedFd,
    id: &Socketkennung,
    zwischen: impl FnOnce(&OwnedFd, &str),
) -> Entfernen {
    let pruefen = |o: &OwnedFd, n: &str| {
        let paar = statat(o, n, AtFlags::SYMLINK_NOFOLLOW)
            .ok()
            .map(|m| crate::suche::geraet_inode(&m));
        if paar != Some(id.geraet_inode) {
            Entfernen::AndererSocket
        } else if kennung_lesen(o).as_deref() != Some(id.kennung.as_str()) {
            Entfernen::AndereKennung
        } else {
            Entfernen::Entfernt
        }
    };
    let ergebnis = beiseite_entfernen(ordner, pruefen, zwischen);
    if ergebnis == Entfernen::Entfernt {
        let _ = rustix::fs::unlinkat(ordner, KENNUNG_DATEI, AtFlags::empty());
    }
    ergebnis
}

/// The common way of [`socket_entfernen`] and [`endpunkt`] (Entscheid des Orchestrators, 18.12.2026): moves `halter.sock`
/// in `ordner` aside under a new random name ([`BEISEITE`]) without replacing an entry, lets `pruefen` judge the moved
/// entry by folder and name, calls `zwischen` (the seam of the tests), and removes the moved entry only if `pruefen` said
/// [`Entfernen::Entfernt`]. Anything else goes back under `halter.sock` without replacing an entry there; if the name is
/// taken again, the entry stays under the random name ([`Entfernen::Verlegt`]).
fn beiseite_entfernen(
    ordner: &OwnedFd,
    pruefen: impl FnOnce(&OwnedFd, &str) -> Entfernen,
    zwischen: impl FnOnce(&OwnedFd, &str),
) -> Entfernen {
    let Ok(zufall) = zufall_hex() else {
        return Entfernen::Belassen;
    };
    let beiseite = format!("{BEISEITE}{zufall}");
    let flags = RenameFlags::NOREPLACE;
    match renameat_with(ordner, "halter.sock", ordner, beiseite.as_str(), flags) {
        Ok(()) => {}
        Err(Errno::NOENT) => return Entfernen::Fehlt,
        Err(_) => return Entfernen::Belassen,
    }
    let ergebnis = pruefen(ordner, beiseite.as_str());
    zwischen(ordner, beiseite.as_str());
    if ergebnis == Entfernen::Entfernt {
        let _ = rustix::fs::unlinkat(ordner, beiseite.as_str(), AtFlags::empty());
        return ergebnis;
    }
    match renameat_with(ordner, beiseite.as_str(), ordner, "halter.sock", flags) {
        Ok(()) | Err(Errno::NOENT) => ergebnis,
        Err(_) => Entfernen::Verlegt(beiseite),
    }
}

/// The guard of the own socket (Entscheid des Orchestrators, 03.12.2026): dropped, it removes the socket once with
/// [`socket_entfernen`], also while a panic unwinds. It owns the folder `wb-halter` (`ordner`) and keeps device, inode and
/// tag of the socket (`id`). If the socket keeps the own device and inode but not the own tag, it stays, and the guard
/// writes [`FREMD_ZEILE`] on the error output (Entscheid des Orchestrators, 17.12.2026). If a foreign entry stays under the
/// random name, the guard writes [`VERLEGT_ZEILE`] and the name (Entscheid des Orchestrators, 18.12.2026).
#[derive(Debug)]
pub struct Socketweg {
    ordner: OwnedFd,
    id: Socketkennung,
}

impl Socketweg {
    /// The guard of the socket `halter.sock` in `ordner` with device, inode and tag `id`.
    #[must_use]
    pub fn neu(ordner: OwnedFd, id: Socketkennung) -> Self {
        Socketweg { ordner, id }
    }
}

/// The line the guard writes on the error output after [`socket_entfernen`]: [`FREMD_ZEILE`] for
/// [`Entfernen::AndereKennung`], [`VERLEGT_ZEILE`] and the name for [`Entfernen::Verlegt`], no line for every other result.
#[must_use]
pub fn ende_zeile(e: &Entfernen) -> Option<String> {
    match e {
        Entfernen::AndereKennung => Some(FREMD_ZEILE.to_owned()),
        Entfernen::Verlegt(name) => Some(format!("{VERLEGT_ZEILE} {name}")),
        Entfernen::Entfernt | Entfernen::Fehlt | Entfernen::AndererSocket | Entfernen::Belassen => {
            None
        }
    }
}

impl Drop for Socketweg {
    fn drop(&mut self) {
        use std::io::Write;
        if let Some(zeile) = ende_zeile(&socket_entfernen(&self.ordner, &self.id)) {
            let mut e = std::io::stderr();
            let _ = writeln!(e, "{zeile}");
            let _ = e.flush();
        }
    }
}

/// The run after the start (section 3 and section 4, "Eigene Abfrage"): the thread of the own query over `abfrage` (the
/// service in the program) with `ende` as its end, the accept loop of `d` on `hoerer` until `halt` is set, then the removal of
/// the own socket by dropping its guard `weg`; a panic that unwinds through this function drops the guard too. Returns the exit
/// code of the program: 0 after a stop by a signal, 70 (`dienstrahmen::PANIK`) after a panic in the thread of the own query or
/// in a thread of a connection; both share the one `ende`, which sets the stop itself (Entscheid des Orchestrators,
/// 03.12.2026). In the program `ende` also catches a panic of the main path ([`pipe::Haltende::abfangen`]). Without the thread
/// of the own query the holder still serves.
///
/// [`pipe::Haltende::abfangen`]: crate::pipe::Haltende::abfangen
#[must_use]
pub fn dienen(
    d: &std::sync::Arc<crate::dienst::Dienst>,
    abfrage: std::sync::Arc<dyn crate::dienst::Abfrage + Send>,
    hoerer: &UnixListener,
    weg: Socketweg,
    halt: &std::sync::Arc<std::sync::atomic::AtomicBool>,
    ende: &std::sync::Arc<crate::pipe::Haltende>,
    takt: std::time::Duration,
) -> u8 {
    let ende2 = std::sync::Arc::<crate::pipe::Haltende>::clone(ende);
    let halt2 = std::sync::Arc::<std::sync::atomic::AtomicBool>::clone(halt);
    let _ = std::thread::Builder::new().spawn(move || {
        crate::pipe::eigenabfrage_faden(&*abfrage, &halt2, takt, &*ende2);
    });
    let ende_annahme: std::sync::Arc<dyn crate::pipe::Panikende> =
        std::sync::Arc::<crate::pipe::Haltende>::clone(ende);
    crate::dienst::annehmen(
        d,
        hoerer,
        halt,
        crate::dienst::VERBINDUNGEN_MAX,
        &ende_annahme,
    );
    drop(weg);
    ende.code()
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::path::PathBuf;

    use super::Orte;

    fn naht(test: Option<&'static str>) -> impl Fn(&str) -> Option<OsString> {
        move |n: &str| {
            let w = match n {
                "WB_TESTUMGEBUNG" => test?,
                "WB_HALTER_KONFIG" => "/srv/beispiel/halter.json",
                "WB_HALTER_KONFIG_EIGNER" => "4321",
                "WB_HALTER_PASSWD" => "/srv/beispiel/passwd",
                "WB_HALTER_GROUP" => "/srv/beispiel/group",
                "WB_HALTER_NSSWITCH" => "/srv/beispiel/nsswitch.conf",
                "WB_HALTER_LAUFZEIT" => "/srv/beispiel/laufzeit",
                _ => return None,
            };
            Some(OsString::from(w))
        }
    }

    fn fest_gleich(o: &Orte) {
        let f = Orte::fest();
        assert_eq!(o.konfig, f.konfig);
        assert_eq!(o.konfig_eigner, 0);
        assert_eq!(
            o.konfig_eltern,
            vec![PathBuf::from("/etc"), PathBuf::from("/")]
        );
        assert_eq!(o.passwd, f.passwd);
        assert_eq!(o.gruppen, f.gruppen);
        assert_eq!(o.nsswitch, f.nsswitch);
        assert_eq!(o.laufzeit, None);
    }

    #[test]
    fn die_naehte_gelten_nur_mit_der_testumgebung() {
        let o = Orte::aus_naht(naht(Some("1")));
        assert_eq!(o.konfig, PathBuf::from("/srv/beispiel/halter.json"));
        assert_eq!(o.konfig_eigner, 4321);
        assert_eq!(o.konfig_eltern, Vec::<PathBuf>::new());
        assert_eq!(o.passwd, PathBuf::from("/srv/beispiel/passwd"));
        assert_eq!(o.gruppen, PathBuf::from("/srv/beispiel/group"));
        assert_eq!(o.nsswitch, PathBuf::from("/srv/beispiel/nsswitch.conf"));
        assert_eq!(o.laufzeit, Some(PathBuf::from("/srv/beispiel/laufzeit")));
        fest_gleich(&Orte::aus_naht(naht(None)));
        fest_gleich(&Orte::aus_naht(naht(Some("0"))));
        fest_gleich(&Orte::aus_naht(naht(Some("11"))));
        // only the marker, no seam: the fixed places
        fest_gleich(&Orte::aus_naht(|n: &str| {
            (n == "WB_TESTUMGEBUNG").then(|| OsString::from("1"))
        }));
    }

    /// Finding H5: every parent of the folder up to `/` is a folder of root (or of the expected owner), without `& 022`.
    #[test]
    fn regel_der_vorfahren() {
        use super::{eltern_von, vorfahre_ok};
        assert_eq!(
            eltern_von(std::path::Path::new("/etc/werkbank")),
            vec![PathBuf::from("/etc"), PathBuf::from("/")]
        );
        assert!(vorfahre_ok(0o040_755, 0, 0));
        assert!(
            vorfahre_ok(0o040_755, 0, 7),
            "root may own a parent in the test build too"
        );
        assert!(vorfahre_ok(0o040_700, 7, 7));
        assert!(
            vorfahre_ok(0o041_755, 0, 0),
            "sticky without write for others"
        );
        assert!(!vorfahre_ok(0o040_755, 7, 0), "another owner");
        assert!(!vorfahre_ok(0o040_755, 8, 7), "another owner");
        assert!(!vorfahre_ok(0o040_775, 0, 0), "group");
        assert!(!vorfahre_ok(0o040_757, 0, 0), "others");
        assert!(!vorfahre_ok(0o041_777, 0, 0), "a sticky folder for all");
        assert!(!vorfahre_ok(0o120_777, 0, 0), "a link");
        assert!(!vorfahre_ok(0o100_755, 0, 0), "a file");
    }

    #[test]
    fn regel_von_konfig_und_ordner() {
        use rustix::fs::FileType;

        use super::datei_ok;
        let d = FileType::Directory;
        let f = FileType::RegularFile;
        assert!(datei_ok(0o040_755, 7, 7, d));
        assert!(datei_ok(0o100_644, 7, 7, f));
        assert!(datei_ok(0o100_600, 0, 0, f));
        // the kind
        assert!(!datei_ok(0o100_755, 7, 7, d));
        assert!(!datei_ok(0o040_644, 7, 7, f));
        assert!(!datei_ok(0o120_644, 7, 7, f));
        // the owner
        assert!(!datei_ok(0o100_644, 8, 7, f));
        assert!(!datei_ok(0o040_755, 0, 7, d));
        // writable for group or others
        for m in [0o664, 0o646, 0o666, 0o775] {
            assert!(!datei_ok(0o100_000 | m, 7, 7, f), "{m:o}");
        }
        assert!(datei_ok(0o100_444, 7, 7, f));
    }

    #[test]
    fn laufzeit_aus_naht_oder_run_user() {
        let mit = Orte {
            laufzeit: Some(PathBuf::from("/srv/beispiel/lz")),
            ..Orte::fest()
        };
        assert_eq!(
            super::laufzeit_ordner(&mit, 5),
            PathBuf::from("/srv/beispiel/lz")
        );
        assert_eq!(
            super::laufzeit_ordner(&Orte::fest(), 5),
            PathBuf::from("/run/user/5")
        );
        assert_eq!(
            super::laufzeit_ordner(&Orte::fest(), 1000),
            PathBuf::from("/run/user/1000")
        );
    }

    /// F17: a foreign `XDG_RUNTIME_DIR` does not move the socket. The test runs itself once more with the variable set
    /// to another folder (a test cannot set the environment of its own process without `unsafe`); in that child the
    /// fixed folder must still come out, and the child checks that the variable really is set.
    #[test]
    fn xdg_runtime_dir_verlegt_den_socket_nie() {
        const FREMD: &str = "/srv/beispiel/fremd-xdg";
        let kind =
            std::env::var_os("XDG_RUNTIME_DIR").as_deref() == Some(std::ffi::OsStr::new(FREMD));
        assert_eq!(
            super::laufzeit_ordner(&Orte::fest(), 5),
            PathBuf::from("/run/user/5")
        );
        if kind {
            return;
        }
        let aus = std::process::Command::new(std::env::current_exe().expect("test binary"))
            .args([
                "--exact",
                "start::tests::xdg_runtime_dir_verlegt_den_socket_nie",
                "--test-threads=1",
            ])
            .env("XDG_RUNTIME_DIR", FREMD)
            .output()
            .expect("child");
        let text = String::from_utf8_lossy(&aus.stdout);
        assert!(aus.status.success(), "{text}");
        assert!(text.contains("1 passed"), "{text}");
    }

    /// The rule of the folder and the files of the chain, also for an owner no test can make.
    #[test]
    fn regel_der_kette() {
        use super::{kette_datei_ok, kette_ordner_ok};
        assert!(kette_ordner_ok(0o040_700, 7, 7));
        // another owner, another kind, another mode
        assert!(!kette_ordner_ok(0o040_700, 8, 7));
        assert!(!kette_ordner_ok(0o040_700, 0, 7));
        assert!(!kette_ordner_ok(0o100_700, 7, 7));
        assert!(!kette_ordner_ok(0o120_700, 7, 7));
        for m in [
            0o750, 0o770, 0o755, 0o710, 0o701, 0o600, 0o500, 0o1700, 0o2700, 0o4700,
        ] {
            assert!(!kette_ordner_ok(0o040_000 | m, 7, 7), "{m:o}");
        }
        assert!(kette_datei_ok(0o100_600, 7, 7));
        assert!(kette_datei_ok(0o100_200, 7, 7));
        assert!(!kette_datei_ok(0o100_400, 7, 7));
        assert!(!kette_datei_ok(0o100_600, 8, 7));
        assert!(!kette_datei_ok(0o120_600, 7, 7));
        assert!(!kette_datei_ok(0o040_700, 7, 7));
    }

    #[test]
    fn ein_eigner_ohne_zahl_laesst_root() {
        let o = Orte::aus_naht(|n: &str| match n {
            "WB_TESTUMGEBUNG" => Some(OsString::from("1")),
            "WB_HALTER_KONFIG_EIGNER" => Some(OsString::from("x1")),
            _ => None,
        });
        assert_eq!(o.konfig_eigner, 0);
    }
}
