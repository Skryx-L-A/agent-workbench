//! Windows: `AF_UNIX` sockets and the access lists of the socket folder and of the socket entry (Nachtrag 25.11.2026, contract
//! `dienst`, section 21). This file holds every `unsafe` of the crate under Windows; every block names what it relies on.
//!
//! - The socket is `AF_UNIX` (Windows 10 and later): `bind` makes a file entry in the folder (a reparse point with the tag
//!   `IO_REPARSE_TAG_AF_UNIX`), refuses a path that exists (`WSAEADDRINUSE`) and the entry stays after `closesocket` until it is
//!   removed. `connect` needs access to the entry: a user without an entry in its access list gets `WSAEACCES` (measured in the
//!   Windows VM on 25.11.2026 with an ordinary second user). `WSAPoll` works on the listener and on connections, so the loop of
//!   the service waits as on Unix (`rustix::event::poll`, `bereit.rs`).
//! - The rights of DI2 become access lists: the folder belongs to the own user (owner SID), its list is protected (no inherited
//!   entry) and allows nobody but the own user and `SYSTEM` (the counterpart of `root`, which passes a mode 0700 too). The socket
//!   entry gets a protected list with exactly one entry, the own user (the counterpart of mode 0600), and the service reads the
//!   list back as on Unix it reads the mode back.
//! - The folder is held open without `FILE_SHARE_DELETE` from the check to the end: nobody can rename, move or delete it while
//!   the service runs (the counterpart of the descriptor of the folder on Unix).

use std::ffi::c_void;
use std::fs::{File, Metadata, OpenOptions};
use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{
    AsRawHandle, AsRawSocket, AsSocket, BorrowedSocket, FromRawHandle, FromRawSocket, OwnedHandle,
    OwnedSocket,
};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use start::Startanfrage;
use traeger::Kind;

use crate::dienst::Dienst;
use crate::fehler::StartFehler;
use crate::markenkanal::{self, Kanal};
use crate::markerdatei::{DATEI_MAX, inhalt_lesen, ungueltig};
use crate::meldung::Meldung;
use crate::sitzung::{KindStart, Sitzung};
use crate::startdatei::Einschluss;
use crate::startdatei::{Lauf, SOCKET_PFAD_MAX};
use crate::starten::{eintraege_der_nummer, zielliste_name};
use crate::waisen::{kinder_verwerfen, start_verwerfen};

/// A socket of the poll set (`bereit.rs`): the owned socket of `std`.
pub(crate) type OwnedFd = OwnedSocket;
/// The folder a removal goes through (`loeschen.rs`).
pub(crate) type BorrowedFd<'a> = &'a Ordner;

/// What `bereit.rs` waits on: a socket.
pub(crate) trait AsFd {
    /// The socket, borrowed.
    fn as_fd(&self) -> BorrowedSocket<'_>;
}

type Socket = usize;
const INVALID_SOCKET: Socket = !0;
const AF_UNIX: u16 = 1;
const SOCK_STREAM: i32 = 1;
const WSA_FLAG_OVERLAPPED: u32 = 0x01;
const WSA_FLAG_NO_HANDLE_INHERIT: u32 = 0x80;
// `FIONBIO` is `_IOW('f', 126, u_long)` = 0x8004_667E; `ioctlsocket` takes it as a signed `long`
#[allow(clippy::cast_possible_wrap)]
const FIONBIO: i32 = 0x8004_667E_u32 as i32;
const SIO_AF_UNIX_GETPEERPID: u32 = 0x5800_0100;
const SOL_SOCKET: i32 = 0xFFFF;
const SO_RCVTIMEO: i32 = 0x1006;
/// The most bytes one write hands to the socket (see `UnixStream::schreiben`).
const SCHREIB_MAX: usize = 65_536;
/// The length of `sun_path` in `sockaddr_un` of Windows (`afunix.h`), with the closing NUL.
pub(crate) const PFAD_MAX: usize = 108;

const READ_CONTROL: u32 = 0x0002_0000;
const WRITE_DAC: u32 = 0x0004_0000;
const WRITE_OWNER: u32 = 0x0008_0000;
const SYNCHRONIZE: u32 = 0x0010_0000;
const FILE_LIST_DIRECTORY: u32 = 0x0001;
const FILE_READ_ATTRIBUTES: u32 = 0x0080;
const FILE_ALL_ACCESS: u32 = 0x001F_01FF;
const FILE_SHARE_READ: u32 = 0x1;
const FILE_SHARE_WRITE: u32 = 0x2;
const FILE_SHARE_DELETE: u32 = 0x4;
const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
const IO_REPARSE_TAG_AF_UNIX: u32 = 0x8000_0023;
const FILE_ATTRIBUTE_TAG_INFO: i32 = 9;
const SE_FILE_OBJECT: i32 = 1;
const OWNER_SECURITY_INFORMATION: u32 = 0x1;
const DACL_SECURITY_INFORMATION: u32 = 0x4;
const PROTECTED_DACL_SECURITY_INFORMATION: u32 = 0x8000_0000;
const SE_DACL_PROTECTED: u16 = 0x1000;
const ACL_REVISION: u32 = 2;
const ACCESS_ALLOWED_ACE_TYPE: u8 = 0;
const ACCESS_DENIED_ACE_TYPE: u8 = 1;
const TOKEN_QUERY: u32 = 0x0008;
const TOKEN_DUPLICATE: u32 = 0x0002;
const GROUP_SECURITY_INFORMATION: u32 = 0x2;
/// `SecurityImpersonation` of `SECURITY_IMPERSONATION_LEVEL`.
const SECURITY_IMPERSONATION: i32 = 2;

/// `GENERIC_MAPPING` with the values of files and folders (`FILE_GENERIC_READ`, `_WRITE`, `_EXECUTE`, `FILE_ALL_ACCESS`).
#[repr(C)]
struct AbbildungAllgemein {
    lesen: u32,
    schreiben: u32,
    ausfuehren: u32,
    alles: u32,
}
const TOKEN_USER_KLASSE: i32 = 1;
/// `S-1-5-18` (`SYSTEM`), in the binary form of a SID.
const SID_SYSTEM: [u8; 12] = [1, 1, 0, 0, 0, 0, 0, 5, 18, 0, 0, 0];

#[repr(C)]
struct SockaddrUn {
    familie: u16,
    pfad: [u8; PFAD_MAX],
}

#[repr(C)]
struct AttributTag {
    attribute: u32,
    tag: u32,
}

/// `CONSOLE_SCREEN_BUFFER_INFO`: size, cursor, attributes, the window (`SMALL_RECT`) and the largest window.
#[cfg(feature = "pruefbau")]
#[repr(C)]
#[derive(Default)]
struct KonsolenInfo {
    groesse: [i16; 2],
    cursor: [i16; 2],
    attribute: u16,
    fenster: [i16; 4],
    groesstes: [i16; 2],
}

#[repr(C)]
struct AclKopf {
    revision: u8,
    sbz1: u8,
    groesse: u16,
    anzahl: u16,
    sbz2: u16,
}

#[link(name = "ws2_32")]
unsafe extern "system" {
    fn WSAStartup(version: u16, daten: *mut u8) -> i32;
    fn WSASocketW(
        af: i32,
        typ: i32,
        proto: i32,
        info: *mut c_void,
        gruppe: u32,
        flags: u32,
    ) -> Socket;
    fn bind(s: Socket, name: *const c_void, laenge: i32) -> i32;
    fn listen(s: Socket, rueckstau: i32) -> i32;
    fn accept(s: Socket, adresse: *mut c_void, laenge: *mut i32) -> Socket;
    fn connect(s: Socket, name: *const c_void, laenge: i32) -> i32;
    fn recv(s: Socket, puffer: *mut u8, laenge: i32, flags: i32) -> i32;
    fn send(s: Socket, puffer: *const u8, laenge: i32, flags: i32) -> i32;
    fn ioctlsocket(s: Socket, befehl: i32, wert: *mut u32) -> i32;
    #[cfg_attr(not(test), allow(dead_code))]
    fn setsockopt(s: Socket, ebene: i32, name: i32, wert: *const u8, laenge: i32) -> i32;
    fn shutdown(s: Socket, wie: i32) -> i32;
    fn WSAGetLastError() -> i32;
    fn WSAIoctl(
        s: Socket,
        code: u32,
        ein: *const c_void,
        ein_laenge: u32,
        aus: *mut c_void,
        aus_laenge: u32,
        zurueck: *mut u32,
        overlapped: *mut c_void,
        routine: *mut c_void,
    ) -> i32;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn GetSecurityDescriptorDacl(
        beschreibung: *mut c_void,
        vorhanden: *mut i32,
        dacl: *mut *mut c_void,
        voreingestellt: *mut i32,
    ) -> i32;
    fn GetSecurityInfo(
        griff: *mut c_void,
        art: i32,
        info: u32,
        besitzer: *mut *mut c_void,
        gruppe: *mut *mut c_void,
        dacl: *mut *mut c_void,
        sacl: *mut *mut c_void,
        beschreibung: *mut *mut c_void,
    ) -> u32;
    fn SetSecurityInfo(
        griff: *mut c_void,
        art: i32,
        info: u32,
        besitzer: *mut c_void,
        gruppe: *mut c_void,
        dacl: *const c_void,
        sacl: *const c_void,
    ) -> u32;
    fn GetSecurityDescriptorControl(
        beschreibung: *mut c_void,
        steuerung: *mut u16,
        revision: *mut u32,
    ) -> i32;
    fn GetAce(acl: *const c_void, index: u32, ace: *mut *mut c_void) -> i32;
    fn GetLengthSid(sid: *const c_void) -> u32;
    fn IsValidSid(sid: *const c_void) -> i32;
    fn InitializeAcl(acl: *mut c_void, laenge: u32, revision: u32) -> i32;
    fn AddAccessAllowedAceEx(
        acl: *mut c_void,
        revision: u32,
        flags: u32,
        maske: u32,
        sid: *const c_void,
    ) -> i32;
    fn OpenProcessToken(prozess: *mut c_void, zugriff: u32, token: *mut *mut c_void) -> i32;
    fn DuplicateToken(token: *mut c_void, stufe: i32, kopie: *mut *mut c_void) -> i32;
    fn AccessCheck(
        beschreibung: *mut c_void,
        token: *mut c_void,
        gewuenscht: u32,
        abbildung: *const AbbildungAllgemein,
        rechte: *mut c_void,
        rechte_laenge: *mut u32,
        gewaehrt: *mut u32,
        erlaubt: *mut i32,
    ) -> i32;
    fn GetTokenInformation(
        token: *mut c_void,
        klasse: i32,
        info: *mut c_void,
        laenge: u32,
        zurueck: *mut u32,
    ) -> i32;
    fn SetTokenInformation(
        token: *mut c_void,
        klasse: i32,
        info: *const c_void,
        laenge: u32,
    ) -> i32;
    fn ConvertStringSidToSidW(text: *const u16, sid: *mut *mut c_void) -> i32;
    fn LookupAccountSidW(
        system: *const u16,
        sid: *const c_void,
        name: *mut u16,
        name_laenge: *mut u32,
        domaene: *mut u16,
        domaene_laenge: *mut u32,
        art: *mut i32,
    ) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetStdHandle(nummer: u32) -> *mut c_void;
    #[cfg(feature = "pruefbau")]
    fn GetConsoleMode(griff: *mut c_void, modus: *mut u32) -> i32;
    #[cfg(feature = "pruefbau")]
    fn SetConsoleMode(griff: *mut c_void, modus: u32) -> i32;
    #[cfg(feature = "pruefbau")]
    fn GetConsoleScreenBufferInfo(griff: *mut c_void, info: *mut KonsolenInfo) -> i32;
    fn GetCurrentProcess() -> *mut c_void;
    fn CreateJobObjectW(sicherheit: *const c_void, name: *const u16) -> *mut c_void;
    fn SetInformationJobObject(
        job: *mut c_void,
        klasse: i32,
        info: *const c_void,
        laenge: u32,
    ) -> i32;
    fn AssignProcessToJobObject(job: *mut c_void, prozess: *mut c_void) -> i32;
    fn TerminateJobObject(job: *mut c_void, code: u32) -> i32;
    fn GetProcessId(prozess: *mut c_void) -> u32;
    fn CreateIoCompletionPort(
        datei: *mut c_void,
        port: *mut c_void,
        schluessel: usize,
        faeden: u32,
    ) -> *mut c_void;
    fn GetQueuedCompletionStatus(
        port: *mut c_void,
        bytes: *mut u32,
        schluessel: *mut usize,
        ueberlappt: *mut *mut c_void,
        frist_ms: u32,
    ) -> i32;
    fn IsProcessInJob(prozess: *mut c_void, job: *mut c_void, ergebnis: *mut i32) -> i32;
    fn OpenProcess(zugriff: u32, erben: i32, pid: u32) -> *mut c_void;
    fn GetProcessTimes(
        prozess: *mut c_void,
        erzeugt: *mut u64,
        beendet: *mut u64,
        kern: *mut u64,
        nutzer: *mut u64,
    ) -> i32;
    fn QueryInformationJobObject(
        job: *mut c_void,
        klasse: i32,
        info: *mut c_void,
        laenge: u32,
        zurueck: *mut u32,
    ) -> i32;
    fn CreateProcessW(
        programm: *const u16,
        zeile: *mut u16,
        prozess_sicherheit: *const c_void,
        faden_sicherheit: *const c_void,
        erben: i32,
        flags: u32,
        umgebung: *const c_void,
        ordner: *const u16,
        start: *const c_void,
        info: *mut ProzessInfo,
    ) -> i32;
    fn InitializeProcThreadAttributeList(
        liste: *mut c_void,
        anzahl: u32,
        flags: u32,
        groesse: *mut usize,
    ) -> i32;
    fn UpdateProcThreadAttribute(
        liste: *mut c_void,
        flags: u32,
        attribut: usize,
        wert: *const c_void,
        groesse: usize,
        alt: *mut c_void,
        rueck: *mut usize,
    ) -> i32;
    fn DeleteProcThreadAttributeList(liste: *mut c_void);
    fn ResumeThread(faden: *mut c_void) -> u32;
    fn TerminateProcess(prozess: *mut c_void, code: u32) -> i32;
    fn WaitForSingleObject(griff: *mut c_void, ms: u32) -> u32;
    fn GetExitCodeProcess(prozess: *mut c_void, code: *mut u32) -> i32;
    fn SetDefaultDllDirectories(verzeichnisse: u32) -> i32;
    fn CloseHandle(griff: *mut c_void) -> i32;
    fn GetHandleInformation(griff: *mut c_void, flags: *mut u32) -> i32;
    fn GetFileType(griff: *mut c_void) -> u32;
    fn LocalFree(speicher: *mut c_void) -> *mut c_void;
    fn GetFileInformationByHandleEx(
        griff: *mut c_void,
        klasse: i32,
        info: *mut c_void,
        laenge: u32,
    ) -> i32;
    fn SetFileInformationByHandle(
        griff: *mut c_void,
        klasse: i32,
        info: *const c_void,
        laenge: u32,
    ) -> i32;
    fn GetSystemWindowsDirectoryW(puffer: *mut u16, laenge: u32) -> u32;
}

/// `JobObjectExtendedLimitInformation` of `SetInformationJobObject`.
const JOB_OBJECT_EXTENDED_LIMIT_INFORMATION: i32 = 9;
/// Every process of the job ends when the last handle of the job is closed.
const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x2000;

/// `JOBOBJECT_BASIC_LIMIT_INFORMATION` (`winnt.h`); `repr(C)` gives the same padding (64 bytes on 64 bit).
#[repr(C)]
#[derive(Default)]
struct JobGrenzen {
    zeit_prozess: i64,
    zeit_job: i64,
    flags: u32,
    arbeitsmenge_min: usize,
    arbeitsmenge_max: usize,
    prozesse_max: u32,
    affinitaet: usize,
    prioritaet: u32,
    planung: u32,
}

/// `JOBOBJECT_EXTENDED_LIMIT_INFORMATION`: the basic limits, `IO_COUNTERS` (six `u64`) and four sizes (144 bytes on 64 bit).
#[repr(C)]
#[derive(Default)]
struct JobGrenzenErweitert {
    grundlage: JobGrenzen,
    ein_aus: [u64; 6],
    speicher_prozess: usize,
    speicher_job: usize,
    spitze_prozess: usize,
    spitze_job: usize,
}

#[cfg(feature = "pruefbau")]
thread_local! {
    /// Test build: while `true`, [`Job::neu`] of this thread fails before it makes a job. It reaches the refusal of a start without a
    /// job (contract `dienst`, section 21a point 4) without an error of the system.
    pub(crate) static JOB_VERWEIGERN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(feature = "pruefbau")]
thread_local! {
    /// Test build: the milliseconds the carrier of a new child reads in this thread before the child joins its job. It widens the gap
    /// between the start of the starter and its job, so that a starter that does not wait for the job is seen (section 21a point 5).
    pub(crate) static JOB_VERZOEGERN: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// `JobObjectAssociateCompletionPortInformation` of `SetInformationJobObject`.
const JOB_OBJECT_ASSOCIATE_COMPLETION_PORT_INFORMATION: i32 = 7;
/// The message of the completion port of a job for a process that came into the job; its overlapped value is the pid.
const JOB_OBJECT_MSG_NEW_PROCESS: u32 = 6;
/// The messages of the completion port of a job for a process of the job that ended, normally or not; the overlapped value is the pid.
const JOB_OBJECT_MSG_EXIT_PROCESS: u32 = 7;
const JOB_OBJECT_MSG_ABNORMAL_EXIT_PROCESS: u32 = 8;
/// `SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION`: the handle the service holds on a process of the job of a session.
const JOB_PROZESS_RECHTE: u32 = 0x0010_1000;
/// `WAIT_TIMEOUT` of `WaitForSingleObject`: the process of the handle has not ended.
const WARTEN_ABGELAUFEN: u32 = 0x102;

/// `JOBOBJECT_ASSOCIATE_COMPLETION_PORT`.
#[repr(C)]
struct JobPort {
    schluessel: *mut c_void,
    port: *mut c_void,
}

/// A process that came into the job of a session (Nachtrag 01.12.2026, review finding H11): the service holds a handle on it from the
/// message of its arrival on and keeps its start time. While the handle is open, its pid cannot go to another process; the message of
/// its end removes it and closes the handle.
struct JobProzess {
    griff: OwnedHandle,
    start: u64,
}

/// What the service saw of the job of one session, by the pid of its child (the starter): the completion port and the handle of the
/// job, and every process of the job that has not ended (section 21a point 5, Nachtrag 01.12.2026). `Meldung` takes a peer only if its
/// pid is one of them, the process still runs and its start time is the one seen at its arrival. Before 01.12.2026 a pid stayed in the
/// set after the end of its process (alt: "so that a line that `lauf` wrote just before its end is not lost").
struct JobBlick {
    port: usize,
    job: usize,
    pids: std::collections::HashMap<u32, JobProzess>,
}

/// The views of the jobs of all sessions, by the pid of the child of the session.
static JOB_BLICKE: std::sync::Mutex<Option<std::collections::HashMap<u32, JobBlick>>> =
    std::sync::Mutex::new(None);

/// The job object of one session (Nachtrag 25.11.2026, contract `dienst`, section 21): it holds the child, and every process the
/// child starts after it joined is in it too. With `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` the system ends all of them when the handle
/// closes: on drop (the end of the session or of the service) and when the service ends in any other way, because the system closes
/// the handles of an ended process. The handle is not inheritable (no security attributes), so no child holds the job open. It is
/// kept as a number (a kernel handle is valid in every thread), so the value is `Send` like the rest of the session. Since 29.11.2026
/// (section 21a point 5) this is the clean-up job of a session: the child is the starter, a completion port of the job names every
/// process that comes into it, and `einschluss` says that the agent of the session runs in the enclosure.
pub(crate) struct Job {
    griff: usize,
    port: usize,
    /// The pid of the child that joined ([`Job::aufnehmen`]); 0 before.
    kind: std::sync::atomic::AtomicU32,
    /// The agent of the session runs in the enclosure (section 21a point 9): set by [`einschluss_merken`].
    pub(crate) einschluss: bool,
    /// [`Job::beenden`] has ended the processes of the job.
    beendet: bool,
}

impl Job {
    /// A new job that ends its processes when it closes, still empty, with its completion port.
    ///
    /// # Errors
    /// The job or its port could not be made or set (in the test build also while `JOB_VERWEIGERN` is set in this thread).
    pub(crate) fn neu() -> io::Result<Self> {
        #[cfg(feature = "pruefbau")]
        if JOB_VERWEIGERN.with(std::cell::Cell::get) {
            return Err(io::Error::other("job refused by the test build"));
        }
        // SAFETY: null security attributes (not inheritable) and no name are allowed; the result is checked below.
        let roh = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if roh.is_null() {
            return Err(io::Error::last_os_error());
        }
        // from here on, `Drop` closes the handles on every way out
        let mut job = Self {
            griff: roh.expose_provenance(),
            port: 0,
            kind: std::sync::atomic::AtomicU32::new(0),
            einschluss: false,
            beendet: false,
        };
        let mut grenzen = JobGrenzenErweitert::default();
        grenzen.grundlage.flags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        // SAFETY: `job` holds the valid job from above; `grenzen` has the layout of `JOBOBJECT_EXTENDED_LIMIT_INFORMATION`, its size
        // is passed, and it lives for the call.
        let gesetzt = unsafe {
            SetInformationJobObject(
                job.griff(),
                JOB_OBJECT_EXTENDED_LIMIT_INFORMATION,
                (&raw const grenzen).cast(),
                u32::try_from(size_of::<JobGrenzenErweitert>()).unwrap_or(u32::MAX),
            )
        };
        if gesetzt == 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `INVALID_HANDLE_VALUE` with no existing port makes a new port (one thread at a time); the result is checked.
        let port = unsafe {
            CreateIoCompletionPort(
                std::ptr::without_provenance_mut(usize::MAX),
                std::ptr::null_mut(),
                0,
                1,
            )
        };
        if port.is_null() {
            return Err(io::Error::last_os_error());
        }
        job.port = port.expose_provenance();
        let verbindung = JobPort {
            schluessel: std::ptr::null_mut(),
            port,
        };
        // SAFETY: valid job and port; `verbindung` has the layout of `JOBOBJECT_ASSOCIATE_COMPLETION_PORT` and lives for the call.
        let verbunden = unsafe {
            SetInformationJobObject(
                job.griff(),
                JOB_OBJECT_ASSOCIATE_COMPLETION_PORT_INFORMATION,
                (&raw const verbindung).cast(),
                u32::try_from(size_of::<JobPort>()).unwrap_or(u32::MAX),
            )
        };
        if verbunden == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(job)
    }

    /// Puts the process of `griff` into the job; from then on [`gegenseite_gut`] finds the job by the pid of that process.
    ///
    /// # Errors
    /// The process could not join (for example because it has ended already).
    pub(crate) fn aufnehmen(&self, griff: std::os::windows::io::RawHandle) -> io::Result<()> {
        // SAFETY: `self` holds the valid job; `griff` is the handle of the child that the carrier holds open while the caller borrows it.
        if unsafe { AssignProcessToJobObject(self.griff(), griff.cast()) } == 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `griff` is a valid process handle (see above); the call only reads its id.
        let pid = unsafe { GetProcessId(griff.cast()) };
        if pid != 0 {
            self.kind.store(pid, Ordering::SeqCst);
            let mut blicke = JOB_BLICKE
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            blicke.get_or_insert_with(Default::default).insert(
                pid,
                JobBlick {
                    port: self.port,
                    job: self.griff,
                    pids: std::collections::HashMap::new(),
                },
            );
        }
        Ok(())
    }

    /// A new job with the process of `griff` in it ([`Job::neu`], then [`Job::aufnehmen`]).
    ///
    /// # Errors
    /// See both.
    #[cfg(test)]
    pub(crate) fn fuer(griff: std::os::windows::io::RawHandle) -> io::Result<Self> {
        let job = Self::neu()?;
        job.aufnehmen(griff)?;
        Ok(job)
    }

    /// Ends every process in the job with the code 1 (the code of `TerminateProcess` of `portable-pty`, which the carrier reads as an
    /// asked end), once.
    fn beenden(&mut self) {
        if !self.beendet {
            self.beendet = true;
            // SAFETY: `self` holds the valid job; the call takes a code and changes nothing else.
            unsafe { TerminateJobObject(self.griff(), 1) };
        }
    }

    /// The handle of the job.
    fn griff(&self) -> *mut c_void {
        std::ptr::with_exposed_provenance_mut(self.griff)
    }
}

impl Drop for Job {
    /// Closes the job: the system ends every process still in it. The view of the job goes first, so no check uses the port after it.
    fn drop(&mut self) {
        let kind = self.kind.load(Ordering::SeqCst);
        if kind != 0 {
            let mut blicke = JOB_BLICKE
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(b) = blicke.as_mut() {
                b.remove(&kind);
            }
        }
        // SAFETY: both handles came from `CreateJobObjectW` and `CreateIoCompletionPort` (0: none), belong to this value alone and are
        // closed once.
        unsafe {
            CloseHandle(self.griff());
            if self.port != 0 {
                CloseHandle(std::ptr::with_exposed_provenance_mut(self.port));
            }
        }
    }
}

/// Section 21a point 5 (Nachtrag 01.12.2026): `true` when the process `peer` came into the job of the session whose child is `kind`
/// (the clean-up job), has not ended, and has the start time seen at its arrival. The messages of the completion port are read without
/// waiting first: an arrival holds the process (only when it is in this job), an end removes it. A session without a job has no such
/// process (fail closed).
fn im_job_der_sitzung(kind: u32, peer: u32) -> bool {
    let mut blicke = JOB_BLICKE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(blick) = blicke.as_mut().and_then(|b| b.get_mut(&kind)) else {
        return false;
    };
    loop {
        let mut nachricht: u32 = 0;
        let mut schluessel: usize = 0;
        let mut wert: *mut c_void = std::ptr::null_mut();
        // SAFETY: the port of a job that lives (its view is removed under this lock before the port is closed); the out values live for
        // the call; a timeout of 0 never waits.
        let ok = unsafe {
            GetQueuedCompletionStatus(
                std::ptr::with_exposed_provenance_mut(blick.port),
                &raw mut nachricht,
                &raw mut schluessel,
                &raw mut wert,
                0,
            )
        };
        if ok == 0 {
            break;
        }
        // the overlapped value of these messages is the pid of the process
        let pid = u32::try_from(wert.addr()).unwrap_or(0);
        match nachricht {
            JOB_OBJECT_MSG_NEW_PROCESS => {
                match job_prozess_halten(std::ptr::with_exposed_provenance_mut(blick.job), pid) {
                    Some(p) => blick.pids.insert(pid, p),
                    None => blick.pids.remove(&pid),
                };
            }
            JOB_OBJECT_MSG_EXIT_PROCESS | JOB_OBJECT_MSG_ABNORMAL_EXIT_PROCESS => {
                blick.pids.remove(&pid);
            }
            _ => {}
        }
    }
    let eintrag = blick
        .pids
        .get(&peer)
        .map(|p| (prozess_lebt(p.griff.as_raw_handle().cast()), p.start));
    job_peer_urteil(eintrag, startzeit_der_pid(peer))
}

/// The decision of [`im_job_der_sitzung`]: the entry of the peer (does its held process run, its start time at the arrival) and the
/// start time of the process that has the pid now. Only a running process with the same start time is the peer; no entry, an ended
/// process, another start time (the pid went to another process) or an unknown time refuse it.
fn job_peer_urteil(eintrag: Option<(bool, u64)>, start_jetzt: Option<u64>) -> bool {
    match (eintrag, start_jetzt) {
        (Some((lebt, start)), Some(jetzt)) => lebt && start == jetzt,
        _ => false,
    }
}

/// Holds the process `pid` that came into the job `job`: a handle with [`JOB_PROZESS_RECHTE`], only when the process is in that job,
/// and its start time. `None` when it cannot be opened (it ended already), is not in the job (its pid went to another process) or has
/// no start time.
fn job_prozess_halten(job: *mut c_void, pid: u32) -> Option<JobProzess> {
    if pid == 0 {
        return None;
    }
    // SAFETY: plain values; the handle is owned by `griff` right below.
    let roh = unsafe { OpenProcess(JOB_PROZESS_RECHTE, 0, pid) };
    if roh.is_null() {
        return None;
    }
    // SAFETY: a new handle that nothing else owns; `OwnedHandle` closes it once.
    let griff = unsafe { OwnedHandle::from_raw_handle(roh.cast()) };
    let mut drin: i32 = 0;
    // SAFETY: a valid process handle with `PROCESS_QUERY_LIMITED_INFORMATION`, the job of a view that lives (its view is removed under
    // the lock of the caller before the job closes); `drin` lives for the call.
    if unsafe { IsProcessInJob(roh, job, &raw mut drin) } == 0 || drin == 0 {
        return None;
    }
    let start = startzeit(roh)?;
    Some(JobProzess { griff, start })
}

/// The start time of the process of `griff` (a handle with `PROCESS_QUERY_LIMITED_INFORMATION`), in units of 100 ns.
fn startzeit(griff: *mut c_void) -> Option<u64> {
    let (mut erzeugt, mut beendet, mut kern, mut nutzer) = (0_u64, 0_u64, 0_u64, 0_u64);
    // SAFETY: a valid process handle; the four out values have the size of `FILETIME` (8 bytes, aligned at least as needed) and live
    // for the call.
    let ok = unsafe {
        GetProcessTimes(
            griff,
            &raw mut erzeugt,
            &raw mut beendet,
            &raw mut kern,
            &raw mut nutzer,
        )
    };
    (ok != 0).then_some(erzeugt)
}

/// The start time of the process that has the pid `pid` now; `None` when there is none or it cannot be read.
fn startzeit_der_pid(pid: u32) -> Option<u64> {
    // SAFETY: plain values; the handle is owned right below.
    let roh = unsafe { OpenProcess(JOB_PROZESS_RECHTE, 0, pid) };
    if roh.is_null() {
        return None;
    }
    // SAFETY: a new handle that nothing else owns; `OwnedHandle` closes it once.
    let griff = unsafe { OwnedHandle::from_raw_handle(roh.cast()) };
    startzeit(griff.as_raw_handle().cast())
}

/// `true` while the process of `griff` (a handle with `SYNCHRONIZE`) runs.
fn prozess_lebt(griff: *mut c_void) -> bool {
    // SAFETY: a valid process handle; a timeout of 0 never waits.
    unsafe { WaitForSingleObject(griff, 0) == WARTEN_ABGELAUFEN }
}

/// `WSAStartup` once per process (version 2.2). `std` starts Winsock only for its own sockets.
fn winsock() -> io::Result<()> {
    static START: OnceLock<i32> = OnceLock::new();
    let code = *START.get_or_init(|| {
        let mut daten = [0_u8; 512];
        // SAFETY: `daten` is larger than `WSADATA` (408 bytes on 64 bit) and lives for the call.
        unsafe { WSAStartup(0x0202, daten.as_mut_ptr()) }
    });
    if code == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(code))
    }
}

fn letzter_fehler() -> io::Error {
    // SAFETY: no argument; reads the error of the last Winsock call of this thread.
    io::Error::from_raw_os_error(unsafe { WSAGetLastError() })
}

/// A new `AF_UNIX` stream socket that no child inherits (`WSA_FLAG_NO_HANDLE_INHERIT`, the counterpart of `CLOEXEC`).
fn neuer_socket() -> io::Result<OwnedSocket> {
    winsock()?;
    // SAFETY: plain values; a null protocol info is allowed.
    let s = unsafe {
        WSASocketW(
            i32::from(AF_UNIX),
            SOCK_STREAM,
            0,
            std::ptr::null_mut(),
            0,
            WSA_FLAG_OVERLAPPED | WSA_FLAG_NO_HANDLE_INHERIT,
        )
    };
    if s == INVALID_SOCKET {
        return Err(letzter_fehler());
    }
    // SAFETY: `s` is a new, valid socket that nothing else owns.
    Ok(unsafe { OwnedSocket::from_raw_socket(s as u64) })
}

fn roh(s: &OwnedSocket) -> Socket {
    // a SOCKET is pointer-sized on Windows; `as_raw_socket` widens it to u64
    usize::try_from(s.as_raw_socket()).unwrap_or(INVALID_SOCKET)
}

/// The address of a path: UTF-8 bytes and a NUL within 108 bytes.
fn adresse(pfad: &Path) -> io::Result<SockaddrUn> {
    let text = pfad
        .to_str()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "path is not UTF-8"))?;
    let bytes = text.as_bytes();
    if bytes.len() >= PFAD_MAX || bytes.contains(&0) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "path too long for AF_UNIX",
        ));
    }
    let mut a = SockaddrUn {
        familie: AF_UNIX,
        pfad: [0; PFAD_MAX],
    };
    a.pfad[..bytes.len()].copy_from_slice(bytes);
    Ok(a)
}

fn laenge_von<T>() -> i32 {
    i32::try_from(size_of::<T>()).unwrap_or(i32::MAX)
}

fn nicht_blockierend(s: &OwnedSocket, an: bool) -> io::Result<()> {
    let mut wert = u32::from(an);
    // SAFETY: valid socket, `wert` lives for the call.
    if unsafe { ioctlsocket(roh(s), FIONBIO, &raw mut wert) } == 0 {
        Ok(())
    } else {
        Err(letzter_fehler())
    }
}

#[cfg_attr(not(test), allow(dead_code))]
fn frist_setzen(s: &OwnedSocket, name: i32, frist: Option<Duration>) -> io::Result<()> {
    let ms: u32 = match frist {
        Some(d) if d.is_zero() => {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "zero timeout"));
        }
        Some(d) => u32::try_from(d.as_millis()).unwrap_or(u32::MAX).max(1),
        None => 0,
    };
    let b = ms.to_ne_bytes();
    // SAFETY: valid socket, a DWORD of 4 bytes as the option value.
    if unsafe { setsockopt(roh(s), SOL_SOCKET, name, b.as_ptr(), 4) } == 0 {
        Ok(())
    } else {
        Err(letzter_fehler())
    }
}

/// A connected `AF_UNIX` stream.
#[derive(Debug)]
pub(crate) struct UnixStream(OwnedSocket);

impl UnixStream {
    /// Connects to the socket at `pfad`.
    pub(crate) fn connect(pfad: impl AsRef<Path>) -> io::Result<Self> {
        let s = neuer_socket()?;
        let a = adresse(pfad.as_ref())?;
        // SAFETY: valid socket; `a` is a complete `sockaddr_un` that lives for the call.
        if unsafe { connect(roh(&s), (&raw const a).cast(), laenge_von::<SockaddrUn>()) } != 0 {
            return Err(letzter_fehler());
        }
        Ok(Self(s))
    }

    /// Two connected streams of this process (Winsock has no `socketpair`): a listener under a fresh name in the folder of the
    /// temporary files of the user, one connection, and the name removed again. The accepted side must come from this process
    /// (`SIO_AF_UNIX_GETPEERPID`), otherwise the pair is refused.
    pub(crate) fn pair() -> io::Result<(Self, Self)> {
        static ZAEHLER: AtomicU64 = AtomicU64::new(0);
        let n = ZAEHLER.fetch_add(1, Ordering::Relaxed);
        let pfad = std::env::temp_dir().join(format!("wbd-{}-{n}.sock", std::process::id()));
        let hoerer = UnixListener::binden(&pfad)?;
        let ergebnis = (|| {
            hoerer.listen()?;
            let a = Self::connect(&pfad)?;
            let (b, _) = hoerer.accept()?;
            if b.peer_pid()? != std::process::id() {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "foreign peer",
                ));
            }
            Ok((a, b))
        })();
        drop(hoerer);
        let _ = std::fs::remove_file(&pfad);
        ergebnis
    }

    /// The process on the other side (`SIO_AF_UNIX_GETPEERPID`).
    pub(crate) fn peer_pid(&self) -> io::Result<u32> {
        let mut pid: u32 = 0;
        let mut zurueck: u32 = 0;
        // SAFETY: valid socket; `pid` (4 bytes) and `zurueck` live for the call; no overlapped I/O.
        let rc = unsafe {
            WSAIoctl(
                roh(&self.0),
                SIO_AF_UNIX_GETPEERPID,
                std::ptr::null(),
                0,
                (&raw mut pid).cast(),
                4,
                &raw mut zurueck,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if rc == 0 {
            Ok(pid)
        } else {
            Err(letzter_fehler())
        }
    }

    pub(crate) fn set_nonblocking(&self, an: bool) -> io::Result<()> {
        nicht_blockierend(&self.0, an)
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn set_read_timeout(&self, frist: Option<Duration>) -> io::Result<()> {
        frist_setzen(&self.0, SO_RCVTIMEO, frist)
    }

    pub(crate) fn shutdown(&self, wie: Shutdown) -> io::Result<()> {
        let w = match wie {
            Shutdown::Read => 0,
            Shutdown::Write => 1,
            Shutdown::Both => 2,
        };
        // SAFETY: valid socket.
        if unsafe { shutdown(roh(&self.0), w) } == 0 {
            Ok(())
        } else {
            Err(letzter_fehler())
        }
    }

    fn lesen(&self, puffer: &mut [u8]) -> io::Result<usize> {
        let n = i32::try_from(puffer.len()).unwrap_or(i32::MAX);
        // SAFETY: valid socket; at most `n` bytes are written into `puffer`.
        let r = unsafe { recv(roh(&self.0), puffer.as_mut_ptr(), n, 0) };
        usize::try_from(r).map_err(|_| letzter_fehler())
    }

    /// At most [`SCHREIB_MAX`] bytes per call: a non-blocking `AF_UNIX` socket of Windows takes two calls whole, whatever their
    /// size, before it says `WSAEWOULDBLOCK` (measured 25.11.2026: 2 x 4 000 000 bytes, and 2 x 65 536 bytes). Without the bound two
    /// frames of up to 16 MiB would sit in the system and out of the count `ausstehend` of DI5; with it at most 128 KiB, about the
    /// buffer of a Unix socket.
    fn schreiben(&self, puffer: &[u8]) -> io::Result<usize> {
        let n = i32::try_from(puffer.len().min(SCHREIB_MAX)).unwrap_or(i32::MAX);
        // SAFETY: valid socket; at most `n` bytes are read from `puffer`.
        let r = unsafe { send(roh(&self.0), puffer.as_ptr(), n, 0) };
        usize::try_from(r).map_err(|_| letzter_fehler())
    }
}

impl Read for UnixStream {
    fn read(&mut self, puffer: &mut [u8]) -> io::Result<usize> {
        self.lesen(puffer)
    }
}

impl Read for &UnixStream {
    fn read(&mut self, puffer: &mut [u8]) -> io::Result<usize> {
        self.lesen(puffer)
    }
}

impl Write for UnixStream {
    fn write(&mut self, puffer: &[u8]) -> io::Result<usize> {
        self.schreiben(puffer)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Write for &UnixStream {
    fn write(&mut self, puffer: &[u8]) -> io::Result<usize> {
        self.schreiben(puffer)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl AsFd for UnixStream {
    fn as_fd(&self) -> BorrowedSocket<'_> {
        self.0.as_socket()
    }
}

/// The place of the address of the other side that `std` returns from `accept`; the service never reads it.
#[derive(Debug)]
pub(crate) struct Adresse;

/// A listening `AF_UNIX` socket.
#[derive(Debug)]
pub(crate) struct UnixListener(OwnedSocket);

impl UnixListener {
    /// A socket bound to `pfad`, not yet listening.
    fn binden(pfad: &Path) -> io::Result<Self> {
        let s = neuer_socket()?;
        let a = adresse(pfad)?;
        // SAFETY: valid socket; `a` is a complete `sockaddr_un` that lives for the call.
        if unsafe { bind(roh(&s), (&raw const a).cast(), laenge_von::<SockaddrUn>()) } != 0 {
            return Err(letzter_fehler());
        }
        Ok(Self(s))
    }

    fn listen(&self) -> io::Result<()> {
        // SAFETY: valid, bound socket.
        if unsafe { listen(roh(&self.0), 128) } == 0 {
            Ok(())
        } else {
            Err(letzter_fehler())
        }
    }

    /// Takes one connection. The second value stands for the address of `std` (no use here).
    pub(crate) fn accept(&self) -> io::Result<(UnixStream, Adresse)> {
        // SAFETY: valid listening socket; no address is asked for.
        let s = unsafe { accept(roh(&self.0), std::ptr::null_mut(), std::ptr::null_mut()) };
        if s == INVALID_SOCKET {
            return Err(letzter_fehler());
        }
        // SAFETY: `s` is a new, valid socket that nothing else owns.
        Ok((
            UnixStream(unsafe { OwnedSocket::from_raw_socket(s as u64) }),
            Adresse,
        ))
    }

    pub(crate) fn set_nonblocking(&self, an: bool) -> io::Result<()> {
        nicht_blockierend(&self.0, an)
    }
}

impl AsFd for UnixListener {
    fn as_fd(&self) -> BorrowedSocket<'_> {
        self.0.as_socket()
    }
}

/// The socket folder, held open from the check to the end without `FILE_SHARE_DELETE`.
#[derive(Debug)]
pub(crate) struct Ordner {
    _griff: File,
    pfad: PathBuf,
}

impl Ordner {
    /// The folder itself (the counterpart of `as_fd` on Unix).
    pub(crate) fn as_fd(&self) -> &Self {
        self
    }

    /// The path the folder was opened by; it cannot change while the folder is open.
    pub(crate) fn pfad(&self) -> &Path {
        &self.pfad
    }
}

fn attribut_tag(datei: &File) -> io::Result<AttributTag> {
    let mut info = AttributTag {
        attribute: 0,
        tag: 0,
    };
    // SAFETY: valid handle; `info` has the layout of `FILE_ATTRIBUTE_TAG_INFO` and lives for the call.
    let ok = unsafe {
        GetFileInformationByHandleEx(
            datei.as_raw_handle(),
            FILE_ATTRIBUTE_TAG_INFO,
            (&raw mut info).cast(),
            8,
        )
    };
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(info)
    }
}

/// The SID of the user of this process, in its binary form.
pub(crate) fn eigene_sid() -> io::Result<Vec<u8>> {
    static SID: OnceLock<Result<Vec<u8>, i32>> = OnceLock::new();
    SID.get_or_init(|| sid_lesen().map_err(|e| e.raw_os_error().unwrap_or(0)))
        .clone()
        .map_err(io::Error::from_raw_os_error)
}

fn sid_lesen() -> io::Result<Vec<u8>> {
    let mut token: *mut c_void = std::ptr::null_mut();
    // SAFETY: the pseudo handle of this process; `token` receives a new handle that is closed below.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut puffer = vec![0_u64; 128];
    let mut laenge: u32 = 0;
    let groesse = u32::try_from(puffer.len() * 8).unwrap_or(0);
    // SAFETY: valid token; `puffer` (1024 bytes, aligned to 8) takes the `TOKEN_USER` and its SID.
    let ok = unsafe {
        GetTokenInformation(
            token,
            TOKEN_USER_KLASSE,
            puffer.as_mut_ptr().cast(),
            groesse,
            &raw mut laenge,
        )
    };
    let fehler = io::Error::last_os_error();
    // SAFETY: `token` came from `OpenProcessToken` and is closed once.
    unsafe { CloseHandle(token) };
    if ok == 0 {
        return Err(fehler);
    }
    // TOKEN_USER starts with SID_AND_ATTRIBUTES, whose first field is the pointer to the SID (inside `puffer`)
    // SAFETY: `GetTokenInformation` succeeded, so the first pointer-sized field of `puffer` points at a valid SID in `puffer`.
    let sid = unsafe { *puffer.as_ptr().cast::<*const c_void>() };
    sid_kopie(sid).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "invalid SID"))
}

/// A copy of the SID at `sid`, if it is valid.
fn sid_kopie(sid: *const c_void) -> Option<Vec<u8>> {
    if sid.is_null() {
        return None;
    }
    // SAFETY: `sid` is not null and points at a SID from the system (owner, ACE or token); `IsValidSid` checks its form
    // before `GetLengthSid` reads its length, and the copy reads exactly that many bytes.
    unsafe {
        if IsValidSid(sid) == 0 {
            return None;
        }
        let n = GetLengthSid(sid) as usize;
        Some(std::slice::from_raw_parts(sid.cast::<u8>(), n).to_vec())
    }
}

/// An entry of an access list: type, flags and SID.
struct Eintrag {
    typ: u8,
    /// The flags of the head of the entry (`AceFlags`, byte 1; 0 for an entry that could not be read).
    flags: u8,
    /// The access mask of an allowed or denied entry (0 for other types).
    maske: u32,
    sid: Option<Vec<u8>>,
}

/// Owner, protection and entries of the access list of an open file or folder.
struct Sicherheit {
    besitzer: Option<Vec<u8>>,
    geschuetzt: bool,
    /// `None`: no list at all (a null DACL, which allows everyone everything).
    eintraege: Option<Vec<Eintrag>>,
}

fn sicherheit_lesen(datei: &File) -> io::Result<Sicherheit> {
    let mut besitzer: *mut c_void = std::ptr::null_mut();
    let mut dacl: *mut c_void = std::ptr::null_mut();
    let mut beschreibung: *mut c_void = std::ptr::null_mut();
    // SAFETY: valid handle with READ_CONTROL; the out pointers live for the call; `beschreibung` is freed below with LocalFree,
    // and `besitzer` and `dacl` point into it.
    let rc = unsafe {
        GetSecurityInfo(
            datei.as_raw_handle(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            &raw mut besitzer,
            std::ptr::null_mut(),
            &raw mut dacl,
            std::ptr::null_mut(),
            &raw mut beschreibung,
        )
    };
    if rc != 0 {
        return Err(io::Error::from_raw_os_error(i32::try_from(rc).unwrap_or(0)));
    }
    let ergebnis = sicherheit_aus(besitzer, dacl, beschreibung);
    // SAFETY: `beschreibung` was allocated by `GetSecurityInfo` and is freed once; nothing points into it after this.
    unsafe { LocalFree(beschreibung) };
    Ok(ergebnis)
}

fn sicherheit_aus(
    besitzer: *mut c_void,
    dacl: *mut c_void,
    beschreibung: *mut c_void,
) -> Sicherheit {
    let mut steuerung: u16 = 0;
    let mut revision: u32 = 0;
    // SAFETY: `beschreibung` is the valid descriptor from `GetSecurityInfo`.
    let geschuetzt = unsafe {
        GetSecurityDescriptorControl(beschreibung, &raw mut steuerung, &raw mut revision)
    } != 0
        && steuerung & SE_DACL_PROTECTED != 0;
    Sicherheit {
        besitzer: sid_kopie(besitzer),
        geschuetzt,
        eintraege: liste_eintraege(dacl),
    }
}

/// The entries of the access list `dacl` (a valid ACL or null); `None` for null (no list at all).
fn liste_eintraege(dacl: *mut c_void) -> Option<Vec<Eintrag>> {
    if dacl.is_null() {
        None
    } else {
        // SAFETY: `dacl` is a valid ACL; its head is read, and `GetAce` checks each index against it.
        let anzahl = unsafe { (*dacl.cast::<AclKopf>()).anzahl };
        let mut liste = Vec::new();
        for i in 0..u32::from(anzahl) {
            let mut ace: *mut c_void = std::ptr::null_mut();
            // SAFETY: valid ACL, index below its count.
            if unsafe { GetAce(dacl, i, &raw mut ace) } == 0 || ace.is_null() {
                liste.push(Eintrag {
                    typ: u8::MAX,
                    flags: 0,
                    maske: 0,
                    sid: None,
                });
                continue;
            }
            // SAFETY: `ace` points at an ACE of the list; its first two bytes are the type and the flags (the head of an ACE is 4
            // bytes). The SID of an allowed or denied ACE starts after the head (4 bytes) and the mask (4 bytes); other types are
            // not read further.
            let (typ, flags) = unsafe { (*ace.cast::<u8>(), *ace.cast::<u8>().add(1)) };
            let (maske, sid) = if typ == ACCESS_ALLOWED_ACE_TYPE || typ == ACCESS_DENIED_ACE_TYPE {
                // SAFETY: as above; the mask is the 4 bytes after the head, read without alignment.
                let maske = unsafe { ace.cast::<u8>().add(4).cast::<u32>().read_unaligned() };
                (maske, sid_kopie(unsafe { ace.cast::<u8>().add(8) }.cast()))
            } else {
                (0, None)
            };
            liste.push(Eintrag {
                typ,
                flags,
                maske,
                sid,
            });
        }
        Some(liste)
    }
}

fn verweigert(text: &str) -> StartFehler {
    StartFehler::neu(3, text)
}

/// `socket.ordner` of the start file this process read (`startdatei_lesen`): the one folder the service makes itself when it is
/// missing. Any other folder of DI2 (such as the folder of `lauf.bestand`) is only checked.
static SOCKET_ORDNER: OnceLock<PathBuf> = OnceLock::new();

/// Notes `socket.ordner` of the start file of this process; the first start file counts.
fn socket_ordner_merken(ordner: &Path) {
    let _ = SOCKET_ORDNER.set(ordner.to_path_buf());
}

/// The fixed code of a socket folder that could not be made (exit code 3).
fn socket_ordner_code(f: winsys::Fehler) -> &'static str {
    match f {
        winsys::Fehler::Fehlt => "socket_ordner.eltern_fehlt",
        winsys::Fehler::Form => "socket_ordner.form",
        winsys::Fehler::Umgelenkt => "socket_ordner.umgelenkt",
        winsys::Fehler::Zurueckgelesen => "socket_ordner.zurueckgelesen",
        _ => "socket_ordner.nicht_anlegbar",
    }
}

/// DI2 point 1 under Windows (decision of the orchestrator, 16.12.2026; a departure from Unix, where a missing folder ends the start):
/// when `ordner` is the socket folder of the start file and nothing is at its path, the service makes it as the person with
/// `winsys::eigen_anlegen` (`CreateDirectoryW` with the descriptor given to the creation, owner the person, a protected list, read
/// back at the handle). An entry at the path, whatever it is, is never touched: the check of [`ordner_oeffnen`] judges it, and a
/// foreign or wrong entry ends the start with exit code 3. A folder that cannot be made ends the start with exit code 3 and a fixed
/// code. Nothing is ever repaired.
fn socket_ordner_anlegen(ordner: &Path) -> Result<(), StartFehler> {
    socket_ordner_anlegen_fuer(ordner, SOCKET_ORDNER.get().map(PathBuf::as_path))
}

/// [`socket_ordner_anlegen`] with the noted socket folder `gemerkt` (the seam of the tests).
fn socket_ordner_anlegen_fuer(ordner: &Path, gemerkt: Option<&Path>) -> Result<(), StartFehler> {
    if gemerkt != Some(ordner) {
        return Ok(());
    }
    match std::fs::symlink_metadata(ordner) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        _ => return Ok(()),
    }
    match winsys::eigen_anlegen(ordner, winsys::Art::Ordner) {
        // an entry that appeared meanwhile is judged by the check like any other
        Ok(_) | Err(winsys::Fehler::Besteht) => Ok(()),
        Err(f) => Err(verweigert(&format!(
            "Ordner des Sockets nicht anlegbar: {}",
            socket_ordner_code(f)
        ))),
    }
}

/// DI2 points 1 to 3 under Windows: the folder exists, is a folder and no reparse point (no link, no junction), belongs to the
/// own user and its protected list allows nobody but the own user and `SYSTEM`. The check runs on the open handle, so the
/// folder that is checked is the folder that is held.
pub(crate) fn ordner_oeffnen(ordner: &Path, _euid: u32) -> Result<Ordner, StartFehler> {
    socket_ordner_anlegen(ordner)?;
    let griff = OpenOptions::new()
        .access_mode(READ_CONTROL | FILE_LIST_DIRECTORY | FILE_READ_ATTRIBUTES | SYNCHRONIZE)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(ordner)
        .map_err(|e| {
            verweigert(&format!(
                "Ordner des Sockets fehlt oder ist nicht lesbar: {}",
                e.kind()
            ))
        })?;
    let info = attribut_tag(&griff).map_err(|_| verweigert("Ordner des Sockets nicht pruefbar"))?;
    if info.attribute & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(verweigert("Ordner des Sockets ist ein symbolischer Link"));
    }
    if info.attribute & FILE_ATTRIBUTE_DIRECTORY == 0 {
        return Err(verweigert("Ordner des Sockets ist kein Ordner"));
    }
    let eigen = eigene_sid().map_err(|_| verweigert("eigener Benutzer nicht lesbar"))?;
    let s =
        sicherheit_lesen(&griff).map_err(|_| verweigert("Ordner des Sockets nicht pruefbar"))?;
    if s.besitzer.as_deref() != Some(eigen.as_slice()) {
        return Err(verweigert(
            "Ordner des Sockets gehoert einem anderen Benutzer",
        ));
    }
    if !liste_nur_eigen(&s, &eigen) {
        return Err(verweigert(
            "Ordner des Sockets ist fuer andere offen (Zugriffsliste nicht geschuetzt oder mit anderen Eintraegen statt 0700)",
        ));
    }
    Ok(Ordner {
        _griff: griff,
        pfad: ordner.to_path_buf(),
    })
}

/// Whether the list is protected and every entry names the own user or `SYSTEM` (a deny entry of anyone only takes away).
fn liste_nur_eigen(s: &Sicherheit, eigen: &[u8]) -> bool {
    let Some(eintraege) = s.eintraege.as_ref() else {
        return false;
    };
    s.geschuetzt
        && eintraege.iter().all(|e| match (e.typ, e.sid.as_deref()) {
            (ACCESS_DENIED_ACE_TYPE, Some(_)) => true,
            (ACCESS_ALLOWED_ACE_TYPE, Some(sid)) => sid == eigen || sid == SID_SYSTEM,
            _ => false,
        })
        && eigen_darf(eintraege, eigen, FILE_ALL_ACCESS)
}

/// Read and write of a file (`FILE_GENERIC_READ | FILE_GENERIC_WRITE`): what the owner holds with mode 0600.
const LESEN_SCHREIBEN: u32 = 0x0012_0089 | 0x0012_0116;

/// Whether an allowed entry of the own user holds at least `noetig` (the owner bits of the mode: `rwx` of 0700 is full access, `rw`
/// of 0600 is read and write). Without it the list is not the counterpart of the exact mode (a folder 0600 under Unix is refused too).
fn eigen_darf(eintraege: &[Eintrag], eigen: &[u8], noetig: u32) -> bool {
    eintraege.iter().any(|e| {
        e.typ == ACCESS_ALLOWED_ACE_TYPE
            && e.sid.as_deref() == Some(eigen)
            && e.maske & noetig == noetig
    })
}

/// The socket entry for setting its list: opened as the entry itself (no reparse point is followed), and it must be an
/// `AF_UNIX` entry.
fn eintrag_oeffnen(pfad: &Path) -> io::Result<File> {
    let griff = OpenOptions::new()
        .access_mode(READ_CONTROL | WRITE_DAC | WRITE_OWNER)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(pfad)?;
    let info = attribut_tag(&griff)?;
    if info.attribute & FILE_ATTRIBUTE_REPARSE_POINT == 0 || info.tag != IO_REPARSE_TAG_AF_UNIX {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "not an AF_UNIX entry",
        ));
    }
    Ok(griff)
}

/// DI2 point 5 under Windows: the entry gets the own user as owner and a protected list with one entry, full access for the
/// own user (the counterpart of 0600); then the list is read back.
fn socket_liste_setzen(pfad: &Path) -> Result<(), ()> {
    let griff = eintrag_oeffnen(pfad).map_err(|_| ())?;
    liste_eigen_setzen(&griff, false)
}

/// Sets the own user as owner and a protected list with one entry, full access for the own user (inherited by what is made
/// below a folder when `vererben`), and reads it back.
fn liste_eigen_setzen(griff: &File, vererben: bool) -> Result<(), ()> {
    let eigen = eigene_sid().map_err(|_| ())?;
    // OBJECT_INHERIT_ACE | CONTAINER_INHERIT_ACE
    let acl = liste_eigen_bauen(&eigen, if vererben { 0x3 } else { 0 })?;
    // SAFETY: valid handle with WRITE_DAC and WRITE_OWNER; the SID and the ACL live for the call; the system copies them.
    let rc = unsafe {
        SetSecurityInfo(
            griff.as_raw_handle(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION
                | DACL_SECURITY_INFORMATION
                | PROTECTED_DACL_SECURITY_INFORMATION,
            eigen.as_ptr().cast_mut().cast(),
            std::ptr::null_mut(),
            acl.as_ptr().cast(),
            std::ptr::null(),
        )
    };
    if rc != 0 {
        return Err(());
    }
    let s = sicherheit_lesen(griff).map_err(|_| ())?;
    if genau_eigen(&s, &eigen) {
        Ok(())
    } else {
        Err(())
    }
}

/// Whether `s` is what [`liste_eigen_setzen`] sets: the owner `eigen` and a protected list with one allowed entry for `eigen`.
fn genau_eigen(s: &Sicherheit, eigen: &[u8]) -> bool {
    s.geschuetzt
        && s.besitzer.as_deref() == Some(eigen)
        && s.eintraege.as_ref().is_some_and(|l| {
            l.len() == 1
                && l[0].typ == ACCESS_ALLOWED_ACE_TYPE
                && l[0].sid.as_deref() == Some(eigen)
        })
}

/// `SECURITY_DESCRIPTOR` in the absolute form (64 bit): the revision, a byte of 0, the control and the four pointers.
#[repr(C)]
struct BeschreibungAbsolut {
    revision: u8,
    sbz1: u8,
    steuerung: u16,
    besitzer: *const c_void,
    gruppe: *const c_void,
    sacl: *const c_void,
    dacl: *const c_void,
}

/// `SECURITY_DESCRIPTOR_REVISION` and `SE_DACL_PRESENT`.
const SD_REVISION: u8 = 1;
const SE_DACL_PRESENT: u16 = 0x0004;

/// What a new file gets at its making ([`l9::nt_oeffnen`] with `FILE_CREATE`): the own user as owner and a protected list with one
/// entry, full access for the own user. So the file never has an inherited list, not even for a moment (the counterpart of the mode
/// 0600 of `openat` with `O_CREAT`).
struct NeuEigen {
    sid: Vec<u8>,
    acl: Vec<u32>,
}

impl NeuEigen {
    fn neu() -> Result<Self, ()> {
        let sid = eigene_sid().map_err(|_| ())?;
        let acl = liste_eigen_bauen(&sid, 0)?;
        Ok(Self { sid, acl })
    }

    /// The descriptor for one call: it points into `self` and lives no longer than the borrow.
    fn beschreibung(&self) -> BeschreibungAbsolut {
        BeschreibungAbsolut {
            revision: SD_REVISION,
            sbz1: 0,
            steuerung: SE_DACL_PRESENT | SE_DACL_PROTECTED,
            besitzer: self.sid.as_ptr().cast(),
            gruppe: std::ptr::null(),
            sacl: std::ptr::null(),
            dacl: self.acl.as_ptr().cast(),
        }
    }
}

/// The buffer of an `ACL` with one allowed entry, full access for the SID `eigen`, with the entry flags `flags`.
fn liste_eigen_bauen(eigen: &[u8], flags: u32) -> Result<Vec<u32>, ()> {
    let laenge = 8 + 8 + eigen.len();
    let mut acl = vec![0_u32; laenge.div_ceil(4) + 1];
    let groesse = u32::try_from(acl.len() * 4).map_err(|_| ())?;
    // SAFETY: `acl` is DWORD aligned and large enough for the head and one allowed ACE with this SID; `eigen` is a valid SID.
    let gebaut = unsafe {
        InitializeAcl(acl.as_mut_ptr().cast(), groesse, ACL_REVISION) != 0
            && AddAccessAllowedAceEx(
                acl.as_mut_ptr().cast(),
                ACL_REVISION,
                flags,
                FILE_ALL_ACCESS,
                eigen.as_ptr().cast(),
            ) != 0
    };
    if gebaut { Ok(acl) } else { Err(()) }
}

/// Binds, sets the list of the entry and listens (DI2 point 5, exit code 1 on every error; the entry is removed again).
pub(crate) fn socket_binden(pfad: &Path, wurzel: &Ordner) -> Result<UnixListener, StartFehler> {
    let _ = wurzel;
    let hoerer =
        UnixListener::binden(pfad).map_err(|e| StartFehler::neu(1, &format!("bind: {e}")))?;
    if socket_liste_setzen(pfad).is_err() {
        drop(hoerer);
        let _ = std::fs::remove_file(pfad);
        return Err(StartFehler::neu(
            1,
            "chmod: Zugriffsliste des Sockets nicht gesetzt",
        ));
    }
    if let Err(e) = hoerer.listen() {
        drop(hoerer);
        let _ = std::fs::remove_file(pfad);
        return Err(StartFehler::neu(1, &format!("listen: {e}")));
    }
    Ok(hoerer)
}

/// Binds the socket `pfad` with the list of the own user alone and listens, non-blocking (the socket of the report of `lauf`,
/// contract section 18). The entry is removed again on every error.
pub(crate) fn socket_binden_pfad(pfad: &Path) -> io::Result<UnixListener> {
    let hoerer = UnixListener::binden(pfad)?;
    let fertig = socket_liste_setzen(pfad)
        .map_err(|()| io::Error::from(io::ErrorKind::PermissionDenied))
        .and_then(|()| hoerer.listen())
        .and_then(|()| hoerer.set_nonblocking(true));
    if let Err(e) = fertig {
        drop(hoerer);
        let _ = std::fs::remove_file(pfad);
        return Err(e);
    }
    Ok(hoerer)
}

/// Why an entry is not a folder or file of the own user (the grounds of the Unix forms).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Eigen {
    /// The entry is missing.
    Fehlt,
    /// It cannot be opened for another reason.
    Unlesbar,
    /// A reparse point (link, junction, `AF_UNIX` entry).
    Link,
    /// A folder where a file is wanted, or the other way round.
    Art,
    /// Another owner.
    Fremd,
    /// The list is not the counterpart of 0700 (folder) or 0600 (file).
    Offen,
}

/// Opens `pfad` itself (no reparse point followed) with read access when `lesen`, and checks that it is a folder (`ordner`) or a
/// file of the own user with a protected list: a folder allows only the own user and `SYSTEM` (0700), a file only the own user (0600).
pub(crate) fn eigen_oeffnen(pfad: &Path, ordner: bool, lesen: bool) -> Result<File, Eigen> {
    eigen_pruefen(pfad, ordner, lesen, true)
}

/// Like [`eigen_oeffnen`] without the check of the list: a folder or file of the own user, no reparse point (the rule of the old
/// target list, DI12 point 15a, which under Unix checks the owner and not the mode).
pub(crate) fn eigen_besitz(pfad: &Path, ordner: bool) -> bool {
    eigen_pruefen(pfad, ordner, false, false).is_ok()
}

fn eigen_pruefen(pfad: &Path, ordner: bool, lesen: bool, liste: bool) -> Result<File, Eigen> {
    const FILE_GENERIC_READ: u32 = 0x0012_0089;
    let zugriff = READ_CONTROL
        | FILE_READ_ATTRIBUTES
        | SYNCHRONIZE
        | if lesen { FILE_GENERIC_READ } else { 0 };
    let griff = OpenOptions::new()
        .access_mode(zugriff)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(pfad)
        .map_err(|e| {
            if e.kind() == io::ErrorKind::NotFound {
                Eigen::Fehlt
            } else {
                Eigen::Unlesbar
            }
        })?;
    let info = attribut_tag(&griff).map_err(|_| Eigen::Unlesbar)?;
    if info.attribute & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(Eigen::Link);
    }
    if (info.attribute & FILE_ATTRIBUTE_DIRECTORY != 0) != ordner {
        return Err(Eigen::Art);
    }
    let eigen = eigene_sid().map_err(|_| Eigen::Unlesbar)?;
    let s = sicherheit_lesen(&griff).map_err(|_| Eigen::Unlesbar)?;
    if s.besitzer.as_deref() != Some(eigen.as_slice()) {
        return Err(Eigen::Fremd);
    }
    if !liste {
        return Ok(griff);
    }
    let gut = if ordner {
        liste_nur_eigen(&s, &eigen)
    } else {
        datei_liste_gut(&s, &eigen)
    };
    if gut { Ok(griff) } else { Err(Eigen::Offen) }
}

/// The counterpart of the mode 0600 for a file: the list is protected, every entry that allows names the own user (an entry that
/// denies only takes away), and the own user holds read and write. The owner is not checked here.
fn datei_liste_gut(s: &Sicherheit, eigen: &[u8]) -> bool {
    s.geschuetzt
        && s.eintraege.as_ref().is_some_and(|l| {
            l.iter().all(|e| match (e.typ, e.sid.as_deref()) {
                (ACCESS_DENIED_ACE_TYPE, Some(_)) => true,
                (ACCESS_ALLOWED_ACE_TYPE, Some(sid)) => sid == eigen,
                _ => false,
            }) && eigen_darf(l, eigen, LESEN_SCHREIBEN)
        })
}

/// DI12 points 13 and 15 under Windows (addendum of 25.11.2026): whether the access list of the folder `ordner` lets the own user
/// look into it (`FILE_TRAVERSE` and `FILE_LIST_DIRECTORY`, the counterpart of the search bit). A `lstat` alone does not tell:
/// in a folder without an entry for the own user a missing name answers `NotFound` (measured as an ordinary user), and a process
/// with `SeBackupPrivilege` enabled opens everything. So the folder is held open, its descriptor is read on the handle, and
/// `AccessCheck` checks the two rights against the token of the process (groups, deny entries and owner rights included,
/// backup privileges not). A link to the folder is followed, as the path of a `lstat` follows it.
///
/// # Errors
/// `NotFound` when the folder is missing, `NotADirectory` when it is no folder, `PermissionDenied` when its list does not grant
/// both rights, any other error of the open, of the descriptor or of the check.
pub(crate) fn ordner_durchsuchbar(ordner: &Path) -> io::Result<()> {
    const FILE_TRAVERSE: u32 = 0x0020;
    let griff = OpenOptions::new()
        .access_mode(READ_CONTROL | FILE_READ_ATTRIBUTES | SYNCHRONIZE)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(ordner)?;
    if attribut_tag(&griff)?.attribute & FILE_ATTRIBUTE_DIRECTORY == 0 {
        return Err(io::Error::from(io::ErrorKind::NotADirectory));
    }
    if zugriff_erlaubt(&griff, FILE_TRAVERSE | FILE_LIST_DIRECTORY)? {
        Ok(())
    } else {
        Err(io::Error::from(io::ErrorKind::PermissionDenied))
    }
}

/// Whether the descriptor of `griff` grants the token of this process every right of `gewuenscht` (`AccessCheck`).
fn zugriff_erlaubt(griff: &File, gewuenscht: u32) -> io::Result<bool> {
    let mut beschreibung: *mut c_void = std::ptr::null_mut();
    // SAFETY: valid handle with READ_CONTROL; only the descriptor is asked for (owner, group and list lie inside it); the out
    // pointer lives for the call, and the descriptor is freed below with LocalFree.
    let rc = unsafe {
        GetSecurityInfo(
            griff.as_raw_handle(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | GROUP_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &raw mut beschreibung,
        )
    };
    if rc != 0 {
        return Err(io::Error::from_raw_os_error(i32::try_from(rc).unwrap_or(0)));
    }
    let ergebnis = token_pruefen(beschreibung, gewuenscht);
    // SAFETY: `beschreibung` was allocated by `GetSecurityInfo` and is freed once; nothing points into it after this.
    unsafe { LocalFree(beschreibung) };
    ergebnis
}

/// `AccessCheck` of the descriptor `beschreibung` (from `GetSecurityInfo`, with owner, group and list) for an impersonation copy
/// of the token of this process.
fn token_pruefen(beschreibung: *mut c_void, gewuenscht: u32) -> io::Result<bool> {
    let mut token: *mut c_void = std::ptr::null_mut();
    // SAFETY: the pseudo handle of this process; `token` receives a new handle that is closed below.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_DUPLICATE, &raw mut token) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut kopie: *mut c_void = std::ptr::null_mut();
    // SAFETY: `token` is valid with TOKEN_DUPLICATE; `kopie` receives a new impersonation token that is closed below.
    let kopiert = unsafe { DuplicateToken(token, SECURITY_IMPERSONATION, &raw mut kopie) } != 0;
    let fehler = io::Error::last_os_error();
    // SAFETY: `token` came from `OpenProcessToken` and is closed once.
    unsafe { CloseHandle(token) };
    if !kopiert {
        return Err(fehler);
    }
    let abbildung = AbbildungAllgemein {
        lesen: 0x0012_0089,
        schreiben: 0x0012_0116,
        ausfuehren: 0x0012_00A0,
        alles: FILE_ALL_ACCESS,
    };
    // PRIVILEGE_SET: AccessCheck fills it only when a privilege grants a right; 64 bytes hold its head and several entries
    let mut rechte = [0_u32; 16];
    let mut laenge = u32::try_from(size_of_val(&rechte)).unwrap_or(0);
    let mut gewaehrt: u32 = 0;
    let mut erlaubt: i32 = 0;
    // SAFETY: `beschreibung` is the valid descriptor from `GetSecurityInfo` with owner, group and list; `kopie` is an
    // impersonation token with TOKEN_QUERY; the mapping, the buffer (DWORD aligned, its length passed) and the out values live
    // for the call.
    let geprueft = unsafe {
        AccessCheck(
            beschreibung,
            kopie,
            gewuenscht,
            &raw const abbildung,
            rechte.as_mut_ptr().cast(),
            &raw mut laenge,
            &raw mut gewaehrt,
            &raw mut erlaubt,
        )
    } != 0;
    let fehler = io::Error::last_os_error();
    // SAFETY: `kopie` came from `DuplicateToken` and is closed once.
    unsafe { CloseHandle(kopie) };
    if !geprueft {
        return Err(fehler);
    }
    Ok(erlaubt != 0 && gewaehrt & gewuenscht == gewuenscht)
}

/// The Unix mode the list of `pfad` stands for: `0700` (a folder of the own user that only it and `SYSTEM` reach), `0600` (a
/// file only the own user reaches) or `offen`. For the report of the fixed child `lauf` (test build).
#[cfg_attr(not(feature = "pruefbau"), allow(dead_code))]
pub(crate) fn modus_text(pfad: &Path) -> String {
    let ordner = std::fs::symlink_metadata(pfad).is_ok_and(|m| m.is_dir());
    match eigen_oeffnen(pfad, ordner, false) {
        Ok(_) if ordner => "0700".to_owned(),
        Ok(_) => "0600".to_owned(),
        Err(_) => "offen".to_owned(),
    }
}

/// Makes the folder `pfad` new (never an existing one) with the own user as owner and a protected list of the own user alone,
/// inherited by what is made inside (the counterpart of `mkdir` with 0700). A folder this call made and could not set is removed.
pub(crate) fn ordner_anlegen_eigen(pfad: &Path) -> io::Result<()> {
    std::fs::create_dir(pfad)?;
    let gesetzt = OpenOptions::new()
        .access_mode(READ_CONTROL | WRITE_DAC | WRITE_OWNER | FILE_READ_ATTRIBUTES)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(pfad)
        .ok()
        .filter(|g| attribut_tag(g).is_ok_and(|i| i.attribute & FILE_ATTRIBUTE_REPARSE_POINT == 0))
        .is_some_and(|g| liste_eigen_setzen(&g, true).is_ok());
    if gesetzt {
        Ok(())
    } else {
        let _ = std::fs::remove_dir(pfad);
        Err(io::Error::from(io::ErrorKind::PermissionDenied))
    }
}

/// Makes the file `pfad` new (`CREATE_NEW`, never an existing one) with the own user as owner and a protected list of the own user
/// alone (the counterpart of `O_CREAT | O_EXCL` with 0600), then writes `inhalt`. A file this call made and could not fill is removed.
pub(crate) fn datei_anlegen_eigen(pfad: &Path, inhalt: &[u8]) -> io::Result<()> {
    const FILE_GENERIC_WRITE: u32 = 0x0012_0116;
    let mut f = OpenOptions::new()
        .access_mode(FILE_GENERIC_WRITE | READ_CONTROL | WRITE_DAC | WRITE_OWNER)
        .share_mode(FILE_SHARE_READ)
        .write(true)
        .create_new(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(pfad)?;
    let fertig = liste_eigen_setzen(&f, false)
        .map_err(|()| io::Error::from(io::ErrorKind::PermissionDenied))
        .and_then(|()| f.write_all(inhalt));
    if let Err(e) = fertig {
        drop(f);
        let _ = std::fs::remove_file(pfad);
        return Err(e);
    }
    Ok(())
}

/// `STD_INPUT_HANDLE`, `STD_OUTPUT_HANDLE` and `STD_ERROR_HANDLE` (-10, -11 and -12 as `DWORD`).
const STD_EINGABE: u32 = 0xFFFF_FFF6;
const STD_AUSGABE: u32 = 0xFFFF_FFF5;
const STD_FEHLER: u32 = 0xFFFF_FFF4;

/// The fixed child programs of the tests (test build): the counterpart of `stty raw -echo`. The input of the console gives every
/// character at once, without echo and without the processing of Ctrl+C (`ENABLE_LINE_INPUT`, `ENABLE_ECHO_INPUT`,
/// `ENABLE_PROCESSED_INPUT` off, `ENABLE_VIRTUAL_TERMINAL_INPUT` on); the output takes escape sequences and does not add a carriage
/// return to a line feed (`ENABLE_VIRTUAL_TERMINAL_PROCESSING`, `DISABLE_NEWLINE_AUTO_RETURN`).
#[cfg(feature = "pruefbau")]
pub(crate) fn konsole_roh() {
    const ENABLE_PROCESSED_INPUT: u32 = 0x1;
    const ENABLE_LINE_INPUT: u32 = 0x2;
    const ENABLE_ECHO_INPUT: u32 = 0x4;
    const ENABLE_VIRTUAL_TERMINAL_INPUT: u32 = 0x200;
    const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x4;
    const DISABLE_NEWLINE_AUTO_RETURN: u32 = 0x8;
    for (nummer, weg, dazu) in [
        (
            STD_EINGABE,
            ENABLE_PROCESSED_INPUT | ENABLE_LINE_INPUT | ENABLE_ECHO_INPUT,
            ENABLE_VIRTUAL_TERMINAL_INPUT,
        ),
        (
            STD_AUSGABE,
            0,
            ENABLE_VIRTUAL_TERMINAL_PROCESSING | DISABLE_NEWLINE_AUTO_RETURN,
        ),
    ] {
        let mut modus: u32 = 0;
        // SAFETY: a standard handle of this process (or null, which the calls refuse); `modus` lives for the call.
        unsafe {
            let griff = GetStdHandle(nummer);
            if GetConsoleMode(griff, &raw mut modus) != 0 {
                SetConsoleMode(griff, (modus & !weg) | dazu);
            }
        }
    }
}

/// The fixed child programs of the tests (test build): the counterpart of `stty size`, the window of the console as rows and
/// columns.
#[cfg(feature = "pruefbau")]
pub(crate) fn konsole_groesse() -> Option<(u16, u16)> {
    let mut info = KonsolenInfo::default();
    // SAFETY: a standard handle of this process; `info` has the layout of `CONSOLE_SCREEN_BUFFER_INFO` and lives for the call.
    if unsafe { GetConsoleScreenBufferInfo(GetStdHandle(STD_AUSGABE), &raw mut info) } == 0 {
        return None;
    }
    let [links, oben, rechts, unten] = info.fenster;
    let zeilen = u16::try_from(i32::from(unten) - i32::from(oben) + 1).ok()?;
    let spalten = u16::try_from(i32::from(rechts) - i32::from(links) + 1).ok()?;
    Some((zeilen, spalten))
}

// ---- The local way (contract `dienst`, DI-L11 points 2, 4 and 10) ------------------------------------------------------
//
// `peerkanal` holds every Win32 call of the named pipe; here stand only the permission, the name of the account of the client and
// the answers that differ from Unix.

/// DI-L11 point 2 under Windows: exactly one permission, the own SID (`TokenUser` of the own token) outside an `AppContainer`.
pub(crate) fn lokal_erlaubnis() -> Result<peerkanal::Erlaubnis, StartFehler> {
    let sid = peerkanal::eigene_sid()
        .map_err(|f| StartFehler::neu(1, &format!("lokal: {}", f.code.als_str())))?;
    Ok(peerkanal::Erlaubnis::Windows {
        sid,
        appcontainer_sid: None,
    })
}

/// Windows has no Unix part of the settings: the pipe is `\\.\pipe\<kanal>`.
pub(crate) fn lokal_ort(_ordner: &Path) -> Option<peerkanal::UnixOrt> {
    None
}

/// DI-L11 point 5 under Windows: `peerkanal` refuses an `AppContainer` and restricting SIDs itself; the hook adds nothing here.
pub(crate) fn lokal_einschluss(
    _prozess: Option<&peerkanal::Prozessbindung>,
    _dienst: u32,
) -> Option<&'static str> {
    None
}

/// DI-L11 point 4 under Windows: the SID of `TokenUser` of the client as `peerkanal` measured it, and its name `DOMAIN\name` from
/// `LookupAccountSidW`. No SID, another system or no name: `None` (the hook refuses with `aufrufer:konto-unbekannt`).
pub(crate) fn lokal_konto(peer: &peerkanal::Peer) -> Option<crate::lokal::Wer> {
    if peer.system != peerkanal::System::Windows {
        return None;
    }
    let sid = peer.sid.as_deref()?;
    let name = konto_name(sid)?;
    Some(crate::lokal::Wer::windows(sid.to_owned(), name))
}

/// The most UTF-16 units of the name and of the domain; a longer name gives no answer (`ERROR_INSUFFICIENT_BUFFER`), the hook refuses.
const KONTO_LAENGE_MAX: u32 = 512;

/// `DOMAIN\name` of the SID in text form (`S-1-5-…`), `None` when the system knows no account with it.
fn konto_name(sid: &str) -> Option<String> {
    let text: Vec<u16> = sid.encode_utf16().chain(std::iter::once(0)).collect();
    let mut roh: *mut c_void = std::ptr::null_mut();
    // SAFETY: `text` ends in NUL and lives for the call; `roh` receives a SID allocated by the system, freed with `LocalFree` below.
    if unsafe { ConvertStringSidToSidW(text.as_ptr(), &raw mut roh) } == 0 || roh.is_null() {
        return None;
    }
    let mut name = vec![0_u16; KONTO_LAENGE_MAX as usize];
    let mut domaene = vec![0_u16; KONTO_LAENGE_MAX as usize];
    let (mut name_laenge, mut domaene_laenge, mut art) =
        (KONTO_LAENGE_MAX, KONTO_LAENGE_MAX, 0_i32);
    // SAFETY: `roh` is a valid SID; both buffers hold the number of units given in their lengths; the local system (null) is asked.
    let ok = unsafe {
        LookupAccountSidW(
            std::ptr::null(),
            roh,
            name.as_mut_ptr(),
            &raw mut name_laenge,
            domaene.as_mut_ptr(),
            &raw mut domaene_laenge,
            &raw mut art,
        )
    };
    // SAFETY: `roh` came from `ConvertStringSidToSidW` and is freed once.
    unsafe { LocalFree(roh) };
    if ok == 0 {
        return None;
    }
    // on success the lengths are the units without the NUL
    let name = String::from_utf16(name.get(..name_laenge as usize)?).ok()?;
    let domaene = String::from_utf16(domaene.get(..domaene_laenge as usize)?).ok()?;
    if name.is_empty() {
        return None;
    }
    Some(if domaene.is_empty() {
        name
    } else {
        format!("{domaene}\\{name}")
    })
}

/// `SidTypeUser` of `SID_NAME_USE`: the only kind of account that names a person.
const SID_TYPE_USER: i32 = 1;

/// DI-L11 point 4 under Windows, the admins of the Firmenvorgabe (decision of the orchestrator, 16.12.2026): the identifier of the
/// person of the account `konto`, `sid-<SID in lower case>`. The name goes to `LookupAccountNameW` on this machine; only an account
/// of the kind `SidTypeUser` counts, its SID has the form of `peerkanal::Sid` (an Entra ID account `S-1-12-1-…` too). A name the
/// system does not know, a group, an alias, a well-known SID or a service gives `None`: no pseudonym and no admin (fail closed).
/// Only two forms reach the system: a name of the form of the Firmenvorgabe (`regelebenen::vorgabe::ist_konto`) and the name of the
/// own account exactly as [`eigenes_konto`] gives it (`DOMAIN\name`); any other text gives `None` without a question.
pub(crate) fn konto_kennung(konto: &str) -> Option<String> {
    if !regelebenen::vorgabe::ist_konto(konto) && eigenes_konto().as_deref() != Some(konto) {
        return None;
    }
    let (sid, art) = konto_nachschlagen(konto).ok()?;
    let text = sid_text(sid.as_ptr().cast()).ok()?;
    kennung_aus_nachschlag(&text, art)
}

/// The identifier of the SID `sid` (text form of `ConvertSidToStringSidW`) of the kind `art`: only a `SidTypeUser` in the form of
/// `peerkanal::Sid`, else `None`.
fn kennung_aus_nachschlag(sid: &str, art: i32) -> Option<String> {
    if art != SID_TYPE_USER {
        return None;
    }
    let sid = peerkanal::Sid::neu(sid).ok()?;
    Some(crate::stelle::sid_kennung(sid.als_str()))
}

/// The account of the running process under Windows (point 5 of the Nachtrag 03.12.2026; decision of the orchestrator, 16.12.2026):
/// `DOMAIN\name` of the SID of `TokenUser` of the own token (`peerkanal::eigene_sid`), from `LookupAccountSidW`. Never a file, a
/// key of the start file or an environment variable. A token without a SID of the form of `peerkanal::Sid` or a SID without a
/// name gives `None`.
pub(crate) fn eigenes_konto() -> Option<String> {
    let sid = peerkanal::eigene_sid().ok()?;
    konto_name(sid.als_str())
}

/// DI-L11 point 4 under Windows: the admins of the Firmenvorgabe and the own account (`windows/konto_tests.rs`).
#[cfg(test)]
mod konto_tests;

/// DI-L11 points 2 to 4 under Windows: `lokal_konto`, `lokal_erlaubnis` and the list of a real pipe (`windows/lokal_tests.rs`).
#[cfg(test)]
mod lokal_tests;

/// DI2 point 1 under Windows: the socket folder made by the service (`windows/socket_ordner_tests.rs`).
#[cfg(test)]
mod socket_ordner_tests;

// ---- The starter (section 21a point 5, Nachtrag 29.11.2026) -----------------------------------------------------------
//
// `portable-pty` starts every child in its pseudo console not suspended and with no job, so a process the child started before the
// service put it into the job of the session was outside the job. Now `portable-pty` starts `wb-dienst` itself as the starter, in the
// fixed form `<wb-dienst> --starter <pid of the service> [--einschluss <appcontainer> <ordner> <sitzung> <ports>] -- <program> <args>`.
// The service puts the starter into the clean-up job of the session as before. The starter waits until it is in that job, makes the
// program suspended (in the AppContainer when the start file names an enclosure), lets it run, waits for its end and ends with its
// exit code. Every process of the program is in the clean-up job from its first moment, because it inherits the job of the starter.

/// Windows has the enclosure of the child of `kind` (`kind.einschluss`, section 21a point 5).
pub(crate) const EINSCHLUSS: bool = true;

/// The first argument of the starter.
const STARTER: &str = "--starter";
/// The argument in front of the four fields of the enclosure.
const STARTER_EINSCHLUSS: &str = "--einschluss";
/// The argument in front of the program.
const STARTER_ENDE: &str = "--";
/// The word at the place of the pid of the service in the form `geerbt` (section 21a point 5, Nachtrag 30.11.2026): the starter
/// called by "Lauf starten", which knows no pid of the service.
const STARTER_GEERBT: &str = "geerbt";
/// The rights the starter in the enclosure gives the platform service on itself: `SYNCHRONIZE` (its end ends the run) and
/// `PROCESS_QUERY_LIMITED_INFORMATION` (the check of `lauf_start`). Decision of the orchestrator, 30.11.2026.
const RECHTE_FUER_PLATTFORM: u32 = 0x0010_1000;
/// The rights of the platform service on the agent once it runs: `PROCESS_SET_QUOTA | PROCESS_TERMINATE` (`0x101`, the assignment to
/// the security job) and `PROCESS_QUERY_LIMITED_INFORMATION` (`0x1000`, the check). Decision of the orchestrator, 30.11.2026.
const AGENT_RECHTE_PLATTFORM: u32 = 0x1101;
/// The rights of the platform service on the suspended agent until `{"ok":true}`: [`AGENT_RECHTE_PLATTFORM`] and `PROCESS_VM_READ`
/// (`0x10`), for the one field `PEB.Ldr` of stage 12 (decision of the orchestrator, 01.12.2026). The starter takes `PROCESS_VM_READ`
/// back before the agent runs ([`lesen_entziehen`]). The flags have no bit in common, so the sum is their union.
const AGENT_RECHTE_PRUEFUNG: u32 = AGENT_RECHTE_PLATTFORM + 0x10;
/// The security descriptor of the suspended agent (step 8a; Nachtrag 01.12.2026, review findings W1 and H12): the own user (`eigen`)
/// and `SYSTEM` all, the platform service (`plattform`) only `rechte` ([`AGENT_RECHTE_PRUEFUNG`] until `{"ok":true}`, then
/// [`AGENT_RECHTE_PLATTFORM`]), and no entry for the app container. Two runs
/// of one project share the SID of the app container; with an entry for it the agent of the second run would open the agent of the
/// first with all rights. The own user keeps `GA`: it owns the object, so `READ_CONTROL` and `WRITE_DAC` are its rights anyway, and a
/// process of the person outside the container stands on the level of the person (decision of the orchestrator, 30.11.2026).
fn agent_sddl(eigen: &str, plattform: &str, rechte: u32) -> String {
    format!("D:P(A;;GA;;;{eigen})(A;;GA;;;SY)(A;;0x{rechte:x};;;{plattform})")
}

/// The exit code of a call of the starter out of its form (the code of the cover under Unix for its usage).
const STARTER_AUFRUF: i32 = 64;
/// The fixed exit code when the starter does not see itself in the clean-up job within [`JOB_FRIST`]: the program never runs.
pub(crate) const STARTER_OHNE_JOB: u32 = 124;
/// The fixed exit code of a run in the enclosure that the enclosure ended (section 21a point 9).
pub(crate) const CODE_EINSCHLUSS: u32 = 125;
/// The exit code when the program cannot be made (the code of the cover under Unix when `exec` fails).
const STARTER_NICHT_STARTBAR: u32 = 127;
/// The exit code when the enclosure is not there (contract 1, `lauf.einschluss_fehlt`; contract `windows-einschluss`, steps 8a and 8b).
pub(crate) const EINSCHLUSS_FEHLT: u32 = 69;
/// The fixed exit code when the starter cannot take `PROCESS_VM_READ` of the platform service back after `{"ok":true}` (decision of
/// the orchestrator, 01.12.2026): the agent never runs, the run is closed with `lauf_ende` (fail closed). Beside 124 and 125, outside
/// the codes of "Lauf starten" (64 to 78), not 126 or 127.
const STARTER_ENTZUG: u32 = 123;
/// The one line of that end.
const ENTZUG_ZEILE: &[u8] = b"wb-dienst: Starter: Leserecht des Dienstes nicht entzogen\n";
/// The one line of that end (contract `windows-einschluss`, "Ablauf in Lauf starten unter Windows"); [`einschluss_zeile`] puts the
/// cause before its LF.
const EINSCHLUSS_ZEILE: &[u8] = b"lauf.einschluss_fehlt: Einschluss nicht verfuegbar\n";

/// The step of the starter at which a run in the enclosure ended with [`EINSCHLUSS_FEHLT`] (decision of the orchestrator,
/// 11.12.2026, "Ursache bei 69"): each way that ends in [`EINSCHLUSS_ZEILE`] has its own. The steps 8a and 8b of the contract
/// `windows-einschluss`; `lauf` names its steps 5 to 8 without a letter after the number, so the identifiers never meet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Schritt8 {
    /// `WB_GATE_KANAL` names no pipe of the starter (Nachtrag "Kanal der Marke", `rust/spec/start/marke-kanal.md`, section 5 point
    /// 2; [`markenkanal::pruefen`]). Only with the variable; without it this way never ends the starter.
    Kanal,
    /// The SID of the account of the platform service ([`plattform_sid`]).
    Plattform,
    /// The entry of the platform service on the starter itself ([`selbst_freigeben`]).
    Selbst,
    /// The capability of the run and the SID of the app container ([`lauf_teile`]).
    Lauf,
    /// The suspended agent in the app container ([`Angehalten::erzeugen`]).
    Erzeugen,
    /// The entry `TOKEN_QUERY` of the platform service on the token of the agent ([`token_freigeben`]).
    Token,
    /// The default access list of the token of the agent ([`vorgabe_freigeben`]).
    Vorgabe,
    /// The narrowed entry of the app container on the token of the agent ([`token_verengen`]).
    Verengen,
    /// The exchange of `lauf_start` over the control pipe failed: no pipe (the platform service does not run), busy past the
    /// deadline, the line not written, no line in time or the connection closed ([`steuer_zeile`]).
    Steuer,
    /// The owner of the control pipe is foreign or cannot be read: a sign of a pipe taken by another process, never shown as a
    /// platform service that does not run (decision of the project, 11.12.2026).
    SteuerBesitzer,
    /// The platform service answered `lauf_start` with a refusal or with a line out of form.
    LaufStart,
}

impl Schritt8 {
    /// Every step, in the order of the starter.
    #[cfg_attr(not(test), allow(dead_code))]
    const ALLE: [Schritt8; 11] = [
        Schritt8::Kanal,
        Schritt8::Plattform,
        Schritt8::Selbst,
        Schritt8::Lauf,
        Schritt8::Erzeugen,
        Schritt8::Token,
        Schritt8::Vorgabe,
        Schritt8::Verengen,
        Schritt8::Steuer,
        Schritt8::SteuerBesitzer,
        Schritt8::LaufStart,
    ];

    /// The fixed identifier of the line: the step, a dot and the part, only `[a-z0-9._]`.
    const fn kennung(self) -> &'static str {
        match self {
            Schritt8::Kanal => "8a.kanal",
            Schritt8::Plattform => "8a.plattform",
            Schritt8::Selbst => "8a.selbst",
            Schritt8::Lauf => "8a.lauf",
            Schritt8::Erzeugen => "8a.erzeugen",
            Schritt8::Token => "8a.token",
            Schritt8::Vorgabe => "8a.vorgabe",
            Schritt8::Verengen => "8a.verengen",
            Schritt8::Steuer => "8b.steuer",
            Schritt8::SteuerBesitzer => "8b.steuer_besitzer",
            Schritt8::LaufStart => "8b.lauf_start",
        }
    }
}

/// The number of the system in `e` (Win32 or Winsock), or `None` when it has none: an error of the starter itself, or a value that
/// is no number of the system (0, a negative fallback). Never made up.
fn os_nummer(e: &io::Error) -> Option<u32> {
    e.raw_os_error()
        .and_then(|n| u32::try_from(n).ok())
        .filter(|n| *n != 0)
}

/// [`EINSCHLUSS_ZEILE`] with its cause before the LF: ` (schritt=<kennung>)` or ` (schritt=<kennung>, os=<nummer>)`, as `lauf`
/// writes it (contract 1, "Ursache bei 69"). Only the fixed identifier and a decimal number: never a path, a name, a key, a SID or
/// the content of a file. ASCII, at most 200 bytes.
fn einschluss_zeile(schritt: Schritt8, os: Option<u32>) -> Vec<u8> {
    let mut zeile = EINSCHLUSS_ZEILE[..EINSCHLUSS_ZEILE.len() - 1].to_vec();
    let ursache = match os {
        Some(n) => format!(" (schritt={}, os={n})\n", schritt.kennung()),
        None => format!(" (schritt={})\n", schritt.kennung()),
    };
    zeile.extend_from_slice(ursache.as_bytes());
    zeile
}

/// How an exchange of [`steuer_zeile`] failed, each with the number of the system when it gives one ([`os_nummer`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SteuerFehler {
    /// No pipe, busy past the deadline, the line not written, no line in time or the connection closed.
    Austausch(Option<u32>),
    /// The owner of the pipe is not `besitzer`, or it cannot be read.
    Besitzer(Option<u32>),
}

/// The cause of the answer of `lauf_start` ([`steuer_zeile`]); `None` only for `{"ok":true}`, after which the agent may run.
fn start_ursache(antwort: &Result<Vec<u8>, SteuerFehler>) -> Option<(Schritt8, Option<u32>)> {
    match antwort {
        Err(SteuerFehler::Austausch(os)) => Some((Schritt8::Steuer, *os)),
        Err(SteuerFehler::Besitzer(os)) => Some((Schritt8::SteuerBesitzer, *os)),
        Ok(zeile) => (serde_json::from_slice::<serde_json::Value>(zeile).ok()
            != Some(serde_json::json!({"ok": true})))
        .then_some((Schritt8::LaufStart, None)),
    }
}

/// The reason of a session whose run the enclosure ended (section 21a point 9).
pub(crate) const GRUND_EINSCHLUSS: &str = "beendet_einschluss";
/// How long the starter waits for its job.
const JOB_FRIST: Duration = Duration::from_secs(10);
/// The control pipe of the platform service (contract `windows-einschluss`, `steuer`).
const STEUER_PIPE: &str = r"\\.\pipe\wb-plattform";
/// The deadline of one answer of the control pipe (its reading deadline per line).
const STEUER_FRIST: Duration = Duration::from_secs(3);
/// The longest answer line of the control pipe without its LF.
const STEUER_ZEILE_MAX: usize = 4096;
/// The account of the platform service: the owner of its pipe, and the only other account with rights on the suspended agent.
const PLATTFORM_KONTO: &str = r"NT SERVICE\wb-plattform";
/// `ERROR_PIPE_BUSY`: every instance of the pipe is taken; the starter tries again within the deadline.
const ERROR_PIPE_BUSY: i32 = 231;
/// `ERROR_MORE_DATA` of `QueryInformationJobObject` for a list that does not fit.
const ERROR_MORE_DATA: i32 = 234;
/// `SECURITY_IDENTIFICATION` of `CreateFile` on a pipe: the server may identify the starter, never act as it.
const SECURITY_IDENTIFICATION: u32 = 0x0001_0000;
/// `JobObjectBasicProcessIdList` of `QueryInformationJobObject`.
const JOB_OBJECT_BASIC_PROCESS_ID_LIST: i32 = 3;
/// `CREATE_SUSPENDED` of `CreateProcessW`.
const CREATE_SUSPENDED: u32 = 0x4;
/// `EXTENDED_STARTUPINFO_PRESENT` of `CreateProcessW`.
const EXTENDED_STARTUPINFO_PRESENT: u32 = 0x0008_0000;
/// `PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES`.
const ATTRIBUT_SICHERHEIT: usize = 0x0002_0009;
/// `PROC_THREAD_ATTRIBUTE_HANDLE_LIST`: the only handles a child made with `bInheritHandles` 1 inherits.
const ATTRIBUT_GRIFFE: usize = 0x0002_0002;
/// `FILE_TYPE_PIPE` of `GetFileType`.
const FILE_TYPE_PIPE: u32 = 3;
/// `HANDLE_FLAG_INHERIT` of `GetHandleInformation`.
const HANDLE_FLAG_INHERIT: u32 = 0x1;
/// `INFINITE` of `WaitForSingleObject`.
const UNENDLICH: u32 = 0xFFFF_FFFF;
/// How long the starter waits for the end of a program it ended (in ms); past it, the clean-up job ends the program after the
/// starter (section 21a point 5).
const BEENDEN_FRIST_MS: u32 = 5000;
/// The line of a program that cannot be made or set running (exit code [`STARTER_NICHT_STARTBAR`]).
const NICHT_STARTBAR_ZEILE: &[u8] = b"wb-dienst: Starter: Programm nicht startbar\n";
/// `SDDL_REVISION_1`.
const SDDL_REVISION: u32 = 1;

/// `PROCESS_INFORMATION`.
#[repr(C)]
pub(crate) struct ProzessInfo {
    prozess: *mut c_void,
    faden: *mut c_void,
    pid: u32,
    faden_id: u32,
}

/// `STARTUPINFOW` (104 bytes on 64 bit).
#[repr(C)]
struct StartInfo {
    cb: u32,
    reserviert: *mut u16,
    desktop: *mut u16,
    titel: *mut u16,
    x: u32,
    y: u32,
    breite: u32,
    hoehe: u32,
    spalten: u32,
    zeilen: u32,
    farbe: u32,
    flags: u32,
    fenster: u16,
    reserviert2_laenge: u16,
    reserviert2: *mut u8,
    eingabe: *mut c_void,
    ausgabe: *mut c_void,
    fehler: *mut c_void,
}

/// `STARTUPINFOEXW`.
#[repr(C)]
struct StartInfoEx {
    start: StartInfo,
    liste: *mut c_void,
}

/// `SECURITY_CAPABILITIES` without capabilities (contract `windows-einschluss`, step 8a).
#[repr(C)]
struct Faehigkeiten {
    appcontainer: *mut c_void,
    liste: *mut c_void,
    anzahl: u32,
    reserviert: u32,
}

/// `SECURITY_ATTRIBUTES`.
#[repr(C)]
struct SicherheitsAttribute {
    laenge: u32,
    beschreibung: *mut c_void,
    erben: i32,
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn ConvertSidToStringSidW(sid: *const c_void, text: *mut *mut u16) -> i32;
    fn ConvertStringSecurityDescriptorToSecurityDescriptorW(
        text: *const u16,
        revision: u32,
        beschreibung: *mut *mut c_void,
        laenge: *mut u32,
    ) -> i32;
    fn LookupAccountNameW(
        system: *const u16,
        name: *const u16,
        sid: *mut c_void,
        sid_laenge: *mut u32,
        domaene: *mut u16,
        domaene_laenge: *mut u32,
        art: *mut i32,
    ) -> i32;
    fn FreeSid(sid: *mut c_void) -> *mut c_void;
}

#[link(name = "userenv")]
unsafe extern "system" {
    fn DeriveAppContainerSidFromAppContainerName(name: *const u16, sid: *mut *mut c_void) -> i32;
}

/// `text` as UTF-16 with a closing NUL.
fn breit(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Windows (section 21a point 5): the argv of the carrier is the starter in its fixed form, with the fields of the enclosure when the
/// start file names one (`kind.einschluss`), and the program of the start file with its arguments as they are.
pub(crate) fn kind_argv(start: &KindStart, huelle: &str) -> Vec<String> {
    let mut argv = vec![
        huelle.to_owned(),
        STARTER.to_owned(),
        std::process::id().to_string(),
    ];
    if let Some((sitzung, e)) = &start.einschluss {
        let ports: Vec<String> = e.ports.iter().map(u16::to_string).collect();
        argv.extend([
            STARTER_EINSCHLUSS.to_owned(),
            e.appcontainer.clone(),
            e.ordner.clone(),
            sitzung.clone(),
            ports.join(","),
        ]);
    }
    argv.push(STARTER_ENDE.to_owned());
    argv.extend(start.argv.iter().cloned());
    argv
}

/// Section 18 point 2 under Windows: a path of the argv of `lauf` (`meldung.sock`, `start.json`) is absolute, with the drive of the
/// working folder. The service makes these paths from the start file, in the form `/...` (section 21 point 10), and Windows reads such
/// a path on the drive of the working folder; `std::path::absolute` gives that same reading (`GetFullPathNameW`), so
/// `/t/k/o\\s-1\\start.json` becomes `C:\\t\\k\\o\\s-1\\start.json`. `lauf` takes only an absolute path, and a path without a drive is not
/// one under Windows. A path the system cannot read stays as it is, and `lauf` refuses it (exit code 64, fail closed).
pub(crate) fn lauf_pfad(pfad: &Path) -> String {
    std::path::absolute(pfad)
        .unwrap_or_else(|_| pfad.to_path_buf())
        .to_string_lossy()
        .into_owned()
}

/// Section 18 point 2 under Windows: the argv of `lauf` names both paths with the drive of the working folder. Before, it named them in
/// the form of the start file (`/t/k/...\s-1\meldung.sock`), which is not absolute under Windows, and `lauf` ended with exit code 64
/// (`lauf.aufruf`) before it read anything.
#[cfg(test)]
mod lauf_pfad_tests {
    use crate::sitzung::KindStart;
    use std::path::Path;

    #[test]
    fn lauf_bekommt_beide_pfade_mit_dem_laufwerk_des_arbeitsordners() {
        let laufwerk: String = std::env::current_dir()
            .expect("working folder")
            .to_string_lossy()
            .chars()
            .take(2)
            .collect();
        assert!(
            laufwerk.ends_with(':'),
            "a working folder with a drive: {laufwerk}"
        );
        let start = crate::startdatei::pruefen(&serde_json::json!({
            "socket": {"ordner": "/t/k/kw9368-2fea6544/o"},
            "betrachter": {"person": "a", "raum": "r", "ansicht": "fenster"},
            "lauf": {"programm": "/p/lauf", "env": {"A": "1"}, "groesse": [30, 9], "einstellungen": "/e.json"},
            "anfang": {"personen": {"a": {}}}
        }))
        .expect("start file");
        let ordner = Path::new("/t/k/kw9368-2fea6544/o").join("s-1");
        let k = KindStart::von_lauf(
            &start,
            &ordner.join("start.json"),
            &ordner.join("meldung.sock"),
            false,
            None,
        )
        .expect("lauf");
        let meldung = format!("{laufwerk}\\t\\k\\kw9368-2fea6544\\o\\s-1\\meldung.sock");
        let datei = format!("{laufwerk}\\t\\k\\kw9368-2fea6544\\o\\s-1\\start.json");
        assert_eq!(
            k.argv,
            ["/p/lauf", "--meldung", meldung.as_str(), datei.as_str()]
        );
        assert!(k.argv[2..].iter().all(|p| Path::new(p).is_absolute()));
        // a path with the drive already stays as it is
        assert_eq!(super::lauf_pfad(Path::new(&datei)), datei);
    }
}

/// The fields of `lauf_start` that the starter gets from the service.
#[derive(Debug, PartialEq, Eq)]
struct StarterLauf {
    appcontainer: String,
    ordner: String,
    sitzung: String,
    ports: Vec<u16>,
}

/// A call of the starter in its fixed form.
#[derive(Debug, PartialEq, Eq)]
struct Aufruf {
    /// The pid of the service; it is never in the clean-up job. `None` in the form `geerbt`.
    dienst: Option<u32>,
    einschluss: Option<StarterLauf>,
    /// The program and its arguments.
    argv: Vec<String>,
}

/// The arguments after `--starter`, or `None` out of the form.
fn aufruf_lesen(woerter: &[String]) -> Option<Aufruf> {
    let (dienst, rest) = woerter.split_first()?;
    if dienst == STARTER_GEERBT {
        return geerbt_lesen(rest);
    }
    let dienst = Some(dienst.parse::<u32>().ok().filter(|p| *p != 0)?);
    let (einschluss, rest) = match rest {
        [e, appcontainer, ordner, sitzung, ports, rest @ ..] if e == STARTER_EINSCHLUSS => {
            let ports: Vec<u16> = ports
                .split(',')
                .map(|p| p.parse::<u16>().ok().filter(|n| *n != 0))
                .collect::<Option<_>>()?;
            let lauf = StarterLauf {
                appcontainer: appcontainer.clone(),
                ordner: ordner.clone(),
                sitzung: sitzung.clone(),
                ports,
            };
            (Some(lauf), rest)
        }
        _ => (None, rest),
    };
    let (trenner, argv) = rest.split_first()?;
    (trenner == STARTER_ENDE && !argv.is_empty()).then(|| Aufruf {
        dienst,
        einschluss,
        argv: argv.to_vec(),
    })
}

/// The form `geerbt` after its word (section 21a point 5, Nachtrag 30.11.2026, point 2): `--einschluss` is required, and the starter
/// checks its fields itself, since they come from "Lauf starten" and not from the start file the service checked.
fn geerbt_lesen(woerter: &[String]) -> Option<Aufruf> {
    let [e, appcontainer, ordner, sitzung, ports, trenner, argv @ ..] = woerter else {
        return None;
    };
    let klein_hex = |s: &str, n: usize| {
        s.len() == n
            && s.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    };
    let ports: Vec<u16> = ports
        .split(',')
        .map(|p| {
            p.parse::<u16>()
                .ok()
                .filter(|n| *n != 0 && !p.starts_with('0') && !p.starts_with('+'))
        })
        .collect::<Option<_>>()?;
    let verschieden = ports
        .iter()
        .enumerate()
        .all(|(i, p)| !ports[..i].contains(p));
    let ok = e == STARTER_EINSCHLUSS
        && appcontainer
            .strip_prefix("wb.")
            .is_some_and(|h| klein_hex(h, 32))
        && klein_hex(ordner, 64)
        && kennung_ok(sitzung)
        && (1..=4).contains(&ports.len())
        && verschieden
        && trenner == STARTER_ENDE
        && !argv.is_empty();
    ok.then(|| Aufruf {
        dienst: None,
        einschluss: Some(StarterLauf {
            appcontainer: appcontainer.clone(),
            ordner: ordner.clone(),
            sitzung: sitzung.clone(),
            ports,
        }),
        argv: argv.to_vec(),
    })
}

/// A session name of the form `^[a-z0-9][a-z0-9._-]{0,63}$`.
fn kennung_ok(s: &str) -> bool {
    let b = s.as_bytes();
    let anfang = |c: u8| c.is_ascii_digit() || c.is_ascii_lowercase();
    (1..=64).contains(&b.len())
        && anfang(b[0])
        && b[1..].iter().all(|c| anfang(*c) || b"._-".contains(c))
}

/// The switches of the test build for the counter checks of section 21a points 5 and 9 (environment `WB_PRUEF_STARTER`, a list
/// with `,`), and the name of the control pipe of the dummy platform service (`WB_PRUEF_STEUER_PIPE`). The delivered build has none.
// the switches of the test build are independent of each other
#[allow(clippy::struct_excessive_bools)]
#[derive(Default)]
struct Schalter {
    /// The end of the agent is not checked with `lauf_zustand` (counter check of point 9).
    ohne_pruefung: bool,
    /// The agent runs before `{"ok":true}` (counter check of step 5 of point 3).
    fortsetzen_vor_ok: bool,
    /// The starter does not wait for its job (counter check of point 5).
    ohne_jobwarten: bool,
    /// The agent gets the security descriptor of its token instead of the one of step 8a (a diagnosis of the app container).
    ohne_beschreibung: bool,
    /// The token of the agent gets no entry `TOKEN_QUERY` for the platform service (counter check `ohne_token_ace`).
    ohne_token_ace: bool,
    /// The agent runs at once and suspends itself (counter check `selbst_anhalten`: a process that ran must be refused).
    selbst_anhalten: bool,
    /// The default access list of the token of the agent stays without the entry for the platform service (counter check
    /// `ohne_vorgabe_dacl`: `peer` must refuse a child of the agent).
    ohne_vorgabe_dacl: bool,
    /// The entry of the app container in the access list of the token of the agent stays as Windows sets it (counter check
    /// `ohne_token_eng` of finding H2: the agent can then change its own token).
    ohne_token_eng: bool,
    /// `ResumeThread` gets no thread and fails (the failed resume of the review, H1).
    fortsetzen_scheitert: bool,
    /// The token of the agent gets no capability of its run, while its default access list names it (counter check of the way
    /// "Capability je Lauf": the agent cannot manage its own children).
    ohne_lauf_faehigkeit: bool,
    /// The default access list as before the capability of the run: `GA` for the app container stays, no entry for the capability of
    /// the run; the token keeps that capability, so the platform service accepts the agent (counter check of point 9.2).
    alte_vorgabe: bool,
    /// `TerminateProcess` gets no process and fails (the failed end of the review, H1).
    beenden_scheitert: bool,
    /// Taking `PROCESS_VM_READ` of the platform service back fails (decision of the orchestrator, 01.12.2026, point 3 b).
    entzug_scheitert: bool,
    /// With a channel of the marker the agent is made with `bInheritHandles` 1 but without `PROC_THREAD_ATTRIBUTE_HANDLE_LIST`, so it
    /// inherits every inheritable handle of the starter (counter check of case W1, `rust/spec/start/marke-kanal.md`, section 7).
    ohne_griffliste: bool,
    /// Another control pipe, owned by the own user (the dummy of the tests).
    pipe: Option<String>,
}

impl Schalter {
    #[cfg(feature = "pruefbau")]
    fn lesen() -> Self {
        let liste = std::env::var("WB_PRUEF_STARTER").unwrap_or_default();
        let an = |name: &str| liste.split(',').any(|x| x == name);
        Self {
            ohne_pruefung: an("ohne_pruefung"),
            fortsetzen_vor_ok: an("fortsetzen_vor_ok"),
            ohne_jobwarten: an("ohne_jobwarten"),
            ohne_beschreibung: an("ohne_beschreibung"),
            ohne_token_ace: an("ohne_token_ace"),
            selbst_anhalten: an("selbst_anhalten"),
            ohne_vorgabe_dacl: an("ohne_vorgabe_dacl"),
            ohne_token_eng: an("ohne_token_eng"),
            fortsetzen_scheitert: an("fortsetzen_scheitert"),
            ohne_lauf_faehigkeit: an("ohne_lauf_faehigkeit"),
            alte_vorgabe: an("alte_vorgabe"),
            beenden_scheitert: an("beenden_scheitert"),
            entzug_scheitert: an("entzug_scheitert"),
            ohne_griffliste: markenkanal::ohne_griffliste(),
            pipe: std::env::var("WB_PRUEF_STEUER_PIPE").ok(),
        }
    }

    #[cfg(not(feature = "pruefbau"))]
    fn lesen() -> Self {
        // the delivered build knows no switch; the counter check of W1 goes through the same function as in the test build, which
        // there reads nothing and says `false` (case `markenkanal::tests::ohne_pruefbau_kein_schalter`)
        Self {
            ohne_griffliste: markenkanal::ohne_griffliste(),
            ..Self::default()
        }
    }
}

/// Section 21a point 5: `wb-dienst --starter ..` (see above). `None` for any other call; `Some(64)` with one line on stderr for a call of
/// the starter out of its form. Otherwise the process ends here with the exit code of the program, or with a fixed code when a step
/// fails before the program runs (fail closed): 124 without the job, 127 when the program cannot be made, 69 without the enclosure,
/// 125 when the enclosure ended the run.
pub(crate) fn starter(args: &[std::ffi::OsString]) -> Option<i32> {
    if args.first().is_none_or(|a| a != STARTER) {
        return None;
    }
    let texte: Option<Vec<String>> = args[1..]
        .iter()
        .map(|a| a.to_str().map(str::to_owned))
        .collect();
    let Some(aufruf) = texte.as_deref().and_then(aufruf_lesen) else {
        let _ = io::stderr().write_all(b"wb-dienst: Starter: Aufruf\n");
        return Some(STARTER_AUFRUF);
    };
    // a console event (Ctrl+C typed into a program with processed input) reaches every process of the console: the starter catches
    // it and goes on, the program decides for itself
    let _signale = signale_anmelden();
    let code = starten_im_job(&aufruf, &Schalter::lesen());
    // the starter ends at once with its code: `GetExitCodeProcess` gives the code already while `ExitProcess` runs, the carrier then
    // closes the pseudo console, and its close event ended a starter that was still in `ExitProcess` with `0xC000013A` instead of its
    // code (measured 29.11.2026, 2 of about 100 runs in the enclosure)
    // SAFETY: the pseudo handle of this process; nothing runs after the call.
    unsafe { TerminateProcess(GetCurrentProcess(), code) };
    std::process::exit(i32::from_ne_bytes(code.to_ne_bytes()));
}

/// The steps of the starter after the call; returns its exit code.
fn starten_im_job(aufruf: &Aufruf, schalter: &Schalter) -> u32 {
    // the form with pid waits up to its deadline; the form `geerbt` checks once and at once (Nachtrag 30.11.2026, point 4)
    let im_job = || match aufruf.dienst {
        Some(dienst) => im_aufraeum_job_warten(dienst),
        None => im_aufraeum_job(None),
    };
    if !schalter.ohne_jobwarten && !im_job() {
        let _ = io::stderr().write_all(b"wb-dienst: Starter: kein Job\n");
        return STARTER_OHNE_JOB;
    }
    let Some(lauf) = &aufruf.einschluss else {
        let Ok(programm) = Angehalten::erzeugen(&aufruf.argv, None) else {
            let _ = io::stderr().write_all(NICHT_STARTBAR_ZEILE);
            return STARTER_NICHT_STARTBAR;
        };
        if !programm.fortsetzen(schalter) {
            // the program never ran: it ends, and the starter with the code of a program that cannot be made
            programm.beenden(STARTER_NICHT_STARTBAR, schalter);
            let _ = io::stderr().write_all(NICHT_STARTBAR_ZEILE);
            return STARTER_NICHT_STARTBAR;
        }
        return programm.warten();
    };
    einschluss_lauf(lauf, &aufruf.argv, schalter)
}

/// Steps 4 to 6 of section 21a point 3 and the check of point 9 for a run in the enclosure.
fn einschluss_lauf(lauf: &StarterLauf, argv: &[String], schalter: &Schalter) -> u32 {
    // the one line with its cause (decision of the orchestrator, 11.12.2026); the record of the test build stays with `diagnose`
    let fehlt = |schritt: Schritt8, os: Option<u32>| {
        let _ = io::stderr().write_all(&einschluss_zeile(schritt, os));
        EINSCHLUSS_FEHLT
    };
    // the channel of the marker (Nachtrag "Kanal der Marke", section 5 point 2): checked before the steps of the enclosure, so a
    // wrong channel ends the starter before the agent comes to be
    let Some(kanal) = kanal_lesen() else {
        return fehlt(Schritt8::Kanal, None);
    };
    let pipe = schalter.pipe.as_deref().unwrap_or(STEUER_PIPE);
    let plattform = match plattform_sid(schalter) {
        Ok(p) => p,
        Err(e) => {
            diagnose("plattform_sid", &e);
            return fehlt(Schritt8::Plattform, os_nummer(&e));
        }
    };
    // the platform service sees the end of the starter and checks it (decision of the orchestrator, 30.11.2026)
    if let Err(e) = selbst_freigeben(&plattform) {
        diagnose("selbst_freigeben", &e);
        return fehlt(Schritt8::Selbst, os_nummer(&e));
    }
    // way "Capability je Lauf" (decision of the orchestrator, 01.12.2026): the agent carries the capability of its run, and its
    // default access list gives `GA` to it instead of the app container
    let teile = match lauf_teile(lauf) {
        Ok(t) => t,
        Err(e) => {
            diagnose("lauf_teile", &e);
            return fehlt(Schritt8::Lauf, os_nummer(&e));
        }
    };
    let agent = match erzeugen_mit_kanal(
        argv,
        (
            &lauf.appcontainer,
            &plattform,
            !schalter.ohne_beschreibung,
            (!schalter.ohne_lauf_faehigkeit).then_some(teile.name.as_str()),
        ),
        kanal,
        schalter.ohne_griffliste,
    ) {
        Ok(a) => a,
        Err(e) => {
            diagnose("erzeugen", &e);
            return fehlt(Schritt8::Erzeugen, os_nummer(&e));
        }
    };
    if let Err((name, schritt, e)) = token_schritte(&agent, &plattform, lauf, &teile, schalter) {
        diagnose(name, &e);
        agent.beenden(EINSCHLUSS_FEHLT, schalter);
        return fehlt(schritt, os_nummer(&e));
    }
    if schalter.fortsetzen_vor_ok {
        let _ = agent.fortsetzen(schalter);
    }
    if schalter.selbst_anhalten {
        // the agent runs before `lauf_start` and suspends itself; the platform service sees a suspended thread that ran
        let _ = agent.fortsetzen(schalter);
        std::thread::sleep(Duration::from_millis(300));
    }
    let start = serde_json::json!({"op": "lauf_start", "ordner": lauf.ordner, "sitzung": lauf.sitzung,
                                   "pid": agent.pid, "ports": lauf.ports});
    let antwort = steuer_zeile(pipe, &plattform, &start);
    diagnose(
        "lauf_start",
        &antwort
            .as_ref()
            .ok()
            .and_then(|z| serde_json::from_slice::<serde_json::Value>(z).ok()),
    );
    if let Some((schritt, os)) = start_ursache(&antwort) {
        // SECURITY (step 5): without `{"ok":true}` the agent ends before it ever ran
        agent.beenden(EINSCHLUSS_FEHLT, schalter);
        return fehlt(schritt, os);
    }
    // decision of the orchestrator, 01.12.2026, point 3 b: `PROCESS_VM_READ` of the platform service goes before the agent runs
    if !entziehen_oder_beenden(&agent, &plattform, pipe, lauf, schalter) {
        return STARTER_ENTZUG;
    }
    if !agent.fortsetzen(schalter) {
        // the agent never ran: it ends, the platform service closes the run, and the starter ends as for a program that cannot be made
        agent.beenden(STARTER_NICHT_STARTBAR, schalter);
        let _ = steuer(
            pipe,
            &plattform,
            &serde_json::json!({"op": "lauf_ende", "sitzung": lauf.sitzung}),
        );
        let _ = io::stderr().write_all(NICHT_STARTBAR_ZEILE);
        return STARTER_NICHT_STARTBAR;
    }
    let code = agent.warten();
    // point 9: only a job that emptied by itself while it was open is a normal end; anything else, also no answer, is 125
    let zustand = steuer(
        pipe,
        &plattform,
        &serde_json::json!({"op": "lauf_zustand", "sitzung": lauf.sitzung}),
    );
    diagnose("lauf_zustand", &zustand);
    let leer = zustand == Some(serde_json::json!({"ok": true, "zustand": "leer"}));
    let _ = steuer(
        pipe,
        &plattform,
        &serde_json::json!({"op": "lauf_ende", "sitzung": lauf.sitzung}),
    );
    if leer || schalter.ohne_pruefung {
        code
    } else {
        CODE_EINSCHLUSS
    }
}

/// The channel of the marker from the environment of the starter ([`markenkanal::pruefen`]); `None` when `WB_GATE_KANAL` names no
/// pipe of the starter (the record of the test build goes to [`diagnose`]). Without the variable it asks the system nothing and gives
/// [`Kanal::Keiner`], so the start stays as before.
fn kanal_lesen() -> Option<Kanal> {
    markenkanal::pruefen(
        std::env::var_os(markenkanal::VARIABLE).as_deref(),
        standardgriffe,
        griff_art,
    )
    .inspect_err(|e| diagnose("kanal", e))
    .ok()
}

/// The suspended agent in the enclosure `einschluss` with the plan of `kanal` ([`Angehalten::erzeugen_mit`]). The starter closes its
/// copy of the read end once `CreateProcessW` has run, also when the agent was never made; it never reads from it. On the early ways
/// out between the check and this call (`8a.plattform`, `8a.selbst`, `8a.lauf`) the end of the starter process closes the handle.
fn erzeugen_mit_kanal(
    argv: &[String],
    einschluss: (&str, &[u8], bool, Option<&str>),
    kanal: Kanal,
    ohne_liste: bool,
) -> io::Result<Angehalten> {
    let agent = Angehalten::erzeugen_mit(
        argv,
        Some(einschluss),
        &markenkanal::plan(kanal, ohne_liste),
    );
    griff_schliessen(kanal);
    agent
}

/// What the system says about the handle `wert` of the starter (section 5 point 2 of the Nachtrag "Kanal der Marke"): whether it is
/// open, whether its type is a pipe, and whether it carries `HANDLE_FLAG_INHERIT`. The decision stays in [`markenkanal::pruefen`].
fn griff_art(wert: usize) -> markenkanal::Art {
    let griff: *mut c_void = std::ptr::with_exposed_provenance_mut(wert);
    let mut flags: u32 = 0;
    // SAFETY: `GetHandleInformation` only reads the handle table of this process; for a value that is no open handle it fails with
    // `ERROR_INVALID_HANDLE` and touches nothing; `flags` lives for the call.
    if unsafe { GetHandleInformation(griff, &raw mut flags) } == 0 {
        return markenkanal::Art::Ungueltig;
    }
    // SAFETY: `griff` is an open handle of this process (checked right above); `GetFileType` only asks for its type.
    if unsafe { GetFileType(griff) } == FILE_TYPE_PIPE {
        markenkanal::Art::Pipe {
            vererbbar: flags & HANDLE_FLAG_INHERIT != 0,
        }
    } else {
        markenkanal::Art::Andere
    }
}

/// The values of the standard handles of the starter (stdin, stdout, stderr) for [`markenkanal::pruefen`]: the channel must be none
/// of them, else [`griff_schliessen`] would close one the starter still writes to. A missing handle gives null or
/// `INVALID_HANDLE_VALUE`, values that never pass as a channel.
fn standardgriffe() -> [usize; 3] {
    [STD_EINGABE, STD_AUSGABE, STD_FEHLER].map(|nummer| {
        // SAFETY: `GetStdHandle` only reads the standard handles from the parameters of this process and takes a fixed constant.
        unsafe { GetStdHandle(nummer) }.expose_provenance()
    })
}

/// Closes the copy of the read end in the starter; nothing without a channel.
fn griff_schliessen(kanal: Kanal) {
    if let Kanal::Griff(wert) = kanal {
        // SAFETY: the handle was checked as an open pipe of this process by `griff_art`, nothing else of the starter holds or uses it,
        // and it is closed once, here.
        if unsafe { CloseHandle(std::ptr::with_exposed_provenance_mut(wert)) } == 0 {
            diagnose("kanal_schliessen", &io::Error::last_os_error());
        }
    }
}

/// [`lesen_entziehen`] after `{"ok":true}`; `false` when it fails: then the agent is ended before it ever ran, the run is closed
/// with `lauf_ende`, and the line of [`STARTER_ENTZUG`] goes to stderr (fail closed).
fn entziehen_oder_beenden(
    agent: &Angehalten,
    plattform: &[u8],
    pipe: &str,
    lauf: &StarterLauf,
    schalter: &Schalter,
) -> bool {
    let entzogen = if schalter.entzug_scheitert {
        Err(io::Error::other("switch entzug_scheitert"))
    } else {
        lesen_entziehen(agent, plattform)
    };
    let Err(e) = entzogen else {
        return true;
    };
    diagnose("lesen_entziehen", &e);
    agent.beenden(STARTER_ENTZUG, schalter);
    let _ = steuer(
        pipe,
        plattform,
        &serde_json::json!({"op": "lauf_ende", "sitzung": lauf.sitzung}),
    );
    let _ = io::stderr().write_all(ENTZUG_ZEILE);
    false
}

/// Decision of the orchestrator, 01.12.2026, point 3 b: after `{"ok":true}` and before the agent runs, its access list becomes
/// [`agent_sddl`] with [`AGENT_RECHTE_PLATTFORM`] (without `PROCESS_VM_READ` for the platform service), set whole and protected; the
/// list is read back and must pass [`entzug_gut`]. The platform service closed its handle with `PROCESS_VM_READ` before it answered.
fn lesen_entziehen(agent: &Angehalten, plattform: &[u8]) -> io::Result<()> {
    let sddl = agent_sddl(
        &sid_text(eigene_sid()?.as_ptr().cast())?,
        &sid_text(plattform.as_ptr().cast())?,
        AGENT_RECHTE_PLATTFORM,
    );
    let beschreibung = Beschreibung::von(&sddl)?;
    let (mut vorhanden, mut voreingestellt) = (0_i32, 0_i32);
    let mut dacl: *mut c_void = std::ptr::null_mut();
    // SAFETY: a valid descriptor of `ConvertStringSecurityDescriptorToSecurityDescriptorW`; `dacl` points into it while `beschreibung`
    // lives.
    if unsafe {
        GetSecurityDescriptorDacl(
            beschreibung.0,
            &raw mut vorhanden,
            &raw mut dacl,
            &raw mut voreingestellt,
        )
    } == 0
        || vorhanden == 0
        || dacl.is_null()
    {
        return Err(io::Error::other("descriptor without an access list"));
    }
    // SAFETY: the process handle of the suspended agent, which the starter holds with all rights; the list lives for the call, the
    // system copies it.
    let rc = unsafe {
        SetSecurityInfo(
            agent.prozess,
            SE_KERNEL_OBJECT,
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            dacl,
            std::ptr::null(),
        )
    };
    if rc != 0 {
        return Err(io::Error::from_raw_os_error(
            i32::try_from(rc).unwrap_or(-1),
        ));
    }
    if entzug_gut(token_eintraege(agent.prozess).as_deref(), plattform) {
        Ok(())
    } else {
        Err(io::Error::other(
            "the platform service keeps PROCESS_VM_READ on the agent",
        ))
    }
}

/// The access list read back gives the platform service `plattform` an allowing entry of exactly [`AGENT_RECHTE_PLATTFORM`] and none of
/// [`AGENT_RECHTE_PRUEFUNG`]. (Exact masks, not the bit `0x10` alone: in the dummy of the tests the platform service is the own user,
/// whose entry `GA` the system maps to all rights.) No list at all is not good.
fn entzug_gut(eintraege: Option<&[Eintrag]>, plattform: &[u8]) -> bool {
    let Some(eintraege) = eintraege else {
        return false;
    };
    let dienst: Vec<&Eintrag> = eintraege
        .iter()
        .filter(|e| e.sid.as_deref() == Some(plattform) && e.typ == ACCESS_ALLOWED_ACE_TYPE)
        .collect();
    !dienst.iter().any(|e| e.maske == AGENT_RECHTE_PRUEFUNG)
        && dienst.iter().any(|e| e.maske == AGENT_RECHTE_PLATTFORM)
}

/// The steps of the starter on the token of the suspended agent, in this order: the entry `TOKEN_QUERY` for the platform service,
/// the default access list (21a point 8, with the capability of the run) and the narrowed entry of the app container (21f point 4).
/// The first error with the name of its step (the record of the test build) and its cause ([`Schritt8`]).
fn token_schritte(
    agent: &Angehalten,
    plattform: &[u8],
    lauf: &StarterLauf,
    teile: &LaufTeile,
    schalter: &Schalter,
) -> Result<(), (&'static str, Schritt8, io::Error)> {
    if !schalter.ohne_token_ace {
        token_freigeben(agent, plattform).map_err(|e| ("token_freigeben", Schritt8::Token, e))?;
    }
    if !schalter.ohne_vorgabe_dacl {
        vorgabe_freigeben(
            agent,
            vorgabe_sid(schalter, plattform),
            (!schalter.alte_vorgabe).then_some((teile.container.as_slice(), teile.sid.as_slice())),
        )
        .map_err(|e| ("vorgabe_freigeben", Schritt8::Vorgabe, e))?;
    }
    if !schalter.ohne_token_eng {
        token_verengen(agent, &lauf.appcontainer, Some(&teile.sid))
            .map_err(|e| ("token_verengen", Schritt8::Verengen, e))?;
    }
    Ok(())
}

/// The prefix of the name of the capability of one run (contract `windows-einschluss`, Nachtrag "Capability je Lauf").
const LAUF_FAEHIGKEIT: &str = "werkbankLauf";

/// The name of the capability of the run of the person `nutzer` (user SID as text) and the session `sitzung`:
/// `werkbankLauf.<user SID>.<session>`, the same as the platform service forms it (`plattform::kern::lauf_faehigkeit`).
fn lauf_name(nutzer: &str, sitzung: &str) -> String {
    format!("{LAUF_FAEHIGKEIT}.{nutzer}.{sitzung}")
}

/// What the starter needs for the capability of a run: its name, its SID and the SID of the app container (binary).
struct LaufTeile {
    name: String,
    sid: Vec<u8>,
    container: Vec<u8>,
}

/// The parts of [`LaufTeile`] for `lauf`, with the own user.
fn lauf_teile(lauf: &StarterLauf) -> io::Result<LaufTeile> {
    let nutzer = sid_text(eigene_sid()?.as_ptr().cast())?;
    let name = lauf_name(&nutzer, &lauf.sitzung);
    let f = Faehigkeit::von(&name)?;
    let sid =
        sid_kopie(f.0).ok_or_else(|| io::Error::other("no SID of the capability of the run"))?;
    let c = ContainerSid::von(&lauf.appcontainer)?;
    let container =
        sid_kopie(c.0).ok_or_else(|| io::Error::other("no SID of the app container"))?;
    Ok(LaufTeile {
        name,
        sid,
        container,
    })
}

/// Test build: one line on stderr with the step and its outcome (the record of the cases); the delivered build writes nothing.
#[cfg_attr(not(feature = "pruefbau"), allow(unused_variables))]
fn diagnose(schritt: &str, was: &dyn std::fmt::Debug) {
    #[cfg(feature = "pruefbau")]
    {
        let _ = writeln!(io::stderr(), "wb-dienst: Starter: {schritt}: {was:?}");
    }
}

/// `EXPLICIT_ACCESS_W` with a `TRUSTEE_W` of the form `TRUSTEE_IS_SID` (48 bytes on 64 bit).
#[repr(C)]
struct Freigabe {
    rechte: u32,
    art: i32,
    erbe: u32,
    mehrfach: *mut c_void,
    mehrfach_art: i32,
    form: i32,
    typ: i32,
    name: *mut c_void,
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn SetEntriesInAclW(
        anzahl: u32,
        liste: *const Freigabe,
        alt: *const c_void,
        neu: *mut *mut c_void,
    ) -> u32;
}

/// `GRANT_ACCESS` of `ACCESS_MODE`.
const GRANT_ACCESS: i32 = 1;
/// `SET_ACCESS` of `ACCESS_MODE`.
const SET_ACCESS: i32 = 2;

/// Adds to the access list of this process one entry for the platform service `plattform` with [`RECHTE_FUER_PLATTFORM`]; every
/// other entry stays.
fn selbst_freigeben(plattform: &[u8]) -> io::Result<()> {
    // SAFETY: the pseudo handle of this process, which has every right on itself.
    freigeben(
        unsafe { GetCurrentProcess() },
        RECHTE_FUER_PLATTFORM,
        plattform,
    )
}

/// `TOKEN_QUERY`.
const TOKEN_QUERY_RECHT: u32 = 0x8;
/// `READ_CONTROL | WRITE_DAC`: the rights of the starter on the token of the agent to add one entry.
const TOKEN_LISTE_RECHTE: u32 = 0x0002_0000 + 0x0004_0000;

/// Adds to the access list of the primary token of the suspended agent one entry `TOKEN_QUERY` for the platform service
/// `plattform`, so that it reads the user and the `AppContainer` SID of the agent (section 21a points 5 and 8, Nachtrag 30.11.2026,
/// point 4); every other entry stays.
fn token_freigeben(agent: &Angehalten, plattform: &[u8]) -> io::Result<()> {
    let mut token: *mut c_void = std::ptr::null_mut();
    // SAFETY: the process handle of the suspended agent, which the starter holds with all rights; `token` receives a new handle,
    // closed below.
    if unsafe { OpenProcessToken(agent.prozess, TOKEN_LISTE_RECHTE, &raw mut token) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let aus = freigeben(token, TOKEN_QUERY_RECHT, plattform);
    // SAFETY: the handle of the call above, closed once.
    unsafe { CloseHandle(token) };
    aus
}

/// `TOKEN_QUERY | TOKEN_QUERY_SOURCE | READ_CONTROL`: the only rights of the app container on the token of its agent (finding H2).
const TOKEN_RECHT_CONTAINER: u32 = 0x8 | 0x10 | READ_CONTROL;

/// Section 21f point 4 (finding H2, decision of the orchestrator, 01.12.2026): the entry of the app container `name` in the access
/// list of the token of the suspended agent becomes exactly [`TOKEN_RECHT_CONTAINER`] (`SET_ACCESS`); every other entry stays. The
/// list is read back and must pass [`token_eng_gut`]; else an error (fail closed). Without it the agent opens its own token with
/// `WRITE_DAC`, `WRITE_OWNER` and `TOKEN_ADJUST_DEFAULT` and removes the entry of point 8 from its default list (measured).
fn token_verengen(agent: &Angehalten, name: &str, lauf: Option<&[u8]>) -> io::Result<()> {
    let container = ContainerSid::von(name)?;
    let sid =
        sid_kopie(container.0).ok_or_else(|| io::Error::other("no SID of the app container"))?;
    let mut token: *mut c_void = std::ptr::null_mut();
    // SAFETY: the process handle of the suspended agent, which the starter holds with all rights; `token` receives a new handle,
    // closed below.
    if unsafe { OpenProcessToken(agent.prozess, TOKEN_LISTE_RECHTE, &raw mut token) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let faehigkeit = Faehigkeit::von(FAEHIGKEIT)?;
    let faehigkeit =
        sid_kopie(faehigkeit.0).ok_or_else(|| io::Error::other("no SID of the capability"))?;
    let mut weitere: Vec<&[u8]> = vec![&ALLE_PAKETE_SID, &ALLE_EINGESCHRAENKTEN_SID, &faehigkeit];
    weitere.extend(lauf);
    let aus = freigeben_mit(token, TOKEN_RECHT_CONTAINER, &sid, SET_ACCESS).and_then(|()| {
        if token_eng_gut(token_eintraege(token).as_deref(), &sid, &weitere) {
            Ok(())
        } else {
            Err(io::Error::other(
                "token of the agent without the narrowed entry of the app container",
            ))
        }
    });
    // SAFETY: the handle of the call above, closed once.
    unsafe { CloseHandle(token) };
    aus
}

/// The entries of the access list of the kernel object `griff` (opened with `READ_CONTROL`), or `None`.
fn token_eintraege(griff: *mut c_void) -> Option<Vec<Eintrag>> {
    let mut dacl: *mut c_void = std::ptr::null_mut();
    let mut beschreibung: *mut c_void = std::ptr::null_mut();
    // SAFETY: `griff` is valid with `READ_CONTROL`; `dacl` points into `beschreibung`, which is freed below.
    let rc = unsafe {
        GetSecurityInfo(
            griff,
            SE_KERNEL_OBJECT,
            DACL_SECURITY_INFORMATION,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &raw mut dacl,
            std::ptr::null_mut(),
            &raw mut beschreibung,
        )
    };
    let aus = if rc == 0 { liste_eintraege(dacl) } else { None };
    // SAFETY: from `LocalAlloc` of the call above (a null pointer is allowed), freed once.
    unsafe { LocalFree(beschreibung) };
    aus
}

/// `S-1-15-2-1` (`ALL APPLICATION PACKAGES`) in the binary form of a SID.
const ALLE_PAKETE_SID: [u8; 16] = [1, 2, 0, 0, 0, 0, 0, 15, 2, 0, 0, 0, 1, 0, 0, 0];
/// `S-1-15-2-2` (`ALL RESTRICTED APPLICATION PACKAGES`) in the binary form of a SID.
const ALLE_EINGESCHRAENKTEN_SID: [u8; 16] = [1, 2, 0, 0, 0, 0, 0, 15, 2, 0, 0, 0, 2, 0, 0, 0];

/// The access list of the token read back holds exactly one entry for the app container `container`, an allowing one with exactly
/// [`TOKEN_RECHT_CONTAINER`], and no entry at all for one of the SIDs `weitere` (finding F3 of the review: `S-1-15-2-1`,
/// `S-1-15-2-2` and the capabilities of the agent, which the second pass of the check of an app container would take as well). No
/// list at all is not good.
fn token_eng_gut(eintraege: Option<&[Eintrag]>, container: &[u8], weitere: &[&[u8]]) -> bool {
    let Some(eintraege) = eintraege else {
        return false;
    };
    if eintraege
        .iter()
        .any(|e| e.sid.as_deref().is_some_and(|s| weitere.contains(&s)))
    {
        return false;
    }
    let eigen: Vec<&Eintrag> = eintraege
        .iter()
        .filter(|e| e.sid.as_deref() == Some(container))
        .collect();
    matches!(eigen.as_slice(), [e] if e.typ == ACCESS_ALLOWED_ACE_TYPE && e.maske == TOKEN_RECHT_CONTAINER)
}

/// `S-1-5-80-0` (`NT SERVICE\ALL SERVICES`) in the binary form of a SID: the trustee of the default access list (21a point 8) with
/// the dummy of the platform service of the test build, whose SID is the own user's; an entry for the own user would merge with its
/// `GA` entry, and [`vorgabe_gut`] would refuse it.
const ALLE_DIENSTE_SID: [u8; 16] = [1, 2, 0, 0, 0, 0, 0, 5, 80, 0, 0, 0, 0, 0, 0, 0];

/// The SID of the entry in the default access list: the platform service, or [`ALLE_DIENSTE_SID`] with the dummy of the test build.
fn vorgabe_sid<'a>(schalter: &Schalter, plattform: &'a [u8]) -> &'a [u8] {
    if schalter.pipe.is_some() {
        &ALLE_DIENSTE_SID
    } else {
        plattform
    }
}

/// `TOKEN_QUERY | TOKEN_ADJUST_DEFAULT`: the rights of the starter on the token of the agent to read and set its default access list.
const TOKEN_VORGABE_RECHTE: u32 = 0x8 | 0x80;
/// `TokenDefaultDacl` of `TOKEN_INFORMATION_CLASS`.
const TOKEN_VORGABE_KLASSE: i32 = 6;
/// The right of the platform service in the default access list of the agent: `PROCESS_QUERY_LIMITED_INFORMATION` (`0x1000`).
const VORGABE_RECHT_PLATTFORM: u32 = 0x1000;

/// Section 21a point 8 (Nachtrag 01.12.2026): the default access list of the token of the suspended agent becomes the old one plus
/// exactly one entry [`VORGABE_RECHT_PLATTFORM`] for the platform service `plattform`, so that `peer` can open every child and
/// grandchild of the agent, which take their access list from it. The list is read back; it must hold exactly that entry for the
/// service ([`vorgabe_gut`]). A token without a default list, a failed call or a wrong list is an error (fail closed).
fn vorgabe_freigeben(
    agent: &Angehalten,
    plattform: &[u8],
    lauf: Option<(&[u8], &[u8])>,
) -> io::Result<()> {
    let mut token: *mut c_void = std::ptr::null_mut();
    // SAFETY: the process handle of the suspended agent, which the starter holds with all rights; `token` receives a new handle,
    // closed below.
    if unsafe { OpenProcessToken(agent.prozess, TOKEN_VORGABE_RECHTE, &raw mut token) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let aus = vorgabe_setzen(token, plattform, lauf);
    // SAFETY: the handle of the call above, closed once.
    unsafe { CloseHandle(token) };
    aus
}

/// The default access list of `token` (`TokenDefaultDacl`) as the buffer that holds it and the list inside it (null: none).
fn vorgabe_lesen(token: *mut c_void) -> io::Result<(Vec<u64>, *mut c_void)> {
    let mut noetig: u32 = 0;
    // SAFETY: a null buffer of length 0 only asks for the size (the call fails with `ERROR_INSUFFICIENT_BUFFER`).
    unsafe {
        GetTokenInformation(
            token,
            TOKEN_VORGABE_KLASSE,
            std::ptr::null_mut(),
            0,
            &raw mut noetig,
        )
    };
    let mut puffer = vec![0_u64; usize::try_from(noetig).unwrap_or(0).div_ceil(8).max(1)];
    let laenge = u32::try_from(puffer.len() * 8).unwrap_or(0);
    // SAFETY: `puffer` has `laenge` bytes, aligned to 8 (as `TOKEN_DEFAULT_DACL` with its pointer needs), and lives for the call.
    if unsafe {
        GetTokenInformation(
            token,
            TOKEN_VORGABE_KLASSE,
            puffer.as_mut_ptr().cast(),
            laenge,
            &raw mut noetig,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    // `TOKEN_DEFAULT_DACL` is one pointer to the list, which lies in the same buffer
    let dacl = std::ptr::with_exposed_provenance_mut(usize::try_from(puffer[0]).unwrap_or(0));
    Ok((puffer, dacl))
}

/// `REVOKE_ACCESS` of `ACCESS_MODE`.
const REVOKE_ACCESS: i32 = 4;
/// `GENERIC_ALL`: the right of the capability of the run in the default access list (as the app container had it before).
const GENERIC_ALL: u32 = 0x1000_0000;

/// One entry of `SetEntriesInAclW` for the SID `sid`.
fn freigabe(rechte: u32, art: i32, sid: &[u8]) -> Freigabe {
    Freigabe {
        rechte,
        art,
        erbe: 0,
        mehrfach: std::ptr::null_mut(),
        mehrfach_art: 0,
        form: 0,
        typ: 0,
        name: sid.as_ptr().cast_mut().cast(),
    }
}

/// The steps of [`vorgabe_freigeben`] on the open token. With `lauf` (the SID of the app container and of the capability of the
/// run) the entry of the app container goes and one entry [`GENERIC_ALL`] for the capability of the run comes instead (way
/// "Capability je Lauf", decision of the orchestrator, 01.12.2026); the entry of the platform service comes in either case.
fn vorgabe_setzen(
    token: *mut c_void,
    plattform: &[u8],
    lauf: Option<(&[u8], &[u8])>,
) -> io::Result<()> {
    let (_puffer, dacl) = vorgabe_lesen(token)?;
    if dacl.is_null() {
        return Err(io::Error::other("token without a default access list"));
    }
    let mut liste = vec![freigabe(VORGABE_RECHT_PLATTFORM, GRANT_ACCESS, plattform)];
    if let Some((container, faehigkeit)) = lauf {
        liste.push(freigabe(0, REVOKE_ACCESS, container));
        liste.push(freigabe(GENERIC_ALL, GRANT_ACCESS, faehigkeit));
    }
    let mut neu: *mut c_void = std::ptr::null_mut();
    // SAFETY: the entries and their SIDs (in `plattform` and `lauf`) live for the call; `dacl` is valid while `_puffer` lives;
    // `neu` receives memory of `LocalAlloc`, freed below.
    let rc = unsafe {
        SetEntriesInAclW(
            u32::try_from(liste.len()).unwrap_or(0),
            liste.as_ptr(),
            dacl,
            &raw mut neu,
        )
    };
    if rc != 0 {
        return Err(io::Error::from_raw_os_error(
            i32::try_from(rc).unwrap_or(-1),
        ));
    }
    let neu_vorgabe: *mut c_void = neu;
    // SAFETY: `TOKEN_DEFAULT_DACL` is one pointer, here to the new list, which lives until `LocalFree` below; the token has
    // `TOKEN_ADJUST_DEFAULT`.
    let ok = unsafe {
        SetTokenInformation(
            token,
            TOKEN_VORGABE_KLASSE,
            (&raw const neu_vorgabe).cast(),
            u32::try_from(size_of::<*mut c_void>()).unwrap_or(0),
        )
    } != 0;
    let fehler = io::Error::last_os_error();
    // SAFETY: from `LocalAlloc` of `SetEntriesInAclW`, freed once; the token keeps its own copy.
    unsafe { LocalFree(neu) };
    if !ok {
        return Err(fehler);
    }
    let (_zurueck, gelesen) = vorgabe_lesen(token)?;
    if vorgabe_gut(liste_eintraege(gelesen).as_deref(), plattform, lauf) {
        Ok(())
    } else {
        Err(io::Error::other(
            "default access list without the entry of the service",
        ))
    }
}

/// The default access list read back holds exactly one entry for the platform service `plattform`, and it allows exactly
/// [`VORGABE_RECHT_PLATTFORM`]. With `lauf` (the SID of the app container and of the capability of the run) it also holds no
/// entry for the app container and exactly one for the capability of the run, an allowing one with [`GENERIC_ALL`]. No list at
/// all is not good.
fn vorgabe_gut(
    eintraege: Option<&[Eintrag]>,
    plattform: &[u8],
    lauf: Option<(&[u8], &[u8])>,
) -> bool {
    let Some(eintraege) = eintraege else {
        return false;
    };
    let von = |sid: &[u8]| -> Vec<&Eintrag> {
        eintraege
            .iter()
            .filter(|e| e.sid.as_deref() == Some(sid))
            .collect()
    };
    let dienst_gut = matches!(von(plattform).as_slice(), [e] if e.typ == ACCESS_ALLOWED_ACE_TYPE && e.maske == VORGABE_RECHT_PLATTFORM);
    dienst_gut
        && lauf.is_none_or(|(container, faehigkeit)| {
            von(container).is_empty()
                && matches!(von(faehigkeit).as_slice(), [e] if e.typ == ACCESS_ALLOWED_ACE_TYPE && e.maske == GENERIC_ALL)
        })
}

/// Adds to the access list of the kernel object `griff` one entry for the SID `sid` with `rechte`; every other entry stays.
fn freigeben(griff: *mut c_void, rechte: u32, sid: &[u8]) -> io::Result<()> {
    freigeben_mit(griff, rechte, sid, GRANT_ACCESS)
}

/// [`freigeben`] with the mode of `SetEntriesInAclW`: `GRANT_ACCESS` adds rights, `SET_ACCESS` replaces every allowing entry of the SID.
fn freigeben_mit(griff: *mut c_void, rechte: u32, sid: &[u8], art: i32) -> io::Result<()> {
    let mut dacl: *mut c_void = std::ptr::null_mut();
    let mut beschreibung: *mut c_void = std::ptr::null_mut();
    // SAFETY: `griff` is valid with `READ_CONTROL`; `dacl` points into `beschreibung`, which is freed below.
    let rc = unsafe {
        GetSecurityInfo(
            griff,
            SE_KERNEL_OBJECT,
            DACL_SECURITY_INFORMATION,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &raw mut dacl,
            std::ptr::null_mut(),
            &raw mut beschreibung,
        )
    };
    if rc != 0 {
        return Err(io::Error::from_raw_os_error(
            i32::try_from(rc).unwrap_or(-1),
        ));
    }
    let freigabe = Freigabe {
        rechte,
        art,
        erbe: 0,
        mehrfach: std::ptr::null_mut(),
        mehrfach_art: 0,
        form: 0,
        typ: 0,
        name: sid.as_ptr().cast_mut().cast(),
    };
    let mut neu: *mut c_void = std::ptr::null_mut();
    // SAFETY: one entry whose SID lives in `sid` for the call; `dacl` is valid while `beschreibung` lives; `neu` receives
    // memory of `LocalAlloc`, freed below.
    let rc = unsafe { SetEntriesInAclW(1, &raw const freigabe, dacl, &raw mut neu) };
    let aus = if rc == 0 {
        // SAFETY: `griff` is valid with `WRITE_DAC`; the new list replaces the old one, owner, group and the system list stay.
        let rc = unsafe {
            SetSecurityInfo(
                griff,
                SE_KERNEL_OBJECT,
                DACL_SECURITY_INFORMATION,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                neu,
                std::ptr::null(),
            )
        };
        if rc == 0 {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(
                i32::try_from(rc).unwrap_or(-1),
            ))
        }
    } else {
        Err(io::Error::from_raw_os_error(
            i32::try_from(rc).unwrap_or(-1),
        ))
    };
    // SAFETY: both came from `LocalAlloc` of the calls above (a null pointer is allowed) and are freed once.
    unsafe {
        LocalFree(neu);
        LocalFree(beschreibung);
    }
    aus
}

/// The SID of the platform service (the account [`PLATTFORM_KONTO`]); with the pipe of the test build the own user.
fn plattform_sid(schalter: &Schalter) -> io::Result<Vec<u8>> {
    if schalter.pipe.is_some() {
        return eigene_sid();
    }
    konto_sid(PLATTFORM_KONTO)
}

/// The SID of the account `konto` (`LookupAccountNameW` on this machine).
fn konto_sid(konto: &str) -> io::Result<Vec<u8>> {
    konto_nachschlagen(konto).map(|(sid, _)| sid)
}

/// The SID of the account `konto` and its kind (`SID_NAME_USE`), from `LookupAccountNameW` on this machine.
fn konto_nachschlagen(konto: &str) -> io::Result<(Vec<u8>, i32)> {
    let name = breit(konto);
    let mut sid = vec![0_u64; 16];
    let mut laenge = u32::try_from(sid.len() * 8).unwrap_or(0);
    let mut domaene = vec![0_u16; 256];
    let mut domaene_laenge = u32::try_from(domaene.len()).unwrap_or(0);
    let mut art: i32 = 0;
    // SAFETY: `name` ends with NUL; `sid` (128 bytes, the largest SID is 68) and `domaene` are as long as their lengths say and live
    // for the call.
    let ok = unsafe {
        LookupAccountNameW(
            std::ptr::null(),
            name.as_ptr(),
            sid.as_mut_ptr().cast(),
            &raw mut laenge,
            domaene.as_mut_ptr(),
            &raw mut domaene_laenge,
            &raw mut art,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    sid_kopie(sid.as_ptr().cast())
        .map(|sid| (sid, art))
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "invalid SID"))
}

/// The SID in its text form (`S-1-..`).
fn sid_text(sid: *const c_void) -> io::Result<String> {
    let mut text: *mut u16 = std::ptr::null_mut();
    // SAFETY: `sid` is a valid SID of the caller; `text` receives a string that is freed below with `LocalFree`.
    if unsafe { ConvertSidToStringSidW(sid, &raw mut text) } == 0 || text.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the string from the system ends with NUL; it is read up to there and freed once.
    let aus = unsafe {
        let mut n = 0;
        while *text.add(n) != 0 {
            n += 1;
        }
        let aus = String::from_utf16_lossy(std::slice::from_raw_parts(text, n));
        LocalFree(text.cast());
        aus
    };
    Ok(aus)
}

/// The SID of an app container from its name (`DeriveAppContainerSidFromAppContainerName`), freed on drop.
struct ContainerSid(*mut c_void);

impl ContainerSid {
    fn von(name: &str) -> io::Result<Self> {
        let name = breit(name);
        let mut sid: *mut c_void = std::ptr::null_mut();
        // SAFETY: `name` ends with NUL; `sid` receives a SID that `Drop` frees with `FreeSid`.
        let hr = unsafe { DeriveAppContainerSidFromAppContainerName(name.as_ptr(), &raw mut sid) };
        if hr != 0 || sid.is_null() {
            return Err(io::Error::other("no AppContainer SID"));
        }
        Ok(Self(sid))
    }
}

impl Drop for ContainerSid {
    fn drop(&mut self) {
        // SAFETY: the SID came from `DeriveAppContainerSidFromAppContainerName` and is freed once.
        unsafe { FreeSid(self.0) };
    }
}

/// The name of the one capability of the agent (section 21a points 5 and 8, Nachtrag 30.11.2026, point 8): the SID comes from
/// `DeriveCapabilitySidsFromName`.
const FAEHIGKEIT: &str = "werkbankEinschluss";
/// `SE_GROUP_ENABLED`: the capability is on.
const SE_GROUP_ENABLED: u32 = 0x4;

/// `SID_AND_ATTRIBUTES`.
#[repr(C)]
struct SidUndAttribute {
    sid: *mut c_void,
    attribute: u32,
}

#[link(name = "kernelbase", kind = "raw-dylib")]
unsafe extern "system" {
    fn DeriveCapabilitySidsFromName(
        name: *const u16,
        gruppen: *mut *mut *mut c_void,
        gruppen_zahl: *mut u32,
        faehigkeiten: *mut *mut *mut c_void,
        faehigkeiten_zahl: *mut u32,
    ) -> i32;
}

/// The capability SID of a name, freed on drop with `LocalFree`.
struct Faehigkeit(*mut c_void);

impl Faehigkeit {
    fn von(name: &str) -> io::Result<Self> {
        let name = breit(name);
        let (mut gruppen, mut gz, mut liste, mut fz) =
            (std::ptr::null_mut(), 0_u32, std::ptr::null_mut(), 0_u32);
        // SAFETY: `name` ends with NUL; the call fills two arrays of SIDs from `LocalAlloc`, freed below except the one kept.
        let ok = unsafe {
            DeriveCapabilitySidsFromName(
                name.as_ptr(),
                &raw mut gruppen,
                &raw mut gz,
                &raw mut liste,
                &raw mut fz,
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut behalten = std::ptr::null_mut();
        for (feld, zahl, nehmen) in [(gruppen, gz, false), (liste, fz, true)] {
            if feld.is_null() {
                continue;
            }
            for i in 0..usize::try_from(zahl).unwrap_or(0) {
                // SAFETY: `zahl` SIDs lie in `feld`.
                let sid: *mut c_void = unsafe { feld.add(i).read() };
                if nehmen && i == 0 && zahl == 1 {
                    behalten = sid;
                } else {
                    // SAFETY: a SID of the call that is not kept, freed once.
                    unsafe { LocalFree(sid) };
                }
            }
            // SAFETY: the array of the call, freed once.
            unsafe { LocalFree(feld.cast()) };
        }
        if behalten.is_null() {
            return Err(io::Error::other("no capability SID"));
        }
        Ok(Self(behalten))
    }
}

impl Drop for Faehigkeit {
    fn drop(&mut self) {
        // SAFETY: the SID came from `DeriveCapabilitySidsFromName` (`LocalAlloc`) and is freed once.
        unsafe { LocalFree(self.0) };
    }
}

/// A security descriptor from its SDDL text, freed on drop.
struct Beschreibung(*mut c_void);

impl Beschreibung {
    fn von(sddl: &str) -> io::Result<Self> {
        let text = breit(sddl);
        let mut b: *mut c_void = std::ptr::null_mut();
        // SAFETY: `text` ends with NUL; `b` receives a descriptor that `Drop` frees with `LocalFree`.
        let ok = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                text.as_ptr(),
                SDDL_REVISION,
                &raw mut b,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 || b.is_null() {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(b))
    }
}

impl Beschreibung {
    /// The descriptor (the pipe of the dummy of the tests).
    #[cfg_attr(not(all(test, feature = "pruefbau")), allow(dead_code))]
    fn zeiger(&self) -> *mut c_void {
        self.0
    }
}

impl Drop for Beschreibung {
    fn drop(&mut self) {
        // SAFETY: the descriptor came from `ConvertStringSecurityDescriptorToSecurityDescriptorW` and is freed once.
        unsafe { LocalFree(self.0) };
    }
}

/// The command line of `argv` by the rules of the C runtime of Windows (`CommandLineToArgvW`), the same as `portable-pty` 0.9.0: an
/// argument with a space, a tab, a line feed, a vertical tab or a quote, and an empty one, stands in quotes; backslashes in front of a
/// quote are doubled. The program stands with a backslash instead of `/`.
fn befehlszeile(argv: &[String]) -> Vec<u16> {
    let mut zeile = String::new();
    for (i, arg) in argv.iter().enumerate() {
        // the program with `\` (the start file names it with `/`): `cmd.exe` ends the name of the program at a `/` and takes the rest
        // for switches (measured 29.11.2026: `/Windows/System32/cmd.exe /k rem x` gives "The syntax of the command is incorrect.")
        let windows_pfad;
        let arg = if i == 0 {
            windows_pfad = arg.replace('/', "\\");
            &windows_pfad
        } else {
            zeile.push(' ');
            arg
        };
        if !arg.is_empty() && !arg.contains([' ', '\t', '\n', '\u{b}', '"']) {
            zeile.push_str(arg);
            continue;
        }
        zeile.push('"');
        let mut schraeg = 0;
        for c in arg.chars() {
            match c {
                '\\' => schraeg += 1,
                '"' => {
                    zeile.extend(std::iter::repeat_n('\\', 2 * schraeg + 1));
                    zeile.push('"');
                    schraeg = 0;
                }
                _ => {
                    zeile.extend(std::iter::repeat_n('\\', schraeg));
                    zeile.push(c);
                    schraeg = 0;
                }
            }
        }
        zeile.extend(std::iter::repeat_n('\\', 2 * schraeg));
        zeile.push('"');
    }
    breit(&zeile)
}

/// The program, made suspended by the starter; it inherits the console and the clean-up job of the starter. The handles are closed on
/// drop.
struct Angehalten {
    prozess: *mut c_void,
    faden: *mut c_void,
    pid: u32,
}

impl Angehalten {
    /// Makes `argv` suspended. With `einschluss` (the name of the app container, the SID of the platform service, whether the
    /// descriptor below is set, and the name of the capability of the run) the process runs in that app container with the
    /// capability of the workbench and the one of its run (way "Capability je Lauf", decision of the orchestrator, 01.12.2026; none
    /// without a name, only for the VM tests), and its security descriptor is [`agent_sddl`]: the own user and `SYSTEM` all, the
    /// platform service only [`AGENT_RECHTE_PLATTFORM`], the app container nothing (contract `windows-einschluss`, step 8a,
    /// Nachtrag 01.12.2026). No handle is inherited.
    fn erzeugen(
        argv: &[String],
        einschluss: Option<(&str, &[u8], bool, Option<&str>)>,
    ) -> io::Result<Self> {
        Self::erzeugen_mit(argv, einschluss, &markenkanal::plan(Kanal::Keiner, false))
    }

    /// [`Self::erzeugen`] with the plan of the channel of the marker (Nachtrag "Kanal der Marke", section 5 point 2): in the enclosure
    /// the attribute list gets `PROC_THREAD_ATTRIBUTE_HANDLE_LIST` with the handles of `plan` beside `SECURITY_CAPABILITIES`, and
    /// `bInheritHandles` is that of `plan`. Without the enclosure no handle is inherited, whatever `plan` says.
    // the parts of the enclosure must live until `CreateProcessW` returns, so they stand in one function
    #[allow(clippy::too_many_lines)]
    fn erzeugen_mit(
        argv: &[String],
        einschluss: Option<(&str, &[u8], bool, Option<&str>)>,
        plan: &markenkanal::Plan,
    ) -> io::Result<Self> {
        // the array of `PROC_THREAD_ATTRIBUTE_HANDLE_LIST`; it lives until `CreateProcessW` has returned
        let griffe: Vec<*mut c_void> = plan
            .griffe()
            .iter()
            .map(|g| std::ptr::with_exposed_provenance_mut(*g))
            .collect();
        let programm = breit(argv.first().map_or("", String::as_str));
        let mut zeile = befehlszeile(argv);
        // SAFETY: an all-zero `STARTUPINFOW`/`STARTUPINFOEXW` is valid (null pointers, no flags); `cb` is set right after.
        let mut start: StartInfoEx = unsafe { std::mem::zeroed() };
        start.start.cb = u32::try_from(size_of::<StartInfo>()).unwrap_or(0);
        let mut flags = CREATE_SUSPENDED;
        // the parts of the enclosure live until `CreateProcessW` has returned
        let mut liste: Vec<u64> = Vec::new();
        let mut _sid = None;
        let mut _beschreibung = None;
        let mut _faehigkeit = None;
        let mut _lauf_faehigkeit = None;
        let mut eintraege = [
            SidUndAttribute {
                sid: std::ptr::null_mut(),
                attribute: 0,
            },
            SidUndAttribute {
                sid: std::ptr::null_mut(),
                attribute: 0,
            },
        ];
        let mut faehigkeiten = Faehigkeiten {
            appcontainer: std::ptr::null_mut(),
            liste: std::ptr::null_mut(),
            anzahl: 0,
            reserviert: 0,
        };
        let mut attribute = SicherheitsAttribute {
            laenge: u32::try_from(size_of::<SicherheitsAttribute>()).unwrap_or(0),
            beschreibung: std::ptr::null_mut(),
            erben: 0,
        };
        let mut mit_liste = false;
        if let Some((name, plattform, mit_beschreibung, lauf)) = einschluss {
            let sid = ContainerSid::von(name)?;
            let mit = |schritt: &'static str| {
                move |e: io::Error| io::Error::new(e.kind(), format!("{schritt}: {e}"))
            };
            let sddl = agent_sddl(
                &sid_text(eigene_sid()?.as_ptr().cast())?,
                &sid_text(plattform.as_ptr().cast())?,
                AGENT_RECHTE_PRUEFUNG,
            );
            // VM test only: the counter check of W1 gives the app container `GA`, as before 01.12.2026
            #[cfg(all(test, feature = "pruefbau"))]
            let sddl = if vm_tests::sddl_mit_container() {
                sddl.replacen(
                    "(A;;GA;;;SY)",
                    &format!("(A;;GA;;;SY)(A;;GA;;;{})", sid_text(sid.0)?),
                    1,
                )
            } else {
                sddl
            };
            let beschreibung = Beschreibung::von(&sddl).map_err(mit("Beschreibung"))?;
            if mit_beschreibung {
                attribute.beschreibung = beschreibung.0;
            }
            faehigkeiten.appcontainer = sid.0;
            // the capability `werkbankEinschluss` (Nachtrag 30.11.2026, point 8) and the one of the run, in this order; both live
            // until `CreateProcessW` returns
            let faehigkeit = Faehigkeit::von(FAEHIGKEIT).map_err(mit("Faehigkeit"))?;
            eintraege[0].sid = faehigkeit.0;
            eintraege[0].attribute = SE_GROUP_ENABLED;
            faehigkeiten.anzahl = 1;
            if let Some(lauf) = lauf {
                let l = Faehigkeit::von(lauf).map_err(mit("Faehigkeit des Laufs"))?;
                eintraege[1].sid = l.0;
                eintraege[1].attribute = SE_GROUP_ENABLED;
                faehigkeiten.anzahl = 2;
                _lauf_faehigkeit = Some(l);
            }
            faehigkeiten.liste = eintraege.as_mut_ptr().cast();
            _faehigkeit = Some(faehigkeit);
            let mut groesse: usize = 0;
            // SAFETY: the first call with a null list only asks for the size (it fails with `ERROR_INSUFFICIENT_BUFFER`).
            unsafe {
                InitializeProcThreadAttributeList(
                    std::ptr::null_mut(),
                    plan.attribute(),
                    0,
                    &raw mut groesse,
                )
            };
            liste = vec![0_u64; groesse.div_ceil(8).max(1)];
            // SAFETY: `liste` has at least `groesse` bytes, aligned to 8, and lives until after `DeleteProcThreadAttributeList`.
            if unsafe {
                InitializeProcThreadAttributeList(
                    liste.as_mut_ptr().cast(),
                    plan.attribute(),
                    0,
                    &raw mut groesse,
                )
            } == 0
            {
                return Err(io::Error::last_os_error());
            }
            mit_liste = true;
            // SAFETY: the list is initialised for `plan.attribute()` attributes, this is the first; `faehigkeiten` has the layout of
            // `SECURITY_CAPABILITIES` and lives until after `CreateProcessW` (the list keeps only its address).
            let gesetzt = unsafe {
                UpdateProcThreadAttribute(
                    liste.as_mut_ptr().cast(),
                    0,
                    ATTRIBUT_SICHERHEIT,
                    (&raw const faehigkeiten).cast(),
                    size_of::<Faehigkeiten>(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            if gesetzt == 0 {
                let fehler = io::Error::last_os_error();
                // SAFETY: the list was initialised above and is deleted once.
                unsafe { DeleteProcThreadAttributeList(liste.as_mut_ptr().cast()) };
                return Err(fehler);
            }
            if !griffe.is_empty() {
                // SAFETY: the list is initialised for `plan.attribute()` attributes (2 with handles, `markenkanal::plan`), this is the
                // second; `griffe` is an array of `HANDLE` of exactly the given size and lives until after `CreateProcessW` (the list
                // keeps only its address); each handle is an open pipe of this process checked by `griff_art` (a handle that is
                // not inheritable makes `CreateProcessW` fail, it never widens what is inherited).
                let gesetzt = unsafe {
                    UpdateProcThreadAttribute(
                        liste.as_mut_ptr().cast(),
                        0,
                        ATTRIBUT_GRIFFE,
                        griffe.as_ptr().cast(),
                        size_of_val(griffe.as_slice()),
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                    )
                };
                if gesetzt == 0 {
                    let fehler = io::Error::last_os_error();
                    // SAFETY: the list was initialised above and is deleted once.
                    unsafe { DeleteProcThreadAttributeList(liste.as_mut_ptr().cast()) };
                    return Err(io::Error::new(
                        fehler.kind(),
                        format!("Griffliste: {fehler}"),
                    ));
                }
            }
            start.liste = liste.as_mut_ptr().cast();
            start.start.cb = u32::try_from(size_of::<StartInfoEx>()).unwrap_or(0);
            flags |= EXTENDED_STARTUPINFO_PRESENT;
            _sid = Some(sid);
            _beschreibung = Some(beschreibung);
        }
        let mut info = ProzessInfo {
            prozess: std::ptr::null_mut(),
            faden: std::ptr::null_mut(),
            pid: 0,
            faden_id: 0,
        };
        // `bInheritHandles` only in the enclosure, where the list holds the handles (section 5 point 2 of the Nachtrag)
        let erben = mit_liste && plan.erben();
        let sicherheit: *const c_void = if attribute.beschreibung.is_null() {
            std::ptr::null()
        } else {
            (&raw const attribute).cast()
        };
        // SAFETY: `programm` and `zeile` end with NUL and `zeile` is writable; `start` has the layout of `STARTUPINFOEXW` with `cb` of
        // the form in use; the descriptor, the SID, the list and `griffe` live until after the call; a handle is inherited only in the
        // enclosure with a plan that says so, and then only the handles of the list (none but the read end of the channel, except
        // for the counter check of the test build); the environment and the folder are those of the starter; `info` lives for the call.
        let ok = unsafe {
            CreateProcessW(
                programm.as_ptr(),
                zeile.as_mut_ptr(),
                sicherheit,
                std::ptr::null(),
                i32::from(erben),
                flags,
                std::ptr::null(),
                std::ptr::null(),
                (&raw const start).cast(),
                &raw mut info,
            )
        };
        let fehler = io::Error::last_os_error();
        if mit_liste {
            // SAFETY: the list was initialised above and is deleted once, after the call that used it.
            unsafe { DeleteProcThreadAttributeList(liste.as_mut_ptr().cast()) };
        }
        if ok == 0 {
            return Err(io::Error::new(
                fehler.kind(),
                format!("CreateProcessW: {fehler}"),
            ));
        }
        Ok(Self {
            prozess: info.prozess,
            faden: info.faden,
            pid: info.pid,
        })
    }

    /// Lets the program run; `false` when `ResumeThread` fails ("the return value is (DWORD) -1"), then the program never ran.
    fn fortsetzen(&self, schalter: &Schalter) -> bool {
        let faden = if schalter.fortsetzen_scheitert {
            std::ptr::null_mut()
        } else {
            self.faden
        };
        // SAFETY: the thread handle of the program from `CreateProcessW`, open until drop, or null for the switch of the test build
        // (the call then fails).
        let vorher = unsafe { ResumeThread(faden) };
        if vorher == u32::MAX {
            diagnose("fortsetzen", &io::Error::last_os_error());
            return false;
        }
        true
    }

    /// Ends the program with `code` and waits for its end at most [`BEENDEN_FRIST_MS`]: `TerminateProcess` returns at once, and when
    /// it fails the program (suspended or not) stays in the clean-up job, which the service ends after the starter.
    fn beenden(&self, code: u32, schalter: &Schalter) {
        let prozess = if schalter.beenden_scheitert {
            std::ptr::null_mut()
        } else {
            self.prozess
        };
        // SAFETY: the process handle of the program from `CreateProcessW`, open until drop, or null for the switch of the test build
        // (the call then fails).
        if unsafe { TerminateProcess(prozess, code) } == 0 {
            diagnose("beenden", &io::Error::last_os_error());
        }
        // SAFETY: the process handle of the program from `CreateProcessW`, open until drop.
        unsafe { WaitForSingleObject(self.prozess, BEENDEN_FRIST_MS) };
    }

    /// Waits for the end of the program; its exit code.
    fn warten(&self) -> u32 {
        let mut code: u32 = 0;
        // SAFETY: the process handle of the program from `CreateProcessW`, open until drop; `code` lives for the call.
        unsafe {
            WaitForSingleObject(self.prozess, UNENDLICH);
            GetExitCodeProcess(self.prozess, &raw mut code);
        }
        code
    }
}

impl Drop for Angehalten {
    fn drop(&mut self) {
        // SAFETY: both handles came from `CreateProcessW`, belong to this value alone and are closed once.
        unsafe {
            CloseHandle(self.faden);
            CloseHandle(self.prozess);
        }
    }
}

/// Section 21a point 5: the starter waits up to [`JOB_FRIST`] until it is in the clean-up job of its session.
fn im_aufraeum_job_warten(dienst: u32) -> bool {
    let frist = Instant::now() + JOB_FRIST;
    loop {
        if im_aufraeum_job(Some(dienst)) {
            return true;
        }
        if Instant::now() > frist {
            return false;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// `true` when the innermost job of this process is a clean-up job of the service `dienst`: the process is in a job, the job ends its
/// processes when it closes, this process is in it and the service is not (the service never joins the job of a session, while a job
/// the starter inherited from the service holds the service too).
fn im_aufraeum_job(dienst: Option<u32>) -> bool {
    let mut drin: i32 = 0;
    // SAFETY: the pseudo handle of this process and a null job (any job); `drin` lives for the call.
    if unsafe { IsProcessInJob(GetCurrentProcess(), std::ptr::null_mut(), &raw mut drin) } == 0
        || drin == 0
    {
        return false;
    }
    let mut grenzen = JobGrenzenErweitert::default();
    // SAFETY: a null job is the innermost job of this process; `grenzen` has the layout of the class and its size is passed.
    let ok = unsafe {
        QueryInformationJobObject(
            std::ptr::null_mut(),
            JOB_OBJECT_EXTENDED_LIMIT_INFORMATION,
            (&raw mut grenzen).cast(),
            u32::try_from(size_of::<JobGrenzenErweitert>()).unwrap_or(0),
            std::ptr::null_mut(),
        )
    };
    if ok == 0 || grenzen.grundlage.flags & JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE == 0 {
        return false;
    }
    let Some(liste) = prozessliste(|puffer| {
        // SAFETY: a null job as above; `puffer` is as long as its size says and lives for the call.
        let ok = unsafe {
            QueryInformationJobObject(
                std::ptr::null_mut(),
                JOB_OBJECT_BASIC_PROCESS_ID_LIST,
                puffer.as_mut_ptr().cast(),
                u32::try_from(size_of_val(puffer)).unwrap_or(0),
                std::ptr::null_mut(),
            )
        };
        if ok != 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error().raw_os_error())
        }
    }) else {
        return false;
    };
    let Some(pids) = pids_der_liste(&liste) else {
        return false;
    };
    let eigen = usize::try_from(std::process::id()).unwrap_or(0);
    // the form `geerbt` knows no pid of the service: it checks only that its job holds it (Nachtrag 30.11.2026, point 4)
    let dienst = dienst.map(|d| usize::try_from(d).unwrap_or(0));
    pids.contains(&eigen) && dienst.is_none_or(|d| !pids.contains(&d))
}

/// The whole `JOBOBJECT_BASIC_PROCESS_ID_LIST` of a job through `abfrage`, one call of `QueryInformationJobObject` into the buffer
/// (`Err` with its error code when it fails). A cut list is a failed call with `ERROR_MORE_DATA` (measured, not documented) or, as
/// documented, a successful call with fewer ids in the list than processes assigned ([`pids_der_liste`]): both grow the buffer by four
/// and ask again, up to 262144 words. `None` for any other error and past that limit: never a part of the list.
fn prozessliste(
    mut abfrage: impl FnMut(&mut [usize]) -> Result<(), Option<i32>>,
) -> Option<Vec<usize>> {
    // two `u32` (assigned, in the list) in the first word, then one word per pid
    let mut liste = vec![0_usize; 64];
    loop {
        match abfrage(&mut liste) {
            Ok(()) if pids_der_liste(&liste).is_some() => return Some(liste),
            Ok(()) | Err(Some(ERROR_MORE_DATA)) => {}
            Err(_) => return None,
        }
        if liste.len() > 1 << 16 {
            return None;
        }
        liste.resize(liste.len() * 4, 0);
    }
}

/// The ids of a whole `JOBOBJECT_BASIC_PROCESS_ID_LIST` in `liste` (first word: `NumberOfAssignedProcesses` in the low and
/// `NumberOfProcessIdsInList` in the high `u32`, then one word per id); `None` when the list is cut, that is when it holds fewer ids
/// than processes assigned ("If this number is less than `NumberOfAssignedProcesses`, increase the size of the buffer", page
/// `JOBOBJECT_BASIC_PROCESS_ID_LIST`, member `NumberOfProcessIdsInList`), or when the buffer cannot hold the ids it names.
fn pids_der_liste(liste: &[usize]) -> Option<&[usize]> {
    let wort = *liste.first()?;
    let zugewiesen = wort & 0xFFFF_FFFF;
    let in_liste = wort >> 32;
    if in_liste < zugewiesen || in_liste >= liste.len() {
        return None;
    }
    Some(&liste[1..=in_liste])
}

/// One request at the control pipe `pipe` (contract `windows-einschluss`, `steuer`): a new connection, the pipe must belong to
/// `besitzer`, one line out, one line back within [`STEUER_FRIST`]. `None` when the pipe cannot be opened, belongs to another
/// account, gives no line in time or a line that is not JSON (fail closed: the caller takes `None` as a failure).
fn steuer(pipe: &str, besitzer: &[u8], anfrage: &serde_json::Value) -> Option<serde_json::Value> {
    serde_json::from_slice(&steuer_zeile(pipe, besitzer, anfrage).ok()?).ok()
}

/// The exchange of [`steuer`] up to the answer line (without its LF). [`SteuerFehler::Besitzer`] when the owner of the pipe is foreign
/// or cannot be read (with the number of the system for the latter); otherwise [`SteuerFehler::Austausch`], with the number when the
/// pipe cannot be opened (2 when the platform service does not run) or the line cannot be written, without one for no line in time,
/// the end of the connection or a line out of form.
fn steuer_zeile(
    pipe: &str,
    besitzer: &[u8],
    anfrage: &serde_json::Value,
) -> Result<Vec<u8>, SteuerFehler> {
    let frist = Instant::now() + STEUER_FRIST;
    let datei = loop {
        match OpenOptions::new()
            .read(true)
            .write(true)
            .security_qos_flags(SECURITY_IDENTIFICATION)
            .open(pipe)
        {
            Ok(d) => break d,
            Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY) && Instant::now() < frist => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) => {
                diagnose("pipe", &e);
                return Err(SteuerFehler::Austausch(os_nummer(&e)));
            }
        }
    };
    let gehoert = pipe_besitzer(&datei);
    if gehoert.as_deref().ok() != Some(besitzer) {
        let os = gehoert.as_ref().err().and_then(os_nummer);
        diagnose("pipe_besitzer", &gehoert.map(|b| b.len()));
        return Err(SteuerFehler::Besitzer(os));
    }
    let mut zeile = serde_json::to_vec(anfrage).map_err(|_| SteuerFehler::Austausch(None))?;
    zeile.push(b'\n');
    (&datei)
        .write_all(&zeile)
        .map_err(|e| SteuerFehler::Austausch(os_nummer(&e)))?;
    let (senden, empfangen) = std::sync::mpsc::channel();
    // the reading thread may block past the deadline; the starter does not wait for it
    std::thread::spawn(move || {
        let _ = senden.send(zeile_lesen(&datei));
    });
    empfangen
        .recv_timeout(frist.saturating_duration_since(Instant::now()))
        .ok()
        .flatten()
        .ok_or(SteuerFehler::Austausch(None))
}

/// One line up to its LF (without it), at most [`STEUER_ZEILE_MAX`] bytes; `None` at the end of the connection before the LF, past the
/// limit, or with bytes after the LF.
fn zeile_lesen(mut datei: &File) -> Option<Vec<u8>> {
    let mut aus = Vec::new();
    let mut stueck = [0_u8; 512];
    loop {
        let n = datei.read(&mut stueck).ok()?;
        if n == 0 {
            return None;
        }
        aus.extend_from_slice(&stueck[..n]);
        if let Some(i) = aus.iter().position(|b| *b == b'\n') {
            // the limit holds for the line itself, also when its LF comes in the same piece as its last bytes
            if i + 1 != aus.len() || i > STEUER_ZEILE_MAX {
                return None;
            }
            aus.truncate(i);
            return Some(aus);
        }
        if aus.len() > STEUER_ZEILE_MAX {
            return None;
        }
    }
}

/// `SE_KERNEL_OBJECT` of `GetSecurityInfo`.
const SE_KERNEL_OBJECT: i32 = 6;

/// The owner of the pipe of `datei` (its SID).
fn pipe_besitzer(datei: &File) -> io::Result<Vec<u8>> {
    let mut besitzer: *mut c_void = std::ptr::null_mut();
    let mut beschreibung: *mut c_void = std::ptr::null_mut();
    // SAFETY: valid handle with `READ_CONTROL` (`GENERIC_READ`); the out pointers live for the call; `beschreibung` is freed below and
    // `besitzer` points into it.
    let rc = unsafe {
        GetSecurityInfo(
            datei.as_raw_handle(),
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &raw mut besitzer,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &raw mut beschreibung,
        )
    };
    if rc != 0 {
        return Err(io::Error::from_raw_os_error(i32::try_from(rc).unwrap_or(0)));
    }
    let sid = sid_kopie(besitzer);
    // SAFETY: `beschreibung` came from `GetSecurityInfo` and is freed once; `sid` is a copy.
    unsafe { LocalFree(beschreibung) };
    sid.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "no owner"))
}

/// Section 21a point 5: once the starter of a session has ended, the clean-up job ends every process that is left in it. Under `ConPTY`
/// the carrier closes the pseudo console after the end of the starter and reports `Kindende` only when the output has ended; a program or
/// a witness that still holds the console could keep the output open, and the job would only close at `Kindende` (measured 29.11.2026:
/// under load a session ended by `Beenden` did not end in 30 s, in the fourth run of that case). Every process of the session ends with the starter, as at
/// `Kindende`, and `Beenden` thereby ends the clean-up job (Nachtrag 29.11.2026 to point 4, point 4 there).
pub(crate) fn jobs_nach_starterende(sitzungen: &mut [Sitzung]) {
    for s in sitzungen {
        // the handle is signalled only once the process is gone; `GetExitCodeProcess` gives the code already while `ExitProcess`
        // runs, and a job ended then would give the starter the code 1 instead of its own (measured 29.11.2026: 125 became 1)
        if let (Some(griff), Ok(Some(job))) = (s.kind.as_ref().and_then(Kind::prozess_griff), s.job.as_mut())
            && !job.beendet
            // SAFETY: the handle of the child that the carrier holds open while the session holds the carrier; a timeout of 0 never waits.
            && unsafe { WaitForSingleObject(griff.cast(), 0) } == 0
        {
            job.beenden();
        }
    }
}

/// Section 21a point 9: the job of the session of `kind` knows whether its agent runs in the enclosure (`kind.einschluss`).
// the caller in `dienst.rs` passes the field as it is (the rule of section 21 point 17 allows no method call there)
#[allow(clippy::ref_option)]
pub(crate) fn einschluss_merken(job: &mut JobStand, einschluss: &Option<Einschluss>) {
    if let Ok(Some(j)) = job {
        j.einschluss = einschluss.is_some();
    }
}

/// Section 21a point 9: the code of the end of a session. When its agent runs in the enclosure and the starter ended with 125, the
/// session ends with 125 and the reason `beendet_einschluss`, also after a valid line of `lauf`; otherwise `code` stays.
pub(crate) fn einschluss_ende(
    job: &JobStand,
    grund: &mut Option<String>,
    ereignis: &traeger::Ereignis,
    code: u32,
) -> u32 {
    let im_einschluss = matches!(job, Ok(Some(j)) if j.einschluss);
    match ereignis {
        traeger::Ereignis::Kindende { code: roh } if im_einschluss && *roh == CODE_EINSCHLUSS => {
            *grund = Some(GRUND_EINSCHLUSS.to_owned());
            CODE_EINSCHLUSS
        }
        _ => code,
    }
}

// ---- Moved here from the other modules (decision of 25.11.2026) -------------------------------------------------------
//
// The other modules of the crate hold no Windows logic: where Windows needs another body than Unix, the body stands here and the
// module only calls it behind `cfg(windows)` (the rule is checked by `tests/sys_regel.rs`). The mutation gate does not look into this
// file (`rust/.cargo/mutants.toml`); its cases run on the Windows test machine. Nothing below holds `unsafe`.

/// Windows (section 21a point 4): the state of the job of a session. `Ok(None)` for the room core, for a child that had ended before it
/// could join, and once the session has ended. `Err`: the child runs, but its job could not be made or the child could not join it;
/// the caller ends the child and refuses the start (fail closed).
pub(crate) type JobStand = Result<Option<Job>, ()>;

/// `LOAD_LIBRARY_SEARCH_SYSTEM32` of `SetDefaultDllDirectories`: a library loaded by its bare name comes from `System32` only.
const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x0000_0800;
/// The exit code when the search for libraries cannot be narrowed (contract, section 21e); the code of the shield at the start.
const DLL_SUCHE_CODE: i32 = 5;
/// The one line on stderr for that end.
const DLL_SUCHE_ZEILE: &[u8] = b"wb-dienst: DLL-Suche: nicht auf System32 beschraenkbar\n";

/// Contract, section 21e: the first step of the program under Windows. From here on a library that the process loads by its bare
/// name comes from `System32` only, never from the program folder, the working folder or a folder of `PATH` (`portable-pty` loads
/// `conpty.dll` by its bare name). `Some(5)` with one line on stderr when the call fails (fail closed); the program then ends
/// before anything else happens.
pub(crate) fn dll_suche_haerten() -> Option<i32> {
    // SAFETY: the call takes one flag word and changes only the search path of this process.
    let ok = unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) } != 0;
    dll_urteil(ok, &mut io::stderr())
}

/// The decision of [`dll_suche_haerten`] for the result `ok` of the call, with the line into `fehler`.
fn dll_urteil(ok: bool, fehler: &mut impl Write) -> Option<i32> {
    if ok {
        return None;
    }
    let _ = fehler.write_all(DLL_SUCHE_ZEILE);
    Some(DLL_SUCHE_CODE)
}

// ---- The fixed call `wb-dienst.exe --startdatei-der-person` (promise to the package, decision of the orchestrator, 16.12.2026) ----

/// `FA` in SDDL: `FILE_ALL_ACCESS`.
const PERSON_FA: u32 = 0x001F_01FF;
/// `FR` in SDDL: `FILE_GENERIC_READ`.
const PERSON_FR: u32 = 0x0012_0089;

/// The start file of the person: `<ProgramData>\agent-workbench\lauf\<SID>\kern.json`, `<SID>` in the form of
/// `ConvertSidToStringSidW` (capital `S`).
fn person_pfad(programmdaten: &Path, sid: &str) -> PathBuf {
    programmdaten
        .join("agent-workbench")
        .join("lauf")
        .join(sid)
        .join("kern.json")
}

/// Whether owner and list are exactly `O:BA` and `D:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;<person>)`: owner the administrators, a
/// protected list with these three allowing entries in this order, without a flag and without any other entry.
fn person_liste_genau(d: &winsys::Deskriptor, person: &winsys::Sid) -> bool {
    let eintrag = |maske: u32, sid: winsys::Sid| winsys::Ace {
        erlaubt: true,
        verboten: false,
        flags: 0,
        maske,
        sid,
    };
    d.besitzer == winsys::Sid::administratoren()
        && d.geschuetzt
        && d.eintraege
            == [
                eintrag(PERSON_FA, winsys::Sid::administratoren()),
                eintrag(PERSON_FA, winsys::Sid::system()),
                eintrag(PERSON_FR, person.clone()),
            ]
}

/// The fixed code of a start file of the person that is refused (exit code 2).
fn person_code(f: winsys::Fehler) -> &'static str {
    match f {
        winsys::Fehler::Fehlt => "person.fehlt",
        winsys::Fehler::Umgelenkt => "person.umgelenkt",
        winsys::Fehler::Art => "person.art",
        winsys::Fehler::Volume => "person.volume",
        winsys::Fehler::Fremd => "person.besitzer",
        winsys::Fehler::Offen => "person.liste",
        winsys::Fehler::Form => "person.form",
        _ => "person.nicht_lesbar",
    }
}

fn person_fehler(code: &str) -> StartFehler {
    StartFehler::neu(2, &format!("Startdatei der Person ungueltig: {code}"))
}

/// The path of the start file of the person, checked like `winsys::verwaltet_oeffnen` and then exactly: `<ProgramData>` from
/// `winsys::programmdaten` (never from the environment or an argument), the SID from `TokenUser` of the own token. No reparse point
/// on the way, owner the administrators, the protected list exactly as [`person_liste_genau`] says, read at the handle.
///
/// # Errors
/// Exit code 2 with a fixed code for every departure.
fn startdatei_der_person() -> Result<PathBuf, StartFehler> {
    let sid = winsys::eigene_sid().map_err(|_| person_fehler("person.sid"))?;
    let daten = winsys::programmdaten().map_err(|_| person_fehler("person.programmdaten"))?;
    let pfad = person_pfad(&daten, &sid.text());
    let griff = winsys::verwaltet_oeffnen(&pfad, winsys::Art::Datei, &sid)
        .map_err(|f| person_fehler(person_code(f)))?;
    let d = winsys::deskriptor(&griff).map_err(|f| person_fehler(person_code(f)))?;
    if !person_liste_genau(&d, &sid) {
        return Err(person_fehler("person.liste"));
    }
    Ok(pfad)
}

/// `wb-dienst.exe --startdatei-der-person` alone: the DLL search first as in `programm`, then the start file of the person, then
/// the start of `programm` with exactly that path. An error ends with its exit code and one line.
pub(crate) fn person_aufruf() -> i32 {
    if let Some(code) = dll_suche_haerten() {
        return code;
    }
    match startdatei_der_person() {
        Ok(pfad) => crate::programm(&[pfad.into_os_string()]),
        Err(f) => {
            let _ = writeln!(io::stderr(), "{f}");
            f.code
        }
    }
}

/// The fixed call (`windows/person_tests.rs`).
#[cfg(test)]
mod person_tests;

// ---- A missing settings file under Windows (contract `dienst`, Nachtrag 03.12.2026 point 2c; decision of the orchestrator,
// 16.12.2026) ----

/// The bound of `vorgabe.json`, the same as for the settings file (DI12 point 3).
const VORGABE_MAX: usize = 65_536;

/// The line of the log when the service made the settings file, without path and content.
const EINSTELLUNGEN_ANGELEGT: &[u8] = b"wb-dienst: einstellungen_angelegt\n";

/// Writes [`EINSTELLUNGEN_ANGELEGT`] to stderr, the log of the service.
fn einstellungen_angelegt_melden() {
    let _ = io::stderr().write_all(EINSTELLUNGEN_ANGELEGT);
}

/// The line of point 6 under Windows (decision of the orchestrator, 16.12.2026): the route `lokal` of the settings file was brought
/// to the default; without values and without path. Written outside the module `arbeitskopie` for the same reason as
/// [`EINSTELLUNGEN_ANGELEGT`].
const ROUTE_NACHGEZOGEN: &[u8] = b"wb-dienst: einstellungen_route_nachgezogen\n";

/// Writes [`ROUTE_NACHGEZOGEN`] to stderr, the log of the service.
fn route_nachgezogen_melden() {
    let _ = io::stderr().write_all(ROUTE_NACHGEZOGEN);
}

/// The bytes of `vorgabe.json` of the person: `<ProgramData>\agent-workbench\lauf\<SID>\vorgabe.json` beside `kern.json`
/// ([`person_pfad`]), read by [`verwaltet_lesen`].
///
/// # Errors
/// `crate::arbeitskopie::VORGABE_UNLESBAR`.
fn vorgabe_der_person() -> Result<Vec<u8>, &'static str> {
    let sid = winsys::eigene_sid().map_err(|_| crate::arbeitskopie::VORGABE_UNLESBAR)?;
    let daten = winsys::programmdaten().map_err(|_| crate::arbeitskopie::VORGABE_UNLESBAR)?;
    verwaltet_lesen(
        &person_pfad(&daten, &sid.text()).with_file_name("vorgabe.json"),
        &sid,
    )
}

/// The bytes of the file `pfad` that the administrators keep and the person `person` only reads, opened and checked with
/// `winsys::verwaltet_oeffnen` (no reparse point on the way, owner the administrators or `SYSTEM`, a protected list in which the
/// person only reads, judged at the handle) and read from that handle, at most [`VORGABE_MAX`] bytes.
///
/// # Errors
/// `crate::arbeitskopie::VORGABE_UNLESBAR` for every refusal, an error of reading and a longer file.
fn verwaltet_lesen(pfad: &Path, person: &winsys::Sid) -> Result<Vec<u8>, &'static str> {
    let griff = winsys::verwaltet_oeffnen(pfad, winsys::Art::Datei, person)
        .map_err(|_| crate::arbeitskopie::VORGABE_UNLESBAR)?;
    let mut roh = Vec::new();
    (&griff)
        .take(VORGABE_MAX as u64 + 1)
        .read_to_end(&mut roh)
        .map_err(|_| crate::arbeitskopie::VORGABE_UNLESBAR)?;
    if roh.len() > VORGABE_MAX {
        return Err(crate::arbeitskopie::VORGABE_UNLESBAR);
    }
    Ok(roh)
}

// ---- The data folders of the person under Windows (decision of the orchestrator, 16.12.2026) --------------------------------
//
// After a fresh installation the data folders of `lauf.json` are missing, and `werkbank-lauf` ended with 78. The service makes the
// missing ones at its start, as the person, before the settings file. Each folder gets the list its reader asks for; every reader in
// `lauf` and in the service takes a folder of the own user alone (`winsys::eigen_anlegen` with `Art::Ordner`), see the table in the
// contract. Under Linux postinst makes them.

/// The keys of the data folders in `lauf.json`, in the order they are made.
const DATENORDNER: [&str; 6] = [
    "vault",
    "zustand",
    "laufzeit",
    "sitzungen",
    "gespraeche",
    "heim",
];

/// The line of the log when at least one data folder was made; without paths.
const DATENORDNER_ANGELEGT: &[u8] = b"wb-dienst: datenordner_angelegt\n";

/// The paths of the data folders in the text of `lauf.json`. `None` when the text is no object or a key has no text; `lauf`
/// refuses such a file itself (78), and the service makes nothing.
fn datenordner_pfade(roh: &[u8]) -> Option<Vec<PathBuf>> {
    let wert: serde_json::Value = serde_json::from_slice(roh).ok()?;
    DATENORDNER
        .iter()
        .map(|k| wert.get(*k)?.as_str().map(PathBuf::from))
        .collect()
}

/// The common parent of the data folders below `LocalAppData`: `<profile>\AppData\Local\agent-workbench` of the own profile
/// (`winsys::profilordner`, never the environment).
fn datenordner_eltern() -> Option<PathBuf> {
    let profil = winsys::profilordner().ok()?;
    Some(profil.join(r"AppData\Local").join("agent-workbench"))
}

/// One folder: missing (`NotFound` without following a link) is made with `winsys::eigen_anlegen` (`Art::Ordner`: the own user as
/// owner, a protected list of the own user alone with `(OI)(CI)`); a plain folder that is there stays as it is, whatever its list
/// (the reader refuses a wrong one, fail closed). Every other state (a reparse point, a file, another error) is
/// `crate::arbeitskopie::DATENORDNER_UNSICHER`, and nothing is made. `Ok(true)`: made.
fn datenordner_sichern(pfad: &Path) -> Result<bool, &'static str> {
    use std::os::windows::fs::MetadataExt;
    const REPARSE: u32 = 0x400;
    match std::fs::symlink_metadata(pfad) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            winsys::eigen_anlegen(pfad, winsys::Art::Ordner)
                .map(|_| true)
                .map_err(|_| crate::arbeitskopie::DATENORDNER_UNSICHER)
        }
        Ok(m) if m.is_dir() && m.file_attributes() & REPARSE == 0 => Ok(false),
        _ => Err(crate::arbeitskopie::DATENORDNER_UNSICHER),
    }
}

/// The data folders `pfade`, and first their common parent `eltern` when one of them lies directly below it. One line
/// [`DATENORDNER_ANGELEGT`] when one was made. `Ok(true)`: at least one was made.
///
/// # Errors
/// `crate::arbeitskopie::DATENORDNER_UNSICHER` at the first folder that is neither there as a plain folder nor can be made; the
/// folders before it stay.
fn datenordner_anlegen_in(pfade: &[PathBuf], eltern: Option<&Path>) -> Result<bool, &'static str> {
    let mut angelegt = false;
    if let Some(e) = eltern
        && pfade.iter().any(|p| p.parent() == Some(e))
    {
        angelegt |= datenordner_sichern(e)?;
    }
    for p in pfade {
        angelegt |= datenordner_sichern(p)?;
    }
    if angelegt {
        let _ = io::stderr().write_all(DATENORDNER_ANGELEGT);
    }
    Ok(angelegt)
}

/// The data folders of the person from `lauf.json` beside `vorgabe.json` (`<ProgramData>\agent-workbench\lauf\<SID>\lauf.json`,
/// read as `vorgabe.json` with [`verwaltet_lesen`]). An unreadable `lauf.json` makes nothing and is no error here: `lauf` refuses
/// it at the start with 78, as today.
///
/// # Errors
/// `crate::arbeitskopie::DATENORDNER_UNSICHER` ([`datenordner_anlegen_in`]).
fn datenordner_der_person() -> Result<bool, &'static str> {
    let (Ok(sid), Ok(daten)) = (winsys::eigene_sid(), winsys::programmdaten()) else {
        return Ok(false);
    };
    let pfad = person_pfad(&daten, &sid.text()).with_file_name("lauf.json");
    let Some(pfade) = verwaltet_lesen(&pfad, &sid)
        .ok()
        .and_then(|roh| datenordner_pfade(&roh))
    else {
        return Ok(false);
    };
    datenordner_anlegen_in(&pfade, datenordner_eltern().as_deref())
}

#[cfg(test)]
mod datenordner_tests;

/// The room of [`system_windows_ordner`] in UTF-16 units (`MAX_PATH`).
const WINDOWS_ORDNER_MAX: usize = 260;

/// The Windows folder of the system (`GetSystemWindowsDirectoryW`, the same folder on a terminal server for every user), or `None`
/// when the call fails, the folder does not fit or is no valid UTF-16.
fn system_windows_ordner() -> Option<String> {
    let mut puffer = [0_u16; WINDOWS_ORDNER_MAX];
    let groesse = u32::try_from(puffer.len()).ok()?;
    // SAFETY: `puffer` is a valid, writable array of `groesse` units that lives for the call, and `groesse` is its length; the call
    // writes at most that many units and returns the count written without the final 0, the size it needs (more than the room) or 0
    // on an error. Only the units below the count are read.
    let n = unsafe { GetSystemWindowsDirectoryW(puffer.as_mut_ptr(), groesse) };
    let n = usize::try_from(n)
        .ok()
        .filter(|n| (1..WINDOWS_ORDNER_MAX).contains(n))?;
    String::from_utf16(&puffer[..n]).ok()
}

/// Nachtrag 21g (decision of the orchestrator, 12.12.2026): the environment `env` of a child (`lauf.env` or `kind.env`) names the
/// Windows folder of the system as `SystemRoot`. Winsock loads the DLLs of its providers by `SystemRoot`; without it a child cannot
/// open a socket (`WSAEPROVIDERFAILEDINIT`). The service sets nothing into the environment, so it refuses a start before the child
/// instead ([`systemroot_urteil`] with the folder of the system).
pub(crate) fn systemroot_gut(env: &[(String, String)]) -> bool {
    systemroot_urteil(env, system_windows_ordner().as_deref())
}

/// The check of [`systemroot_gut`] against the folder `system`: exactly one name of `env` is `SystemRoot` without regard to case
/// (two names that differ only in case are refused: the system would take one of them), and value and folder are the same without
/// regard to case and without one `\` or `/` at the end (an empty value never is: the folder is never empty, [`system_windows_ordner`]).
/// Without a folder (`None`) nothing is good.
fn systemroot_urteil(env: &[(String, String)], system: Option<&str>) -> bool {
    let Some(system) = system else {
        return false;
    };
    let mut werte = env
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case("SystemRoot"))
        .map(|(_, wert)| wert.as_str());
    let (Some(wert), None) = (werte.next(), werte.next()) else {
        return false;
    };
    let ohne_ende = |s: &str| {
        s.strip_suffix(['\\', '/'])
            .map_or_else(|| s.to_uppercase(), str::to_uppercase)
    };
    ohne_ende(wert) == ohne_ende(system)
}

#[cfg(test)]
mod systemroot_tests {
    use super::{system_windows_ordner, systemroot_gut, systemroot_urteil};

    fn env(paare: &[(&str, &str)]) -> Vec<(String, String)> {
        paare
            .iter()
            .map(|(n, w)| ((*n).to_owned(), (*w).to_owned()))
            .collect()
    }

    /// Nachtrag 21g, the cases against a fixed folder: missing, empty, another folder, the same name on another drive and two names
    /// that differ only in case are refused; another case, a separator at the end and the plain value are good.
    #[test]
    fn systemroot_gegen_einen_festen_ordner() {
        let system = Some("C:\\Windows");
        for (fall, e) in [
            ("missing", env(&[("PATH", "C:\\Windows")])),
            ("empty", env(&[("SystemRoot", "")])),
            ("another folder", env(&[("SystemRoot", "C:\\Temp")])),
            ("another drive", env(&[("SystemRoot", "D:\\Windows")])),
            ("a longer name", env(&[("SystemRoot", "C:\\Windows2")])),
            (
                "two separators at the end",
                env(&[("SystemRoot", "C:\\Windows\\\\")]),
            ),
            (
                "two names in two cases",
                env(&[("SystemRoot", "C:\\Windows"), ("SYSTEMROOT", "C:\\Windows")]),
            ),
        ] {
            assert!(!systemroot_urteil(&e, system), "refused: {fall}");
        }
        for (fall, e) in [
            ("plain", env(&[("SystemRoot", "C:\\Windows")])),
            ("case of the value", env(&[("SystemRoot", "c:\\WINDOWS")])),
            ("case of the name", env(&[("systemroot", "C:\\Windows")])),
            (
                "backslash at the end",
                env(&[("SystemRoot", "C:\\Windows\\")]),
            ),
            ("slash at the end", env(&[("SystemRoot", "C:\\Windows/")])),
            (
                "beside other names",
                env(&[("A", "1"), ("SystemRoot", "C:\\Windows"), ("Z", "2")]),
            ),
        ] {
            assert!(systemroot_urteil(&e, system), "good: {fall}");
        }
        assert!(
            systemroot_urteil(
                &env(&[("SystemRoot", "C:\\Windows")]),
                Some("C:\\Windows\\")
            ),
            "a separator at the end of the folder"
        );
        assert!(
            !systemroot_urteil(&env(&[("SystemRoot", "C:\\Windows")]), None),
            "without the folder of the system nothing is good"
        );
    }

    /// The folder of the system: a path with a drive, and the check takes it as it is, in other case and with `\` at the end; the
    /// same name on another drive is refused.
    #[test]
    fn systemroot_gegen_den_ordner_des_systems() {
        let ordner = system_windows_ordner().expect("the folder of the system");
        assert_eq!(
            ordner.as_bytes().get(1..3),
            Some(&b":\\"[..]),
            "a drive: {ordner}"
        );
        assert!(systemroot_gut(&env(&[("SystemRoot", &ordner)])), "{ordner}");
        assert!(systemroot_gut(&env(&[(
            "SystemRoot",
            &ordner.to_lowercase()
        )])));
        assert!(systemroot_gut(&env(&[(
            "SystemRoot",
            &format!("{ordner}\\")
        )])));
        let laufwerk = if ordner.starts_with(['Z', 'z']) {
            'Y'
        } else {
            'Z'
        };
        let anderes = format!("{laufwerk}{}", &ordner[1..]);
        assert!(
            !systemroot_gut(&env(&[("SystemRoot", &anderes)])),
            "{anderes}"
        );
        assert!(!systemroot_gut(&env(&[("SystemRoot", "")])));
        assert!(!systemroot_gut(&[]));
    }
}

/// The behaviour of section 16 point 10 for the result `urteil` of the core image step of `winsys`: nothing, or the one line of
/// [`winsys::Kernabbildfehler::zeile`] for `wb-dienst` into `fehler` and exit code 5 (fail closed). The line and the code are those
/// of every program that holds a secret.
fn kernabbild_meldung(
    urteil: Result<(), winsys::Kernabbildfehler>,
    fehler: &mut impl Write,
) -> Option<i32> {
    let grund = urteil.err()?;
    let _ = fehler.write_all(grund.zeile("wb-dienst").as_bytes());
    Some(i32::from(winsys::KERNABBILD_EXIT))
}

/// Section 16 under Windows (Nachtrag 01.12.2026, decision of the orchestrator E5): the first step of the service after the call
/// check. The delivered build calls exactly [`winsys::kernabbild_abschirmen`]: `WerAddExcludedApplication` with the file name of
/// the own program and `bAllUsers = FALSE` (the key of the person, no administrator; `wer.dll` from `System32` only), then the start
/// check of the key `LocalDumps` of the own program with `DumpCount` 0 (decision of the orchestrator, 01.12.2026). `Some(5)` with
/// one line on stderr on a refusal (fail closed).
#[cfg(not(feature = "pruefbau"))]
pub(crate) fn kernabbild_abschirmen() -> Option<i32> {
    kernabbild_meldung(winsys::kernabbild_abschirmen(), &mut io::stderr())
}

/// Section 16 under Windows in the test build: without a switch the same call as the delivered build. The variable
/// `WB_PRUEF_KERNABBILD` may skip the exclusion (`ohne_ausschluss`) or the start check of the key (`ohne_schluessel_pruefung`); then
/// the parts of `winsys` run one by one ([`winsys::wer_ausschliessen`], [`winsys::localdumps_lesen`] with
/// [`winsys::dumpcount_urteil`]). It may set up the canary of [`kernabbild_messbau`] and end the process with an access fault right
/// after (`absturz`), for the measurement of section 16 under Windows.
#[cfg(feature = "pruefbau")]
pub(crate) fn kernabbild_abschirmen() -> Option<i32> {
    let liste = std::env::var("WB_PRUEF_KERNABBILD").unwrap_or_default();
    let an = |name: &str| liste.split(',').any(|x| x == name);
    let schritt = match (an("ohne_ausschluss"), an("ohne_schluessel_pruefung")) {
        (false, false) => winsys::kernabbild_abschirmen(),
        (ohne_ausschluss, ohne_schluessel) => {
            if !ohne_ausschluss && !winsys::wer_ausschliessen() {
                Err(winsys::Kernabbildfehler::WerAusschluss)
            } else if ohne_schluessel {
                Ok(())
            } else {
                winsys::dumpcount_urteil(winsys::localdumps_lesen())
            }
        }
    };
    let urteil = kernabbild_meldung(schritt, &mut io::stderr());
    kernabbild_messbau(&an);
    if urteil.is_none() && an("absturz") {
        // SAFETY: deliberately invalid: the test build reads the address 16, which is never mapped, and ends with an access fault, so
        // that Windows Error Reporting sees a crash of this program. Only with the variable of the test build.
        let _ = unsafe { std::ptr::with_exposed_provenance::<u8>(16).read_volatile() };
    }
    urteil
}

/// Test build only (measurement of section 16 under Windows, decision of the orchestrator, 01.12.2026): the fixed value whose bytes,
/// each with `0xA5`, form the canary. The canary is made at run time, so the program file holds only this raw form.
#[cfg(feature = "pruefbau")]
const KANARIE_ROH: &[u8; 32] = b"WB-KANARIE-01.12.2026-MESSBAU-K1";

/// Test build only: the part `kanarie` of `WB_PRUEF_KERNABBILD` for the measurement of section 16 under Windows: the canary
/// (32 bytes) on the heap of the process, where the service keeps its keys, and one line `wb-dienst: messbau: ...` with its address.
/// (`WerRegisterExcludedMemoryBlock` was measured with it on 01.12.2026 and is not built, decision of the orchestrator.)
#[cfg(feature = "pruefbau")]
fn kernabbild_messbau(an: &dyn Fn(&str) -> bool) {
    let mut fehler = io::stderr();
    if !an("kanarie") {
        return;
    }
    let maske = std::hint::black_box(0xA5_u8);
    // the canary comes into being in its block on the heap, never as a copy on the stack (a copy there would stay in an image)
    let block: &'static mut [u8; 32] = Box::leak(Box::new(*KANARIE_ROH));
    for b in block.iter_mut() {
        *b ^= maske;
    }
    let kanarie: &'static [u8; 32] = block;
    let _ = writeln!(
        fehler,
        "wb-dienst: messbau: kanarie adresse=0x{:x}",
        kanarie.as_ptr().addr()
    );
}

/// Windows: no number of the user (the owner is a SID, see [`eigene_sid`]).
pub(crate) fn euid() -> u32 {
    0
}

/// Windows has no device and inode in `Metadata` of `std` (section 21): two files never count as the same, so no pid file is read
/// and no signal goes out (as there is no signal under Windows anyway).
pub(crate) fn gleiche_datei(_a: &Metadata, _b: &Metadata) -> bool {
    false
}

/// Windows: no process group and no signal (section 21).
pub(crate) fn gruppe_beenden(_pid: u32) -> bool {
    false
}

/// 16 bytes of the random of the system under Windows: `ProcessPrng` through `getrandom` (the name of a new agent, `git_feld.rs`).
/// `None` when the source fails.
pub(crate) fn zufall_16() -> Option<[u8; 16]> {
    let mut b = [0_u8; 16];
    getrandom::fill(&mut b).ok()?;
    Some(b)
}

/// Windows: the nanoseconds of a wait are an `i32` in `rustix` (below 10^9, so they fit).
pub(crate) fn nanosekunden(frist: Duration) -> i32 {
    i32::try_from(frist.subsec_nanos()).unwrap_or(0)
}

/// The check of the program of the child (DI8): Windows has no execute bit, so a file is a program (section 21). Always `Some`; the
/// match behind the call in `kind_vorpruefen` is the Unix check and is not reached.
// the caller in `sitzung.rs` takes `Some` as the verdict and falls through to the Unix match on `None`; Windows always has a verdict
#[allow(clippy::unnecessary_wraps)]
pub(crate) fn programm_urteil(programm: &str) -> Option<Result<(), StartFehler>> {
    let kein_kind =
        |text: &str| StartFehler::neu(4, &format!("Kind laesst sich nicht starten: {text}"));
    Some(match std::fs::metadata(programm) {
        Ok(m) if m.is_file() => Ok(()),
        Ok(_) => Err(kein_kind("Programm nicht ausfuehrbar")),
        Err(_) => Err(kein_kind("Programm fehlt")),
    })
}

/// The job of a new child. `Ok(None)`: the child had ended before it could join, so no process of it is left to hold (the session
/// runs without a job and reports the end as usual). `Err`: the job could not be made or set, or a running child could not join.
fn job_fuer(kind: &mut Kind) -> JobStand {
    let job = Job::neu().map_err(drop)?;
    // test build: the carrier reads (and answers the prelude of `ConPTY`, so the starter runs) for the delay before the child joins
    #[cfg(feature = "pruefbau")]
    {
        let ende =
            Instant::now() + Duration::from_millis(JOB_VERZOEGERN.with(std::cell::Cell::get));
        while Instant::now() < ende {
            let _ = kind.lies(Duration::from_millis(10));
        }
    }
    let griff = kind.prozess_griff().ok_or(())?;
    match job.aufnehmen(griff) {
        Ok(()) => Ok(Some(job)),
        Err(_) if kind.prozess_beendet() => Ok(None),
        Err(_) => Err(()),
    }
}

/// The child of a new session joins its job right after its start (section 21a point 4); the room core has no child and no job.
pub(crate) fn kind_mit_job(kind: Option<Kind>) -> (Option<Kind>, JobStand) {
    let mut kind = kind;
    let job = kind.as_mut().map_or(Ok(None), job_fuer);
    (kind, job)
}

/// The end of the session closes the job: it ends what the child left behind (the counterpart of the orphans of section 17).
pub(crate) fn job_schliessen(job: &mut JobStand) {
    *job = Ok(None);
}

/// `Beenden` (section 21): the carrier ends a child that is still there at once (`TerminateProcess`, code 129).
pub(crate) fn kind_beenden(kind: &mut Option<Kind>) {
    if let Some(kind) = kind.as_mut().filter(|k| !k.ist_zu_ende()) {
        let _ = kind.beenden();
    }
}

/// The moment of SIGKILL of the Unix form: once more through the carrier (it does nothing to a child that has ended).
pub(crate) fn kind_nochmal_beenden(kind: &mut Option<Kind>) {
    if let Some(kind) = kind.as_mut() {
        let _ = kind.beenden();
    }
}

/// Ends children (DI8, section 21): the carrier ends every running child at once.
pub(crate) fn kinder_beenden(kinder: &mut [Kind]) {
    for kind in kinder.iter_mut().filter(|k| !k.ist_zu_ende()) {
        let _ = kind.beenden();
    }
}

/// The session of `kind` at the start of the service. A child without a job is a start error (section 21a point 4, fail closed; DI8:
/// exit code 4): the child is ended and nothing stays.
pub(crate) fn mit_job(sitzung: Sitzung) -> Result<Sitzung, StartFehler> {
    if sitzung.job.is_err() {
        start_verwerfen(Dienst::kinder_nehmen(&mut [sitzung]));
        return Err(StartFehler::neu(
            4,
            "Kind laesst sich nicht starten: kein Job-Objekt",
        ));
    }
    Ok(sitzung)
}

/// The new session of `Starten` (section 21a point 4, fail closed). A child without a job is ended and the folder of the session
/// removed; then `None`, and the caller refuses the start (`programm_nicht_startbar`). Otherwise the session itself.
pub(crate) fn sitzung_mit_job(dienst: &mut Dienst, sitzung: Sitzung) -> Option<Sitzung> {
    if sitzung.job.is_ok() {
        return Some(sitzung);
    }
    let mut sitzung = sitzung;
    let kennung = sitzung.sid.clone().unwrap_or_default();
    for sid in kinder_verwerfen(Dienst::kinder_nehmen(std::slice::from_mut(&mut sitzung))) {
        dienst.waisen.jagen(sid, Instant::now());
    }
    drop(sitzung);
    crate::loeschen::sitzung_entfernen(dienst.wurzel.as_fd(), &kennung);
    None
}

/// The caught console events: the flag that the handler of `SIGINT`, `SIGTERM` and `SIGBREAK` sets.
pub struct Signale(Arc<AtomicBool>);

/// Catches `SIGINT` (`CTRL_C_EVENT`), `SIGBREAK` (`CTRL_BREAK_EVENT`) and `SIGTERM` (only raised inside the process) with the safe
/// API of `signal-hook` (Nachtrag 25.11.2026, contract section 21).
///
/// # Errors
/// The error of the system when a handler cannot be set.
pub fn signale_anmelden() -> io::Result<Signale> {
    use signal_hook::consts::{SIGBREAK, SIGINT, SIGTERM};
    let flagge = Arc::new(AtomicBool::new(false));
    for s in [SIGINT, SIGTERM, SIGBREAK] {
        signal_hook::flag::register(s, Arc::clone(&flagge))?;
    }
    Ok(Signale(flagge))
}

/// The loop until one of the console events `CTRL_C_EVENT` or `CTRL_BREAK_EVENT` comes (`SIGINT` and `SIGBREAK` of the C runtime,
/// which stand for SIGINT and SIGTERM); then the same end as under Unix. A thread looks at the flag of the handler every 5 ms and
/// calls [`crate::Anhalter::anhalten`].
pub(crate) fn laufen(dienst: &mut Dienst, signale: Signale) -> i32 {
    let anhalter = dienst.anhalter();
    let fertig = Arc::new(AtomicBool::new(false));
    let fertig_faden = Arc::clone(&fertig);
    let faden = std::thread::spawn(move || {
        while !fertig_faden.load(Ordering::SeqCst) {
            if signale.0.load(Ordering::SeqCst) {
                anhalter.anhalten();
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    });
    let code = dienst.schleife();
    fertig.store(true, Ordering::SeqCst);
    let _ = faden.join();
    code
}

/// The same socket of the report as `AF_UNIX` with the protected list of the own user alone (the counterpart of 0600) before `listen`;
/// the peer is checked by its process (`SIO_AF_UNIX_GETPEERPID`), the list keeps other users out.
///
/// # Errors
/// The path is longer than `SOCKET_PFAD_MAX` bytes, or the socket cannot be made, bound, set or listened on.
pub(crate) fn meldung_binden(pfad: &Path) -> Result<Meldung, ()> {
    if pfad.as_os_str().len() > SOCKET_PFAD_MAX {
        return Err(());
    }
    let hoerer = socket_binden_pfad(pfad).map_err(|_| ())?;
    Ok(Meldung {
        hoerer: Some(hoerer),
        strom: None,
        verbunden: false,
        puffer: Vec::new(),
        pid: 0,
        euid: 0,
    })
}

/// The process of the peer must be the child of the session or a process that came into its clean-up job (section 21a point 5: the
/// child is the starter, the program that reports is its child); the user is checked by the list of the socket (only the own user may
/// connect). A failed query refuses the connection (fail closed).
pub(crate) fn gegenseite_gut(strom: &UnixStream, pid: u32, euid: u32) -> bool {
    let _ = euid;
    strom
        .peer_pid()
        .is_ok_and(|p| p == pid || im_job_der_sitzung(pid, p))
}

/// The same steps as under Unix with access lists. The folder must be a folder of the own user whose protected list allows only it and
/// `SYSTEM` (0700), the file a file of the own user whose protected list allows only it (0600); a reparse point is never followed. A
/// missing folder or file gives no markers.
///
/// # Errors
/// Exit code 2 with the same grounds as under Unix.
pub(crate) fn marker_lesen(
    pfad: &str,
    ordner: Option<&str>,
) -> Result<Option<start::Marker>, StartFehler> {
    let p = Path::new(pfad);
    let (Some(eltern), Some(name)) = (p.parent(), p.file_name().and_then(|n| n.to_str())) else {
        return Err(ungueltig("pfad"));
    };
    if !crate::loeschen::name_gut(name) {
        return Err(ungueltig("pfad"));
    }
    let _eltern = match eigen_oeffnen(eltern, true, false) {
        Ok(g) => g,
        Err(Eigen::Fehlt) => return Ok(None),
        Err(Eigen::Fremd) => return Err(ungueltig("ordner_eigentuemer")),
        Err(Eigen::Offen) => return Err(ungueltig("ordner_modus")),
        Err(_) => return Err(ungueltig("ordner")),
    };
    let datei = match eigen_oeffnen(p, false, true) {
        Ok(g) => g,
        Err(Eigen::Fehlt) => return Ok(None),
        Err(Eigen::Link) => return Err(ungueltig("datei_verknuepfung")),
        Err(Eigen::Art) => return Err(ungueltig("datei_art")),
        Err(Eigen::Fremd) => return Err(ungueltig("datei_eigentuemer")),
        Err(Eigen::Offen) => return Err(ungueltig("datei_modus")),
        Err(Eigen::Unlesbar) => return Err(ungueltig("datei_unlesbar")),
    };
    let mut roh = Vec::new();
    datei
        .take(DATEI_MAX as u64 + 1)
        .read_to_end(&mut roh)
        .map_err(|_| ungueltig("datei_unlesbar"))?;
    if roh.len() > DATEI_MAX {
        return Err(ungueltig("zu_gross"));
    }
    inhalt_lesen(&roh, ordner)
}

/// DI12 point 15b (section 21): nothing to remove. `werkbank-lauf` runs steps 0 to 2 only under Windows (`rust/crates/lauf/src/lib.rs`)
/// and never makes the socket folder `<laufzeit>/s-<n>` of step 7, so an entry there was not made by a session; it keeps the number taken.
pub(crate) fn alter_socketordner_raeumen(_lauf: &Lauf, _n: usize) -> bool {
    false
}

/// DI12 point 15a (section 21): the same rule as under Unix. The folder `lauf.ziellisten` must be a folder of the own user (no reparse
/// point); only a file of the own user (no reparse point, no folder) is removed. As under Unix the owner counts, not the list. The
/// removal goes by the path (`DeleteFileW` removes a reparse point itself, never its target).
pub(crate) fn alte_zielliste_raeumen(lauf: &Lauf, n: usize) -> bool {
    let Some(ordner) = lauf.ziellisten.as_deref() else {
        return false;
    };
    let liste = Path::new(ordner).join(zielliste_name(n));
    let andere_frei = eintraege_der_nummer(lauf, n)
        .iter()
        .filter(|p| **p != liste)
        .all(|p| matches!(std::fs::symlink_metadata(p), Err(e) if e.kind() == io::ErrorKind::NotFound));
    if !andere_frei || !eigen_besitz(Path::new(ordner), true) {
        return false;
    }
    let eigene_datei = eigen_besitz(&liste, false);
    eigene_datei && std::fs::remove_file(&liste).is_ok()
}

/// The folder `<ordner>/<kennung>` with `start.json` that holds the start structure with `sitzung` set, with access lists: the folder
/// new, with the protected list of the own user (0700), `start.json` new (`CREATE_NEW`) with the protected list of the own user
/// (0600). A folder that exists is never replaced or deleted; a folder this call made and could not fill is removed again. The
/// content is that of Unix (`crate::starten::startdatei_inhalt`): for `Fortsetzen` and `Wiederbeleben` with the old key in
/// `fortsetzung_von` (DI-L3 point 2); a request of version 1 with an old key makes nothing.
///
/// # Errors
/// The folder exists, cannot be made, or the file cannot be written; the start structure cannot carry `fortsetzung_von`.
pub(crate) fn ordner_anlegen(
    ordner: &Path,
    wurzel: BorrowedFd<'_>,
    kennung: &str,
    start: &Startanfrage,
    marker: Option<&start::Marker>,
    fortsetzung_von: Option<&str>,
    git: Option<&crate::git_feld::GitFeld>,
) -> Result<(PathBuf, PathBuf), ()> {
    let inhalt =
        crate::starten::startdatei_inhalt_git(start, kennung, marker, fortsetzung_von, git)
            .ok_or(())?;
    let sitzung = ordner.join(kennung);
    ordner_anlegen_eigen(&sitzung).map_err(|_| ())?;
    let datei = sitzung.join("start.json");
    if datei_anlegen_eigen(&datei, &inhalt).is_ok() {
        Ok((sitzung, datei))
    } else {
        crate::loeschen::sitzung_entfernen(wurzel, kennung);
        Err(())
    }
}

/// DI12 point 15a (section 21b): the folder of the entry `pfad` must grant the own user the right to look into it (the counterpart
/// of the search bit). A folder that is missing leaves the entry free, as under Unix; any other error refuses the start.
///
/// # Errors
/// The folder cannot be looked into for another reason than that it is missing.
pub(crate) fn eintrag_durchsuchbar(pfad: &Path) -> Result<(), ()> {
    if let Some(ordner) = pfad.parent() {
        match ordner_durchsuchbar(ordner) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(()),
            _ => {}
        }
    }
    Ok(())
}

// ---- The same for the fixed child programs of the tests (test build) ---------------------------------------------------

/// The two uses of `stty` through the console: `raw -echo` and `size` (rows and columns, as `stty size` prints them).
#[cfg(feature = "pruefbau")]
pub(crate) fn stty(argumente: &[&str]) -> String {
    match argumente {
        ["raw", "-echo"] => {
            konsole_roh();
            String::new()
        }
        ["size"] => konsole_groesse()
            .map(|(zeilen, spalten)| format!("{zeilen} {spalten}"))
            .unwrap_or_default(),
        _ => String::new(),
    }
}

/// A path as the report writes it: in the form of the start file, without the drive and with `/` (`C:\\t\\o` is `/t/o`), the way the
/// service reads a path of the start file on the drive of the working folder.
#[cfg(feature = "pruefbau")]
pub(crate) fn pfad_text(p: &Path) -> String {
    let text = p.display().to_string();
    let ohne = text.get(1..2) == Some(":");
    let rest = if ohne { &text[2..] } else { text.as_str() };
    rest.replace('\\', "/")
}

/// A link to a folder and a link to a file are two calls.
#[cfg(feature = "pruefbau")]
pub(crate) fn symlink(ziel: impl AsRef<Path>, name: impl AsRef<Path>) -> io::Result<()> {
    if ziel.as_ref().is_dir() {
        std::os::windows::fs::symlink_dir(ziel, name)
    } else {
        std::os::windows::fs::symlink_file(ziel, name)
    }
}

/// The mode the access list of `p` stands for (see [`modus_text`]), `Err` when `p` cannot be read.
#[cfg(feature = "pruefbau")]
pub(crate) fn modus_von(p: &Path) -> io::Result<String> {
    std::fs::metadata(p).map(|_| modus_text(p))
}

/// A program carries `.exe`; the report names it without, as the name of the program under Unix.
#[cfg(feature = "pruefbau")]
pub(crate) fn ohne_exe(name: String) -> String {
    match name.strip_suffix(".exe") {
        Some(ohne) => ohne.to_owned(),
        None => name,
    }
}

/// `signal <nr>`: no signal to itself; the child ends after 5 s by itself.
#[cfg(feature = "pruefbau")]
pub(crate) fn signal_an_sich(_a: &[String]) {
    std::thread::sleep(Duration::from_secs(5));
}

/// A copy of the program named `laufkind.exe` is the fixed child `lauf` with all its arguments; under Unix a small script does the
/// same with `exec`, which Windows does not have. `Some(code)` when this process is such a copy, with the exit code of the child.
#[cfg(feature = "pruefbau")]
pub(crate) fn laufkind() -> Option<i32> {
    let ist_kopie = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_stem().map(|s| s.eq_ignore_ascii_case("laufkind")))
        .unwrap_or(false);
    if !ist_kopie {
        return None;
    }
    konsolenereignis_mitschreiben();
    let mut rest = vec!["lauf".to_owned()];
    rest.extend(std::env::args_os().map(|a| a.to_string_lossy().into_owned()));
    let code = crate::kindprogramm::lauf(&rest) & 0xff;
    mitschrift_zeile(&format!("ende code={code}"));
    Some(code)
}

/// `STATUS_CONTROL_C_EXIT`: the exit code of a process that the default action of a console event ended.
#[cfg(feature = "pruefbau")]
const STATUS_CONTROL_C_EXIT: u32 = 0xC000_013A;

/// The record of the test build (diagnosis of section 21c): the folder `mitschrift` next to the program file, `None` when it does not
/// exist. Only a test run that makes the folder gets a record; without it nothing is written and nothing changes.
#[cfg(feature = "pruefbau")]
fn mitschrift_datei(name: &str) -> Option<PathBuf> {
    let ordner = std::env::current_exe().ok()?.parent()?.join("mitschrift");
    ordner
        .is_dir()
        .then(|| ordner.join(format!("{name}-{}.txt", std::process::id())))
}

/// The start of the process, for the times of the record.
#[cfg(feature = "pruefbau")]
fn mitschrift_beginn() -> Instant {
    static BEGINN: OnceLock<Instant> = OnceLock::new();
    *BEGINN.get_or_init(Instant::now)
}

/// One line of the record of the child (`kind-<pid>.txt`) with the time since its start in milliseconds.
#[cfg(feature = "pruefbau")]
fn mitschrift_zeile(text: &str) {
    if let Some(datei) = mitschrift_datei("kind") {
        let ms = mitschrift_beginn().elapsed().as_secs_f64() * 1000.0;
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(datei) {
            let _ = writeln!(f, "+{ms:.1}ms {text}");
        }
    }
}

/// The console event that ends the child (diagnosis of `0xC000013A`, section 21c): the handlers of the C runtime for `SIGINT`
/// (`CTRL_C_EVENT`) and `SIGBREAK` (`CTRL_BREAK_EVENT`, and also `CTRL_CLOSE_EVENT`, `CTRL_LOGOFF_EVENT`, `CTRL_SHUTDOWN_EVENT`) are
/// set with the safe API of `signal-hook`, no new `unsafe`. A thread writes the signal into the record, waits 200 ms and ends the
/// process with `0xC000013A`, the code of the default action, so the end looks the same to the service. A close event ends the
/// process when the handler returns, so its record has no line `lebt`; a `CTRL_BREAK_EVENT` has one.
#[cfg(feature = "pruefbau")]
fn konsolenereignis_mitschreiben() {
    use signal_hook::consts::{SIGBREAK, SIGINT};
    if mitschrift_datei("kind").is_none() {
        return;
    }
    mitschrift_beginn();
    mitschrift_zeile(&format!("start pid={}", std::process::id()));
    let c = Arc::new(AtomicBool::new(false));
    let b = Arc::new(AtomicBool::new(false));
    let angemeldet = signal_hook::flag::register(SIGINT, Arc::clone(&c)).is_ok()
        && signal_hook::flag::register(SIGBREAK, Arc::clone(&b)).is_ok();
    mitschrift_zeile(&format!("angemeldet={angemeldet}"));
    std::thread::spawn(move || {
        loop {
            for (flagge, name) in [(&c, "SIGINT"), (&b, "SIGBREAK")] {
                if flagge.swap(false, Ordering::SeqCst) {
                    mitschrift_zeile(name);
                    std::thread::sleep(Duration::from_millis(200));
                    mitschrift_zeile("lebt nach 200ms");
                    #[allow(clippy::cast_possible_wrap)]
                    // the code of Windows as the `i32` of `exit`
                    std::process::exit(STATUS_CONTROL_C_EXIT as i32);
                }
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    });
}

/// The record of the service (diagnosis of sections 21c points 2 and 4): per session `k` the size changes, the input bytes and the
/// events of the carrier with the time since the start of the service, into `dienst-<pid>.txt` in the folder `mitschrift` of the
/// working folder of the service. At most 400 lines per session; without the folder nothing is written.
#[cfg(feature = "pruefbau")]
fn dienst_zeile(k: usize, text: &str) {
    static ZAHL: std::sync::Mutex<Vec<usize>> = std::sync::Mutex::new(Vec::new());
    let Some(ordner) = std::env::current_dir()
        .ok()
        .map(|d| d.join("mitschrift"))
        .filter(|d| d.is_dir())
    else {
        return;
    };
    {
        let mut zahl = ZAHL
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if zahl.len() <= k {
            zahl.resize(k + 1, 0);
        }
        zahl[k] += 1;
        if zahl[k] > 400 {
            return;
        }
    }
    let ms = mitschrift_beginn().elapsed().as_secs_f64() * 1000.0;
    let datei = ordner.join(format!("dienst-{}.txt", std::process::id()));
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(datei) {
        let mut zeile = text.replace(['\r', '\n'], " ");
        if zeile.len() > 300 {
            let mut ende = 300;
            while !zeile.is_char_boundary(ende) {
                ende -= 1;
            }
            zeile.truncate(ende);
        }
        let _ = writeln!(f, "+{ms:.1}ms s{k} {zeile}");
    }
}

/// The events of the carrier for session `k` into the record of the service.
#[cfg(feature = "pruefbau")]
pub(crate) fn mitschrift_ereignisse(k: usize, ereignisse: &[traeger::Ereignis]) {
    for e in ereignisse {
        dienst_zeile(k, &format!("ereignis {e:?}"));
    }
}

/// A size change of session `k` into the record of the service.
#[cfg(feature = "pruefbau")]
pub(crate) fn mitschrift_groesse(k: usize, spalten: usize, zeilen: usize) {
    dienst_zeile(k, &format!("groesse {spalten}x{zeilen}"));
}

/// Input bytes for the child of session `k` into the record of the service (hex).
#[cfg(feature = "pruefbau")]
pub(crate) fn mitschrift_eingabe(k: usize, bytes: &[u8]) {
    use std::fmt::Write as _;
    let hex = bytes.iter().take(64).fold(String::new(), |mut h, b| {
        let _ = write!(h, "{b:02x}");
        h
    });
    dienst_zeile(k, &format!("eingabe {} {hex}", bytes.len()));
}

// The cases of section 21a point 4 (moved from `dienst.rs` with the rule of section 21, point 17): test code of the Windows build.
/// Section 21a point 4 under Windows (fail closed): a child whose job cannot be made is ended, and its start is refused. The test
/// build reaches the error through `JOB_VERWEIGERN`; each case also runs without it, so the same start goes through there.
/// Reading the working folder of a session (contract `dienst`, "Nachtrag 26.11.2026: Ordner lesen und durchsuchen (L9)" and
/// "Nachtrag 29.11.2026: L9 unter Windows"). SECURITY: member by member relative to the held handle of the folder before, never
/// through a reparse point ([`l9`]).
pub(crate) fn ordner_lesen(
    wurzel: &Path,
    glieder: &[&str],
    g: &crate::arbeitsordner::Grenzen,
) -> Result<crate::arbeitsordner::Inhalt, &'static str> {
    l9::ordner_lesen_mit(wurzel, glieder, g, &mut |_| {})
}

/// Searching the working folder of a session, with the same walk as [`ordner_lesen`] ([`l9`]).
pub(crate) fn inhalt_suchen(
    wurzel: &Path,
    muster: &str,
    g: &crate::arbeitsordner::Grenzen,
    uhr: &mut dyn FnMut() -> u64,
) -> Result<crate::arbeitsordner::Suche, &'static str> {
    l9::inhalt_suchen_mit(wurzel, muster, g, uhr, &mut |_| {})
}

#[cfg(all(test, feature = "pruefbau"))]
mod dienst_tests {
    use super::*;
    use serde_json::{Value, json};

    /// A new folder of the own user alone (DI2) under the temporary folder, as a path of the start file (no drive, `/`).
    fn wegwerf(name: &str) -> (PathBuf, String) {
        let p = std::env::temp_dir().join(format!("wbd-job-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        ordner_anlegen_eigen(&p).expect("folder");
        let text = p.to_string_lossy().replace('\\', "/");
        let ohne_laufwerk = text
            .split_once(':')
            .map_or(text.as_str(), |(_, r)| r)
            .to_owned();
        (p, ohne_laufwerk)
    }

    /// The processes whose command line holds `marke` (the asking PowerShell left out).
    fn prozesse_mit(marke: &str) -> usize {
        let abfrage = format!(
            "@(Get-CimInstance Win32_Process | Where-Object {{ $_.Name -ne 'powershell.exe' -and $_.CommandLine -like '*{marke}*' }}).Count"
        );
        let aus = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", &abfrage])
            .output()
            .expect("powershell runs");
        String::from_utf8_lossy(&aus.stdout)
            .trim()
            .parse()
            .expect("a number")
    }

    /// The text of the screen of the session.
    fn bildschirm(dienst: &Dienst) -> String {
        dienst.sitzungen[0]
            .kind
            .as_ref()
            .map(|k| k.raster().zeilen().join("\n"))
            .unwrap_or_default()
    }

    /// Drives the service (its carriers answer the prelude of `ConPTY`, so the starter runs) until `prozesse_mit(marke)` is `anzahl`,
    /// up to 10 s.
    fn warte_mit(dienst: &mut Dienst, marke: &str, anzahl: usize) -> bool {
        let mut puffer = vec![0_u8; 65536];
        let frist = Instant::now() + Duration::from_secs(10);
        loop {
            let bis = Instant::now() + Duration::from_millis(200);
            while Instant::now() < bis {
                dienst.runde(&mut puffer);
            }
            if prozesse_mit(marke) == anzahl {
                return true;
            }
            if Instant::now() > frist {
                return false;
            }
        }
    }

    /// Waits up to 10 s until `prozesse_mit(marke)` is `anzahl`.
    fn warte_auf(marke: &str, anzahl: usize) -> bool {
        let frist = Instant::now() + Duration::from_secs(10);
        loop {
            if prozesse_mit(marke) == anzahl {
                return true;
            }
            if Instant::now() > frist {
                return false;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    fn grundlage(ordner: &str) -> Value {
        json!({
            "socket": {"ordner": ordner},
            "betrachter": {"person": "anna", "raum": "raum-nord", "ansicht": "fenster"},
            "deflate": false,
            "pruefmodus": true,
            "anfang": {"personen": {"anna": {"art": "mensch", "rolle": "nutzer"}}, "sitzungen": []}
        })
    }

    fn verweigern(an: bool) {
        JOB_VERWEIGERN.with(|v| v.set(an));
    }

    /// One test of this module at a time starts children (at most three at once: starter, agent and witness), also without
    /// `--test-threads=1`: the tests count processes by their mark and must not see the children of another test.
    static KINDER: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn kinder_sperre() -> std::sync::MutexGuard<'static, ()> {
        KINDER
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The options of a service in this process: the built `wb-dienst.exe` is the starter of every child (section 21a point 5); it
    /// lies next to the test program or one folder above it (`target/<ziel>/debug/deps` and `target/<ziel>/debug`).
    fn optionen() -> crate::Optionen {
        let exe = std::env::current_exe().expect("test program");
        let ordner = exe.parent().expect("folder of the test program");
        let huelle = [Some(ordner), ordner.parent()]
            .into_iter()
            .flatten()
            .map(|o| o.join("wb-dienst.exe"))
            .find(|p| p.is_file())
            .expect("wb-dienst.exe next to the test program");
        crate::Optionen {
            huelle: Some(huelle),
            kern_grenze: None,
        }
    }

    // ---- The cases of section 21a points 5 and 9 (Nachtrag 29.11.2026): the starter, the dummy of the platform service ----

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateNamedPipeW(
            name: *const u16,
            offen: u32,
            art: u32,
            instanzen: u32,
            aus: u32,
            ein: u32,
            frist: u32,
            sicherheit: *const c_void,
        ) -> *mut c_void;
        fn ConnectNamedPipe(pipe: *mut c_void, ueberlappt: *mut c_void) -> i32;
        fn OpenProcess(zugriff: u32, erben: i32, pid: u32) -> *mut c_void;
    }

    #[link(name = "userenv")]
    unsafe extern "system" {
        fn CreateAppContainerProfile(
            name: *const u16,
            anzeige: *const u16,
            beschreibung: *const u16,
            faehigkeiten: *const c_void,
            anzahl: u32,
            sid: *mut *mut c_void,
        ) -> i32;
        fn DeleteAppContainerProfile(name: *const u16) -> i32;
    }

    /// `JobObjectBasicAccountingInformation`: the number of active processes is the seventh field.
    #[repr(C)]
    #[derive(Default)]
    struct Abrechnung {
        zeiten: [i64; 4],
        seitenfehler: u32,
        prozesse: u32,
        aktiv: u32,
        beendet: u32,
    }

    /// How the dummy answers (contract `windows-einschluss`, control pipe; the switches of point 3 of the order of this build).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Modus {
        /// `lauf_start` makes the security job, `lauf_zustand` measures it, `lauf_ende` closes it.
        Normal,
        /// `lauf_start` refuses (`dienst.prozess_falsch`) after 500 ms.
        StartFehler,
        /// It reads every request and never answers.
        Stumm,
        /// `lauf_zustand` answers this state.
        Zustand(&'static str),
        /// `lauf_zustand` answers `dienst.sitzung_unbekannt`.
        Fehler,
    }

    // SAFETY: the descriptor of the pipe of the dummy is plain memory from `LocalAlloc`; the thread of the dummy alone uses it.
    unsafe impl Send for Beschreibung {}

    /// The access masks of the allowing entries of the list of the process `p`.
    fn prozess_masken(p: *mut c_void) -> Vec<u32> {
        let mut dacl: *mut c_void = std::ptr::null_mut();
        let mut beschreibung: *mut c_void = std::ptr::null_mut();
        // SAFETY: a process handle with READ_CONTROL (the dummy opens it with the rights of the owner); the out pointers live for the
        // call and `beschreibung` is freed by `sicherheit_aus`'s caller below.
        let rc = unsafe {
            GetSecurityInfo(
                p,
                SE_KERNEL_OBJECT,
                DACL_SECURITY_INFORMATION,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &raw mut dacl,
                std::ptr::null_mut(),
                &raw mut beschreibung,
            )
        };
        if rc != 0 {
            return Vec::new();
        }
        let s = sicherheit_aus(std::ptr::null_mut(), dacl, beschreibung);
        // SAFETY: allocated by `GetSecurityInfo`, freed once.
        unsafe { LocalFree(beschreibung) };
        s.eintraege
            .unwrap_or_default()
            .iter()
            .filter(|e| e.typ == ACCESS_ALLOWED_ACE_TYPE)
            .map(|e| e.maske)
            .collect()
    }

    /// What the dummy holds: the security job of the run (only it holds the handle) and whether it closed the job itself.
    struct Stand {
        job: Option<Job>,
        geschlossen: bool,
        gelesen: Vec<Value>,
        stumm: Vec<File>,
        /// Handles of every process seen in the security job (agent and witnesses), so their end is checked after the run.
        gehalten: Vec<(u32, File)>,
        /// The access masks of the allowing entries of the list of the agent at `lauf_start` (step 8a).
        masken: Vec<u32>,
        /// The handle of the agent from `lauf_start` (`READ_CONTROL`), and the masks of its list at `lauf_ende` (after the starter
        /// took `PROCESS_VM_READ` back, decision of the orchestrator, 01.12.2026).
        agent: Option<File>,
        masken_nach: Vec<u32>,
    }

    impl Stand {
        /// Opens a handle to every process now in the security job that is not held yet; returns how many processes are in it.
        fn festhalten(&mut self) -> usize {
            let Some(job) = &self.job else {
                return 0;
            };
            let mut liste = vec![0_usize; 64];
            // SAFETY: the valid job of the dummy; `liste` is as long as its size says.
            let ok = unsafe {
                QueryInformationJobObject(
                    job.griff(),
                    JOB_OBJECT_BASIC_PROCESS_ID_LIST,
                    liste.as_mut_ptr().cast(),
                    u32::try_from(liste.len() * size_of::<usize>()).unwrap_or(0),
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 {
                return 0;
            }
            let n = (liste[0] >> 32).min(liste.len() - 1);
            for pid in liste[1..=n].iter().filter_map(|p| u32::try_from(*p).ok()) {
                if self.gehalten.iter().any(|(p, _)| *p == pid) {
                    continue;
                }
                // SAFETY: plain values; SYNCHRONIZE and PROCESS_QUERY_LIMITED_INFORMATION; the handle is owned by the file below.
                let h = unsafe { OpenProcess(0x0010_0000 | 0x1000, 0, pid) };
                if !h.is_null() {
                    // SAFETY: a new handle that nothing else owns.
                    let f = unsafe { <File as FromRawHandle>::from_raw_handle(h.cast()) };
                    self.gehalten.push((pid, f));
                }
            }
            n
        }

        /// The held processes that have not ended within 10 s.
        fn ueberlebende(&self) -> Vec<u32> {
            let ende = Instant::now() + Duration::from_secs(10);
            self.gehalten
                .iter()
                .filter(|(_, f)| {
                    let rest =
                        u32::try_from(ende.saturating_duration_since(Instant::now()).as_millis())
                            .unwrap_or(0);
                    // SAFETY: an open process handle with SYNCHRONIZE.
                    unsafe { WaitForSingleObject(f.as_raw_handle().cast(), rest) != 0 }
                })
                .map(|(p, _)| *p)
                .collect()
        }
    }

    /// The dummy of the platform service: a named pipe owned by the own user, served by one thread (test build only).
    struct Attrappe {
        name: String,
        stand: Arc<std::sync::Mutex<Stand>>,
        halt: Arc<AtomicBool>,
        faden: Option<std::thread::JoinHandle<()>>,
    }

    impl Attrappe {
        fn neu(name: &str, modus: Modus) -> Self {
            let stand = Arc::new(std::sync::Mutex::new(Stand {
                job: None,
                geschlossen: false,
                gelesen: Vec::new(),
                stumm: Vec::new(),
                gehalten: Vec::new(),
                masken: Vec::new(),
                agent: None,
                masken_nach: Vec::new(),
            }));
            let halt = Arc::new(AtomicBool::new(false));
            let eigen = sid_text(eigene_sid().expect("own SID").as_ptr().cast()).expect("SID");
            let beschreibung = Beschreibung::von(&format!("O:{eigen}D:P(A;;GA;;;{eigen})"))
                .expect("descriptor of the pipe");
            let breit_name = breit(name);
            let erste = AtomicBool::new(true);
            let mach = move || {
                let attribute = SicherheitsAttribute {
                    laenge: u32::try_from(size_of::<SicherheitsAttribute>()).unwrap_or(0),
                    beschreibung: beschreibung.zeiger(),
                    erben: 0,
                };
                // FILE_FLAG_FIRST_PIPE_INSTANCE for the first instance, PIPE_ACCESS_DUPLEX, byte mode, waiting
                let erste_flagge = if erste.swap(false, Ordering::SeqCst) {
                    0x0008_0000
                } else {
                    0
                };
                // SAFETY: the name ends with NUL, `attribute` and the descriptor live for the call; the result is checked by the caller.
                unsafe {
                    CreateNamedPipeW(
                        breit_name.as_ptr(),
                        0x3 | erste_flagge,
                        0,
                        255,
                        4096,
                        4096,
                        0,
                        (&raw const attribute).cast(),
                    )
                }
                .expose_provenance()
            };
            // the first instance exists before `neu` returns, so a starter never misses the pipe
            let erste_instanz = mach();
            assert_ne!(erste_instanz, usize::MAX, "the pipe of the dummy");
            let (s, h) = (Arc::clone(&stand), Arc::clone(&halt));
            let faden = std::thread::spawn(move || {
                let mut instanz = erste_instanz;
                while !h.load(Ordering::SeqCst) {
                    let griff: *mut c_void = std::ptr::with_exposed_provenance_mut(instanz);
                    // SAFETY: a valid pipe instance of this thread; a client that came first gives `ERROR_PIPE_CONNECTED`, which is fine.
                    let ok = unsafe { ConnectNamedPipe(griff, std::ptr::null_mut()) } != 0
                        || io::Error::last_os_error().raw_os_error() == Some(535);
                    // SAFETY: the handle belongs to this thread alone and is owned by the file from here on.
                    let datei = unsafe { <File as FromRawHandle>::from_raw_handle(griff) };
                    if ok && !h.load(Ordering::SeqCst) {
                        Self::bedienen(&s, modus, datei);
                    }
                    instanz = mach();
                    if instanz == usize::MAX {
                        return;
                    }
                }
                // SAFETY: the last instance was made above and is closed once.
                unsafe { CloseHandle(std::ptr::with_exposed_provenance_mut(instanz)) };
            });
            Self {
                name: name.to_owned(),
                stand,
                halt,
                faden: Some(faden),
            }
        }

        /// One request of one connection.
        fn bedienen(stand: &std::sync::Mutex<Stand>, modus: Modus, mut datei: File) {
            let Some(zeile) = zeile_lesen(&datei) else {
                return;
            };
            let Ok(anfrage) = serde_json::from_slice::<Value>(&zeile) else {
                return;
            };
            let mut st = stand.lock().expect("state of the dummy");
            st.gelesen.push(anfrage.clone());
            if modus == Modus::Stumm {
                st.stumm.push(datei);
                return;
            }
            let antwort = match (anfrage["op"].as_str(), modus) {
                (Some("lauf_start"), Modus::StartFehler) => {
                    drop(st);
                    std::thread::sleep(Duration::from_millis(500));
                    json!({"ok": false, "code": "dienst.prozess_falsch"})
                }
                (Some("lauf_start"), _) => {
                    let pid = anfrage["pid"]
                        .as_u64()
                        .and_then(|p| u32::try_from(p).ok())
                        .unwrap_or(0);
                    // SAFETY: plain values; the handle is checked and closed below.
                    let p = unsafe { OpenProcess(0x0101 | 0x1000 | READ_CONTROL, 0, pid) };
                    let job = Job::neu().expect("security job");
                    let zugewiesen = !p.is_null() && job.aufnehmen(p.cast()).is_ok();
                    if !p.is_null() {
                        st.masken = prozess_masken(p);
                        // SAFETY: the handle from `OpenProcess`, which nothing else owns; the file closes it.
                        st.agent =
                            Some(unsafe { <File as FromRawHandle>::from_raw_handle(p.cast()) });
                    }
                    if zugewiesen {
                        st.job = Some(job);
                        json!({"ok": true})
                    } else {
                        json!({"ok": false, "code": "dienst.prozess_falsch"})
                    }
                }
                (Some("lauf_zustand"), Modus::Zustand(z)) => json!({"ok": true, "zustand": z}),
                (Some("lauf_zustand"), Modus::Fehler) => {
                    json!({"ok": false, "code": "dienst.sitzung_unbekannt"})
                }
                (Some("lauf_zustand"), _) => match (
                    {
                        st.festhalten();
                        &st.job
                    },
                    st.geschlossen,
                ) {
                    (_, true) => json!({"ok": true, "zustand": "geschlossen"}),
                    (Some(job), false) => {
                        // the count of active processes may still hold the agent just after its handle was signalled (measured: 3
                        // of about 85 runs gave `offen` for an agent that had ended): the dummy asks again for up to 1 s
                        let bis = Instant::now() + Duration::from_secs(1);
                        let aktiv = loop {
                            let mut a = Abrechnung::default();
                            // SAFETY: the valid job of the dummy; `a` has the layout of the class and its size is passed.
                            unsafe {
                                QueryInformationJobObject(
                                    job.griff(),
                                    1,
                                    (&raw mut a).cast(),
                                    u32::try_from(size_of::<Abrechnung>()).unwrap_or(0),
                                    std::ptr::null_mut(),
                                );
                            }
                            if a.aktiv == 0 || Instant::now() > bis {
                                break a.aktiv;
                            }
                            std::thread::sleep(Duration::from_millis(10));
                        };
                        json!({"ok": true, "zustand": if aktiv > 0 { "offen" } else { "leer" }})
                    }
                    (None, false) => json!({"ok": false, "code": "dienst.sitzung_unbekannt"}),
                },
                (Some("lauf_ende"), _) => {
                    st.job = None;
                    if let Some(a) = &st.agent {
                        st.masken_nach = prozess_masken(a.as_raw_handle().cast());
                    }
                    json!({"ok": true})
                }
                _ => json!({"ok": false, "code": "dienst.op_unbekannt"}),
            };
            let mut text = antwort.to_string().into_bytes();
            text.push(b'\n');
            let _ = datei.write_all(&text);
        }

        /// The platform service closes the security job itself: every process in it ends, `lauf_zustand` says `geschlossen`.
        fn job_schliessen(&self) {
            let mut st = self.stand.lock().expect("state of the dummy");
            st.job = None;
            st.geschlossen = true;
        }

        /// The platform service ends: the system closes its handle of the security job, the pipe answers no more.
        fn beenden(&mut self) {
            self.halt.store(true, Ordering::SeqCst);
            // a connection wakes the thread from `ConnectNamedPipe`; then it closes its instance
            let _ = OpenOptions::new().read(true).write(true).open(&self.name);
            if let Some(f) = self.faden.take() {
                let _ = f.join();
            }
            let mut st = self.stand.lock().expect("state of the dummy");
            st.job = None;
            st.stumm.clear();
        }

        /// The ops the dummy read so far.
        fn festhalten(&self) -> usize {
            self.stand.lock().expect("state of the dummy").festhalten()
        }

        fn ueberlebende(&self) -> Vec<u32> {
            self.stand
                .lock()
                .expect("state of the dummy")
                .ueberlebende()
        }

        fn masken(&self) -> Vec<u32> {
            self.stand
                .lock()
                .expect("state of the dummy")
                .masken
                .clone()
        }

        fn masken_nach(&self) -> Vec<u32> {
            self.stand
                .lock()
                .expect("state of the dummy")
                .masken_nach
                .clone()
        }

        fn ops(&self) -> Vec<String> {
            let st = self.stand.lock().expect("state of the dummy");
            st.gelesen
                .iter()
                .filter_map(|a| a["op"].as_str().map(str::to_owned))
                .collect()
        }
    }

    impl Drop for Attrappe {
        fn drop(&mut self) {
            self.beenden();
        }
    }

    /// An app container profile for the cases (`wb.` and 32 hex characters), deleted on drop.
    struct Profil(String);

    impl Profil {
        fn neu() -> Self {
            let name = format!(
                "wb.{:032x}",
                (0x5e2_u128 << 64) | u128::from(std::process::id())
            );
            let breit_name = breit(&name);
            let mut sid: *mut c_void = std::ptr::null_mut();
            // SAFETY: the texts end with NUL; no capabilities; the SID is freed right after.
            let hr = unsafe {
                CreateAppContainerProfile(
                    breit_name.as_ptr(),
                    breit_name.as_ptr(),
                    breit_name.as_ptr(),
                    std::ptr::null(),
                    0,
                    &raw mut sid,
                )
            };
            if !sid.is_null() {
                // SAFETY: the SID from `CreateAppContainerProfile`, freed once.
                unsafe { FreeSid(sid) };
            }
            // 0x800700B7: the profile exists already (a run before that did not end)
            assert!(
                hr == 0 || hr == -2_147_024_713,
                "AppContainer profile: {hr:#x}"
            );
            Self(name)
        }
    }

    impl Drop for Profil {
        fn drop(&mut self) {
            let name = breit(&self.0);
            // SAFETY: the name ends with NUL. A failure shows in the check of the run (the profile is listed after it), never as a
            // panic during the unwinding of a failed case.
            unsafe { DeleteAppContainerProfile(name.as_ptr()) };
        }
    }

    /// The counter check of this run (`WB_S2_GEGENPROBE`): a switch of the starter, or `ohne_jobwarten`; the cases then must fail.
    fn gegenprobe() -> String {
        std::env::var("WB_S2_GEGENPROBE").unwrap_or_default()
    }

    /// A case of section 21a points 5 and 9.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Fall {
        /// In the enclosure; the platform service ends during the run → 125 `beendet_einschluss`.
        PlattformEndet,
        /// In the enclosure; the platform service closes the security job → 125 `beendet_einschluss`.
        JobGeschlossen,
        /// In the enclosure; the agent ends by itself with 0 → 0 without a reason.
        AgentNull,
        /// In the enclosure; the agent ends by itself with 3 → 3 without a reason.
        AgentDrei,
        /// In the enclosure; `Beenden` → 129 without a reason, nothing survives.
        Beenden,
        /// Without the enclosure; the agent starts a grandchild in its first milliseconds and ends with 0 → 0; the grandchild ends with
        /// the clean-up job (the job joins 500 ms late, so a starter that did not wait is seen).
        EnkelOhneEinschluss,
        /// In the enclosure; the agent starts a grandchild in its first milliseconds and ends with 0: the security job is not empty
        /// (`offen`) → 125 `beendet_einschluss`; the grandchild ends with the clean-up job.
        EnkelImEinschluss,
        /// In the enclosure; `lauf_start` fails → 69, the agent never ran.
        StartScheitert,
        /// In the enclosure; no control pipe → 69, the agent never ran.
        PipeFehlt,
        /// In the enclosure; the control pipe never answers → 69 after its deadline.
        PipeStumm,
        /// In the enclosure; `lauf_zustand` gives `offen` / `geschlossen` / an error after an end by itself with 0 → 125.
        ZustandOffen,
        ZustandGeschlossen,
        ZustandFehler,
        /// Without the enclosure; the agent `cmd /k` reads the line `exit 4` that the test types → 4 (its console reaches the program).
        Eingabe,
        /// Without the enclosure; `ResumeThread` fails (switch `fortsetzen_scheitert`) → 127, the program never ran (review H1).
        FortsetzenScheitert,
        /// In the enclosure; `ResumeThread` fails after `{"ok":true}` → 127, the agent never ran, the run is closed with `lauf_ende`.
        FortsetzenScheitertImEinschluss,
        /// In the enclosure; `lauf_start` fails and `TerminateProcess` fails too (switch `beenden_scheitert`) → 69 within the deadline
        /// of the end, not never; the suspended agent ends with the clean-up job (review H1).
        BeendenScheitert,
        /// In the enclosure; taking `PROCESS_VM_READ` back fails after `{"ok":true}` (switch `entzug_scheitert`) → 123, the agent never
        /// ran, the run is closed with `lauf_ende` (decision of the orchestrator, 01.12.2026).
        EntzugScheitert,
    }

    /// The program of a case and whether it leaves a witness: `cmd.exe` of `System32` (the app container may run it); the witness is a
    /// second `cmd.exe` in its own console (it does not end with the pseudo console), both with `marke` on the command line.
    fn programm(fall: Fall, marke: &str) -> (Vec<String>, bool) {
        let cmd = "/Windows/System32/cmd.exe";
        // without the enclosure the witness has its own console (it does not end with the pseudo console, so only the job ends it);
        // in the app container a new console does not start (measured 29.11.2026), there the witness shares the console of the agent
        let eigene_konsole = fall == Fall::EnkelOhneEinschluss;
        // in the app container a `cmd.exe /k` at the shared console did not stay reliably (measured 29.11.2026); the witness there is a
        // `cmd.exe` in a loop that does not read the console
        let zeuge: Vec<&str> = if eigene_konsole {
            vec![
                "start",
                "/min",
                r"C:\Windows\System32\cmd.exe",
                "/d",
                "/k",
                "rem",
                marke,
            ]
        } else {
            vec![
                "start",
                "/b",
                r"C:\Windows\System32\cmd.exe",
                "/d",
                "/c",
                "for",
                "/l",
                "%i",
                "in",
                "(1,1,2000000000)",
                "do",
                "@rem",
            ]
        };
        let text = |a: &[&str]| -> Vec<String> {
            std::iter::once(cmd)
                .chain(a.iter().copied())
                .map(str::to_owned)
                .collect()
        };
        match fall {
            // the agent stays at its prompt after `start /b` started the witness; a child that `cmd /c` starts directly ended with
            // "Access is denied." in the app container (measured 29.11.2026)
            // diagnosis (`WB_S2_DIREKT`): the agent starts the witness directly with `cmd /c`
            Fall::PlattformEndet | Fall::JobGeschlossen | Fall::Beenden
                if std::env::var_os("WB_S2_DIREKT").is_some() =>
            {
                (
                    text(&[
                        "/d",
                        "/c",
                        r"C:\Windows\System32\cmd.exe",
                        "/d",
                        "/c",
                        "for",
                        "/l",
                        "%i",
                        "in",
                        "(1,1,2000000000)",
                        "do",
                        "@rem",
                    ]),
                    true,
                )
            }
            Fall::PlattformEndet | Fall::JobGeschlossen | Fall::Beenden => {
                (text(&[&["/d", "/k"][..], &zeuge[..]].concat()), true)
            }
            // the witness first, then the agent ends with 0
            Fall::EnkelOhneEinschluss | Fall::EnkelImEinschluss => (
                text(
                    &[
                        &["/d", "/c"][..],
                        &zeuge[..],
                        &["&", "echo", "LAEUFT", "&", "exit", "0"][..],
                    ]
                    .concat(),
                ),
                true,
            ),
            Fall::Eingabe => (text(&["/d", "/k"]), true),
            Fall::AgentDrei => (
                text(&["/d", "/c", "echo", "LAEUFT", "&", "exit", "3"]),
                false,
            ),
            _ => (
                text(&["/d", "/c", "echo", "LAEUFT", "&", "exit", "0"]),
                false,
            ),
        }
    }

    /// The command line of the witness at the shared console: a `cmd.exe` in a loop that does not read the console.
    fn zeuge_zeile() -> &'static str {
        r"start /b C:\Windows\System32\cmd.exe /d /c for /l %i in (1,1,2000000000) do @rem"
    }

    /// Drives the service until `bis` holds or `frist` has passed; `true` if it held.
    fn treiben(
        dienst: &mut Dienst,
        frist: Duration,
        mut bis: impl FnMut(&mut Dienst) -> bool,
    ) -> bool {
        let mut puffer = vec![0_u8; 65536];
        let ende = Instant::now() + frist;
        loop {
            dienst.runde(&mut puffer);
            if bis(dienst) {
                return true;
            }
            if Instant::now() > ende {
                return false;
            }
        }
    }

    /// One run of `fall` with the number `n`; panics with the first deviation. The end of every run: no process with the mark.
    // one case reads from its start to its check in one place
    #[allow(clippy::too_many_lines)]
    fn fall_laufen(fall: Fall, n: usize, profil: &Profil) {
        let einschluss = !matches!(
            fall,
            Fall::EnkelOhneEinschluss | Fall::Eingabe | Fall::FortsetzenScheitert
        );
        let (p, ordner) = wegwerf(&format!("s2-{n}"));
        let marke = format!("wbds2{}x{n}", std::process::id());
        let pipe = format!(r"\\.\pipe\wbd-s2-{}-{n}", std::process::id());
        let modus = match fall {
            Fall::StartScheitert | Fall::BeendenScheitert => Some(Modus::StartFehler),
            Fall::PipeFehlt => None,
            Fall::PipeStumm => Some(Modus::Stumm),
            Fall::ZustandOffen => Some(Modus::Zustand("offen")),
            Fall::ZustandGeschlossen => Some(Modus::Zustand("geschlossen")),
            Fall::ZustandFehler => Some(Modus::Fehler),
            _ => Some(Modus::Normal),
        };
        let mut attrappe = modus.map(|m| Attrappe::neu(&pipe, m));
        let (argv, mit_zeuge) = programm(fall, &marke);
        let probe = gegenprobe();
        let mut env = json!({"SystemRoot": "C:\\Windows", "WB_PRUEF_STEUER_PIPE": pipe});
        // `CreateProcessW` with an app container needs the profile variables (without them error 203, measured 29.11.2026)
        for name in [
            "USERPROFILE",
            "LOCALAPPDATA",
            "APPDATA",
            "SystemDrive",
            "TEMP",
            "TMP",
        ] {
            if let Ok(wert) = std::env::var(name) {
                env[name] = json!(wert);
            }
        }
        let schalter = match fall {
            Fall::FortsetzenScheitert | Fall::FortsetzenScheitertImEinschluss => {
                "fortsetzen_scheitert"
            }
            Fall::BeendenScheitert => "beenden_scheitert",
            Fall::EntzugScheitert => "entzug_scheitert",
            _ => "",
        };
        let schalter: Vec<&str> = [probe.as_str(), schalter]
            .into_iter()
            .filter(|x| !x.is_empty())
            .collect();
        if !schalter.is_empty() {
            env["WB_PRUEF_STARTER"] = json!(schalter.join(","));
        }
        let mut start = grundlage(&ordner);
        start["pruefmodus"] = json!(false);
        start["kind"] = json!({"argv": argv, "env": env, "cwd": "/Windows"});
        if einschluss {
            start["kind"]["einschluss"] =
                json!({"appcontainer": profil.0, "ordner": "ab".repeat(32), "ports": [4242]});
        }
        start["groesse"] = json!([60, 10]);
        start["anfang"]["sitzungen"] = json!([{"id": "s-alpha", "kundenraum": "raum-nord", "person": "anna", "route": "r1", "titel": "Alpha"}]);
        let cfg = crate::startdatei::pruefen(&start).expect("start file");
        let verzoegern = fall == Fall::EnkelOhneEinschluss;
        JOB_VERZOEGERN.with(|v| v.set(if verzoegern { 500 } else { 0 }));
        let dienst = Dienst::neu_mit(cfg, &optionen());
        JOB_VERZOEGERN.with(|v| v.set(0));
        let mut dienst = dienst.expect("the service starts");
        let ende_da = |d: &mut Dienst| d.sitzungen[0].kind_ende.is_some();
        match fall {
            Fall::Eingabe => {
                let prompt = |d: &mut Dienst| bildschirm(d).contains(r"C:\Windows>");
                assert!(
                    treiben(&mut dienst, Duration::from_secs(10), prompt),
                    "{fall:?} {n}: the prompt of the agent (screen {:?})",
                    bildschirm(&dienst)
                );
                if let Some(k) = dienst.sitzungen[0].kind.as_mut() {
                    k.schreibe(b"exit 4\r").expect("input");
                }
            }
            Fall::PlattformEndet | Fall::JobGeschlossen | Fall::Beenden => {
                // agent and witness are in the security job of the dummy (the command line of a process in an app container is not
                // read by `Get-CimInstance`, measured 29.11.2026)
                // `start /b` in the app container did not start the witness in 1 of 41 runs (measured 29.11.2026): the test types
                // the same line at the prompt of the agent once more, at most twice, and counts it
                let mut da = false;
                for versuch in 0..3 {
                    let im_job =
                        |_: &mut Dienst| attrappe.as_ref().is_some_and(|a| a.festhalten() >= 2);
                    if treiben(&mut dienst, Duration::from_secs(5), im_job) {
                        da = true;
                        break;
                    }
                    if versuch < 2 {
                        #[allow(clippy::print_stderr)]
                        {
                            eprintln!("ZEUGE-WIEDERHOLT {fall:?} {n}");
                        }
                        let zeile = format!("{}\r", zeuge_zeile());
                        if let Some(k) = dienst.sitzungen[0].kind.as_mut() {
                            let _ = k.schreibe(zeile.as_bytes());
                        }
                    }
                }
                assert!(
                    da,
                    "{fall:?} {n}: agent and witness run in the security job (screen {:?})",
                    bildschirm(&dienst)
                );
                assert!(!ende_da(&mut dienst), "{fall:?} {n}: the session runs");
                match fall {
                    Fall::PlattformEndet => attrappe.as_mut().expect("dummy").beenden(),
                    Fall::JobGeschlossen => attrappe.as_ref().expect("dummy").job_schliessen(),
                    _ => dienst.sitzungen[0].beenden_anstossen(),
                }
            }
            _ => {}
        }
        assert!(
            treiben(&mut dienst, Duration::from_secs(30), ende_da),
            "{fall:?} {n}: the session ends"
        );
        let s = &dienst.sitzungen[0];
        let ende = (s.kind_ende, s.grund.clone());
        let lief = bildschirm(&dienst).contains("LAEUFT");
        let ops = attrappe.as_ref().map(Attrappe::ops).unwrap_or_default();
        let einschluss_grund = Some(GRUND_EINSCHLUSS.to_owned());
        let erwartet = match fall {
            Fall::PlattformEndet
            | Fall::JobGeschlossen
            | Fall::EnkelImEinschluss
            | Fall::ZustandOffen
            | Fall::ZustandGeschlossen
            | Fall::ZustandFehler => (Some(125), einschluss_grund),
            Fall::AgentNull | Fall::EnkelOhneEinschluss => (Some(0), None),
            Fall::Eingabe => (Some(4), None),
            Fall::AgentDrei => (Some(3), None),
            Fall::Beenden => (Some(129), None),
            Fall::StartScheitert | Fall::PipeFehlt | Fall::PipeStumm | Fall::BeendenScheitert => {
                (Some(EINSCHLUSS_FEHLT), None)
            }
            Fall::FortsetzenScheitert | Fall::FortsetzenScheitertImEinschluss => {
                (Some(STARTER_NICHT_STARTBAR), None)
            }
            Fall::EntzugScheitert => (Some(STARTER_ENTZUG), None),
        };
        assert_eq!(
            ende,
            erwartet,
            "{fall:?} {n}: code and reason (ops {ops:?}, screen {:?})",
            bildschirm(&dienst)
        );
        // the cause of 69 on the screen (decision of the project, 11.12.2026): the line wraps at 60 columns, so the rows are
        // joined without any white space before the line with its cause is looked up
        let ursache = match fall {
            Fall::PipeFehlt => Some("(schritt=8b.steuer,os=2)"),
            Fall::PipeStumm => Some("(schritt=8b.steuer)"),
            Fall::StartScheitert | Fall::BeendenScheitert => Some("(schritt=8b.lauf_start)"),
            _ => None,
        };
        if let Some(ursache) = ursache {
            let text: String = bildschirm(&dienst)
                .chars()
                .filter(|c| !c.is_whitespace())
                .collect();
            assert!(
                text.contains(&format!(
                    "lauf.einschluss_fehlt:Einschlussnichtverfuegbar{ursache}"
                )),
                "{fall:?} {n}: the cause {ursache} on the screen (screen {:?})",
                bildschirm(&dienst)
            );
        }
        if matches!(
            fall,
            Fall::StartScheitert
                | Fall::PipeFehlt
                | Fall::PipeStumm
                | Fall::FortsetzenScheitert
                | Fall::FortsetzenScheitertImEinschluss
                | Fall::BeendenScheitert
                | Fall::EntzugScheitert
        ) {
            assert!(
                !lief,
                "{fall:?} {n}: the agent never ran (screen {:?})",
                bildschirm(&dienst)
            );
        } else {
            assert!(lief || mit_zeuge, "{fall:?} {n}: the agent ran");
        }
        // step 8a: at `lauf_start` the list of the agent allows the platform service exactly 0x1111 (decision of the orchestrator,
        // 01.12.2026, with PROCESS_VM_READ for `PEB.Ldr`; before: 0x1101, 0x101), after `{"ok":true}` and before the agent runs
        // exactly 0x1101 again
        if matches!(
            fall,
            Fall::AgentNull | Fall::AgentDrei | Fall::JobGeschlossen | Fall::Beenden
        ) {
            let masken = attrappe.as_ref().map(Attrappe::masken).unwrap_or_default();
            assert!(
                masken.contains(&0x1111) && !masken.contains(&0x1101),
                "{fall:?} {n}: the list of the agent ({masken:x?})"
            );
            if fall != Fall::Beenden {
                let nach = attrappe
                    .as_ref()
                    .map(Attrappe::masken_nach)
                    .unwrap_or_default();
                assert!(
                    nach.contains(&0x1101) && !nach.contains(&0x1111),
                    "{fall:?} {n}: the list of the agent after the removal ({nach:x?})"
                );
            }
            // Nachtrag 01.12.2026: the own user, `SYSTEM` and the platform service, no entry for the app container
            assert_eq!(
                masken.len(),
                3,
                "{fall:?} {n}: the entries of the list of the agent ({masken:x?})"
            );
        }
        if matches!(
            fall,
            Fall::AgentNull | Fall::AgentDrei | Fall::JobGeschlossen
        ) {
            assert_eq!(
                ops,
                ["lauf_start", "lauf_zustand", "lauf_ende"],
                "{fall:?} {n}: the ops of the run"
            );
        }
        if matches!(
            fall,
            Fall::FortsetzenScheitertImEinschluss | Fall::EntzugScheitert
        ) {
            assert_eq!(
                ops,
                ["lauf_start", "lauf_ende"],
                "{fall:?} {n}: the ops of the run"
            );
        }
        drop(dienst);
        if let Some(a) = attrappe.as_mut() {
            a.beenden();
            assert_eq!(
                a.ueberlebende(),
                Vec::<u32>::new(),
                "{fall:?} {n}: no process of the security job survives"
            );
        }
        drop(attrappe);
        assert!(
            warte_auf(&marke, 0),
            "{fall:?} {n}: no process with the mark survives"
        );
        let _ = std::fs::remove_dir_all(&p);
    }

    const ALLE: [Fall; 18] = [
        Fall::PlattformEndet,
        Fall::JobGeschlossen,
        Fall::AgentNull,
        Fall::AgentDrei,
        Fall::Beenden,
        Fall::EnkelOhneEinschluss,
        Fall::EnkelImEinschluss,
        Fall::StartScheitert,
        Fall::PipeFehlt,
        Fall::PipeStumm,
        Fall::ZustandOffen,
        Fall::ZustandGeschlossen,
        Fall::ZustandFehler,
        Fall::Eingabe,
        Fall::FortsetzenScheitert,
        Fall::FortsetzenScheitertImEinschluss,
        Fall::BeendenScheitert,
        Fall::EntzugScheitert,
    ];

    /// Section 21a points 5 and 9: every case once (`WB_S2_FAELLE` names a part, separated by `,`). With `WB_S2_LAEUFE=<n>` the cases
    /// with a witness run `n` times in turn, and no process with the mark of a run may be left (acceptance: 50 runs).
    #[test]
    fn die_faelle_des_starters_im_einschluss_und_ohne() {
        let _sperre = kinder_sperre();
        let profil = Profil::neu();
        let nur = std::env::var("WB_S2_FAELLE").unwrap_or_default();
        let faelle: Vec<Fall> = ALLE
            .into_iter()
            .filter(|f| nur.is_empty() || nur.split(',').any(|n| n == format!("{f:?}")))
            .collect();
        for (n, fall) in faelle.iter().enumerate() {
            fall_laufen(*fall, n, &profil);
        }
        let laeufe: usize = std::env::var("WB_S2_LAEUFE")
            .ok()
            .and_then(|x| x.parse().ok())
            .unwrap_or(0);
        let mit_zeugen = [
            Fall::PlattformEndet,
            Fall::JobGeschlossen,
            Fall::Beenden,
            Fall::EnkelOhneEinschluss,
            Fall::EnkelImEinschluss,
        ];
        for n in 0..laeufe {
            fall_laufen(mit_zeugen[n % mit_zeugen.len()], 100 + n, &profil);
        }
    }

    /// Starts `wb-dienst --starter <this test> -- cmd /c exit 7`, calls `nach_start` with the starter and returns its exit code once it
    /// has ended and whether it waited for its deadline of 10 s.
    fn starter_ohne_aufraeum_job(
        nach_start: impl FnOnce(&std::process::Child),
    ) -> (Option<i32>, bool) {
        let _sperre = kinder_sperre();
        let huelle = optionen().huelle.expect("wb-dienst.exe");
        let anfang = Instant::now();
        let mut starter = std::process::Command::new(huelle)
            .args([
                "--starter",
                &std::process::id().to_string(),
                "--",
                r"C:\Windows\System32\cmd.exe",
                "/d",
                "/c",
                "exit",
                "7",
            ])
            .spawn()
            .expect("the starter starts");
        nach_start(&starter);
        let frist = Instant::now() + Duration::from_secs(30);
        let code = loop {
            if let Some(c) = starter.try_wait().expect("asked") {
                break c.code();
            }
            assert!(
                Instant::now() < frist,
                "the starter waits past its deadline"
            );
            std::thread::sleep(Duration::from_millis(50));
        };
        (code, anfang.elapsed() >= Duration::from_secs(9))
    }

    /// Section 21a point 5: a starter that never sees itself in a clean-up job ends with 124 after its deadline, and the program never
    /// starts (the service named is this test, which is in any job the starter inherits from it).
    #[test]
    fn ein_starter_ohne_aufraeum_job_endet_mit_124() {
        assert_eq!(starter_ohne_aufraeum_job(|_| ()), (Some(124), true));
    }

    /// Section 21a point 5: a job of its own without `KILL_ON_JOB_CLOSE` (it holds the starter, not the service) is no clean-up job
    /// either: the starter in it ends with 124 after its deadline.
    #[test]
    fn ein_job_ohne_kill_on_job_close_ist_kein_aufraeum_job() {
        // SAFETY: no security attributes and no name; the handle is checked and closed below, once.
        let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        assert!(!job.is_null(), "the job exists");
        let ergebnis = starter_ohne_aufraeum_job(|starter| {
            // SAFETY: `job` is the handle from above and the handle of `starter` is valid while the child value lives.
            let ok = unsafe { AssignProcessToJobObject(job, starter.as_raw_handle().cast()) };
            assert_ne!(ok, 0, "the starter joins the job");
        });
        // SAFETY: the handle from `CreateJobObjectW` above, closed once; the job has no limit, closing it ends nothing.
        unsafe { CloseHandle(job) };
        assert_eq!(ergebnis, (Some(124), true));
    }

    /// The control pipe: while every instance is taken, the starter tries again within its deadline and then gets the answer; a pipe
    /// that does not exist is no answer at once.
    #[test]
    fn die_steuer_pipe_wartet_auf_eine_freie_instanz() {
        let pipe = format!(r"\\.\pipe\wbd-s2-belegt-{}", std::process::id());
        let attrappe = Attrappe::neu(&pipe, Modus::Zustand("leer"));
        let besitzer = eigene_sid().expect("own SID");
        let belegt = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&pipe)
            .expect("the one instance");
        let frei = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(800));
            drop(belegt);
        });
        let antwort = steuer(
            &pipe,
            &besitzer,
            &json!({"op": "lauf_zustand", "sitzung": "s-alpha"}),
        );
        frei.join().expect("thread");
        assert_eq!(antwort, Some(json!({"ok": true, "zustand": "leer"})));
        drop(attrappe);
        // a name that never existed: the one above may stay taken for a moment after the dummy ends
        let fehlt = format!(r"\\.\pipe\wbd-s2-fehlt-{}", std::process::id());
        let anfang = Instant::now();
        assert_eq!(
            steuer(
                &fehlt,
                &besitzer,
                &json!({"op": "lauf_zustand", "sitzung": "s"})
            ),
            None
        );
        // a taken pipe is tried again until the deadline of `steuer`: a missing one ends before it (the bound of 1 s failed in 3 of 31
        // runs with two test programs and their busy witnesses side by side)
        assert!(
            anfang.elapsed() < STEUER_FRIST,
            "a missing pipe is no answer at once"
        );
    }

    /// Section 21a point 5: once the starter has ended, `jobs_nach_starterende` ends what is left in the clean-up job with the code 1;
    /// while the starter runs, it ends nothing.
    #[test]
    fn nach_dem_ende_des_starters_endet_der_aufraeum_job() {
        let _sperre = kinder_sperre();
        let (p, ordner) = wegwerf("starterende");
        let mut start = grundlage(&ordner);
        start["pruefmodus"] = json!(false);
        start["kind"] = json!({"argv": ["/Windows/System32/cmd.exe", "/d", "/k"], "env": {"SystemRoot": "C:\\Windows"}, "cwd": "/Windows"});
        start["groesse"] = json!([60, 10]);
        start["anfang"]["sitzungen"] = json!([{"id": "s-alpha", "kundenraum": "raum-nord", "person": "anna", "route": "r1", "titel": "Alpha"}]);
        let mut dienst = Dienst::neu_mit(
            crate::startdatei::pruefen(&start).expect("start file"),
            &optionen(),
        )
        .expect("the service starts");
        let mut zeuge = std::process::Command::new("cmd.exe")
            .args(["/d", "/c", "ping -n 600 127.0.0.1 >NUL"])
            .spawn()
            .expect("witness");
        match &dienst.sitzungen[0].job {
            Ok(Some(job)) => job
                .aufnehmen(zeuge.as_raw_handle())
                .expect("the witness joins"),
            _ => panic!("the session has its job"),
        }
        jobs_nach_starterende(&mut dienst.sitzungen);
        std::thread::sleep(Duration::from_millis(500));
        assert!(
            zeuge.try_wait().expect("asked").is_none(),
            "the starter runs: the witness runs"
        );
        let griff = {
            let kind = dienst.sitzungen[0].kind.as_mut().expect("child");
            kind.beenden().expect("end");
            kind.prozess_griff().expect("handle")
        };
        // SAFETY: the handle of the starter, held by the carrier of the session.
        assert_eq!(
            unsafe { WaitForSingleObject(griff.cast(), 10_000) },
            0,
            "the starter has ended"
        );
        jobs_nach_starterende(&mut dienst.sitzungen);
        let frist = Instant::now() + Duration::from_secs(10);
        let code = loop {
            if let Some(c) = zeuge.try_wait().expect("asked") {
                break c.code();
            }
            assert!(
                Instant::now() < frist,
                "the clean-up job did not end the witness"
            );
            std::thread::sleep(Duration::from_millis(20));
        };
        assert_eq!(code, Some(1));
        drop(dienst);
        let _ = std::fs::remove_dir_all(&p);
    }

    /// The session of `kind`: without a job the service does not start (exit code 4, DI8), the child is ended and no socket is
    /// left. Without the error the same start file starts the service with the child running.
    #[test]
    fn ohne_job_startet_der_dienst_nicht_und_das_kind_endet() {
        let _sperre = kinder_sperre();
        let (p, ordner) = wegwerf("kind");
        let marke = format!("wbdjob{}kind", std::process::id());
        let mut start = grundlage(&ordner);
        start["kind"] = json!({
            "argv": ["/Windows/System32/cmd.exe", "/k", "rem", marke],
            "env": {"SystemRoot": "C:\\Windows"},
            "cwd": "/Windows"
        });
        start["groesse"] = json!([40, 10]);
        start["anfang"]["sitzungen"] = json!([{"id": "s-alpha", "kundenraum": "raum-nord", "person": "anna", "route": "r1", "titel": "Alpha"}]);
        let cfg = || crate::startdatei::pruefen(&start).expect("start file");
        verweigern(true);
        let fehler = Dienst::neu_mit(cfg(), &optionen())
            .err()
            .expect("refused without a job");
        verweigern(false);
        assert_eq!(fehler.code, 4, "{}", fehler.text);
        assert!(!p.join("dienst.sock").exists(), "no socket is left");
        assert!(warte_auf(&marke, 0), "the child has ended");
        let mut dienst =
            Dienst::neu_mit(cfg(), &optionen()).expect("the service starts with a job");
        assert!(p.join("dienst.sock").exists(), "the socket is there");
        assert!(
            warte_mit(&mut dienst, &marke, 2),
            "the starter and the child run ({} processes, screen {:?})",
            prozesse_mit(&marke),
            bildschirm(&dienst)
        );
        drop(dienst);
        assert!(
            warte_auf(&marke, 0),
            "the end of the service ends the child"
        );
        let _ = std::fs::remove_dir_all(&p);
    }

    /// Nachtrag 21g: `lauf.env` without `SystemRoot` refuses every `Starten` with `dienst.systemroot`, before the child, the number
    /// and the folder of the session; a repeat gets the same refusal.
    #[test]
    fn ohne_systemroot_in_lauf_env_lehnt_der_dienst_starten_ab() {
        let _sperre = kinder_sperre();
        let (p, ordner) = wegwerf("systemroot-lauf");
        let einst = p.join("einst.json");
        datei_anlegen_eigen(
            &einst,
            include_str!("../../tests/werkzeug/einstellungen/vorfuehrung.json").as_bytes(),
        )
        .expect("settings");
        let mut start = grundlage(&ordner);
        start["lauf"] = json!({
            "programm": "/Windows/System32/cmd.exe",
            "env": {"WINDIR": "C:\\Windows"},
            "groesse": [40, 10],
            "einstellungen": format!("{ordner}/einst.json"),
        });
        let mut dienst = Dienst::neu_mit(
            crate::startdatei::pruefen(&start).expect("start file"),
            &optionen(),
        )
        .expect("service");
        let start = json!({"fassung": 1, "harness": "claude", "modell": "m", "route": "cloud-beispiel", "kunde": null, "arbeitsordner": "C:\\Windows"});
        let ereignis = json!({"art": "Starten", "kennung": "3".repeat(32), "start": start});
        let abgelehnt =
            crate::startkennung::Annahme::Antwort(crate::startkennung::Ausgang::Abgelehnt(
                crate::starten::Abgelehnt::fest("dienst.systemroot"),
            ));
        for runde in ["first", "repeat"] {
            dienst.starten(1, ereignis.as_object().expect("object"));
            assert_eq!(
                dienst.starts.annehmen(&"3".repeat(32), 1, Instant::now()),
                abgelehnt,
                "the answer of the start ({runde})"
            );
        }
        assert_eq!(dienst.sitzungen.len(), 1, "only the room core");
        assert_eq!(dienst.naechste, 0, "no identifier is taken");
        assert!(!p.join("s-1").exists(), "no folder of a session");
        drop(dienst);
        let _ = std::fs::remove_dir_all(&p);
    }

    /// Nachtrag 21g: `kind.env` without the `SystemRoot` of the system ends the start with exit code 4 and one line, before the child;
    /// with it the same start file starts.
    #[test]
    fn ohne_systemroot_in_kind_env_startet_der_dienst_nicht() {
        let _sperre = kinder_sperre();
        let (p, ordner) = wegwerf("systemroot-kind");
        let marke = format!("wbd-job-{}-systemroot", std::process::id());
        let mut start = grundlage(&ordner);
        start["pruefmodus"] = json!(false);
        start["groesse"] = json!([60, 10]);
        start["anfang"]["sitzungen"] = json!([{"id": "s-alpha", "kundenraum": "raum-nord", "person": "anna", "route": "r1", "titel": "Alpha"}]);
        for env in [
            json!({"MARKE": marke}),
            json!({"SystemRoot": "C:\\Temp", "MARKE": marke}),
        ] {
            start["kind"] = json!({"argv": ["/Windows/System32/cmd.exe", "/d", "/k", "rem", marke], "env": env, "cwd": "/Windows"});
            let Err(fehler) = Dienst::neu_mit(
                crate::startdatei::pruefen(&start).expect("start file"),
                &optionen(),
            ) else {
                panic!("the service starts with {env}");
            };
            assert_eq!(fehler.code, 4, "{env}");
            assert_eq!(
                fehler.to_string(),
                "wb-dienst: dienst.systemroot: SystemRoot fehlt oder weicht ab"
            );
            assert_eq!(prozesse_mit(&marke), 0, "no child: {env}");
        }
        start["kind"]["env"] = json!({"SystemRoot": "C:\\Windows", "MARKE": marke});
        let dienst = Dienst::neu_mit(
            crate::startdatei::pruefen(&start).expect("start file"),
            &optionen(),
        )
        .expect("with SystemRoot the service starts");
        assert!(dienst.sitzungen[0].kind.is_some(), "the child of kind");
        drop(dienst);
        assert!(
            warte_auf(&marke, 0),
            "the end of the service ends the child"
        );
        let _ = std::fs::remove_dir_all(&p);
    }

    /// A session of `Starten`: without a job the start is refused with `programm_nicht_startbar`, the child is ended and its
    /// folder removed; no session and no number are taken. Without the error the same start makes the session `s-1`.
    #[test]
    fn ohne_job_lehnt_der_dienst_starten_ab_und_das_kind_endet() {
        let _sperre = kinder_sperre();
        let (p, ordner) = wegwerf("lauf");
        let marke = format!("wbd-job-{}-lauf", std::process::id());
        // the settings file as the own user alone with read and write (the counterpart of 0600): the working copy of the service
        // refuses a file with an inherited list (`ebenen.datei_unsicher`), and after that every start
        let einst = p.join("einst.json");
        datei_anlegen_eigen(
            &einst,
            include_str!("../../tests/werkzeug/einstellungen/vorfuehrung.json").as_bytes(),
        )
        .expect("settings");
        let mut start = grundlage(&ordner);
        start["lauf"] = json!({
            "programm": "/Windows/System32/cmd.exe",
            "env": {"SystemRoot": "C:\\Windows"},
            "groesse": [40, 10],
            "einstellungen": format!("{ordner}/einst.json"),
        });
        let mut dienst = Dienst::neu_mit(
            crate::startdatei::pruefen(&start).expect("start file"),
            &optionen(),
        )
        .expect("service");
        assert_eq!(
            dienst.einstellungsdatei, None,
            "the working copy of the settings worked"
        );
        // each start carries an identifier of its own (contract `dienst`, Nachtrag "Die Start-Kennung ist Pflicht"): the second
        // start is a new start, not a repeat of the refused first. A cloud start without a customer: stage 16a refuses a cloud
        // start with the customer of the settings, which allows only the local route.
        let start = json!({"fassung": 1, "harness": "claude", "modell": "m", "route": "cloud-beispiel", "kunde": null, "arbeitsordner": "C:\\Windows"});
        let erstes = json!({"art": "Starten", "kennung": "1".repeat(32), "start": start});
        let zweites = json!({"art": "Starten", "kennung": "2".repeat(32), "start": start});
        verweigern(true);
        dienst.starten(1, erstes.as_object().expect("object"));
        verweigern(false);
        // the first start is refused for the job and for nothing else, and its identifier keeps the refusal: a repeat gets it again
        let abgelehnt =
            crate::startkennung::Annahme::Antwort(crate::startkennung::Ausgang::Abgelehnt(
                crate::starten::Abgelehnt::fest("programm_nicht_startbar"),
            ));
        assert_eq!(
            dienst.starts.annehmen(&"1".repeat(32), 1, Instant::now()),
            abgelehnt,
            "the answer of the first start"
        );
        dienst.starten(1, erstes.as_object().expect("object"));
        assert_eq!(
            dienst.starts.annehmen(&"1".repeat(32), 1, Instant::now()),
            abgelehnt,
            "a repeat of the first start gets the same refusal and starts nothing"
        );
        assert_eq!(dienst.sitzungen.len(), 1, "only the room core");
        assert_eq!(dienst.naechste, 0, "no identifier is taken");
        assert!(
            !p.join("s-1").exists(),
            "the folder of the session is removed"
        );
        assert!(warte_auf(&marke, 0), "the child has ended");
        dienst.starten(1, zweites.as_object().expect("object"));
        // the answer of the second start, read back from the list of start identifiers: a refusal names its code
        let antwort = dienst.starts.annehmen(&"2".repeat(32), 1, Instant::now());
        if let crate::startkennung::Annahme::Antwort(crate::startkennung::Ausgang::Abgelehnt(a)) =
            &antwort
        {
            panic!("the second start is refused: {} ({})", a.code, a.grund);
        }
        assert_eq!(
            antwort,
            crate::startkennung::Annahme::Antwort(crate::startkennung::Ausgang::Gestartet(
                "s-1".to_owned()
            )),
            "the second start answers Gestartet"
        );
        assert_eq!(dienst.sitzungen.len(), 2, "the session s-1 runs");
        assert!(p.join("s-1").exists(), "its folder is there");
        assert!(
            warte_mit(&mut dienst, &marke, 2),
            "the starter and the child run ({} processes, screen {:?})",
            prozesse_mit(&marke),
            bildschirm(&dienst)
        );
        drop(dienst);
        assert!(
            warte_auf(&marke, 0),
            "the end of the service ends the child"
        );
        let _ = std::fs::remove_dir_all(&p);
    }
}

// test code: short names for folder, path, listener and the two ends read better here
#[cfg(test)]
#[allow(clippy::many_single_char_names)]
mod tests {
    use super::*;

    /// Decision of the orchestrator, 11.12.2026 ("Ursache bei 69"): the line of 69 keeps `<code>: <grund>` at its start and names the
    /// step before its LF, with the number of the system when there is one; each identifier is fixed, `8a.` or `8b.`, `[a-z0-9._]`.
    #[test]
    fn einschluss_zeile_mit_ursache() {
        assert_eq!(
            einschluss_zeile(Schritt8::Erzeugen, Some(5)),
            b"lauf.einschluss_fehlt: Einschluss nicht verfuegbar (schritt=8a.erzeugen, os=5)\n"
        );
        assert_eq!(
            einschluss_zeile(Schritt8::LaufStart, None),
            b"lauf.einschluss_fehlt: Einschluss nicht verfuegbar (schritt=8b.lauf_start)\n"
        );
        let anfang = &EINSCHLUSS_ZEILE[..EINSCHLUSS_ZEILE.len() - 1];
        let mut gesehen: Vec<&str> = Vec::new();
        for s in Schritt8::ALLE {
            let k = s.kennung();
            assert!(k.starts_with("8a.") || k.starts_with("8b."), "{k}");
            assert!(
                k.bytes().all(|b| b.is_ascii_lowercase()
                    || b.is_ascii_digit()
                    || b == b'.'
                    || b == b'_'),
                "{k}"
            );
            assert!(!gesehen.contains(&k), "{k} twice");
            gesehen.push(k);
            for os in [None, Some(u32::MAX)] {
                let z = einschluss_zeile(s, os);
                assert!(z.starts_with(anfang), "{k}");
                assert!(z.is_ascii() && z.len() <= 200 && z.ends_with(b")\n"), "{k}");
                // exactly one line end
                let ende = z.iter().position(|b| *b == b'\n');
                assert!(ende.is_some_and(|i| !z[i + 1..].contains(&b'\n')), "{k}");
            }
        }
    }

    /// The number comes from the system only: a Win32 number stays; an error of the starter itself, 0 and the negative fallback of a
    /// conversion give none.
    #[test]
    fn os_nummer_nur_vom_system() {
        assert_eq!(os_nummer(&io::Error::from_raw_os_error(5)), Some(5));
        assert_eq!(os_nummer(&io::Error::from_raw_os_error(0)), None);
        assert_eq!(os_nummer(&io::Error::from_raw_os_error(-1)), None);
        assert_eq!(
            os_nummer(&io::Error::other("descriptor without an access list")),
            None
        );
    }

    /// The ways of `lauf_start`: a failed exchange is `8b.steuer` with the number it has, a foreign or unreadable owner of the pipe
    /// `8b.steuer_besitzer`, a refusal or a line out of form `8b.lauf_start` without a number, and `{"ok":true}` has no cause.
    #[test]
    fn start_ursache_je_weg() {
        assert_eq!(
            start_ursache(&Err(SteuerFehler::Austausch(Some(2)))),
            Some((Schritt8::Steuer, Some(2)))
        );
        assert_eq!(
            start_ursache(&Err(SteuerFehler::Austausch(None))),
            Some((Schritt8::Steuer, None))
        );
        assert_eq!(
            start_ursache(&Ok(br#"{"ok":false,"code":"dienst.intern"}"#.to_vec())),
            Some((Schritt8::LaufStart, None))
        );
        assert_eq!(
            start_ursache(&Ok(b"kein json".to_vec())),
            Some((Schritt8::LaufStart, None))
        );
        assert_eq!(start_ursache(&Ok(br#"{"ok":true}"#.to_vec())), None);
    }

    /// The VM way, block 1 (the platform service did not run): its control pipe is missing, the exchange ends at opening it
    /// with the number of the system (`ERROR_FILE_NOT_FOUND`), and the line names `8b.steuer` with `os=2`.
    #[test]
    fn steuer_ohne_pipe_nennt_os() {
        let pipe = format!(r"\\.\pipe\wb-test-ohne-dienst-{}", std::process::id());
        let antwort = steuer_zeile(
            &pipe,
            &[1, 1, 0, 0, 0, 0, 0, 5, 18, 0, 0, 0],
            &serde_json::json!({"op": "lauf_start"}),
        );
        assert_eq!(antwort, Err(SteuerFehler::Austausch(Some(2))));
        let (schritt, os) = start_ursache(&antwort).expect("a cause");
        assert_eq!(
            einschluss_zeile(schritt, os),
            b"lauf.einschluss_fehlt: Einschluss nicht verfuegbar (schritt=8b.steuer, os=2)\n"
        );
    }

    /// Decision of the project, 11.12.2026: a foreign owner of the control pipe (a pipe taken by another process) has its own
    /// identifier and never looks like a platform service that does not run; without a number, or with the one of the system when
    /// reading the owner failed.
    #[test]
    fn steuer_besitzer_eigene_kennung() {
        let fremd = start_ursache(&Err(SteuerFehler::Besitzer(None))).expect("a cause");
        assert_eq!(fremd, (Schritt8::SteuerBesitzer, None));
        assert_eq!(
            einschluss_zeile(fremd.0, fremd.1),
            b"lauf.einschluss_fehlt: Einschluss nicht verfuegbar (schritt=8b.steuer_besitzer)\n"
        );
        let unlesbar = start_ursache(&Err(SteuerFehler::Besitzer(Some(5)))).expect("a cause");
        assert_eq!(
            einschluss_zeile(unlesbar.0, unlesbar.1),
            b"lauf.einschluss_fehlt: Einschluss nicht verfuegbar (schritt=8b.steuer_besitzer, os=5)\n"
        );
        assert_ne!(
            einschluss_zeile(Schritt8::SteuerBesitzer, None),
            einschluss_zeile(Schritt8::Steuer, None)
        );
    }

    /// Paths, names, SIDs and contents of files never reach the line, also when the error of the step carries them.
    #[test]
    fn einschluss_zeile_ohne_pfad() {
        let e = io::Error::new(
            io::ErrorKind::NotFound,
            r"C:\Users\person\AppData\Local\Packages\wb.0123 S-1-15-2-1 geheim",
        );
        for s in Schritt8::ALLE {
            let z = String::from_utf8(einschluss_zeile(s, os_nummer(&e))).expect("ASCII");
            for verboten in ["C:", "Users", "person", "Packages", "S-1-", "geheim", "\\"] {
                assert!(!z.contains(verboten), "{z}");
            }
        }
    }

    /// Decision of the orchestrator, 01.12.2026, point 3 b: the list after the removal gives the platform service exactly 0x1101 and
    /// no entry of 0x1111; without a list, without the entry, or with 0x1111 left, the removal failed.
    #[test]
    fn entzug_nur_ohne_leserecht() {
        let dienst = vec![1_u8, 1, 0, 0, 0, 0, 0, 5, 80, 0, 0, 0];
        let anderer = vec![1_u8, 1, 0, 0, 0, 0, 0, 5, 18, 0, 0, 0];
        let e = |maske: u32, sid: &[u8]| Eintrag {
            typ: ACCESS_ALLOWED_ACE_TYPE,
            flags: 0,
            maske,
            sid: Some(sid.to_vec()),
        };
        assert!(entzug_gut(
            Some(&[e(0x1101, &dienst), e(0x1F_FFFF, &anderer)]),
            &dienst
        ));
        assert!(!entzug_gut(Some(&[e(0x1111, &dienst)]), &dienst));
        assert!(!entzug_gut(
            Some(&[e(0x1101, &dienst), e(0x1111, &dienst)]),
            &dienst
        ));
        assert!(!entzug_gut(Some(&[e(0x1101, &anderer)]), &dienst));
        assert!(!entzug_gut(Some(&[]), &dienst));
        assert!(!entzug_gut(None, &dienst));
        let verboten = Eintrag {
            typ: ACCESS_DENIED_ACE_TYPE,
            flags: 0,
            maske: 0x1101,
            sid: Some(dienst.clone()),
        };
        assert!(!entzug_gut(Some(&[verboten]), &dienst));
        assert_eq!(AGENT_RECHTE_PRUEFUNG, 0x1111);
    }

    /// The read-back after setting the own list (`genau_eigen`) and the check of a file list (`datei_liste_gut`) on lists built by
    /// hand: every part of the exact form is needed, and an entry that denies only takes away. The tests that set a list on a real
    /// file always read back the exact form, so only this test sees the other answers.
    #[test]
    fn die_eigene_liste_und_die_dateiliste_auf_handgebauten_listen() {
        let eigen = vec![1_u8, 1, 0, 0, 0, 0, 0, 5, 21, 0, 0, 0];
        let fremd = vec![1_u8, 1, 0, 0, 0, 0, 0, 5, 18, 0, 0, 0];
        let e = |typ: u8, maske: u32, sid: &[u8]| Eintrag {
            typ,
            flags: 0,
            maske,
            sid: Some(sid.to_vec()),
        };
        let s = |geschuetzt: bool, besitzer: &[u8], eintraege: Option<Vec<Eintrag>>| Sicherheit {
            besitzer: Some(besitzer.to_vec()),
            geschuetzt,
            eintraege,
        };
        let voll = FILE_ALL_ACCESS;
        let erlaubt = ACCESS_ALLOWED_ACE_TYPE;
        let verweigert = ACCESS_DENIED_ACE_TYPE;
        // the read-back: protected, owner `eigen`, exactly one allowed entry for `eigen`
        assert!(genau_eigen(
            &s(true, &eigen, Some(vec![e(erlaubt, voll, &eigen)])),
            &eigen
        ));
        assert!(
            !genau_eigen(
                &s(false, &eigen, Some(vec![e(erlaubt, voll, &eigen)])),
                &eigen
            ),
            "not protected"
        );
        assert!(
            !genau_eigen(
                &s(true, &fremd, Some(vec![e(erlaubt, voll, &eigen)])),
                &eigen
            ),
            "foreign owner"
        );
        assert!(
            !genau_eigen(
                &s(
                    true,
                    &eigen,
                    Some(vec![e(erlaubt, voll, &eigen), e(erlaubt, voll, &eigen)])
                ),
                &eigen
            ),
            "two entries"
        );
        assert!(
            !genau_eigen(
                &s(true, &eigen, Some(vec![e(verweigert, voll, &eigen)])),
                &eigen
            ),
            "a denying entry"
        );
        assert!(
            !genau_eigen(
                &s(true, &eigen, Some(vec![e(erlaubt, voll, &fremd)])),
                &eigen
            ),
            "a foreign entry"
        );
        assert!(!genau_eigen(&s(true, &eigen, None), &eigen), "no list");
        // the file list: protected, every allowing entry names `eigen`, `eigen` may read and write; a denying entry is allowed
        let gut = |l: Vec<Eintrag>| datei_liste_gut(&s(true, &eigen, Some(l)), &eigen);
        assert!(gut(vec![e(erlaubt, LESEN_SCHREIBEN, &eigen)]));
        assert!(
            gut(vec![
                e(verweigert, voll, &fremd),
                e(erlaubt, LESEN_SCHREIBEN, &eigen)
            ]),
            "an entry that denies only takes away"
        );
        assert!(
            !gut(vec![
                e(erlaubt, LESEN_SCHREIBEN, &eigen),
                e(erlaubt, voll, &fremd)
            ]),
            "a foreign allowing entry"
        );
        assert!(!gut(vec![e(erlaubt, 0x0012_0089, &eigen)]), "read only");
        assert!(
            !datei_liste_gut(
                &s(
                    false,
                    &eigen,
                    Some(vec![e(erlaubt, LESEN_SCHREIBEN, &eigen)])
                ),
                &eigen
            ),
            "not protected"
        );
    }

    /// The buffer of the own list: the head of the list (8 bytes), head and mask of the one entry (8) and the SID, in DWORDs, with one
    /// spare DWORD; `AclSize` (bytes 2 and 3) is the whole buffer and the list holds one entry.
    #[test]
    fn der_puffer_der_eigenen_liste_hat_seine_groesse() {
        let eigen = eigene_sid().expect("own SID");
        let acl = liste_eigen_bauen(&eigen, 0).expect("list built");
        let dwords = (8 + 8 + eigen.len()).div_ceil(4) + 1;
        assert_eq!(acl.len(), dwords);
        assert_eq!(
            usize::try_from(acl[0] >> 16).expect("u16"),
            dwords * 4,
            "AclSize"
        );
        assert_eq!(acl[1] & 0xFFFF, 1, "AceCount");
    }

    /// Step 8a (Nachtrag 01.12.2026): the descriptor of the agent names the own user, `SYSTEM` and the platform service, and never the
    /// app container (a second run of the same project shares its SID).
    #[test]
    fn die_beschreibung_des_agenten_gibt_dem_container_nichts() {
        let s = agent_sddl("S-1-5-21-1-2-3-1001", "S-1-5-80-9", AGENT_RECHTE_PLATTFORM);
        assert_eq!(
            s,
            "D:P(A;;GA;;;S-1-5-21-1-2-3-1001)(A;;GA;;;SY)(A;;0x1101;;;S-1-5-80-9)"
        );
        // until `{"ok":true}` also PROCESS_VM_READ for the one field `PEB.Ldr` (decision of the orchestrator, 01.12.2026)
        assert_eq!(
            agent_sddl("S-1-5-21-1-2-3-1001", "S-1-5-80-9", AGENT_RECHTE_PRUEFUNG),
            "D:P(A;;GA;;;S-1-5-21-1-2-3-1001)(A;;GA;;;SY)(A;;0x1111;;;S-1-5-80-9)"
        );
        assert_eq!(s.matches("(A;").count(), 3, "three entries: {s}");
        assert!(!s.contains("S-1-15-"), "no package SID: {s}");
    }

    /// Section 21a point 5: the fixed form of the starter. The service builds it from the start file, the starter reads only it; every
    /// other form is out of it (`None`, exit code 64).
    #[test]
    fn der_starter_hat_eine_feste_form() {
        let t = |a: &[&str]| a.iter().map(|x| (*x).to_owned()).collect::<Vec<String>>();
        let mut start = KindStart {
            argv: t(&["/a/b.exe", "x y", ""]),
            env: Vec::new(),
            cwd: "/".to_owned(),
            groesse: (10, 5),
            ruecklauf: 0,
            einschluss: None,
        };
        let pid = std::process::id().to_string();
        assert_eq!(
            kind_argv(&start, "/d/wb-dienst.exe"),
            t(&[
                "/d/wb-dienst.exe",
                "--starter",
                &pid,
                "--",
                "/a/b.exe",
                "x y",
                ""
            ])
        );
        start.einschluss = Some((
            "s-alpha".to_owned(),
            Einschluss {
                appcontainer: "wb.n".to_owned(),
                ordner: "o".to_owned(),
                ports: vec![1, 65535],
            },
        ));
        let argv = kind_argv(&start, "/d/wb-dienst.exe");
        assert_eq!(
            argv,
            t(&[
                "/d/wb-dienst.exe",
                "--starter",
                &pid,
                "--einschluss",
                "wb.n",
                "o",
                "s-alpha",
                "1,65535",
                "--",
                "/a/b.exe",
                "x y",
                ""
            ])
        );
        let gelesen = aufruf_lesen(&argv[2..]).expect("the own form");
        assert_eq!(
            gelesen,
            Aufruf {
                dienst: Some(std::process::id()),
                einschluss: Some(StarterLauf {
                    appcontainer: "wb.n".to_owned(),
                    ordner: "o".to_owned(),
                    sitzung: "s-alpha".to_owned(),
                    ports: vec![1, 65535],
                }),
                argv: t(&["/a/b.exe", "x y", ""]),
            }
        );
        assert_eq!(
            aufruf_lesen(&t(&["7", "--", "p"])).map(|a| (a.dienst, a.einschluss, a.argv)),
            Some((Some(7), None, t(&["p"])))
        );
        for falsch in [
            t(&[]),
            t(&["7"]),
            t(&["7", "--"]),
            t(&["0", "--", "p"]),
            t(&["x", "--", "p"]),
            t(&["7", "p"]),
            t(&["7", "-", "p"]),
            t(&["7", "--einschluss", "n", "o", "s", "1", "p"]),
            t(&["7", "--einschluss", "n", "o", "s", "0", "--", "p"]),
            t(&["7", "--einschluss", "n", "o", "s", "65536", "--", "p"]),
            t(&["7", "--einschluss", "n", "o", "s", "1,,2", "--", "p"]),
            t(&["7", "--einschluss", "n", "o", "s", "", "--", "p"]),
        ] {
            assert_eq!(aufruf_lesen(&falsch), None, "{falsch:?}");
        }
        let fremd: Vec<std::ffi::OsString> = vec!["--kind".into(), "x".into()];
        assert_eq!(
            starter(&["--starter".into(), "geerbt".into(), "--".into(), "p".into()]),
            Some(64)
        );
        assert_eq!(starter(&fremd), None, "another call is no starter");
        assert_eq!(starter(&["--starter".into(), "x".into()]), Some(64));
    }

    /// Section 21a point 5, Nachtrag 30.11.2026, point 2: the form `geerbt`. `--einschluss` is required, and every field has its
    /// form; anything else is out of the form (64).
    #[test]
    fn die_form_geerbt() {
        let t = |a: &[&str]| a.iter().map(|x| (*x).to_owned()).collect::<Vec<String>>();
        let n = format!("wb.{}", "0a".repeat(16));
        let o = "3f".repeat(32);
        let mit = |name: &str, ordner: &str, sitzung: &str, ports: &str| {
            t(&[
                "geerbt",
                "--einschluss",
                name,
                ordner,
                sitzung,
                ports,
                "--",
                "p",
                "a b",
            ])
        };
        assert_eq!(
            aufruf_lesen(&mit(&n, &o, "s-1.x_y", "1,50101,65535,7")),
            Some(Aufruf {
                dienst: None,
                einschluss: Some(StarterLauf {
                    appcontainer: n.clone(),
                    ordner: o.clone(),
                    sitzung: "s-1.x_y".to_owned(),
                    ports: vec![1, 50101, 65535, 7],
                }),
                argv: t(&["p", "a b"]),
            })
        );
        let lang = "a".repeat(64);
        assert!(aufruf_lesen(&mit(&n, &o, &lang, "1")).is_some());
        let zu_lang = "a".repeat(65);
        let gross = format!("wb.{}", "0A".repeat(16));
        let kurz = format!("wb.{}", "0a".repeat(15));
        let anders = format!("xb.{}", "0a".repeat(16));
        for falsch in [
            t(&["geerbt", "--", "p"]),
            t(&["geerbt", "--einschluss", &n, &o, "s-1", "1", "--"]),
            t(&["geerbt", "--einschluss", &n, &o, "s-1", "1", "p"]),
            t(&["geerbt", "--einschluss", &n, &o, "s-1", "1"]),
            t(&["geerbt", "--einschlus", &n, &o, "s-1", "1", "--", "p"]),
            mit(&gross, &o, "s-1", "1"),
            mit(&kurz, &o, "s-1", "1"),
            mit(&anders, &o, "s-1", "1"),
            mit(&n, &o[1..], "s-1", "1"),
            mit(&n, &o.to_uppercase(), "s-1", "1"),
            mit(&n, &format!("{}g", &o[1..]), "s-1", "1"),
            mit(&n, &o, "S-1", "1"),
            mit(&n, &o, "-s", "1"),
            mit(&n, &o, "", "1"),
            mit(&n, &o, &zu_lang, "1"),
            mit(&n, &o, "s/1", "1"),
            mit(&n, &o, "s-1", ""),
            mit(&n, &o, "s-1", "0"),
            mit(&n, &o, "s-1", "01"),
            mit(&n, &o, "s-1", "+1"),
            mit(&n, &o, "s-1", "65536"),
            mit(&n, &o, "s-1", "1,1"),
            mit(&n, &o, "s-1", "1,2,3,4,5"),
            mit(&n, &o, "s-1", "1,,2"),
        ] {
            assert_eq!(aufruf_lesen(&falsch), None, "{falsch:?}");
        }
        assert!(kennung_ok("0"));
        assert!(!kennung_ok("ä"));
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetHandleInformation(griff: *mut c_void, flags: *mut u32) -> i32;
    }

    /// `Job::beenden` ends every process of the job with the code 1, once; the view of a job knows the processes that came into it,
    /// and dropping the job removes the view and closes its completion port.
    #[test]
    fn der_job_beendet_seine_prozesse_und_kennt_sie() {
        let mut kind = std::process::Command::new("cmd.exe")
            .args([
                "/d",
                "/c",
                "start /b ping -n 600 127.0.0.1 >NUL & ping -n 600 127.0.0.1 >NUL",
            ])
            .spawn()
            .expect("cmd starts");
        let pid = kind.id();
        let mut job = Job::fuer(kind.as_raw_handle()).expect("the child joins");
        assert!(im_job_der_sitzung(pid, pid), "the child itself");
        // the child starts two `ping`: they come into the job as new processes
        let frist = Instant::now() + Duration::from_secs(10);
        let neue = loop {
            assert!(!im_job_der_sitzung(pid, 0), "no process has the pid 0");
            let n = JOB_BLICKE
                .lock()
                .expect("views")
                .as_ref()
                .and_then(|b| b.get(&pid))
                .map_or(0, |b| b.pids.len());
            if n >= 3 || Instant::now() > frist {
                break n;
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        assert!(neue >= 3, "the child and its two processes ({neue})");
        let port = job.port;
        job.beenden();
        job.beenden();
        let frist = Instant::now() + Duration::from_secs(10);
        let code = loop {
            if let Some(c) = kind.try_wait().expect("asked") {
                break c.code();
            }
            assert!(Instant::now() < frist, "the job did not end the child");
            std::thread::sleep(Duration::from_millis(20));
        };
        assert_eq!(code, Some(1));
        drop(job);
        assert!(
            !im_job_der_sitzung(pid, pid),
            "the view is gone with the job"
        );
        let mut flags = 0_u32;
        // SAFETY: a plain query; a closed handle gives an error.
        let offen = unsafe {
            GetHandleInformation(std::ptr::with_exposed_provenance_mut(port), &raw mut flags)
        };
        assert_eq!(offen, 0, "the completion port is closed");
    }

    /// One line of the control pipe: up to its LF, at most 4096 bytes before it, nothing after it.
    #[test]
    fn eine_zeile_der_steuer_pipe() {
        let o = wegwerf("zeile");
        std::fs::create_dir_all(&o).expect("folder");
        let lies = |inhalt: &[u8]| {
            let p = o.join("z");
            std::fs::write(&p, inhalt).expect("file");
            zeile_lesen(&File::open(&p).expect("open"))
        };
        let lang = |n: usize| [vec![b'a'; n], b"\n".to_vec()].concat();
        assert_eq!(
            lies(&lang(600)),
            Some(vec![b'a'; 600]),
            "a line longer than one piece"
        );
        assert_eq!(
            lies(&lang(4096)),
            Some(vec![b'a'; 4096]),
            "exactly the limit"
        );
        assert_eq!(lies(&lang(4097)), None, "past the limit");
        assert_eq!(lies(b"ab\ncd"), None, "bytes after the LF");
        assert_eq!(lies(b"ab"), None, "no LF");
        let _ = std::fs::remove_dir_all(&o);
    }

    /// `Meldung` takes the child of the session or a process of its job, never another process of the own user.
    #[test]
    fn die_gegenseite_der_meldung_ist_das_kind_oder_im_job() {
        let (a, _b) = UnixStream::pair().expect("pair");
        let eigen = std::process::id();
        assert!(gegenseite_gut(&a, eigen, 0), "the child itself");
        assert!(
            !gegenseite_gut(&a, 4, 0),
            "another process without a view of a job"
        );
    }

    /// Section 21f point 4 (finding H2, decision of the orchestrator, 01.12.2026): the token list read back must give the app
    /// container exactly `TOKEN_QUERY | TOKEN_QUERY_SOURCE | READ_CONTROL`. Counter check `ohne_token_eng`: the list as Windows sets
    /// it (all rights `0xf01ff` for the app container, measured in the Windows VM) is refused.
    #[test]
    fn der_token_des_agenten_gibt_dem_container_nur_lesen() {
        let container = vec![1_u8, 1, 0, 0, 0, 0, 0, 15, 2, 0, 0, 0];
        let dienst = vec![1_u8, 1, 0, 0, 0, 0, 0, 5, 80, 0, 0, 0];
        let e = |sid: &[u8], maske: u32, typ: u8| Eintrag {
            typ,
            flags: 0,
            maske,
            sid: Some(sid.to_vec()),
        };
        assert!(
            token_eng_gut(
                Some(&[e(&container, 0x2_0018, 0), e(&dienst, 0x8, 0)]),
                &container,
                &[]
            ),
            "the narrowed entry"
        );
        assert!(
            !token_eng_gut(
                Some(&[e(&dienst, 0x8, 0), e(&container, 0xF_01FF, 0)]),
                &container,
                &[]
            ),
            "ohne_token_eng: all token rights for the app container"
        );
        assert!(!token_eng_gut(None, &container, &[]), "no list at all");
        assert!(
            !token_eng_gut(Some(&[e(&dienst, 0x8, 0)]), &container, &[]),
            "no entry for the app container"
        );
        assert!(
            !token_eng_gut(
                Some(&[e(&container, 0x2_0018, 0), e(&container, 0x4_0000, 0)]),
                &container,
                &[]
            ),
            "a second entry for the app container"
        );
        assert!(
            !token_eng_gut(Some(&[e(&container, 0x2_0018, 1)]), &container, &[]),
            "a denying entry only"
        );
        // finding F3: any entry for `S-1-15-2-1`, `S-1-15-2-2` or a capability of the agent is refused
        let faehig = vec![1_u8, 1, 0, 0, 0, 0, 0, 15, 3, 0, 0, 0];
        let weitere: [&[u8]; 3] = [&ALLE_PAKETE_SID, &ALLE_EINGESCHRAENKTEN_SID, &faehig];
        let gut = || e(&container, 0x2_0018, 0);
        assert!(token_eng_gut(Some(&[gut()]), &container, &weitere));
        for (sid, was) in [
            (ALLE_PAKETE_SID.to_vec(), "ALL APPLICATION PACKAGES"),
            (ALLE_EINGESCHRAENKTEN_SID.to_vec(), "S-1-15-2-2"),
            (faehig.clone(), "the capability"),
        ] {
            for typ in [0, 1] {
                assert!(
                    !token_eng_gut(Some(&[gut(), e(&sid, 0x8, typ)]), &container, &weitere),
                    "{was}, type {typ}"
                );
            }
        }
    }

    /// Section 21a point 8 (Nachtrag 01.12.2026): the default access list read back must hold exactly one entry for the platform
    /// service with `0x1000`. Counter check `vorgabe_dacl_ohne_dienst`: a list without it is refused.
    #[test]
    fn die_vorgabe_des_agenten_traegt_den_dienst() {
        let dienst = vec![1_u8, 1, 0, 0, 0, 0, 0, 5, 80, 0, 0, 0];
        let person = vec![1_u8, 1, 0, 0, 0, 0, 0, 5, 21, 0, 0, 0];
        let e = |sid: &[u8], maske: u32, typ: u8| Eintrag {
            typ,
            flags: 0,
            maske,
            sid: Some(sid.to_vec()),
        };
        let gut = [e(&person, 0x1F_FFFF, 0), e(&dienst, 0x1000, 0)];
        assert!(
            vorgabe_gut(Some(&gut), &dienst, None),
            "the old list plus the entry"
        );
        assert!(
            !vorgabe_gut(Some(&gut[..1]), &dienst, None),
            "vorgabe_dacl_ohne_dienst: no entry for the service"
        );
        assert!(!vorgabe_gut(None, &dienst, None), "no list at all");
        assert!(
            !vorgabe_gut(
                Some(&[e(&person, 0x1F_FFFF, 0), e(&dienst, 0x1F_FFFF, 0)]),
                &dienst,
                None
            ),
            "a wider right for the service"
        );
        assert!(
            !vorgabe_gut(
                Some(&[e(&dienst, 0x1000, 0), e(&dienst, 0x1000, 0)]),
                &dienst,
                None
            ),
            "two entries for the service"
        );
        assert!(
            !vorgabe_gut(Some(&[e(&dienst, 0x1000, 1)]), &dienst, None),
            "a denying entry"
        );
        // way "Capability je Lauf": no entry for the app container, exactly one `GENERIC_ALL` for the capability of the run
        let container = vec![1_u8, 1, 0, 0, 0, 0, 0, 15, 2, 0, 0, 0];
        let lauf = vec![1_u8, 1, 0, 0, 0, 0, 0, 15, 3, 0, 0, 0];
        let teile = Some((container.as_slice(), lauf.as_slice()));
        let mit = |weitere: Vec<Eintrag>| {
            let mut l = vec![e(&person, 0x1F_FFFF, 0), e(&dienst, 0x1000, 0)];
            l.extend(weitere);
            vorgabe_gut(Some(&l), &dienst, teile)
        };
        assert!(
            mit(vec![e(&lauf, GENERIC_ALL, 0)]),
            "the capability of the run"
        );
        assert!(!mit(vec![]), "without the capability of the run");
        assert!(
            !mit(vec![
                e(&lauf, GENERIC_ALL, 0),
                e(&container, GENERIC_ALL, 0)
            ]),
            "the app container stays"
        );
        assert!(
            !mit(vec![e(&lauf, GENERIC_ALL, 0), e(&container, 0x1000, 1)]),
            "any entry of the app container"
        );
        assert!(!mit(vec![e(&lauf, 0x1F_FFFF, 0)]), "another right");
        assert!(!mit(vec![e(&lauf, GENERIC_ALL, 1)]), "a denying entry");
        assert!(
            !mit(vec![e(&lauf, GENERIC_ALL, 0), e(&lauf, GENERIC_ALL, 0)]),
            "two entries"
        );
        assert!(
            !vorgabe_gut(Some(&[e(&lauf, GENERIC_ALL, 0)]), &dienst, teile),
            "the service is still needed"
        );
        assert_eq!(
            lauf_name("S-1-5-21-1-2-3-1001", "s-1"),
            "werkbankLauf.S-1-5-21-1-2-3-1001.s-1"
        );
    }

    /// Nachtrag 01.12.2026 (review finding H11): a peer of the job counts only while its held process runs and has the start time seen
    /// at its arrival. Counter checks `pid_nach_ende_angenommen` (an ended process) and `pid_wiederverwendet_angenommen` (the pid went
    /// to a process with another start time).
    #[test]
    fn eine_gegenseite_des_jobs_ist_an_lauf_und_startzeit_gebunden() {
        assert!(
            job_peer_urteil(Some((true, 7)), Some(7)),
            "the same process"
        );
        assert!(!job_peer_urteil(None, Some(7)), "never in the job");
        assert!(
            !job_peer_urteil(Some((false, 7)), Some(7)),
            "pid_nach_ende_angenommen: the process ended"
        );
        assert!(
            !job_peer_urteil(Some((true, 7)), Some(8)),
            "pid_wiederverwendet_angenommen: another start time"
        );
        assert!(
            !job_peer_urteil(Some((true, 7)), None),
            "no process has the pid now"
        );
    }

    /// Nachtrag 01.12.2026 (review finding H11): a process that came into the job of a session is a peer while it runs; after its end
    /// the message of the completion port removes it (counter check `pid_nach_ende_angenommen`). A process outside the job never is.
    #[test]
    fn ein_beendeter_prozess_des_jobs_ist_keine_gegenseite() {
        let warte = |s: u32| {
            std::process::Command::new(r"C:\Windows\System32\cmd.exe")
                .args(["/c", &format!("ping -n {s} 127.0.0.1 >nul")])
                .spawn()
                .expect("child")
        };
        let mut kind = warte(30);
        let job = Job::neu().expect("job");
        job.aufnehmen(kind.as_raw_handle())
            .expect("child into the job");
        let mut im_job = warte(3);
        let draussen = warte(30);
        // SAFETY: the valid job of `job` and the handle of a running child that `im_job` holds.
        let rein = unsafe { AssignProcessToJobObject(job.griff(), im_job.as_raw_handle().cast()) };
        assert_ne!(rein, 0, "second child into the job");
        assert!(
            im_job_der_sitzung(kind.id(), im_job.id()),
            "a running process of the job"
        );
        assert!(
            !im_job_der_sitzung(kind.id(), draussen.id()),
            "a process outside the job"
        );
        let _ = im_job.wait();
        // the message of the end may come a moment after the end itself
        let bis = Instant::now() + Duration::from_secs(5);
        while im_job_der_sitzung(kind.id(), im_job.id()) && Instant::now() < bis {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(
            !im_job_der_sitzung(kind.id(), im_job.id()),
            "pid_nach_ende_angenommen: an ended process of the job"
        );
        let mut draussen = draussen;
        let _ = draussen.kill();
        let _ = draussen.wait();
        drop(job);
        let _ = kind.wait();
    }

    /// The SID of an account: `SYSTEM` is `S-1-5-18`, the own account its own SID (a longer one); an unknown account is an error.
    /// Review finding 1: a cut process list (fewer ids in it than processes assigned) is never taken as the whole list, also when
    /// the call succeeded; a dummy of the list, because a job with more than 63 processes is out of reach of the cases.
    /// Review finding 1: the growth of the buffer, with a dummy of `QueryInformationJobObject` that needs `noetig` words (a job with
    /// more than 63 processes is out of reach of the cases); `fehler` is the answer while the buffer is too small, `kurz` gives a
    /// successful but cut list instead.
    fn liste_mit(noetig: usize, fehler: Option<i32>, kurz: bool) -> (Option<Vec<usize>>, usize) {
        let mut aufrufe = 0;
        let liste = prozessliste(|puffer| {
            aufrufe += 1;
            let ids = noetig - 1;
            if puffer.len() >= noetig {
                puffer[0] = ids | (ids << 32);
                for (i, p) in puffer[1..noetig].iter_mut().enumerate() {
                    *p = 1000 + i;
                }
                return Ok(());
            }
            if kurz {
                let passen = puffer.len() - 1;
                puffer[0] = ids | (passen << 32);
                return Ok(());
            }
            Err(fehler)
        });
        (liste, aufrufe)
    }

    /// Review finding 1: the buffer grows while the list does not fit, by `ERROR_MORE_DATA` or by a cut list, up to its limit; any
    /// other error ends at once; past the limit there is no list.
    #[test]
    fn die_prozessliste_waechst_bis_sie_ganz_ist() {
        let mehr = Some(ERROR_MORE_DATA);
        let (l, n) = liste_mit(3, mehr, false);
        assert_eq!(
            (l.map(|l| l[..3].to_vec()), n),
            (Some(vec![2 | (2 << 32), 1000, 1001]), 1)
        );
        let (l, n) = liste_mit(100, mehr, false);
        assert_eq!(
            (l.map(|l| l.len()), n),
            (Some(256), 2),
            "ERROR_MORE_DATA grows"
        );
        let (l, n) = liste_mit(100, None, true);
        assert_eq!((l.map(|l| l.len()), n), (Some(256), 2), "a cut list grows");
        let (l, n) = liste_mit(100_001, mehr, false);
        assert_eq!(
            (l.map(|l| l.len()), n),
            (Some(262_144), 7),
            "up to the limit"
        );
        let (l, n) = liste_mit(300_000, mehr, false);
        assert_eq!((l, n), (None, 7), "past the limit there is no list");
        let (l, n) = liste_mit(300_000, None, true);
        assert_eq!((l, n), (None, 7), "a list cut at the limit is no list");
        let (l, n) = liste_mit(100, Some(5), false);
        assert_eq!((l, n), (None, 1), "another error ends at once");
    }

    #[test]
    fn eine_verkuerzte_prozessliste_gilt_nie_als_ganze() {
        let kopf = |zugewiesen: usize, in_liste: usize| zugewiesen | (in_liste << 32);
        let mut ganz = vec![0_usize; 64];
        ganz[0] = kopf(2, 2);
        ganz[1] = 11;
        ganz[2] = 22;
        assert_eq!(pids_der_liste(&ganz), Some(&[11_usize, 22][..]));
        let mut kurz: Vec<usize> = (0..64).collect();
        kurz[0] = kopf(70, 63);
        assert_eq!(pids_der_liste(&kurz), None, "63 of 70 ids are cut");
        let mut zu_viel = vec![0_usize; 3];
        zu_viel[0] = kopf(5, 5);
        assert_eq!(pids_der_liste(&zu_viel), None, "the buffer holds 2, not 5");
        assert_eq!(pids_der_liste(&[]), None);
        assert_eq!(pids_der_liste(&[kopf(0, 0)]), Some(&[][..]));
    }

    #[test]
    fn die_sid_eines_kontos() {
        assert_eq!(konto_sid("SYSTEM").expect("SYSTEM"), SID_SYSTEM.to_vec());
        let name = std::env::var("USERNAME").expect("USERNAME");
        assert_eq!(
            konto_sid(&name).expect("own account"),
            eigene_sid().expect("own SID")
        );
        assert!(konto_sid("wb-kein-konto-dieses-namens").is_err());
    }

    /// The command line of the program follows the rules of `CommandLineToArgvW`.
    #[test]
    fn die_befehlszeile_des_programms() {
        let zeile = |a: &[&str]| {
            let z = befehlszeile(&a.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>());
            String::from_utf16(&z[..z.len() - 1]).expect("UTF-16")
        };
        assert_eq!(zeile(&["/a/b.exe", "x", "/k"]), r"\a\b.exe x /k");
        assert_eq!(zeile(&["/a b/c.exe", "/d"]), r#""\a b\c.exe" /d"#);
        assert_eq!(zeile(&["p", "x y", ""]), r#"p "x y" """#);
        assert_eq!(zeile(&["p", r#"a"b"#]), r#"p "a\"b""#);
        assert_eq!(zeile(&["p", r"a\ b\"]), r#"p "a\ b\\""#);
        assert_eq!(zeile(&["p", r#"a\"b"#]), r#"p "a\\\"b""#);
        assert_eq!(zeile(&["p", "c\tb"]), "p \"c\tb\"");
        assert_eq!(zeile(&["p", r"a\b"]), r"p a\b");
    }

    /// Section 16 under Windows (Nachtrag 01.12.2026): a failed exclusion from Windows Error Reporting ends the program with 5 and
    /// exactly one line, and the call itself succeeds in this process (a standard user, the key of the person).
    #[test]
    fn der_ausschluss_aus_windows_error_reporting_endet_fail_closed_und_gelingt_hier() {
        let mut fehler = Vec::new();
        assert_eq!(kernabbild_meldung(Ok(()), &mut fehler), None);
        assert!(fehler.is_empty(), "no line when the call succeeds");
        assert_eq!(
            kernabbild_meldung(Err(winsys::Kernabbildfehler::WerAusschluss), &mut fehler),
            Some(5)
        );
        assert_eq!(
            fehler,
            b"wb-dienst: Kernabbild nicht abschirmbar: kernabbild.wer_ausschluss (Windows Error Reporting did not exclude \
the program; the program must not run without it)\n"
        );
        assert!(
            String::from_utf8_lossy(&fehler).starts_with(
                "wb-dienst: Kernabbild nicht abschirmbar: kernabbild.wer_ausschluss ("
            ),
            "the form of section 16 point 5"
        );
        assert!(
            winsys::wer_ausschliessen(),
            "the call succeeds as a standard user"
        );
    }

    /// Section 16 under Windows (decision of the orchestrator, 01.12.2026): only `DumpCount` as `REG_DWORD` 0 lets the program start;
    /// counter checks: the key missing, another type, another value each end with 5 and one line. The decision is
    /// `winsys::dumpcount_urteil`, the same for every program.
    #[test]
    fn der_schluessel_localdumps_muss_dumpcount_0_tragen() {
        let code = |g| winsys::dumpcount_urteil(g).map_err(winsys::Kernabbildfehler::code);
        assert_eq!(code(Ok((winsys::REG_DWORD, vec![0, 0, 0, 0]))), Ok(()));
        assert_eq!(code(Err(2)), Err("kernabbild.localdumps_fehlt"));
        assert_eq!(
            code(Ok((1, b"0\0".to_vec()))),
            Err("kernabbild.localdumps_typ")
        );
        assert_eq!(
            code(Ok((winsys::REG_DWORD, vec![1, 0, 0, 0]))),
            Err("kernabbild.localdumps_wert")
        );
        let mut fehler = Vec::new();
        assert_eq!(kernabbild_meldung(Ok(()), &mut fehler), None);
        assert_eq!(fehler, Vec::<u8>::new());
        assert_eq!(
            kernabbild_meldung(Err(winsys::Kernabbildfehler::LocaldumpsFehlt), &mut fehler),
            Some(5)
        );
        assert_eq!(
            String::from_utf8_lossy(&fehler),
            "wb-dienst: Kernabbild nicht abschirmbar: kernabbild.localdumps_fehlt (the key LocalDumps of the program with \
DumpCount 0 is missing; the installer sets it)\n"
        );
    }

    /// Contract, section 21e: the search for libraries is narrowed once the call succeeds; a failed call ends the program with 5 and
    /// exactly one line, and the call itself succeeds in this process.
    #[test]
    fn die_dll_suche_endet_fail_closed_und_gelingt_hier() {
        let mut fehler = Vec::new();
        assert_eq!(dll_urteil(true, &mut fehler), None);
        assert!(fehler.is_empty(), "no line when the call succeeds");
        assert_eq!(dll_urteil(false, &mut fehler), Some(5));
        assert_eq!(fehler, DLL_SUCHE_ZEILE);
        assert_eq!(
            dll_suche_haerten(),
            None,
            "the call succeeds under Windows 10 and later"
        );
    }

    /// A job ends its process when the job closes; a process that has ended cannot join.
    #[test]
    fn ein_job_beendet_beim_schliessen_den_prozess() {
        let mut kind = std::process::Command::new("cmd.exe")
            .args(["/c", "ping -n 600 127.0.0.1 >NUL"])
            .spawn()
            .expect("cmd starts");
        let job = Job::fuer(kind.as_raw_handle()).expect("the child joins the job");
        std::thread::sleep(Duration::from_millis(500));
        assert!(kind.try_wait().expect("asked").is_none(), "cmd runs");
        drop(job);
        let frist = Instant::now() + Duration::from_secs(10);
        while kind.try_wait().expect("asked").is_none() {
            assert!(Instant::now() < frist, "the job did not end cmd");
            std::thread::sleep(Duration::from_millis(20));
        }
        let mut fertig = std::process::Command::new("cmd.exe")
            .args(["/c", "exit 0"])
            .spawn()
            .expect("cmd starts");
        fertig.wait().expect("cmd ends");
        assert!(
            Job::fuer(fertig.as_raw_handle()).is_err(),
            "an ended process does not join"
        );
    }

    fn wegwerf(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("wbd-sys-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        p
    }

    #[test]
    fn ein_neuer_ordner_und_eine_neue_datei_gehoeren_nur_dem_eigenen_nutzer() {
        let o = wegwerf("anlegen");
        ordner_anlegen_eigen(&o).expect("folder");
        assert!(
            ordner_anlegen_eigen(&o).is_err(),
            "an existing folder is never made again"
        );
        assert_eq!(eigen_oeffnen(&o, true, false).map(|_| ()), Ok(()));
        assert_eq!(modus_text(&o), "0700");
        let d = o.join("start.json");
        datei_anlegen_eigen(&d, b"{}").expect("file");
        assert!(
            datei_anlegen_eigen(&d, b"{}").is_err(),
            "an existing file is never replaced"
        );
        assert_eq!(eigen_oeffnen(&d, false, true).map(|_| ()), Ok(()));
        assert_eq!(modus_text(&d), "0600");
        assert_eq!(std::fs::read(&d).expect("read"), b"{}");
        assert_eq!(eigen_oeffnen(&d, true, false).map(|_| ()), Err(Eigen::Art));
        let _ = std::fs::remove_dir_all(&o);
    }

    #[test]
    fn ein_ordner_ohne_eintrag_des_eigenen_nutzers_ist_nicht_durchsuchbar() {
        let o = wegwerf("durchsuchen");
        assert_eq!(
            ordner_durchsuchbar(&o).map_err(|e| e.kind()),
            Err(io::ErrorKind::NotFound)
        );
        ordner_anlegen_eigen(&o).expect("folder");
        std::fs::create_dir(o.join("s-1")).expect("entry");
        assert_eq!(ordner_durchsuchbar(&o).map_err(|e| e.kind()), Ok(()));
        // the counterpart of mode 0000: a protected list with `SYSTEM` alone; the owner keeps the right to change the list
        let icacls = |a: &[&str]| {
            std::process::Command::new("icacls")
                .arg(&o)
                .args(a)
                .output()
                .is_ok_and(|x| x.status.success())
        };
        let nutzer = std::env::var("USERNAME").expect("USERNAME");
        assert!(icacls(&[
            "/inheritance:r",
            "/grant:r",
            "*S-1-5-18:(OI)(CI)(F)"
        ]));
        assert!(icacls(&["/remove:g", &nutzer]));
        // also with `SeBackupPrivilege` enabled (an elevated session over ssh): the list decides, not the privilege
        assert_eq!(
            ordner_durchsuchbar(&o).map_err(|e| e.kind()),
            Err(io::ErrorKind::PermissionDenied)
        );
        let datei = o.with_extension("datei");
        std::fs::write(&datei, b"x").expect("file");
        assert_eq!(
            ordner_durchsuchbar(&datei).map_err(|e| e.kind()),
            Err(io::ErrorKind::NotADirectory)
        );
        let _ = std::fs::remove_file(&datei);
        assert!(icacls(&["/grant", &format!("{nutzer}:(OI)(CI)(F)")]));
        assert_eq!(ordner_durchsuchbar(&o).map_err(|e| e.kind()), Ok(()));
        let _ = std::fs::remove_dir_all(&o);
    }

    #[test]
    fn der_bericht_des_sockets_lauf_hoert_mit_der_liste_des_eigenen_nutzers() {
        let o = wegwerf("meldung");
        ordner_anlegen_eigen(&o).expect("folder");
        let p = o.join("m.sock");
        let h = socket_binden_pfad(&p).expect("bind");
        let c = UnixStream::connect(&p).expect("connect");
        let mut angenommen = None;
        for _ in 0..200 {
            if let Ok((a, _)) = h.accept() {
                angenommen = Some(a);
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let a = angenommen.expect("accepted");
        assert_eq!(a.peer_pid().expect("peer"), std::process::id());
        drop((c, a, h));
        let _ = std::fs::remove_dir_all(&o);
    }
}

/// Point 2c under Windows: a missing file made from `vorgabe.json` (`windows/einstellungen_tests.rs`). It stands beside
/// [`arbeitskopie`] and not in it, so the module tree of `QUELLEN` (betrachter.rs) finds its file without inline modules.
#[cfg(test)]
mod einstellungen_tests;

/// The working copy of the settings under Windows (contract `dienst`, Nachtrag "Arbeitskopie unter Windows"): the system part of
/// `crate::arbeitskopie`, with the same steps and the same codes as under Unix.
///
/// SECURITY: fail closed, handles only. The folder of the file is opened once by its path without following a reparse point at its
/// last member, then opened again relative to that handle without backup intent and held without `FILE_SHARE_DELETE` (nobody renames,
/// moves or deletes it while it is held), so the list of the folder decides and never a backup privilege. The file is opened with
/// `NtCreateFile` relative to the held folder without following a reparse point (a symbolic link, a junction, a mount point and an
/// `AF_UNIX` entry are refused), and what is read is the handle that was checked: owner the own user, a protected list that names the
/// own user alone with read and write (the counterpart of the mode 0600), and the name of the handle is the name asked for (a short
/// name is refused). The side file is made new (`FILE_CREATE`) relative to the folder with no sharing and with a descriptor: the own
/// user as owner and a protected list with one entry from its making on, so no inherited entry of the folder ever applies to it
/// (`liste_eigen_setzen` sets the same once more and reads it back); it is written and flushed, and is renamed onto the file at its own
/// handle with POSIX semantics, relative to the held folder: a reader sees the old file or the new one. A failed step before the
/// rename marks the side file for deletion at its own handle, so no name is ever used to remove it. No path from text is used but the
/// folder of the file, and nothing is written to stderr or stdout.
mod arbeitskopie {
    use std::ffi::OsStr;
    use std::fs::{File, OpenOptions};
    use std::io::{self, Read, Write};
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::{AsRawHandle, OwnedHandle};
    use std::path::Path;

    use regelebenen::Stand;

    use super::l9::{
        FILE_ATTRIBUTE_DEVICE, FILE_CREATE, FILE_DIRECTORY_FILE, FILE_NON_DIRECTORY_FILE,
        FILE_OPEN, FILE_RENAME_INFORMATION_EX, STATUS_NAME_FEHLT, STATUS_PFAD_FEHLT, TEILEN,
        glied_gut, info_von, nt_info_setzen, nt_oeffnen,
    };
    use super::{
        ACCESS_ALLOWED_ACE_TYPE, ACCESS_DENIED_ACE_TYPE, FILE_FLAG_BACKUP_SEMANTICS,
        FILE_FLAG_OPEN_REPARSE_POINT, FILE_LIST_DIRECTORY, FILE_READ_ATTRIBUTES, FILE_SHARE_READ,
        FILE_SHARE_WRITE, GetFileInformationByHandleEx, NeuEigen, READ_CONTROL, SID_SYSTEM,
        SetFileInformationByHandle, Sicherheit, WRITE_DAC, WRITE_OWNER, datei_liste_gut,
        eigene_sid, liste_eigen_setzen, sicherheit_lesen,
    };
    use crate::arbeitskopie::{Ablage, DATEI_SCHREIBEN, DATEI_UNSICHER, anwenden_kern};

    // the layout of `FILE_RENAME_INFORMATION` below is that of 64 bit
    const _: () = assert!(size_of::<usize>() == 8);

    /// The bound of the settings file, the same as for reading it at a start (contract `dienst`, DI12 point 3, 65 536 bytes).
    const EINST_MAX: u64 = 65_536;
    const DELETE: u32 = 0x0001_0000;
    const FILE_TRAVERSE: u32 = 0x0020;
    const FILE_GENERIC_READ: u32 = 0x0012_0089;
    const FILE_GENERIC_WRITE: u32 = 0x0012_0116;
    /// `S-1-5-32-544` (`BUILTIN\Administrators`), in the binary form of a SID.
    const SID_ADMINISTRATOREN: [u8; 16] = [1, 2, 0, 0, 0, 0, 0, 5, 32, 0, 0, 0, 32, 2, 0, 0];
    /// The rights that change a folder: add a file or a folder, delete a member, delete, change the list, change the owner and the
    /// generic rights that stand for them (the counterpart of the write bits of group and others).
    const SCHREIBEND: u32 =
        0x2 | 0x4 | 0x40 | DELETE | WRITE_DAC | WRITE_OWNER | 0x1000_0000 | 0x4000_0000;
    /// `INHERIT_ONLY_ACE`: the entry does not apply to the folder itself.
    const INHERIT_ONLY_ACE: u8 = 0x08;
    /// `FileDispositionInfo` and `FileNormalizedNameInfo` of `SetFileInformationByHandle` and `GetFileInformationByHandleEx`
    /// (values of `FILE_INFO_BY_HANDLE_CLASS`; 48 is `FileNormalizedNameInformation` of `NtQueryInformationFile`, which
    /// `GetFileInformationByHandleEx` refuses). The rename goes to `NtSetInformationFile` ([`nt_info_setzen`]).
    const FILE_DISPOSITION_INFO: i32 = 4;
    const FILE_NORMALIZED_NAME_INFO: i32 = 24;
    /// `FILE_RENAME_FLAG_REPLACE_IF_EXISTS | FILE_RENAME_FLAG_POSIX_SEMANTICS`.
    const RENAME_ERSETZEN_POSIX: u32 = 0x1 | 0x2;
    /// The buffer for the normalized name: 64 KiB and a head, aligned to 8 bytes.
    const NAME_WORTE: usize = 8200;

    /// The step `rename` of the side file onto the file: the held folder, the handle of the side file and the new name (UTF-16),
    /// relative to the folder (the seam of the tests).
    pub(super) type Umbenennen = dyn Fn(&OwnedHandle, &File, &[u16]) -> io::Result<()>;

    /// Whether `sid` is the own user, `SYSTEM` or the group of the administrators: who may change a folder under Windows, as `root`
    /// passes every mode under Unix.
    fn darf_aendern(sid: &[u8], eigen: &[u8]) -> bool {
        sid == eigen || sid == SID_SYSTEM || sid == SID_ADMINISTRATOREN
    }

    /// The counterpart of "no write bit for group and others" for the folder of the file: the owner is the own user, `SYSTEM` or the
    /// administrators, and the list is there (a null list allows everyone everything) and allows a right of [`SCHREIBEND`] only to
    /// them. An entry that applies only to what is made below the folder does not count; an entry of another type than allowed or
    /// denied is unsafe; an entry that denies only takes away.
    fn ordner_liste_gut(s: &Sicherheit, eigen: &[u8]) -> bool {
        if !s
            .besitzer
            .as_deref()
            .is_some_and(|b| darf_aendern(b, eigen))
        {
            return false;
        }
        let Some(eintraege) = s.eintraege.as_ref() else {
            return false;
        };
        eintraege.iter().all(|e| {
            if e.flags & INHERIT_ONLY_ACE != 0 {
                return true;
            }
            match e.typ {
                ACCESS_DENIED_ACE_TYPE => true,
                ACCESS_ALLOWED_ACE_TYPE => {
                    e.maske & SCHREIBEND == 0
                        || e.sid.as_deref().is_some_and(|sid| darf_aendern(sid, eigen))
                }
                _ => false,
            }
        })
    }

    /// The first open of the folder `ordner`: by its path, without following a reparse point at its last member; a link, a junction,
    /// a mount point and a file are refused. `None`: a folder of the path is missing (`ERROR_FILE_NOT_FOUND` or
    /// `ERROR_PATH_NOT_FOUND`).
    fn ordner_erst_oeffnen(ordner: &Path) -> Result<Option<OwnedHandle>, &'static str> {
        // no right asked: the handle serves `info_von` and is the root of the second open, which asks the rights and lets the list
        // decide ([`ordner_halten`]); a right asked here would add nothing that the second open does not check. Access 0 still lets
        // `info_von` read the attributes (`CreateFileW`, `dwDesiredAccess` 0: "query certain metadata such as file, directory, or
        // device attributes"); a refused query fails closed as `DATEI_UNSICHER`, and case `w_t29` needs the success on a real folder.
        let erst: OwnedHandle = match OpenOptions::new()
            .access_mode(0)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(ordner)
        {
            Ok(f) => f.into(),
            Err(e) if matches!(e.raw_os_error(), Some(2 | 3)) => return Ok(None),
            Err(_) => return Err(DATEI_UNSICHER),
        };
        let info = info_von(&erst).ok_or(DATEI_UNSICHER)?;
        if info.reparse() || !info.ordner() {
            return Err(DATEI_UNSICHER);
        }
        Ok(Some(erst))
    }

    /// The folder `ordner`, opened once by its path ([`ordner_erst_oeffnen`]), then again relative to that handle without backup
    /// intent, and held without `FILE_SHARE_DELETE`. `None`: a folder of the path is missing.
    fn ordner_halten(ordner: &Path) -> Result<Option<OwnedHandle>, &'static str> {
        let Some(erst) = ordner_erst_oeffnen(ordner)? else {
            return Ok(None);
        };
        // the same folder as `erst`, opened again so that the list of the folder decides: no `FILE_OPEN_FOR_BACKUP_INTENT`, so no
        // backup privilege of an elevated account opens what the list refuses
        let zweit = nt_oeffnen(
            &erst,
            &[],
            READ_CONTROL | FILE_LIST_DIRECTORY | FILE_TRAVERSE | FILE_READ_ATTRIBUTES,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            FILE_OPEN,
            FILE_DIRECTORY_FILE,
            None,
        )
        .map_err(|_| DATEI_UNSICHER)?;
        Ok(Some(zweit))
    }

    /// [`ordner_halten`] and the check of the folder: owner and list ([`ordner_liste_gut`]).
    fn ordner_pruefen(ordner: &Path) -> Result<Option<OwnedHandle>, &'static str> {
        let Some(zweit) = ordner_halten(ordner)? else {
            return Ok(None);
        };
        let eigen = eigene_sid().map_err(|_| DATEI_UNSICHER)?;
        let griff = File::from(zweit);
        let s = sicherheit_lesen(&griff).map_err(|_| DATEI_UNSICHER)?;
        if !ordner_liste_gut(&s, &eigen) {
            return Err(DATEI_UNSICHER);
        }
        Ok(Some(griff.into()))
    }

    /// Whether the last member of the normalized name of the open file `h` is `name` (without regard to case): the system names a
    /// file by its long name here, so a file opened by its short name (8.3) is not the file asked for. `false` on any error.
    fn name_stimmt(h: &OwnedHandle, name: &str) -> bool {
        let mut puffer = vec![0_u64; NAME_WORTE];
        let Ok(groesse) = u32::try_from(puffer.len() * 8) else {
            return false;
        };
        // SAFETY: `h` is a valid handle with `FILE_READ_ATTRIBUTES`; `puffer` (aligned to 8) has `groesse` bytes, which are passed, and
        // takes a `FILE_NAME_INFO` (a length in bytes and the name in UTF-16); it lives for the call.
        let ok = unsafe {
            GetFileInformationByHandleEx(
                h.as_raw_handle(),
                FILE_NORMALIZED_NAME_INFO,
                puffer.as_mut_ptr().cast(),
                groesse,
            )
        };
        if ok == 0 {
            return false;
        }
        let bytes: Vec<u8> = puffer.iter().flat_map(|w| w.to_le_bytes()).collect();
        let Some(laenge) = bytes
            .first_chunk::<4>()
            .and_then(|k| usize::try_from(u32::from_le_bytes(*k)).ok())
        else {
            return false;
        };
        let Some(roh) = bytes.get(4..).and_then(|r| r.get(..laenge)) else {
            return false;
        };
        let zeichen: Vec<u16> = roh
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        let letztes = zeichen
            .rsplit(|&z| z == u16::from(b'\\'))
            .next()
            .unwrap_or(&[]);
        String::from_utf16(letztes).is_ok_and(|t| t.to_lowercase() == name.to_lowercase())
    }

    /// The file `name` in the held folder: opened relative to it without following a reparse point; no reparse point, no folder, no
    /// device, the name asked for, the own user as owner and a list that is the counterpart of 0600; its bytes up to one byte over
    /// [`EINST_MAX`]. `None`: the file is missing.
    fn datei_lesen_im(ordner: &OwnedHandle, name: &OsStr) -> Result<Option<Vec<u8>>, &'static str> {
        let text = name.to_str().ok_or(DATEI_UNSICHER)?;
        if !glied_gut(text) {
            return Err(DATEI_UNSICHER);
        }
        let breit: Vec<u16> = text.encode_utf16().collect();
        let h = match nt_oeffnen(
            ordner,
            &breit,
            FILE_GENERIC_READ,
            TEILEN,
            FILE_OPEN,
            FILE_NON_DIRECTORY_FILE,
            None,
        ) {
            Ok(h) => h,
            Err(STATUS_NAME_FEHLT | STATUS_PFAD_FEHLT) => return Ok(None),
            Err(_) => return Err(DATEI_UNSICHER),
        };
        let info = info_von(&h).ok_or(DATEI_UNSICHER)?;
        if info.reparse() || info.ordner() || info.attribute & FILE_ATTRIBUTE_DEVICE != 0 {
            return Err(DATEI_UNSICHER);
        }
        if !name_stimmt(&h, text) {
            return Err(DATEI_UNSICHER);
        }
        let eigen = eigene_sid().map_err(|_| DATEI_UNSICHER)?;
        let datei = File::from(h);
        let s = sicherheit_lesen(&datei).map_err(|_| DATEI_UNSICHER)?;
        if s.besitzer.as_deref() != Some(eigen.as_slice()) || !datei_liste_gut(&s, &eigen) {
            return Err(DATEI_UNSICHER);
        }
        let mut roh = Vec::new();
        datei
            .take(EINST_MAX + 1)
            .read_to_end(&mut roh)
            .map_err(|_| DATEI_UNSICHER)?;
        Ok(Some(roh))
    }

    /// Marks the side file for deletion at its own handle: it goes when the last handle closes. No name, no path. Returns whether the
    /// system took the mark (`SetFileInformationByHandle` not 0).
    fn loeschen_vermerken(datei: &File) -> bool {
        let vermerk: u32 = 1;
        // SAFETY: `datei` is a valid handle (the mark itself needs `DELETE` on it, else the call fails and returns 0); `vermerk` is read
        // as a `FILE_DISPOSITION_INFO` (one `BOOLEAN`, the first byte of the value, which is 1) and lives for the call.
        let ok = unsafe {
            SetFileInformationByHandle(
                datei.as_raw_handle(),
                FILE_DISPOSITION_INFO,
                (&raw const vermerk).cast(),
                1,
            )
        };
        ok != 0
    }

    /// [`Umbenennen`] with the call of the system: `FileRenameInformationEx` of `NtSetInformationFile` at the handle of the side file,
    /// replacing the target with POSIX semantics, the new name relative to the held folder (`RootDirectory`).
    pub(super) fn umbenennen_echt(
        ordner: &OwnedHandle,
        datei: &File,
        name: &[u16],
    ) -> io::Result<()> {
        let zu_lang = || io::Error::from(io::ErrorKind::InvalidInput);
        let namenlaenge = name.len().checked_mul(2).ok_or_else(zu_lang)?;
        // `FILE_RENAME_INFORMATION` (64 bit): the flags (4 bytes) at 0, the folder handle at 8, the length of the name in bytes (4 bytes)
        // at 16 and the name at 20; the buffer is a multiple of 8 bytes so that the folder handle lies aligned
        let gesamt = (24 + namenlaenge).div_ceil(8) * 8;
        let mut roh = vec![0_u8; gesamt];
        roh[0..4].copy_from_slice(&RENAME_ERSETZEN_POSIX.to_le_bytes());
        let wurzel = u64::try_from(ordner.as_raw_handle().addr()).map_err(|_| zu_lang())?;
        roh[8..16].copy_from_slice(&wurzel.to_le_bytes());
        let laenge = u32::try_from(namenlaenge).map_err(|_| zu_lang())?;
        roh[16..20].copy_from_slice(&laenge.to_le_bytes());
        for (i, z) in name.iter().enumerate() {
            roh[20 + 2 * i..22 + 2 * i].copy_from_slice(&z.to_le_bytes());
        }
        let puffer: Vec<u64> = roh
            .as_chunks::<8>()
            .0
            .iter()
            .map(|c| u64::from_le_bytes(*c))
            .collect();
        let groesse = u32::try_from(gesamt).map_err(|_| zu_lang())?;
        // `FILE_RENAME_INFORMATION` with the flags `REPLACE_IF_EXISTS | POSIX_SEMANTICS`, the held folder and the name relative to it
        nt_info_setzen(datei, FILE_RENAME_INFORMATION_EX, &puffer, groesse)
            .map_err(|rc| io::Error::other(format!("NTSTATUS {:#010x}", rc.cast_unsigned())))
    }

    /// Makes the side file `neben` (UTF-16) new in the held folder: owner the own user and a protected list with one entry for the
    /// own user from its making on ([`NeuEigen`]), never the inherited list of the folder; no sharing.
    fn neben_anlegen(ordner: &OwnedHandle, neben: &[u16]) -> Result<File, &'static str> {
        let eigen = NeuEigen::neu().map_err(|()| DATEI_SCHREIBEN)?;
        let h = nt_oeffnen(
            ordner,
            neben,
            // `READ_CONTROL` (reading back the list) is part of `FILE_GENERIC_WRITE`; `DELETE` is for the rename and the mark,
            // `WRITE_DAC` and `WRITE_OWNER` for setting the list
            FILE_GENERIC_WRITE | DELETE | WRITE_DAC | WRITE_OWNER,
            0,
            FILE_CREATE,
            FILE_NON_DIRECTORY_FILE,
            Some(&eigen),
        )
        .map_err(|_| DATEI_SCHREIBEN)?;
        Ok(File::from(h))
    }

    /// Makes the side file `neben` new in the held folder, writes `roh`, flushes and renames it onto `name`. A failed step before the
    /// rename marks the side file for deletion at its handle. A failed flush after the rename is an error without a mark: the file is
    /// the new file by then.
    fn ersetzen_im(
        ordner: &OwnedHandle,
        name: &OsStr,
        neben: &OsStr,
        roh: &[u8],
        umbenennen: &Umbenennen,
    ) -> Result<(), &'static str> {
        let (Some(name), Some(neben)) = (name.to_str(), neben.to_str()) else {
            return Err(DATEI_SCHREIBEN);
        };
        if !glied_gut(name) || !glied_gut(neben) {
            return Err(DATEI_SCHREIBEN);
        }
        let name_breit: Vec<u16> = name.encode_utf16().collect();
        let neben_breit: Vec<u16> = neben.encode_utf16().collect();
        let mut datei = neben_anlegen(ordner, &neben_breit)?;
        let geschrieben = (|| -> Result<(), &'static str> {
            liste_eigen_setzen(&datei, false).map_err(|()| DATEI_SCHREIBEN)?;
            datei.write_all(roh).map_err(|_| DATEI_SCHREIBEN)?;
            datei.sync_all().map_err(|_| DATEI_SCHREIBEN)?;
            umbenennen(ordner, &datei, &name_breit).map_err(|_| DATEI_SCHREIBEN)
        })();
        if let Err(e) = geschrieben {
            // A failed mark leaves the side file in the folder, and the answer stays `ebenen.datei_schreiben` (contract, addendum of
            // 09.12.2026 point 4). There is no safe second way: removing it by name could hit what another process put under that name.
            // The rest is harmless (case `w_t28`): the side file has the own user as owner and only the own user in its protected list
            // from its making on, so no other account reads or changes it; no reader opens the side name; after the error this service
            // refuses every start until its restart and writes the copy no more; a later service with the same pid fails at
            // `FILE_CREATE` without touching it (`w_t19`), one with another pid writes beside it.
            let _vermerkt = loeschen_vermerken(&datei);
            return Err(e);
        }
        // the handle names the file now; its flush is the flush of the rename
        datei.sync_all().map_err(|_| DATEI_SCHREIBEN)
    }

    /// The source of the bytes of a missing settings file (point 2c under Windows): `vorgabe.json` of the run folder of the person
    /// (`super::vorgabe_der_person`), or a stand-in in the tests. An error is `crate::arbeitskopie::VORGABE_UNLESBAR`.
    pub(super) type Vorgabe<'v> = dyn Fn() -> Result<Vec<u8>, &'static str> + 'v;

    /// The system of the working copy under Windows.
    struct WinAblage<'a> {
        umbenennen: &'a Umbenennen,
        /// The source of a missing file; `None`: a missing file stays missing.
        vorgabe: Option<&'a Vorgabe<'a>>,
        /// The path of the file, for making a missing one.
        ziel: &'a Path,
    }

    /// Point 2c under Windows (decision of the orchestrator, 16.12.2026): the file `pfad` is missing (its folder is held). The bytes
    /// come from `vorgabe` first; when it fails nothing is made (`crate::arbeitskopie::VORGABE_UNLESBAR`). Then the file is made with
    /// `super::datei_anlegen_eigen`: `CREATE_NEW` (never over an entry, a reparse point not followed), the own user as owner and a
    /// protected list of the own user alone, the only list the check of a file ([`datei_liste_gut`]) takes; then the bytes. An entry
    /// that appeared at the path meanwhile and every other failure (the call removes a file it made and could not fill) is
    /// [`DATEI_UNSICHER`], as every other state at the path. One line `einstellungen_angelegt` goes to the log, without path and
    /// content.
    fn einstellungen_anlegen(pfad: &Path, vorgabe: &Vorgabe<'_>) -> Result<(), &'static str> {
        let roh = vorgabe()?;
        super::datei_anlegen_eigen(pfad, &roh).map_err(|_| DATEI_UNSICHER)?;
        super::einstellungen_angelegt_melden();
        Ok(())
    }

    /// The key of the route the service brings to the default (point 6 under Windows).
    const ROUTE_LOKAL: &str = "lokal";

    /// Point 6 under Windows (decision of the orchestrator, 16.12.2026): the settings file `datei` with `ziel` and `modell` of the
    /// route `lokal` from the default `vorgabe`, when they differ. `None`: nothing to write. That is the case when the default or the
    /// file cannot be read by contract 2, the default has no route `lokal`, the file has struck it, both are the same already, or
    /// the result fails: it must pass `einstellungen::lesen` with the same version, and every route of it must agree with its route
    /// of the default in kind, class, rank, target and model (the part `lauf.vorgabe_route_fremd` and `lauf.vorgabe_route_abweichend`
    /// of the intersection rule of `lauf`). A difference in another route is never brought over and writes nothing. Only `ziel` and
    /// `modell` change (`modell` only when the default fixes one); the bytes are RFC 8785 with a line feed, as the loader of the
    /// working copy writes them, so a file of the loader keeps every other byte.
    pub(super) fn route_lokal_nachziehen(datei: &[u8], vorgabe: &[u8]) -> Option<Vec<u8>> {
        use serde_json::Value;
        let v = einstellungen::lesen(vorgabe).ok()?;
        let n = einstellungen::lesen(datei).ok()?;
        let vr = v.route(ROUTE_LOKAL)?;
        let nr = n.route(ROUTE_LOKAL)?;
        let modell_gleich = vr.modell().is_none_or(|m| nr.modell() == Some(m));
        if nr.ziel() == vr.ziel() && modell_gleich {
            return None;
        }
        let route_von = |w: &Value| -> Option<serde_json::Map<String, Value>> {
            w.get("routen")?
                .as_array()?
                .iter()
                .find(|r| r.get("schluessel").and_then(Value::as_str) == Some(ROUTE_LOKAL))?
                .as_object()
                .cloned()
        };
        let quelle = route_von(&serde_json::from_slice(vorgabe).ok()?)?;
        let mut wert: Value = serde_json::from_slice(datei).ok()?;
        let route = wert
            .get_mut("routen")?
            .as_array_mut()?
            .iter_mut()
            .find(|r| r.get("schluessel").and_then(Value::as_str) == Some(ROUTE_LOKAL))?
            .as_object_mut()?;
        match quelle.get("ziel") {
            Some(z) => {
                route.insert("ziel".to_owned(), z.clone());
            }
            None => {
                route.remove("ziel");
            }
        }
        if let Some(m) = quelle.get("modell") {
            route.insert("modell".to_owned(), m.clone());
        }
        let mut text = formate::kette::kanonisch(&wert).ok()?;
        text.push('\n');
        let neu = einstellungen::lesen(text.as_bytes()).ok()?;
        if neu.fassung() != n.fassung() {
            return None;
        }
        let alle_gleich = neu.routen().iter().all(|r| {
            v.route(r.schluessel()).is_some_and(|d| {
                r.art() == d.art()
                    && r.klasse() == d.klasse()
                    && r.rang() == d.rang()
                    && r.ziel() == d.ziel()
                    && d.modell().is_none_or(|m| r.modell() == Some(m))
            })
        });
        alle_gleich.then(|| text.into_bytes())
    }

    /// Point 6 under Windows: reads the default (as for a missing file, at most 65 536 bytes); an unreadable default changes nothing
    /// here (the check of `lauf` refuses it at the start, as today). With new bytes from [`route_lokal_nachziehen`] the file is
    /// replaced the way of the working copy: a new side file beside it with the own user as owner and the protected list of the own
    /// user alone, then the atomic rename onto the file relative to the held folder ([`ersetzen_im`]); a failed step leaves the old
    /// file and is [`DATEI_SCHREIBEN`]. One line `einstellungen_route_nachgezogen` goes to the log, without values and path. The
    /// bytes the working copy goes on with are those now in the file.
    fn route_lokal_anwenden(
        ordner: &OwnedHandle,
        name: &OsStr,
        roh: Vec<u8>,
        vorgabe: &Vorgabe<'_>,
        umbenennen: &Umbenennen,
    ) -> Result<Option<Vec<u8>>, &'static str> {
        let Ok(quelle) = vorgabe() else {
            return Ok(Some(roh));
        };
        let Some(neu) = route_lokal_nachziehen(&roh, &quelle) else {
            return Ok(Some(roh));
        };
        let mut neben = std::ffi::OsString::from(".");
        neben.push(name);
        neben.push(format!(".route.{}", std::process::id()));
        ersetzen_im(ordner, name, &neben, &neu, umbenennen)?;
        super::route_nachgezogen_melden();
        Ok(Some(neu))
    }

    impl Ablage for WinAblage<'_> {
        type Ordner = OwnedHandle;

        fn ordner_oeffnen(&mut self, ordner: &Path) -> Result<Option<OwnedHandle>, &'static str> {
            ordner_pruefen(ordner)
        }

        fn datei_lesen(
            &mut self,
            ordner: &OwnedHandle,
            name: &OsStr,
        ) -> Result<Option<Vec<u8>>, &'static str> {
            if let Some(roh) = datei_lesen_im(ordner, name)? {
                // point 6 under Windows: the file passed the check of every start (owner the person, `datei_liste_gut`, no reparse
                // point); only then the route `lokal` is brought to the default
                let Some(vorgabe) = self.vorgabe else {
                    return Ok(Some(roh));
                };
                return route_lokal_anwenden(ordner, name, roh, vorgabe, self.umbenennen);
            }
            // point 2c under Windows: the file is missing in the held folder; with a source it is made once, then read and checked
            // as at every start
            let Some(vorgabe) = self.vorgabe else {
                return Ok(None);
            };
            if self.ziel.file_name() != Some(name) {
                return Err(DATEI_UNSICHER);
            }
            einstellungen_anlegen(self.ziel, vorgabe)?;
            datei_lesen_im(ordner, name)
        }

        fn ersetzen(
            &mut self,
            ordner: &OwnedHandle,
            name: &OsStr,
            neben: &OsStr,
            roh: &[u8],
        ) -> Result<(), &'static str> {
            ersetzen_im(ordner, name, neben, roh, self.umbenennen)
        }
    }

    /// [`arbeitskopie_anwenden`] without the check of the path and with the step `umbenennen` (the seam of the tests); a missing file
    /// stays missing.
    #[cfg(test)]
    fn anwenden_mit(
        pfad: &str,
        stand: &Stand,
        wer: Option<&str>,
        umbenennen: &Umbenennen,
    ) -> Result<bool, &'static str> {
        anwenden_mit_vorgabe(pfad, stand, wer, umbenennen, None)
    }

    /// [`anwenden_mit`] with the source `vorgabe` of a missing file (point 2c under Windows).
    pub(super) fn anwenden_mit_vorgabe(
        pfad: &str,
        stand: &Stand,
        wer: Option<&str>,
        umbenennen: &Umbenennen,
        vorgabe: Option<&Vorgabe<'_>>,
    ) -> Result<bool, &'static str> {
        anwenden_kern(
            &mut WinAblage {
                umbenennen,
                vorgabe,
                ziel: Path::new(pfad),
            },
            pfad,
            stand,
            wer,
        )
    }

    /// The working copy under Windows (the steps of `crate::arbeitskopie::anwenden_kern`). A path with a `:` is refused: the form of
    /// the path in the start file is `/...` (contract `dienst`, section 21 point 10), which never has one, so no folder path opens a
    /// data stream. A path that starts with `\` or with two separators (`//`, `/\`) is refused as well: Windows reads it as a share
    /// (UNC, it would send the logon of the account to the server) or as a device path (`//?/GLOBALROOT/...`), never as a path on the
    /// drive of the working folder.
    ///
    /// # Errors
    /// The code of point 7 of the Nachtrag; the file stays unchanged.
    pub(crate) fn arbeitskopie_anwenden(
        pfad: &str,
        stand: &Stand,
        wer: Option<&str>,
    ) -> Result<bool, &'static str> {
        if pfad.contains(':') || matches!(pfad.as_bytes(), [b'\\', ..] | [b'/', b'/' | b'\\', ..]) {
            return Err(DATEI_UNSICHER);
        }
        // the data folders of the person first, before the settings file (decision of the orchestrator, 16.12.2026); never in a
        // test build, whose cases of this function would otherwise make folders in the real profile of the machine (the cases of
        // the data folders call `datenordner_anlegen_in` with their own paths)
        if !cfg!(test) {
            super::datenordner_der_person()?;
        }
        anwenden_mit_vorgabe(
            pfad,
            stand,
            wer,
            &umbenennen_echt,
            Some(&super::vorgabe_der_person),
        )
    }

    #[cfg(test)]
    #[allow(clippy::many_single_char_names)]
    mod tests {
        use std::fs;
        use std::os::windows::ffi::OsStrExt;
        use std::os::windows::fs::{symlink_dir, symlink_file};
        use std::path::PathBuf;
        use std::process::Command;

        use serde_json::{Value, json};

        use super::super::{
            SE_DACL_PRESENT, SE_DACL_PROTECTED, SYNCHRONIZE, datei_anlegen_eigen,
            ordner_anlegen_eigen,
        };
        use super::*;
        use crate::arbeitskopie::fall::{
            VORFUEHRUNG, gepolstert, grenzen, kanonisch, mit_effort, stand_wie_vorfuehrung,
        };

        /// A pseudonym of a person for the cases of 15.14.
        const PS: &str = "ps_0000000000000000000000000000a001";

        /// A folder of the test below `TEMP` with the own user as owner and the list of the own user alone (the counterpart of 0700);
        /// its rights are reset and it is removed on drop.
        struct Probe(PathBuf);

        impl Probe {
            fn neu(name: &str) -> Self {
                let p = std::env::temp_dir().join(format!("ak-{}-{name}", std::process::id()));
                let _ = Command::new("icacls")
                    .arg(&p)
                    .args(["/reset", "/t", "/c", "/q"])
                    .output();
                let _ = fs::remove_dir_all(&p);
                ordner_anlegen_eigen(&p).expect("folder of the own user");
                Self(p)
            }

            /// The file `einst.json` with `inhalt`, as the own user alone with read and write (the counterpart of 0600).
            fn datei(&self, inhalt: &[u8]) -> PathBuf {
                self.datei_namens("einst.json", inhalt)
            }

            fn datei_namens(&self, name: &str, inhalt: &[u8]) -> PathBuf {
                let d = self.0.join(name);
                datei_anlegen_eigen(&d, inhalt).expect("file");
                d
            }

            /// The names in the folder, sorted.
            fn namen(&self) -> Vec<String> {
                let mut n: Vec<String> = fs::read_dir(&self.0)
                    .expect("list")
                    .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
                    .collect();
                n.sort();
                n
            }
        }

        impl Drop for Probe {
            fn drop(&mut self) {
                let _ = Command::new("icacls")
                    .arg(&self.0)
                    .args(["/reset", "/t", "/c", "/q"])
                    .output();
                let _ = fs::remove_dir_all(&self.0);
            }
        }

        fn text(p: &Path) -> &str {
            p.to_str().expect("utf8")
        }

        fn anwenden(p: &Path, stand: &Stand) -> Result<bool, &'static str> {
            anwenden_mit(text(p), stand, None, &umbenennen_echt)
        }

        fn nutzer() -> String {
            std::env::var("USERNAME").expect("USERNAME")
        }

        fn befehl(programm: &str, a: &[&OsStr]) -> bool {
            Command::new(programm)
                .args(a)
                .output()
                .is_ok_and(|x| x.status.success())
        }

        fn icacls(p: &Path, a: &[&str]) {
            let mut v: Vec<&OsStr> = vec![p.as_os_str()];
            v.extend(a.iter().map(OsStr::new));
            assert!(befehl("icacls", &v), "icacls {a:?}");
        }

        fn junction(link: &Path, ziel: &Path) {
            assert!(
                befehl(
                    "cmd",
                    &[
                        OsStr::new("/c"),
                        OsStr::new("mklink"),
                        OsStr::new("/J"),
                        link.as_os_str(),
                        ziel.as_os_str()
                    ]
                ),
                "mklink /J"
            );
        }

        /// The short name (8.3) of the last member of `p`; one is set with `fsutil` when the volume made none.
        fn kurzname(p: &Path, wunsch: &str) -> String {
            #[link(name = "kernel32")]
            unsafe extern "system" {
                fn GetShortPathNameW(lang: *const u16, kurz: *mut u16, laenge: u32) -> u32;
            }
            let lang: Vec<u16> = p.as_os_str().encode_wide().chain([0]).collect();
            let lesen = || {
                let mut kurz = vec![0_u16; 1024];
                // SAFETY: `lang` ends with NUL; `kurz` holds 1024 characters, its length is passed.
                let n = unsafe { GetShortPathNameW(lang.as_ptr(), kurz.as_mut_ptr(), 1024) };
                kurz.truncate(usize::try_from(n).unwrap_or(0));
                let text = String::from_utf16(&kurz).expect("utf16");
                text.rsplit('\\').next().unwrap_or("").to_owned()
            };
            let lang_name = p.file_name().and_then(|n| n.to_str()).expect("name");
            let k = lesen();
            if !k.is_empty() && k != lang_name {
                return k;
            }
            assert!(
                befehl(
                    "fsutil",
                    &[
                        OsStr::new("file"),
                        OsStr::new("setshortname"),
                        p.as_os_str(),
                        OsStr::new(wunsch)
                    ]
                ),
                "fsutil file setshortname"
            );
            let k = lesen();
            assert_ne!(k, lang_name, "the volume gives no short name");
            k
        }

        /// The file id (volume, high and low index) and the time of the last write of `p`, read at an open handle.
        fn kennung(p: &Path) -> (u32, u32, u32, u64) {
            let f = OpenOptions::new()
                .access_mode(FILE_READ_ATTRIBUTES | SYNCHRONIZE)
                .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | super::super::FILE_SHARE_DELETE)
                .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
                .open(p)
                .expect("open");
            let i = info_von(&OwnedHandle::from(f)).expect("info");
            let zeit =
                std::os::windows::fs::MetadataExt::last_write_time(&fs::metadata(p).expect("meta"));
            (i.volume, i.index_hoch, i.index_tief, zeit)
        }

        /// The owner and the list of `p`, read at an open handle.
        fn sicherheit_von(p: &Path) -> Sicherheit {
            let f = OpenOptions::new()
                .access_mode(READ_CONTROL | FILE_READ_ATTRIBUTES)
                .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | super::super::FILE_SHARE_DELETE)
                .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
                .open(p)
                .expect("open");
            sicherheit_lesen(&f).expect("list")
        }

        #[test]
        fn w_t1_the_same_bytes_write_nothing() {
            let o = Probe::neu("t1");
            let d = o.datei(&kanonisch());
            let vorher = kennung(&d);
            assert_eq!(anwenden(&d, &stand_wie_vorfuehrung()), Ok(false));
            assert_eq!(kennung(&d), vorher);
            assert_eq!(fs::read(&d).expect("read"), kanonisch());
            assert_eq!(o.namen(), ["einst.json"]);
        }

        #[test]
        fn w_t2_without_values_of_the_company_the_file_is_narrowed_and_written() {
            let o = Probe::neu("t2");
            let d = o.datei(&mit_effort());
            let vorher = kennung(&d);
            assert_eq!(anwenden(&d, &Stand::default()), Ok(true));
            let neu: Value = serde_json::from_slice(&fs::read(&d).expect("read")).expect("JSON");
            assert!(neu.get("effort").is_none());
            let id = |k: (u32, u32, u32, u64)| (k.0, k.1, k.2);
            assert_ne!(id(kennung(&d)), id(vorher), "a new file");
            let eigen = eigene_sid().expect("sid");
            let s = sicherheit_von(&d);
            assert_eq!(s.besitzer.as_deref(), Some(eigen.as_slice()));
            assert!(s.geschuetzt);
            let l = s.eintraege.expect("list");
            assert_eq!(l.len(), 1);
            assert_eq!(l[0].typ, ACCESS_ALLOWED_ACE_TYPE);
            assert_eq!(l[0].sid.as_deref(), Some(eigen.as_slice()));
            assert_eq!(o.namen(), ["einst.json"]);
            assert_eq!(anwenden(&d, &Stand::default()), Ok(false));
        }

        #[test]
        fn w_t3_with_the_values_of_the_company_an_effort_stays_selectable() {
            let o = Probe::neu("t3");
            let d = o.datei(VORFUEHRUNG.as_bytes());
            assert_eq!(anwenden(&d, &stand_wie_vorfuehrung()), Ok(true));
            let neu: Value = serde_json::from_slice(&fs::read(&d).expect("read")).expect("JSON");
            assert_eq!(neu["effort"]["grenzen"], grenzen());
        }

        #[test]
        fn w_t4_a_link_as_the_file_is_unsafe_and_the_target_stays() {
            let o = Probe::neu("t4");
            let ziel = o.datei_namens("ziel.json", VORFUEHRUNG.as_bytes());
            let d = o.0.join("einst.json");
            symlink_file(&ziel, &d).expect("link (needs the privilege to make links)");
            assert_eq!(
                anwenden(&d, &Stand::default()),
                Err(DATEI_UNSICHER),
                "a symbolic link"
            );
            assert_eq!(fs::read_to_string(&ziel).expect("read"), VORFUEHRUNG);
            assert!(
                fs::symlink_metadata(&d)
                    .expect("meta")
                    .file_type()
                    .is_symlink()
            );
            assert_eq!(o.namen(), ["einst.json", "ziel.json"]);
        }

        #[test]
        fn w_t5_to_t7_a_link_a_junction_and_a_mount_point_as_the_folder_are_unsafe() {
            let o = Probe::neu("t5");
            let echt = o.0.join("echt");
            ordner_anlegen_eigen(&echt).expect("folder");
            datei_anlegen_eigen(&echt.join("einst.json"), VORFUEHRUNG.as_bytes()).expect("file");
            // a symbolic link
            let verweis = o.0.join("verweis");
            symlink_dir(&echt, &verweis).expect("link (needs the privilege to make links)");
            assert_eq!(
                anwenden(&verweis.join("einst.json"), &Stand::default()),
                Err(DATEI_UNSICHER),
                "symbolic link"
            );
            // a junction
            let knoten = o.0.join("knoten");
            junction(&knoten, &echt);
            assert_eq!(
                anwenden(&knoten.join("einst.json"), &Stand::default()),
                Err(DATEI_UNSICHER),
                "junction"
            );
            // a mount point: the volume of the test folder as the target of a junction (the tag of a mount point is that of a
            // junction; `mountvol` and `mklink /J` write the same reparse point)
            let punkt = o.0.join("punkt");
            let laufwerk: PathBuf = o.0.components().take(2).collect();
            let liste = Command::new("mountvol")
                .arg(&laufwerk)
                .arg("/L")
                .output()
                .expect("mountvol /L");
            let volume = String::from_utf8_lossy(&liste.stdout).trim().to_owned();
            assert!(
                volume.starts_with("\\\\?\\Volume{"),
                "volume name: {volume}"
            );
            junction(&punkt, Path::new(&volume));
            assert_eq!(
                anwenden(&punkt.join("einst.json"), &Stand::default()),
                Err(DATEI_UNSICHER),
                "mount point"
            );
            fs::remove_dir(&punkt).expect("remove the mount point");
            assert_eq!(
                fs::read_to_string(echt.join("einst.json")).expect("read"),
                VORFUEHRUNG
            );
        }

        #[test]
        fn w_t8_an_af_unix_entry_as_the_file_is_unsafe() {
            let o = Probe::neu("t8");
            let d = o.0.join("einst.json");
            let hoerer = super::super::UnixListener::binden(&d).expect("bind");
            assert_eq!(anwenden(&d, &Stand::default()), Err(DATEI_UNSICHER));
            drop(hoerer);
            let _ = fs::remove_file(&d);
        }

        #[test]
        fn w_t9_another_owner_or_another_list_of_the_file_is_unsafe() {
            let o = Probe::neu("t9");
            let d = o.datei(VORFUEHRUNG.as_bytes());
            // another owner: the administrators (set by the elevated account)
            icacls(&d, &["/setowner", "*S-1-5-32-544"]);
            assert_eq!(
                anwenden(&d, &Stand::default()),
                Err(DATEI_UNSICHER),
                "owner"
            );
            fs::remove_file(&d).expect("remove");
            // `Users` may read
            let d = o.datei(VORFUEHRUNG.as_bytes());
            icacls(&d, &["/grant", "*S-1-5-32-545:(R)"]);
            assert_eq!(
                anwenden(&d, &Stand::default()),
                Err(DATEI_UNSICHER),
                "Users (R)"
            );
            fs::remove_file(&d).expect("remove");
            // the list is not protected
            let d = o.datei(VORFUEHRUNG.as_bytes());
            icacls(&d, &["/inheritance:e"]);
            assert_eq!(
                anwenden(&d, &Stand::default()),
                Err(DATEI_UNSICHER),
                "not protected"
            );
            fs::remove_file(&d).expect("remove");
            // the own user holds read alone (the counterpart of 0400)
            let d = o.datei(VORFUEHRUNG.as_bytes());
            icacls(
                &d,
                &["/inheritance:r", "/grant:r", &format!("{}:(R)", nutzer())],
            );
            assert_eq!(
                anwenden(&d, &Stand::default()),
                Err(DATEI_UNSICHER),
                "read only"
            );
        }

        #[test]
        fn w_t10_a_folder_that_others_may_change_is_unsafe() {
            for (name, grant, sicher) in [
                ("users-w", "*S-1-5-32-545:(W)", false),
                ("users-m", "*S-1-5-32-545:(M)", false),
                ("jeder-f", "*S-1-1-0:(F)", false),
                ("users-rx", "*S-1-5-32-545:(RX)", true),
                ("users-nur-vererbend", "*S-1-5-32-545:(OI)(CI)(IO)(M)", true),
            ] {
                let o = Probe::neu(&format!("t10-{name}"));
                let d = o.datei(VORFUEHRUNG.as_bytes());
                icacls(&o.0, &["/grant", grant]);
                let erwartet = if sicher {
                    Ok(true)
                } else {
                    Err(DATEI_UNSICHER)
                };
                assert_eq!(anwenden(&d, &Stand::default()), erwartet, "{name}");
            }
            // the owner of the folder (Entscheid E2): another account may always change the list of what it owns
            for (name, besitzer, sicher) in [
                ("besitzer-users", "*S-1-5-32-545", false),
                ("besitzer-administratoren", "*S-1-5-32-544", true),
            ] {
                let o = Probe::neu(&format!("t10-{name}"));
                let d = o.datei(VORFUEHRUNG.as_bytes());
                icacls(&o.0, &["/setowner", besitzer]);
                let erwartet = if sicher {
                    Ok(true)
                } else {
                    Err(DATEI_UNSICHER)
                };
                assert_eq!(anwenden(&d, &Stand::default()), erwartet, "{name}");
            }
        }

        #[test]
        #[allow(clippy::print_stdout)]
        fn w_t11_a_folder_without_a_right_of_the_own_user_is_unsafe_also_with_backup_rights() {
            // an elevated session over ssh holds `SeBackupPrivilege`: the first open of the folder by its path (backup intent) may
            // succeed, the second one relative to it must not; the list decides
            let o = Probe::neu("t11");
            let d = o.datei(VORFUEHRUNG.as_bytes());
            icacls(
                &o.0,
                &["/inheritance:r", "/grant:r", "*S-1-5-18:(OI)(CI)(F)"],
            );
            icacls(&o.0, &["/remove:g", &nutzer()]);
            // the case says something only when the first open succeeds: else the second open is never reached
            let erst = ordner_erst_oeffnen(&o.0);
            if matches!(erst, Ok(Some(_))) {
                assert_eq!(
                    ordner_halten(&o.0).err(),
                    Some(DATEI_UNSICHER),
                    "the second open without backup intent is refused"
                );
            } else {
                println!(
                    "W-T11|nicht_aussagekraeftig|the first open of the folder failed ({erst:?}): no backup right in this session"
                );
            }
            drop(erst);
            assert_eq!(anwenden(&d, &Stand::default()), Err(DATEI_UNSICHER));
            icacls(&o.0, &["/grant", &format!("{}:(OI)(CI)(F)", nutzer())]);
            assert_eq!(fs::read_to_string(&d).expect("read"), VORFUEHRUNG);
        }

        #[test]
        fn w_t12_a_missing_file_or_folder_writes_nothing() {
            let o = Probe::neu("t12");
            assert_eq!(
                anwenden(&o.0.join("einst.json"), &Stand::default()),
                Ok(false)
            );
            assert_eq!(
                anwenden(&o.0.join("nicht-da").join("einst.json"), &Stand::default()),
                Ok(false)
            );
            assert!(o.namen().is_empty(), "nothing made");
        }

        #[test]
        fn w_t13_a_folder_for_the_file_and_a_file_for_the_folder_are_unsafe() {
            let o = Probe::neu("t13");
            let d = o.0.join("einst.json");
            ordner_anlegen_eigen(&d).expect("folder in its place");
            assert_eq!(anwenden(&d, &Stand::default()), Err(DATEI_UNSICHER));
            fs::remove_dir(&d).expect("remove");
            let datei = o.datei_namens("datei", b"x");
            assert_eq!(
                anwenden(&datei.join("einst.json"), &Stand::default()),
                Err(DATEI_UNSICHER)
            );
        }

        #[test]
        fn w_t14_a_failed_rename_keeps_the_old_file_and_leaves_no_side_file() {
            let o = Probe::neu("t14");
            let d = o.datei(VORFUEHRUNG.as_bytes());
            let vorher = kennung(&d);
            let scheitert =
                |_: &OwnedHandle, _: &File, _: &[u16]| Err(io::Error::from_raw_os_error(112));
            assert_eq!(
                anwenden_mit(text(&d), &Stand::default(), None, &scheitert),
                Err(DATEI_SCHREIBEN)
            );
            assert_eq!(kennung(&d), vorher);
            assert_eq!(fs::read_to_string(&d).expect("read"), VORFUEHRUNG);
            assert_eq!(o.namen(), ["einst.json"]);
        }

        #[test]
        fn w_t15_t16_a_target_open_without_delete_sharing_fails_and_with_it_works() {
            let o = Probe::neu("t15");
            let d = o.datei(VORFUEHRUNG.as_bytes());
            // open for reading and writing, sharing read and write only: the target cannot be replaced
            let offen = OpenOptions::new()
                .read(true)
                .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
                .open(&d)
                .expect("open");
            assert_eq!(anwenden(&d, &Stand::default()), Err(DATEI_SCHREIBEN));
            drop(offen);
            assert_eq!(fs::read_to_string(&d).expect("read"), VORFUEHRUNG);
            assert_eq!(o.namen(), ["einst.json"]);
            // with `FILE_SHARE_DELETE` the replacement works (POSIX semantics)
            let offen = OpenOptions::new()
                .read(true)
                .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | super::super::FILE_SHARE_DELETE)
                .open(&d)
                .expect("open");
            assert_eq!(anwenden(&d, &Stand::default()), Ok(true));
            drop(offen);
            assert_eq!(o.namen(), ["einst.json"]);
        }

        #[test]
        fn w_t17_a_read_only_target_fails_and_stays() {
            let o = Probe::neu("t17");
            let d = o.datei(VORFUEHRUNG.as_bytes());
            let mut rechte = fs::metadata(&d).expect("meta").permissions();
            rechte.set_readonly(true);
            fs::set_permissions(&d, rechte).expect("read only");
            assert_eq!(anwenden(&d, &Stand::default()), Err(DATEI_SCHREIBEN));
            let attrib = Command::new("attrib")
                .arg("-R")
                .arg(&d)
                .output()
                .expect("attrib");
            assert!(attrib.status.success());
            assert_eq!(fs::read_to_string(&d).expect("read"), VORFUEHRUNG);
            assert_eq!(o.namen(), ["einst.json"]);
        }

        #[test]
        fn w_t18_a_swap_between_check_and_rename_replaces_the_link_and_the_target_stays() {
            let o = Probe::neu("t18");
            let draussen = Probe::neu("t18-draussen");
            let ziel = draussen.datei_namens("ziel.json", b"GEHEIM");
            let d = o.datei(VORFUEHRUNG.as_bytes());
            // the seam swaps the name for a link to a file outside, then makes the real rename
            let (d_tausch, ziel_tausch) = (d.clone(), ziel.clone());
            let tausch = move |ordner: &OwnedHandle, datei: &File, name: &[u16]| {
                fs::remove_file(&d_tausch).expect("remove");
                symlink_file(&ziel_tausch, &d_tausch).expect("link");
                umbenennen_echt(ordner, datei, name)
            };
            let ergebnis = anwenden_mit(text(&d), &Stand::default(), None, &tausch);
            assert_eq!(ergebnis, Ok(true));
            assert_eq!(fs::read(&ziel).expect("read"), b"GEHEIM");
            assert!(
                !fs::symlink_metadata(&d)
                    .expect("meta")
                    .file_type()
                    .is_symlink()
            );
            assert_eq!(o.namen(), ["einst.json"]);
        }

        #[test]
        fn w_t19_an_existing_side_file_fails_and_stays() {
            let o = Probe::neu("t19");
            let d = o.datei(VORFUEHRUNG.as_bytes());
            let neben = format!(".einst.json.neu.{}", std::process::id());
            let tot = o.0.join(&neben);
            symlink_file(o.0.join("nicht-da"), &tot).expect("dead link");
            assert_eq!(anwenden(&d, &Stand::default()), Err(DATEI_SCHREIBEN));
            assert!(
                fs::symlink_metadata(&tot)
                    .expect("meta")
                    .file_type()
                    .is_symlink()
            );
            assert_eq!(fs::read_to_string(&d).expect("read"), VORFUEHRUNG);
            fs::remove_file(&tot).expect("remove");
            fs::write(&tot, b"alt").expect("file");
            assert_eq!(anwenden(&d, &Stand::default()), Err(DATEI_SCHREIBEN));
            assert_eq!(fs::read(&tot).expect("read"), b"alt");
        }

        #[test]
        fn w_t20_a_hard_link_to_the_file_keeps_the_old_bytes() {
            let o = Probe::neu("t20");
            let d = o.datei(VORFUEHRUNG.as_bytes());
            let zweiter = o.0.join("zweiter.json");
            fs::hard_link(&d, &zweiter).expect("hard link");
            assert_eq!(anwenden(&d, &Stand::default()), Ok(true));
            assert_eq!(fs::read_to_string(&zweiter).expect("read"), VORFUEHRUNG);
            assert_ne!(fs::read(&d).expect("read"), VORFUEHRUNG.as_bytes());
        }

        #[test]
        fn w_t21_a_name_with_a_stream_a_device_or_a_dot_is_unsafe() {
            let o = Probe::neu("t21");
            let d = o.datei(VORFUEHRUNG.as_bytes());
            for name in [
                "einst.json:x",
                "CON",
                "einst.json.",
                "einst.json ",
                "NUL.json",
            ] {
                assert_eq!(
                    anwenden_mit(
                        text(&o.0.join(name)),
                        &Stand::default(),
                        None,
                        &umbenennen_echt
                    ),
                    Err(DATEI_UNSICHER),
                    "{name}"
                );
            }
            assert_eq!(
                arbeitskopie_anwenden(&format!("{}:x", text(&d)), &Stand::default(), None),
                Err(DATEI_UNSICHER),
                "a path with a colon"
            );
            assert_eq!(
                arbeitskopie_anwenden(text(&d), &Stand::default(), None),
                Err(DATEI_UNSICHER),
                "a path with a drive letter has a colon"
            );
            // a share (UNC) or a device path, never a path on the drive of the working folder; the path of the folder without its
            // drive (`/Users/...`) is the form of the start file and works
            let ohne_laufwerk = text(&d)
                .split_once(':')
                .map_or(String::new(), |(_, r)| r.replace('\\', "/"));
            for pfad in [
                format!("/{ohne_laufwerk}"),
                format!("/\\{ohne_laufwerk}"),
                format!("\\{ohne_laufwerk}"),
                "//localhost/C$/einst.json".to_owned(),
                "//?/GLOBALROOT/Device/HarddiskVolume1/einst.json".to_owned(),
                "\\\\localhost\\C$\\einst.json".to_owned(),
            ] {
                assert_eq!(
                    arbeitskopie_anwenden(&pfad, &Stand::default(), None),
                    Err(DATEI_UNSICHER),
                    "{pfad}"
                );
            }
            assert_eq!(fs::read_to_string(&d).expect("read"), VORFUEHRUNG);
            assert_eq!(
                arbeitskopie_anwenden(&ohne_laufwerk, &Stand::default(), None),
                Ok(true),
                "the form of the start file"
            );
        }

        #[test]
        fn w_t22_the_short_name_of_the_file_is_unsafe() {
            let o = Probe::neu("t22");
            let d = o.datei_namens(
                "lang-genug-fuer-einen-kurznamen.json",
                VORFUEHRUNG.as_bytes(),
            );
            let kurz_name = kurzname(&d, "LANGGE~1.JSO");
            assert_ne!(
                kurz_name.to_lowercase(),
                "lang-genug-fuer-einen-kurznamen.json"
            );
            let ueber_kurz = o.0.join(&kurz_name);
            assert_eq!(
                anwenden(&ueber_kurz, &Stand::default()),
                Err(DATEI_UNSICHER),
                "{kurz_name}"
            );
            assert_eq!(fs::read_to_string(&d).expect("read"), VORFUEHRUNG);
        }

        #[test]
        fn w_t23_a_long_folder_path_works_and_a_long_name_fails_without_a_rest() {
            let o = Probe::neu("t23");
            // more than 4 200 characters: the normalized name of the file has more than 8 400 bytes, so a buffer of `name_stimmt` that
            // is not its full 65 600 bytes fails here
            let mut tief = o.0.clone();
            for _ in 0..140 {
                tief.push("abcdefghijabcdefghijabcdefghij");
            }
            assert!(tief.as_os_str().len() > 4200);
            // `std` takes the long form of a path of more than 260 characters
            fs::create_dir_all(&tief).expect("deep folder");
            let d = tief.join("einst.json");
            datei_anlegen_eigen(&d, VORFUEHRUNG.as_bytes()).expect("file");
            assert_eq!(anwenden(&d, &Stand::default()), Ok(true));
            // a name of 255 characters: the side file with its extra characters has a name that is too long
            let name = format!("{}.json", "n".repeat(250));
            let d2 = o.datei_namens(&name, VORFUEHRUNG.as_bytes());
            assert_eq!(anwenden(&d2, &Stand::default()), Err(DATEI_SCHREIBEN));
            assert_eq!(
                o.namen(),
                ["abcdefghijabcdefghijabcdefghij".to_owned(), name]
            );
        }

        #[test]
        fn w_t24_the_cases_of_regelebenen_15_14_over_the_working_copy() {
            // version 1 stays; invalid (form, null, big) stays; a loader error gives its code; version 3 without a person is off
            let o = Probe::neu("t24");
            let fall: Value = serde_json::from_str(include_str!(
                "../../../../spec/einstellungen/faelle/gueltig-fassung-1.json"
            ))
            .expect("case");
            let fassung_1 = fall["text"].as_str().expect("text").as_bytes().to_vec();
            for (name, roh) in [
                ("fassung 1", fassung_1),
                ("form", br#"{"fassung": 1, "routen": 5}"#.to_vec()),
                ("null", b"null".to_vec()),
                ("gross", gepolstert(65_537, false)),
            ] {
                let d = o.datei(&roh);
                let vorher = kennung(&d);
                assert_eq!(anwenden(&d, &stand_wie_vorfuehrung()), Ok(false), "{name}");
                assert_eq!(kennung(&d), vorher, "{name}");
                assert_eq!(fs::read(&d).expect("read"), roh, "{name}");
                fs::remove_file(&d).expect("remove");
            }
            let d = o.datei(&mit_effort());
            let mut stand = stand_wie_vorfuehrung();
            stand.werte.firma.insert(
                "effort.grenzen".to_owned(),
                json!([{"harness": "claude", "klasse": "gibt-es-nicht", "erlaubt": ["low"]}]),
            );
            assert_eq!(anwenden(&d, &stand), Err("ebenen.firmenwert_ungueltig"));
            assert_eq!(fs::read(&d).expect("read"), mit_effort());
            fs::remove_file(&d).expect("remove");
            // version 3: without a person the field is off; with a person and the company on it is on, off when the person is off
            let mut drei: Value = serde_json::from_str(VORFUEHRUNG).expect("JSON");
            drei["fassung"] = json!(3);
            let roh = serde_json::to_vec(&drei).expect("bytes");
            let herab = regelebenen::einstellungsdatei::HERABSTUFEN;
            let mut stand = stand_wie_vorfuehrung();
            stand.werte.firma.insert(herab.to_owned(), json!(true));
            for (wer, person, an) in [
                (None, None, false),
                (Some(PS), None, true),
                (Some(PS), Some(true), true),
                (Some(PS), Some(false), false),
            ] {
                let mut s = stand.clone();
                if let Some(p) = person {
                    s.werte.nutzer.insert(
                        PS.to_owned(),
                        serde_json::from_value(json!({ herab: p })).expect("map"),
                    );
                }
                let d = o.datei(&roh);
                assert_eq!(anwenden_mit(text(&d), &s, wer, &umbenennen_echt), Ok(true));
                let neu: Value =
                    serde_json::from_slice(&fs::read(&d).expect("read")).expect("JSON");
                assert_eq!(neu["herabstufen"], json!({"an": an}), "{wer:?} {person:?}");
                fs::remove_file(&d).expect("remove");
            }
            // version 2 with a person has no field; a file at the bound of 65 536 bytes is read whole
            let d = o.datei(VORFUEHRUNG.as_bytes());
            assert_eq!(
                anwenden_mit(text(&d), &stand, Some(PS), &umbenennen_echt),
                Ok(true)
            );
            let neu: Value = serde_json::from_slice(&fs::read(&d).expect("read")).expect("JSON");
            assert!(neu.get("herabstufen").is_none());
            fs::remove_file(&d).expect("remove");
            let d = o.datei(&gepolstert(65_536, true));
            assert_eq!(anwenden(&d, &stand_wie_vorfuehrung()), Ok(true));
            assert_eq!(fs::read(&d).expect("read"), kanonisch());
        }

        #[test]
        fn w_t25_the_working_copy_writes_nothing_to_stderr_or_stdout() {
            // the code of the module, up to its tests, has no write to stderr or stdout (a check of the source, as under Unix)
            let quelle = include_str!("windows.rs");
            let anfang = quelle
                .find(concat!("mod ", "arbeitskopie {"))
                .expect("the module");
            let ende = quelle[anfang..]
                .find(concat!("#[cfg(", "test)]"))
                .expect("its tests");
            let code = &quelle[anfang..anfang + ende];
            for verboten in [
                concat!("io::", "stderr"),
                concat!("io::", "stdout"),
                concat!("eprint", "ln!"),
                concat!("eprint", "!("),
                concat!("print", "ln!"),
                concat!("dbg", "!("),
            ] {
                assert!(!code.contains(verboten), "{verboten}");
            }
        }

        /// The side file has the own user as owner and the protected list of the own user alone from its making on, also in a folder
        /// whose inherited entries let `Users` change what is made in it (`(OI)(CI)(IO)(M)`, a safe folder by Entscheid E7): no other
        /// account can open it before its list is set.
        #[test]
        fn w_t26_the_side_file_never_has_the_inherited_list_of_the_folder() {
            let o = Probe::neu("t26");
            icacls(&o.0, &["/grant", "*S-1-5-32-545:(OI)(CI)(IO)(M)"]);
            let ordner = ordner_pruefen(&o.0).expect("a safe folder").expect("there");
            let neben: Vec<u16> = ".einst.json.neu.t26".encode_utf16().collect();
            let datei = neben_anlegen(&ordner, &neben).expect("side file");
            let s = sicherheit_lesen(&datei).expect("list");
            let eigen = eigene_sid().expect("own SID");
            assert!(
                super::super::genau_eigen(&s, &eigen),
                "owner and list of the side file at its making"
            );
            assert!(loeschen_vermerken(&datei), "the system took the mark");
            drop(datei);
            drop(ordner);
            assert!(o.namen().is_empty(), "the side file is gone");
        }

        /// A side file whose mark for deletion failed stays, closed to other accounts, and harms nothing (the reasons at `ersetzen_im`):
        /// the mark at a handle without `DELETE` reports the failure; the rest has the protected list of the own user alone; a run with
        /// the same pid fails without touching it or the file; a run with another pid (after a restart) writes the file beside it.
        #[test]
        fn w_t28_a_side_file_left_by_a_failed_mark_stays_closed_and_harms_nothing() {
            let o = Probe::neu("t28");
            let d = o.datei(VORFUEHRUNG.as_bytes());
            let name = format!(".einst.json.neu.{}", std::process::id());
            let ordner = ordner_pruefen(&o.0).expect("a safe folder").expect("there");
            let breit: Vec<u16> = name.encode_utf16().collect();
            let mut datei = neben_anlegen(&ordner, &breit).expect("side file");
            datei.write_all(b"{\"halb").expect("part of the bytes");
            drop(datei);
            drop(ordner);
            let rest = o.0.join(&name);
            let ohne_loeschen = File::open(&rest).expect("open for reading");
            assert!(
                !loeschen_vermerken(&ohne_loeschen),
                "the failed mark is reported"
            );
            let s = sicherheit_lesen(&ohne_loeschen).expect("list");
            assert!(
                super::super::genau_eigen(&s, &eigene_sid().expect("own SID")),
                "owner and list of the rest"
            );
            drop(ohne_loeschen);
            assert_eq!(o.namen(), [name.as_str(), "einst.json"]);
            // the same pid: fail closed, both files stay
            assert_eq!(anwenden(&d, &Stand::default()), Err(DATEI_SCHREIBEN));
            assert_eq!(fs::read_to_string(&d).expect("read"), VORFUEHRUNG);
            assert_eq!(fs::read(&rest).expect("read"), b"{\"halb");
            // another pid: the file is written, the rest stays as it is
            let andere = o.0.join(".einst.json.neu.1");
            fs::rename(&rest, &andere).expect("rename");
            assert_eq!(anwenden(&d, &Stand::default()), Ok(true));
            assert_ne!(fs::read(&d).expect("read"), VORFUEHRUNG.as_bytes());
            assert_eq!(fs::read(&andere).expect("read"), b"{\"halb");
            assert_eq!(o.namen(), [".einst.json.neu.1", "einst.json"]);
        }

        /// The first open of the folder by its path, on its own: a file, a symbolic link to a folder and a junction are refused; a name
        /// the system refuses (`?`, `ERROR_INVALID_NAME`) is an error and no missing folder; a missing folder is `None`.
        #[test]
        fn w_t29_the_first_open_of_the_folder_refuses_a_file_a_link_and_a_bad_name() {
            let o = Probe::neu("t29");
            let echt = o.0.join("echt");
            ordner_anlegen_eigen(&echt).expect("folder");
            assert!(
                matches!(ordner_erst_oeffnen(&echt), Ok(Some(_))),
                "a folder"
            );
            assert!(
                matches!(ordner_erst_oeffnen(&o.0.join("fehlt")), Ok(None)),
                "a missing folder"
            );
            let datei = o.datei_namens("datei", b"x");
            assert_eq!(
                ordner_erst_oeffnen(&datei).err(),
                Some(DATEI_UNSICHER),
                "a file"
            );
            let verweis = o.0.join("verweis");
            symlink_dir(&echt, &verweis).expect("link (needs the privilege to make links)");
            assert_eq!(
                ordner_erst_oeffnen(&verweis).err(),
                Some(DATEI_UNSICHER),
                "symbolic link"
            );
            let knoten = o.0.join("knoten");
            junction(&knoten, &echt);
            assert_eq!(
                ordner_erst_oeffnen(&knoten).err(),
                Some(DATEI_UNSICHER),
                "junction"
            );
            assert_eq!(
                ordner_erst_oeffnen(&o.0.join("a?b")).err(),
                Some(DATEI_UNSICHER),
                "a name with `?`"
            );
        }

        /// A folder whose list denies the own user traversing (`FILE_TRAVERSE`, `icacls (X)`) is unsafe: the second open asks that
        /// right and the list decides; a denying entry alone passes the rule of the list ([`ordner_liste_gut`]).
        #[test]
        fn w_t30_a_folder_whose_list_denies_traversing_to_the_own_user_is_unsafe() {
            let o = Probe::neu("t30");
            let d = o.datei(VORFUEHRUNG.as_bytes());
            icacls(&o.0, &["/deny", &format!("{}:(X)", nutzer())]);
            assert_eq!(ordner_pruefen(&o.0).err(), Some(DATEI_UNSICHER));
            assert_eq!(anwenden(&d, &Stand::default()), Err(DATEI_UNSICHER));
            icacls(&o.0, &["/remove:d", &nutzer()]);
            assert!(
                matches!(ordner_pruefen(&o.0), Ok(Some(_))),
                "without the entry"
            );
            assert_eq!(fs::read_to_string(&d).expect("read"), VORFUEHRUNG);
        }

        /// A symbolic link as the file is unsafe also when the link itself has the own user as owner and the protected list of the own
        /// user alone, so that owner and list do not refuse it: its handle is a reparse point.
        #[test]
        fn w_t31_a_link_with_the_list_of_the_own_user_as_the_file_is_unsafe() {
            let o = Probe::neu("t31");
            let ziel = o.datei_namens("ziel.json", VORFUEHRUNG.as_bytes());
            let d = o.0.join("einst.json");
            symlink_file(&ziel, &d).expect("link (needs the privilege to make links)");
            let link = OpenOptions::new()
                .access_mode(READ_CONTROL | WRITE_DAC | WRITE_OWNER)
                .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
                .open(&d)
                .expect("open the link itself");
            liste_eigen_setzen(&link, false).expect("owner and list of the link");
            drop(link);
            let s = sicherheit_von(&d);
            let eigen = eigene_sid().expect("sid");
            assert_eq!(
                s.besitzer.as_deref(),
                Some(eigen.as_slice()),
                "owner of the link"
            );
            assert!(datei_liste_gut(&s, &eigen), "list of the link");
            assert_eq!(
                anwenden(&d, &Stand::default()),
                Err(DATEI_UNSICHER),
                "a symbolic link"
            );
            assert_eq!(fs::read_to_string(&ziel).expect("read"), VORFUEHRUNG);
            assert_eq!(o.namen(), ["einst.json", "ziel.json"]);
        }

        /// The step that replaces the file refuses a bad name or a bad side name by itself, before it makes anything (in the whole run
        /// [`datei_lesen_im`] refuses a bad name before).
        #[test]
        fn w_t32_the_replace_step_refuses_a_bad_name_or_side_name_by_itself() {
            let o = Probe::neu("t32");
            let ordner = ordner_pruefen(&o.0).expect("a safe folder").expect("there");
            for (name, neben) in [
                ("einst.", ".einst.neu.1"),
                ("einst.json", ".einst.json:neu"),
            ] {
                assert_eq!(
                    ersetzen_im(
                        &ordner,
                        OsStr::new(name),
                        OsStr::new(neben),
                        b"{}",
                        &umbenennen_echt
                    ),
                    Err(DATEI_SCHREIBEN),
                    "{name} {neben}"
                );
            }
            drop(ordner);
            assert!(o.namen().is_empty(), "nothing made");
        }

        /// The flags of each word built with `|` in this module and in [`NeuEigen::beschreibung`] have no bit in common, so `|` and `^`
        /// give the same word (mutants/dienst.liste names this test for those mutants). A flag that later shares a bit with another of
        /// its word breaks this test; a new `|` in one of these words extends its group here in the same commit.
        #[test]
        fn flaggen_ohne_gemeinsames_bit() {
            fn paarweise_disjunkt(flaggen: &[u32]) -> bool {
                flaggen
                    .iter()
                    .enumerate()
                    .all(|(i, a)| *a != 0 && flaggen[i + 1..].iter().all(|b| a & b == 0))
            }
            fn oder(flaggen: &[u32]) -> u32 {
                flaggen.iter().fold(0, |w, f| w | f)
            }
            // the helper itself: disjoint words pass, a shared bit, a word twice and a word inside another do not
            assert!(paarweise_disjunkt(&[]));
            assert!(paarweise_disjunkt(&[1, 2, 4, 0x8000_0000]));
            assert!(!paarweise_disjunkt(&[1, 3]));
            assert!(!paarweise_disjunkt(&[2, 2]));
            assert!(!paarweise_disjunkt(&[4, 1, 5]));
            // the constants, with their value
            let schreibend = [
                0x2,
                0x4,
                0x40,
                DELETE,
                WRITE_DAC,
                WRITE_OWNER,
                0x1000_0000,
                0x4000_0000,
            ];
            assert!(paarweise_disjunkt(&schreibend));
            assert_eq!(oder(&schreibend), SCHREIBEND);
            assert!(paarweise_disjunkt(&[0x1, 0x2]));
            assert_eq!(oder(&[0x1, 0x2]), RENAME_ERSETZEN_POSIX);
            // the words in functions
            for (wort, flaggen) in [
                (
                    "NeuEigen::beschreibung",
                    vec![u32::from(SE_DACL_PRESENT), u32::from(SE_DACL_PROTECTED)],
                ),
                (
                    "ordner_erst_oeffnen, sharing",
                    vec![FILE_SHARE_READ, FILE_SHARE_WRITE],
                ),
                (
                    "ordner_erst_oeffnen, flags",
                    vec![FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT],
                ),
                (
                    "ordner_halten, rights",
                    vec![
                        READ_CONTROL,
                        FILE_LIST_DIRECTORY,
                        FILE_TRAVERSE,
                        FILE_READ_ATTRIBUTES,
                    ],
                ),
                (
                    "ordner_halten, sharing",
                    vec![FILE_SHARE_READ, FILE_SHARE_WRITE],
                ),
                (
                    "neben_anlegen, rights",
                    vec![FILE_GENERIC_WRITE, DELETE, WRITE_DAC, WRITE_OWNER],
                ),
            ] {
                assert!(paarweise_disjunkt(&flaggen), "{wort}");
            }
        }

        /// A SID of the own user for the tests of the list of the folder (`S-1-5-21`) and `Users` (`S-1-5-32-545`).
        const EIGEN_T: [u8; 12] = [1, 1, 0, 0, 0, 0, 0, 5, 21, 0, 0, 0];
        const USERS_T: [u8; 16] = [1, 2, 0, 0, 0, 0, 0, 5, 32, 0, 0, 0, 33, 2, 0, 0];
        const VOLL: u32 = 0x001F_01FF;
        const LESEN: u32 = 0x0012_00A9;

        fn eintrag(typ: u8, flags: u8, maske: u32, sid: &[u8]) -> super::super::Eintrag {
            super::super::Eintrag {
                typ,
                flags,
                maske,
                sid: Some(sid.to_vec()),
            }
        }

        /// [`ordner_liste_gut`] for the owner `besitzer` and the list `eintraege`, with [`EIGEN_T`] as the own user.
        fn ordner_gut(
            besitzer: Option<&[u8]>,
            eintraege: Option<Vec<super::super::Eintrag>>,
        ) -> bool {
            let s = Sicherheit {
                besitzer: besitzer.map(<[u8]>::to_vec),
                geschuetzt: false,
                eintraege,
            };
            ordner_liste_gut(&s, &EIGEN_T)
        }

        /// The rules of the list of the folder, without the system: the owner, a missing and an empty list, writing rights for
        /// `SYSTEM` and the administrators, an entry of another type and an entry without a SID.
        #[test]
        fn w_t27_the_owner_and_the_entries_of_the_list_of_the_folder() {
            let eigen_voll = || Some(vec![eintrag(ACCESS_ALLOWED_ACE_TYPE, 0, VOLL, &EIGEN_T)]);
            // the owner (Entscheid E2)
            for (besitzer, gut) in [
                (&EIGEN_T[..], true),
                (&SID_SYSTEM[..], true),
                (&SID_ADMINISTRATOREN[..], true),
                (&USERS_T[..], false),
            ] {
                assert_eq!(
                    ordner_gut(Some(besitzer), eigen_voll()),
                    gut,
                    "owner {besitzer:?}"
                );
            }
            assert!(!ordner_gut(None, eigen_voll()), "no owner");
            // no list at all allows everyone everything
            assert!(!ordner_gut(Some(&EIGEN_T), None), "null list");
            assert!(
                ordner_gut(Some(&EIGEN_T), Some(Vec::new())),
                "an empty list"
            );
            // writing rights for `SYSTEM` and the administrators, reading for `Users`
            let gut = vec![
                eintrag(ACCESS_ALLOWED_ACE_TYPE, 0, VOLL, &SID_SYSTEM),
                eintrag(ACCESS_ALLOWED_ACE_TYPE, 0, VOLL, &SID_ADMINISTRATOREN),
                eintrag(ACCESS_ALLOWED_ACE_TYPE, 0, LESEN, &USERS_T),
            ];
            assert!(ordner_gut(Some(&EIGEN_T), Some(gut)), "root and reading");
            // an entry of another type (an allowed object entry, type 5) and a writing entry whose SID could not be read
            let liste = vec![eintrag(5, 0, LESEN, &USERS_T)];
            assert!(!ordner_gut(Some(&EIGEN_T), Some(liste)), "another type");
            let ohne_sid = super::super::Eintrag {
                typ: ACCESS_ALLOWED_ACE_TYPE,
                flags: 0,
                maske: WRITE_DAC,
                sid: None,
            };
            assert!(!ordner_gut(Some(&EIGEN_T), Some(vec![ohne_sid])), "no SID");
        }

        /// Each writing right for `Users` is unsafe in an entry for the folder, takes nothing in a denying entry and does not count in
        /// an entry that applies only below the folder.
        #[test]
        fn w_t27_every_writing_right_for_users_and_inherit_only() {
            for recht in [
                0x2,
                0x4,
                0x40,
                DELETE,
                WRITE_DAC,
                WRITE_OWNER,
                0x1000_0000,
                0x4000_0000,
            ] {
                let mit = |typ: u8, flags: u8, maske: u32| {
                    ordner_gut(
                        Some(&EIGEN_T),
                        Some(vec![eintrag(typ, flags, maske, &USERS_T)]),
                    )
                };
                assert!(
                    !mit(ACCESS_ALLOWED_ACE_TYPE, 0, recht | LESEN),
                    "{recht:#x}"
                );
                assert!(mit(ACCESS_DENIED_ACE_TYPE, 0, recht), "denied {recht:#x}");
                assert!(
                    mit(ACCESS_ALLOWED_ACE_TYPE, INHERIT_ONLY_ACE | 0x3, recht),
                    "inherit only {recht:#x}"
                );
                assert!(
                    !mit(ACCESS_ALLOWED_ACE_TYPE, 0x3, recht),
                    "inherited and for the folder {recht:#x}"
                );
            }
        }

        #[allow(clippy::print_stdout)]
        /// W-O1, a measurement and no check of the code: the owner and the list of a folder made by the standard library (as the
        /// test client makes its folder) in the account of the test, printed for the contract.
        #[test]
        fn w_o1_measure_the_list_of_a_folder_made_by_the_standard_library() {
            let p = std::env::temp_dir().join(format!("ak-{}-o1", std::process::id()));
            let _ = fs::remove_dir_all(&p);
            fs::create_dir(&p).expect("folder");
            let s = sicherheit_von(&p);
            let eigen = eigene_sid().expect("sid");
            let sid_text = |b: &[u8]| {
                use std::fmt::Write as _;
                b.iter().fold(String::new(), |mut text, x| {
                    let _ = write!(text, "{x:02x}");
                    text
                })
            };
            println!(
                "W-O1 owner={} own={} protected={} list={:?}",
                s.besitzer.as_deref().map_or_else(String::new, sid_text),
                sid_text(&eigen),
                s.geschuetzt,
                s.eintraege.as_ref().map(|l| l
                    .iter()
                    .map(|e| (
                        e.typ,
                        e.flags,
                        format!("{:x}", e.maske),
                        e.sid.as_deref().map(sid_text)
                    ))
                    .collect::<Vec<_>>())
            );
            assert!(
                ordner_liste_gut(&s, &eigen),
                "the folder of the standard library is safe by the rule"
            );
            let _ = fs::remove_dir_all(&p);
        }
    }
}

pub(crate) use arbeitskopie::arbeitskopie_anwenden;

/// Reading and searching the working folder under Windows (contract `dienst`, "Nachtrag 29.11.2026: L9 unter Windows"), with the
/// same answers, reasons and limits as `arbeitsordner_fs.rs` under Unix.
///
/// SECURITY: only handles, never a path put together from text. The working folder is opened once by its path with
/// `FILE_FLAG_OPEN_REPARSE_POINT` (a reparse point at its last member is refused) and opened again relative to that handle without
/// backup intent, so the list of the folder decides and never a backup privilege. Every member below it is opened with `NtCreateFile`
/// relative to the handle of the folder before (`RootDirectory`), with `FILE_OPEN_REPARSE_POINT`, and the opened handle must not be a
/// reparse point (a symbolic link, a junction, a mount point, an `AF_UNIX` entry): no member is ever followed, and a folder swapped
/// for a junction after it was opened is not followed (the handle still names the folder that was opened). A member is one plain
/// name: no `\` (it would be several steps of which only the last is not followed), no `:` (a stream), no `.` or space at its end
/// and no device name. A file of the search is read only when its handle is no reparse point and no folder, has one link (a hard
/// link to a file outside is the same file) and has the volume and file id the listing of its folder named; a folder of the search
/// is entered only under the same check of volume and id. Only the unnamed data stream of a file is read.
mod l9 {
    use std::ffi::c_void;
    use std::fs::{File, OpenOptions};
    use std::io::{self, Read};
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::path::Path;

    use super::{
        FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS,
        FILE_FLAG_OPEN_REPARSE_POINT, FILE_LIST_DIRECTORY, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE,
        FILE_SHARE_READ, FILE_SHARE_WRITE, GetFileInformationByHandleEx, NeuEigen, SYNCHRONIZE,
    };
    use crate::arbeitsordner::{
        Art, Eintrag, Grenzen, Inhalt, NICHT_LESBAR, PFAD_AUSSERHALB, PFAD_UNGUELTIG, Suche,
        Treffer, auszug, treffer_bytes,
    };

    const FILE_READ_DATA: u32 = 0x0001;
    const FILE_TRAVERSE: u32 = 0x0020;
    pub(super) const TEILEN: u32 = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
    /// `CreateDisposition` of `NtCreateFile`: open what exists, never make anything.
    pub(super) const FILE_OPEN: u32 = 1;
    /// `CreateDisposition` of `NtCreateFile`: make a new file, fail when the name exists.
    pub(super) const FILE_CREATE: u32 = 2;
    pub(super) const FILE_DIRECTORY_FILE: u32 = 0x0000_0001;
    const FILE_SYNCHRONOUS_IO_NONALERT: u32 = 0x0000_0020;
    pub(super) const FILE_NON_DIRECTORY_FILE: u32 = 0x0000_0040;
    const FILE_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    const OBJ_CASE_INSENSITIVE: u32 = 0x40;
    pub(super) const FILE_ATTRIBUTE_DEVICE: u32 = 0x40;
    /// `STATUS_OBJECT_NAME_NOT_FOUND` and `STATUS_OBJECT_PATH_NOT_FOUND` of `NtCreateFile` (the status as an `i32`).
    pub(super) const STATUS_NAME_FEHLT: i32 = 0xC000_0034_u32.cast_signed();
    pub(super) const STATUS_PFAD_FEHLT: i32 = 0xC000_003A_u32.cast_signed();
    /// `STATUS_INVALID_PARAMETER`: a name too long for a `UNICODE_STRING`, never sent to the system.
    const STATUS_PARAMETER: i32 = 0xC000_000D_u32.cast_signed();
    /// `STATUS_UNSUCCESSFUL`: a success status without a handle.
    const STATUS_FEHLGESCHLAGEN: i32 = 0xC000_0001_u32.cast_signed();
    /// `FileIdBothDirectoryInfo` and `FileIdBothDirectoryRestartInfo` of `GetFileInformationByHandleEx`.
    const VERZEICHNIS_WEITER: i32 = 10;
    const VERZEICHNIS_ANFANG: i32 = 11;
    const ERROR_NO_MORE_FILES: i32 = 18;
    /// The offsets in `FILE_ID_BOTH_DIR_INFO` (x64).
    const AB_GROESSE: usize = 40;
    const AB_ATTRIBUTE: usize = 56;
    const AB_NAMENLAENGE: usize = 60;
    const AB_KENNUNG: usize = 96;
    const AB_NAME: usize = 104;
    /// The listing buffer: 64 KiB, aligned to 8 bytes.
    const PUFFER_WORTE: usize = 8192;
    /// What a folder of the walk is opened with: list, pass and read its attributes.
    const ORDNER_ZUGRIFF: u32 = FILE_LIST_DIRECTORY | FILE_TRAVERSE | FILE_READ_ATTRIBUTES;

    /// `UNICODE_STRING`.
    #[repr(C)]
    struct NameNt {
        laenge: u16,
        max: u16,
        puffer: *const u16,
    }

    /// `OBJECT_ATTRIBUTES`.
    #[repr(C)]
    struct ObjektAttribute {
        laenge: u32,
        wurzel: *mut c_void,
        name: *const NameNt,
        attribute: u32,
        sicherheit: *const c_void,
        qos: *const c_void,
    }

    /// `IO_STATUS_BLOCK`.
    #[repr(C)]
    struct IoStatus {
        status: usize,
        information: usize,
    }

    /// `BY_HANDLE_FILE_INFORMATION`.
    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    pub(super) struct DateiInfo {
        pub(super) attribute: u32,
        zeiten: [u32; 6],
        pub(super) volume: u32,
        groesse_hoch: u32,
        groesse_tief: u32,
        pub(super) links: u32,
        pub(super) index_hoch: u32,
        pub(super) index_tief: u32,
    }

    impl DateiInfo {
        pub(super) fn reparse(&self) -> bool {
            self.attribute & FILE_ATTRIBUTE_REPARSE_POINT != 0
        }

        pub(super) fn ordner(&self) -> bool {
            self.attribute & FILE_ATTRIBUTE_DIRECTORY != 0
        }

        fn kennung(&self) -> u64 {
            (u64::from(self.index_hoch) << 32) | u64::from(self.index_tief)
        }
    }

    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtCreateFile(
            griff: *mut *mut c_void,
            zugriff: u32,
            attribute: *const ObjektAttribute,
            status: *mut IoStatus,
            groesse: *const i64,
            datei_attribute: u32,
            teilen: u32,
            anlage: u32,
            optionen: u32,
            ea: *const c_void,
            ea_laenge: u32,
        ) -> i32;
        fn NtSetInformationFile(
            griff: *mut c_void,
            status: *mut IoStatus,
            info: *const c_void,
            laenge: u32,
            klasse: i32,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetFileInformationByHandle(griff: *mut c_void, info: *mut DateiInfo) -> i32;
        #[cfg(test)]
        fn GetShortPathNameW(lang: *const u16, kurz: *mut u16, laenge: u32) -> u32;
        #[cfg(test)]
        fn DeviceIoControl(
            griff: *mut c_void,
            code: u32,
            ein: *const c_void,
            ein_laenge: u32,
            aus: *mut c_void,
            aus_laenge: u32,
            zurueck: *mut u32,
            overlapped: *mut c_void,
        ) -> i32;
    }

    /// An open folder of the walk with what the system says of it.
    struct Griff {
        h: OwnedHandle,
        info: DateiInfo,
    }

    pub(super) fn info_von(h: &OwnedHandle) -> Option<DateiInfo> {
        let mut info = DateiInfo::default();
        // SAFETY: `h` is a valid open handle; the rights it holds decide only whether the call succeeds (a missing right makes it fail
        // and return 0, which gives `None`), never what it writes. `info` has the layout of `BY_HANDLE_FILE_INFORMATION`, is written by
        // the call alone and lives for the call. A handle of `CreateFileW` with access 0 (`ordner_erst_oeffnen`) may query the
        // attributes (documented for `dwDesiredAccess` 0; case `w_t29` asks `Ok(Some(_))` of that open on a real folder).
        let ok = unsafe { GetFileInformationByHandle(h.as_raw_handle(), &raw mut info) };
        (ok != 0).then_some(info)
    }

    /// Opens the one member `name` (UTF-16; empty: `wurzel` itself once more) relative to the handle `wurzel`, never through a
    /// reparse point at the member. `None` when the system refuses.
    fn oeffnen(
        wurzel: &OwnedHandle,
        name: &[u16],
        zugriff: u32,
        optionen: u32,
    ) -> Option<OwnedHandle> {
        nt_oeffnen(wurzel, name, zugriff, TEILEN, FILE_OPEN, optionen, None).ok()
    }

    /// The call of `NtCreateFile` behind [`oeffnen`]: the member `name` (UTF-16; empty: `wurzel` itself once more) relative to the
    /// handle `wurzel`, with the access `zugriff`, the sharing `teilen`, the disposition `anlage` ([`FILE_OPEN`] or [`FILE_CREATE`])
    /// and the options `optionen`; a reparse point at the member is never followed, and the handle is synchronous. With `neu` a file
    /// that is made gets the owner and the list of [`NeuEigen`] at its making, never the inherited list of the folder. The `Err` is the
    /// status of the system, so that a missing name can be told from a refusal.
    pub(super) fn nt_oeffnen(
        wurzel: &OwnedHandle,
        name: &[u16],
        zugriff: u32,
        teilen: u32,
        anlage: u32,
        optionen: u32,
        neu: Option<&NeuEigen>,
    ) -> Result<OwnedHandle, i32> {
        let laenge = name
            .len()
            .checked_mul(2)
            .and_then(|n| u16::try_from(n).ok())
            .ok_or(STATUS_PARAMETER)?;
        let text = NameNt {
            laenge,
            max: laenge,
            puffer: name.as_ptr(),
        };
        let beschreibung = neu.map(NeuEigen::beschreibung);
        let attribute = ObjektAttribute {
            laenge: u32::try_from(size_of::<ObjektAttribute>()).map_err(|_| STATUS_PARAMETER)?,
            wurzel: wurzel.as_raw_handle(),
            name: &raw const text,
            attribute: OBJ_CASE_INSENSITIVE,
            sicherheit: beschreibung
                .as_ref()
                .map_or(std::ptr::null(), |b| std::ptr::from_ref(b).cast()),
            qos: std::ptr::null(),
        };
        let mut griff: *mut c_void = std::ptr::null_mut();
        let mut status = IoStatus {
            status: 0,
            information: 0,
        };
        // SAFETY: `attribute` names the valid handle `wurzel` and `text`, whose buffer holds `laenge` bytes of `name`; all of them,
        // `griff` and `status` live for the call. Its descriptor is null or `beschreibung`, an absolute `SECURITY_DESCRIPTOR` whose
        // owner and list point into `neu`, which outlives the call; the system copies them. `anlage` is one of the two dispositions of
        // this file: `FILE_OPEN` makes nothing, `FILE_CREATE` makes a file only where the name does not exist; no extended attributes
        // are passed.
        let rc = unsafe {
            NtCreateFile(
                &raw mut griff,
                zugriff | SYNCHRONIZE,
                &raw const attribute,
                &raw mut status,
                std::ptr::null(),
                0,
                teilen,
                anlage,
                optionen | FILE_OPEN_REPARSE_POINT | FILE_SYNCHRONOUS_IO_NONALERT,
                std::ptr::null(),
                0,
            )
        };
        if !ist_griff(rc, griff) {
            return Err(if rc < 0 { rc } else { STATUS_FEHLGESCHLAGEN });
        }
        // SAFETY: `NtCreateFile` succeeded and returned a new handle that nothing else owns or closes.
        Ok(unsafe { OwnedHandle::from_raw_handle(griff) })
    }

    /// Whether a call of `NtCreateFile` that ended with the status `rc` gave the handle `griff`: only a success (`NT_SUCCESS`, status
    /// 0 or above, also an informational one) with a handle. An error or a warning is never a handle, even when the variable holds
    /// one.
    fn ist_griff(rc: i32, griff: *mut c_void) -> bool {
        rc >= 0 && !griff.is_null()
    }

    /// `FileRenameInformationEx` of `NtSetInformationFile` (a value of `FILE_INFORMATION_CLASS`).
    pub(super) const FILE_RENAME_INFORMATION_EX: i32 = 65;

    /// The call of `NtSetInformationFile` behind the rename of the working copy: the class `klasse` with the first `groesse` bytes of
    /// `puffer` at the handle `griff`, which [`nt_oeffnen`] made synchronous. The system takes the name of a rename buffer as given,
    /// relative to the handle in the buffer; `SetFileInformationByHandle` instead makes a full path of the current folder out of a
    /// name before it calls the system, so a name relative to the held folder fails there. The `Err` is the status of the system.
    pub(super) fn nt_info_setzen(
        griff: &impl AsRawHandle,
        klasse: i32,
        puffer: &[u64],
        groesse: u32,
    ) -> Result<(), i32> {
        let passt = usize::try_from(groesse)
            .is_ok_and(|g| puffer.len().checked_mul(8).is_some_and(|n| g <= n));
        if !passt {
            return Err(STATUS_PARAMETER);
        }
        let mut status = IoStatus {
            status: 0,
            information: 0,
        };
        // SAFETY: `griff` is a valid handle; `puffer` holds at least `groesse` bytes (checked above), is aligned to 8 and lives for the
        // call, as does `status`; the system only reads the buffer.
        let rc = unsafe {
            NtSetInformationFile(
                griff.as_raw_handle(),
                &raw mut status,
                puffer.as_ptr().cast(),
                groesse,
                klasse,
            )
        };
        if rc < 0 { Err(rc) } else { Ok(()) }
    }

    /// The member check of the file part under Windows: one plain name (`loeschen::name_gut`), and no `\`, no `:`, no `.` or space
    /// at the end and no device name after the shared rule `winpfad::ist_geraet` (`CON`, `NUL`, `COM1` to `COM9`, `COM¹` to
    /// `COM³`, `CONIN$`, `CONOUT$` and the others, also with an extension).
    pub(super) fn glied_gut(glied: &str) -> bool {
        if !crate::loeschen::name_gut(glied)
            || glied.contains(['\\', ':'])
            || glied.ends_with(['.', ' '])
        {
            return false;
        }
        !winpfad::ist_geraet(glied)
    }

    /// The working folder, opened once by its path without following a reparse point at its last member, then opened again relative
    /// to that handle without backup intent.
    fn wurzel_oeffnen(wurzel: &Path) -> Result<Griff, &'static str> {
        let erst: OwnedHandle = OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES | SYNCHRONIZE)
            .share_mode(TEILEN)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(wurzel)
            .map_err(|_| NICHT_LESBAR)?
            .into();
        let info = info_von(&erst).ok_or(NICHT_LESBAR)?;
        if info.reparse() || !info.ordner() {
            return Err(NICHT_LESBAR);
        }
        // the same folder as `erst`, which was checked above
        let h = oeffnen(&erst, &[], ORDNER_ZUGRIFF, FILE_DIRECTORY_FILE).ok_or(NICHT_LESBAR)?;
        let info = info_von(&h).ok_or(NICHT_LESBAR)?;
        Ok(Griff { h, info })
    }

    /// The member `name` of `dir` as a folder: a reparse point is [`PFAD_AUSSERHALB`], anything else that does not open as a folder
    /// [`NICHT_LESBAR`].
    fn glied_oeffnen(dir: &Griff, name: &[u16]) -> Result<Griff, &'static str> {
        let Some(h) = oeffnen(&dir.h, name, ORDNER_ZUGRIFF, FILE_DIRECTORY_FILE) else {
            return Err(warum(dir, name));
        };
        let info = info_von(&h).ok_or(NICHT_LESBAR)?;
        if info.reparse() {
            return Err(PFAD_AUSSERHALB);
        }
        if !info.ordner() {
            return Err(NICHT_LESBAR);
        }
        Ok(Griff { h, info })
    }

    /// Why a member did not open as a folder: a reparse point is [`PFAD_AUSSERHALB`], everything else [`NICHT_LESBAR`]. Only its
    /// attributes are read.
    fn warum(dir: &Griff, name: &[u16]) -> &'static str {
        match oeffnen(&dir.h, name, FILE_READ_ATTRIBUTES, 0).and_then(|h| info_von(&h)) {
            Some(i) if i.reparse() => PFAD_AUSSERHALB,
            _ => NICHT_LESBAR,
        }
    }

    /// Opens the members one after the other, each relative to the folder opened before and never through a reparse point.
    fn absteigen(
        wurzel: &Path,
        glieder: &[&str],
        zwischen: &mut dyn FnMut(usize),
    ) -> Result<Griff, &'static str> {
        let mut dir = wurzel_oeffnen(wurzel)?;
        for (i, glied) in glieder.iter().enumerate() {
            zwischen(i);
            if !glied_gut(glied) {
                return Err(PFAD_UNGUELTIG);
            }
            let name: Vec<u16> = glied.encode_utf16().collect();
            dir = glied_oeffnen(&dir, &name)?;
        }
        Ok(dir)
    }

    /// One entry of a listing: the name as the system gives it, as text when it is valid UTF-16, its kind, size and file id.
    struct Name {
        breit: Vec<u16>,
        text: Option<String>,
        art: Art,
        groesse: Option<u64>,
        kennung: u64,
    }

    fn u32_bei(b: &[u8], i: usize) -> Option<u32> {
        Some(u32::from_le_bytes(
            b.get(i..i.checked_add(4)?)?.try_into().ok()?,
        ))
    }

    fn u64_bei(b: &[u8], i: usize) -> Option<u64> {
        Some(u64::from_le_bytes(
            b.get(i..i.checked_add(8)?)?.try_into().ok()?,
        ))
    }

    /// The entry at `pos` of a filled buffer and the offset of the next one (0: the last). `None`: the buffer is malformed.
    fn eintrag_bei(b: &[u8], pos: usize) -> Option<(Name, usize)> {
        let weiter = usize::try_from(u32_bei(b, pos)?).ok()?;
        let groesse = u64_bei(b, pos.checked_add(AB_GROESSE)?)?;
        let attribute = u32_bei(b, pos.checked_add(AB_ATTRIBUTE)?)?;
        let laenge = usize::try_from(u32_bei(b, pos.checked_add(AB_NAMENLAENGE)?)?).ok()?;
        let kennung = u64_bei(b, pos.checked_add(AB_KENNUNG)?)?;
        let anfang = pos.checked_add(AB_NAME)?;
        let roh = b.get(anfang..anfang.checked_add(laenge)?)?;
        if laenge % 2 != 0 {
            return None;
        }
        let breit: Vec<u16> = roh
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        let art = if attribute & (FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_DEVICE) != 0 {
            Art::Anderes
        } else if attribute & FILE_ATTRIBUTE_DIRECTORY != 0 {
            Art::Ordner
        } else {
            Art::Datei
        };
        let name = Name {
            text: String::from_utf16(&breit).ok(),
            breit,
            art,
            // a size above i64::MAX does not exist; it is `null`, never a made-up number
            groesse: (art == Art::Datei)
                .then(|| {
                    i64::try_from(groesse)
                        .ok()
                        .and_then(|g| u64::try_from(g).ok())
                })
                .flatten(),
            kennung,
        };
        Some((name, weiter))
    }

    /// At most `max` entries of the folder in byte order of their names, without `.` and `..`; `true` when there are more or the
    /// listing broke off. `None`: the folder cannot be listed at all.
    fn namen_lesen(dir: &Griff, max: usize) -> Option<(Vec<Name>, bool)> {
        let mut puffer = vec![0_u64; PUFFER_WORTE];
        let laenge = u32::try_from(size_of_val(puffer.as_slice())).ok()?;
        let mut namen = Vec::new();
        let mut voll = false;
        let mut klasse = VERZEICHNIS_ANFANG;
        'liste: loop {
            // SAFETY: `dir.h` is a folder handle with FILE_LIST_DIRECTORY for synchronous I/O; the buffer is 8 byte aligned, holds
            // `laenge` bytes and lives for the call.
            let ok = unsafe {
                GetFileInformationByHandleEx(
                    dir.h.as_raw_handle(),
                    klasse,
                    puffer.as_mut_ptr().cast(),
                    laenge,
                )
            };
            if ok == 0 {
                if io::Error::last_os_error().raw_os_error() == Some(ERROR_NO_MORE_FILES) {
                    break;
                }
                if klasse == VERZEICHNIS_ANFANG {
                    return None;
                }
                voll = true;
                break;
            }
            klasse = VERZEICHNIS_WEITER;
            let bytes: Vec<u8> = puffer.iter().flat_map(|w| w.to_le_bytes()).collect();
            let mut pos = 0;
            loop {
                let Some((name, weiter)) = eintrag_bei(&bytes, pos) else {
                    voll = true;
                    break 'liste;
                };
                if !matches!(name.breit.as_slice(), [0x2E] | [0x2E, 0x2E]) {
                    if namen.len() >= max {
                        voll = true;
                        break 'liste;
                    }
                    namen.push(name);
                }
                if weiter == 0 {
                    break;
                }
                pos += weiter;
            }
        }
        namen.sort_by(|a, b| a.text.cmp(&b.text));
        Some((namen, voll))
    }

    /// Lists the folder `glieder` below `wurzel`, with a step between the members (a case swaps a folder there).
    pub(super) fn ordner_lesen_mit(
        wurzel: &Path,
        glieder: &[&str],
        g: &Grenzen,
        zwischen: &mut dyn FnMut(usize),
    ) -> Result<Inhalt, &'static str> {
        let dir = absteigen(wurzel, glieder, zwischen)?;
        let (namen, voll) = namen_lesen(&dir, g.eintraege).ok_or(NICHT_LESBAR)?;
        let mut inhalt = Inhalt {
            eintraege: Vec::new(),
            abgeschnitten: voll,
        };
        for n in namen {
            // a name that is no valid UTF-16 cannot be named in a later `pfad`: it is not shown, and the answer says so
            let Some(text) = n.text else {
                inhalt.abgeschnitten = true;
                continue;
            };
            inhalt.eintraege.push(Eintrag {
                name: text,
                art: n.art,
                groesse: n.groesse,
            });
        }
        Ok(inhalt)
    }

    /// Searches `muster` in every regular file below `wurzel`, with a step between the listing of an entry and its opening (a case
    /// swaps the entry there).
    pub(super) fn inhalt_suchen_mit(
        wurzel: &Path,
        muster: &str,
        g: &Grenzen,
        uhr: &mut dyn FnMut() -> u64,
        zwischen: &mut dyn FnMut(&str),
    ) -> Result<Suche, &'static str> {
        let dir = wurzel_oeffnen(wurzel)?;
        let (namen, voll) = namen_lesen(&dir, g.eintraege).ok_or(NICHT_LESBAR)?;
        let beginn = uhr();
        let mut lauf = Lauf {
            g,
            muster: muster.as_bytes(),
            uhr,
            zwischen,
            beginn,
            dateien: 0,
            bytes: 0,
            antwort: 0,
            ende: false,
            suche: Suche {
                treffer: Vec::new(),
                abgeschnitten: voll,
            },
        };
        lauf.namen(&dir, &namen, "", 0);
        Ok(lauf.suche)
    }

    /// The state of one search.
    struct Lauf<'a> {
        g: &'a Grenzen,
        muster: &'a [u8],
        uhr: &'a mut dyn FnMut() -> u64,
        /// The step between the listing of an entry and its opening, with its path.
        zwischen: &'a mut dyn FnMut(&str),
        beginn: u64,
        dateien: usize,
        bytes: usize,
        /// The bytes the hits take in the answer so far ([`treffer_bytes`]).
        antwort: usize,
        /// A limit of the whole search was reached: nothing more is read.
        ende: bool,
        suche: Suche,
    }

    impl Lauf<'_> {
        /// Marks the result as cut off and, with `ganz`, ends the search.
        fn schnitt(&mut self, ganz: bool) {
            self.suche.abgeschnitten = true;
            self.ende |= ganz;
        }

        /// The entries `namen` of the folder `dir` (at depth `tiefe`, path `vorn`).
        fn namen(&mut self, dir: &Griff, namen: &[Name], vorn: &str, tiefe: usize) {
            for n in namen {
                if self.ende {
                    return;
                }
                let Some(text) = &n.text else {
                    self.schnitt(false);
                    continue;
                };
                let pfad = if vorn.is_empty() {
                    text.clone()
                } else {
                    format!("{vorn}/{text}")
                };
                (self.zwischen)(&pfad);
                match n.art {
                    Art::Ordner => self.ordner(dir, n, &pfad, tiefe + 1),
                    Art::Datei => self.datei(dir, n, &pfad),
                    // reparse points are no content of the folder: never opened, never followed
                    Art::Anderes => {}
                }
            }
        }

        fn ordner(&mut self, dir: &Griff, n: &Name, pfad: &str, tiefe: usize) {
            if tiefe > self.g.tiefe {
                return self.schnitt(false);
            }
            let Some(h) = oeffnen(&dir.h, &n.breit, ORDNER_ZUGRIFF, FILE_DIRECTORY_FILE) else {
                return self.schnitt(false);
            };
            let Some(info) = info_von(&h) else {
                return self.schnitt(false);
            };
            if info.reparse() || !info.ordner() || !gleich(&info, dir, n) {
                return self.schnitt(false);
            }
            let sub = Griff { h, info };
            let Some((namen, voll)) = namen_lesen(&sub, self.g.eintraege) else {
                return self.schnitt(false);
            };
            if voll {
                self.schnitt(false);
            }
            self.namen(&sub, &namen, pfad, tiefe);
        }

        fn datei(&mut self, dir: &Griff, n: &Name, pfad: &str) {
            if (self.uhr)().saturating_sub(self.beginn) >= self.g.laufzeit_ms
                || self.dateien >= self.g.dateien
                || self.bytes >= self.g.gesamt_bytes
            {
                return self.schnitt(true);
            }
            self.dateien += 1;
            let Some(h) = oeffnen(
                &dir.h,
                &n.breit,
                FILE_READ_DATA | FILE_READ_ATTRIBUTES,
                FILE_NON_DIRECTORY_FILE,
            ) else {
                return self.schnitt(false);
            };
            let Some(info) = info_von(&h) else {
                return self.schnitt(false);
            };
            if info.reparse() || info.ordner() || info.links != 1 || !gleich(&info, dir, n) {
                return self.schnitt(false);
            }
            let max = self.g.datei_bytes.min(self.g.gesamt_bytes - self.bytes);
            let (daten, ganz) = lesen(File::from(h), max);
            self.bytes += daten.len();
            if !ganz {
                self.schnitt(false);
            }
            self.zeilen(&daten, pfad);
        }

        /// The hits of one file.
        fn zeilen(&mut self, daten: &[u8], pfad: &str) {
            let m = self.muster;
            for (i, zeile) in daten.split(|&b| b == b'\n').enumerate() {
                if !zeile.windows(m.len()).any(|w| w == m) {
                    continue;
                }
                let auszug = auszug(zeile, self.g.auszug_bytes);
                let groesse = treffer_bytes(pfad, &auszug);
                if self.suche.treffer.len() >= self.g.treffer
                    || self.antwort + groesse > self.g.antwort_bytes
                {
                    return self.schnitt(true);
                }
                self.antwort += groesse;
                self.suche.treffer.push(Treffer {
                    pfad: pfad.to_owned(),
                    zeile: u64::try_from(i).map_or(u64::MAX, |z| z + 1),
                    auszug,
                });
            }
        }
    }

    /// Whether the opened entry is the one the listing of `dir` named: the volume of the folder and the file id of the listing.
    fn gleich(info: &DateiInfo, dir: &Griff, n: &Name) -> bool {
        info.volume == dir.info.volume && info.kennung() == n.kennung
    }

    /// At most `max` bytes of the file; `true` when that was the whole file (no error, no byte more).
    fn lesen(quelle: File, max: usize) -> (Vec<u8>, bool) {
        let mut daten = Vec::new();
        let grenze = u64::try_from(max).map_or(u64::MAX, |m| m.saturating_add(1));
        let ok = quelle.take(grenze).read_to_end(&mut daten).is_ok();
        let ganz = ok && daten.len() <= max;
        daten.truncate(max);
        (daten, ganz)
    }

    // The cases of L9 under Windows (Nachtrag 29.11.2026 "L9 unter Windows"; test code stays in this file, section 21 point 17). They
    // need a volume with NTFS and a session that may make symbolic links and mount points (an elevated account, as in the test VM).
    // test code: short names for folder, path and result read better here
    #[cfg(test)]
    #[allow(clippy::many_single_char_names)]
    mod tests {
        use super::*;
        use crate::arbeitsordner::{GRENZEN, glieder};
        use std::ffi::{OsStr, OsString};
        use std::fs;
        use std::os::windows::ffi::{OsStrExt, OsStringExt};
        use std::os::windows::fs::{
            symlink_dir as std_symlink_dir, symlink_file as std_symlink_file,
        };
        use std::path::{Path, PathBuf};
        use std::process::Command;

        /// A symbolic link to a directory; on a missing privilege it names the cause clearly instead of a bare `expect`.
        fn symlink_dir(ziel: impl AsRef<Path>, name: impl AsRef<Path>) {
            link_oder_grund(std_symlink_dir(ziel, name));
        }
        /// A symbolic link to a file; same clear cause as [`symlink_dir`].
        fn symlink_file(ziel: impl AsRef<Path>, name: impl AsRef<Path>) {
            link_oder_grund(std_symlink_file(ziel, name));
        }
        /// `ERROR_PRIVILEGE_NOT_HELD` (1314) means the account lacks `SeCreateSymbolicLinkPrivilege`; the test cannot make a link
        /// without developer mode or an elevated account, and says so instead of failing as if the checked code were wrong.
        fn link_oder_grund(ergebnis: io::Result<()>) {
            match ergebnis {
                Ok(()) => {}
                Err(e) if e.raw_os_error() == Some(1314) => panic!(
                    "symlink needs SeCreateSymbolicLinkPrivilege (developer mode or an elevated account), not held by this account: {e}"
                ),
                Err(e) => panic!("symlink: {e}"),
            }
        }

        /// A folder of the test below `TEMP` with the working folder `w` and a folder `draussen` beside it; removed at the end.
        struct Probe(PathBuf);

        impl Probe {
            fn neu(name: &str) -> Self {
                let p = std::env::temp_dir().join(format!("ao-{}-{name}", std::process::id()));
                let _ = fs::remove_dir_all(&p);
                fs::create_dir_all(p.join("w")).expect("dir");
                fs::create_dir_all(p.join("draussen")).expect("dir");
                fs::write(p.join("draussen/geheim.txt"), "GEHEIM zeile\n").expect("file");
                Self(p)
            }

            fn w(&self) -> PathBuf {
                self.0.join("w")
            }

            fn draussen(&self) -> PathBuf {
                self.0.join("draussen")
            }
        }

        impl Drop for Probe {
            fn drop(&mut self) {
                let _ = Command::new("icacls")
                    .arg(&self.0)
                    .args(["/reset", "/t", "/c", "/q"])
                    .output();
                let _ = fs::remove_dir_all(&self.0);
            }
        }

        fn befehl(programm: &str, a: &[&OsStr]) -> bool {
            Command::new(programm)
                .args(a)
                .output()
                .is_ok_and(|x| x.status.success())
        }

        fn junction(link: &Path, ziel: &Path) {
            assert!(
                befehl(
                    "cmd",
                    &[
                        OsStr::new("/c"),
                        OsStr::new("mklink"),
                        OsStr::new("/J"),
                        link.as_os_str(),
                        ziel.as_os_str()
                    ]
                ),
                "mklink /J"
            );
        }

        fn nutzer() -> String {
            std::env::var("USERNAME").expect("USERNAME")
        }

        fn icacls(p: &Path, a: &[&str]) {
            let mut v: Vec<&OsStr> = vec![p.as_os_str()];
            v.extend(a.iter().map(OsStr::new));
            assert!(befehl("icacls", &v), "icacls {a:?}");
        }

        /// The short name (8.3) of the last member of `p`; one is set with `fsutil` when the volume made none.
        fn kurzname(p: &Path, wunsch: &str) -> String {
            let lang: Vec<u16> = p.as_os_str().encode_wide().chain([0]).collect();
            let lesen = || {
                let mut kurz = vec![0_u16; 1024];
                // SAFETY: `lang` ends with NUL; `kurz` holds 1024 characters, its length is passed.
                let n = unsafe { GetShortPathNameW(lang.as_ptr(), kurz.as_mut_ptr(), 1024) };
                kurz.truncate(usize::try_from(n).unwrap_or(0));
                let text = String::from_utf16(&kurz).expect("utf16");
                text.rsplit('\\').next().unwrap_or("").to_owned()
            };
            let lang_name = p.file_name().and_then(|n| n.to_str()).expect("name");
            let k = lesen();
            if !k.is_empty() && k != lang_name {
                return k;
            }
            assert!(
                befehl(
                    "fsutil",
                    &[
                        OsStr::new("file"),
                        OsStr::new("setshortname"),
                        p.as_os_str(),
                        OsStr::new(wunsch)
                    ]
                ),
                "fsutil file setshortname"
            );
            let k = lesen();
            assert_ne!(k, lang_name, "the volume gives no short name");
            k
        }

        fn lesen_text(w: &Path, pfad: &str) -> Result<Inhalt, &'static str> {
            let g = glieder(pfad, &GRENZEN)?;
            super::super::ordner_lesen(w, &g, &GRENZEN)
        }

        fn namen(i: &Inhalt) -> Vec<(&str, Art, Option<u64>)> {
            i.eintraege
                .iter()
                .map(|e| (e.name.as_str(), e.art, e.groesse))
                .collect()
        }

        fn suchen(w: &Path, muster: &str, g: &Grenzen) -> Result<Suche, &'static str> {
            super::super::inhalt_suchen(w, muster, g, &mut || 0)
        }

        fn treffer(s: &Suche) -> Vec<(&str, u64, &str)> {
            s.treffer
                .iter()
                .map(|t| (t.pfad.as_str(), t.zeile, t.auszug.as_str()))
                .collect()
        }

        #[test]
        fn gutes_lesen() {
            let p = Probe::neu("gut");
            let w = p.w();
            fs::create_dir_all(w.join("b/c")).expect("dir");
            fs::write(w.join("a.txt"), "abc").expect("file");
            fs::write(w.join("b/d.txt"), "12345").expect("file");
            symlink_dir(p.draussen(), w.join("z-link"));
            let i = lesen_text(&w, "").expect("root");
            assert_eq!(
                namen(&i),
                vec![
                    ("a.txt", Art::Datei, Some(3)),
                    ("b", Art::Ordner, None),
                    ("z-link", Art::Anderes, None)
                ]
            );
            assert!(!i.abgeschnitten);
            let i = lesen_text(&w, "b").expect("b");
            assert_eq!(
                namen(&i),
                vec![("c", Art::Ordner, None), ("d.txt", Art::Datei, Some(5))]
            );
            let i = lesen_text(&w, "b/c").expect("b/c");
            assert_eq!(i, Inhalt::default());
        }

        #[test]
        fn eine_junction_ist_ausserhalb_auch_in_der_mitte_und_in_der_suche() {
            let p = Probe::neu("junction");
            let w = p.w();
            fs::create_dir_all(w.join("a")).expect("dir");
            fs::create_dir_all(p.draussen().join("tief")).expect("dir");
            junction(&w.join("j"), &p.draussen());
            junction(&w.join("a").join("m"), &p.draussen());
            assert_eq!(lesen_text(&w, "j"), Err(PFAD_AUSSERHALB));
            assert_eq!(lesen_text(&w, "a/m"), Err(PFAD_AUSSERHALB));
            assert_eq!(lesen_text(&w, "a/m/tief"), Err(PFAD_AUSSERHALB));
            let i = lesen_text(&w, "").expect("root");
            assert_eq!(
                namen(&i),
                vec![("a", Art::Ordner, None), ("j", Art::Anderes, None)]
            );
            let s = suchen(&w, "GEHEIM", &GRENZEN).expect("search");
            assert_eq!(s, Suche::default());
        }

        #[test]
        fn ein_link_auf_einen_ordner_draussen_ist_ausserhalb() {
            let p = Probe::neu("link-ordner");
            let w = p.w();
            symlink_dir(p.draussen(), w.join("l"));
            assert_eq!(lesen_text(&w, "l"), Err(PFAD_AUSSERHALB));
            let s = suchen(&w, "GEHEIM", &GRENZEN).expect("search");
            assert_eq!(s, Suche::default());
        }

        #[test]
        fn ein_link_auf_eine_datei_draussen_wird_nie_gelesen() {
            let p = Probe::neu("link-datei");
            let w = p.w();
            symlink_file(p.draussen().join("geheim.txt"), w.join("l.txt"));
            assert_eq!(lesen_text(&w, "l.txt"), Err(PFAD_AUSSERHALB));
            let s = suchen(&w, "GEHEIM", &GRENZEN).expect("search");
            assert_eq!(s, Suche::default());
            let i = lesen_text(&w, "").expect("root");
            assert_eq!(namen(&i), vec![("l.txt", Art::Anderes, None)]);
        }

        /// A volume mount point (the volume of the test folder mounted below the working folder) is a reparse point like a junction.
        /// It is set with `FSCTL_SET_REPARSE_POINT` (tag `IO_REPARSE_TAG_MOUNT_POINT`, target `\??\Volume{…}\`), the reparse point
        /// that `mountvol` writes, so that an account without admin rights sets it too; `mountvol` itself needs admin rights. That it
        /// leads to the volume is checked by following it once outside the walk.
        #[test]
        fn ein_einhaengepunkt_ist_ausserhalb() {
            let p = Probe::neu("einhaengen");
            let w = p.w();
            let m = w.join("m");
            fs::create_dir_all(&m).expect("dir");
            let laufwerk: PathBuf = w.components().take(2).collect();
            let aus = Command::new("mountvol")
                .arg(&laufwerk)
                .arg("/L")
                .output()
                .expect("mountvol /L");
            let volume = String::from_utf8_lossy(&aus.stdout).trim().to_owned();
            let ziel = volume
                .strip_prefix("\\\\?\\")
                .filter(|v| v.starts_with("Volume{") && v.ends_with('\\'))
                .unwrap_or_else(|| panic!("volume {volume:?}"));
            reparse_setzen(&m, true, Path::new(ziel));
            let oben = w.components().nth(2).expect("first folder below the root");
            assert!(m.join(oben).exists(), "the mount point leads to the volume");
            let ergebnis = (
                lesen_text(&w, "m"),
                lesen_text(&w, "").map(|i| namen(&i).iter().map(|e| e.1).collect::<Vec<_>>()),
                suchen(&w, "GEHEIM", &GRENZEN),
            );
            fs::remove_dir(&m).expect("remove the mount point");
            assert_eq!(ergebnis.0, Err(PFAD_AUSSERHALB));
            assert_eq!(ergebnis.1, Ok(vec![Art::Anderes]));
            assert_eq!(ergebnis.2, Ok(Suche::default()));
        }

        #[test]
        fn die_wurzel_als_link_oder_junction_wird_nicht_geoeffnet() {
            let p = Probe::neu("wurzel-link");
            let l = p.0.join("wl");
            symlink_dir(p.draussen(), &l);
            assert_eq!(
                ordner_lesen_mit(&l, &[], &GRENZEN, &mut |_| {}),
                Err(NICHT_LESBAR)
            );
            assert_eq!(suchen(&l, "GEHEIM", &GRENZEN), Err(NICHT_LESBAR));
            let j = p.0.join("wj");
            junction(&j, &p.draussen());
            assert_eq!(
                ordner_lesen_mit(&j, &[], &GRENZEN, &mut |_| {}),
                Err(NICHT_LESBAR)
            );
            assert_eq!(suchen(&j, "GEHEIM", &GRENZEN), Err(NICHT_LESBAR));
        }

        #[test]
        fn fehlendes_datei_und_nul_sind_nicht_lesbar() {
            let p = Probe::neu("fehlt");
            let w = p.w();
            fs::write(w.join("f"), "x").expect("file");
            assert_eq!(lesen_text(&w, "nicht"), Err(NICHT_LESBAR));
            assert_eq!(lesen_text(&w, "f"), Err(NICHT_LESBAR));
            assert_eq!(lesen_text(&w, "f/x"), Err(NICHT_LESBAR));
            assert_eq!(
                ordner_lesen_mit(&w, &["a\0b"], &GRENZEN, &mut |_| {}),
                Err(PFAD_UNGUELTIG)
            );
            assert_eq!(
                ordner_lesen_mit(&p.0.join("nirgends"), &[], &GRENZEN, &mut |_| {}),
                Err(NICHT_LESBAR)
            );
            assert_eq!(
                suchen(&p.0.join("nirgends"), "x", &GRENZEN),
                Err(NICHT_LESBAR)
            );
            assert_eq!(suchen(&w.join("f"), "x", &GRENZEN), Err(NICHT_LESBAR));
        }

        /// The file part refuses a member that is not one plain name, also when the text check is passed by: also `\`, `:`, a `.` or a
        /// space at the end and device names.
        #[test]
        fn der_dateiteil_nimmt_nur_einfache_glieder() {
            let p = Probe::neu("glieder");
            let w = p.w();
            fs::create_dir_all(w.join("a/b")).expect("dir");
            for g in [
                "..",
                ".",
                "",
                "a/b",
                "/",
                "a\0b",
                "a\\b",
                "\\a",
                "C:",
                "a:b",
                "a.",
                "a ",
                "a. ",
                "CON",
                "con",
                "NUL",
                "nul.txt",
                "COM1",
                "LPT9.log",
                "AUX",
                "PRN",
                "CONIN$",
                "COM\u{b9}",
                "CON .txt",
            ] {
                assert_eq!(
                    ordner_lesen_mit(&w, &[g], &GRENZEN, &mut |_| {}),
                    Err(PFAD_UNGUELTIG),
                    "{g:?}"
                );
            }
            assert_eq!(
                ordner_lesen_mit(&w, &["a", ".."], &GRENZEN, &mut |_| {}),
                Err(PFAD_UNGUELTIG)
            );
            assert!(ordner_lesen_mit(&w, &["a", "b"], &GRENZEN, &mut |_| {}).is_ok());
            for g in ["CONS", "COM10", "a.b", "con-x", ".a"] {
                assert!(glied_gut(g), "{g:?}");
            }
            // the shared rule winpfad::ist_geraet: superscript digits and the console devices are device names too
            for g in [
                "COM\u{b9}",
                "lpt\u{b3}.txt",
                "CONIN$",
                "conout$.txt",
                "COM0",
            ] {
                assert!(!glied_gut(g), "{g:?}");
            }
        }

        /// `a.` and `a ` never name `a` (no Win32 normalization); `CON` and `NUL` never name a device. A file whose name is a device
        /// name (made with a `\\?\` path) is a plain entry of the listing and of the search.
        #[test]
        fn punkt_leerzeichen_und_geraetenamen() {
            let p = Probe::neu("namen");
            let w = p.w();
            fs::create_dir_all(w.join("a")).expect("dir");
            fs::write(w.join("a/x.txt"), "x").expect("file");
            assert_eq!(lesen_text(&w, "a."), Err(PFAD_UNGUELTIG));
            assert_eq!(lesen_text(&w, "a "), Err(PFAD_UNGUELTIG));
            assert_eq!(lesen_text(&w, "CON"), Err(PFAD_UNGUELTIG));
            assert_eq!(lesen_text(&w, "a/NUL"), Err(PFAD_UNGUELTIG));
            assert_eq!(lesen_text(&w, "COM1"), Err(PFAD_UNGUELTIG));
            let mut wortlich = OsString::from("\\\\?\\");
            wortlich.push(w.as_os_str());
            let wortlich = PathBuf::from(wortlich);
            fs::write(wortlich.join("CON"), "geraet\n").expect("file CON");
            fs::write(wortlich.join("b."), "punkt\n").expect("file b.");
            let i = lesen_text(&w, "").expect("root");
            assert_eq!(
                namen(&i),
                vec![
                    ("CON", Art::Datei, Some(7)),
                    ("a", Art::Ordner, None),
                    ("b.", Art::Datei, Some(6))
                ]
            );
            let s = suchen(&w, "e", &GRENZEN).expect("search");
            assert_eq!(treffer(&s), vec![("CON", 1, "geraet")]);
            assert!(!s.abgeschnitten);
        }

        /// A short name names the same entry of the same folder: a folder is read through it, a junction stays outside.
        #[test]
        fn ein_kurzname_bleibt_im_ordner() {
            let p = Probe::neu("kurz");
            let w = p.w();
            let lang = w.join("langer ordnername");
            fs::create_dir_all(&lang).expect("dir");
            fs::write(lang.join("innen.txt"), "x").expect("file");
            let j = w.join("verbindung nach draussen");
            junction(&j, &p.draussen());
            let k = kurzname(&lang, "LANGER~1");
            let kj = kurzname(&j, "VERBIN~1");
            assert_eq!(lesen_text(&w, &kj), Err(PFAD_AUSSERHALB), "{kj}");
            let i = lesen_text(&w, &k).expect("short name");
            assert_eq!(namen(&i), vec![("innen.txt", Art::Datei, Some(1))]);
            let s = suchen(&w, "GEHEIM", &GRENZEN).expect("search");
            assert_eq!(s, Suche::default());
        }

        /// No stream: a member with `:` is refused before any open, also the index stream of a folder; the search reads only the
        /// unnamed stream of a file.
        #[test]
        fn kein_alternativer_datenstrom() {
            let p = Probe::neu("strom");
            let w = p.w();
            fs::create_dir_all(w.join("dd")).expect("dir");
            fs::write(w.join("dd/x.txt"), "x").expect("file");
            fs::write(w.join("f.txt"), "offen").expect("file");
            fs::write(w.join("f.txt:geheim"), "GEHEIM\n").expect("stream of a file");
            fs::write(w.join("dd:geheim"), "GEHEIM\n").expect("stream of a folder");
            assert_eq!(
                fs::read(w.join("f.txt:geheim")).expect("stream"),
                b"GEHEIM\n"
            );
            // the index stream names the folder itself: without the check of `:` it would be listed
            assert_eq!(
                lesen_text(&w, "dd:$I30:$INDEX_ALLOCATION"),
                Err(PFAD_UNGUELTIG)
            );
            assert_eq!(lesen_text(&w, "f.txt:geheim"), Err(PFAD_UNGUELTIG));
            assert_eq!(lesen_text(&w, "dd:geheim"), Err(PFAD_UNGUELTIG));
            assert_eq!(lesen_text(&w, "dd::$DATA"), Err(PFAD_UNGUELTIG));
            let i = lesen_text(&w, "").expect("root");
            assert_eq!(
                namen(&i),
                vec![("dd", Art::Ordner, None), ("f.txt", Art::Datei, Some(5))]
            );
            let s = suchen(&w, "GEHEIM", &GRENZEN).expect("search");
            assert_eq!(s, Suche::default());
        }

        #[test]
        fn rennen_ein_ordner_wird_zwischen_zwei_schritten_zur_junction() {
            let p = Probe::neu("rennen");
            let w = p.w();
            fs::create_dir_all(w.join("a/b")).expect("dir");
            fs::write(w.join("a/b/innen.txt"), "x").expect("file");
            fs::create_dir_all(p.draussen().join("b")).expect("dir");
            fs::write(p.draussen().join("b/draussen.txt"), "x").expect("file");
            let a = w.join("a");
            let alt = p.0.join("a-alt");
            let draussen = p.draussen();
            // after `a` is opened (before member 1, `b`), `a` is moved away and a junction to the outside takes its place; the
            // open folder stays readable and movable for everyone else
            let mut tausch = |i: usize| {
                if i == 1 {
                    assert_eq!(fs::read_dir(&a).expect("listed by another").count(), 1);
                    fs::rename(&a, &alt).expect("move");
                    junction(&a, &draussen);
                }
            };
            let i = ordner_lesen_mit(&w, &["a", "b"], &GRENZEN, &mut tausch).expect("read");
            assert_eq!(namen(&i), vec![("innen.txt", Art::Datei, Some(1))]);
            assert_eq!(lesen_text(&w, "a/b"), Err(PFAD_AUSSERHALB));
        }

        #[test]
        fn gute_suche() {
            let p = Probe::neu("suche");
            let w = p.w();
            fs::create_dir_all(w.join("b")).expect("dir");
            fs::write(w.join("a.txt"), "eins\nzwei ei\r\ndrei\n").expect("file");
            fs::write(w.join("b/c.txt"), "keins").expect("file");
            fs::write(w.join("b/d.txt"), "nichts").expect("file");
            let s = suchen(&w, "ei", &GRENZEN).expect("search");
            assert_eq!(
                treffer(&s),
                vec![
                    ("a.txt", 1, "eins"),
                    ("a.txt", 2, "zwei ei"),
                    ("a.txt", 3, "drei"),
                    ("b/c.txt", 1, "keins")
                ]
            );
            assert!(!s.abgeschnitten);
            let s = suchen(&w, "zwei ei", &GRENZEN).expect("search");
            assert_eq!(treffer(&s), vec![("a.txt", 2, "zwei ei")]);
            let s = suchen(&w, "nirgends", &GRENZEN).expect("search");
            assert_eq!(s, Suche::default());
        }

        #[test]
        fn die_suche_oeffnet_keinen_harten_link_auf_eine_datei_draussen() {
            let p = Probe::neu("hardlink");
            let w = p.w();
            fs::hard_link(p.draussen().join("geheim.txt"), w.join("h.txt")).expect("hard link");
            let i = lesen_text(&w, "").expect("root");
            assert_eq!(namen(&i), vec![("h.txt", Art::Datei, Some(13))]);
            let s = suchen(&w, "GEHEIM", &GRENZEN).expect("search");
            assert_eq!(s.treffer, Vec::<Treffer>::new());
            assert!(
                s.abgeschnitten,
                "a file that is not searched marks the answer"
            );
        }

        #[test]
        fn grenzen_des_ordners() {
            let p = Probe::neu("g-ordner");
            let w = p.w();
            for n in ["a", "b", "c"] {
                fs::write(w.join(n), "x").expect("file");
            }
            let g3 = Grenzen {
                eintraege: 3,
                ..GRENZEN
            };
            let i = ordner_lesen_mit(&w, &[], &g3, &mut |_| {}).expect("read");
            assert_eq!(i.eintraege.len(), 3);
            assert!(!i.abgeschnitten);
            let g2 = Grenzen {
                eintraege: 2,
                ..GRENZEN
            };
            let i = ordner_lesen_mit(&w, &[], &g2, &mut |_| {}).expect("read");
            assert_eq!(i.eintraege.len(), 2);
            assert!(i.abgeschnitten);
            let s = suchen(&w, "x", &g2).expect("search");
            assert_eq!(s.treffer.len(), 2);
            assert!(s.abgeschnitten);
            let s = suchen(&w, "x", &g3).expect("search");
            assert_eq!(s.treffer.len(), 3);
            assert!(!s.abgeschnitten);
            fs::create_dir_all(w.join("d")).expect("dir");
            for n in ["e", "f", "g"] {
                fs::write(w.join("d").join(n), "x").expect("file");
            }
            let g4 = Grenzen {
                eintraege: 4,
                ..GRENZEN
            };
            let s = suchen(&w, "x", &g4).expect("search");
            assert_eq!(s.treffer.len(), 6);
            assert!(!s.abgeschnitten);
            let s = suchen(&w, "x", &Grenzen { eintraege: 2, ..g4 }).expect("search");
            assert!(s.abgeschnitten);
        }

        /// More entries than one listing buffer holds (64 KiB): the listing goes on with the next call.
        #[test]
        fn viele_eintraege_ueber_mehrere_puffer() {
            let p = Probe::neu("viele");
            let w = p.w();
            for n in 0..900 {
                fs::write(
                    w.join(format!("eine-lange-datei-{n:04}-{}.txt", "x".repeat(60))),
                    "",
                )
                .expect("file");
            }
            let i = ordner_lesen_mit(&w, &[], &GRENZEN, &mut |_| {}).expect("read");
            assert_eq!(i.eintraege.len(), 900);
            assert!(!i.abgeschnitten);
            assert!(i.eintraege.windows(2).all(|e| e[0].name < e[1].name));
        }

        #[test]
        fn grenzen_der_treffer_und_dateien() {
            let p = Probe::neu("g-treffer");
            let w = p.w();
            fs::write(w.join("a"), "x\nx\nx\n").expect("file");
            fs::write(w.join("b"), "x\n").expect("file");
            let g = |treffer, dateien| Grenzen {
                treffer,
                dateien,
                ..GRENZEN
            };
            let s = suchen(&w, "x", &g(4, 2)).expect("search");
            assert_eq!(s.treffer.len(), 4);
            assert!(!s.abgeschnitten);
            let s = suchen(&w, "x", &g(3, 2)).expect("search");
            assert_eq!(s.treffer.len(), 3);
            assert!(s.abgeschnitten);
            let s = suchen(&w, "x", &g(10, 1)).expect("search");
            assert_eq!(treffer(&s).len(), 3);
            assert!(s.abgeschnitten);
            let mut blicke = 0;
            let s = super::super::inhalt_suchen(&w, "x", &g(1, 2), &mut || {
                blicke += 1;
                0
            })
            .expect("search");
            assert_eq!(treffer(&s), vec![("a", 1, "x")]);
            assert!(s.abgeschnitten);
            assert_eq!(blicke, 2);
            let mut blicke = 0;
            let s = super::super::inhalt_suchen(&w, "x", &g(10, 2), &mut || {
                blicke += 1;
                0
            })
            .expect("search");
            assert_eq!(treffer(&s).len(), 4);
            assert_eq!(blicke, 3);
        }

        #[test]
        fn rennen_ein_eintrag_wird_zwischen_liste_und_oeffnen_getauscht() {
            let p = Probe::neu("rennen-suche");
            let w = p.w();
            fs::create_dir_all(w.join("d")).expect("dir");
            fs::write(w.join("d/innen.txt"), "alt").expect("file");
            fs::write(w.join("e.txt"), "alt").expect("file");
            let ablage = p.0.join("ablage");
            fs::create_dir_all(&ablage).expect("dir");
            let mut tausch = |pfad: &str| match pfad {
                "d" => {
                    fs::rename(w.join("d"), ablage.join("d")).expect("move");
                    fs::create_dir_all(w.join("d")).expect("dir");
                    fs::write(w.join("d/neu.txt"), "NEU").expect("file");
                }
                "e.txt" => {
                    fs::rename(w.join("e.txt"), ablage.join("e.txt")).expect("move");
                    fs::write(w.join("e.txt"), "NEU").expect("file");
                }
                _ => {}
            };
            let s = inhalt_suchen_mit(&w, "NEU", &GRENZEN, &mut || 0, &mut tausch).expect("search");
            assert_eq!(s.treffer, Vec::<Treffer>::new());
            assert!(s.abgeschnitten);
            let s = suchen(&w, "NEU", &GRENZEN).expect("search");
            assert_eq!(
                treffer(&s),
                vec![("d/neu.txt", 1, "NEU"), ("e.txt", 1, "NEU")]
            );
            assert!(!s.abgeschnitten);
        }

        #[test]
        fn grenze_der_antwort() {
            let p = Probe::neu("g-antwort");
            let w = p.w();
            fs::write(w.join("a"), "x\nx\n").expect("file");
            let g = |antwort_bytes| Grenzen {
                antwort_bytes,
                ..GRENZEN
            };
            let s = suchen(&w, "x", &g(152)).expect("search");
            assert_eq!(s.treffer.len(), 2);
            assert!(!s.abgeschnitten);
            let s = suchen(&w, "x", &g(151)).expect("search");
            assert_eq!(s.treffer.len(), 1);
            assert!(s.abgeschnitten);
        }

        #[test]
        fn grenzen_der_tiefe() {
            let p = Probe::neu("g-tiefe");
            let w = p.w();
            fs::create_dir_all(w.join("1/2")).expect("dir");
            fs::write(w.join("1/a"), "x").expect("file");
            fs::write(w.join("1/2/b"), "x").expect("file");
            let g = |tiefe| Grenzen { tiefe, ..GRENZEN };
            let s = suchen(&w, "x", &g(2)).expect("search");
            assert_eq!(treffer(&s), vec![("1/2/b", 1, "x"), ("1/a", 1, "x")]);
            assert!(!s.abgeschnitten);
            let s = suchen(&w, "x", &g(1)).expect("search");
            assert_eq!(treffer(&s), vec![("1/a", 1, "x")]);
            assert!(s.abgeschnitten);
        }

        #[test]
        fn grenzen_der_bytes() {
            let p = Probe::neu("g-bytes");
            let w = p.w();
            fs::write(w.join("a"), "abcx").expect("file");
            fs::write(w.join("b"), "x").expect("file");
            let g = |datei_bytes, gesamt_bytes| Grenzen {
                datei_bytes,
                gesamt_bytes,
                ..GRENZEN
            };
            let s = suchen(&w, "x", &g(4, 5)).expect("search");
            assert_eq!(treffer(&s), vec![("a", 1, "abcx"), ("b", 1, "x")]);
            assert!(!s.abgeschnitten);
            let s = suchen(&w, "x", &g(3, 100)).expect("search");
            assert_eq!(treffer(&s), vec![("b", 1, "x")]);
            assert!(s.abgeschnitten);
            let s = suchen(&w, "x", &g(4, 4)).expect("search");
            assert_eq!(treffer(&s), vec![("a", 1, "abcx")]);
            assert!(s.abgeschnitten);
            let s = suchen(&w, "x", &g(4, 3)).expect("search");
            assert_eq!(s.treffer, Vec::<Treffer>::new());
            assert!(s.abgeschnitten);
            let s = suchen(&w, "ab", &g(4, 3)).expect("search");
            assert_eq!(treffer(&s), vec![("a", 1, "abc")]);
            assert!(s.abgeschnitten);
            fs::write(w.join("b"), "xyz").expect("file");
            let s = suchen(&w, "y", &g(4, 6)).expect("search");
            assert_eq!(treffer(&s), vec![("b", 1, "xy")]);
            assert!(s.abgeschnitten);
            let s = suchen(&w, "y", &g(4, 7)).expect("search");
            assert_eq!(treffer(&s), vec![("b", 1, "xyz")]);
            assert!(!s.abgeschnitten);
        }

        #[test]
        fn grenze_der_laufzeit_mit_der_uhr_des_dienstes() {
            let probe = Probe::neu("g-zeit");
            let w = probe.w();
            for n in ["a", "b", "c"] {
                fs::write(w.join(n), "x").expect("file");
            }
            let g = Grenzen {
                laufzeit_ms: 10,
                ..GRENZEN
            };
            let mut zeit = 0;
            let mut uhr = || {
                let jetzt = zeit;
                zeit += 4;
                jetzt
            };
            let s = super::super::inhalt_suchen(&w, "x", &g, &mut uhr).expect("search");
            assert_eq!(treffer(&s), vec![("a", 1, "x"), ("b", 1, "x")]);
            assert!(s.abgeschnitten);
            let s = super::super::inhalt_suchen(&w, "x", &g, &mut || 7).expect("search");
            assert_eq!(s.treffer.len(), 3);
            assert!(!s.abgeschnitten);
            let mut z = 100;
            let mut zurueck = || {
                z -= 1;
                z
            };
            let s = super::super::inhalt_suchen(&w, "x", &g, &mut zurueck).expect("search");
            assert_eq!(s.treffer.len(), 3);
        }

        /// Entries without rights: the list decides, also for an elevated account with a backup privilege (no open has backup
        /// intent below the first open of the root).
        #[test]
        fn unlesbare_eintraege_markieren_die_antwort() {
            let p = Probe::neu("rechte");
            let w = p.w();
            fs::create_dir_all(w.join("zu")).expect("dir");
            fs::write(w.join("zu/x"), "x").expect("file");
            fs::write(w.join("f"), "x").expect("file");
            fs::write(w.join("g"), "x").expect("file");
            let n = nutzer();
            icacls(&w.join("zu"), &["/deny", &format!("{n}:(RD)")]);
            icacls(&w.join("g"), &["/deny", &format!("{n}:(RD)")]);
            let s = suchen(&w, "x", &GRENZEN).expect("search");
            assert_eq!(treffer(&s), vec![("f", 1, "x")]);
            assert!(s.abgeschnitten);
            assert_eq!(lesen_text(&w, "zu"), Err(NICHT_LESBAR));
            let i = lesen_text(&w, "").expect("root");
            assert_eq!(i.eintraege.len(), 3);
            assert!(!i.abgeschnitten);
            icacls(&w.join("zu"), &["/remove:d", &n]);
            icacls(&w, &["/deny", &format!("{n}:(RD)")]);
            assert_eq!(
                ordner_lesen_mit(&w, &[], &GRENZEN, &mut |_| {}),
                Err(NICHT_LESBAR)
            );
            assert_eq!(suchen(&w, "x", &GRENZEN), Err(NICHT_LESBAR));
            icacls(&w, &["/remove:d", &n]);
            assert!(lesen_text(&w, "").is_ok());
        }

        #[test]
        fn nur_lesen_liest_bis_zur_grenze() {
            let p = Probe::neu("lesen");
            let f = p.w().join("f");
            fs::write(&f, "abcd").expect("file");
            let offen = |pfad: &Path| File::open(pfad).expect("open");
            assert_eq!(lesen(offen(&f), 4), (b"abcd".to_vec(), true));
            assert_eq!(lesen(offen(&f), 5), (b"abcd".to_vec(), true));
            assert_eq!(lesen(offen(&f), 3), (b"abc".to_vec(), false));
            assert_eq!(lesen(offen(&f), 0), (Vec::new(), false));
        }

        /// A name that is no valid UTF-16 (a lone surrogate, which NTFS keeps) is left out with a mark.
        #[test]
        fn namen_ohne_gueltiges_utf16_fehlen_mit_merkmal() {
            let p = Probe::neu("utf16");
            let w = p.w();
            fs::write(w.join(OsString::from_wide(&[0x61, 0xD800])), "x").expect("file");
            fs::write(w.join("b"), "x").expect("file");
            let i = lesen_text(&w, "").expect("root");
            assert_eq!(namen(&i), vec![("b", Art::Datei, Some(1))]);
            assert!(i.abgeschnitten);
            let s = suchen(&w, "x", &GRENZEN).expect("search");
            assert_eq!(treffer(&s), vec![("b", 1, "x")]);
            assert!(s.abgeschnitten);
        }

        /// Makes the existing folder (empty) or file `p` a reparse point in place, keeping its file id (`FSCTL_SET_REPARSE_POINT`): a
        /// folder becomes a junction to `ziel`, a file gets a reparse point of a tag outside Microsoft (`REPARSE_GUID_DATA_BUFFER`),
        /// which the walk refuses like any other tag.
        fn reparse_setzen(p: &Path, ordner: bool, ziel: &Path) {
            let mut puffer: Vec<u8> = Vec::new();
            if ordner {
                let mut sub: Vec<u16> = "\\??\\".encode_utf16().collect();
                sub.extend(ziel.as_os_str().encode_wide());
                let druck: Vec<u16> = ziel.as_os_str().encode_wide().collect();
                let laenge = |n: usize| u16::try_from(n * 2).expect("length");
                let mut daten: Vec<u8> = Vec::new();
                for z in [
                    0,
                    laenge(sub.len()),
                    laenge(sub.len() + 1),
                    laenge(druck.len()),
                ] {
                    daten.extend(z.to_le_bytes());
                }
                for c in sub.iter().chain([&0]).chain(druck.iter()).chain([&0]) {
                    daten.extend(c.to_le_bytes());
                }
                puffer.extend(0xA000_0003_u32.to_le_bytes());
                puffer.extend(u16::try_from(daten.len()).expect("length").to_le_bytes());
                puffer.extend(0_u16.to_le_bytes());
                puffer.extend(daten);
            } else {
                puffer.extend(0x0000_4C39_u32.to_le_bytes());
                puffer.extend(4_u16.to_le_bytes());
                puffer.extend(0_u16.to_le_bytes());
                puffer.extend([
                    0x4C, 0x39, 0x57, 0x49, 0x4E, 0x2D, 0x41, 0x4F, 0x9A, 0x1B, 0x2C, 0x3D, 0x4E,
                    0x5F, 0x60, 0x71,
                ]);
                puffer.extend(*b"L9W!");
            }
            let griff = OpenOptions::new()
                .write(true)
                .share_mode(TEILEN)
                .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
                .open(p)
                .expect("open for the reparse point");
            let mut zurueck = 0_u32;
            // SAFETY: valid handle with write access; the buffer holds a `REPARSE_DATA_BUFFER` of its own length and lives for the
            // call; there is no output buffer and no overlapped I/O.
            let ok = unsafe {
                DeviceIoControl(
                    griff.as_raw_handle(),
                    0x0009_00A4,
                    puffer.as_ptr().cast(),
                    u32::try_from(puffer.len()).expect("length"),
                    std::ptr::null_mut(),
                    0,
                    &raw mut zurueck,
                    std::ptr::null_mut(),
                )
            };
            assert_ne!(
                ok,
                0,
                "FSCTL_SET_REPARSE_POINT: {}",
                io::Error::last_os_error()
            );
        }

        /// A folder that becomes a junction in place between the listing and the open keeps its file id: only the check of the
        /// handle keeps the search out of it.
        #[test]
        fn ein_ordner_wird_an_ort_und_stelle_zur_junction() {
            let p = Probe::neu("vorort-ordner");
            let w = p.w();
            fs::create_dir_all(w.join("d")).expect("dir");
            let ziel = p.draussen();
            let mut tausch = |pfad: &str| {
                if pfad == "d" {
                    reparse_setzen(&w.join("d"), true, &ziel);
                }
            };
            let s =
                inhalt_suchen_mit(&w, "GEHEIM", &GRENZEN, &mut || 0, &mut tausch).expect("search");
            assert_eq!(s.treffer, Vec::<Treffer>::new());
            assert!(s.abgeschnitten, "the folder that changed marks the answer");
            let i = lesen_text(&w, "").expect("root");
            assert_eq!(namen(&i), vec![("d", Art::Anderes, None)]);
            assert_eq!(lesen_text(&w, "d"), Err(PFAD_AUSSERHALB));
        }

        /// A file that becomes a reparse point in place between the listing and the open keeps its file id: only the check of the
        /// handle keeps the search from reading it.
        #[test]
        fn eine_datei_wird_an_ort_und_stelle_zum_reparse_punkt() {
            let p = Probe::neu("vorort-datei");
            let w = p.w();
            fs::write(w.join("f.txt"), "NEU\n").expect("file");
            let ziel = p.draussen().join("geheim.txt");
            let mut tausch = |pfad: &str| {
                if pfad == "f.txt" {
                    reparse_setzen(&w.join("f.txt"), false, &ziel);
                }
            };
            let s = inhalt_suchen_mit(&w, "E", &GRENZEN, &mut || 0, &mut tausch).expect("search");
            assert_eq!(s.treffer, Vec::<Treffer>::new());
            assert!(s.abgeschnitten, "the file that changed marks the answer");
            let i = lesen_text(&w, "").expect("root");
            assert_eq!(namen(&i), vec![("f.txt", Art::Anderes, None)]);
        }

        /// A handle that is no folder cannot be listed: that is `None`, never an empty list.
        #[test]
        fn eine_datei_laesst_sich_nicht_auflisten() {
            let p = Probe::neu("datei-liste");
            let w = p.w();
            fs::write(w.join("f"), "x").expect("file");
            let wurzel = wurzel_oeffnen(&w).expect("root");
            let name: Vec<u16> = "f".encode_utf16().collect();
            let h = oeffnen(
                &wurzel.h,
                &name,
                FILE_READ_DATA | FILE_READ_ATTRIBUTES,
                FILE_NON_DIRECTORY_FILE,
            )
            .expect("file");
            let info = info_von(&h).expect("info");
            assert!(namen_lesen(&Griff { h, info }, 10).is_none());
        }

        /// A malformed listing buffer is never read past its end.
        #[test]
        fn ein_kaputter_puffer_endet_ohne_eintrag() {
            assert!(eintrag_bei(&[0_u8; 100], 0).is_none());
            let mut b = vec![0_u8; 120];
            b[AB_NAMENLAENGE] = 40;
            assert!(eintrag_bei(&b, 0).is_none(), "the name runs past the end");
            b[AB_NAMENLAENGE] = 3;
            assert!(eintrag_bei(&b, 0).is_none(), "an odd length");
            b[AB_NAMENLAENGE] = 2;
            b[AB_NAME] = b'a';
            let (n, weiter) = eintrag_bei(&b, 0).expect("entry");
            assert_eq!(
                (n.text.as_deref(), weiter, n.art),
                (Some("a"), 0, Art::Datei)
            );
            assert!(eintrag_bei(&b, usize::MAX - 2).is_none());
        }

        /// The status of `NtCreateFile` as `oeffnen` reads it (`NT_SUCCESS`): an error or a warning is never a handle, even when the
        /// variable holds one; a success (also an informational one) with a handle is that handle; a success without one is none.
        #[test]
        fn nur_ein_erfolg_mit_griff_ist_ein_griff() {
            let griff = std::ptr::dangling_mut::<c_void>();
            // STATUS_ACCESS_DENIED, STATUS_OBJECT_NAME_NOT_FOUND, STATUS_BUFFER_OVERFLOW (a warning), STATUS_SUCCESS and
            // STATUS_OPLOCK_BREAK_IN_PROGRESS (informational)
            let status: [u32; 5] = [0xC000_0022, 0xC000_0034, 0x8000_0005, 0, 0x0000_0108];
            let gesehen: Vec<(u32, bool)> = status
                .iter()
                .map(|&s| (s, ist_griff(i32::from_ne_bytes(s.to_ne_bytes()), griff)))
                .collect();
            assert_eq!(
                gesehen,
                vec![
                    (0xC000_0022, false),
                    (0xC000_0034, false),
                    (0x8000_0005, false),
                    (0, true),
                    (0x0000_0108, true)
                ]
            );
            assert!(
                !ist_griff(0, std::ptr::null_mut()),
                "a success without a handle"
            );
            assert!(
                !ist_griff(-1, std::ptr::null_mut()),
                "an error without a handle"
            );
        }

        /// The flags of the words of this module built with `|` have no bit in common, and the two halves of the file id never
        /// overlap, so `|` and `^` give the same word (mutants/dienst.liste names this test for those mutants). A flag that later
        /// shares a bit with another of its word breaks this test.
        #[test]
        fn flaggen_ohne_gemeinsames_bit() {
            fn paarweise_disjunkt(flaggen: &[u32]) -> bool {
                flaggen
                    .iter()
                    .enumerate()
                    .all(|(i, a)| *a != 0 && flaggen[i + 1..].iter().all(|b| a & b == 0))
            }
            let teilen = [FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_SHARE_DELETE];
            assert!(paarweise_disjunkt(&teilen));
            assert_eq!(teilen.iter().fold(0, |w, f| w | f), TEILEN);
            let ordner = [FILE_LIST_DIRECTORY, FILE_TRAVERSE, FILE_READ_ATTRIBUTES];
            assert!(paarweise_disjunkt(&ordner));
            assert_eq!(ordner.iter().fold(0, |w, f| w | f), ORDNER_ZUGRIFF);
            // the file id: the high half shifted by 32 and the low half, both at their largest
            let info = DateiInfo {
                attribute: 0,
                zeiten: [0; 6],
                volume: 0,
                groesse_hoch: 0,
                groesse_tief: 0,
                links: 1,
                index_hoch: u32::MAX,
                index_tief: u32::MAX,
            };
            let hoch = u64::from(info.index_hoch) << 32;
            let tief = u64::from(info.index_tief);
            assert_eq!(hoch & tief, 0);
            assert_eq!(info.kennung(), hoch ^ tief);
            assert_eq!(info.kennung(), u64::MAX);
        }
    }
}

/// DI-L5 point 1 under Windows (contract `dienst`): the display name is the last part of the working folder, where `\` and `/`
/// separate and separators at the end do not count; a drive alone (`C:\`) gives `""` like `/`. Always `Some`; the `Option`
/// keeps the Unix code of `verwaltung::projekt_von` reachable.
// the caller in `verwaltung.rs` takes `Some` as the name and falls through to the Unix code on `None`; Windows always has a name
#[allow(clippy::unnecessary_wraps)]
pub(crate) fn projekt_von(ordner: &str) -> Option<&str> {
    let trenner = |c: char| c == '\\' || c == '/';
    let ohne = ordner.trim_end_matches(trenner);
    let name = ohne.rsplit(trenner).next().unwrap_or("");
    let laufwerk = name.len() == ohne.len()
        && name.len() == 2
        && name.ends_with(':')
        && name.starts_with(|c: char| c.is_ascii_alphabetic());
    Some(if laufwerk { "" } else { name })
}

#[cfg(test)]
mod projekt_tests {
    use super::projekt_von;

    #[test]
    fn das_projekt_trennt_unter_windows_an_backslash_und_schraegstrich() {
        assert_eq!(projekt_von("C:\\home\\a\\kunde-x"), Some("kunde-x"));
        assert_eq!(projekt_von("C:\\home\\a\\kunde-x\\"), Some("kunde-x"));
        assert_eq!(projekt_von("D:\\p"), Some("p"));
        assert_eq!(projekt_von("C:\\"), Some(""));
        assert_eq!(projekt_von("C:\\a/b"), Some("b"));
        assert_eq!(projekt_von("/home/a/kunde-x"), Some("kunde-x"));
        assert_eq!(projekt_von("/"), Some(""));
        assert_eq!(projekt_von(""), Some(""));
        assert_eq!(projekt_von("x\\C:"), Some("C:"));
    }
}

/// VM tests (Nachtrag 01.12.2026, decision of the orchestrator): measurements that need the Windows test machine, behind the feature
/// `pruefbau` and `#[ignore]`; run there with `dienst-test.exe vm_ --ignored --test-threads=1 --nocapture`, after the setup script
/// (state only). The agent of a case is this test program again, started by `Angehalten::erzeugen` in the app container, with its role
/// in [`ROLLE`]; it writes its measured lines into a file of [`AUS`], which the test reads. Every test prints its lines `GEMESSEN ...`.
#[cfg(all(test, feature = "pruefbau"))]
#[allow(
    clippy::print_stderr,
    clippy::too_many_lines,
    clippy::missing_panics_doc
)]
mod vm_tests {
    use super::*;

    /// The role of this program as the agent or one of its children (empty: the test itself).
    const ROLLE: &str = "WB_VM_ROLLE";
    /// The folder of the measured lines; the app container may change it (setup script).
    const AUS: &str = "WB_VM_AUS";
    /// The name of the file of one run in [`AUS`] (without `.txt`).
    const LAUF: &str = "WB_VM_LAUF";
    /// W1: the file with the pid of the first agent.
    const PID_DATEI: &str = "WB_VM_PID";
    /// The SID of the platform service in text form, for the agent of point 8.
    const DIENST: &str = "WB_VM_DIENST";
    /// A folder without inheritable entries that the app container may change (setup script).
    const OHNE_VERERBUNG: &str = "WB_VM_OHNE_VERERBUNG";
    /// The masks that a second run tries on the agent of the first (W1).
    const MASKEN: [(u32, &str); 8] = [
        (0x001F_FFFF, "PROCESS_ALL_ACCESS"),
        (0x0000_1000, "PROCESS_QUERY_LIMITED_INFORMATION"),
        (0x0000_0400, "PROCESS_QUERY_INFORMATION"),
        (0x0000_0010, "PROCESS_VM_READ"),
        (0x0000_0001, "PROCESS_TERMINATE"),
        (0x0002_0000, "READ_CONTROL"),
        (0x0004_0000, "WRITE_DAC"),
        (0x0010_0000, "SYNCHRONIZE"),
    ];
    std::thread_local! {
        /// Counter check of W1 (`sddl_mit_container`): the descriptor of the agent gives the app container `GA`, as before 01.12.2026.
        static SDDL_MIT_CONTAINER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    /// `true` while the counter check of W1 is on in this thread.
    pub(super) fn sddl_mit_container() -> bool {
        SDDL_MIT_CONTAINER.with(std::cell::Cell::get)
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateThread(
            sicherheit: *const c_void,
            stapel: usize,
            start: unsafe extern "system" fn(*mut c_void) -> u32,
            wert: *mut c_void,
            flags: u32,
            id: *mut u32,
        ) -> *mut c_void;
        fn CreateFileMappingW(
            datei: *mut c_void,
            sicherheit: *const c_void,
            schutz: u32,
            hoch: u32,
            tief: u32,
            name: *const u16,
        ) -> *mut c_void;
        fn CreateEventW(
            sicherheit: *const c_void,
            manuell: i32,
            an: i32,
            name: *const u16,
        ) -> *mut c_void;
        fn CreateMutexW(sicherheit: *const c_void, besitz: i32, name: *const u16) -> *mut c_void;
        fn OpenThread(zugriff: u32, erben: i32, faden: u32) -> *mut c_void;
        fn CreateFileW(
            name: *const u16,
            zugriff: u32,
            teilen: u32,
            sicherheit: *const c_void,
            art: u32,
            flags: u32,
            vorlage: *mut c_void,
        ) -> *mut c_void;
        fn CreateNamedPipeW(
            name: *const u16,
            offen: u32,
            art: u32,
            instanzen: u32,
            aus: u32,
            ein: u32,
            frist: u32,
            sicherheit: *const c_void,
        ) -> *mut c_void;
        fn GetLastError() -> u32;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetProcessWindowStation() -> *mut c_void;
        fn GetThreadDesktop(faden: u32) -> *mut c_void;
        fn GetUserObjectInformationW(
            griff: *mut c_void,
            index: i32,
            info: *mut c_void,
            laenge: u32,
            noetig: *mut u32,
        ) -> i32;
        fn OpenWindowStationW(name: *const u16, erben: i32, zugriff: u32) -> *mut c_void;
        fn OpenDesktopW(name: *const u16, flags: u32, erben: i32, zugriff: u32) -> *mut c_void;
        fn CloseWindowStation(griff: *mut c_void) -> i32;
        fn CloseDesktop(griff: *mut c_void) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThreadId() -> u32;
        fn GetCurrentProcessId() -> u32;
        fn ProcessIdToSessionId(pid: u32, sitzung: *mut u32) -> i32;
        fn OpenMutexW(zugriff: u32, erben: i32, name: *const u16) -> *mut c_void;
    }

    /// Point 9: the name of the mutex the agent tries.
    const MUTEX: &str = "WB_VM_MUTEX";
    /// `SYNCHRONIZE`: the right of `OpenMutexW`.
    const MUTEX_OEFFNEN: u32 = 0x0010_0000;
    /// `ERROR_ALREADY_EXISTS` after `CreateMutexW`.
    const SCHON_DA: u32 = 183;

    /// Owner, protection and access list of the kernel object `griff` as `besitzer=<SID> geschuetzt=<bool> liste=<entries>`.
    fn objekt_sicherheit(griff: *mut c_void) -> String {
        let (mut besitzer, mut dacl, mut beschreibung) = (
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        );
        // SAFETY: `griff` is a valid handle with `READ_CONTROL`; owner and list point into `beschreibung`, freed below.
        let rc = unsafe {
            GetSecurityInfo(
                griff,
                SE_KERNEL_OBJECT,
                OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
                &raw mut besitzer,
                std::ptr::null_mut(),
                &raw mut dacl,
                std::ptr::null_mut(),
                &raw mut beschreibung,
            )
        };
        if rc != 0 {
            return format!("fehler={rc}");
        }
        let sicherheit = sicherheit_aus(besitzer, dacl, beschreibung);
        let text = format!(
            "besitzer={} geschuetzt={} liste={}",
            sicherheit
                .besitzer
                .as_ref()
                .and_then(|b| sid_text(b.as_ptr().cast()).ok())
                .unwrap_or_default(),
            sicherheit.geschuetzt,
            liste(griff, SE_KERNEL_OBJECT)
        );
        // SAFETY: from `LocalAlloc` of the call above, freed once.
        unsafe { LocalFree(beschreibung) };
        text
    }

    /// `CreateMutexW` without a descriptor, not owned; the handle (null on failure) and `GetLastError` right after.
    fn mutex_anlegen(name: &[u16]) -> (*mut c_void, u32) {
        // SAFETY: `name` ends with NUL and lives for the call; the caller closes the handle.
        unsafe {
            let h = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
            (h, GetLastError())
        }
    }

    /// `SE_WINDOW_OBJECT` of `GetSecurityInfo`.
    const SE_WINDOW_OBJECT: i32 = 7;
    /// `UOI_NAME` of `GetUserObjectInformationW`.
    const UOI_NAME: i32 = 2;
    /// `READ_CONTROL`: the right a process in the app container needs on window station and desktop, or it ends with 0xC0000142.
    const FENSTER_RECHT: u32 = 0x0002_0000;
    /// `READ_CONTROL | WRITE_DAC`: the test opens window station and desktop with it.
    const FENSTER_OEFFNEN: u32 = 0x0006_0000;

    /// The name of a window station or desktop, with its closing NUL.
    fn objekt_name(griff: *mut c_void) -> Vec<u16> {
        let mut puffer = [0_u16; 256];
        let mut noetig = 0_u32;
        // SAFETY: `griff` is the window station or desktop of this process; `puffer` holds 512 bytes and lives for the call.
        let ok = unsafe {
            GetUserObjectInformationW(
                griff,
                UOI_NAME,
                puffer.as_mut_ptr().cast(),
                512,
                &raw mut noetig,
            )
        };
        assert!(ok != 0, "name: {}", io::Error::last_os_error());
        let ende = puffer.iter().position(|&c| c == 0).expect("NUL");
        puffer[..=ende].to_vec()
    }

    /// The test grant of step 6d of the start of a run: `READ_CONTROL` on the window station and the desktop of this process for the
    /// SID of the app container and the capability SID (as the start of a run does it). On drop the saved lists come back.
    struct Fensterfreigabe {
        objekte: Vec<(*mut c_void, bool, *mut c_void, *mut c_void)>,
    }

    impl Fensterfreigabe {
        fn setzen(name: &str) -> Self {
            let container = ContainerSid::von(name).expect("SID of the app container");
            let faehigkeit = Faehigkeit::von(FAEHIGKEIT).expect("capability SID");
            // SAFETY: plain calls; the handles belong to this process and thread and are never closed here.
            let (station, desktop) = unsafe {
                (
                    GetProcessWindowStation(),
                    GetThreadDesktop(GetCurrentThreadId()),
                )
            };
            let mut objekte = Vec::new();
            for (eigen, ist_desktop) in [(station, false), (desktop, true)] {
                let n = objekt_name(eigen);
                // SAFETY: `n` ends with NUL and lives for the call; the handle is closed on drop.
                let g = unsafe {
                    if ist_desktop {
                        OpenDesktopW(n.as_ptr(), 0, 0, FENSTER_OEFFNEN)
                    } else {
                        OpenWindowStationW(n.as_ptr(), 0, FENSTER_OEFFNEN)
                    }
                };
                let text = String::from_utf16_lossy(&n[..n.len() - 1]);
                assert!(!g.is_null(), "open {text}: {}", io::Error::last_os_error());
                let (mut dacl, mut beschreibung) = (std::ptr::null_mut(), std::ptr::null_mut());
                // SAFETY: `g` has `READ_CONTROL`; `dacl` points into `beschreibung`, which lives until drop.
                let rc = unsafe {
                    GetSecurityInfo(
                        g,
                        SE_WINDOW_OBJECT,
                        DACL_SECURITY_INFORMATION,
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                        &raw mut dacl,
                        std::ptr::null_mut(),
                        &raw mut beschreibung,
                    )
                };
                assert_eq!(rc, 0, "list of {text}");
                let eintraege = [container.0, faehigkeit.0].map(|sid| Freigabe {
                    rechte: FENSTER_RECHT,
                    art: GRANT_ACCESS,
                    erbe: 0,
                    mehrfach: std::ptr::null_mut(),
                    mehrfach_art: 0,
                    form: 0,
                    typ: 0,
                    name: sid,
                });
                let mut neu: *mut c_void = std::ptr::null_mut();
                // SAFETY: two entries whose SIDs live for the call; `dacl` lives in `beschreibung`; `neu` is freed below.
                let rc = unsafe { SetEntriesInAclW(2, eintraege.as_ptr(), dacl, &raw mut neu) };
                assert_eq!(rc, 0, "entries for {text}");
                // SAFETY: `g` has `WRITE_DAC`; only the list changes; `neu` came from `LocalAlloc` and is freed once.
                let rc = unsafe {
                    let rc = SetSecurityInfo(
                        g,
                        SE_WINDOW_OBJECT,
                        DACL_SECURITY_INFORMATION,
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                        neu,
                        std::ptr::null(),
                    );
                    LocalFree(neu);
                    rc
                };
                assert_eq!(rc, 0, "grant on {text}");
                eprintln!(
                    "vm: GEMESSEN fensterfreigabe {text} = {}",
                    liste(g, SE_WINDOW_OBJECT)
                );
                objekte.push((g, ist_desktop, beschreibung, dacl));
            }
            Self { objekte }
        }
    }

    impl Drop for Fensterfreigabe {
        fn drop(&mut self) {
            for &(g, ist_desktop, beschreibung, dacl) in &self.objekte {
                // SAFETY: `g` was opened with `WRITE_DAC`; `dacl` is the saved list inside `beschreibung`; both are released once.
                unsafe {
                    let rc = SetSecurityInfo(
                        g,
                        SE_WINDOW_OBJECT,
                        DACL_SECURITY_INFORMATION,
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                        dacl,
                        std::ptr::null(),
                    );
                    eprintln!("vm: GEMESSEN fensterfreigabe zurueck rc={rc}");
                    LocalFree(beschreibung);
                    if ist_desktop {
                        CloseDesktop(g);
                    } else {
                        CloseWindowStation(g);
                    }
                }
            }
        }
    }

    /// The entries of the access list of `griff` (an object of `typ`, `SE_KERNEL_OBJECT` or `SE_FILE_OBJECT`) as
    /// `(<type>;<mask>;<SID>)`, or the error.
    fn liste(griff: *mut c_void, typ: i32) -> String {
        let mut dacl: *mut c_void = std::ptr::null_mut();
        let mut beschreibung: *mut c_void = std::ptr::null_mut();
        // SAFETY: a valid handle with `READ_CONTROL`; `dacl` points into `beschreibung`, freed below.
        let rc = unsafe {
            GetSecurityInfo(
                griff,
                typ,
                DACL_SECURITY_INFORMATION,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &raw mut dacl,
                std::ptr::null_mut(),
                &raw mut beschreibung,
            )
        };
        if rc != 0 {
            return format!("fehler={rc}");
        }
        let text = eintraege_text(liste_eintraege(dacl).as_deref());
        // SAFETY: from `GetSecurityInfo`, freed once.
        unsafe { LocalFree(beschreibung) };
        text
    }

    fn eintraege_text(eintraege: Option<&[Eintrag]>) -> String {
        let Some(eintraege) = eintraege else {
            return "null".to_owned();
        };
        let mut text = String::new();
        for e in eintraege {
            let sid = e
                .sid
                .as_ref()
                .and_then(|s| sid_text(s.as_ptr().cast()).ok())
                .unwrap_or_default();
            let _ = std::fmt::Write::write_fmt(
                &mut text,
                format_args!("({};{:x};{sid})", e.typ, e.maske),
            );
        }
        text
    }

    /// The access list of the own primary token, or the error.
    fn token_liste() -> String {
        let mut token: *mut c_void = std::ptr::null_mut();
        // SAFETY: the pseudo handle of the own process; `token` receives a new handle, closed below.
        if unsafe { OpenProcessToken(GetCurrentProcess(), READ_CONTROL, &raw mut token) } == 0 {
            // SAFETY: no argument.
            return format!("fehler={}", unsafe { GetLastError() });
        }
        let text = liste(token, SE_KERNEL_OBJECT);
        // SAFETY: the handle of the call above, closed once.
        unsafe { CloseHandle(token) };
        text
    }

    /// Appends `zeile` to the file of this run in [`AUS`].
    fn schreiben(zeile: &str) {
        let (Ok(aus), Ok(lauf)) = (std::env::var(AUS), std::env::var(LAUF)) else {
            return;
        };
        if let Ok(mut f) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(Path::new(&aus).join(format!("{lauf}.txt")))
        {
            let _ = writeln!(f, "{zeile}");
        }
    }

    /// Starts this program as a child with `rolle` (inherits the default access list of the own token); waits for its end.
    fn kind(rolle: &str) -> String {
        let exe = std::env::current_exe().expect("own program");
        match std::process::Command::new(exe)
            .args(helfer_argumente())
            .env(ROLLE, rolle)
            .status()
        {
            Ok(s) => format!("{rolle} exit={:?}", s.code()),
            Err(e) => format!("{rolle} startfehler={e}"),
        }
    }

    /// Starts this program as a child with `rolle` and its own descriptor `sddl` (`lpProcessAttributes`); waits for its end.
    fn kind_mit_beschreibung(rolle: &str, sddl: &str) -> String {
        let beschreibung = Beschreibung::von(sddl).expect("descriptor");
        let attribute = SicherheitsAttribute {
            laenge: u32::try_from(size_of::<SicherheitsAttribute>()).unwrap_or(0),
            beschreibung: beschreibung.zeiger(),
            erben: 0,
        };
        let exe = std::env::current_exe().expect("own program");
        let mut argv = vec![exe.to_string_lossy().into_owned()];
        argv.extend(helfer_argumente());
        let programm = breit(&argv[0]);
        let mut zeile = befehlszeile(&argv);
        // SAFETY: an all-zero `STARTUPINFOW` is valid; `cb` is set right after.
        let mut start: StartInfo = unsafe { std::mem::zeroed() };
        start.cb = u32::try_from(size_of::<StartInfo>()).unwrap_or(0);
        let mut info = ProzessInfo {
            prozess: std::ptr::null_mut(),
            faden: std::ptr::null_mut(),
            pid: 0,
            faden_id: 0,
        };
        // SAFETY: test code: `std::env::set_var` while the agent runs one thread of its own (the role of the child goes through the
        // environment of the child, which this process passes on).
        unsafe { std::env::set_var(ROLLE, rolle) };
        // SAFETY: the texts end with NUL and `zeile` is writable; `attribute` and the descriptor live for the call; `info` receives
        // the handles, closed below.
        let ok = unsafe {
            CreateProcessW(
                programm.as_ptr(),
                zeile.as_mut_ptr(),
                (&raw const attribute).cast(),
                std::ptr::null(),
                0,
                0,
                std::ptr::null(),
                std::ptr::null(),
                (&raw const start).cast(),
                &raw mut info,
            )
        };
        if ok == 0 {
            return format!("{rolle} startfehler={}", io::Error::last_os_error());
        }
        let mut code: u32 = 0;
        // SAFETY: the handles of the call above, waited for and closed once.
        unsafe {
            WaitForSingleObject(info.prozess, 30_000);
            GetExitCodeProcess(info.prozess, &raw mut code);
            CloseHandle(info.faden);
            CloseHandle(info.prozess);
        }
        format!("{rolle} exit={code}")
    }

    /// The arguments of this test program that run only [`vm_helfer`].
    fn helfer_argumente() -> Vec<String> {
        let name = format!(
            "{}::vm_helfer",
            module_path!().split_once("::").map_or("", |t| t.1)
        );
        [
            "--exact",
            &name,
            "--ignored",
            "--test-threads=1",
            "--nocapture",
        ]
        .iter()
        .map(|s| (*s).to_owned())
        .collect()
    }

    /// The SID of the platform service of the test machine, or `NT SERVICE\ALL SERVICES` when the service is not set up.
    fn dienst_sid() -> Vec<u8> {
        konto_sid(PLATTFORM_KONTO).unwrap_or_else(|_| ALLE_DIENSTE_SID.to_vec())
    }

    /// How an agent of a VM test gets the capability of its run (way "Capability je Lauf", decision of the orchestrator,
    /// 01.12.2026).
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    enum LaufArt {
        /// As the starter: the capability `werkbankLauf.vm.<run>.<role>` in the token, and in the default access list instead of the
        /// app container.
        Neu,
        /// As before 01.12.2026 (counter check of F1): no capability of the run, the app container keeps `GA` in the default list.
        Alt,
        /// The default list names the capability of the run, the token does not carry it (counter check 4 of point 9).
        OhneImToken,
    }

    /// Starts an agent of `rolle` in the app container `name` as the starter does in step 8a (entry `TOKEN_QUERY`, the default list
    /// of point 8 when `vorgabe`, the narrowed token of finding H2 when `eng`), lets it run and returns it.
    fn agent(rolle: &str, lauf: &str, name: &str, vorgabe: bool, eng: bool) -> Angehalten {
        agent_mit(rolle, lauf, name, vorgabe, eng, LaufArt::Neu)
    }

    /// [`agent`] with the kind of the capability of the run.
    fn agent_mit(
        rolle: &str,
        lauf: &str,
        name: &str,
        vorgabe: bool,
        eng: bool,
        art: LaufArt,
    ) -> Angehalten {
        let dienst = dienst_sid();
        let lauf_name = format!("{LAUF_FAEHIGKEIT}.vm.{lauf}.{rolle}");
        let lauf_sid = sid_kopie(
            Faehigkeit::von(&lauf_name)
                .expect("capability of the run")
                .0,
        )
        .expect("SID of the run");
        let container =
            sid_kopie(ContainerSid::von(name).expect("SID of the app container").0).expect("SID");
        // SAFETY: test code, run with `--test-threads=1`: the environment is read by the agent this thread makes right after.
        unsafe {
            std::env::set_var(ROLLE, rolle);
            std::env::set_var(LAUF, lauf);
            std::env::set_var(DIENST, sid_text(dienst.as_ptr().cast()).expect("SID"));
        }
        let exe = std::env::current_exe().expect("own program");
        // the agent inherits the working folder; it must be one the app container may pass (the starter gives it the project folder)
        std::env::set_current_dir(exe.parent().expect("folder of the program"))
            .expect("working folder");
        let mut argv = vec![exe.to_string_lossy().into_owned()];
        argv.extend(helfer_argumente());
        let im_token = (art == LaufArt::Neu).then_some(lauf_name.as_str());
        let a = Angehalten::erzeugen(&argv, Some((name, &dienst, true, im_token))).expect("agent");
        token_freigeben(&a, &dienst).expect("entry TOKEN_QUERY");
        let teile = (art != LaufArt::Alt).then_some((container.as_slice(), lauf_sid.as_slice()));
        if vorgabe {
            vorgabe_freigeben(&a, &dienst, teile).expect("default access list");
        }
        if eng {
            token_verengen(&a, name, teile.map(|t| t.1)).expect("narrowed token");
        }
        assert!(a.fortsetzen(&Schalter::default()), "resume");
        a
    }

    /// Waits up to `ms` for the end of `a`; ends it after that. Prints and returns its exit code.
    fn ende(a: &Angehalten, ms: u32) -> u32 {
        // SAFETY: the process handle of the agent, open until drop.
        if unsafe { WaitForSingleObject(a.prozess, ms) } != 0 {
            a.beenden(1, &Schalter::default());
        }
        let mut code: u32 = 0;
        // SAFETY: the process handle of the agent; `code` lives for the call.
        unsafe { GetExitCodeProcess(a.prozess, &raw mut code) };
        eprintln!("vm: GEMESSEN agent pid={} exit=0x{code:x}", a.pid);
        code
    }

    /// Waits up to 10 s for the start line of `rolle` in the run `lauf`. Without it the case ends at once: the exit code of the agent
    /// is the measured line.
    fn startzeile(a: &Angehalten, lauf: &str, rolle: &str) {
        let zeile = format!("start rolle={rolle} ");
        let bis = Instant::now() + Duration::from_secs(10);
        while Instant::now() < bis {
            if lesen(lauf).iter().any(|z| z.starts_with(&zeile)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let code = ende(a, 1);
        panic!("vm: GEMESSEN keine Startzeile rolle={rolle} lauf={lauf} exit=0x{code:x}");
    }

    /// The lines of the run `lauf`.
    fn lesen(lauf: &str) -> Vec<String> {
        let aus = std::env::var(AUS).expect("WB_VM_AUS (setup script)");
        std::fs::read_to_string(Path::new(&aus).join(format!("{lauf}.txt")))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    fn aufraeumen(lauf: &str) {
        if let Ok(aus) = std::env::var(AUS) {
            let _ = std::fs::remove_file(Path::new(&aus).join(format!("{lauf}.txt")));
        }
    }

    /// The name of the app container of the VM tests (one profile for all of them).
    fn profil() -> String {
        let name = format!(
            "wb.{:032x}",
            0x766d_u128 << 64 | u128::from(std::process::id())
        );
        let breit_name = breit(&name);
        let mut sid: *mut c_void = std::ptr::null_mut();
        // SAFETY: the texts end with NUL; no capabilities; the SID is freed right after.
        let hr = unsafe {
            CreateAppContainerProfileVm(
                breit_name.as_ptr(),
                breit_name.as_ptr(),
                breit_name.as_ptr(),
                std::ptr::null(),
                0,
                &raw mut sid,
            )
        };
        if !sid.is_null() {
            // SAFETY: the SID from `CreateAppContainerProfile`, freed once.
            unsafe { FreeSid(sid) };
        }
        assert!(
            hr == 0 || hr == -2_147_024_713,
            "AppContainer profile: {hr:#x}"
        );
        name
    }

    #[link(name = "userenv")]
    unsafe extern "system" {
        #[link_name = "CreateAppContainerProfile"]
        fn CreateAppContainerProfileVm(
            name: *const u16,
            anzeige: *const u16,
            beschreibung: *const u16,
            faehigkeiten: *const c_void,
            anzahl: u32,
            sid: *mut *mut c_void,
        ) -> i32;
    }

    unsafe extern "system" fn faden_schlafen(_wert: *mut c_void) -> u32 {
        std::thread::sleep(Duration::from_secs(2));
        0
    }

    /// The access lists of objects that the agent makes without a descriptor of its own (point 8, condition 3).
    fn objekte() {
        let mut griffe: Vec<(&str, *mut c_void)> = Vec::new();
        // SAFETY: each call makes a new object with a null descriptor; every handle is closed below.
        unsafe {
            griffe.push((
                "faden",
                CreateThread(
                    std::ptr::null(),
                    0,
                    faden_schlafen,
                    std::ptr::null_mut(),
                    0,
                    std::ptr::null_mut(),
                ),
            ));
            griffe.push((
                "section",
                CreateFileMappingW(
                    std::ptr::without_provenance_mut(usize::MAX),
                    std::ptr::null(),
                    0x04,
                    0,
                    4096,
                    std::ptr::null(),
                ),
            ));
            griffe.push((
                "event",
                CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()),
            ));
            griffe.push(("mutex", CreateMutexW(std::ptr::null(), 0, std::ptr::null())));
            let name = breit(&format!(r"\\.\pipe\LOCAL\wbvm-{}", std::process::id()));
            griffe.push((
                "pipe_local",
                CreateNamedPipeW(name.as_ptr(), 0x3, 0, 1, 512, 512, 0, std::ptr::null()),
            ));
        }
        for (art, g) in griffe {
            if g.is_null() || g.addr() == usize::MAX {
                // SAFETY: no argument.
                schreiben(&format!("objekt art={art} fehler={}", unsafe {
                    GetLastError()
                }));
                continue;
            }
            schreiben(&format!(
                "objekt art={art} liste={}",
                liste(g, SE_KERNEL_OBJECT)
            ));
            // SAFETY: a handle of the calls above, closed once.
            unsafe { CloseHandle(g) };
        }
        if let Ok(o) = std::env::var(OHNE_VERERBUNG) {
            let pfad = Path::new(&o).join(format!("datei-{}.txt", std::process::id()));
            match File::create(&pfad) {
                Ok(f) => schreiben(&format!(
                    "objekt art=datei_ohne_vererbung liste={}",
                    liste(f.as_raw_handle().cast(), SE_FILE_OBJECT)
                )),
                Err(e) => schreiben(&format!("objekt art=datei_ohne_vererbung fehler={e}")),
            }
        }
    }

    /// Removes every entry of the platform service from the default access list of the own token (counter check of point 8).
    fn vorgabe_entfernen() -> String {
        let Some(sid) = std::env::var(DIENST).ok().and_then(|t| sid_aus_text(&t)) else {
            return "keine_dienst_sid".to_owned();
        };
        let mut token: *mut c_void = std::ptr::null_mut();
        // SAFETY: the pseudo handle of the own process; `token` receives a new handle, closed below.
        if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_VORGABE_RECHTE, &raw mut token) }
            == 0
        {
            return format!("oeffnen fehler={}", io::Error::last_os_error());
        }
        let aus = (|| -> io::Result<String> {
            let (_puffer, dacl) = vorgabe_lesen(token)?;
            let freigabe = Freigabe {
                rechte: 0,
                art: REVOKE_ACCESS,
                erbe: 0,
                mehrfach: std::ptr::null_mut(),
                mehrfach_art: 0,
                form: 0,
                typ: 0,
                name: sid.as_ptr().cast_mut().cast(),
            };
            let mut neu: *mut c_void = std::ptr::null_mut();
            // SAFETY: one entry whose SID lives in `sid`; `dacl` lives with `_puffer`; `neu` is freed below.
            let rc = unsafe { SetEntriesInAclW(1, &raw const freigabe, dacl, &raw mut neu) };
            if rc != 0 {
                return Ok(format!("setentries rc={rc}"));
            }
            let neu_vorgabe = neu;
            // SAFETY: one pointer to the new list, which lives until `LocalFree`; the token has `TOKEN_ADJUST_DEFAULT`.
            let ok = unsafe {
                SetTokenInformation(
                    token,
                    TOKEN_VORGABE_KLASSE,
                    (&raw const neu_vorgabe).cast(),
                    u32::try_from(size_of::<*mut c_void>()).unwrap_or(0),
                )
            };
            // SAFETY: from `SetEntriesInAclW`, freed once.
            unsafe { LocalFree(neu) };
            let (_z, gelesen) = vorgabe_lesen(token)?;
            Ok(format!(
                "gesetzt={ok} vorgabe_danach={}",
                eintraege_text(liste_eintraege(gelesen).as_deref())
            ))
        })();
        // SAFETY: the handle of the call above, closed once.
        unsafe { CloseHandle(token) };
        aus.unwrap_or_else(|e| format!("fehler={e}"))
    }

    /// A SID in text form as bytes.
    fn sid_aus_text(text: &str) -> Option<Vec<u8>> {
        let breit_text = breit(text);
        let mut roh: *mut c_void = std::ptr::null_mut();
        // SAFETY: `breit_text` ends with NUL; `roh` is freed with `LocalFree` below.
        if unsafe { ConvertStringSidToSidW(breit_text.as_ptr(), &raw mut roh) } == 0
            || roh.is_null()
        {
            return None;
        }
        let sid = sid_kopie(roh);
        // SAFETY: from `ConvertStringSidToSidW`, freed once.
        unsafe { LocalFree(roh) };
        sid
    }

    /// The program in a role (the agent or a child): its measured lines go to the file of the run. Without [`ROLLE`] nothing happens.
    #[test]
    #[ignore = "VM test: the helper process of the other VM tests"]
    fn vm_helfer() {
        let Ok(rolle) = std::env::var(ROLLE) else {
            return;
        };
        let selbst = format!("pid={}", std::process::id());
        schreiben(&format!("start rolle={rolle} {selbst}"));
        // SAFETY: the pseudo handle of the own process.
        let prozess = liste(unsafe { GetCurrentProcess() }, SE_KERNEL_OBJECT);
        match rolle.as_str() {
            "pid_schreiben" => {
                if let Ok(d) = std::env::var(PID_DATEI) {
                    let _ = std::fs::write(d, std::process::id().to_string());
                }
                schreiben(&format!("pid_schreiben {selbst}"));
                std::thread::sleep(Duration::from_secs(30));
            }
            "oeffnen_pid" => {
                let pid = std::env::var(PID_DATEI)
                    .ok()
                    .and_then(|d| std::fs::read_to_string(d).ok())
                    .and_then(|t| t.trim().parse::<u32>().ok())
                    .unwrap_or(0);
                for (maske, text) in MASKEN {
                    // SAFETY: plain values; the handle is closed right after.
                    let h = unsafe { OpenProcess(maske, 0, pid) };
                    if h.is_null() {
                        // SAFETY: no argument.
                        schreiben(&format!(
                            "oeffnen pid={pid} maske={text} fehler={}",
                            unsafe { GetLastError() }
                        ));
                    } else {
                        schreiben(&format!("oeffnen pid={pid} maske={text} offen"));
                        // SAFETY: the handle of the call above, closed once.
                        unsafe { CloseHandle(h) };
                    }
                }
            }
            "token" => {
                schreiben(&format!("token liste={}", token_liste()));
                for (maske, text) in [
                    (WRITE_DAC, "WRITE_DAC"),
                    (WRITE_OWNER, "WRITE_OWNER"),
                    (0x80, "TOKEN_ADJUST_DEFAULT"),
                ] {
                    let mut t: *mut c_void = std::ptr::null_mut();
                    // SAFETY: the pseudo handle of the own process; `t` is closed right after.
                    if unsafe { OpenProcessToken(GetCurrentProcess(), maske, &raw mut t) } == 0 {
                        // SAFETY: no argument.
                        schreiben(&format!("token maske={text} fehler={}", unsafe {
                            GetLastError()
                        }));
                    } else {
                        schreiben(&format!("token maske={text} offen"));
                        // SAFETY: the handle of the call above, closed once.
                        unsafe { CloseHandle(t) };
                    }
                }
                schreiben(&format!("token vorgabe_entfernen {}", vorgabe_entfernen()));
            }
            "p8" => {
                schreiben(&format!(
                    "agent {selbst} prozess={prozess} token={}",
                    token_liste()
                ));
                schreiben(&format!("start {}", kind("p8_kind")));
                schreiben(&format!(
                    "start {}",
                    kind_mit_beschreibung("p8_kind_sd", "D:P(A;;GA;;;CO)(A;;GA;;;SY)")
                ));
                objekte();
                schreiben(&format!("vorgabe_entfernen {}", vorgabe_entfernen()));
                schreiben(&format!("start {}", kind("p8_kind_danach")));
            }
            "p8_kind" => {
                schreiben(&format!(
                    "p8_kind {selbst} prozess={prozess} token={}",
                    token_liste()
                ));
                schreiben(&format!("start {}", kind("p8_enkel")));
            }
            "mutex" => {
                let name = std::env::var(MUTEX).unwrap_or_default();
                let breit_name = breit(&name);
                // SAFETY: `breit_name` ends with NUL and lives for the call; the handle is closed right after.
                let h = unsafe { OpenMutexW(MUTEX_OEFFNEN, 0, breit_name.as_ptr()) };
                if h.is_null() {
                    // SAFETY: no argument.
                    let fehler = unsafe { GetLastError() };
                    schreiben(&format!("mutex oeffnen name={name} fehler={fehler}"));
                } else {
                    schreiben(&format!("mutex oeffnen name={name} offen"));
                    // SAFETY: the handle of the call above, closed once.
                    unsafe { CloseHandle(h) };
                }
                let (h, fehler) = mutex_anlegen(&breit_name);
                if h.is_null() {
                    schreiben(&format!("mutex anlegen fehler={fehler}"));
                } else {
                    schreiben(&format!("mutex anlegen ok schon_da={}", fehler == SCHON_DA));
                    schreiben(&format!("mutex objekt {}", objekt_sicherheit(h)));
                    // the object of the agent stays while the person creates the name (the test ends the agent)
                    std::thread::sleep(Duration::from_secs(30));
                    // SAFETY: the handle of the call above, closed once.
                    unsafe { CloseHandle(h) };
                }
            }
            "f1_eltern" => f1_eltern(&selbst),
            "f1_kind" => f1_kind(&selbst),
            "f1_oeffnen" => f1_oeffnen(),
            andere => schreiben(&format!(
                "{andere} {selbst} prozess={prozess} token={}",
                token_liste()
            )),
        }
    }

    /// F1 and point 9: the name of the pipe under `LOCAL\` that the agent of run 1 makes and its child opens.
    const PIPE: &str = "WB_VM_PIPE";
    /// `THREAD_ALL_ACCESS`, `THREAD_SET_CONTEXT` and `THREAD_QUERY_LIMITED_INFORMATION`: the masks run 2 tries on a thread of run 1.
    const FADEN_MASKEN: [(u32, &str); 3] = [
        (0x001F_FFFF, "THREAD_ALL_ACCESS"),
        (0x0000_0010, "THREAD_SET_CONTEXT"),
        (0x0000_0800, "THREAD_QUERY_LIMITED_INFORMATION"),
    ];
    /// The masks run 2 tries on a child of run 1; `PROCESS_CREATE_PROCESS` is the right a forged parent needs (finding H-5).
    const KIND_MASKEN: [(u32, &str); 4] = [
        (0x001F_FFFF, "PROCESS_ALL_ACCESS"),
        (0x0000_1000, "PROCESS_QUERY_LIMITED_INFORMATION"),
        (0x0000_0010, "PROCESS_VM_READ"),
        (0x0000_0080, "PROCESS_CREATE_PROCESS"),
    ];
    /// The rights with which the agent of run 1 manages its own child by its pid (wait and end): `SYNCHRONIZE | PROCESS_TERMINATE |
    /// PROCESS_QUERY_LIMITED_INFORMATION`.
    const VERWALTEN: u32 = 0x0010_0000 | 0x0001 | 0x1000;

    /// One line `<was> maske=<name> offen|fehler=<n>` for a handle that may be null; the handle is closed.
    fn versuch(was: &str, maske: &str, h: *mut c_void) {
        if h.is_null() || h.addr() == usize::MAX {
            // SAFETY: no argument.
            schreiben(&format!("{was} maske={maske} fehler={}", unsafe {
                GetLastError()
            }));
        } else {
            schreiben(&format!("{was} maske={maske} offen"));
            // SAFETY: a handle of the caller, closed once.
            unsafe { CloseHandle(h) };
        }
    }

    unsafe extern "system" fn faden_lang(_wert: *mut c_void) -> u32 {
        std::thread::sleep(Duration::from_secs(40));
        0
    }

    /// The agent of run 1 (F1 and point 9): a thread and a child of its own, a pipe under `LOCAL\` without a descriptor that the
    /// child opens; it manages the child by its pid and writes its pid, the thread and the child into the file of [`PID_DATEI`].
    fn f1_eltern(selbst: &str) {
        let pipe = format!(r"\\.\pipe\LOCAL\wbvm-f1-{}", std::process::id());
        let breit_pipe = breit(&pipe);
        // SAFETY: a name with NUL and a null descriptor (the default access list of the token); closed at the end of the process.
        let server = unsafe {
            CreateNamedPipeW(
                breit_pipe.as_ptr(),
                0x3,
                0,
                1,
                512,
                512,
                0,
                std::ptr::null(),
            )
        };
        schreiben(&format!(
            "f1_eltern {selbst} pipe_anlegen={}",
            if server.is_null() || server.addr() == usize::MAX {
                // SAFETY: no argument.
                format!("fehler={}", unsafe { GetLastError() })
            } else {
                "ok".to_owned()
            }
        ));
        let mut faden_id: u32 = 0;
        // SAFETY: a new thread of this process with a null descriptor; its handle is closed at the end of the process.
        let faden = unsafe {
            CreateThread(
                std::ptr::null(),
                0,
                faden_lang,
                std::ptr::null_mut(),
                0,
                &raw mut faden_id,
            )
        };
        let exe = std::env::current_exe().expect("own program");
        let kind = std::process::Command::new(exe)
            .args(helfer_argumente())
            .env(ROLLE, "f1_kind")
            .env(PIPE, &pipe)
            .spawn();
        let kind_pid = kind.as_ref().map_or(0, std::process::Child::id);
        schreiben(&format!(
            "f1_eltern faden={faden_id} faden_ok={} kind={kind_pid}",
            !faden.is_null()
        ));
        // point 9, 2: the same run manages its child by the pid (wait and end)
        // SAFETY: plain values; the handle is closed in `versuch`.
        versuch("f1_eltern verwalten", "VERWALTEN", unsafe {
            OpenProcess(VERWALTEN, 0, kind_pid)
        });
        if let Ok(d) = std::env::var(PID_DATEI) {
            let _ = std::fs::write(d, format!("{} {faden_id} {kind_pid}", std::process::id()));
        }
        std::thread::sleep(Duration::from_secs(40));
    }

    /// The child of run 1: opens the pipe of its parent (point 9, 3) and stays.
    fn f1_kind(selbst: &str) {
        let pipe = std::env::var(PIPE).unwrap_or_default();
        let breit_pipe = breit(&pipe);
        let bis = Instant::now() + Duration::from_secs(10);
        let ergebnis = loop {
            // SAFETY: a name with NUL; `GENERIC_READ | GENERIC_WRITE`, `OPEN_EXISTING`; the handle is closed in `versuch`.
            let h = unsafe {
                CreateFileW(
                    breit_pipe.as_ptr(),
                    0xC000_0000,
                    0,
                    std::ptr::null(),
                    3,
                    0,
                    std::ptr::null_mut(),
                )
            };
            if (!h.is_null() && h.addr() != usize::MAX) || Instant::now() >= bis {
                break h;
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        schreiben(&format!("f1_kind {selbst}"));
        versuch("f1_kind pipe", "GENERIC_READ_WRITE", ergebnis);
        std::thread::sleep(Duration::from_secs(40));
    }

    /// The agent of run 2: tries the thread and the child of run 1 with each mask (F1 b); a handle with `PROCESS_CREATE_PROCESS`
    /// would make a child with that parent (finding H-5), so its line is the measurement of H-5 as well.
    fn f1_oeffnen() {
        let ids: Vec<u32> = std::env::var(PID_DATEI)
            .ok()
            .and_then(|d| std::fs::read_to_string(d).ok())
            .map(|t| {
                t.split_whitespace()
                    .filter_map(|w| w.parse().ok())
                    .collect()
            })
            .unwrap_or_default();
        let (faden, kind) = (
            ids.get(1).copied().unwrap_or(0),
            ids.get(2).copied().unwrap_or(0),
        );
        schreiben(&format!("f1_oeffnen faden={faden} kind={kind}"));
        for (maske, text) in FADEN_MASKEN {
            // SAFETY: plain values; the handle is closed in `versuch`.
            versuch("f1_oeffnen faden", text, unsafe {
                OpenThread(maske, 0, faden)
            });
        }
        for (maske, text) in KIND_MASKEN {
            // SAFETY: plain values; the handle is closed in `versuch`.
            versuch("f1_oeffnen kind", text, unsafe {
                OpenProcess(maske, 0, kind)
            });
        }
    }

    /// The entries of a line `... prozess=<liste> token=<liste>` for one role.
    fn zeile_von<'a>(zeilen: &'a [String], rolle: &str) -> &'a str {
        zeilen
            .iter()
            .find(|z| z.starts_with(&format!("{rolle} ")))
            .map_or("", String::as_str)
    }

    /// The part `prozess=...` of a line, up to ` token=`.
    fn teil<'a>(zeile: &'a str, name: &str) -> &'a str {
        let rest = zeile.split_once(&format!("{name}=")).map_or("", |t| t.1);
        rest.split_once(' ').map_or(rest, |t| t.0)
    }

    /// Point 9 (decision of the orchestrator, 01.12.2026): the agent in the enclosure (with the grant of window station and desktop and
    /// the narrowed token) tries `OpenMutexW` and `CreateMutexW` on `Local\winsys-fensterfreigabe-<session of the person>`, while the
    /// person holds that mutex. Expected: opening fails (`ERROR_FILE_NOT_FOUND` or `ERROR_ACCESS_DENIED`; the measured value is
    /// printed, 5 in the VM on 01.12.2026). The main check: the person closes its mutex and creates the name again while the object
    /// of the agent lives, and gets a new object (no `ERROR_ALREADY_EXISTS`), so the agent cannot take the mutex of the session.
    /// Owner, protection and list of both objects are printed as a measurement without an expectation: under the administrator
    /// account of the VM the owner was the group of administrators; a standard account is not measured. Control: the person opens
    /// its own mutex by the name.
    #[test]
    #[ignore = "VM test"]
    fn vm_mutex_der_fensterfreigabe_im_container() {
        let name = profil();
        let _fenster = Fensterfreigabe::setzen(&name);
        let mut sitzung: u32 = 0;
        // SAFETY: plain values; `sitzung` lives for the call.
        let ok = unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &raw mut sitzung) };
        assert!(ok != 0, "session of the person");
        let mname = format!(r"Local\winsys-fensterfreigabe-{sitzung}");
        let breit_m = breit(&mname);
        let (vorher, fehler_vorher) = mutex_anlegen(&breit_m);
        assert!(!vorher.is_null(), "the person creates {mname}");
        // SAFETY: `breit_m` ends with NUL and lives for the call; the handle is closed right after.
        let offen = unsafe { OpenMutexW(MUTEX_OEFFNEN, 0, breit_m.as_ptr()) };
        let kontrolle = !offen.is_null();
        if kontrolle {
            // SAFETY: the handle of the call above, closed once.
            unsafe { CloseHandle(offen) };
        }
        eprintln!(
            "vm_mutex: GEMESSEN person name={mname} anlegen_fehler={fehler_vorher} kontrolle_oeffnen={kontrolle}"
        );
        let lauf = "mutex";
        aufraeumen(lauf);
        // SAFETY: test code with one thread: read by the agent made below.
        unsafe { std::env::set_var(MUTEX, &mname) };
        let a = agent("mutex", lauf, &name, true, true);
        startzeile(&a, lauf, "mutex");
        let bis = Instant::now() + Duration::from_secs(10);
        while !lesen(lauf).iter().any(|z| z.starts_with("mutex anlegen")) && Instant::now() < bis {
            std::thread::sleep(Duration::from_millis(50));
        }
        // SAFETY: the handle of the person from above, closed once; the object of the agent still lives.
        unsafe { CloseHandle(vorher) };
        let (neu, fehler_neu) = mutex_anlegen(&breit_m);
        let mut besitzer: *mut c_void = std::ptr::null_mut();
        let mut beschreibung: *mut c_void = std::ptr::null_mut();
        let rc = if neu.is_null() {
            1
        } else {
            // SAFETY: `neu` is a valid mutex handle of the person; `besitzer` points into `beschreibung`, freed below.
            unsafe {
                GetSecurityInfo(
                    neu,
                    SE_KERNEL_OBJECT,
                    OWNER_SECURITY_INFORMATION,
                    &raw mut besitzer,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    &raw mut beschreibung,
                )
            }
        };
        let besitzer_text = if rc == 0 {
            sid_text(besitzer).unwrap_or_default()
        } else {
            format!("fehler={rc}")
        };
        let objekt_person = if neu.is_null() {
            String::new()
        } else {
            objekt_sicherheit(neu)
        };
        let person = sid_text(eigene_sid().expect("own SID").as_ptr().cast()).expect("SID");
        // SAFETY: from `LocalAlloc` of the call (null allowed) and the handle of the person, each released once.
        unsafe {
            LocalFree(beschreibung);
            if !neu.is_null() {
                CloseHandle(neu);
            }
        }
        ende(&a, 1);
        let zeilen = lesen(lauf);
        eprintln!(
            "vm_mutex: GEMESSEN person_neu_fehler={fehler_neu} besitzer={besitzer_text} person={person} objekt_person=[{objekt_person}] :: {}",
            zeilen.join(" | ")
        );
        assert!(kontrolle, "control: the person opens its mutex");
        assert!(
            zeilen.iter().any(|z| z.starts_with("mutex oeffnen")
                && (z.ends_with(" fehler=2") || z.ends_with(" fehler=5"))),
            "the agent does not open the mutex of the session: {zeilen:?}"
        );
        assert!(
            zeilen
                .iter()
                .any(|z| z == "mutex anlegen ok schon_da=false"),
            "the agent creates its own object: {zeilen:?}"
        );
        assert!(
            !neu.is_null() && fehler_neu != SCHON_DA,
            "the person gets a new object"
        );
    }

    /// W1 and H12 (Nachtrag 01.12.2026): the agent of a second run of the same project opens the agent of the first with none of the
    /// eight masks (error 5 each); the person can. Counter check `sddl_mit_container`: with `GA` for the app container the second
    /// agent opens the first.
    #[test]
    #[ignore = "VM test"]
    fn vm_w1_lauf2_oeffnet_lauf1_nicht() {
        let name = profil();
        let _fenster = Fensterfreigabe::setzen(&name);
        let aus = std::env::var(AUS).expect("WB_VM_AUS (setup script)");
        let pid_datei = Path::new(&aus).join("w1-pid.txt");
        for gegenprobe in [false, true] {
            let _ = std::fs::remove_file(&pid_datei);
            let lauf = if gegenprobe { "w1-gp" } else { "w1" };
            aufraeumen(lauf);
            SDDL_MIT_CONTAINER.with(|c| c.set(gegenprobe));
            // SAFETY: test code with one thread: read by the agents made below.
            unsafe { std::env::set_var(PID_DATEI, &pid_datei) };
            let erster = agent("pid_schreiben", lauf, &name, true, false);
            startzeile(&erster, lauf, "pid_schreiben");
            let bis = Instant::now() + Duration::from_secs(10);
            while !pid_datei.exists() && Instant::now() < bis {
                std::thread::sleep(Duration::from_millis(50));
            }
            let zweiter = agent("oeffnen_pid", lauf, &name, true, false);
            startzeile(&zweiter, lauf, "oeffnen_pid");
            ende(&zweiter, 30_000);
            // the person (this test) opens the first agent: the control
            // SAFETY: plain values; closed right after.
            let h = unsafe { OpenProcess(0x001F_FFFF, 0, erster.pid) };
            let person = !h.is_null();
            if person {
                // SAFETY: the handle of the call above, closed once.
                unsafe { CloseHandle(h) };
            }
            ende(&erster, 1);
            SDDL_MIT_CONTAINER.with(|c| c.set(false));
            let zeilen = lesen(lauf);
            eprintln!(
                "vm_w1: GEMESSEN gegenprobe={gegenprobe} person_offen={person} :: {}",
                zeilen.join(" | ")
            );
            let oeffnen: Vec<&String> = zeilen
                .iter()
                .filter(|z| z.starts_with("oeffnen "))
                .collect();
            assert_eq!(oeffnen.len(), 8, "eight masks tried: {zeilen:?}");
            assert!(person, "control: the person opens the agent");
            if gegenprobe {
                assert!(
                    oeffnen.iter().any(|z| z.ends_with(" offen")),
                    "counter check: GA for the container opens: {zeilen:?}"
                );
            } else {
                assert!(
                    oeffnen.iter().all(|z| z.ends_with(" fehler=5")),
                    "every mask refused with 5: {zeilen:?}"
                );
            }
        }
    }

    /// One run of F1 and point 9: the agent of run 1 (`f1_eltern`, kind `art`), and with `zweiter` the agent of run 2 (`f1_oeffnen`,
    /// same app container, another run) on its thread and child. Returns the lines.
    fn f1_lauf(name: &str, lauf: &str, art: LaufArt, zweiter: bool) -> Vec<String> {
        let aus = std::env::var(AUS).expect("WB_VM_AUS (setup script)");
        let pid_datei = Path::new(&aus).join(format!("{lauf}-ids.txt"));
        let _ = std::fs::remove_file(&pid_datei);
        aufraeumen(lauf);
        // SAFETY: test code with one thread: read by the agents made below.
        unsafe { std::env::set_var(PID_DATEI, &pid_datei) };
        let erster = agent_mit("f1_eltern", lauf, name, true, true, art);
        startzeile(&erster, lauf, "f1_eltern");
        let bis = Instant::now() + Duration::from_secs(15);
        while !(pid_datei.exists() && lesen(lauf).iter().any(|z| z.starts_with("f1_kind pipe")))
            && Instant::now() < bis
        {
            std::thread::sleep(Duration::from_millis(50));
        }
        if zweiter {
            let z = agent_mit("f1_oeffnen", lauf, name, true, true, art);
            startzeile(&z, lauf, "f1_oeffnen");
            ende(&z, 30_000);
        }
        // the job of the test ends the child with the agent: the agent ends here, its child at the end of the test program
        ende(&erster, 1);
        let zeilen = lesen(lauf);
        eprintln!(
            "vm_f1: GEMESSEN lauf={lauf} art={art:?} :: {}",
            zeilen.join(" | ")
        );
        zeilen
    }

    /// Finding F1 (b) of the review and the way "Capability je Lauf" (point 9, decision of the orchestrator, 01.12.2026). Run 2 of the
    /// same project opens neither the thread nor the child of run 1 (error 5 for every mask, also `PROCESS_CREATE_PROCESS`, so no
    /// child with a forged parent of run 1, finding H-5); run 1 manages its child by its pid, and the child opens the pipe of its
    /// parent under `LOCAL\`. Counter check `Alt` (the default list as before, `GA` for the app container): run 2 opens both,
    /// as the review derived. Counter check `OhneImToken` (the token without the capability of its run): run 1 cannot manage its
    /// child (error 5).
    #[test]
    #[ignore = "VM test"]
    fn vm_f1_lauf2_oeffnet_faden_und_kind_von_lauf1() {
        let name = profil();
        let _fenster = Fensterfreigabe::setzen(&name);
        let fremd = |z: &[String]| -> Vec<String> {
            z.iter()
                .filter(|l| {
                    l.starts_with("f1_oeffnen faden maske=")
                        || l.starts_with("f1_oeffnen kind maske=")
                })
                .cloned()
                .collect()
        };
        let neu = f1_lauf(&name, "f1-neu", LaufArt::Neu, true);
        let alt = f1_lauf(&name, "f1-alt", LaufArt::Alt, true);
        let ohne = f1_lauf(&name, "f1-ohne", LaufArt::OhneImToken, false);
        let n = fremd(&neu);
        assert_eq!(n.len(), 7, "seven masks tried: {neu:?}");
        assert!(
            n.iter().all(|l| l.ends_with(" fehler=5")),
            "run 2 refused (5): {neu:?}"
        );
        assert!(
            neu.iter()
                .any(|l| l == "f1_eltern verwalten maske=VERWALTEN offen"),
            "run 1 manages its child: {neu:?}"
        );
        assert!(
            neu.iter()
                .any(|l| l == "f1_kind pipe maske=GENERIC_READ_WRITE offen"),
            "the child opens the pipe of its parent: {neu:?}"
        );
        let a = fremd(&alt);
        assert!(
            a.iter().any(
                |l| l.starts_with("f1_oeffnen faden maske=THREAD_ALL_ACCESS")
                    && l.ends_with(" offen")
            ) && a.iter().any(
                |l| l.starts_with("f1_oeffnen kind maske=PROCESS_ALL_ACCESS")
                    && l.ends_with(" offen")
            ),
            "counter check Alt: GA for the app container opens thread and child: {alt:?}"
        );
        assert!(
            ohne.iter()
                .any(|l| l == "f1_eltern verwalten maske=VERWALTEN fehler=5"),
            "counter check OhneImToken: the child is not manageable: {ohne:?}"
        );
    }

    /// Finding H2 (measurement): the rights of the agent on its own token, without and with the narrowed entry of the app container
    /// (`token_eng`), and whether it can remove the entry of point 8 from its default access list.
    #[test]
    #[ignore = "VM test"]
    fn vm_h2_token_des_agenten() {
        let name = profil();
        let _fenster = Fensterfreigabe::setzen(&name);
        for eng in [false, true] {
            let lauf = if eng { "h2-eng" } else { "h2" };
            aufraeumen(lauf);
            let a = agent("token", lauf, &name, true, eng);
            startzeile(&a, lauf, "token");
            ende(&a, 30_000);
            let zeilen = lesen(lauf);
            eprintln!("vm_h2: GEMESSEN token_eng={eng} :: {}", zeilen.join(" | "));
            assert!(
                zeilen.iter().any(|z| z.starts_with("token liste=")),
                "the agent measured: {zeilen:?}"
            );
        }
    }

    /// Point 8 (decision of the orchestrator, 01.12.2026): the lists of agent, child and grandchild; a child with its own descriptor;
    /// a child after the agent removed the entry; the objects without a descriptor; the token lists of child and grandchild (does the
    /// service SID have an entry there, and which?). Counter check `ohne_vorgabe_dacl`: without the default list a child has no entry.
    #[test]
    #[ignore = "VM test"]
    fn vm_p8_vorgabe_fuer_kind_und_enkel() {
        let name = profil();
        let _fenster = Fensterfreigabe::setzen(&name);
        let dienst = sid_text(dienst_sid().as_ptr().cast()).expect("SID");
        let eintrag = format!("(0;1000;{dienst})");
        for vorgabe in [true, false] {
            let lauf = if vorgabe { "p8" } else { "p8-gp" };
            aufraeumen(lauf);
            let a = agent("p8", lauf, &name, vorgabe, false);
            startzeile(&a, lauf, "p8");
            ende(&a, 60_000);
            let zeilen = lesen(lauf);
            for z in &zeilen {
                eprintln!("vm_p8: GEMESSEN vorgabe={vorgabe} {z}");
            }
            let kind = teil(zeile_von(&zeilen, "p8_kind"), "prozess");
            let enkel = teil(zeile_von(&zeilen, "p8_enkel"), "prozess");
            let sd = teil(zeile_von(&zeilen, "p8_kind_sd"), "prozess");
            let danach = teil(zeile_von(&zeilen, "p8_kind_danach"), "prozess");
            eprintln!(
                "vm_p8: GEMESSEN vorgabe={vorgabe} dienst={dienst} token_kind={} token_enkel={}",
                teil(zeile_von(&zeilen, "p8_kind"), "token"),
                teil(zeile_von(&zeilen, "p8_enkel"), "token")
            );
            assert!(
                !kind.is_empty() && !enkel.is_empty(),
                "child and grandchild measured: {zeilen:?}"
            );
            assert!(
                !sd.contains(&dienst),
                "a child with its own descriptor has no entry for the service: {sd}"
            );
            if vorgabe {
                assert_eq!(
                    kind.matches(&dienst).count(),
                    1,
                    "child: one entry for the service: {kind}"
                );
                assert!(kind.contains(&eintrag), "child: exactly 0x1000: {kind}");
                assert!(
                    enkel.contains(&eintrag),
                    "grandchild: exactly 0x1000: {enkel}"
                );
                assert!(
                    !danach.contains(&dienst),
                    "after the agent removed the entry: {danach}"
                );
            } else {
                assert!(
                    !kind.contains(&dienst),
                    "counter check ohne_vorgabe_dacl: no entry: {kind}"
                );
            }
        }
    }

    /// The canary of the test build (`KANARIE_ROH` with `0xA5`), as the dumps hold it.
    fn kanarie() -> Vec<u8> {
        KANARIE_ROH.iter().map(|b| b ^ 0xA5).collect()
    }

    /// Every file below `ordner` (recursively) with the count of the canary in it; unreadable files are named.
    fn suchen(ordner: &Path, k: &[u8], aus: &mut Vec<String>) {
        let Ok(eintraege) = std::fs::read_dir(ordner) else {
            return;
        };
        for e in eintraege.flatten() {
            let p = e.path();
            if p.is_dir() {
                suchen(&p, k, aus);
            } else {
                match std::fs::read(&p) {
                    Ok(d) => {
                        let n = d.windows(k.len()).filter(|w| *w == k).count();
                        aus.push(format!("{} groesse={} kanarie={n}", p.display(), d.len()));
                    }
                    Err(e) => aus.push(format!("{} lesefehler={e}", p.display())),
                }
            }
        }
    }

    /// The places where Windows Error Reporting may leave a dump or a report of the own user and of the machine.
    fn orte() -> Vec<PathBuf> {
        let lokal = PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default());
        vec![
            lokal.join("CrashDumps"),
            lokal.join(r"Microsoft\Windows\WER"),
            std::env::temp_dir(),
            PathBuf::from(r"C:\ProgramData\Microsoft\Windows\WER"),
            PathBuf::from(r"C:\g3vm\gesperrt"),
        ]
    }

    fn reg(args: &[&str]) -> bool {
        std::process::Command::new(r"C:\Windows\System32\reg.exe")
            .args(args)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }

    const WER: &str = r"HKLM\SOFTWARE\Microsoft\Windows\Windows Error Reporting";

    /// One crash of `wb-dienst.exe` (the test build next to this program) with `schalter`; the files with the canary afterwards.
    fn absturz(fall: &str, schalter: &str) -> (Option<i32>, Vec<String>) {
        for o in orte() {
            if let Ok(e) = std::fs::read_dir(&o) {
                for e in e.flatten() {
                    let _ = std::fs::remove_dir_all(e.path());
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
        let exe = std::env::current_exe().expect("own program");
        let dienst = [exe.parent(), exe.parent().and_then(Path::parent)]
            .into_iter()
            .flatten()
            .map(|o| o.join("wb-dienst.exe"))
            .find(|p| p.is_file())
            .expect("wb-dienst.exe next to the test program");
        let ausgabe = std::process::Command::new(&dienst)
            .arg(r"C:\g3vm\x.json")
            .env("WB_PRUEF_KERNABBILD", schalter)
            .output()
            .expect("wb-dienst.exe starts");
        std::thread::sleep(Duration::from_secs(30));
        let mut dateien = Vec::new();
        for o in orte() {
            suchen(&o, &kanarie(), &mut dateien);
        }
        eprintln!(
            "vm_e5: GEMESSEN fall={fall} schalter={schalter} exit={:?} stderr={} dateien={}",
            ausgabe.status.code(),
            String::from_utf8_lossy(&ausgabe.stderr).replace('\n', " / "),
            dateien.join(" | ")
        );
        (ausgabe.status.code(), dateien)
    }

    fn mit_kanarie(dateien: &[String]) -> usize {
        dateien
            .iter()
            .filter(|z| !z.ends_with(" kanarie=0") && z.contains(" kanarie="))
            .count()
    }

    /// Section 16 under Windows (decision of the orchestrator E5, measurement with a canary): the default without `LocalDumps`,
    /// without and with the exclusion; the global full dump (control: the canary must be found there); one key per program with
    /// `DumpCount` 0, with `DumpType` 0 and `CustomDumpFlags` 0, with a folder without the right to write. The start check of the
    /// key is off in each case (`ohne_schluessel_pruefung`). Needs an elevated account (keys under
    /// `HKLM`) and the setup script (firewall rules for the programs of Windows Error Reporting, consent 1, `C:\g3vm\gesperrt`).
    #[test]
    #[ignore = "VM test"]
    fn vm_e5_kanarie_in_abbild_und_bericht() {
        let ld = format!(r"{WER}\LocalDumps");
        let je = format!(r"{ld}\wb-dienst.exe");
        let _ = reg(&["delete", &ld, "/f"]);
        absturz(
            "1a-vorgabe-ohne-ausschluss",
            "kanarie,absturz,ohne_ausschluss,ohne_schluessel_pruefung",
        );
        absturz(
            "1b-vorgabe-mit-ausschluss",
            "kanarie,absturz,ohne_schluessel_pruefung",
        );
        let _ = reg(&[
            "delete",
            r"HKCU\Software\Microsoft\Windows\Windows Error Reporting\ExcludedApplications",
            "/v",
            "wb-dienst.exe",
            "/f",
        ]);
        assert!(
            reg(&[
                "add",
                &ld,
                "/v",
                "DumpType",
                "/t",
                "REG_DWORD",
                "/d",
                "2",
                "/f"
            ]),
            "LocalDumps (elevated account)"
        );
        let (_c, kontrolle) = absturz(
            "2k-global-volles-abbild",
            "kanarie,absturz,ohne_ausschluss,ohne_schluessel_pruefung",
        );
        assert!(
            mit_kanarie(&kontrolle) > 0,
            "control: the full dump holds the canary: {kontrolle:?}"
        );
        for (fall, werte) in [
            (
                "2a-jeprogramm-dumpcount-0",
                vec![("DumpCount", "REG_DWORD", "0")],
            ),
            (
                "2b-jeprogramm-dumptype-0",
                vec![
                    ("DumpType", "REG_DWORD", "0"),
                    ("CustomDumpFlags", "REG_DWORD", "0"),
                ],
            ),
            (
                "2c-jeprogramm-ordner-gesperrt",
                vec![("DumpFolder", "REG_EXPAND_SZ", r"C:\g3vm\gesperrt")],
            ),
        ] {
            let _ = reg(&["delete", &je, "/f"]);
            for (n, t, w) in werte {
                assert!(
                    reg(&["add", &je, "/v", n, "/t", t, "/d", w, "/f"]),
                    "key per program"
                );
            }
            absturz(
                fall,
                "kanarie,absturz,ohne_ausschluss,ohne_schluessel_pruefung",
            );
        }
        let _ = reg(&["delete", &ld, "/f"]);
    }

    /// One start of `wb-dienst.exe` (the test build next to this program) without the exemption from the check of the key; its exit
    /// code and stderr.
    fn start_pruefen(fall: &str) -> (Option<i32>, String) {
        let exe = std::env::current_exe().expect("own program");
        let dienst = [exe.parent(), exe.parent().and_then(Path::parent)]
            .into_iter()
            .flatten()
            .map(|o| o.join("wb-dienst.exe"))
            .find(|p| p.is_file())
            .expect("wb-dienst.exe next to the test program");
        let ausgabe = std::process::Command::new(&dienst)
            .arg(r"C:\g3vm\x.json")
            .env_remove("WB_PRUEF_KERNABBILD")
            .output()
            .expect("wb-dienst.exe starts");
        let fehler = String::from_utf8_lossy(&ausgabe.stderr).replace('\n', " / ");
        eprintln!(
            "vm_e5s: GEMESSEN fall={fall} exit={:?} stderr={fehler}",
            ausgabe.status.code()
        );
        (ausgabe.status.code(), fehler)
    }

    /// Section 16 under Windows (decision of the orchestrator, 01.12.2026): the start check of the key per program. The key missing,
    /// `DumpCount` 1 and `DumpCount` as `REG_SZ` each end with 5 and the reason; `DumpCount` 0 as `REG_DWORD` passes the check (the
    /// program then ends with 2, the start file is missing). Needs an elevated account (keys under `HKLM`); the setup script runs the
    /// last case once more under a standard account.
    #[test]
    #[ignore = "VM test"]
    fn vm_e5_startpruefung_des_schluessels() {
        let je = format!(r"{WER}\LocalDumps\wb-dienst.exe");
        let _ = reg(&["delete", &je, "/f"]);
        let mut befunde = Vec::new();
        let (c, f) = start_pruefen("fehlt");
        befunde.push((
            "fehlt",
            c == Some(5) && f.contains("kernabbild.localdumps_fehlt"),
        ));
        for (fall, t, w, grund) in [
            ("wert-1", "REG_DWORD", "1", "kernabbild.localdumps_wert"),
            ("typ-sz", "REG_SZ", "0", "kernabbild.localdumps_typ"),
            ("gut-0", "REG_DWORD", "0", ""),
        ] {
            let _ = reg(&["delete", &je, "/f"]);
            assert!(
                reg(&["add", &je, "/v", "DumpCount", "/t", t, "/d", w, "/f"]),
                "key per program (elevated account)"
            );
            let (c, f) = start_pruefen(fall);
            let gut = if grund.is_empty() {
                c == Some(2) && !f.contains("kernabbild.")
            } else {
                c == Some(5) && f.contains(grund)
            };
            befunde.push((fall, gut));
        }
        eprintln!("vm_e5s: GEMESSEN befunde={befunde:?}");
        assert!(befunde.iter().all(|(_, g)| *g), "{befunde:?}");
    }
}

/// The stand-in of the point for the tests of `stelle` (contract `stelle` section 16.11): a named pipe. The names of the pipes of the
/// point (`stelle-mensch`, `stelle-kern`) are fixed and exist once on the machine, so the tests that serve one take turns:
/// [`StelleOrdner`] holds the turn. The server is the own account, and so is the owner of the pipe the client expects; the check of the
/// owner is the one of the service, only the SID differs (the service account of the point belongs to the test in the VM).
#[cfg(test)]
pub(crate) mod stelle_standort {
    use std::sync::{Mutex, MutexGuard, PoisonError};

    use peerkanal::{Erlaubnis, Erwartet, Kennung, Server, ServerVorgabe, Sid};

    use crate::stelle::Ort;

    static REIHE: Mutex<()> = Mutex::new(());

    /// The turn at the pipes of the point.
    pub(crate) struct StelleOrdner {
        _zug: MutexGuard<'static, ()>,
    }

    impl StelleOrdner {
        pub(crate) fn neu(_name: &str) -> Self {
            Self {
                _zug: REIHE.lock().unwrap_or_else(PoisonError::into_inner),
            }
        }
    }

    /// The identity the client expects of the server: the SID of the owner of the pipe, here the own one.
    pub(crate) fn stelle_ich() -> Sid {
        peerkanal::eigene_sid().expect("own sid")
    }

    /// An identity that is not the own one.
    pub(crate) fn stelle_fremd() -> Sid {
        Sid::dienst("wb-fremd").expect("sid")
    }

    pub(crate) fn stelle_ort(_o: &StelleOrdner, kenn: Sid) -> Ort {
        Ort {
            ordner: None,
            erwartet: Erwartet::Windows { sid: kenn },
            nachweis: None,
        }
    }

    /// A server of the channel `kanal` that lets the own account through.
    pub(crate) fn stelle_server(_o: &StelleOrdner, kanal: &str) -> Server {
        let v = ServerVorgabe::neu(
            Kennung::neu(kanal).expect("name"),
            vec![Erlaubnis::Windows {
                sid: stelle_ich(),
                appcontainer_sid: None,
            }],
            4,
        );
        Server::anlegen(v).expect("server")
    }
}

/// Contract `stelle` section 16.11: under Windows the service reads no key, so no release is ever proved (`schluessel_fehlt`),
/// whatever the file holds; the account is checked before, as under Unix.
#[cfg(test)]
mod stelle_nachweis_tests {
    use crate::stelle::{KONTO_OHNE_PERSON, Nachweisort, Offen, SCHLUESSEL_FEHLT, nachweis_bilden};

    const PS: &str = "ps_0123456789abcdef0123456789abcdef";

    #[test]
    fn unter_windows_gibt_es_keinen_nachweis() {
        let pfad = std::env::temp_dir().join(format!("ds{}schluessel", std::process::id()));
        std::fs::write(&pfad, [9u8; 32]).expect("key");
        let ort = Nachweisort {
            schluessel: pfad.clone(),
            konten: [("sid-s-1-5-18".to_owned(), PS.to_owned())]
                .into_iter()
                .collect(),
            eigenes: false,
        };
        let offen = Offen {
            anfrage: "mf-1795179540000-1".to_owned(),
            sitzung: "s-1".to_owned(),
            werkzeug: "update".to_owned(),
            vorschau: None,
            frist_bis_ms: 9,
            digest: "d0".repeat(32),
            vorschau_sha256: None,
        };
        assert_eq!(
            nachweis_bilden(Some(&ort), "sid-s-1-5-18", &offen, "erteilen"),
            Err(SCHLUESSEL_FEHLT)
        );
        assert_eq!(
            nachweis_bilden(Some(&ort), "sid-s-1-5-19", &offen, "erteilen"),
            Err(KONTO_OHNE_PERSON)
        );
        // the upper form is another key: no person
        assert_eq!(
            nachweis_bilden(Some(&ort), "sid-S-1-5-18", &offen, "erteilen"),
            Err(KONTO_OHNE_PERSON)
        );
        assert_eq!(
            nachweis_bilden(None, "sid-s-1-5-18", &offen, "erteilen"),
            Err(KONTO_OHNE_PERSON)
        );
        std::fs::remove_file(&pfad).expect("remove");
    }
}

/// The owner of the start file under Windows (contract `dienst`, Nachtrag "Eigner der Startdatei unter Windows", `DI1a`): the
/// counterpart of `crate::startdatei::eigner`, with the same order, the same grounds and the same exit codes (6 unsafe, 2 not
/// readable).
///
/// SECURITY: fail closed, handles only. The folder of the file is opened once by its path without following a reparse point at its
/// last member, then again relative to that handle without backup intent, and held without `FILE_SHARE_DELETE` (nobody renames,
/// moves or deletes it while it is held). The file is opened with `NtCreateFile` relative to the held folder, never through a
/// reparse point, and the service reads the bytes from exactly this handle. Owner and access list of folder and file come from
/// their handles; the folder that the path names after the check must have the volume and the file id of the held handle. The
/// parents up to the root of the volume are opened by their literal paths without following a reparse point, outside the test mode
/// only. The whole rule is [`sicher`]; nothing else decides.
mod startdatei_eigner {
    use std::ffi::OsStr;
    use std::fs::{File, OpenOptions};
    use std::io::ErrorKind;
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::OwnedHandle;
    use std::path::{Component, Path, PathBuf};

    use super::l9::{
        DateiInfo, FILE_ATTRIBUTE_DEVICE, FILE_DIRECTORY_FILE, FILE_NON_DIRECTORY_FILE, FILE_OPEN,
        STATUS_NAME_FEHLT, STATUS_PFAD_FEHLT, TEILEN, glied_gut, info_von, nt_oeffnen,
    };
    use super::{
        ACCESS_ALLOWED_ACE_TYPE, ACCESS_DENIED_ACE_TYPE, FILE_ATTRIBUTE_DIRECTORY,
        FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
        FILE_LIST_DIRECTORY, FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE,
        IO_REPARSE_TAG_AF_UNIX, READ_CONTROL, SID_SYSTEM, SYNCHRONIZE, Sicherheit, WRITE_DAC,
        WRITE_OWNER, attribut_tag, eigene_sid, sicherheit_lesen,
    };
    use crate::fehler::StartFehler;
    use crate::startdatei::Startdatei;

    /// The exit code of a start file that is not safe (contract section 2, the same as `eigner::CODE` under Unix).
    const CODE: i32 = 6;

    const DELETE: u32 = 0x0001_0000;
    const FILE_TRAVERSE: u32 = 0x0020;
    const FILE_GENERIC_READ: u32 = 0x0012_0089;
    const FILE_ADD_FILE: u32 = 0x0002;
    const FILE_ADD_SUBDIRECTORY: u32 = 0x0004;
    const FILE_DELETE_CHILD: u32 = 0x0040;
    const FILE_WRITE_ATTRIBUTES: u32 = 0x0100;
    const GENERIC_ALL: u32 = 0x1000_0000;
    const GENERIC_WRITE: u32 = 0x4000_0000;
    /// `INHERIT_ONLY_ACE`: the entry does not apply to the entry itself, only to what is made below it.
    const INHERIT_ONLY_ACE: u8 = 0x08;
    /// `STATUS_ACCESS_DENIED` and `STATUS_FILE_IS_A_DIRECTORY` of `NtCreateFile`.
    const STATUS_ZUGRIFF: i32 = 0xC000_0022_u32.cast_signed();
    const STATUS_ORDNER: i32 = 0xC000_00BA_u32.cast_signed();

    /// The counterpart of the write bits of group and others (`& 022`) for the file and its own folder: write or append data (add a
    /// file or a folder), delete a member, write the attributes, delete, change the list, change the owner and the generic rights that
    /// stand for them.
    const SCHREIBEND: u32 = FILE_ADD_FILE
        | FILE_ADD_SUBDIRECTORY
        | FILE_DELETE_CHILD
        | FILE_WRITE_ATTRIBUTES
        | DELETE
        | WRITE_DAC
        | WRITE_OWNER
        | GENERIC_ALL
        | GENERIC_WRITE;
    /// The counterpart of the sticky rule for a parent: others may add a file or a folder, but never delete or rename a member, delete
    /// or rename the parent, change its list or its owner.
    const ELTERN_VERBOTEN: u32 = FILE_DELETE_CHILD | DELETE | WRITE_DAC | WRITE_OWNER | GENERIC_ALL;

    /// `S-1-5-32-544` (`BUILTIN\Administrators`), in the binary form of a SID.
    const SID_ADMINISTRATOREN: [u8; 16] = [1, 2, 0, 0, 0, 0, 0, 5, 32, 0, 0, 0, 32, 2, 0, 0];
    /// `S-1-3-4` (`OWNER RIGHTS`): the rights of whoever owns the entry; the owner is checked by the rule.
    const SID_BESITZERRECHTE: [u8; 12] = [1, 1, 0, 0, 0, 0, 0, 3, 4, 0, 0, 0];
    /// `S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464` (`NT SERVICE\TrustedInstaller`), the owner of the root of
    /// the system volume.
    const SID_TRUSTED_INSTALLER: [u8; 32] = [
        1, 6, 0, 0, 0, 0, 0, 5, 80, 0, 0, 0, 181, 137, 251, 56, 25, 132, 194, 203, 92, 108, 35,
        109, 87, 0, 119, 110, 192, 2, 100, 135,
    ];

    /// The fixed grounds of point 5 of the Nachtrag of 30.11.2026, the same texts as under Unix.
    const VERWEIS: &str = "Verweis";
    const PFAD_PUNKTE: &str = "Pfad mit ..";
    const ORDNER_OFFEN: &str =
        "Ordner gehoert nicht root oder dem Dienst oder ist fuer andere schreibbar";
    const KEINE_DATEI: &str = "keine regulaere Datei";
    const DATEI_OFFEN: &str =
        "Datei gehoert nicht root oder dem Dienst oder ist fuer andere schreibbar";
    const GETAUSCHT: &str = "Ordner getauscht";
    const ELTERN: &str = "ein Elternordner ist nicht sicher";

    /// Where an entry stands on the way to the file.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Stelle {
        /// The start file itself.
        Datei,
        /// The folder that holds the start file.
        Ordner,
        /// Every further parent up to the root of the volume.
        Eltern,
    }

    /// Whether `sid` stands for `root` under Windows: `SYSTEM` or the administrators, who pass every list.
    fn wie_root(sid: &[u8]) -> bool {
        sid == SID_SYSTEM || sid == SID_ADMINISTRATOREN
    }

    /// THE RULE under Windows (`DI1a` points 1 and 2), the one place. The owner is the own user, `SYSTEM` or the administrators (for
    /// a parent also `TrustedInstaller`); the list is there (a null list allows everyone everything), and an entry that allows a right
    /// that writes ([`SCHREIBEND`] for the file and its folder, [`ELTERN_VERBOTEN`] for a parent) names only the own user, `SYSTEM`,
    /// the administrators or `OWNER RIGHTS`. An entry that applies only to what is made below does not count, an entry that denies
    /// only takes away, and an entry of another type is unsafe.
    fn sicher(s: &Sicherheit, stelle: Stelle, eigen: &[u8]) -> bool {
        let besitzer_gut = s.besitzer.as_deref().is_some_and(|b| {
            b == eigen || wie_root(b) || (stelle == Stelle::Eltern && b == SID_TRUSTED_INSTALLER)
        });
        let Some(eintraege) = s.eintraege.as_ref() else {
            return false;
        };
        let verboten = if stelle == Stelle::Eltern {
            ELTERN_VERBOTEN
        } else {
            SCHREIBEND
        };
        besitzer_gut
            && eintraege.iter().all(|e| {
                if e.flags & INHERIT_ONLY_ACE != 0 {
                    return true;
                }
                match e.typ {
                    ACCESS_DENIED_ACE_TYPE => true,
                    ACCESS_ALLOWED_ACE_TYPE => {
                        e.maske & verboten == 0
                            || e.sid.as_deref().is_some_and(|sid| {
                                sid == eigen || wie_root(sid) || sid == SID_BESITZERRECHTE
                            })
                    }
                    _ => false,
                }
            })
    }

    fn unsicher(grund: &str) -> StartFehler {
        StartFehler::neu(CODE, &format!("Startdatei unsicher: {grund}"))
    }

    fn nicht_lesbar(art: ErrorKind) -> StartFehler {
        StartFehler::neu(2, &format!("Startdatei nicht lesbar: {art}"))
    }

    /// A failed `NtCreateFile`: missing is `NotFound`, a refused right `PermissionDenied`, anything else not readable (exit code 2).
    fn status_fehler(status: i32) -> StartFehler {
        nicht_lesbar(match status {
            STATUS_NAME_FEHLT | STATUS_PFAD_FEHLT => ErrorKind::NotFound,
            STATUS_ZUGRIFF => ErrorKind::PermissionDenied,
            _ => ErrorKind::Other,
        })
    }

    /// The opened start file, its folder and the parents still to check.
    struct Offen {
        /// The file, read from this handle only.
        datei: File,
        /// The folder of the file as an absolute path without `.` and `..`.
        ordner: PathBuf,
        eigen: Vec<u8>,
        /// The held folder: nobody renames, moves or deletes it until the start file is read.
        _ordner_griff: OwnedHandle,
    }

    impl Offen {
        /// `DI1a` point 2, outside the test mode: every parent of the folder up to the root of the volume by [`sicher`].
        fn eltern_pruefen(&self) -> Result<(), StartFehler> {
            if self
                .ordner
                .ancestors()
                .skip(1)
                .all(|p| eltern_sicher(p, &self.eigen))
            {
                Ok(())
            } else {
                Err(unsicher(ELTERN))
            }
        }
    }

    /// One parent, opened as the folder of the working copy (`arbeitskopie::ordner_erst_oeffnen`): first by its literal path without
    /// following a reparse point and without a right, then again relative to that handle with `READ_CONTROL` and without backup
    /// intent, so that its list decides and never a backup privilege (C1 holds literally). A folder, no reparse point, and safe by
    /// [`sicher`]. A parent that cannot be opened or whose list cannot be read is not safe (as a failed `lstat` under Unix).
    fn eltern_sicher(p: &Path, eigen: &[u8]) -> bool {
        // no right asked: the handle serves `info_von` and is the root of the second open, which asks the right and meets the list
        // (as `ordner_erst_oeffnen`); backup semantics are needed to open a folder at all
        let Ok(erst) = OpenOptions::new()
            .access_mode(0)
            .share_mode(TEILEN)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(p)
        else {
            return false;
        };
        let erst = OwnedHandle::from(erst);
        if !info_von(&erst).is_some_and(|i| !i.reparse() && i.ordner()) {
            return false;
        }
        nt_oeffnen(
            &erst,
            &[],
            READ_CONTROL,
            TEILEN,
            FILE_OPEN,
            FILE_DIRECTORY_FILE,
            None,
        )
        .is_ok_and(|h| {
            sicherheit_lesen(&File::from(h)).is_ok_and(|s| sicher(&s, Stelle::Eltern, eigen))
        })
    }

    /// The path as an absolute path: a relative one is joined to the current folder. A part `..` cannot be checked against its literal
    /// parents: unsafe. A drive without a root (`C:x\start.json`, `C:start.json`) stays relative to the current folder of that drive
    /// after the join, and its literal parents are not its parents: not readable, as only a path with a drive and a root counts.
    fn absolut(pfad: &Path) -> Result<PathBuf, StartFehler> {
        let voll = if pfad.is_absolute() {
            pfad.to_path_buf()
        } else {
            std::env::current_dir()
                .map_err(|e| nicht_lesbar(e.kind()))?
                .join(pfad)
        };
        if voll.components().any(|c| c == Component::ParentDir) {
            return Err(unsicher(PFAD_PUNKTE));
        }
        if !(voll.has_root() && matches!(voll.components().next(), Some(Component::Prefix(_)))) {
            return Err(nicht_lesbar(ErrorKind::InvalidInput));
        }
        Ok(voll.components().collect())
    }

    /// The held folder of the file: its handle (opened relative to the first one, without backup intent), what the system says of it
    /// and its owner and list (`None`: not readable).
    struct Gehalten {
        h: OwnedHandle,
        info: DateiInfo,
        sicherheit: Option<Sicherheit>,
    }

    /// Opens the folder `ordner` by its path without following a reparse point at its last member (a reparse point is unsafe; a file
    /// or a missing folder is not readable), then again relative to that handle without backup intent, so that the list decides and
    /// never a backup privilege; held without `FILE_SHARE_DELETE`.
    fn ordner_halten(ordner: &Path) -> Result<Gehalten, StartFehler> {
        let erst: OwnedHandle = OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES | SYNCHRONIZE)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(ordner)
            .map_err(|e| nicht_lesbar(e.kind()))?
            .into();
        let info = info_von(&erst).ok_or_else(|| nicht_lesbar(ErrorKind::Other))?;
        if info.reparse() {
            return Err(unsicher(VERWEIS));
        }
        if !info.ordner() {
            return Err(nicht_lesbar(ErrorKind::NotADirectory));
        }
        let h = nt_oeffnen(
            &erst,
            &[],
            READ_CONTROL | FILE_LIST_DIRECTORY | FILE_TRAVERSE | FILE_READ_ATTRIBUTES,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            FILE_OPEN,
            FILE_DIRECTORY_FILE,
            None,
        )
        .map_err(status_fehler)?;
        let info = info_von(&h).ok_or_else(|| nicht_lesbar(ErrorKind::Other))?;
        let griff = File::from(h);
        let sicherheit = sicherheit_lesen(&griff).ok();
        Ok(Gehalten {
            h: griff.into(),
            info,
            sicherheit,
        })
    }

    /// The file `name` relative to the held folder, never through a reparse point. `Ok(None)`: no regular file (a folder, a device, an
    /// `AF_UNIX` entry or a name that is not one plain member: a data stream, a device name, a `.` or a space at the end). A link,
    /// junction or other reparse point is unsafe; a missing file or a refused right is not readable.
    fn datei_oeffnen(ordner: &OwnedHandle, name: &OsStr) -> Result<Option<File>, StartFehler> {
        let Some(text) = name.to_str().filter(|t| glied_gut(t)) else {
            return Ok(None);
        };
        let breit: Vec<u16> = text.encode_utf16().collect();
        let h = match nt_oeffnen(
            ordner,
            &breit,
            FILE_GENERIC_READ,
            TEILEN,
            FILE_OPEN,
            FILE_NON_DIRECTORY_FILE,
            None,
        ) {
            Ok(h) => h,
            Err(STATUS_ORDNER) => {
                // a folder at the place of the file: a folder link or junction is a link (`ELOOP` under Unix), a plain folder no file
                let hier = nt_oeffnen(
                    ordner,
                    &breit,
                    FILE_READ_ATTRIBUTES,
                    TEILEN,
                    FILE_OPEN,
                    0,
                    None,
                )
                .map_err(status_fehler)?;
                let t = attribut_tag(&File::from(hier)).map_err(|e| nicht_lesbar(e.kind()))?;
                if t.attribute & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                    return Err(unsicher(VERWEIS));
                }
                return Ok(None);
            }
            Err(s) => return Err(status_fehler(s)),
        };
        let datei = File::from(h);
        let t = attribut_tag(&datei).map_err(|e| nicht_lesbar(e.kind()))?;
        if t.attribute & FILE_ATTRIBUTE_REPARSE_POINT != 0 && t.tag != IO_REPARSE_TAG_AF_UNIX {
            return Err(unsicher(VERWEIS));
        }
        let andere =
            FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_DEVICE;
        Ok((t.attribute & andere == 0).then_some(datei))
    }

    /// Whether two entries are the same: the same volume and the same file id (the counterpart of device and inode).
    fn gleich(a: &DateiInfo, b: &DateiInfo) -> bool {
        (a.volume, a.index_hoch, a.index_tief) == (b.volume, b.index_hoch, b.index_tief)
    }

    /// The folder at the path is the held folder: a swap of a parent after the open is seen here.
    fn ordner_gleich(ordner: &Path, gehalten: &DateiInfo) -> Result<(), StartFehler> {
        let jetzt = OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES | SYNCHRONIZE)
            .share_mode(TEILEN)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(ordner)
            .ok()
            .and_then(|f| info_von(&OwnedHandle::from(f)));
        match jetzt {
            Some(j) if gleich(&j, gehalten) => Ok(()),
            _ => Err(unsicher(GETAUSCHT)),
        }
    }

    /// `DI1a` point 1: opens folder and file over handles and checks both, in the order of Unix (open the folder, open the file, then
    /// the folder, the kind of the file, the file and the swap of the folder).
    fn oeffnen(pfad: &Path) -> Result<Offen, StartFehler> {
        let voll = absolut(pfad)?;
        let (Some(ordner), Some(name)) = (voll.parent(), voll.file_name()) else {
            return Err(nicht_lesbar(ErrorKind::IsADirectory));
        };
        let gehalten = ordner_halten(ordner)?;
        let datei = datei_oeffnen(&gehalten.h, name)?;
        let eigen = eigene_sid().map_err(|e| nicht_lesbar(e.kind()))?;
        if !gehalten
            .sicherheit
            .as_ref()
            .is_some_and(|s| sicher(s, Stelle::Ordner, &eigen))
        {
            return Err(unsicher(ORDNER_OFFEN));
        }
        let Some(datei) = datei else {
            return Err(unsicher(KEINE_DATEI));
        };
        if !sicherheit_lesen(&datei).is_ok_and(|s| sicher(&s, Stelle::Datei, &eigen)) {
            return Err(unsicher(DATEI_OFFEN));
        }
        ordner_gleich(ordner, &gehalten.info)?;
        Ok(Offen {
            datei,
            ordner: ordner.to_path_buf(),
            eigen,
            _ordner_griff: gehalten.h,
        })
    }

    /// Reads the start file under Windows (`crate::startdatei::lesen`): point 1, then the content of section 3, then point 2 outside
    /// the test mode, which the checked content says.
    ///
    /// # Errors
    /// Exit code 6 when the file, its folder or a parent is not safe (`DI1a`), exit code 2 when the file cannot be read or its
    /// content is invalid (section 3).
    pub(crate) fn startdatei_lesen(pfad: &Path) -> Result<Startdatei, StartFehler> {
        let offen = oeffnen(pfad)?;
        let start = crate::startdatei::inhalt_lesen(&offen.datei)?;
        if !start.pruefmodus {
            offen.eltern_pruefen()?;
        }
        super::socket_ordner_merken(Path::new(&start.ordner));
        Ok(start)
    }

    #[cfg(test)]
    #[allow(clippy::too_many_lines)]
    mod tests {
        use std::ffi::OsStr;
        use std::fs;
        use std::io::Read;
        use std::os::windows::fs::{symlink_dir, symlink_file};
        use std::path::{Path, PathBuf};
        use std::process::Command;

        use super::super::{Eintrag, UnixListener};
        use super::*;

        /// Code and text of an error, for the tests of the grounds.
        fn art(f: &StartFehler) -> (i32, &str) {
            (f.code, f.text.as_str())
        }

        const NUTZER_SID: [u8; 28] = [
            1, 5, 0, 0, 0, 0, 0, 5, 21, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0, 233, 3, 0, 0,
        ];
        /// `S-1-5-32-545` (`BUILTIN\Users`), `S-1-1-0` (`Everyone`), `S-1-5-11` (`Authenticated Users`).
        const USERS: [u8; 16] = [1, 2, 0, 0, 0, 0, 0, 5, 32, 0, 0, 0, 33, 2, 0, 0];
        const JEDER: [u8; 12] = [1, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0];
        const ANGEMELDET: [u8; 12] = [1, 1, 0, 0, 0, 0, 0, 5, 11, 0, 0, 0];
        /// `RX` and `M` of `icacls` for a folder.
        const RX: u32 = 0x0012_00A9;
        const M: u32 = 0x0013_01BF;
        const FA: u32 = 0x001F_01FF;

        fn erlaubt(sid: &[u8], maske: u32, flags: u8) -> Eintrag {
            Eintrag {
                typ: ACCESS_ALLOWED_ACE_TYPE,
                flags,
                maske,
                sid: Some(sid.to_vec()),
            }
        }

        fn s(besitzer: &[u8], eintraege: Vec<Eintrag>) -> Sicherheit {
            Sicherheit {
                besitzer: Some(besitzer.to_vec()),
                geschuetzt: false,
                eintraege: Some(eintraege),
            }
        }

        fn gut_fuer(besitzer: &[u8]) -> Sicherheit {
            s(
                besitzer,
                vec![
                    erlaubt(&NUTZER_SID, FA, 0),
                    erlaubt(&SID_SYSTEM, FA, 0),
                    erlaubt(&SID_ADMINISTRATOREN, FA, 0),
                ],
            )
        }

        const ALLE: [Stelle; 3] = [Stelle::Datei, Stelle::Ordner, Stelle::Eltern];

        #[test]
        fn die_regel_an_einer_stelle() {
            let e = NUTZER_SID.as_slice();
            // owner: the own user, SYSTEM and the administrators everywhere; TrustedInstaller only for a parent (decision A1)
            for st in ALLE {
                for b in [e, SID_SYSTEM.as_slice(), SID_ADMINISTRATOREN.as_slice()] {
                    assert!(sicher(&gut_fuer(b), st, e), "{st:?}");
                }
                assert!(!sicher(&gut_fuer(&USERS), st, e), "foreign owner {st:?}");
                assert_eq!(
                    sicher(&gut_fuer(&SID_TRUSTED_INSTALLER), st, e),
                    st == Stelle::Eltern,
                    "TrustedInstaller {st:?}"
                );
                // no owner, a null list, an entry of another type
                let mut ohne = gut_fuer(e);
                ohne.besitzer = None;
                assert!(!sicher(&ohne, st, e), "no owner {st:?}");
                let mut null = gut_fuer(e);
                null.eintraege = None;
                assert!(!sicher(&null, st, e), "null list {st:?}");
                let mut fremd = gut_fuer(e);
                fremd.eintraege.as_mut().expect("list").push(Eintrag {
                    typ: 5,
                    flags: 0,
                    maske: 0,
                    sid: None,
                });
                assert!(!sicher(&fremd, st, e), "object entry {st:?}");
                // reading for others, OWNER RIGHTS, a deny entry and an inherit-only entry change nothing
                for extra in [
                    erlaubt(&USERS, RX, 0),
                    erlaubt(&JEDER, FILE_GENERIC_READ, 0),
                    erlaubt(&SID_BESITZERRECHTE, FA, 0),
                    Eintrag {
                        typ: ACCESS_DENIED_ACE_TYPE,
                        flags: 0,
                        maske: FA,
                        sid: Some(USERS.to_vec()),
                    },
                    erlaubt(&ANGEMELDET, M, INHERIT_ONLY_ACE | 0x3),
                ] {
                    let mut l = gut_fuer(e);
                    l.eintraege.as_mut().expect("list").push(extra);
                    assert!(sicher(&l, st, e), "{st:?}");
                }
                // every right that changes is refused for others; adding counts for the file and its folder, not for a parent
                for recht in [
                    FILE_DELETE_CHILD,
                    DELETE,
                    WRITE_DAC,
                    WRITE_OWNER,
                    GENERIC_ALL,
                    M,
                    FA,
                ] {
                    let mut l = gut_fuer(e);
                    l.eintraege
                        .as_mut()
                        .expect("list")
                        .push(erlaubt(&ANGEMELDET, recht, 0));
                    assert!(!sicher(&l, st, e), "{st:?} {recht:#x}");
                }
                for recht in [
                    FILE_ADD_FILE,
                    FILE_ADD_SUBDIRECTORY,
                    FILE_WRITE_ATTRIBUTES,
                    GENERIC_WRITE,
                ] {
                    let mut l = gut_fuer(e);
                    l.eintraege
                        .as_mut()
                        .expect("list")
                        .push(erlaubt(&ANGEMELDET, recht, 0));
                    assert_eq!(sicher(&l, st, e), st == Stelle::Eltern, "{st:?} {recht:#x}");
                }
                // TrustedInstaller in an entry is another account
                let mut l = gut_fuer(e);
                l.eintraege
                    .as_mut()
                    .expect("list")
                    .push(erlaubt(&SID_TRUSTED_INSTALLER, FA, 0));
                assert!(!sicher(&l, st, e), "TrustedInstaller entry {st:?}");
            }
        }

        /// The SIDs of the rule in their binary form are the SIDs the system names.
        #[test]
        fn die_sids_der_regel() {
            for (text, sid) in [
                ("S-1-5-32-544", SID_ADMINISTRATOREN.as_slice()),
                ("S-1-3-4", SID_BESITZERRECHTE.as_slice()),
                (
                    "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464",
                    SID_TRUSTED_INSTALLER.as_slice(),
                ),
            ] {
                assert_eq!(
                    super::super::sid_text(sid.as_ptr().cast()).expect("text of the SID"),
                    text
                );
            }
        }

        /// A folder of the test below `TEMP` with the own user as owner and the list of the own user alone; reset and removed on drop.
        struct Probe(PathBuf);

        impl Probe {
            fn neu(name: &str) -> Self {
                let p = std::env::temp_dir().join(format!("di1a-{}-{name}", std::process::id()));
                zuruecksetzen(&p);
                let _ = fs::remove_dir_all(&p);
                super::super::ordner_anlegen_eigen(&p).expect("folder of the own user");
                Self(p)
            }

            fn ordner(&self, rel: &str) -> PathBuf {
                let o = self.0.join(rel);
                fs::create_dir_all(&o).expect("folder");
                o
            }

            fn datei(ordner: &Path) -> PathBuf {
                let d = ordner.join("start.json");
                super::super::datei_anlegen_eigen(&d, b"{}").expect("file");
                d
            }
        }

        impl Drop for Probe {
            fn drop(&mut self) {
                zuruecksetzen(&self.0);
                let _ = fs::remove_dir_all(&self.0);
            }
        }

        fn zuruecksetzen(p: &Path) {
            let _ = Command::new("icacls")
                .arg(p)
                .args(["/reset", "/t", "/c", "/q", "/l"])
                .output();
        }

        fn icacls(p: &Path, a: &[&str]) {
            let ok = Command::new("icacls")
                .arg(p)
                .args(a)
                .output()
                .is_ok_and(|x| x.status.success());
            assert!(ok, "icacls {a:?}");
        }

        fn junction(link: &Path, ziel: &Path) {
            let aus = Command::new("cmd")
                .args([OsStr::new("/c"), OsStr::new("mklink"), OsStr::new("/J")])
                .arg(link)
                .arg(ziel)
                .output();
            // the failure names the call and what `mklink` said (Block S 12.12.2026: one call failed in the test process, the same calls
            // outside it all succeeded)
            assert!(
                aus.as_ref().is_ok_and(|x| x.status.success()),
                "mklink /J {} {}: {:?}",
                link.display(),
                ziel.display(),
                aus.map(|x| (
                    x.status.code(),
                    String::from_utf8_lossy(&x.stdout).into_owned(),
                    String::from_utf8_lossy(&x.stderr).into_owned()
                ))
            );
        }

        fn code(r: Result<Offen, StartFehler>) -> i32 {
            r.map_or_else(|f| f.code, |_| 0)
        }

        fn text(r: Result<Offen, StartFehler>) -> String {
            r.map_or_else(|f| f.text, |_| String::new())
        }

        #[test]
        fn fremde_oder_offene_startdatei_ist_unsicher() {
            let w = Probe::neu("fremd");
            let d = Probe::datei(&w.0);
            assert_eq!(code(oeffnen(&d)), 0);
            // the administrators as owner stand for root (set by the elevated account); Users may read (the counterpart of 0644)
            icacls(&d, &["/setowner", "*S-1-5-32-544"]);
            icacls(&d, &["/grant", "*S-1-5-32-545:(R)"]);
            assert_eq!(code(oeffnen(&d)), 0, "owner administrators, Users (R)");
            // others may write: Users (W), Users (M), Everyone (F); and an unprotected list that inherits nothing that writes
            for grant in ["*S-1-5-32-545:(W)", "*S-1-5-32-545:(M)", "*S-1-1-0:(F)"] {
                fs::remove_file(&d).expect("remove");
                let d = Probe::datei(&w.0);
                icacls(&d, &["/grant", grant]);
                assert_eq!(
                    text(oeffnen(&d)),
                    format!("Startdatei unsicher: {DATEI_OFFEN}"),
                    "file {grant}"
                );
            }
            fs::remove_file(&d).expect("remove");
            let d = Probe::datei(&w.0);
            icacls(&d, &["/inheritance:e"]);
            assert_eq!(code(oeffnen(&d)), 0, "inherits the list of the own user");
            // the folder: others may change it, or the folder only inherits that
            for (grant, gut) in [
                ("*S-1-5-32-545:(W)", false),
                ("*S-1-5-32-545:(M)", false),
                ("*S-1-1-0:(F)", false),
                ("*S-1-5-11:(DE)", false),
                ("*S-1-5-32-545:(RX)", true),
                ("*S-1-5-32-545:(OI)(CI)(IO)(M)", true),
            ] {
                let o = Probe::neu("fremd-ordner");
                let d = Probe::datei(&o.0);
                icacls(&o.0, &["/grant", grant]);
                let r = oeffnen(&d);
                if gut {
                    assert!(r.is_ok(), "folder {grant}");
                } else {
                    assert_eq!(
                        text(r),
                        format!("Startdatei unsicher: {ORDNER_OFFEN}"),
                        "folder {grant}"
                    );
                }
            }
            // a folder of another owner (Users stand for another account), TrustedInstaller is no owner of the own folder
            for besitzer in [
                "*S-1-5-32-545",
                "*S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464",
            ] {
                let o = Probe::neu("besitzer");
                let d = Probe::datei(&o.0);
                icacls(&o.0, &["/setowner", besitzer]);
                assert_eq!(code(oeffnen(&d)), CODE, "{besitzer}");
                icacls(&o.0, &["/setowner", "*S-1-5-32-544"]);
                assert_eq!(code(oeffnen(&d)), 0, "administrators");
            }
        }

        #[test]
        fn verweis_als_datei_oder_ordner_ist_unsicher() {
            let w = Probe::neu("verweis");
            let echt = w.ordner("echt");
            let d = Probe::datei(&echt);
            let name = echt.join("verweis.json");
            symlink_file(&d, &name).expect("link (needs the privilege to make links)");
            assert_eq!(text(oeffnen(&name)), "Startdatei unsicher: Verweis");
            let ov = w.0.join("ov");
            symlink_dir(&echt, &ov).expect("link");
            assert_eq!(
                text(oeffnen(&ov.join("start.json"))),
                "Startdatei unsicher: Verweis"
            );
            let oj = w.0.join("oj");
            junction(&oj, &echt);
            assert_eq!(
                text(oeffnen(&oj.join("start.json"))),
                "Startdatei unsicher: Verweis",
                "junction"
            );
            // a link or junction further up: the folder opens, the parents refuse it
            let tief = w.ordner(r"echt\unten");
            Probe::datei(&tief);
            for oben in [&ov, &oj] {
                let o = oeffnen(&oben.join("unten").join("start.json")).expect("own folder");
                assert_eq!(art(&o.eltern_pruefen().expect_err("parent")).0, CODE);
            }
            // a folder link or junction at the place of the file is a link too (`ELOOP` under Unix)
            symlink_dir(&tief, echt.join("dl.json")).expect("link");
            junction(&echt.join("dj.json"), &tief);
            for n in ["dl.json", "dj.json"] {
                assert_eq!(
                    text(oeffnen(&echt.join(n))),
                    "Startdatei unsicher: Verweis",
                    "{n}"
                );
            }
            // an `AF_UNIX` entry, a folder, a data stream and a device name are no regular file
            let sock = echt.join("sock.json");
            let hoerer = UnixListener::binden(&sock).expect("bind");
            assert_eq!(
                text(oeffnen(&sock)),
                format!("Startdatei unsicher: {KEINE_DATEI}")
            );
            drop(hoerer);
            for n in ["unten", "start.json:x", "CON", "start.json."] {
                assert_eq!(
                    text(oeffnen(&echt.join(n))),
                    format!("Startdatei unsicher: {KEINE_DATEI}"),
                    "{n}"
                );
            }
            // missing stays "nicht lesbar"
            for p in [
                echt.join("fehlt.json"),
                w.0.join("fehlt").join("start.json"),
                PathBuf::from(r"C:\"),
                d.join("start.json"),
            ] {
                assert_eq!(code(oeffnen(&p)), 2, "{}", p.display());
            }
            // a missing file in a held folder is `NotFound` (`STATUS_OBJECT_NAME_NOT_FOUND`), not another error
            assert_eq!(
                text(oeffnen(&echt.join("fehlt.json"))),
                "Startdatei nicht lesbar: entity not found"
            );
            // a part ..
            assert_eq!(
                text(oeffnen(&echt.join("unten").join("..").join("start.json"))),
                "Startdatei unsicher: Pfad mit .."
            );
        }

        /// The own user for `icacls`, as `*S-1-…`.
        fn ich() -> String {
            let sid = eigene_sid().expect("own SID");
            format!(
                "*{}",
                super::super::sid_text(sid.as_ptr().cast()).expect("text of the SID")
            )
        }

        #[test]
        fn verweigerte_rechte_sind_nicht_lesbar_oder_unsicher() {
            let w = Probe::neu("verweigert");
            let gut = w.ordner(r"a\b");
            let d = Probe::datei(&gut);
            icacls(&gut, &["/inheritance:d"]);
            let ich = ich();
            // the own user may not read the file: not readable, and the text names the refusal
            icacls(&d, &["/deny", &format!("{ich}:(R)")]);
            assert_eq!(
                text(oeffnen(&d)),
                "Startdatei nicht lesbar: permission denied"
            );
            // `icacls /deny` also takes the denied rights out of the allowing entry, and `/remove:d` does not give them back (measured
            // in the VM 12.12.2026: the list was `(W,D,WDAC,WO,X,DC)` afterwards): the parent case uses a new file
            fs::remove_file(&d).expect("remove");
            let d = Probe::datei(&gut);
            assert_eq!(code(oeffnen(&d)), 0, "new file");
            // a parent that the service cannot open is not safe (decision C1, literally; the owner keeps `READ_CONTROL`, so the entry
            // denies `SYNCHRONIZE`, which the second open of a parent asks for). The second open has no backup intent, so this holds
            // with `SeBackupPrivilege` enabled as well (an elevated session over ssh); `eltern_ohne_sicherungsrecht_nach_c1` checks
            // the same without it
            let mitte = w.0.join("a");
            icacls(&mitte, &["/deny", &format!("{ich}:(S)")]);
            assert_eq!(
                oeffnen(&d)
                    .expect("file and folder are safe")
                    .eltern_pruefen()
                    .map_err(|f| f.text),
                Err(format!("Startdatei unsicher: {ELTERN}"))
            );
            icacls(&mitte, &["/remove:d", &ich]);
            assert!(oeffnen(&d).expect("open").eltern_pruefen().is_ok());
        }

        #[link(name = "advapi32")]
        unsafe extern "system" {
            fn ImpersonateSelf(stufe: i32) -> i32;
            fn RevertToSelf() -> i32;
            fn OpenThreadToken(
                faden: *mut std::ffi::c_void,
                zugriff: u32,
                als_prozess: i32,
                token: *mut *mut std::ffi::c_void,
            ) -> i32;
            fn LookupPrivilegeValueW(system: *const u16, name: *const u16, luid: *mut Luid) -> i32;
            fn AdjustTokenPrivileges(
                token: *mut std::ffi::c_void,
                alle_aus: i32,
                neu: *const EinRecht,
                laenge: u32,
                vorher: *mut std::ffi::c_void,
                vorher_laenge: *mut u32,
            ) -> i32;
        }

        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetCurrentThread() -> *mut std::ffi::c_void;
        }

        /// `LUID`.
        #[repr(C)]
        struct Luid {
            tief: u32,
            hoch: i32,
        }

        /// `TOKEN_PRIVILEGES` with one `LUID_AND_ATTRIBUTES` (16 bytes).
        #[repr(C)]
        struct EinRecht {
            anzahl: u32,
            luid: Luid,
            attribute: u32,
        }

        const TOKEN_ADJUST_PRIVILEGES: u32 = 0x0020;
        const ERROR_NOT_ALL_ASSIGNED: i32 = 1300;

        /// This thread impersonates the token of its process with `SeBackupPrivilege` turned off; the drop ends the impersonation
        /// (`RevertToSelf`), also when the test panics.
        struct OhneSicherungsrecht;

        impl OhneSicherungsrecht {
            fn an() -> Self {
                // SAFETY: no pointer; the token of the process becomes the token of this thread until `RevertToSelf` in `drop`.
                let ok = unsafe { ImpersonateSelf(super::super::SECURITY_IMPERSONATION) };
                assert_ne!(
                    ok,
                    0,
                    "ImpersonateSelf: {}",
                    std::io::Error::last_os_error()
                );
                let wache = Self;
                let mut token: *mut std::ffi::c_void = std::ptr::null_mut();
                // SAFETY: the pseudo handle of this thread; `token` receives a new handle that is closed below.
                let ok = unsafe {
                    OpenThreadToken(
                        GetCurrentThread(),
                        TOKEN_ADJUST_PRIVILEGES | super::super::TOKEN_QUERY,
                        1,
                        &raw mut token,
                    )
                };
                assert_ne!(
                    ok,
                    0,
                    "OpenThreadToken: {}",
                    std::io::Error::last_os_error()
                );
                let name: Vec<u16> = "SeBackupPrivilege".encode_utf16().chain([0]).collect();
                let mut luid = Luid { tief: 0, hoch: 0 };
                // SAFETY: `name` ends with a NUL and lives through the call; `luid` is a `LUID` to write.
                let gefunden = unsafe {
                    LookupPrivilegeValueW(std::ptr::null(), name.as_ptr(), &raw mut luid)
                };
                let neu = EinRecht {
                    anzahl: 1,
                    luid,
                    attribute: 0,
                };
                // SAFETY: `token` is valid with `TOKEN_ADJUST_PRIVILEGES`; `neu` is one `TOKEN_PRIVILEGES` entry with the
                // attribute 0 (turned off) and lives through the call; no previous state is asked for (null, length 0).
                let gesetzt = gefunden != 0
                    && unsafe {
                        AdjustTokenPrivileges(
                            token,
                            0,
                            &raw const neu,
                            0,
                            std::ptr::null_mut(),
                            std::ptr::null_mut(),
                        )
                    } != 0;
                let fehler = std::io::Error::last_os_error();
                // SAFETY: `token` came from `OpenThreadToken` and is closed once.
                unsafe { super::super::CloseHandle(token) };
                // `ERROR_NOT_ALL_ASSIGNED`: the token has no such privilege, so it is off anyway
                assert!(
                    gesetzt && matches!(fehler.raw_os_error(), Some(0 | ERROR_NOT_ALL_ASSIGNED)),
                    "SeBackupPrivilege off: {fehler}"
                );
                wache
            }
        }

        impl Drop for OhneSicherungsrecht {
            fn drop(&mut self) {
                // SAFETY: no pointer; ends the impersonation of this thread that `an` began.
                unsafe { RevertToSelf() };
            }
        }

        #[test]
        fn eltern_ohne_sicherungsrecht_nach_c1() {
            // C1 literally in every account: this thread turns `SeBackupPrivilege` off, and a parent that denies `SYNCHRONIZE` to the
            // own user is not safe, as with the privilege on (`verweigerte_rechte_sind_nicht_lesbar_oder_unsicher`)
            let w = Probe::neu("ohne-sicherung");
            let gut = w.ordner(r"a\b");
            let d = Probe::datei(&gut);
            icacls(&gut, &["/inheritance:d"]);
            let mitte = w.0.join("a");
            let ich = ich();
            icacls(&mitte, &["/deny", &format!("{ich}:(S)")]);
            {
                let _ohne = OhneSicherungsrecht::an();
                assert_eq!(
                    oeffnen(&d)
                        .expect("file and folder are safe")
                        .eltern_pruefen()
                        .map_err(|f| f.text),
                    Err(format!("Startdatei unsicher: {ELTERN}"))
                );
            }
            icacls(&mitte, &["/remove:d", &ich]);
            assert!(oeffnen(&d).expect("open").eltern_pruefen().is_ok());
        }

        #[test]
        fn der_ordner_ohne_recht_zum_auflisten_ist_nicht_lesbar() {
            // the second open of the folder asks for `FILE_LIST_DIRECTORY` without backup intent: the list of the folder decides, also
            // with `SeBackupPrivilege` enabled
            let w = Probe::neu("auflisten");
            let o = w.ordner("o");
            let d = Probe::datei(&o);
            icacls(&o, &["/deny", &format!("{}:(RD)", ich())]);
            assert_eq!(
                text(oeffnen(&d)),
                "Startdatei nicht lesbar: permission denied"
            );
        }

        #[test]
        fn eine_datei_ist_kein_elternordner() {
            // a parent must be a folder: a file with a safe list is not a safe parent
            let w = Probe::neu("eltern-datei");
            let d = Probe::datei(&w.0);
            let eigen = eigene_sid().expect("own SID");
            assert!(
                sicherheit_lesen(&File::open(&d).expect("open")).is_ok_and(|s| sicher(
                    &s,
                    Stelle::Eltern,
                    &eigen
                ))
            );
            assert!(!eltern_sicher(&d, &eigen));
            assert!(
                eltern_sicher(&w.0, &eigen),
                "the own folder is a safe parent"
            );
        }

        #[test]
        fn nur_ein_pfad_mit_laufwerk_und_wurzel_gilt() {
            // a drive without a root names the current folder of that drive, whose literal parents are not its parents
            for p in [r"C:x\start.json", "C:start.json"] {
                assert_eq!(
                    art(&absolut(Path::new(p)).expect_err("no root")),
                    (2, "Startdatei nicht lesbar: invalid input parameter"),
                    "{p}"
                );
                assert_eq!(code(oeffnen(Path::new(p))), 2, "{p}");
            }
            let relativ = absolut(Path::new(r"a\start.json")).expect("relative");
            assert!(relativ.has_root(), "{}", relativ.display());
            assert!(
                matches!(relativ.components().next(), Some(Component::Prefix(_))),
                "{}",
                relativ.display()
            );
            for p in [r"C:\a\start.json", r"\\?\C:\a\start.json"] {
                assert_eq!(absolut(Path::new(p)).expect("absolute"), PathBuf::from(p));
            }
        }

        #[test]
        fn tausch_nach_der_pruefung_liest_die_gepruefte_datei() {
            let w = Probe::neu("tausch");
            let d = Probe::datei(&w.0);
            let mut o = oeffnen(&d).expect("open");
            // the file at the path is replaced after the check: the service reads the checked file
            let neu = w.0.join("neu.json");
            super::super::datei_anlegen_eigen(&neu, b"GETAUSCHT").expect("file");
            fs::rename(&neu, &d).expect("rename over the open file");
            let mut roh = Vec::new();
            o.datei.read_to_end(&mut roh).expect("read");
            assert_eq!(roh, b"{}");
            // the held folder cannot be renamed
            let o2 = w.ordner("o2");
            let d2 = Probe::datei(&o2);
            let gehalten = oeffnen(&d2).expect("open");
            assert!(fs::rename(&o2, w.0.join("o2-weg")).is_err(), "held folder");
            drop(gehalten);
            // a folder replaced between the open and the comparison is seen as a swap
            let alt = OpenOptions::new()
                .access_mode(FILE_READ_ATTRIBUTES | SYNCHRONIZE)
                .share_mode(TEILEN)
                .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
                .open(&o2)
                .expect("folder");
            let info = info_von(&OwnedHandle::from(alt)).expect("info");
            fs::rename(&o2, w.0.join("o2-alt")).expect("rename");
            w.ordner("o2");
            assert_eq!(art(&ordner_gleich(&o2, &info).expect_err("swap")).0, CODE);
            assert!(ordner_gleich(&w.0.join("o2-alt"), &info).is_ok());
        }

        #[test]
        fn eltern_zaehlen_mit_der_regel_der_eltern() {
            let w = Probe::neu("eltern");
            let gut = w.ordner(r"a\b");
            let d = Probe::datei(&gut);
            let o = oeffnen(&d).expect("open");
            o.eltern_pruefen()
                .expect("the parents of TEMP and the own tree are safe");
            drop(o);
            // icacls carries an inheritable entry of the parent down to the existing own folder; the own folder keeps its list as is,
            // so that only the parent changes below
            icacls(&gut, &["/inheritance:d"]);
            let mitte = w.0.join("a");
            // others may add below a parent (the counterpart of the sticky bit), but not delete, change the list or the owner
            for (grant, gut) in [
                ("*S-1-5-11:(AD,WD)", true),
                ("*S-1-5-11:(OI)(CI)(IO)(M)", true),
                ("*S-1-5-11:(DC)", false),
                ("*S-1-5-11:(DE)", false),
                ("*S-1-5-11:(WDAC)", false),
                ("*S-1-5-11:(WO)", false),
                ("*S-1-5-11:(M)", false),
                ("*S-1-1-0:(F)", false),
            ] {
                icacls(&mitte, &["/grant", grant]);
                let r = oeffnen(&d).expect("file and folder are safe");
                assert_eq!(
                    r.eltern_pruefen().map_err(|f| f.text),
                    if gut {
                        Ok(())
                    } else {
                        Err(format!("Startdatei unsicher: {ELTERN}"))
                    },
                    "parent {grant}"
                );
                drop(r);
                icacls(
                    &mitte,
                    &["/remove:g", grant.split(':').next().expect("sid")],
                );
            }
            // a parent of TrustedInstaller is safe (decision A1), one of another account is not
            icacls(
                &mitte,
                &[
                    "/setowner",
                    "*S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464",
                ],
            );
            assert!(
                oeffnen(&d).expect("open").eltern_pruefen().is_ok(),
                "TrustedInstaller"
            );
            icacls(&mitte, &["/setowner", "*S-1-5-32-545"]);
            assert_eq!(
                art(&oeffnen(&d)
                    .expect("open")
                    .eltern_pruefen()
                    .expect_err("owner"))
                .0,
                CODE
            );
            icacls(&mitte, &["/setowner", "*S-1-5-32-544"]);
        }

        /// `DI1a` point 4 under Windows: the parents count without the test mode only; file and folder always, before the content.
        #[test]
        fn eltern_zaehlen_nur_ohne_pruefmodus() {
            let w = Probe::neu("pruefmodus");
            let unten = w.ordner("unten");
            let d = unten.join("start.json");
            let gut = serde_json::json!({
                "socket": {"ordner": "/tmp/x"},
                "betrachter": {"person": "anna", "raum": "raum-nord", "ansicht": "fenster"},
                "kind": {"argv": ["/bin/echo", "a"], "env": {"TERM": "xterm"}},
                "groesse": [40, 10],
                "anfang": {"personen": {"anna": {"art": "mensch", "rolle": "nutzer"}},
                           "sitzungen": [{"id": "s-alpha", "kundenraum": "raum-nord", "person": "anna"}]}
            });
            let mut pm = gut.clone();
            pm["pruefmodus"] = serde_json::json!(true);
            for (inhalt, ok) in [(gut, false), (pm, true)] {
                let _ = fs::remove_file(&d);
                super::super::datei_anlegen_eigen(&d, inhalt.to_string().as_bytes()).expect("file");
                icacls(&w.0, &["/grant", "*S-1-5-11:(M)"]);
                let r = startdatei_lesen(&d);
                icacls(&w.0, &["/remove:g", "*S-1-5-11"]);
                assert_eq!(r.is_ok(), ok, "{:?}", r.as_ref().err());
                if !ok {
                    assert_eq!(r.err().map(|f| f.code), Some(CODE));
                }
                assert!(startdatei_lesen(&d).is_ok(), "safe parents");
            }
            // a file that others may write is refused before the content counts, also in the test mode and also when it is no JSON
            icacls(&d, &["/grant", "*S-1-5-32-545:(M)"]);
            assert_eq!(startdatei_lesen(&d).err().map(|f| f.code), Some(CODE));
            icacls(&d, &["/remove:g", "*S-1-5-32-545"]);
            fs::remove_file(&d).expect("remove");
            super::super::datei_anlegen_eigen(&d, b"{").expect("file");
            assert_eq!(startdatei_lesen(&d).err().map(|f| f.code), Some(2));
            icacls(&d, &["/grant", "*S-1-5-32-545:(M)"]);
            assert_eq!(startdatei_lesen(&d).err().map(|f| f.code), Some(CODE));
        }

        /// W-S1: owner and list of the roots the start file of a run may lie below, measured and judged by the rule (printed with
        /// `GEMESSEN`). `C:\` and `%ProgramData%` are safe parents; `C:\t` is safe only with the protected list that `lauf.ps1` sets.
        #[test]
        #[ignore = "W-S1, run in the VM block with --ignored"]
        #[allow(clippy::print_stderr)]
        fn w_s1_eltern_des_systems() {
            let eigen = eigene_sid().expect("own SID");
            let mut orte = vec![
                PathBuf::from(r"C:\"),
                PathBuf::from(
                    std::env::var("ProgramData").unwrap_or_else(|_| r"C:\ProgramData".into()),
                ),
            ];
            orte.extend(std::env::temp_dir().ancestors().map(Path::to_path_buf));
            orte.push(PathBuf::from(r"C:\t"));
            for p in &orte {
                let sddl = Command::new("powershell")
                    .args(["-NoProfile", "-Command"])
                    .arg(format!("(Get-Acl -LiteralPath '{}').Sddl", p.display()))
                    .output()
                    .map(|x| String::from_utf8_lossy(&x.stdout).trim().to_owned())
                    .unwrap_or_default();
                eprintln!(
                    "GEMESSEN w_s1 {} eltern_sicher={} sddl={sddl}",
                    p.display(),
                    eltern_sicher(p, &eigen)
                );
            }
            assert!(eltern_sicher(Path::new(r"C:\"), &eigen), r"C:\");
            assert!(eltern_sicher(&orte[1], &eigen), "ProgramData");
            for p in std::env::temp_dir().ancestors().skip(1) {
                assert!(eltern_sicher(p, &eigen), "{}", p.display());
            }
        }
    }
}

pub(crate) use startdatei_eigner::startdatei_lesen;

// ---- The conversations under Windows (contract `dienst`, DI-E4 and Nachtrag "Gespräche unter Windows") -------------------------

/// DI-E4 under Windows: removes `<wurzel>\<name>` for every name, all below one held handle of `wurzel`. A missing folder or entry is
/// no error. See [`gespraeche::entfernen`].
///
/// # Errors
/// The reasons of DI-E4 point 5: `gespraeche_unsicher`, `oeffnen` or `rest`.
pub(crate) fn gespraeche_entfernen(wurzel: &str, namen: &[String]) -> Result<(), &'static str> {
    gespraeche::entfernen(Path::new(wurzel), namen)
}

/// OPEN 33 under Windows (Nachtrag "Gespräche unter Windows", point 3): with `lauf.gespraeche` set, the service reads `gespraeche` of
/// `lauf.json` once at its start and wants the value of the start file, that of `lauf.json` and the folder of F1
/// (`<LocalAppData>\agent-workbench\gespraeche`) to be the same folder. Without the key nothing is read, as before.
///
/// # Errors
/// Exit code 2 with a fixed line without a path, before the socket.
pub(crate) fn gespraeche_ort_pruefen(
    cfg: &crate::startdatei::Startdatei,
) -> Result<(), StartFehler> {
    let Some(lauf) = cfg.lauf.as_ref() else {
        return Ok(());
    };
    let Some(wert) = lauf.gespraeche.as_deref() else {
        return Ok(());
    };
    let pruefmodus = cfg.pruefmodus;
    let f1 = winsys::lokale_appdaten()
        .map(|p| p.join(gespraeche::F1))
        .map_err(|_| gespraeche::zeile(gespraeche::F1_FEHLT))?;
    let laufkonfig = if pruefmodus {
        lauf.laufkonfig.as_deref()
    } else {
        None
    };
    let roh = match laufkonfig {
        Some(datei) => gespraeche::pruefdatei_lesen(Path::new(datei)),
        None => gespraeche::laufkonfig_lesen(),
    }
    .map_err(gespraeche::zeile)?;
    gespraeche::ort_urteil(wert, &roh, &f1).map_err(gespraeche::zeile)
}

mod gespraeche {
    use std::fs::{File, OpenOptions};
    use std::io::{self, Read};
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::OwnedHandle;
    use std::path::{Path, PathBuf};

    use super::l9::{FILE_DIRECTORY_FILE, FILE_OPEN, info_von, nt_oeffnen};
    use super::{
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_LIST_DIRECTORY,
        FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, Ordner, READ_CONTROL, SYNCHRONIZE,
        eigene_sid, liste_nur_eigen, sicherheit_lesen,
    };
    use crate::fehler::StartFehler;

    const FILE_TRAVERSE: u32 = 0x0020;
    /// The folder of F1 below `<LocalAppData>` (contract `start`, step 3, Fortschreibung 01.12.2026).
    pub(super) const F1: &str = r"agent-workbench\gespraeche";
    /// The folder of the person under `%ProgramData%` and the file in it, as `lauf` reads it (contract `start`, step 3; the constant
    /// `ORDNER_WINDOWS` of `crates/lauf/src/konfig_form.rs`, which this crate does not depend on).
    const EBENE: &str = "agent-workbench";
    const PERSONEN: &str = r"agent-workbench\lauf";
    const DATEI: &str = "lauf.json";
    /// The bound of `lauf.json`, the same as in `lauf` (65 536 bytes).
    pub(super) const LAUFKONFIG_MAX: u64 = 65_536;

    pub(super) const F1_FEHLT: &str = "Ort der Gespraeche nicht bestimmbar";
    pub(super) const FEHLT: &str = "lauf.json fehlt";
    pub(super) const UNSICHER: &str = "lauf.json nicht lesbar oder unsicher";
    pub(super) const ZU_GROSS: &str = "lauf.json zu gross";
    pub(super) const KAPUTT: &str = "lauf.json kein JSON-Objekt";
    pub(super) const OHNE: &str = "lauf.json ohne gespraeche";
    pub(super) const ABWEICHEND: &str = "Ort der Gespraeche weicht ab";

    /// The line of exit code 2: the fixed reason, never a path.
    pub(super) fn zeile(grund: &'static str) -> StartFehler {
        StartFehler::neu(2, &format!("lauf.gespraeche: {grund}"))
    }

    /// The bytes of `datei`, read up to one byte over [`LAUFKONFIG_MAX`]: more than that is [`ZU_GROSS`].
    fn begrenzt(datei: File) -> Result<Vec<u8>, &'static str> {
        let mut roh = Vec::new();
        datei
            .take(LAUFKONFIG_MAX + 1)
            .read_to_end(&mut roh)
            .map_err(|_| UNSICHER)?;
        if u64::try_from(roh.len()).unwrap_or(u64::MAX) > LAUFKONFIG_MAX {
            return Err(ZU_GROSS);
        }
        Ok(roh)
    }

    /// The delivered way, the one of `lauf` in step 3: the level `%ProgramData%\agent-workbench` (`winsys::eltern_oeffnen`), the folder
    /// of the person and `lauf.json` (`winsys::verwaltet_oeffnen`, the own SID reads), each held until the file is read.
    pub(super) fn laufkonfig_lesen() -> Result<Vec<u8>, &'static str> {
        let fehler = |f: winsys::Fehler| {
            if f == winsys::Fehler::Fehlt {
                FEHLT
            } else {
                UNSICHER
            }
        };
        let basis = winsys::programmdaten().map_err(|_| UNSICHER)?;
        let sid = winsys::eigene_sid().map_err(|_| UNSICHER)?;
        let _ebene = winsys::eltern_oeffnen(&basis.join(EBENE)).map_err(fehler)?;
        let ordner: PathBuf = basis.join(PERSONEN).join(sid.text());
        let _person =
            winsys::verwaltet_oeffnen(&ordner, winsys::Art::Ordner, &sid).map_err(fehler)?;
        let datei = winsys::verwaltet_oeffnen(&ordner.join(DATEI), winsys::Art::Datei, &sid)
            .map_err(fehler)?;
        begrenzt(datei)
    }

    /// The test aid `lauf.laufkonfig` (test mode only): the named file, without the check of owner and list.
    pub(super) fn pruefdatei_lesen(datei: &Path) -> Result<Vec<u8>, &'static str> {
        match File::open(datei) {
            Ok(f) => begrenzt(f),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Err(FEHLT),
            Err(_) => Err(UNSICHER),
        }
    }

    /// The rule of OPEN 33: `wert` (the start file, a path `/...` on the drive of the process) and `gespraeche` of `roh` (`lauf.json`)
    /// name the folder `f1`, compared by the upper-case table of the system (`winsys::pfad_gleich_ordinal`).
    pub(super) fn ort_urteil(wert: &str, roh: &[u8], f1: &Path) -> Result<(), &'static str> {
        let json: serde_json::Value = serde_json::from_slice(roh).map_err(|_| KAPUTT)?;
        let karte = json.as_object().ok_or(KAPUTT)?;
        let aus_lauf = karte
            .get("gespraeche")
            .and_then(serde_json::Value::as_str)
            .ok_or(OHNE)?;
        let f1 = f1.to_str().ok_or(F1_FEHLT)?;
        let start = std::path::absolute(Path::new(wert)).map_err(|_| ABWEICHEND)?;
        let start = start.to_str().ok_or(ABWEICHEND)?;
        if winsys::pfad_gleich_ordinal(aus_lauf, f1) && winsys::pfad_gleich_ordinal(start, f1) {
            Ok(())
        } else {
            Err(ABWEICHEND)
        }
    }

    /// The folder `wurzel`, opened once by its path without following a reparse point at its last member and without
    /// `FILE_SHARE_DELETE`, then again relative to that handle without backup intent (the list decides, never a privilege), and held.
    /// Owner the own SID and [`liste_nur_eigen`] (the counterpart of 0700; it takes the list of `winsys::eigen_anlegen`: protected, one
    /// entry `FILE_ALL_ACCESS` of the own SID, `(OI)(CI)`). `None`: a folder of the path is missing.
    fn halten(wurzel: &Path) -> Result<Option<Ordner>, &'static str> {
        let erst: OwnedHandle = match OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES | SYNCHRONIZE)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(wurzel)
        {
            Ok(f) => f.into(),
            Err(e) if matches!(e.raw_os_error(), Some(2 | 3)) => return Ok(None),
            Err(_) => return Err("oeffnen"),
        };
        let info = info_von(&erst).ok_or("oeffnen")?;
        if info.reparse() || !info.ordner() {
            return Err("gespraeche_unsicher");
        }
        let zweit = nt_oeffnen(
            &erst,
            &[],
            READ_CONTROL | FILE_LIST_DIRECTORY | FILE_TRAVERSE | FILE_READ_ATTRIBUTES,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            FILE_OPEN,
            FILE_DIRECTORY_FILE,
            None,
        )
        .map_err(|_| "oeffnen")?;
        let griff = File::from(zweit);
        let eigen = eigene_sid().map_err(|_| "oeffnen")?;
        let s = sicherheit_lesen(&griff).map_err(|_| "oeffnen")?;
        if s.besitzer.as_deref() != Some(eigen.as_slice()) || !liste_nur_eigen(&s, &eigen) {
            return Err("gespraeche_unsicher");
        }
        Ok(Some(Ordner {
            _griff: griff,
            pfad: wurzel.to_path_buf(),
        }))
    }

    /// DI-E4 points 4 and 5 under Windows: the folder is held by [`halten`]; every name goes through
    /// `crate::loeschen::sitzung_entfernen` (only `s-<digits>`, a link or a junction removed itself, never followed); afterwards no name
    /// may have an entry (`symlink_metadata`, only `NotFound` counts as gone). A name that is no single plain name stays `rest` without
    /// a look.
    pub(super) fn entfernen(wurzel: &Path, namen: &[String]) -> Result<(), &'static str> {
        let Some(ordner) = halten(wurzel)? else {
            return Ok(());
        };
        for name in namen {
            crate::loeschen::sitzung_entfernen(&ordner, name);
        }
        let rest = namen.iter().any(|name| {
            !crate::loeschen::name_gut(name)
                || !matches!(
                    std::fs::symlink_metadata(ordner.pfad().join(name)),
                    Err(e) if e.kind() == io::ErrorKind::NotFound
                )
        });
        if rest { Err("rest") } else { Ok(()) }
    }

    #[cfg(test)]
    mod tests {
        use std::ffi::OsStr;
        use std::fs;
        use std::os::windows::fs::{OpenOptionsExt, symlink_dir, symlink_file};
        use std::path::{Path, PathBuf};
        use std::process::Command;

        use serde_json::json;

        use super::super::{
            ACCESS_ALLOWED_ACE_TYPE, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
            FILE_SHARE_READ, FILE_SHARE_WRITE, READ_CONTROL, eigene_sid, liste_nur_eigen,
            ordner_anlegen, ordner_anlegen_eigen, ordner_oeffnen, sicherheit_lesen,
        };
        use super::*;

        fn wegwerf(name: &str) -> PathBuf {
            let p = std::env::temp_dir().join(format!("wbd-gs-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&p);
            fs::create_dir_all(&p).expect("folder");
            p
        }

        fn befehl(programm: &str, a: &[&OsStr]) -> bool {
            Command::new(programm)
                .args(a)
                .output()
                .is_ok_and(|x| x.status.success())
        }

        fn icacls(p: &Path, a: &[&str]) {
            let mut v: Vec<&OsStr> = vec![p.as_os_str()];
            v.extend(a.iter().map(OsStr::new));
            assert!(befehl("icacls", &v), "icacls {a:?}");
        }

        fn junction(link: &Path, ziel: &Path) {
            let a = [
                OsStr::new("/c"),
                OsStr::new("mklink"),
                OsStr::new("/J"),
                link.as_os_str(),
                ziel.as_os_str(),
            ];
            assert!(befehl("cmd", &a), "mklink /J");
        }

        fn text(p: &Path) -> String {
            p.to_str().expect("utf8").to_owned()
        }

        fn namen(n: &[&str]) -> Vec<String> {
            n.iter().map(|x| (*x).to_owned()).collect()
        }

        /// A conversation as `lauf` makes it (`winsys::eigen_anlegen`): the folder, `gespraech.json` and `zustand`.
        fn gespraech_wie_lauf(g: &Path, name: &str) {
            let s = g.join(name);
            drop(winsys::eigen_anlegen(&s, winsys::Art::Ordner).expect("folder of lauf"));
            {
                use std::io::Write;
                let mut f = winsys::eigen_anlegen(&s.join("gespraech.json"), winsys::Art::Datei)
                    .expect("file of lauf");
                f.write_all(br#"{"fassung":2}"#).expect("write");
            }
            drop(winsys::eigen_anlegen(&s.join("zustand"), winsys::Art::Ordner).expect("state"));
        }

        /// Seam point 7 (V case): the root `gespraeche` and a conversation made by `winsys::eigen_anlegen` are taken. Measured on the
        /// way: owner and list of such a root are the own SID and one protected entry `FILE_ALL_ACCESS` with `(OI)(CI)`.
        #[test]
        fn die_liste_von_eigen_anlegen_wird_angenommen() {
            let o = wegwerf("naht");
            let g = o.join("gespraeche");
            drop(winsys::eigen_anlegen(&g, winsys::Art::Ordner).expect("root of lauf"));
            let griff = OpenOptions::new()
                .access_mode(READ_CONTROL)
                .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
                .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
                .open(&g)
                .expect("open");
            let s = sicherheit_lesen(&griff).expect("list");
            drop(griff);
            let eigen = eigene_sid().expect("sid");
            assert_eq!(
                s.besitzer.as_deref(),
                Some(eigen.as_slice()),
                "owner the own SID"
            );
            assert!(s.geschuetzt, "protected");
            let l = s.eintraege.expect("a list");
            assert_eq!(l.len(), 1, "one entry");
            assert_eq!(l[0].typ, ACCESS_ALLOWED_ACE_TYPE);
            assert_eq!(l[0].sid.as_deref(), Some(eigen.as_slice()));
            assert_eq!(l[0].maske, 0x001F_01FF, "mapped full access");
            assert_eq!(l[0].flags & 0x3, 0x3, "(OI)(CI)");
            gespraech_wie_lauf(&g, "s-1");
            gespraech_wie_lauf(&g, "s-2");
            assert_eq!(entfernen(&g, &namen(&["s-1", "s-7"])), Ok(()));
            assert!(!g.join("s-1").exists());
            assert!(
                g.join("s-2").join("gespraech.json").exists(),
                "another conversation stays"
            );
            let _ = fs::remove_dir_all(&o);
        }

        /// The named conversations go with everything in them; a link or junction inside is removed itself and its target outside
        /// stays; another entry stays; a missing entry is no error.
        #[test]
        fn entfernt_nur_die_genannten_und_folgt_keinem_verweis() {
            let o = wegwerf("gut");
            let g = o.join("g");
            ordner_anlegen_eigen(&g).expect("root");
            fs::create_dir_all(o.join("aussen")).expect("dir");
            fs::write(o.join("aussen").join("a.txt"), b"a").expect("file");
            for s in ["s-1", "s-2", "s-9"] {
                fs::create_dir_all(g.join(s).join("tief").join("er")).expect("dir");
                fs::write(g.join(s).join("tief").join("er").join("x"), b"x").expect("file");
                symlink_dir(o.join("aussen"), g.join(s).join("ordner")).expect("link");
                symlink_file(o.join("aussen").join("a.txt"), g.join(s).join("datei"))
                    .expect("link");
                junction(&g.join(s).join("verbindung"), &o.join("aussen"));
            }
            // a conversation that is itself a link and one that is a junction: the entry goes, the target stays
            symlink_dir(o.join("aussen"), g.join("s-3")).expect("link");
            junction(&g.join("s-4"), &o.join("aussen"));
            assert_eq!(
                entfernen(&g, &namen(&["s-1", "s-2", "s-3", "s-4", "s-5"])),
                Ok(())
            );
            let mut da: Vec<String> = fs::read_dir(&g)
                .expect("dir")
                .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
                .collect();
            da.sort();
            assert_eq!(da, ["s-9"]);
            assert_eq!(
                fs::read(o.join("aussen").join("a.txt")).expect("target"),
                b"a"
            );
            let _ = fs::remove_dir_all(&o);
        }

        /// A missing folder is no error; a link, a junction and a file as the folder, another owner, a list open for `Users`, a list
        /// that is not protected give `gespraeche_unsicher`; a name that the removal refuses stays and is `rest`.
        #[test]
        fn die_gruende() {
            let o = wegwerf("gruende");
            let g = o.join("g");
            assert_eq!(entfernen(&g, &namen(&["s-1"])), Ok(()));
            assert_eq!(
                entfernen(&o.join("fehlt").join("g"), &namen(&["s-1"])),
                Ok(())
            );
            ordner_anlegen_eigen(&g).expect("root");
            fs::create_dir(g.join("s-1")).expect("dir");
            symlink_dir(&g, o.join("link")).expect("link");
            junction(&o.join("verbindung"), &g);
            fs::write(o.join("datei"), b"x").expect("file");
            for falsch in ["link", "verbindung", "datei"] {
                assert_eq!(
                    entfernen(&o.join(falsch), &namen(&["s-1"])),
                    Err("gespraeche_unsicher"),
                    "{falsch}"
                );
            }
            assert!(g.join("s-1").exists(), "nothing was removed");
            // the link and the junction with the list of `eigen_anlegen` and the own SID as owner: only the reparse check holds them
            let sid = format!("*{}", winsys::eigene_sid().expect("sid").text());
            let eigen = eigene_sid().expect("sid");
            for verweis in ["link", "verbindung"] {
                let v = o.join(verweis);
                icacls(&v, &["/L", "/setowner", &sid]);
                icacls(
                    &v,
                    &[
                        "/L",
                        "/inheritance:r",
                        "/grant:r",
                        &format!("{sid}:(OI)(CI)(F)"),
                    ],
                );
                let griff = OpenOptions::new()
                    .access_mode(READ_CONTROL)
                    .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
                    .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
                    .open(&v)
                    .expect("open the reparse point itself");
                let s = sicherheit_lesen(&griff).expect("list");
                drop(griff);
                assert_eq!(
                    s.besitzer.as_deref(),
                    Some(eigen.as_slice()),
                    "{verweis}: owner"
                );
                assert!(
                    liste_nur_eigen(&s, &eigen),
                    "{verweis}: the list of eigen_anlegen"
                );
                assert_eq!(
                    entfernen(&v, &namen(&["s-1"])),
                    Err("gespraeche_unsicher"),
                    "{verweis} with a good list"
                );
            }
            assert!(g.join("s-1").exists(), "nothing was removed in the target");
            // a list open for others (the counterpart of 0750 and 0755) and a list that takes entries from above
            for (a, zurueck) in [
                (
                    &["/grant", "*S-1-5-32-545:(RX)"][..],
                    &["/remove:g", "*S-1-5-32-545"][..],
                ),
                (
                    &["/grant", "*S-1-1-0:(R)"][..],
                    &["/remove:g", "*S-1-1-0"][..],
                ),
                (&["/inheritance:e"][..], &["/inheritance:r"][..]),
            ] {
                icacls(&g, a);
                assert_eq!(
                    entfernen(&g, &namen(&["s-1"])),
                    Err("gespraeche_unsicher"),
                    "{a:?}"
                );
                icacls(&g, zurueck);
            }
            assert!(g.join("s-1").exists(), "nothing was removed");
            // a name that is no conversation stays and is `rest`, the good name goes all the same; `..\x` looks nowhere
            fs::create_dir(g.join("x")).expect("dir");
            fs::create_dir(o.join("x")).expect("dir outside");
            assert_eq!(entfernen(&g, &namen(&["s-1", "x"])), Err("rest"));
            assert!(!g.join("s-1").exists());
            assert!(g.join("x").exists());
            assert_eq!(entfernen(&g, &namen(&[r"..\x", "../x"])), Err("rest"));
            assert!(o.join("x").exists(), "nothing outside was removed");
            assert_eq!(entfernen(&g, &namen(&[])), Ok(()));
            // another owner (the administrators; the elevated account of the VM sets it) last, the owner of the test folder
            icacls(&g, &["/setowner", "*S-1-5-32-544"]);
            assert_eq!(entfernen(&g, &namen(&["s-1"])), Err("gespraeche_unsicher"));
            let _ = fs::remove_dir_all(&o);
        }

        /// The same for the way of the service (`super::super::gespraeche_entfernen`, by the text of `lauf.gespraeche`).
        #[test]
        fn der_weg_des_dienstes() {
            let o = wegwerf("weg");
            let g = o.join("gespraeche");
            drop(winsys::eigen_anlegen(&g, winsys::Art::Ordner).expect("root of lauf"));
            gespraech_wie_lauf(&g, "s-1");
            assert_eq!(
                super::super::gespraeche_entfernen(&text(&g), &namen(&["s-1"])),
                Ok(())
            );
            assert!(!g.join("s-1").exists());
            let _ = fs::remove_dir_all(&o);
        }

        /// Stelle 5 (DI-L3 point 2): the start file of a continued session carries `fortsetzung_von`, byte for byte what
        /// `startdatei_inhalt` gives; a new start carries `null`; a request of version 1 with an old key makes nothing.
        #[test]
        fn die_startdatei_eines_fortsetzens_nennt_die_alte_sitzung() {
            let o = wegwerf("fortsetzen").join("ordner");
            ordner_anlegen_eigen(&o).expect("folder");
            let wurzel = ordner_oeffnen(&o, 0).expect("held");
            let zwei = crate::starten::start_form(&json!({"fassung": 2, "harness": "claude", "modell": "m",
                "route": "cloud-beispiel", "kunde": "k-beispiel", "arbeitsordner": "C:\\Windows", "effort": "high", "name": "Haupt"}))
            .expect("valid");
            let (dir, datei) = ordner_anlegen(&o, &wurzel, "s-2", &zwei, None, Some("s-1"), None)
                .expect("created");
            assert_eq!(dir, o.join("s-2"));
            let roh = fs::read(&datei).expect("read");
            assert_eq!(
                Some(roh.clone()),
                crate::starten::startdatei_inhalt(&zwei, "s-2", None, Some("s-1"))
            );
            let gelesen = start::lesen_datei(&roh).expect("start file");
            assert_eq!(gelesen.sitzung(), "s-2");
            assert_eq!(gelesen.fortsetzung_von(), Some("s-1"));
            let (_, neu) =
                ordner_anlegen(&o, &wurzel, "s-3", &zwei, None, None, None).expect("created");
            let gelesen = start::lesen_datei(&fs::read(&neu).expect("read")).expect("start file");
            assert_eq!(gelesen.fortsetzung_von(), None);
            let eins = crate::starten::start_form(
                &json!({"fassung": 1, "harness": "claude", "modell": "m",
                "route": "cloud-beispiel", "kunde": null, "arbeitsordner": "C:\\Windows"}),
            )
            .expect("valid");
            assert!(ordner_anlegen(&o, &wurzel, "s-4", &eins, None, Some("s-1"), None).is_err());
            assert!(!o.join("s-4").exists(), "nothing was made");
            assert!(ordner_anlegen(&o, &wurzel, "s-5", &eins, None, None, None).is_ok());
            drop(wurzel);
            let _ = fs::remove_dir_all(o.parent().expect("parent"));
        }

        fn f1() -> PathBuf {
            winsys::lokale_appdaten().expect("LocalAppData").join(F1)
        }

        /// The form of the start file (`/...`, no drive) of a path of Windows.
        fn startform(p: &Path) -> String {
            let t = text(p).replace('\\', "/");
            t.split_once(':').map_or(t.clone(), |(_, r)| r.to_owned())
        }

        fn startdatei(
            gespraeche: Option<&str>,
            laufkonfig: Option<&str>,
            pruefmodus: bool,
        ) -> crate::startdatei::Startdatei {
            let mut lauf = json!({"programm": "/p", "einstellungen": "/e", "groesse": [80, 24],
                "env": {"LC_ALL": "C.UTF-8", "PATH": "/usr/bin:/bin", "TERM": "xterm-256color"}});
            if let Some(g) = gespraeche {
                lauf["gespraeche"] = json!(g);
            }
            if let Some(k) = laufkonfig {
                lauf["laufkonfig"] = json!(k);
            }
            crate::startdatei::pruefen(&json!({
                "socket": {"ordner": "/tmp/x"},
                "betrachter": {"person": "a", "raum": "r", "ansicht": "fenster"},
                "anfang": {"personen": {"a": {}}},
                "lauf": lauf,
                "pruefmodus": pruefmodus
            }))
            .expect("start file")
        }

        /// Removes the level of the package under `%ProgramData%` when the test ends, also after a failed assertion.
        struct EbeneWeg(PathBuf);

        impl Drop for EbeneWeg {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }

        /// The delivered way of `lauf.json` (finding of the review): `%ProgramData%\agent-workbench\lauf\<SID>\lauf.json` as the package
        /// lays it out (owner the administrators, protected lists without inherited entries, the person only reads), then the three
        /// situations "foreign owner", "too large" and "missing". Only on a throw-away system with an elevated account (the VM): a level
        /// that is already there belongs to an installed product, the test is then red and touches nothing.
        #[test]
        fn der_ausgelieferte_weg_von_lauf_json() {
            let basis = winsys::programmdaten().expect("ProgramData");
            let ebene = basis.join(EBENE);
            assert!(
                !ebene.exists(),
                "{} is there already: no throw-away system",
                ebene.display()
            );
            let _weg = EbeneWeg(ebene.clone());
            let sid = winsys::eigene_sid().expect("sid").text();
            let person = basis.join(PERSONEN).join(&sid);
            fs::create_dir_all(&person).expect("folders");
            let datei = person.join(DATEI);
            let inhalt = json!({"gespraeche": text(&f1())}).to_string();
            fs::write(&datei, &inhalt).expect("write");
            let (adm, sys, ich) = ("*S-1-5-32-544", "*S-1-5-18", format!("*{sid}"));
            for (p, vererbung, recht) in [
                (&ebene, "(OI)(CI)", "RX"),
                (&person, "", "RX"),
                (&datei, "", "R"),
            ] {
                icacls(
                    p,
                    &[
                        "/inheritance:r",
                        "/grant:r",
                        &format!("{adm}:{vererbung}(F)"),
                        &format!("{sys}:{vererbung}(F)"),
                        &format!("{ich}:{vererbung}({recht})"),
                    ],
                );
                icacls(p, &["/setowner", adm]);
            }
            assert_eq!(laufkonfig_lesen(), Ok(inhalt.into_bytes()), "the hit");
            icacls(&datei, &["/setowner", &ich]);
            assert_eq!(laufkonfig_lesen(), Err(UNSICHER), "foreign owner");
            icacls(&datei, &["/setowner", adm]);
            fs::write(&datei, vec![b' '; 65_537]).expect("write");
            assert_eq!(laufkonfig_lesen(), Err(ZU_GROSS), "too large");
            fs::remove_file(&datei).expect("remove");
            assert_eq!(laufkonfig_lesen(), Err(FEHLT), "missing");
        }

        /// OPEN 33 through the start (finding of the review): `Dienst::neu_mit` refuses a folder other than F1 with exit code 2 and the
        /// fixed line, before the socket exists; `lauf.json` names F1. Without the call in `dienst.rs`, or after the socket, this is red.
        #[test]
        fn der_dienst_startet_nicht_mit_einem_anderen_ort() {
            let o = wegwerf("start");
            let sock = o.join("sock");
            ordner_anlegen_eigen(&sock).expect("socket folder");
            let datei = o.join("lauf.json");
            fs::write(&datei, json!({"gespraeche": text(&f1())}).to_string()).expect("write");
            let start = json!({
                "socket": {"ordner": startform(&sock)},
                "betrachter": {"person": "a", "raum": "r", "ansicht": "fenster"},
                "anfang": {"personen": {"a": {}}},
                "lauf": {"programm": "/p", "einstellungen": "/e", "groesse": [80, 24],
                    "env": {"LC_ALL": "C.UTF-8", "PATH": "/usr/bin:/bin", "TERM": "xterm-256color"},
                    "gespraeche": startform(&o.join("gespraeche")), "laufkonfig": startform(&datei)},
                "pruefmodus": true
            });
            let cfg = crate::startdatei::pruefen(&start).expect("start file");
            let fehler = crate::dienst::Dienst::neu_mit(cfg, &crate::Optionen::default())
                .err()
                .expect("refused");
            assert_eq!(
                (fehler.code, fehler.text.as_str()),
                (2, "lauf.gespraeche: Ort der Gespraeche weicht ab")
            );
            assert!(
                fs::read_dir(&sock).expect("folder").next().is_none(),
                "no socket, nothing in the folder"
            );
            let _ = fs::remove_dir_all(&o);
        }

        /// OPEN 33: the case of equality and its counter cases. Each refusal is exit code 2 with a fixed line without a path.
        #[test]
        fn der_ort_der_gespraeche_ist_der_von_lauf_json_und_f1() {
            let o = wegwerf("ort");
            let f1 = f1();
            let gut = startform(&f1);
            let datei = o.join("lauf.json");
            let schreiben =
                |wert: &serde_json::Value| fs::write(&datei, wert.to_string()).expect("write");
            let pruefe = |g: Option<&str>| {
                super::super::gespraeche_ort_pruefen(&startdatei(g, Some(&startform(&datei)), true))
            };
            let zeile = |grund: &str| -> Result<(), StartFehler> {
                Err(StartFehler::neu(2, &format!("lauf.gespraeche: {grund}")))
            };
            // the case: all three name the folder of F1 (also in other case)
            schreiben(&json!({"gespraeche": text(&f1), "fassung": 2}));
            assert_eq!(pruefe(Some(&gut)), Ok(()));
            assert_eq!(pruefe(Some(&gut.to_uppercase())), Ok(()));
            // without `lauf.gespraeche` nothing is read: a missing file is no error
            fs::remove_file(&datei).expect("remove");
            assert_eq!(pruefe(None), Ok(()));
            // the three situations: no file, a file over 65 536 bytes, no key `gespraeche`
            assert_eq!(pruefe(Some(&gut)), zeile(FEHLT));
            fs::write(&datei, vec![b' '; 65_537]).expect("write");
            assert_eq!(pruefe(Some(&gut)), zeile(ZU_GROSS));
            fs::write(&datei, vec![b' '; 65_536]).expect("write");
            assert_eq!(
                pruefe(Some(&gut)),
                zeile(KAPUTT),
                "65 536 bytes are read whole"
            );
            schreiben(&json!({"zustand": text(&f1)}));
            assert_eq!(pruefe(Some(&gut)), zeile(OHNE));
            schreiben(&json!({"gespraeche": 7}));
            assert_eq!(pruefe(Some(&gut)), zeile(OHNE));
            schreiben(&json!(["gespraeche"]));
            assert_eq!(pruefe(Some(&gut)), zeile(KAPUTT));
            // the counter cases: lauf.json names another folder, the start file names another folder, both name the same other one
            let anders = f1.with_file_name("gespraeche2");
            schreiben(&json!({"gespraeche": text(&anders)}));
            assert_eq!(pruefe(Some(&gut)), zeile(ABWEICHEND));
            schreiben(&json!({"gespraeche": text(&f1)}));
            assert_eq!(pruefe(Some(&startform(&anders))), zeile(ABWEICHEND));
            schreiben(&json!({"gespraeche": text(&anders)}));
            assert_eq!(pruefe(Some(&startform(&anders))), zeile(ABWEICHEND));
            let f = pruefe(Some(&startform(&anders))).expect_err("refused");
            assert!(
                !f.text.contains("gespraeche2") && !f.text.contains('\\') && !f.text.contains('/'),
                "no path: {f}"
            );
            let _ = fs::remove_dir_all(&o);
        }
    }
}

/// The channel of the marker against the real system (Nachtrag "Kanal der Marke", `rust/spec/start/marke-kanal.md`, section 5 point 2
/// and the cases W1 to W3 of section 7, as far as they need no agent in the enclosure). `markenkanal` decides on values; here the
/// real handles of Windows go through the same functions the starter calls (`griff_art`, `standardgriffe`, `kanal_lesen`,
/// `erzeugen_mit_kanal`, `einschluss_lauf`). A handle value is reused as soon as it is closed, so every case that closes a handle and
/// asks for it afterwards runs in a child of the test program that has one thread (the cases `*_innen`, started by the cases without
/// that ending). Without the variable [`INNEN`] a case `*_innen` does nothing.
///
/// What stays with the VM (case W1 of section 7): that the agent in the enclosure inherits exactly the read end and no other handle,
/// and that `bInheritHandles` 0 inherits none without the variable. Both need a program in the app container that reports its own
/// handles.
#[cfg(test)]
mod kanal_tests {
    use std::ffi::OsStr;
    use std::process::{Command, Output};

    use super::*;

    /// Names the case that a child of this test program runs; without it a case `*_innen` returns at once.
    const INNEN: &str = "WB_KANALTEST_INNEN";
    /// What the child `starter_innen` expects.
    const FALL: &str = "WB_KANALTEST_FALL";
    /// A handle value of the parent that the child asks about after the run of the starter.
    const WERT: &str = "WB_KANALTEST_WERT";
    /// A program that does not exist, so that `CreateProcessW` fails.
    const KEIN_PROGRAMM: &str = "C:\\wb-kanaltest-kein-ordner\\kein-programm.exe";
    /// The control pipe that does not exist: no step of the cases reaches it.
    const KEINE_PIPE: &str = "\\\\.\\pipe\\wb-kanaltest-keine-pipe";
    /// The line of 69 at the step of the channel.
    const ZEILE_KANAL: &str =
        "lauf.einschluss_fehlt: Einschluss nicht verfuegbar (schritt=8a.kanal)";

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreatePipe(
            lese: *mut *mut c_void,
            schreib: *mut *mut c_void,
            attribute: *const c_void,
            groesse: u32,
        ) -> i32;
        fn WriteFile(
            griff: *mut c_void,
            puffer: *const u8,
            laenge: u32,
            geschrieben: *mut u32,
            ueberlappt: *mut c_void,
        ) -> i32;
    }

    /// An anonymous pipe of the test (`CreatePipe`). The handles are closed on drop, except a read end that was given away.
    struct Rohr {
        lese: *mut c_void,
        schreib: *mut c_void,
    }

    impl Rohr {
        /// A new pipe; with `vererbbar` both handles carry `HANDLE_FLAG_INHERIT`, otherwise neither does.
        fn neu(vererbbar: bool) -> io::Result<Self> {
            let attribute = SicherheitsAttribute {
                laenge: u32::try_from(size_of::<SicherheitsAttribute>()).unwrap_or(0),
                beschreibung: std::ptr::null_mut(),
                erben: i32::from(vererbbar),
            };
            let (mut lese, mut schreib) = (std::ptr::null_mut(), std::ptr::null_mut());
            // SAFETY: `lese` and `schreib` live for the call and receive the two handles; `attribute` has the layout of
            // `SECURITY_ATTRIBUTES` with its length set and lives for the call; a buffer size of 0 is the default.
            let ok = unsafe {
                CreatePipe(
                    &raw mut lese,
                    &raw mut schreib,
                    (&raw const attribute).cast(),
                    0,
                )
            };
            if ok == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(Self { lese, schreib })
        }

        /// The value of the read end; the pipe keeps it open and closes it on drop.
        fn lese_wert(&self) -> usize {
            self.lese.expose_provenance()
        }

        /// The value of the read end; from now on the caller owns the handle and the pipe closes only the write end.
        fn lese_abgeben(&mut self) -> usize {
            std::mem::replace(&mut self.lese, std::ptr::null_mut()).expose_provenance()
        }

        /// One byte into the write end; an error when no read end is left open anywhere (`ERROR_NO_DATA` or `ERROR_BROKEN_PIPE`).
        fn schreiben(&self) -> io::Result<()> {
            let mut geschrieben = 0_u32;
            // SAFETY: `schreib` is the open write end of this pipe (it is closed only on drop); `b"x"` is one readable byte;
            // `geschrieben` lives for the call; the pipe is not overlapped, so the last argument is null.
            let ok = unsafe {
                WriteFile(
                    self.schreib,
                    b"x".as_ptr(),
                    1,
                    &raw mut geschrieben,
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 {
                Err(io::Error::last_os_error())
            } else {
                Ok(())
            }
        }
    }

    impl Drop for Rohr {
        fn drop(&mut self) {
            for griff in [self.lese, self.schreib] {
                if !griff.is_null() {
                    // SAFETY: the handle came from `CreatePipe` and is closed once, here (a given-away read end is null).
                    unsafe { CloseHandle(griff) };
                }
            }
        }
    }

    /// Whether `wert` is an open handle of this process.
    fn offen(wert: usize) -> bool {
        let mut flags = 0_u32;
        // SAFETY: a plain query of the handle table of this process; for a value that is no open handle it fails with
        // `ERROR_INVALID_HANDLE` and touches nothing; `flags` lives for the call.
        unsafe {
            GetHandleInformation(std::ptr::with_exposed_provenance_mut(wert), &raw mut flags) != 0
        }
    }

    /// Whether this process is the child that runs the case `fall` (see [`INNEN`]).
    fn innen(fall: &str) -> bool {
        std::env::var_os(INNEN).is_some_and(|v| v == fall)
    }

    /// The check of the starter ([`markenkanal::pruefen`]) for the handle `wert` of this process, with the real system.
    fn pruefen_echt(wert: usize) -> Result<Kanal, markenkanal::Abgelehnt> {
        markenkanal::pruefen(
            Some(OsStr::new(&wert.to_string())),
            standardgriffe,
            griff_art,
        )
    }

    /// Runs the case `fall` alone in a child of this test program (one filter, one thread). `setzen` and `entfernen` change its
    /// environment; `WB_GATE_KANAL` is removed unless `setzen` names it. The child must pass; the output goes back for the lines it
    /// wrote.
    fn im_kind(fall: &str, setzen: &[(&str, &str)], entfernen: &[&str]) -> Output {
        let modul = module_path!().split_once("::").map_or("", |(_, rest)| rest);
        let mut kind = Command::new(std::env::current_exe().expect("current_exe"));
        kind.args(["--exact", &format!("{modul}::{fall}"), "--test-threads=1"])
            .env(INNEN, fall)
            .env_remove(markenkanal::VARIABLE);
        for name in entfernen {
            kind.env_remove(name);
        }
        for (name, wert) in setzen {
            kind.env(name, wert);
        }
        let aus = kind.output().expect("child");
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&aus.stdout),
            String::from_utf8_lossy(&aus.stderr)
        );
        assert!(aus.status.success(), "{fall}: {text}");
        // the inner case ran, it was not filtered out
        assert!(
            String::from_utf8_lossy(&aus.stdout).contains("1 passed"),
            "{fall}: {text}"
        );
        aus
    }

    /// Section 5 point 2: after a failed `CreateProcessW` the starter closes its copy of the read end. From outside, "closed by the
    /// code" and "closed by the end of the process" cannot be told apart, so the case asks in the same process: the value is no
    /// handle any more, and a write into the pipe breaks because no read end is left anywhere. The counter check is a pipe that
    /// goes through the same call without a channel: it stays open and takes a write.
    #[test]
    fn die_kopie_des_kanals_ist_nach_dem_fehlschlag_geschlossen() {
        im_kind("kopie_innen", &[], &[]);
    }

    #[test]
    fn kopie_innen() {
        if !innen("kopie_innen") {
            return;
        }
        let plattform = eigene_sid().expect("own SID");
        let name = format!("wb.kanaltest.{}", std::process::id());
        let argv = [KEIN_PROGRAMM.to_owned()];
        let versuch =
            |kanal: Kanal| erzeugen_mit_kanal(&argv, (&name, &plattform, true, None), kanal, false);
        let mut rohr = Rohr::neu(true).expect("pipe");
        let wert = rohr.lese_abgeben();
        assert!(offen(wert), "the read end is open before the call");
        let Err(fehler) = versuch(Kanal::Griff(wert)) else {
            panic!("CreateProcessW made a program that does not exist")
        };
        assert!(
            fehler.to_string().starts_with("CreateProcessW: "),
            "the way ended at CreateProcessW, not before: {fehler}"
        );
        assert!(!offen(wert), "the starter closed its copy of the read end");
        assert!(
            rohr.schreiben().is_err(),
            "a copy of the read end is still open"
        );
        // counter check: without a channel the same call closes nothing
        let gegen = Rohr::neu(true).expect("pipe");
        assert!(versuch(Kanal::Keiner).is_err(), "no program, no agent");
        assert!(
            offen(gegen.lese_wert()),
            "a handle that is no channel stays open"
        );
        assert!(
            gegen.schreiben().is_ok(),
            "the pipe without a channel still has its read end"
        );
    }

    /// Section 5 point 2 and section 9 point 8: `griff_art` and `standardgriffe` on real handles. A pipe with `HANDLE_FLAG_INHERIT` is
    /// the channel; a pipe without it is `NichtVererbbar` (step `8a.kanal`, not `8a.erzeugen`); a file is `KeinePipe`; a closed
    /// handle is `KeinGriff`; stdin, stdout and stderr are `Standardgriff` although stdout and stderr are inheritable pipes here.
    #[test]
    fn griffarten_am_echten_system() {
        im_kind("griffarten_innen", &[], &[]);
    }

    #[test]
    fn griffarten_innen() {
        if !innen("griffarten_innen") {
            return;
        }
        // an inheritable pipe is the channel (the counter check of the next cases)
        let mut erbbar = Rohr::neu(true).expect("pipe");
        let wert = erbbar.lese_wert();
        assert_eq!(griff_art(wert), markenkanal::Art::Pipe { vererbbar: true });
        assert_eq!(pruefen_echt(wert), Ok(Kanal::Griff(wert)));
        // a pipe without `HANDLE_FLAG_INHERIT` ends at the step of the channel
        let nicht = Rohr::neu(false).expect("pipe");
        let wert = nicht.lese_wert();
        assert_eq!(griff_art(wert), markenkanal::Art::Pipe { vererbbar: false });
        assert_eq!(
            pruefen_echt(wert),
            Err(markenkanal::Abgelehnt::NichtVererbbar)
        );
        // a file is open but no pipe
        let datei = File::open(std::env::current_exe().expect("current_exe")).expect("file");
        let wert = datei.as_raw_handle().expose_provenance();
        assert_eq!(griff_art(wert), markenkanal::Art::Andere);
        assert_eq!(pruefen_echt(wert), Err(markenkanal::Abgelehnt::KeinePipe));
        // a closed handle is no handle of the starter
        let wert = erbbar.lese_abgeben();
        // SAFETY: the read end of the pipe above, given away by `lese_abgeben`, closed once, here.
        let geschlossen = unsafe { CloseHandle(std::ptr::with_exposed_provenance_mut(wert)) };
        assert_ne!(geschlossen, 0);
        assert_eq!(griff_art(wert), markenkanal::Art::Ungueltig);
        assert_eq!(pruefen_echt(wert), Err(markenkanal::Abgelehnt::KeinGriff));
        // the standard handles are the ones of the parameters of the process, and none of them passes as the channel
        let standard = standardgriffe();
        assert_eq!(
            standard,
            [
                io::stdin().as_raw_handle().expose_provenance(),
                io::stdout().as_raw_handle().expose_provenance(),
                io::stderr().as_raw_handle().expose_provenance(),
            ]
        );
        for (nr, griff) in standard.into_iter().enumerate() {
            assert!(
                griff != 0 && griff != usize::MAX && griff % 4 == 0,
                "the child has a standard handle {nr}: {griff}"
            );
            assert_eq!(
                pruefen_echt(griff),
                Err(markenkanal::Abgelehnt::Standardgriff),
                "standard handle {nr}"
            );
        }
    }

    /// Cases W2 and W3 of section 7 at `einschluss_lauf`, the way the starter takes them: each wrong `WB_GATE_KANAL` ends with 69 and
    /// the line of `8a.kanal` (the case `starter_innen` with `abgelehnt`). The counter checks: a pipe of the starter passes the
    /// step, the way goes on to `CreateProcessW` (`8a.erzeugen`, the program does not exist) and the starter closed its copy; and
    /// without the variable the way goes on to the same step, with a handle that the variable does not name still open.
    #[test]
    fn der_starter_nimmt_nur_eine_pipe_als_kanal() {
        for falsch in ["abc", "0", "85", "012", "-4", "4294967292", " 4"] {
            let aus = im_kind(
                "starter_innen",
                &[(FALL, "abgelehnt"), (markenkanal::VARIABLE, falsch)],
                &[WERT],
            );
            let text = String::from_utf8_lossy(&aus.stderr);
            assert!(
                text.contains(ZEILE_KANAL),
                "WB_GATE_KANAL={falsch:?}: {text}"
            );
        }
        let rohr = Rohr::neu(true).expect("pipe");
        let wert = rohr.lese_wert().to_string();
        let aus = im_kind(
            "starter_innen",
            &[
                (FALL, "kanal_zu"),
                (markenkanal::VARIABLE, &wert),
                (WERT, &wert),
            ],
            &[],
        );
        let text = String::from_utf8_lossy(&aus.stderr);
        assert!(
            text.contains("(schritt=8a.erzeugen"),
            "a pipe goes past the step of the channel: {text}"
        );
        assert!(!text.contains("schritt=8a.kanal"), "{text}");
        let aus = im_kind(
            "starter_innen",
            &[(FALL, "ohne_variable"), (WERT, &wert)],
            &[],
        );
        let text = String::from_utf8_lossy(&aus.stderr);
        assert!(
            text.contains("(schritt=8a.erzeugen"),
            "without the variable the way goes on: {text}"
        );
        assert!(!text.contains("schritt=8a.kanal"), "{text}");
    }

    #[test]
    fn starter_innen() {
        if !innen("starter_innen") {
            return;
        }
        let fall = std::env::var(FALL).expect("the case");
        let kennung = std::process::id();
        let lauf = StarterLauf {
            appcontainer: format!("wb.kanaltest.{kennung}"),
            ordner: "C:/wb-kanaltest".to_owned(),
            sitzung: format!("kanaltest{kennung}"),
            ports: Vec::new(),
        };
        let schalter = Schalter {
            pipe: Some(KEINE_PIPE.to_owned()),
            ..Schalter::default()
        };
        let code = einschluss_lauf(&lauf, &[KEIN_PROGRAMM.to_owned()], &schalter);
        assert_eq!(code, EINSCHLUSS_FEHLT, "{fall}");
        let wert = || {
            std::env::var(WERT)
                .expect("the value")
                .parse::<usize>()
                .expect("a number")
        };
        match fall.as_str() {
            "abgelehnt" => {}
            "kanal_zu" => assert!(!offen(wert()), "the starter closed its copy"),
            "ohne_variable" => assert!(
                offen(wert()),
                "the starter closed a handle it was not given"
            ),
            _ => panic!("unknown case {fall}"),
        }
    }
}
