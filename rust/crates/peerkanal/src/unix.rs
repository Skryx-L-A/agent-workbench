//! The Unix side (Linux and macOS): a stream socket `<ordner>/<name>.sock` whose server measures the uid and gid of each
//! client from the kernel (Linux `SO_PEERCRED`, macOS `LOCAL_PEERCRED` and `LOCAL_PEERPID`), and whose client checks the uid
//! of the server the same way before it sends a byte. No `unsafe` here: `rustix` and, under macOS, `nix` wrap the calls; the
//! calls of the second stage under macOS stand in `sys::macos`.
//!
//! SECURITY, fail closed: when the kernel gives no uid (the call fails, the system has no way, a value is missing), there is
//! no connection: the server refuses with `pk.peer_unmessbar` (`pk.messung_gescheitert`), the client with
//! `pk.server_unmessbar`. There is no path that hands over a connection whose other side was not measured.
//! Not in this stage (open): the pidfd of the peer (Linux `SO_PEERPIDFD`) and the check `pk.prozess_gewechselt` under Linux.
//!
//! macOS, second stage (contract, addenda of 04.12. and 16.12.2026): [`stufe2_messen`] measures at the audit token of every
//! connection (`sys::macos`, the only place with `unsafe` under Unix; decision of the orchestrator, 16.12.2026: E1 extended
//! to macOS), and the pure core [`stufe2_bewerten`] decides: pid of the token against `LOCAL_PEERPID`, the process still
//! there, its pidversion equal to the one of the token, then `startzeit`, `programm`, `signatur` and `sandbox` into the peer.
//! A failed measurement refuses; under macOS no connection passes without it. Linux has no second stage
//! ([`Stufe2::OhneStufe`]). The folder with a group (`ordner_gruppe`) is built: folder exactly 0750 under macOS, 2750 under
//! Linux, the socket exactly 0660 with the group.

use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rustix::fs::{AtFlags, CWD, Mode, chmodat};
use rustix::net::{
    AddressFamily, SocketAddrUnix, SocketFlags, SocketType, bind, listen, socket_with,
};

use crate::ablauf::Prozessbindung;
use crate::fehler::{Code, Ereignis, Fehler, Grund, Peer, Signatur, System};
use crate::kennung::{Kanalname, Kennung};
use crate::vorgabe::{ClientVorgabe, Erlaubnis, Erwartet, ServerVorgabe, SocketModus};

/// The hello: `pk1` and LF.
const HALLO: &[u8; 4] = b"pk1\n";

/// The bytes `sun_path` holds, the NUL included (macOS 104, Linux 108).
#[cfg(target_os = "macos")]
const SUN_PATH: usize = 104;
#[cfg(not(target_os = "macos"))]
const SUN_PATH: usize = 108;

/// The hook for events, as on the pipe side.
pub(crate) type Haken = Arc<dyn Fn(&Ereignis) + Send + Sync>;

/// What the kernel says about the other end of a connected socket.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Gemessen {
    pub(crate) uid: u32,
    pub(crate) gid: Option<u32>,
    pub(crate) pid: Option<u32>,
}

/// The uid, gid and pid of the other end, or `None` when the kernel does not give the uid (fail closed).
#[cfg(target_os = "linux")]
pub(crate) fn messen(strom: &UnixStream) -> Option<Gemessen> {
    let cred = rustix::net::sockopt::socket_peercred(strom).ok()?;
    Some(Gemessen {
        uid: cred.uid.as_raw(),
        gid: Some(cred.gid.as_raw()),
        pid: u32::try_from(cred.pid.as_raw_nonzero().get()).ok(),
    })
}

/// The uid, gid (the first group of `LOCAL_PEERCRED`) and pid (`LOCAL_PEERPID`) of the other end, or `None` when the kernel
/// does not give the uid (fail closed). The pid may be missing: macOS answers `ENOTCONN` when the peer closed already.
#[cfg(target_os = "macos")]
pub(crate) fn messen(strom: &UnixStream) -> Option<Gemessen> {
    use nix::sys::socket::{getsockopt, sockopt};
    let cred = getsockopt(strom, sockopt::LocalPeerCred).ok()?;
    let pid = getsockopt(strom, sockopt::LocalPeerPid)
        .ok()
        .and_then(|p| u32::try_from(p).ok());
    Some(Gemessen {
        uid: cred.uid(),
        gid: cred.groups().first().copied(),
        pid,
    })
}

/// Any other Unix system has no measured way here: no uid, so no connection (fail closed).
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub(crate) fn messen(_strom: &UnixStream) -> Option<Gemessen> {
    None
}

/// What the second stage under macOS measures at the audit token of the peer (contract, addendum of 04.12.2026, points 1
/// to 6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Stufe2 {
    /// Linux and any other system but macOS: the contract has no second stage there; the first stage holds unchanged. Under
    /// macOS [`stufe2_messen`] never answers this.
    #[cfg_attr(
        all(target_os = "macos", not(test)),
        allow(dead_code, reason = "under macOS every connection is measured")
    )]
    OhneStufe,
    /// The measurement failed: `LOCAL_PEERTOKEN` gave no token (measured U4: the client ended before the measurement).
    #[cfg_attr(
        not(any(test, target_os = "macos")),
        allow(dead_code, reason = "made only by the measurement under macOS")
    )]
    Gescheitert,
    /// The token and what the system says about its process.
    #[cfg_attr(
        not(any(test, target_os = "macos")),
        allow(dead_code, reason = "made only by the measurement under macOS")
    )]
    Gemessen(Tokenwerte),
}

/// The values of the audit token and of the process it names.
#[cfg_attr(
    not(any(test, target_os = "macos")),
    allow(dead_code, reason = "made only by the measurement under macOS")
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Tokenwerte {
    /// `audit_token_to_pid`.
    pub(crate) pid: u32,
    /// `audit_token_to_pidversion`.
    pub(crate) pidversion: u32,
    /// `audit_token_to_euid`: must equal the uid of `LOCAL_PEERCRED`.
    pub(crate) euid: u32,
    /// The process of this pid now; `None` when no process has the pid any more.
    pub(crate) prozess: Option<Prozesswerte>,
}

/// pid and pidversion of the audit token at `accept`: every later reading of the token at the same connection (after the
/// hello, before and after every read) must give the same pair, else the connection is cut (decision of the orchestrator,
/// 16.12.2026, M1 and S2 of the review). Gap that stays (derived): when two processes write shortly one after the other
/// before the server reads, the token names only the last of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Tokenbindung {
    pub(crate) pid: u32,
    pub(crate) pidversion: u32,
}

/// Reads pid and pidversion of the token at the connection now: under macOS `LOCAL_PEERTOKEN`, elsewhere never called
/// (there is no binding).
pub(crate) type TokenLesen = fn(&UnixStream) -> Option<Tokenbindung>;

/// The token reading of the system.
#[cfg(target_os = "macos")]
pub(crate) fn token_lesen(strom: &UnixStream) -> Option<Tokenbindung> {
    use std::os::fd::AsFd;
    crate::sys::macos::token_jetzt(strom.as_fd())
        .map(|(pid, pidversion)| Tokenbindung { pid, pidversion })
}

/// No token outside macOS.
#[cfg(not(target_os = "macos"))]
pub(crate) fn token_lesen(_strom: &UnixStream) -> Option<Tokenbindung> {
    None
}

/// The token at the connection is still the one of the binding: `Ok`, or `pk.pidversion_weicht_ab` when pid or pidversion
/// changed (an `exec`, another sender), or `pk.messung_gescheitert` when there is no token.
pub(crate) fn bindung_halten(
    bindung: Tokenbindung,
    lesen: TokenLesen,
    strom: &UnixStream,
) -> Result<(), Grund> {
    match lesen(strom) {
        None => Err(Grund::MessungGescheitert),
        Some(jetzt) if jetzt != bindung => Err(Grund::PidversionWeichtAb),
        Some(_) => Ok(()),
    }
}

/// What the system says about the process of the pid (`proc_pidinfo`, `proc_pidpath_audittoken`,
/// `sandbox_check_by_audit_token`, the Security framework). `None` is "not measured".
#[cfg_attr(
    not(any(test, target_os = "macos")),
    allow(dead_code, reason = "made only by the measurement under macOS")
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Prozesswerte {
    /// `p_idversion` from `PROC_PIDUNIQIDENTIFIERINFO`, read before and after the other values; `None` when it is not
    /// readable or changed in between.
    pub(crate) pidversion: Option<u32>,
    /// Microseconds since 1970 from `PROC_PIDTBSDINFO`, or, where that gives none, `p_uniqueid` of the process.
    pub(crate) startzeit: Option<u64>,
    /// The program path at the token.
    pub(crate) programm: Option<String>,
    /// The code signature at the token.
    pub(crate) signatur: Option<Signatur>,
    /// The sandbox flag at the token.
    pub(crate) sandbox: Option<bool>,
}

/// The fields of the peer the second stage fills.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Stufe2Felder {
    pub(crate) startzeit: Option<u64>,
    pub(crate) programm: Option<String>,
    pub(crate) signatur: Option<Signatur>,
    pub(crate) sandbox: Option<bool>,
    /// pid and pidversion of the token at `accept`; `None` without a second stage.
    pub(crate) bindung: Option<Tokenbindung>,
}

/// The measurement of the second stage at a connected socket under macOS (contract, addendum of 04.12.2026, points 1 to 6):
/// the token (`LOCAL_PEERTOKEN`), its pid and pidversion, the pidversion of the process of the pid, then start time,
/// program, signature and sandbox flag, and the pidversion once more. A token that cannot be read is
/// [`Stufe2::Gescheitert`]; a pidversion that changed between both reads is `None`, which [`stufe2_bewerten`] refuses.
#[cfg(target_os = "macos")]
pub(crate) fn stufe2_messen(strom: &UnixStream) -> Stufe2 {
    use crate::sys::macos::{self, Pidversion};
    use std::os::fd::AsFd;
    let Some(t) = macos::token(strom.as_fd()) else {
        return Stufe2::Gescheitert;
    };
    let Some((pid, pidversion)) = macos::pid_und_version(t) else {
        return Stufe2::Gescheitert;
    };
    let euid = macos::euid(t);
    let vorher = match macos::pidversion(pid) {
        Pidversion::KeinProzess => {
            return Stufe2::Gemessen(Tokenwerte {
                pid,
                pidversion,
                euid,
                prozess: None,
            });
        }
        Pidversion::Ist(v, u) => Some((v, u)),
        Pidversion::Unbekannt => None,
    };
    // the start time; where `PROC_PIDTBSDINFO` gives none (a process of another uid, derived from xnu), the unique id of
    // the process in its place (decision of the orchestrator, 16.12.2026, S4): both are only compared for equality
    let startzeit = macos::startzeit(pid).or(vorher.map(|(_, u)| u));
    let vorher = vorher.map(|(v, _)| v);
    let programm = macos::programm(t);
    let signatur = macos::signatur(t);
    let sandbox = macos::sandbox(t);
    let prozess = match macos::pidversion(pid) {
        Pidversion::KeinProzess => None,
        Pidversion::Ist(v, _) => Some(Prozesswerte {
            pidversion: vorher.filter(|a| *a == v),
            startzeit,
            programm,
            signatur,
            sandbox,
        }),
        Pidversion::Unbekannt => Some(Prozesswerte {
            pidversion: None,
            startzeit,
            programm,
            signatur,
            sandbox,
        }),
    };
    Stufe2::Gemessen(Tokenwerte {
        pid,
        pidversion,
        euid,
        prozess,
    })
}

/// Any other system has no second stage.
#[cfg(not(target_os = "macos"))]
pub(crate) fn stufe2_messen(_strom: &UnixStream) -> Stufe2 {
    Stufe2::OhneStufe
}

/// The order of the second stage over its measurement, after the uid and before the list (step 5, `pk.prozess_gewechselt`).
/// Fail closed: a failed token, a pid that differs from `LOCAL_PEERPID` or a pidversion that is missing refuses with
/// `pk.messung_gescheitert` (with `prozess_pflicht`: `pk.prozess_nicht_offen`); a pid without a process is
/// `pk.prozess_beendet`, another pidversion `pk.pidversion_weicht_ab`. An effective uid of the token other than the uid of
/// `LOCAL_PEERCRED` (`uid_kern`) is `pk.messung_gescheitert` (with `prozess_pflicht` `pk.prozess_nicht_offen`; decision of the
/// orchestrator, 16.12.2026, S1). Only [`Stufe2::OhneStufe`] (not macOS) passes without values; a pass fills the binding of
/// the token.
pub(crate) fn stufe2_bewerten(
    s: &Stufe2,
    uid_kern: u32,
    pid_kern: Option<u32>,
    prozess_pflicht: bool,
) -> Result<Stufe2Felder, Grund> {
    let unmessbar = if prozess_pflicht {
        Grund::ProzessNichtOffen
    } else {
        Grund::MessungGescheitert
    };
    let t = match s {
        Stufe2::OhneStufe => return Ok(Stufe2Felder::default()),
        Stufe2::Gescheitert => return Err(unmessbar),
        Stufe2::Gemessen(t) => t,
    };
    if pid_kern.is_some_and(|p| p != t.pid) || t.euid != uid_kern {
        return Err(unmessbar);
    }
    let Some(p) = &t.prozess else {
        return Err(Grund::ProzessBeendet);
    };
    match p.pidversion {
        None => Err(unmessbar),
        Some(v) if v != t.pidversion => Err(Grund::PidversionWeichtAb),
        Some(_) => Ok(Stufe2Felder {
            startzeit: p.startzeit,
            programm: p.programm.clone(),
            signatur: p.signatur.clone(),
            sandbox: p.sandbox,
            bindung: Some(Tokenbindung {
                pid: t.pid,
                pidversion: t.pidversion,
            }),
        }),
    }
}

fn system() -> System {
    if cfg!(target_os = "macos") {
        System::Macos
    } else {
        System::Linux
    }
}

/// Start time and program of a pid where the system shows them without rights (Linux `/proc`), else `None`.
fn prozessdaten(pid: Option<u32>) -> (Option<u64>, Option<String>) {
    let Some(pid) = pid else {
        return (None, None);
    };
    if !cfg!(target_os = "linux") {
        return (None, None);
    }
    let startzeit = std::fs::read_to_string(format!("/proc/{pid}/stat"))
        .ok()
        .and_then(|s| startzeit_aus_stat(&s));
    let programm = std::fs::read_link(format!("/proc/{pid}/exe"))
        .ok()
        .and_then(|p| p.to_str().map(str::to_owned));
    (startzeit, programm)
}

/// Field 22 of `/proc/<pid>/stat`: counted after the last `)`, which ends the name of the program.
pub(crate) fn startzeit_aus_stat(stat: &str) -> Option<u64> {
    let rest = &stat[stat.rfind(')')? + 1..];
    // after `)` come field 3 (state) and onwards: field 22 is the 20th of them
    rest.split_ascii_whitespace().nth(19)?.parse().ok()
}

fn peer_von(g: Option<Gemessen>) -> Peer {
    let mut peer = Peer::leer(system());
    if let Some(g) = g {
        let (startzeit, programm) = prozessdaten(g.pid);
        peer.uid = Some(g.uid);
        peer.gid = g.gid;
        peer.pid = g.pid;
        peer.startzeit = startzeit;
        peer.programm = programm;
    }
    peer
}

fn pfad_von(ordner: &Path, name: &Kanalname) -> PathBuf {
    ordner.join(format!("{}.sock", name.als_str()))
}

/// The folder passes "Server anlegen" step 2: a folder, no link (`lstat`), of the own effective uid, mode exactly 0700.
pub(crate) fn ordner_gut(ordner: &Path, euid: u32) -> bool {
    std::fs::symlink_metadata(ordner).is_ok_and(|m| {
        m.file_type().is_dir() && m.uid() == euid && m.permissions().mode() & 0o7777 == 0o700
    })
}

/// The kind, owner, group and mode bits of one file, as `lstat` gives them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Form {
    pub(crate) ordner: bool,
    pub(crate) socket: bool,
    pub(crate) uid: u32,
    pub(crate) gid: u32,
    /// The bits `0o7777`.
    pub(crate) modus: u32,
}

/// `lstat` of the path as a [`Form`], `None` when it cannot be read.
fn form(pfad: &Path) -> Option<Form> {
    let m = std::fs::symlink_metadata(pfad).ok()?;
    Some(Form {
        ordner: m.file_type().is_dir(),
        socket: m.file_type().is_socket(),
        uid: m.uid(),
        gid: m.gid(),
        modus: m.permissions().mode() & 0o7777,
    })
}

/// The mode of a folder with a group: macOS exactly 0750, a setgid bit is a breach there, so that there is one form only
/// (contract, addendum of 16.12.2026, point 1); Linux exactly 2710 (version 2, addendum 17.12.2026): the setgid bit gives a new
/// socket the group of the folder there (measured L-2), and the group may only pass through the folder, not list it.
/// alt: Linux exactly 2750.
pub(crate) const ORDNER_GRUPPE_MODUS: u32 = if cfg!(target_os = "macos") {
    0o750
} else {
    0o2710
};

/// With `ordner_gruppe`: the folder is a folder (no link), of the own effective uid, of the group `gruppe`, with exactly the
/// mode `modus` ([`ORDNER_GRUPPE_MODUS`] of the system).
pub(crate) fn ordner_gruppe_gut(f: Option<Form>, euid: u32, gruppe: u32, modus: u32) -> bool {
    f.is_some_and(|f| f.ordner && f.uid == euid && f.gid == gruppe && f.modus == modus)
}

/// With `ordner_gruppe`, after `bind` and `chmod`: the socket is a socket of the own effective uid, of the group `gruppe`,
/// mode exactly 0660.
pub(crate) fn socket_gruppe_gut(f: Option<Form>, euid: u32, gruppe: u32) -> bool {
    f.is_some_and(|f| f.socket && f.uid == euid && f.gid == gruppe && f.modus == 0o660)
}

/// The effective uid of the own process (`geteuid` over `rustix`, no `unsafe` here); the call cannot fail.
pub(crate) fn eigene_uid() -> u32 {
    rustix::process::geteuid().as_raw()
}

/// The start check of a role program (decision of the orchestrator, 16.12.2026, M1 point 2): no open descriptor from 3 on is
/// a socket of the family `AF_UNIX`. Such a socket came from the parent or was opened before the check; either way the program
/// must not use it. `pk.geerbter_socket` when one is open, `pk.io` when the list or a measurement fails (fail closed).
pub(crate) fn geerbte_sockets_pruefen() -> Result<(), Fehler> {
    for fd in offene_nummern()? {
        if fd >= 3 && unix_socket(fd)? {
            return Err(Fehler::neu(Code::GeerbterSocket));
        }
    }
    Ok(())
}

/// The folder that lists the open descriptors of the own process.
#[cfg(target_os = "macos")]
const FD_ORDNER: &str = "/dev/fd";
#[cfg(not(target_os = "macos"))]
const FD_ORDNER: &str = "/proc/self/fd";

fn io_fehler(e: &io::Error) -> Fehler {
    Fehler::os(Code::Io, e.raw_os_error().unwrap_or(0))
}

/// The numbers of the open descriptors. The list is read first and checked after: the descriptor of the folder itself is then
/// closed again and counts as no socket. A name that is no number is no measurement.
fn offene_nummern() -> Result<Vec<i32>, Fehler> {
    let mut nummern = Vec::new();
    for eintrag in std::fs::read_dir(FD_ORDNER).map_err(|e| io_fehler(&e))? {
        let eintrag = eintrag.map_err(|e| io_fehler(&e))?;
        let fd = eintrag
            .file_name()
            .to_str()
            .and_then(|n| n.parse::<i32>().ok())
            .ok_or(Fehler::neu(Code::Io))?;
        nummern.push(fd);
    }
    Ok(nummern)
}

/// macOS: kind and family over `fstat` and `getsockname` (the only `unsafe` sits in `sys/macos.rs`).
#[cfg(target_os = "macos")]
fn unix_socket(fd: i32) -> Result<bool, Fehler> {
    crate::sys::macos::unix_socket(fd).ok_or(Fehler::neu(Code::Io))
}

/// Linux without `unsafe`: the link `/proc/self/fd/<n>` names a socket as `socket:[<inode>]`; the socket has the family
/// `AF_UNIX` when its inode stands in `/proc/self/net/unix` (column 7). A number closed in between counts as no socket.
#[cfg(target_os = "linux")]
fn unix_socket(fd: i32) -> Result<bool, Fehler> {
    let ziel = match std::fs::read_link(format!("{FD_ORDNER}/{fd}")) {
        Ok(z) => z,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(io_fehler(&e)),
    };
    let Some(inode) = ziel
        .to_str()
        .and_then(|z| z.strip_prefix("socket:["))
        .and_then(|z| z.strip_suffix(']'))
    else {
        return Ok(false);
    };
    let tabelle = std::fs::read_to_string("/proc/self/net/unix").map_err(|e| io_fehler(&e))?;
    Ok(tabelle
        .lines()
        .skip(1)
        .any(|z| z.split_whitespace().nth(6) == Some(inode)))
}

/// Any other Unix: no measurement, so no role program starts (fail closed).
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn unix_socket(_: i32) -> Result<bool, Fehler> {
    Err(Fehler::neu(Code::NichtUnterstuetzt))
}

/// At the path lies a file with this device and inode (`lstat`, no link followed).
fn ist_eigen(pfad: &Path, geraet: u64, inode: u64) -> bool {
    std::fs::symlink_metadata(pfad).is_ok_and(|m| m.dev() == geraet && m.ino() == inode)
}

/// Removes the file at the path only when device and inode are still the given ones: a file someone else put there stays.
pub(crate) fn entfernen_wenn_eigen(pfad: &Path, geraet: u64, inode: u64) {
    if ist_eigen(pfad, geraet, inode) {
        let _ = std::fs::remove_file(pfad);
    }
}

/// The path has fewer bytes than `sun_path` holds (the NUL counts).
pub(crate) fn pfad_kurz_genug(pfad: &Path) -> bool {
    pfad.as_os_str().len() < SUN_PATH
}

/// Step 6: the first fitting permission. `pk.uid_nicht_erlaubt` when no permission has the uid, `pk.gid_falsch` when every
/// one with the uid fixes another gid.
pub(crate) fn erlaubt(liste: &[Erlaubnis], uid: u32, gid: Option<u32>) -> Result<(), Grund> {
    let mut mit_uid = false;
    for e in liste {
        if let Erlaubnis::Unix { uid: u, gid: g } = e
            && *u == uid
        {
            mit_uid = true;
            if g.is_none() || *g == gid {
                return Ok(());
            }
        }
    }
    Err(if mit_uid {
        Grund::GidFalsch
    } else {
        Grund::UidNichtErlaubt
    })
}

/// Reads the hello within the deadline: `Ok` for exactly `pk1` LF, `pk.hallo_falsch` as soon as the bytes cannot begin it,
/// `pk.hallo_fehlt` at the end of the connection or the deadline before four fitting bytes. The reads go through
/// [`frist::Strom`]: each gets the time left as its limit, and one that `EINTR` interrupted (a child of another thread
/// that ended) is tried again while time is left.
pub(crate) fn hallo_lesen(strom: &mut UnixStream, frist: Duration) -> Result<(), Grund> {
    let mut strom = frist::Strom::mit_frist(&*strom, frist);
    let mut da = 0usize;
    let mut puffer = [0u8; 4];
    while da < HALLO.len() {
        // the end of the connection, the end of the time (`TimedOut` of `frist`, `WouldBlock` of the socket) and any
        // other error end the wait (fail closed)
        let n = strom.read(&mut puffer[da..]).unwrap_or(0);
        if n == 0 {
            return Err(Grund::HalloFehlt);
        }
        if puffer[da..da + n] != HALLO[da..da + n] {
            return Err(Grund::HalloFalsch);
        }
        da += n;
    }
    Ok(())
}

/// The error of a read of a connection ([`Verbindung::lesen`]): a deadline that passes is `TimedOut`, an interrupted read
/// keeps the kind `Interrupted`, any other error is `pk.io` with `os_fehler`.
fn lesefehler(e: &io::Error) -> io::Error {
    // a blocking socket gives `EAGAIN` only when a deadline is set
    if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) {
        io::Error::new(ErrorKind::TimedOut, Fehler::neu(Code::Io))
    } else if e.kind() == ErrorKind::Interrupted {
        // a signal (SIGCHLD of a child that another thread started) ended the read early: `read_exact` and the other
        // readers of `std` read again on this kind, a `pk.io` would end them
        io::Error::new(ErrorKind::Interrupted, Fehler::neu(Code::Io))
    } else {
        io::Error::other(Fehler::os(Code::Io, e.raw_os_error().unwrap_or(0)))
    }
}

/// A stream socket that is closed on `exec`: under Linux in one call, under macOS (no `SOCK_CLOEXEC`) right after it.
fn socket(fehler: &dyn Fn(rustix::io::Errno) -> Fehler) -> Result<std::os::fd::OwnedFd, Fehler> {
    #[cfg(target_os = "linux")]
    let fd = socket_with(
        AddressFamily::UNIX,
        SocketType::STREAM,
        SocketFlags::CLOEXEC,
        None,
    )
    .map_err(fehler)?;
    #[cfg(not(target_os = "linux"))]
    let fd = {
        let fd = socket_with(
            AddressFamily::UNIX,
            SocketType::STREAM,
            SocketFlags::empty(),
            None,
        )
        .map_err(fehler)?;
        rustix::io::fcntl_setfd(&fd, rustix::io::FdFlags::CLOEXEC).map_err(fehler)?;
        fd
    };
    Ok(fd)
}

/// The mode bits as the type of the system (`mode_t` has 32 bits under Linux, 16 under macOS).
#[cfg_attr(
    target_os = "linux",
    allow(
        clippy::useless_conversion,
        reason = "mode_t is u32 under Linux, u16 under macOS"
    )
)]
fn modus(bits: u32) -> Option<Mode> {
    Some(Mode::from_raw_mode(bits.try_into().ok()?))
}

/// The server of the Unix side.
pub(crate) struct Server {
    hoerer: UnixListener,
    kanal: Kanalname,
    pfad: PathBuf,
    geraet: u64,
    inode: u64,
    erlaubt: Vec<Erlaubnis>,
    hallo_frist: Duration,
    prozess_pflicht: bool,
    pub(crate) haken: Option<Haken>,
    /// How the token is read again after the hello and at every read (the system; tests set their own).
    pub(crate) token_lesen: TokenLesen,
}

impl Server {
    /// "Server anlegen" steps 2 to 5 under Unix (step 1, the check of the settings, is done by the caller). With
    /// `ordner_gruppe` the folder has this group and exactly [`ORDNER_GRUPPE_MODUS`], the mode of the settings is 0660, and
    /// the socket is checked after `chmod` and before `listen`: of the own uid, of this group, exactly 0660, else
    /// `pk.ordner_rechte`. On every error after `bind` the new socket goes, but only while device and inode at the path are
    /// still the ones `lstat` gave right after `bind`.
    pub(crate) fn anlegen(v: ServerVorgabe) -> Result<Self, Fehler> {
        let ordner_gruppe = v.ordner_gruppe;
        let ort = v.unix.ok_or(Fehler::neu(Code::VorgabeUngueltig))?;
        if ordner_gruppe.is_some() && ort.modus != SocketModus::M0660 {
            return Err(Fehler::neu(Code::VorgabeUngueltig));
        }
        let euid = eigene_uid();
        let ordner_passt = match ordner_gruppe {
            None => ordner_gut(&ort.ordner, euid),
            Some(g) => ordner_gruppe_gut(form(&ort.ordner), euid, g, ORDNER_GRUPPE_MODUS),
        };
        if !ordner_passt {
            return Err(Fehler::neu(Code::OrdnerRechte));
        }
        let pfad = pfad_von(&ort.ordner, &v.name);
        if !pfad_kurz_genug(&pfad) {
            return Err(Fehler::neu(Code::PfadZuLang));
        }
        // anything at the path, even an orphaned socket, a file or a (dangling) link: no fallback, nothing is removed. The
        // check uses `lstat`, because under macOS `bind` follows a dangling link instead of failing with `EADDRINUSE`.
        let belegt = std::fs::symlink_metadata(&pfad)
            .map_or_else(|e| e.kind() != ErrorKind::NotFound, |_| true);
        if belegt {
            return Err(Fehler::neu(Code::NameBelegt));
        }
        let fehler =
            |e: rustix::io::Errno| Fehler::os(Code::AnlegenFehlgeschlagen, e.raw_os_error());
        let fd = socket(&fehler)?;
        let adresse = SocketAddrUnix::new(&pfad).map_err(|_| Fehler::neu(Code::PfadZuLang))?;
        // a name taken between the check and `bind` (only the own user can do that, the folder is 0700; with a group the
        // group may only pass through, 2710) fails closed
        bind(&fd, &adresse).map_err(fehler)?;
        // device and inode of the new socket at once: only a file with both is the own one and may go on an error. Without
        // them nothing at the path is removed.
        let eigen = std::fs::symlink_metadata(&pfad)
            .ok()
            .filter(|m| m.file_type().is_socket())
            .map(|m| (m.dev(), m.ino()));
        let Some((geraet, inode)) = eigen else {
            return Err(Fehler::neu(Code::AnlegenFehlgeschlagen));
        };
        // the mode before `listen`: until then no one can connect (the folder is 0700, or of the group)
        let gebunden = (|| {
            let m = modus(ort.modus.bits()).ok_or(Fehler::neu(Code::AnlegenFehlgeschlagen))?;
            chmodat(CWD, &pfad, m, AtFlags::empty()).map_err(fehler)?;
            // with a group: the socket after `chmod` and before `listen`; the group of the folder may have changed since its
            // check, then the socket carries a foreign group
            if let Some(g) = ordner_gruppe
                && !socket_gruppe_gut(form(&pfad), euid, g)
            {
                return Err(Fehler::neu(Code::OrdnerRechte));
            }
            listen(&fd, 64).map_err(fehler)?;
            // still the own socket after `listen`
            if !ist_eigen(&pfad, geraet, inode) {
                return Err(Fehler::neu(Code::AnlegenFehlgeschlagen));
            }
            Ok(())
        })();
        if let Err(e) = gebunden {
            entfernen_wenn_eigen(&pfad, geraet, inode);
            return Err(e);
        }
        Ok(Self {
            hoerer: UnixListener::from(fd),
            kanal: v.name,
            pfad,
            geraet,
            inode,
            erlaubt: v.erlaubt,
            hallo_frist: v.hallo_frist,
            prozess_pflicht: v.prozess_pflicht,
            haken: None,
            token_lesen,
        })
    }

    fn abweisen(&self, strom: UnixStream, grund: Grund, peer: Option<Peer>) -> Ereignis {
        let ereignis = Ereignis {
            kanal: self.kanal.clone(),
            grund,
            peer,
        };
        if let Some(haken) = &self.haken {
            haken(&ereignis);
        }
        let _ = strom.shutdown(std::net::Shutdown::Both);
        drop(strom);
        ereignis
    }

    /// "Annehmen und Messen" under Unix: the kernel measures at once after `accept`, then the hello, then the checks.
    pub(crate) fn annehmen(&self) -> Result<Annahme, Fehler> {
        let (strom, _) = self
            .hoerer
            .accept()
            .map_err(|e| Fehler::os(Code::Io, e.raw_os_error().unwrap_or(0)))?;
        let gemessen = messen(&strom);
        let stufe2 = stufe2_messen(&strom);
        Ok(self.pruefen(strom, gemessen, &stufe2))
    }

    /// Steps 3 to 6 for a connection the kernel measured as `gemessen` (`None`: no uid) and the second stage measured as
    /// `stufe2` (macOS; [`Stufe2::OhneStufe`] keeps the first stage).
    fn pruefen(
        &self,
        mut strom: UnixStream,
        gemessen: Option<Gemessen>,
        stufe2: &Stufe2,
    ) -> Annahme {
        let mut peer = peer_von(gemessen);
        if let Err(grund) = hallo_lesen(&mut strom, self.hallo_frist) {
            return Annahme::Abgewiesen(self.abweisen(strom, grund, Some(peer)));
        }
        let Some(g) = gemessen else {
            return Annahme::Abgewiesen(self.abweisen(
                strom,
                Grund::MessungGescheitert,
                Some(peer),
            ));
        };
        if self.prozess_pflicht && g.pid.is_none() {
            return Annahme::Abgewiesen(self.abweisen(strom, Grund::ProzessNichtOffen, Some(peer)));
        }
        // the second stage after the uid and before the list (`pk.peer_unmessbar`, `pk.prozess_gewechselt`)
        let tokenbindung = match stufe2_bewerten(stufe2, g.uid, g.pid, self.prozess_pflicht) {
            Ok(f) => {
                if *stufe2 != Stufe2::OhneStufe {
                    peer.startzeit = f.startzeit;
                    peer.programm = f.programm;
                    peer.signatur = f.signatur;
                    peer.sandbox = f.sandbox;
                }
                f.bindung
            }
            Err(grund) => return Annahme::Abgewiesen(self.abweisen(strom, grund, Some(peer))),
        };
        // the token after the hello: the same pid and pidversion as at `accept` (an `exec` or another sender in between
        // cuts the connection; decision of the orchestrator, 16.12.2026, M1)
        if let Some(b) = tokenbindung
            && let Err(grund) = bindung_halten(b, self.token_lesen, &strom)
        {
            return Annahme::Abgewiesen(self.abweisen(strom, grund, Some(peer)));
        }
        if let Err(grund) = erlaubt(&self.erlaubt, g.uid, g.gid) {
            return Annahme::Abgewiesen(self.abweisen(strom, grund, Some(peer)));
        }
        let _ = strom.set_read_timeout(None);
        Annahme::Vorlaeufig(Vorlaeufig {
            strom: Some(strom),
            prozess: bindung(&peer),
            peer,
            kanal: self.kanal.clone(),
            haken: self.haken.clone(),
            tokenbindung,
            token_lesen: self.token_lesen,
        })
    }
}

impl Drop for Server {
    /// Removes the socket only when device and inode are still the own (a socket someone else put there stays).
    fn drop(&mut self) {
        if std::fs::symlink_metadata(&self.pfad)
            .is_ok_and(|m| m.dev() == self.geraet && m.ino() == self.inode)
        {
            let _ = std::fs::remove_file(&self.pfad);
        }
    }
}

/// The outcome of `annehmen` under Unix.
pub(crate) enum Annahme {
    Vorlaeufig(Vorlaeufig),
    Abgewiesen(Ereignis),
}

/// A client the list allows; no byte went back yet.
pub(crate) struct Vorlaeufig {
    strom: Option<UnixStream>,
    prozess: Option<Prozessbindung>,
    pub(crate) peer: Peer,
    kanal: Kanalname,
    haken: Option<Haken>,
    tokenbindung: Option<Tokenbindung>,
    token_lesen: TokenLesen,
}

impl Vorlaeufig {
    pub(crate) fn prozess(&self) -> Option<&Prozessbindung> {
        self.prozess.as_ref()
    }

    /// Sends the hello back and hands the connection over.
    pub(crate) fn bestaetigen(mut self) -> Result<Verbindung, Fehler> {
        let mut strom = self.strom.take().ok_or(Fehler::neu(Code::Io))?;
        strom
            .write_all(HALLO)
            .map_err(|e| Fehler::os(Code::Io, e.raw_os_error().unwrap_or(0)))?;
        Ok(Verbindung {
            strom,
            prozess: self.prozess.take(),
            peer: self.peer.clone(),
            tokenbindung: self.tokenbindung,
            token_lesen: self.token_lesen,
            abgebrochen: false,
        })
    }

    /// The event `pk.aufrufer_abgewiesen` to the hook, then the end without an answer.
    pub(crate) fn ablehnen(mut self, grund: Kennung) -> Ereignis {
        let ereignis = Ereignis {
            kanal: self.kanal.clone(),
            grund: Grund::Aufrufer(grund),
            peer: Some(self.peer.clone()),
        };
        if let Some(haken) = &self.haken {
            haken(&ereignis);
        }
        if let Some(strom) = self.strom.take() {
            let _ = strom.shutdown(std::net::Shutdown::Both);
        }
        ereignis
    }
}

fn bindung(peer: &Peer) -> Option<Prozessbindung> {
    peer.pid.map(|pid| Prozessbindung {
        pid,
        startzeit: peer.startzeit,
    })
}

/// A connection after the handshake: a byte stream.
pub(crate) struct Verbindung {
    strom: UnixStream,
    prozess: Option<Prozessbindung>,
    pub(crate) peer: Peer,
    /// Server side under macOS: pid and pidversion of the token at `accept`; every read checks them before and after.
    tokenbindung: Option<Tokenbindung>,
    token_lesen: TokenLesen,
    /// Set by a token that changed: every later read and write fails, the connection does not go on without its role.
    abgebrochen: bool,
}

impl Verbindung {
    /// The token at the connection is still the one of `accept` (server side under macOS; without a binding always `Ok`).
    /// A change cuts the connection for good: `pk.prozess_gewechselt` now and at every later read and write.
    pub(crate) fn token_pruefen(&mut self) -> Result<(), Fehler> {
        if self.abgebrochen {
            return Err(Fehler::neu(Code::ProzessGewechselt));
        }
        let Some(b) = self.tokenbindung else {
            return Ok(());
        };
        if let Err(grund) = bindung_halten(b, self.token_lesen, &self.strom) {
            self.abgebrochen = true;
            let _ = self.strom.shutdown(std::net::Shutdown::Both);
            return Err(Fehler::neu(grund.code()));
        }
        Ok(())
    }

    pub(crate) fn prozess(&self) -> Option<&Prozessbindung> {
        self.prozess.as_ref()
    }

    /// Limits every following read (contract, "Lesefrist"). The system takes no zero: a zero is the shortest deadline it
    /// takes, so it never means "no deadline".
    pub(crate) fn lesefrist(&mut self, frist: Option<Duration>) {
        let _ = self
            .strom
            .set_read_timeout(frist.map(|f| f.max(Duration::from_micros(1))));
    }

    /// A deadline that passes is `TimedOut` (Unix gives `EAGAIN`), as on the pipe side; an interrupted read (`EINTR`)
    /// keeps the kind `Interrupted`, so that the caller reads again; any other error is `pk.io` with `os_fehler`. The
    /// end of the other side stays a read of 0 bytes. With a token binding (server side under macOS) the token is checked
    /// before and after every read; a change is `pk.prozess_gewechselt` and cuts the connection ([`Self::token_pruefen`]).
    /// The end of the other side (0 bytes) carries no data and is not checked after the read.
    pub(crate) fn lesen(&mut self, puffer: &mut [u8]) -> io::Result<usize> {
        self.token_pruefen().map_err(io::Error::other)?;
        let n = self.strom.read(puffer).map_err(|e| lesefehler(&e))?;
        if n > 0 {
            self.token_pruefen().map_err(io::Error::other)?;
        }
        Ok(n)
    }

    pub(crate) fn schreiben(&mut self, daten: &[u8]) -> io::Result<usize> {
        if self.abgebrochen {
            return Err(io::Error::other(Fehler::neu(Code::ProzessGewechselt)));
        }
        self.strom
            .write(daten)
            .map_err(|e| io::Error::other(Fehler::os(Code::Io, e.raw_os_error().unwrap_or(0))))
    }
}

/// The client's check of the server, before any byte: `pk.server_unmessbar` without a uid, `pk.falscher_server` with
/// another one.
fn server_pruefen(gemessen: Option<Gemessen>, erwartet: u32) -> Result<Gemessen, Fehler> {
    let g = gemessen.ok_or(Fehler::neu(Code::ServerUnmessbar))?;
    if g.uid == erwartet {
        Ok(g)
    } else {
        Err(Fehler::neu(Code::FalscherServer))
    }
}

/// "Client verbinden" under Unix: connect within `frist`, measure the uid of the server and compare it with the expected one
/// before any byte, then (with `hallo`) the hello and its answer.
pub(crate) fn verbinden(v: &ClientVorgabe, hallo: bool) -> Result<Verbindung, Fehler> {
    let Erwartet::Unix { uid: erwartet } = v.erwartet else {
        return Err(Fehler::neu(Code::VorgabeUngueltig));
    };
    let ordner = v
        .unix_ordner
        .as_ref()
        .ok_or(Fehler::neu(Code::VorgabeUngueltig))?;
    let pfad = pfad_von(ordner, &v.name);
    let ende = Instant::now() + v.frist;
    // a blocking connect: `EAGAIN` does not come from it (open: a full backlog may hold it beyond `frist` under Linux)
    let mut strom = UnixStream::connect(&pfad).map_err(|e| {
        let code = if e.kind() == ErrorKind::PermissionDenied {
            Code::ZugriffVerweigert
        } else {
            Code::NichtErreichbar
        };
        Fehler::os(code, e.raw_os_error().unwrap_or(0))
    })?;
    let g = server_pruefen(messen(&strom), erwartet)?;
    let peer = peer_von(Some(g));
    let prozess = bindung(&peer);
    if hallo {
        let abgewiesen = || Fehler::neu(Code::Abgewiesen);
        let rest = ende.saturating_duration_since(Instant::now());
        if rest.is_zero() {
            return Err(abgewiesen());
        }
        strom
            .set_write_timeout(Some(rest))
            .map_err(|_| abgewiesen())?;
        strom.write_all(HALLO).map_err(|_| abgewiesen())?;
        hallo_lesen(&mut strom, ende.saturating_duration_since(Instant::now()))
            .map_err(|_| abgewiesen())?;
        let _ = strom.set_read_timeout(None);
        let _ = strom.set_write_timeout(None);
    }
    // the client side binds no token: it connected itself (`connect`), it never takes a descriptor it did not open
    Ok(Verbindung {
        strom,
        prozess,
        peer,
        tokenbindung: None,
        token_lesen,
        abgebrochen: false,
    })
}

#[cfg(test)]
#[allow(
    clippy::many_single_char_names,
    reason = "server, client, folder and stream ends are short names in the tests"
)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use crate::vorgabe::UnixOrt;

    /// The longest time the body of a test with a server and a client may take. The bodies take well under a second.
    const TEST_FRIST: Duration = Duration::from_secs(15);

    /// Runs the body of a test on a thread of its own and waits for it at most `TEST_FRIST`. A body that blocks (a server
    /// that waits for a client that never came, a read without a limit, a loop) fails the test with a message instead of
    /// keeping the test program waiting; the thread stays behind and ends with the program. A panic of the body is passed on.
    fn mit_frist(koerper: impl FnOnce() + Send + 'static) {
        let (ende, warten) = std::sync::mpsc::channel::<()>();
        let faden = std::thread::spawn(move || {
            let _melde = ende;
            koerper();
        });
        // the sender is dropped when the body ends or panics: `Disconnected` is the end, `Timeout` the hang
        let r = warten.recv_timeout(TEST_FRIST);
        assert!(
            !matches!(r, Err(std::sync::mpsc::RecvTimeoutError::Timeout)),
            "the body of the test did not end within {TEST_FRIST:?}"
        );
        if let Err(e) = faden.join() {
            std::panic::resume_unwind(e);
        }
    }

    /// A folder 0700 of the test, short enough for `sun_path`; removed at the end.
    struct Ordner(PathBuf);

    impl Ordner {
        fn neu(name: &str) -> Self {
            let basis = std::env::temp_dir().canonicalize().expect("tmp");
            let p = basis.join(format!("pk{}{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&p);
            std::fs::create_dir(&p).expect("dir");
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o700)).expect("chmod");
            Self(p)
        }
    }

    impl Drop for Ordner {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn ich() -> (u32, u32) {
        (
            rustix::process::geteuid().as_raw(),
            rustix::process::getegid().as_raw(),
        )
    }

    fn kanal() -> Kanalname {
        Kennung::neu("k-beispiel").expect("form")
    }

    fn vorgabe(o: &Ordner, erlaubt: Vec<Erlaubnis>) -> ServerVorgabe {
        let mut v = ServerVorgabe::neu(kanal(), erlaubt, 4);
        v.unix = Some(UnixOrt {
            ordner: o.0.clone(),
            modus: SocketModus::M0600,
        });
        // the default of the contract (2 s): under load the server measures more slowly; only the one case that waits for
        // the end of the deadline takes it whole
        v.hallo_frist = Duration::from_secs(2);
        v
    }

    fn eigene(o: &Ordner) -> ServerVorgabe {
        vorgabe(
            o,
            vec![Erlaubnis::Unix {
                uid: ich().0,
                gid: None,
            }],
        )
    }

    fn client(o: &Ordner, uid: u32) -> ClientVorgabe {
        ClientVorgabe {
            name: kanal(),
            erwartet: Erwartet::Unix { uid },
            // as long as the longest client of the Unix callers (5 s): a client that gives up before the server measured
            // ends the connection, and the server then refuses fail closed (see
            // `ein_client_der_nach_der_messung_geht_scheitert_an_der_bindung`); no test waits for this deadline to run out
            frist: Duration::from_secs(5),
            unix_ordner: Some(o.0.clone()),
        }
    }

    fn grund(a: Annahme) -> Grund {
        match a {
            Annahme::Abgewiesen(e) => e.grund,
            Annahme::Vorlaeufig(_) => panic!("accepted"),
        }
    }

    /// The accepted connection; a refusal fails the test with its reason, so that every red run names the stage.
    fn durch(a: Annahme) -> Vorlaeufig {
        match a {
            Annahme::Vorlaeufig(vl) => vl,
            Annahme::Abgewiesen(e) => {
                panic!("refused: {:?} ({})", e.grund, e.grund.code().als_str())
            }
        }
    }

    #[test]
    fn ein_eigener_client_kommt_durch_und_beide_seiten_kennen_die_gegenseite() {
        mit_frist(|| {
            let o = Ordner::neu("gut");
            let s = Server::anlegen(eigene(&o)).expect("server");
            let pfad = o.0.join("k-beispiel.sock");
            let m = std::fs::symlink_metadata(&pfad).expect("socket");
            assert!(m.file_type().is_socket());
            assert_eq!(m.permissions().mode() & 0o777, 0o600);
            std::thread::scope(|t| {
                let c = t.spawn(|| {
                    let mut v = verbinden(&client(&o, ich().0), true).expect("connect");
                    assert_eq!(v.peer.uid, Some(ich().0));
                    assert_eq!(v.prozess().map(|p| p.pid), Some(std::process::id()));
                    v.schreiben(b"ping").expect("write");
                    let mut b = [0u8; 4];
                    voll_lesen(&mut v, &mut b);
                    assert_eq!(&b, b"pong");
                });
                let vl = durch(s.annehmen().expect("accept"));
                assert_eq!(vl.peer.uid, Some(ich().0));
                assert!(vl.peer.gid.is_some());
                assert_eq!(vl.prozess().map(|p| p.pid), Some(std::process::id()));
                if cfg!(target_os = "linux") {
                    let stat = std::fs::read_to_string("/proc/self/stat").expect("stat");
                    assert_eq!(vl.peer.startzeit, startzeit_aus_stat(&stat));
                    assert!(vl.peer.startzeit.is_some());
                    assert_eq!(vl.prozess().and_then(|p| p.startzeit), vl.peer.startzeit);
                    let exe = std::fs::read_link("/proc/self/exe").expect("exe");
                    assert_eq!(vl.peer.programm.as_deref(), exe.to_str());
                } else {
                    // macOS, second stage at the token: start time, program, signature and sandbox flag of this process
                    assert!(vl.peer.startzeit.is_some());
                    assert_eq!(vl.prozess().and_then(|p| p.startzeit), vl.peer.startzeit);
                    let exe = std::env::current_exe()
                        .expect("exe")
                        .canonicalize()
                        .expect("canon");
                    let programm = vl
                        .peer
                        .programm
                        .as_deref()
                        .map(Path::new)
                        .map(Path::canonicalize);
                    assert_eq!(programm.and_then(Result::ok), Some(exe));
                    let s = vl.peer.signatur.as_ref().expect("signatur");
                    assert_eq!(s.cdhash.len(), 40);
                    assert_eq!(vl.peer.sandbox, Some(false));
                }
                let mut v = vl.bestaetigen().expect("hello");
                assert_eq!(v.prozess().map(|p| p.pid), Some(std::process::id()));
                let mut b = [0u8; 4];
                voll_lesen(&mut v, &mut b);
                assert_eq!(&b, b"ping");
                v.schreiben(b"pong").expect("write");
                c.join().expect("client");
            });
            drop(s);
            assert!(
                std::fs::symlink_metadata(&pfad).is_err(),
                "the own socket goes with the server"
            );
        });
    }

    #[test]
    fn eine_fremde_uid_und_eine_falsche_gid_kommen_nie_durch() {
        mit_frist(|| {
            let (uid, gid) = ich();
            for (erlaubt, erwartet) in [
                (
                    vec![Erlaubnis::Unix {
                        uid: uid + 1,
                        gid: None,
                    }],
                    Grund::UidNichtErlaubt,
                ),
                (
                    vec![Erlaubnis::Unix {
                        uid,
                        gid: Some(gid + 1),
                    }],
                    Grund::GidFalsch,
                ),
            ] {
                let o = Ordner::neu("fremd");
                let s = Server::anlegen(vorgabe(&o, erlaubt)).expect("server");
                std::thread::scope(|t| {
                    let c = t.spawn(|| verbinden(&client(&o, uid), true).map(|_| ()));
                    assert_eq!(grund(s.annehmen().expect("accept")), erwartet);
                    assert_eq!(
                        c.join().expect("client").err().map(|f| f.code),
                        Some(Code::Abgewiesen)
                    );
                });
            }
        });
    }

    /// `eigene_uid` is the uid the kernel measures for the own process at the other end of a socket pair (Linux
    /// `SO_PEERCRED`, macOS `LOCAL_PEERCRED`), the process against itself.
    #[test]
    fn die_eigene_uid_ist_die_gemessene() {
        let (a, _b) = UnixStream::pair().expect("pair");
        let g = messen(&a).expect("measured");
        assert_eq!(eigene_uid(), g.uid);
        assert_eq!(crate::eigene_uid().ok(), Some(g.uid));
    }

    /// M1 point 2 (case `s-geerbter-socket-unix`): an open socket of the family `AF_UNIX` from descriptor 3 on refuses the
    /// start of a role program; a file, a TCP socket and a closed number are no such socket. The test cannot show the pass of
    /// the whole check, because other tests of the same process hold sockets.
    #[test]
    fn ein_offener_unix_socket_lehnt_den_start_ab() {
        use std::os::fd::AsRawFd;
        let (a, _b) = UnixStream::pair().expect("pair");
        assert_eq!(unix_socket(a.as_raw_fd()), Ok(true));
        let f = geerbte_sockets_pruefen().expect_err("socket open");
        assert_eq!(
            (f.code, f.code.als_str()),
            (Code::GeerbterSocket, "pk.geerbter_socket")
        );
        assert_eq!(
            crate::geerbte_sockets_pruefen().map_err(|f| f.code),
            Err(Code::GeerbterSocket)
        );
        let datei = std::fs::File::open(FD_ORDNER).expect("folder");
        assert_eq!(unix_socket(datei.as_raw_fd()), Ok(false));
        let tcp = std::net::TcpListener::bind("127.0.0.1:0").expect("tcp");
        assert_eq!(unix_socket(tcp.as_raw_fd()), Ok(false));
        // a closed number: the number of a dropped socket may be given again by a parallel test at any time (measured on
        // macOS under load: a check of `/dev/fd` and the call raced), so the test takes the highest number, which no limit
        // of open descriptors reaches
        drop(a);
        assert_eq!(unix_socket(i32::MAX), Ok(false));
        assert!(offene_nummern().expect("list").contains(&datei.as_raw_fd()));
    }

    /// A client that sends the hello and ends after `accept` and the first measurement, before the server reads the token
    /// again (what a slow server sees when the client's deadline ran out): under macOS the binding of the token fails with
    /// `pk.messung_gescheitert` before the list, fail closed; Linux has no binding, there the list decides
    /// (`pk.uid_nicht_erlaubt`).
    #[test]
    fn ein_client_der_nach_der_messung_geht_scheitert_an_der_bindung() {
        mit_frist(|| {
            let o = Ordner::neu("weg");
            let erlaubt = vec![Erlaubnis::Unix {
                uid: ich().0 + 1,
                gid: None,
            }];
            let s = Server::anlegen(vorgabe(&o, erlaubt)).expect("server");
            let mut c = UnixStream::connect(o.0.join("k-beispiel.sock")).expect("connect");
            let (strom, _) = s.hoerer.accept().expect("accept");
            let gemessen = messen(&strom);
            let stufe2 = stufe2_messen(&strom);
            c.write_all(HALLO).expect("hello");
            drop(c);
            assert_eq!(gemessen.map(|g| g.uid), Some(ich().0));
            let erwartet = if cfg!(target_os = "macos") {
                assert!(matches!(stufe2, Stufe2::Gemessen(_)), "{stufe2:?}");
                Grund::MessungGescheitert
            } else {
                assert_eq!(stufe2, Stufe2::OhneStufe);
                Grund::UidNichtErlaubt
            };
            assert_eq!(grund(s.pruefen(strom, gemessen, &stufe2)), erwartet);
        });
    }

    #[test]
    fn ohne_messung_gibt_es_keine_verbindung() {
        let o = Ordner::neu("ohne");
        let s = Server::anlegen(eigene(&o)).expect("server");
        let (mut a, b) = UnixStream::pair().expect("pair");
        a.write_all(HALLO).expect("hello");
        assert_eq!(
            grund(s.pruefen(b, None, &Stufe2::OhneStufe)),
            Grund::MessungGescheitert
        );
        assert_eq!(
            server_pruefen(None, ich().0).err().map(|f| f.code),
            Some(Code::ServerUnmessbar)
        );
        let g = Gemessen {
            uid: 7,
            gid: None,
            pid: None,
        };
        assert_eq!(
            server_pruefen(Some(g), 8).err().map(|f| f.code),
            Some(Code::FalscherServer)
        );
        assert_eq!(server_pruefen(Some(g), 7).ok(), Some(g));
        // with the process mandatory, a measured uid without pid does not pass either
        let mut v = eigene(&o);
        v.prozess_pflicht = true;
        drop(s);
        let s = Server::anlegen(v).expect("server");
        let (mut a, b) = UnixStream::pair().expect("pair");
        a.write_all(HALLO).expect("hello");
        let ohne_pid = Gemessen {
            uid: ich().0,
            gid: None,
            pid: None,
        };
        assert_eq!(
            grund(s.pruefen(b, Some(ohne_pid), &Stufe2::OhneStufe)),
            Grund::ProzessNichtOffen
        );
        // without the duty a uid alone passes
        drop(s);
        let s = Server::anlegen(eigene(&o)).expect("server");
        let (mut a, b) = UnixStream::pair().expect("pair");
        a.write_all(HALLO).expect("hello");
        assert!(matches!(
            s.pruefen(b, Some(ohne_pid), &Stufe2::OhneStufe),
            Annahme::Vorlaeufig(_)
        ));
    }

    #[test]
    fn der_client_sendet_einem_falschen_server_kein_byte() {
        mit_frist(|| {
            let o = Ordner::neu("falsch");
            let s = Server::anlegen(eigene(&o)).expect("server");
            std::thread::scope(|t| {
                let c = t.spawn(|| verbinden(&client(&o, ich().0 + 1), true).map(|_| ()));
                assert_eq!(
                    c.join().expect("client").err().map(|f| f.code),
                    Some(Code::FalscherServer)
                );
                // the server sees the end without a single byte of the hello
                assert_eq!(grund(s.annehmen().expect("accept")), Grund::HalloFehlt);
            });
            let ohne = verbinden(&client(&o, ich().0 + 1), false)
                .err()
                .map(|f| f.code);
            assert_eq!(ohne, Some(Code::FalscherServer));
        });
    }

    #[test]
    fn das_hallo_ist_genau_pk1_lf() {
        mit_frist(|| {
            let o = Ordner::neu("hallo");
            let s = Server::anlegen(eigene(&o)).expect("server");
            let pfad = o.0.join("k-beispiel.sock");
            for (bytes, erwartet) in [
                (&b"GET /"[..], Grund::HalloFalsch),
                (b"pk1\r", Grund::HalloFalsch),
                (b"x", Grund::HalloFalsch),
                (b"pk", Grund::HalloFehlt),
                (b"", Grund::HalloFehlt),
            ] {
                let mut roh = UnixStream::connect(&pfad).expect("connect");
                roh.write_all(bytes).expect("write");
                if bytes == b"pk" || bytes.is_empty() {
                    roh.shutdown(std::net::Shutdown::Write).expect("shutdown");
                }
                assert_eq!(grund(s.annehmen().expect("accept")), erwartet, "{bytes:?}");
            }
            // nothing within the deadline
            let _still = UnixStream::connect(&pfad).expect("connect");
            assert_eq!(grund(s.annehmen().expect("accept")), Grund::HalloFehlt);
        });
    }

    #[test]
    fn der_haken_hoert_jede_ablehnung_vor_dem_ende() {
        mit_frist(|| {
            let o = Ordner::neu("haken");
            let mut s = Server::anlegen(eigene(&o)).expect("server");
            let zahl = Arc::new(AtomicUsize::new(0));
            let z = Arc::clone(&zahl);
            s.haken = Some(Arc::new(move |_: &Ereignis| {
                z.fetch_add(1, Ordering::SeqCst);
            }));
            std::thread::scope(|t| {
                let c = t.spawn(|| verbinden(&client(&o, ich().0), true).map(|_| ()));
                let vl = durch(s.annehmen().expect("accept"));
                let e = vl.ablehnen(Kennung::neu("sitzung-fremd").expect("form"));
                assert_eq!(e.grund.code(), Code::AufruferAbgewiesen);
                assert_eq!(
                    c.join().expect("client").err().map(|f| f.code),
                    Some(Code::Abgewiesen)
                );
            });
            let pfad = o.0.join("k-beispiel.sock");
            let mut roh = UnixStream::connect(&pfad).expect("connect");
            roh.write_all(b"x").expect("write");
            let _ = s.annehmen().expect("accept");
            assert_eq!(zahl.load(Ordering::SeqCst), 2);
        });
    }

    #[test]
    fn anlegen_prueft_ordner_pfad_und_vorbeleger() {
        let o = Ordner::neu("anlegen");
        let code = |v: ServerVorgabe| Server::anlegen(v).err().map(|f| f.code);
        std::fs::set_permissions(&o.0, std::fs::Permissions::from_mode(0o750)).expect("chmod");
        assert_eq!(code(eigene(&o)), Some(Code::OrdnerRechte));
        std::fs::set_permissions(&o.0, std::fs::Permissions::from_mode(0o700)).expect("chmod");
        let link = Ordner::neu("link");
        std::fs::remove_dir(&link.0).expect("rm");
        symlink(&o.0, &link.0).expect("link");
        assert_eq!(code(eigene(&link)), Some(Code::OrdnerRechte));
        let fehlt = Ordner::neu("fehlt");
        std::fs::remove_dir(&fehlt.0).expect("rm");
        assert_eq!(code(eigene(&fehlt)), Some(Code::OrdnerRechte));
        // a file, a link and an orphaned socket at the path: no fallback, nothing removed
        let pfad = o.0.join("k-beispiel.sock");
        std::fs::write(&pfad, "x").expect("file");
        assert_eq!(code(eigene(&o)), Some(Code::NameBelegt));
        assert_eq!(std::fs::read(&pfad).expect("still there"), b"x");
        std::fs::remove_file(&pfad).expect("rm");
        symlink("/srv/beispiel/ziel", &pfad).expect("link");
        assert_eq!(code(eigene(&o)), Some(Code::NameBelegt));
        std::fs::remove_file(&pfad).expect("rm");
        drop(UnixListener::bind(&pfad).expect("bind"));
        assert_eq!(code(eigene(&o)), Some(Code::NameBelegt));
        std::fs::remove_file(&pfad).expect("rm");
        // the path with exactly as many bytes as `sun_path` holds is one too long; one byte less fits
        for (laenge, gut) in [(SUN_PATH, false), (SUN_PATH - 1, true)] {
            let n = laenge - o.0.as_os_str().len() - "/".len() - "/k-beispiel.sock".len();
            let lang = o.0.join("x".repeat(n));
            std::fs::create_dir(&lang).expect("dir");
            std::fs::set_permissions(&lang, std::fs::Permissions::from_mode(0o700)).expect("chmod");
            assert_eq!(lang.join("k-beispiel.sock").as_os_str().len(), laenge);
            let mut v = eigene(&o);
            v.unix = Some(UnixOrt {
                ordner: lang.clone(),
                modus: SocketModus::M0600,
            });
            let r = Server::anlegen(v);
            assert_eq!(r.is_ok(), gut, "{laenge}");
            if !gut {
                assert_eq!(r.err().map(|f| f.code), Some(Code::PfadZuLang));
            }
        }
    }

    #[test]
    fn ein_socket_ohne_rechte_ist_zugriff_verweigert_und_keiner_ist_nicht_erreichbar() {
        let o = Ordner::neu("rechte");
        assert_eq!(
            verbinden(&client(&o, ich().0), true).err().map(|f| f.code),
            Some(Code::NichtErreichbar)
        );
        let s = Server::anlegen(eigene(&o)).expect("server");
        if ich().0 == 0 {
            return; // root passes every mode; the case cannot be made then
        }
        let pfad = o.0.join("k-beispiel.sock");
        std::fs::set_permissions(&pfad, std::fs::Permissions::from_mode(0o000)).expect("chmod");
        assert_eq!(
            verbinden(&client(&o, ich().0), true).err().map(|f| f.code),
            Some(Code::ZugriffVerweigert)
        );
        drop(s);
    }

    #[test]
    fn der_server_raeumt_nur_den_eigenen_socket() {
        let o = Ordner::neu("raeumt");
        let s = Server::anlegen(eigene(&o)).expect("server");
        let pfad = o.0.join("k-beispiel.sock");
        std::fs::remove_file(&pfad).expect("rm");
        std::fs::write(&pfad, "fremd").expect("file");
        drop(s);
        assert_eq!(std::fs::read(&pfad).expect("stays"), b"fremd");
    }

    #[test]
    fn grenzen_von_pfad_und_erlaubnis() {
        assert!(pfad_kurz_genug(Path::new(&"a".repeat(SUN_PATH - 1))));
        assert!(!pfad_kurz_genug(Path::new(&"a".repeat(SUN_PATH))));
        let liste = [
            Erlaubnis::Unix {
                uid: 5,
                gid: Some(9),
            },
            Erlaubnis::Unix {
                uid: 5,
                gid: Some(10),
            },
            Erlaubnis::Unix { uid: 6, gid: None },
        ];
        assert_eq!(erlaubt(&liste, 5, Some(10)), Ok(()));
        assert_eq!(erlaubt(&liste, 5, Some(11)), Err(Grund::GidFalsch));
        assert_eq!(erlaubt(&liste, 5, None), Err(Grund::GidFalsch));
        assert_eq!(erlaubt(&liste, 6, None), Ok(()));
        assert_eq!(erlaubt(&liste, 7, Some(9)), Err(Grund::UidNichtErlaubt));
        assert_eq!(erlaubt(&[], 5, None), Err(Grund::UidNichtErlaubt));
    }

    #[test]
    fn die_startzeit_steht_nach_dem_letzten_klammerzu() {
        let mut felder: Vec<String> = (3..=30).map(|n| n.to_string()).collect();
        felder[19] = "424242".to_owned();
        let stat = format!("17 (a) b) c) {}", felder.join(" "));
        assert_eq!(startzeit_aus_stat(&stat), Some(424_242));
        assert_eq!(startzeit_aus_stat("17 kein ende"), None);
        assert_eq!(startzeit_aus_stat("17 (a) 1 2"), None);
    }

    /// Reads until `b` is full: an interrupted read (EINTR) reads again, an end before that is an error of the test.
    fn voll_lesen(v: &mut Verbindung, b: &mut [u8]) {
        let mut da = 0;
        while da < b.len() {
            match v.lesen(&mut b[da..]) {
                Ok(0) => panic!("the connection ended after {da} bytes"),
                Ok(n) => da += n,
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => panic!("read: {e}"),
            }
        }
    }

    #[test]
    fn die_lesefrist_endet_das_warten_mit_timed_out() {
        mit_frist(|| {
            let (a, mut b) = UnixStream::pair().expect("pair");
            let mut v = Verbindung {
                strom: a,
                prozess: None,
                peer: Peer::leer(system()),
                tokenbindung: None,
                token_lesen,
                abgebrochen: false,
            };
            let mut puffer = [0u8; 1];
            for frist in [Duration::from_millis(20), Duration::ZERO] {
                v.lesefrist(Some(frist));
                let e = v.lesen(&mut puffer).expect_err("deadline");
                assert_eq!(e.kind(), ErrorKind::TimedOut, "{frist:?}");
            }
            // the connection stays open: a later read goes on
            b.write_all(b"x").expect("write");
            assert_eq!(v.lesen(&mut puffer).expect("byte"), 1);
            drop(b);
            v.lesefrist(None);
            assert_eq!(v.lesen(&mut puffer).expect("end"), 0);
            // writing to a closed end is `pk.io`
            let e = v
                .schreiben(b"y")
                .and_then(|_| v.schreiben(b"y"))
                .expect_err("closed");
            let f = e
                .get_ref()
                .and_then(|f| f.downcast_ref::<Fehler>())
                .copied();
            assert_eq!(f.map(|f| f.code), Some(Code::Io));
        });
    }

    #[test]
    fn der_lesefehler_behaelt_die_art_nur_beim_unterbrechen() {
        let art = |k: ErrorKind| lesefehler(&io::Error::from(k)).kind();
        assert_eq!(art(ErrorKind::Interrupted), ErrorKind::Interrupted);
        assert_eq!(art(ErrorKind::WouldBlock), ErrorKind::TimedOut);
        assert_eq!(art(ErrorKind::TimedOut), ErrorKind::TimedOut);
        assert_eq!(art(ErrorKind::ConnectionReset), ErrorKind::Other);
        let f = lesefehler(&io::Error::from_raw_os_error(104));
        let code = f
            .get_ref()
            .and_then(|f| f.downcast_ref::<Fehler>())
            .copied();
        assert_eq!(code.map(|f| f.code), Some(Code::Io));
    }

    /// The uid of `LOCAL_PEERCRED` in the tables of the second stage.
    const UID_KERN: u32 = 1000;

    fn token(pid: u32, pidversion: u32, prozess: Option<Prozesswerte>) -> Stufe2 {
        Stufe2::Gemessen(Tokenwerte {
            pid,
            pidversion,
            euid: UID_KERN,
            prozess,
        })
    }

    fn prozess(pidversion: Option<u32>) -> Prozesswerte {
        Prozesswerte {
            pidversion,
            startzeit: Some(1_765_000_000_000_000),
            programm: Some("/Library/Application Support/Werkbank/bin/wb-modellweg".to_owned()),
            signatur: Some(Signatur {
                kennung: "wb-modellweg".to_owned(),
                team_id: None,
                gueltig: true,
                cdhash: "2e2e069132de6aaf42e0cea02ae6e5a84f05e15b".to_owned(),
                runtime: true,
                debugbar: false,
            }),
            sandbox: Some(false),
        }
    }

    /// The order of the second stage (contract, addendum of 04.12.2026, points 1 and 2): every missing value refuses; only
    /// a token whose pid and pidversion fit the living process fills the peer.
    #[test]
    fn die_zweite_stufe_lehnt_jeden_fehlenden_wert_ab() {
        for pflicht in [false, true] {
            let unmessbar = if pflicht {
                Grund::ProzessNichtOffen
            } else {
                Grund::MessungGescheitert
            };
            let b = |s: &Stufe2, pid| stufe2_bewerten(s, UID_KERN, pid, pflicht);
            // S1: the effective uid of the token is the uid of LOCAL_PEERCRED, else no measurement
            let mut fremd = token(7, 3, Some(prozess(Some(3))));
            if let Stufe2::Gemessen(t) = &mut fremd {
                t.euid = UID_KERN + 1;
            }
            assert_eq!(b(&fremd, Some(7)), Err(unmessbar.clone()));
            assert_eq!(b(&Stufe2::OhneStufe, Some(7)), Ok(Stufe2Felder::default()));
            assert_eq!(b(&Stufe2::Gescheitert, Some(7)), Err(unmessbar.clone()));
            // a pid of the token other than LOCAL_PEERPID
            assert_eq!(
                b(&token(8, 3, Some(prozess(Some(3)))), Some(7)),
                Err(unmessbar.clone())
            );
            // no process with the pid any more
            assert_eq!(b(&token(7, 3, None), Some(7)), Err(Grund::ProzessBeendet));
            // the pidversion of the process not readable, or another one (the pid was given again)
            assert_eq!(
                b(&token(7, 3, Some(prozess(None))), Some(7)),
                Err(unmessbar)
            );
            assert_eq!(
                b(&token(7, 3, Some(prozess(Some(4)))), Some(7)),
                Err(Grund::PidversionWeichtAb)
            );
            let gut = b(&token(7, 3, Some(prozess(Some(3)))), Some(7)).expect("passt");
            assert_eq!(gut.startzeit, Some(1_765_000_000_000_000));
            assert_eq!(gut.sandbox, Some(false));
            assert!(gut.programm.is_some());
            assert_eq!(
                gut.bindung,
                Some(Tokenbindung {
                    pid: 7,
                    pidversion: 3
                })
            );
            // without LOCAL_PEERPID the token alone binds the process
            assert!(b(&token(7, 3, Some(prozess(Some(3)))), None).is_ok());
        }
        // the codes of the reasons
        assert_eq!(Grund::PidversionWeichtAb.code(), Code::ProzessGewechselt);
        assert_eq!(Grund::ProzessBeendet.code(), Code::ProzessGewechselt);
    }

    /// The second stage sits after the uid and before the list: a refusal there carries the peer without start time and
    /// program (case `n-client-tot-mac`), a pass fills them.
    #[test]
    fn die_zweite_stufe_kommt_vor_der_liste() {
        // a pid above every pid_max: under Linux `/proc` has no start time and no program for it
        const KEIN_PROZESS: u32 = 4_000_000_000;
        let o = Ordner::neu("stufe2");
        // a list that refuses the own uid: the second stage must answer first
        let mut s = Server::anlegen(vorgabe(
            &o,
            vec![Erlaubnis::Unix {
                uid: ich().0 + 1,
                gid: None,
            }],
        ))
        .expect("server");
        let gleich: TokenLesen = |_| {
            Some(Tokenbindung {
                pid: KEIN_PROZESS,
                pidversion: 3,
            })
        };
        s.token_lesen = gleich;
        let g = Gemessen {
            uid: UID_KERN,
            gid: None,
            pid: Some(KEIN_PROZESS),
        };
        let (mut a, b) = UnixStream::pair().expect("pair");
        a.write_all(HALLO).expect("hello");
        match s.pruefen(b, Some(g), &token(KEIN_PROZESS, 3, Some(prozess(Some(4))))) {
            Annahme::Abgewiesen(e) => {
                assert_eq!(e.grund, Grund::PidversionWeichtAb);
                let p = e.peer.expect("peer");
                assert_eq!((p.startzeit, p.programm, p.sandbox), (None, None, None));
            }
            Annahme::Vorlaeufig(_) => panic!("accepted"),
        }
        drop(s);
        let mut v = eigene(&o);
        v.erlaubt = vec![Erlaubnis::Unix {
            uid: UID_KERN,
            gid: None,
        }];
        let mut s = Server::anlegen(v).expect("server");
        s.token_lesen = gleich;
        let (mut a, b) = UnixStream::pair().expect("pair");
        a.write_all(HALLO).expect("hello");
        let vl = durch(s.pruefen(b, Some(g), &token(KEIN_PROZESS, 3, Some(prozess(Some(3))))));
        assert_eq!(vl.peer.startzeit, Some(1_765_000_000_000_000));
        assert_eq!(vl.peer.sandbox, Some(false));
        assert_eq!(vl.prozess().and_then(|p| p.startzeit), vl.peer.startzeit);
    }

    /// The token at the connection, as the tests change it: pid and pidversion from two counters.
    static TOKEN_PID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    static TOKEN_VERSION: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

    fn token_der_tests(_: &UnixStream) -> Option<Tokenbindung> {
        use std::sync::atomic::Ordering;
        let pid = TOKEN_PID.load(Ordering::SeqCst);
        (pid != 0).then(|| Tokenbindung {
            pid,
            pidversion: TOKEN_VERSION.load(Ordering::SeqCst),
        })
    }

    /// M1 and S2 of the review (decision of the orchestrator, 16.12.2026; cases `n-pid-wiederverwendung-mac`,
    /// `n-exec-vor-hallo-mac`, `n-anderer-sender-mac`): pid and pidversion of the token at `accept` must hold after the hello
    /// and before and after every read. An `exec` between `accept` and the hello (pidversion changes) refuses; another sender
    /// (pid changes) and an `exec` during the connection cut it, and every later read and write fails.
    #[test]
    fn das_token_bleibt_an_der_verbindung() {
        use std::sync::atomic::Ordering;
        const PID: u32 = 4_000_000_001;
        let setze = |pid: u32, version: u32| {
            TOKEN_PID.store(pid, Ordering::SeqCst);
            TOKEN_VERSION.store(version, Ordering::SeqCst);
        };
        let o = Ordner::neu("bindung");
        let mut v = eigene(&o);
        v.erlaubt = vec![Erlaubnis::Unix {
            uid: UID_KERN,
            gid: None,
        }];
        let mut s = Server::anlegen(v).expect("server");
        s.token_lesen = token_der_tests;
        let g = Gemessen {
            uid: UID_KERN,
            gid: None,
            pid: Some(PID),
        };
        let annahme = |s: &Server| {
            let (mut a, b) = UnixStream::pair().expect("pair");
            a.write_all(HALLO).expect("hello");
            (
                a,
                s.pruefen(b, Some(g), &token(PID, 3, Some(prozess(Some(3))))),
            )
        };
        // exec between accept and the hello: the pidversion changed
        setze(PID, 4);
        let (_a, r) = annahme(&s);
        assert!(matches!(r, Annahme::Abgewiesen(e) if e.grund == Grund::PidversionWeichtAb));
        // no token after the hello
        setze(0, 0);
        let (_a, r) = annahme(&s);
        assert!(matches!(r, Annahme::Abgewiesen(e) if e.grund == Grund::MessungGescheitert));
        for (pid, version) in [(PID + 1, 3), (PID, 4)] {
            setze(PID, 3);
            let (mut a, r) = annahme(&s);
            let vl = durch(r);
            let mut vb = vl.bestaetigen().expect("hello");
            let mut puffer = [0u8; 4];
            a.write_all(b"pk1\nx").expect("write");
            assert_eq!(vb.lesen(&mut puffer).expect("same token"), 4);
            // another sender (pid) or an exec (pidversion) during the connection
            setze(pid, version);
            let e = vb.lesen(&mut puffer).expect_err("cut");
            let f = e
                .get_ref()
                .and_then(|f| f.downcast_ref::<Fehler>())
                .copied();
            assert_eq!(f.map(|f| f.code), Some(Code::ProzessGewechselt));
            // the cut holds, even when the token is the old one again
            setze(PID, 3);
            assert!(vb.lesen(&mut puffer).is_err());
            assert!(vb.schreiben(b"y").is_err());
        }
    }

    /// The forms of the folder (here the macOS form 0750) and the socket with a group (contract, addendum of 16.12.2026, point 1).
    #[test]
    fn ordner_und_socket_mit_gruppe_haben_genau_eine_form() {
        let ordner = Form {
            ordner: true,
            socket: false,
            uid: 400,
            gid: 401,
            modus: 0o750,
        };
        assert!(ordner_gruppe_gut(Some(ordner), 400, 401, 0o750));
        assert!(!ordner_gruppe_gut(None, 400, 401, 0o750));
        for falsch in [
            Form {
                modus: 0o2750,
                ..ordner
            },
            Form {
                modus: 0o755,
                ..ordner
            },
            Form {
                modus: 0o700,
                ..ordner
            },
            Form { gid: 402, ..ordner },
            Form { uid: 501, ..ordner },
            Form {
                ordner: false,
                ..ordner
            },
        ] {
            assert!(
                !ordner_gruppe_gut(Some(falsch), 400, 401, 0o750),
                "{falsch:?}"
            );
        }
        let socket = Form {
            ordner: false,
            socket: true,
            modus: 0o660,
            ..ordner
        };
        assert!(socket_gruppe_gut(Some(socket), 400, 401));
        assert!(!socket_gruppe_gut(None, 400, 401));
        for falsch in [
            Form {
                modus: 0o666,
                ..socket
            },
            Form {
                modus: 0o600,
                ..socket
            },
            Form { gid: 20, ..socket },
            Form { uid: 501, ..socket },
            Form {
                socket: false,
                ..socket
            },
        ] {
            assert!(!socket_gruppe_gut(Some(falsch), 400, 401), "{falsch:?}");
        }
    }

    /// macOS, second stage with real connections: with `prozess_pflicht` (the settings of `dienst` and `stelle`) a living
    /// client of the own uid passes the measurement; a client that ended before the measurement has no token and is refused,
    /// with the duty `pk.prozess_nicht_offen`, without it `pk.messung_gescheitert` (measured U4; case `n-client-tot-mac`).
    #[cfg(target_os = "macos")]
    #[test]
    fn macos_die_zweite_stufe_misst_jede_verbindung() {
        mit_frist(|| {
            let o = Ordner::neu("stufe2-echt");
            let pfad = o.0.join("k-beispiel.sock");
            for pflicht in [true, false] {
                let mut v = eigene(&o);
                v.prozess_pflicht = pflicht;
                let s = Server::anlegen(v).expect("server");
                if pflicht {
                    std::thread::scope(|t| {
                        let c = t.spawn(|| verbinden(&client(&o, ich().0), true).map(|_| ()));
                        let vl = durch(s.annehmen().expect("accept"));
                        assert!(vl.peer.startzeit.is_some());
                        assert!(vl.peer.signatur.is_some());
                        vl.bestaetigen().expect("hello");
                        c.join().expect("client").expect("connect");
                    });
                }
                let mut tot = UnixStream::connect(&pfad).expect("connect");
                tot.write_all(HALLO).expect("hello");
                drop(tot);
                let erwartet = if pflicht {
                    Grund::ProzessNichtOffen
                } else {
                    Grund::MessungGescheitert
                };
                let Annahme::Abgewiesen(e) = s.annehmen().expect("accept") else {
                    panic!("accepted");
                };
                assert_eq!(e.grund, erwartet);
                drop(s);
            }
        });
    }

    /// The default of version 1 does not change: without the explicit form a folder 0710, 2710, 0750 or 0711 is
    /// `pk.ordner_rechte`, even with a group; only 0700 holds.
    #[test]
    fn ohne_gruppe_bleibt_die_vorgabe_0700() {
        let o = Ordner::neu("vorgabe");
        let code = |v: ServerVorgabe| Server::anlegen(v).err().map(|f| f.code);
        for modus in [0o710, 0o2710, 0o750, 0o711, 0o2750] {
            std::fs::set_permissions(&o.0, std::fs::Permissions::from_mode(modus)).expect("chmod");
            assert_eq!(code(eigene(&o)), Some(Code::OrdnerRechte), "{modus:o}");
        }
        std::fs::set_permissions(&o.0, std::fs::Permissions::from_mode(0o700)).expect("chmod");
        assert!(Server::anlegen(eigene(&o)).is_ok());
    }

    /// A supplementary group of this process that is not its effective group (Linux, `/proc/self/status`), or `None`. The tests
    /// with a group fail without one: a case not run is never green.
    #[cfg(target_os = "linux")]
    fn zweite_gruppe() -> Option<u32> {
        let status = std::fs::read_to_string("/proc/self/status").ok()?;
        let zeile = status.lines().find(|z| z.starts_with("Groups:"))?;
        let haupt = ich().1;
        zeile["Groups:".len()..]
            .split_ascii_whitespace()
            .filter_map(|g| g.parse::<u32>().ok())
            .find(|g| *g != haupt)
    }

    /// The folder of the test with the group `gid` and the mode `modus` (the owner may give the folder a group of his own).
    #[cfg(target_os = "linux")]
    fn ordner_mit(name: &str, gid: u32, modus: u32) -> Ordner {
        let o = Ordner::neu(name);
        std::os::unix::fs::chown(&o.0, None, Some(gid)).expect("chown");
        std::fs::set_permissions(&o.0, std::fs::Permissions::from_mode(modus)).expect("chmod");
        o
    }

    fn mit_gruppe(o: &Ordner, gruppe: u32) -> ServerVorgabe {
        let mut v = eigene(o);
        v.unix = Some(UnixOrt {
            ordner: o.0.clone(),
            modus: SocketModus::M0660,
        });
        v.ordner_gruppe = Some(gruppe);
        v
    }

    /// A group needs the mode 0660 of the socket.
    #[test]
    fn eine_gruppe_braucht_0660() {
        let o = Ordner::neu("gruppe-modus");
        let mut v = eigene(&o);
        v.ordner_gruppe = Some(ich().1);
        let code = Server::anlegen(v).err().map(|f| f.code);
        assert_eq!(code, Some(Code::VorgabeUngueltig));
    }

    /// Only the file with the device and inode of the own socket goes; a file someone else put at the path stays.
    #[test]
    fn nur_der_eigene_socket_wird_geloescht() {
        let o = Ordner::neu("eigen");
        let pfad = o.0.join("k-beispiel.sock");
        drop(UnixListener::bind(&pfad).expect("bind"));
        let m = std::fs::symlink_metadata(&pfad).expect("lstat");
        let (geraet, inode) = (m.dev(), m.ino());
        // another file at the path: it stays
        std::fs::remove_file(&pfad).expect("rm");
        std::fs::write(&pfad, "fremd").expect("file");
        entfernen_wenn_eigen(&pfad, geraet, inode);
        assert_eq!(std::fs::read(&pfad).expect("stays"), b"fremd");
        // the own one goes
        let m = std::fs::symlink_metadata(&pfad).expect("lstat");
        entfernen_wenn_eigen(&pfad, m.dev(), m.ino());
        assert!(std::fs::symlink_metadata(&pfad).is_err());
        // nothing at the path: nothing happens
        entfernen_wenn_eigen(&pfad, geraet, inode);
    }

    /// One account: a folder of the own group with the mode of the system (macOS 0750, Linux 2710), the socket 0660 with the
    /// group of the folder; a folder 0700, with the mode of the other system or of another group is `pk.ordner_rechte`, and
    /// no socket stays behind. A client of the own uid connects (cases `a-ordner-gruppe-mac`, `a-ordner-gruppe-setgid-mac`,
    /// `a-ordner-gruppe-falsch-mac`).
    #[test]
    fn ordner_mit_gruppe() {
        mit_frist(|| {
            let (uid, gid) = ich();
            let o = Ordner::neu("gruppe");
            std::os::unix::fs::chown(&o.0, None, Some(gid)).expect("chgrp");
            let modus = |m: u32| {
                std::fs::set_permissions(&o.0, std::fs::Permissions::from_mode(m)).expect("chmod");
            };
            let code = |g: u32| Server::anlegen(mit_gruppe(&o, g)).err().map(|f| f.code);
            let pfad = o.0.join("k-beispiel.sock");
            let anderes_system = ORDNER_GRUPPE_MODUS ^ 0o2000;
            for falsch in [0o700, anderes_system] {
                modus(falsch);
                assert_eq!(code(gid), Some(Code::OrdnerRechte), "{falsch:o}");
            }
            modus(ORDNER_GRUPPE_MODUS);
            assert_eq!(code(gid.wrapping_add(1)), Some(Code::OrdnerRechte));
            assert!(std::fs::symlink_metadata(&pfad).is_err(), "no socket stays");
            let s = Server::anlegen(mit_gruppe(&o, gid)).expect("server");
            let f = form(&pfad).expect("socket");
            assert!(socket_gruppe_gut(Some(f), uid, gid), "{f:?}");
            std::thread::scope(|t| {
                let c = t.spawn(|| verbinden(&client(&o, uid), true).map(|_| ()));
                let vl = durch(s.annehmen().expect("accept"));
                vl.bestaetigen().expect("hello");
                c.join().expect("client").expect("connect");
            });
        });
    }

    /// The measurement of the setgid rule under Linux (version 2, measurement L-2; addendum 17.12.2026), with a plain `bind`
    /// of the system: in a folder 2710 of a supplementary group the socket takes the group of the folder; in a folder 0710
    /// of the same group it takes the effective group of the server. The values go to stderr for the log of the run.
    #[cfg(target_os = "linux")]
    #[test]
    fn messung_setgid_gibt_dem_socket_die_gruppe_des_ordners() {
        let Some(g) = zweite_gruppe() else {
            panic!(
                "messung_setgid: keine zweite Gruppe; der Test braucht eine zweite Gruppe des Prozesses (als root etwa: setpriv --reuid 0 --regid 0 --groups 0,1 cargo test ...); ohne sie bleibt der Fall ungeprueft und gilt als rot"
            );
        };
        let (selbst, haupt) = ich();
        for (name, modus, erwartet) in [("sg2710", 0o2710, g), ("sg0710", 0o710, haupt)] {
            let o = ordner_mit(name, g, modus);
            let pfad = o.0.join("roh.sock");
            let roh = UnixListener::bind(&pfad).expect("bind");
            std::fs::set_permissions(&pfad, std::fs::Permissions::from_mode(0o660)).expect("chmod");
            let m = std::fs::symlink_metadata(&pfad).expect("lstat");
            #[allow(
                clippy::print_stderr,
                reason = "the measured values belong in the log of the run"
            )]
            {
                eprintln!(
                    "messung_setgid: ordner {modus:o} gruppe {g}, socket gruppe {} modus {:o}, hauptgruppe {haupt}",
                    m.gid(),
                    m.permissions().mode() & 0o7777
                );
            }
            assert_eq!(m.gid(), erwartet, "{modus:o}");
            // the check of the socket catches the group of the server (case a-socket-gruppe-fremd of version 2)
            assert_eq!(
                socket_gruppe_gut(form(&pfad), selbst, g),
                modus == 0o2710,
                "{modus:o}"
            );
            drop(roh);
        }
    }

    /// The explicit form with a group: folder 2710 of the own uid with the group, socket 0660 with the group of the folder;
    /// a client of the own uid comes through.
    #[cfg(target_os = "linux")]
    #[test]
    fn die_form_mit_gruppe_legt_den_socket_0660_mit_der_gruppe_an() {
        let Some(g) = zweite_gruppe() else {
            panic!(
                "form_mit_gruppe: keine zweite Gruppe; der Test braucht eine zweite Gruppe des Prozesses (als root etwa: setpriv --reuid 0 --regid 0 --groups 0,1 cargo test ...); ohne sie bleibt der Fall ungeprueft und gilt als rot"
            );
        };
        mit_frist(move || {
            let o = ordner_mit("gr", g, 0o2710);
            let s = Server::anlegen(mit_gruppe(&o, g)).expect("server");
            let m = std::fs::symlink_metadata(o.0.join("k-beispiel.sock")).expect("socket");
            assert!(m.file_type().is_socket());
            assert_eq!(m.gid(), g);
            assert_eq!(m.permissions().mode() & 0o7777, 0o660);
            std::thread::scope(|t| {
                let c = t.spawn(|| verbinden(&client(&o, ich().0), true).map(|_| ()));
                let vl = durch(s.annehmen().expect("accept"));
                vl.bestaetigen().expect("hello");
                assert!(c.join().expect("client").is_ok());
            });
        });
    }

    /// Counter-checks of the form with a group: another group, no setgid bit (0710), 0750, 0711, 2750, the folder 0700 of
    /// version 1 and a link are all `pk.ordner_rechte`, and no socket stays behind.
    #[cfg(target_os = "linux")]
    #[test]
    fn die_form_mit_gruppe_weist_jede_andere_form_ab() {
        let Some(g) = zweite_gruppe() else {
            panic!(
                "form_mit_gruppe_gegen: keine zweite Gruppe; der Test braucht eine zweite Gruppe des Prozesses (als root etwa: setpriv --reuid 0 --regid 0 --groups 0,1 cargo test ...); ohne sie bleibt der Fall ungeprueft und gilt als rot"
            );
        };
        let code = |v: ServerVorgabe| Server::anlegen(v).err().map(|f| f.code);
        let fremd = ordner_mit("grf", ich().1, 0o2710);
        assert_eq!(
            code(mit_gruppe(&fremd, g)),
            Some(Code::OrdnerRechte),
            "group"
        );
        for modus in [0o710, 0o750, 0o711, 0o2750, 0o2711, 0o700] {
            let o = ordner_mit("grm", g, modus);
            assert_eq!(
                code(mit_gruppe(&o, g)),
                Some(Code::OrdnerRechte),
                "{modus:o}"
            );
            assert!(!o.0.join("k-beispiel.sock").exists(), "{modus:o}");
        }
        let ziel = ordner_mit("grz", g, 0o2710);
        let link = Ordner::neu("grl");
        std::fs::remove_dir(&link.0).expect("rm");
        symlink(&ziel.0, &link.0).expect("link");
        assert_eq!(code(mit_gruppe(&link, g)), Some(Code::OrdnerRechte), "link");
    }
}
