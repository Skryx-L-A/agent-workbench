//! Windows: the service frame, the pipe and the configuration of a service (contract `windows-einschluss`, section
//! "Dienstrahmen"). Every `unsafe` of the crate stands here; every block names what it relies on. The values of the declarations
//! below are the values of the Windows SDK (`winsvc.h`, `winbase.h`, `winnt.h`, `winerror.h`, `sddl.h`).
//!
//! Rules of the module: every handle goes into an [`OwnedHandle`] at once, except the stop event, which lives until the end of
//! the process (the handler of the service control manager may use it at any time); every memory from `LocalAlloc` of the
//! system is freed with `LocalFree` in the function that got it, or by [`Beschreibung`]; every [`Ueberlappt`] lives on the stack
//! of one function and is waited for before the function returns, also after `CancelIoEx`; every handle of the service control
//! manager goes into a [`Steuergriff`] at once.
//!
//! - The frame ([`starten`]): `StartServiceCtrlDispatcherW` with one service, a handler for stop and shutdown, the states
//!   `START_PENDING`, `RUNNING`, `STOP_PENDING` and `STOPPED` ([`crate::zustand`]). The exit code of the service is the Win32 code
//!   of the error that ended it (for example 5 when the name of the pipe was taken before the start), otherwise 0.
//! - The check ([`Dienst::pruefen`]): before the stop event and the pipe; red ends the service with
//!   `ERROR_SERVICE_SPECIFIC_ERROR` and the code of the check, the program with that code as its exit code.
//! - The pipe ([`Server`]): the first instance with `FILE_FLAG_FIRST_PIPE_INSTANCE`, each further one without it, all with the
//!   access list of [`Dienst::sddl`]. One thread per connection; the next instance exists before a connection is handed on, so
//!   the name never disappears while the service runs. Right after the connection the frame reads the session id of the client
//!   (`GetNamedPipeClientSessionId`, no impersonation) and asks [`Dienst::zulassen`]; a connection it refuses is closed at once,
//!   without an answer. Every wait of a connection ([`WinVerbindung`]: read, write) ends at its deadline or at the stop event
//!   that [`Server::laufen`] got (in the service the one of [`stop_ereignis`]).
//! - The configuration ([`rechte_setzen`], [`wiederanlauf_setzen`]): `ChangeServiceConfig2W` with the values of
//!   [`crate::konfig`]; [`wiederanlauf_lesen`] reads the restart back (`QueryServiceConfig2W`).
//! - The read of one service ([`dienst_lesen`]): state (`QueryServiceStatusEx`) and account (`QueryServiceConfigW`) of a service,
//!   opened with `SERVICE_QUERY_STATUS | SERVICE_QUERY_CONFIG` only, for `wb pruefen`. The answers go to [`crate::dienstlage`].

use std::ffi::c_void;
use std::io::{self, Write as _};
use std::marker::PhantomData;
use std::os::windows::io::{AsRawHandle, BorrowedHandle, FromRawHandle, OwnedHandle};
use std::process::ExitCode;
use std::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
use std::time::Instant;

use crate::dienstlage::{self, DienstLage, KONFIG_PUFFER, STATUS_WOERTER};
use crate::ereignis::Ereignistyp;
use crate::verbindung::{Aufrufer, Lesen, OhneAufrufer, Verbindung};
use crate::zustand::{
    ERROR_SERVICE_SPECIFIC_ERROR, NO_ERROR, Programmende, SERVICE_RUNNING, SERVICE_START_PENDING,
    SERVICE_STOP_PENDING, SERVICE_STOPPED, START_WARTEN_MS, STOP_WARTEN_MS, Status, Steuerung,
    Verlauf,
};
use crate::{Startfehler, konfig, pipe, zustand};

type Handle = *mut c_void;

/// `SERVICE_TABLE_ENTRYW`.
#[repr(C)]
struct DienstEintrag {
    name: *mut u16,
    haupt: Option<unsafe extern "system" fn(u32, *mut *mut u16)>,
}

/// `SECURITY_ATTRIBUTES`.
#[repr(C)]
struct Sicherheitsattribute {
    laenge: u32,
    beschreibung: *mut c_void,
    erben: i32,
}

/// `OVERLAPPED` (32 bytes on 64 bit; the union of `Offset`/`OffsetHigh` and `Pointer` as two numbers).
#[repr(C)]
struct Ueberlappt {
    intern: usize,
    intern_hoch: usize,
    versatz: u32,
    versatz_hoch: u32,
    ereignis: Handle,
}

impl Ueberlappt {
    fn neu(ereignis: Handle) -> Self {
        Self {
            intern: 0,
            intern_hoch: 0,
            versatz: 0,
            versatz_hoch: 0,
            ereignis,
        }
    }
}

/// `SERVICE_REQUIRED_PRIVILEGES_INFOW`.
#[repr(C)]
struct RechteInfo {
    liste: *mut u16,
}

/// `SERVICE_FAILURE_ACTIONSW`.
#[repr(C)]
struct Fehleraktionen {
    ruecksetzen_s: u32,
    neustart_text: *mut u16,
    befehl: *mut u16,
    anzahl: u32,
    aktionen: *mut konfig::Aktion,
}

/// `SERVICE_FAILURE_ACTIONS_FLAG`.
#[repr(C)]
struct AktionsSchalter {
    auch_ohne_absturz: i32,
}

/// `LPHANDLER_FUNCTION_EX`.
type SteuerFn = unsafe extern "system" fn(u32, u32, *mut c_void, *mut c_void) -> u32;

#[link(name = "advapi32")]
unsafe extern "system" {
    fn StartServiceCtrlDispatcherW(tabelle: *const DienstEintrag) -> i32;
    fn RegisterServiceCtrlHandlerExW(
        name: *const u16,
        steuerung: Option<SteuerFn>,
        kontext: *mut c_void,
    ) -> Handle;
    fn SetServiceStatus(status: Handle, wert: *const Status) -> i32;
    fn ConvertStringSecurityDescriptorToSecurityDescriptorW(
        text: *const u16,
        revision: u32,
        beschreibung: *mut *mut c_void,
        laenge: *mut u32,
    ) -> i32;
    fn ConvertSidToStringSidW(sid: *const c_void, text: *mut *mut u16) -> i32;
    fn OpenProcessToken(prozess: Handle, zugriff: u32, token: *mut Handle) -> i32;
    fn OpenThreadToken(faden: Handle, zugriff: u32, als_selbst: i32, token: *mut Handle) -> i32;
    fn GetTokenInformation(
        token: Handle,
        klasse: i32,
        info: *mut c_void,
        laenge: u32,
        noetig: *mut u32,
    ) -> i32;
    fn ImpersonateNamedPipeClient(pipe: Handle) -> i32;
    fn RevertToSelf() -> i32;
    fn OpenSCManagerW(rechner: *const u16, datenbank: *const u16, zugriff: u32) -> Handle;
    fn OpenServiceW(verwaltung: Handle, name: *const u16, zugriff: u32) -> Handle;
    fn ChangeServiceConfig2W(dienst: Handle, stufe: u32, info: *const c_void) -> i32;
    fn QueryServiceConfig2W(
        dienst: Handle,
        stufe: u32,
        puffer: *mut u8,
        laenge: u32,
        noetig: *mut u32,
    ) -> i32;
    fn CloseServiceHandle(griff: Handle) -> i32;
    fn QueryServiceStatusEx(
        dienst: Handle,
        stufe: i32,
        puffer: *mut u8,
        laenge: u32,
        noetig: *mut u32,
    ) -> i32;
    fn QueryServiceConfigW(dienst: Handle, puffer: *mut u8, laenge: u32, noetig: *mut u32) -> i32;
    fn RegisterEventSourceW(server: *const u16, quelle: *const u16) -> Handle;
    fn ReportEventW(
        quelle: Handle,
        typ: u16,
        kategorie: u16,
        id: u32,
        nutzer_sid: *const c_void,
        strings: u16,
        datenlaenge: u32,
        zeichenketten: *const *const u16,
        daten: *const c_void,
    ) -> i32;
    fn DeregisterEventSource(quelle: Handle) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateNamedPipeW(
        name: *const u16,
        oeffnung: u32,
        art: u32,
        instanzen: u32,
        aus: u32,
        ein: u32,
        frist: u32,
        sicherheit: *const Sicherheitsattribute,
    ) -> Handle;
    fn ConnectNamedPipe(pipe: Handle, ov: *mut Ueberlappt) -> i32;
    fn GetNamedPipeClientProcessId(pipe: Handle, pid: *mut u32) -> i32;
    fn GetNamedPipeClientSessionId(pipe: Handle, sitzung: *mut u32) -> i32;
    fn CreateEventW(
        sicherheit: *const c_void,
        manuell: i32,
        anfang: i32,
        name: *const u16,
    ) -> Handle;
    fn SetEvent(ereignis: Handle) -> i32;
    fn WaitForSingleObject(griff: Handle, ms: u32) -> u32;
    fn WaitForMultipleObjects(anzahl: u32, griffe: *const Handle, alle: i32, ms: u32) -> u32;
    fn ReadFile(
        datei: Handle,
        puffer: *mut u8,
        laenge: u32,
        gelesen: *mut u32,
        ov: *mut Ueberlappt,
    ) -> i32;
    fn WriteFile(
        datei: Handle,
        puffer: *const u8,
        laenge: u32,
        geschrieben: *mut u32,
        ov: *mut Ueberlappt,
    ) -> i32;
    fn GetOverlappedResult(datei: Handle, ov: *mut Ueberlappt, n: *mut u32, warten: i32) -> i32;
    fn CancelIoEx(datei: Handle, ov: *mut Ueberlappt) -> i32;
    fn GetCurrentProcess() -> Handle;
    fn GetCurrentThread() -> Handle;
    fn LocalFree(speicher: *mut c_void) -> *mut c_void;
}

/// `ERROR_BROKEN_PIPE`: the client closed its end.
const ERROR_BROKEN_PIPE: u32 = 109;
/// `ERROR_PIPE_CONNECTED`: a client connected between `CreateNamedPipeW` and `ConnectNamedPipe`.
const ERROR_PIPE_CONNECTED: u32 = 535;
/// `ERROR_IO_PENDING`.
const ERROR_IO_PENDING: u32 = 997;
/// `WAIT_OBJECT_0`.
const WAIT_OBJECT_0: u32 = 0;
/// `TOKEN_QUERY`.
const TOKEN_QUERY: u32 = 0x0008;
/// `TokenUser` of `TOKEN_INFORMATION_CLASS`.
const TOKEN_USER_KLASSE: i32 = 1;
/// `SDDL_REVISION_1`.
const SDDL_REVISION_1: u32 = 1;
/// `SC_MANAGER_CONNECT`.
const SC_MANAGER_CONNECT: u32 = 0x0001;
/// `SERVICE_QUERY_CONFIG`.
const SERVICE_QUERY_CONFIG: u32 = 0x0001;
/// `SERVICE_CHANGE_CONFIG`.
const SERVICE_CHANGE_CONFIG: u32 = 0x0002;
/// `SERVICE_QUERY_STATUS`.
const SERVICE_QUERY_STATUS: u32 = 0x0004;
/// `SC_STATUS_PROCESS_INFO` of `SC_STATUS_TYPE`.
const SC_STATUS_PROCESS_INFO: i32 = 0;
/// `ERROR_SERVICE_DOES_NOT_EXIST`: no service of this name is registered.
const ERROR_SERVICE_DOES_NOT_EXIST: i32 = 1060;
/// `SERVICE_START`: `ChangeServiceConfig2W` asks for it when an action restarts the service.
const SERVICE_START: u32 = 0x0010;

/// The handle of the status at the service control manager (`SERVICE_STATUS_HANDLE`), set once in [`dienst_haupt`].
static STATUS: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
/// The stop event; it is never closed (see the rules of the module).
static STOP: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
/// The check point of the pending states.
static SCHRITT: AtomicU32 = AtomicU32::new(0);
/// The Win32 code the service ended with; the exit code of the program follows it.
static ENDE: AtomicU32 = AtomicU32::new(0);
/// The service-specific code the service ended with (0: none); the exit code of the program follows it.
static SPEZIFISCH: AtomicU32 = AtomicU32::new(0);
/// The course of the service: `RUNNING` at most once and never after the stop ([`Verlauf`]); the handler and every report of
/// `RUNNING` go through it.
static VERLAUF: Verlauf = Verlauf::neu();
/// The service of [`starten`], a `&'static D` of the type the dispatcher table names.
static DIENST: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

fn breit(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

fn letzter() -> u32 {
    io::Error::last_os_error()
        .raw_os_error()
        .and_then(|c| u32::try_from(c).ok())
        .unwrap_or(0)
}

/// Takes a handle into an [`OwnedHandle`]; `None` for the null handle and `INVALID_HANDLE_VALUE`.
fn besitzen(h: Handle) -> Option<OwnedHandle> {
    // INVALID_HANDLE_VALUE is -1
    if h.is_null() || h as isize == -1 {
        return None;
    }
    // SAFETY: `h` is a valid handle that the caller just got from the system and owns alone; nothing else closes it.
    Some(unsafe { OwnedHandle::from_raw_handle(h) })
}

/// A manual-reset event, not signalled.
fn ereignis() -> io::Result<OwnedHandle> {
    // SAFETY: no security attributes and no name; the handle goes into an `OwnedHandle` at once.
    besitzen(unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) })
        .ok_or_else(io::Error::last_os_error)
}

/// The stop event of the process: made at the first call, never closed, signalled by the handler at stop and shutdown. The frame
/// makes it before the pipe exists; a service waits on it in its own threads (a sleep, a watch), and a test gets an event that is
/// never signalled.
///
/// # Errors
/// When the first call cannot make the event (`CreateEventW`).
pub fn stop_ereignis() -> io::Result<BorrowedHandle<'static>> {
    let mut h = STOP.load(Ordering::SeqCst);
    if h.is_null() {
        let neu = ereignis()?;
        let roh = neu.as_raw_handle();
        match STOP.compare_exchange(
            std::ptr::null_mut(),
            roh,
            Ordering::SeqCst,
            Ordering::SeqCst,
        ) {
            Ok(_) => {
                // the event lives until the end of the process: the handler may signal it at any time
                std::mem::forget(neu);
                h = roh;
            }
            // another thread made it first; this one closes with `neu`
            Err(da) => h = da,
        }
    }
    // SAFETY: `h` is the stop event, which is never closed (rules of the module), so it outlives every borrow.
    Ok(unsafe { BorrowedHandle::borrow_raw(h) })
}

/// The event id of a stage-12 rejection (decision of the orchestrator, 02.12.2026). Without a registered message source the
/// Application log still holds the event and the inserted string, only without a formatted message text.
const EREIGNIS_STUFE12: u32 = 12;

/// Writes `text` as one event into the Windows Application log, source `wb-plattform`, type warning, id 12 (decision of the
/// orchestrator, 02.12.2026); the one way to the log is [`protokoll_ereignis_von`].
/// `text` holds only a code and numbers, never a path, a name of a person, project or program, and no contents (the log is read by
/// every logged-in user). A failed write changes no security decision: the caller has already decided, and only the log is missing;
/// the function returns the error. An unregistered source is no error of the service (the installer registers it); the event still
/// lands, only without a formatted message text.
///
/// # Errors
/// When `RegisterEventSourceW` or `ReportEventW` fails.
pub fn protokoll_ereignis(text: &str) -> io::Result<()> {
    protokoll_ereignis_von("wb-plattform", Ereignistyp::Warnung, EREIGNIS_STUFE12, text)
}

/// Writes `text` as one event of type `typ` and id `id` into the Windows Application log, source `quelle` (contract
/// `windows-einschluss`, section "Dienstrahmen", point 11). The rules of [`protokoll_ereignis`] hold for every source: `text` holds
/// only codes and numbers and fixed words, a failed write changes no decision of the service and comes back as the error.
///
/// # Errors
/// When `RegisterEventSourceW` or `ReportEventW` fails.
pub fn protokoll_ereignis_von(
    quelle: &str,
    typ: Ereignistyp,
    id: u32,
    text: &str,
) -> io::Result<()> {
    let quelle = breit(quelle);
    // SAFETY: a null server (the local machine) and the NUL-terminated source name; the handle is deregistered below.
    let h = unsafe { RegisterEventSourceW(std::ptr::null(), quelle.as_ptr()) };
    if h.is_null() {
        return Err(io::Error::last_os_error());
    }
    let wtext = breit(text);
    let ketten = [wtext.as_ptr()];
    // SAFETY: a valid source handle; one insertion string that lives for the call; no user SID and no binary data.
    let ok = unsafe {
        ReportEventW(
            h,
            typ.wert(),
            0,
            id,
            std::ptr::null(),
            1,
            0,
            ketten.as_ptr(),
            std::ptr::null(),
        )
    };
    // the error of ReportEventW is read before the deregistration, which may overwrite the last error code
    let fehler = (ok == 0).then(io::Error::last_os_error);
    // SAFETY: the source handle of the call above, deregistered once.
    unsafe { DeregisterEventSource(h) };
    fehler.map_or(Ok(()), Err)
}

/// The stop of the service as a service sees it in [`Dienst::zulassen`].
#[derive(Clone, Copy)]
pub struct Stop<'a> {
    griff: Handle,
    _leben: PhantomData<BorrowedHandle<'a>>,
}

impl Stop<'_> {
    /// Whether the stop event is signalled, waiting at most `ms`.
    #[must_use]
    pub fn gestoppt(&self, ms: u32) -> bool {
        gestoppt(self.griff, ms)
    }
}

/// A service of the frame. Its value lives for the whole process (`&'static`); the frame calls it from the thread of the service
/// and from one thread per connection.
pub trait Dienst: Sync + 'static {
    /// The name of the service at the service control manager.
    const NAME: &'static str;
    /// The name of the pipe (`\\.\pipe\...`).
    const PIPE: &'static str;
    /// What an admitted connection holds while its thread runs; it is dropped after the instance is closed.
    type Platz<'a>: Send
    where
        Self: 'a;

    /// The access list of the pipe in SDDL; `eigen` is the SID of the account of the own process (under the service control
    /// manager the SID of `NT SERVICE\<name>`).
    fn sddl(&self, eigen: &str) -> String;

    /// The check before the stop event and the pipe exist.
    ///
    /// # Errors
    /// A red check: the service ends with `ERROR_SERVICE_SPECIFIC_ERROR` and its code, without the pipe.
    fn pruefen(&self) -> Result<(), Startfehler>;

    /// The step after the first instance of the pipe exists and before `SERVICE_RUNNING`.
    ///
    /// # Errors
    /// The service ends with the Win32 code of the error ([`zustand::ende_code`]).
    fn vorbereiten(&self) -> io::Result<()>;

    /// The admission of a connection of a client in the session `sitzung`, right after the connection and before anything is
    /// read; `None` closes it at once, without an answer. It may wait, and must end at the stop.
    fn zulassen(&self, sitzung: u32, stop: Stop<'_>) -> Option<Self::Platz<'_>>;

    /// The handling of one admitted connection, in the thread of the connection. The instance closes when it returns.
    fn bedienen(&self, verbindung: &mut WinVerbindung, platz: &Self::Platz<'_>);

    /// Called in the thread of the connection right after a panic in [`Dienst::bedienen`] was caught (decision of the
    /// orchestrator, 02.12.2026). By default nothing; a service whose state a panic may leave torn ends its process here.
    fn nach_panik(&self) {}
}

/// The program under Windows: hands the process to the service control manager and serves `dienst` until the stop. Started by
/// anything else, the dispatcher fails (`ERROR_FAILED_SERVICE_CONTROLLER_CONNECT`); then one line on stderr and exit code
/// [`crate::NICHT_GESTARTET`]. A process runs at most one service of the frame.
#[must_use]
pub fn starten<D: Dienst>(dienst: &'static D) -> ExitCode {
    ausfuehren(
        D::NAME,
        std::ptr::from_ref(dienst).cast_mut().cast(),
        dienst_haupt::<D>,
    )
}

/// A service of the frame without a pipe of the frame (contract `windows-einschluss`, section "Dienstrahmen", point 11). Its
/// value lives for the whole process (`&'static`); the frame calls it from the thread of the service.
pub trait FreierDienst: Sync + 'static {
    /// The name of the service at the service control manager.
    const NAME: &'static str;

    /// The whole course of the service, after `SERVICE_START_PENDING` and after the stop event exists. It reports
    /// `SERVICE_RUNNING` itself ([`Lauf::laeuft`]), waits for the stop at [`Lauf::halt`], ends its own work, and returns; only then
    /// the frame reports `SERVICE_STOPPED`. A panic ends the process with [`crate::PANIK`] without `SERVICE_STOPPED`.
    ///
    /// # Errors
    /// An end of the start (before or after `SERVICE_RUNNING`): the service ends with `ERROR_SERVICE_SPECIFIC_ERROR` and its code,
    /// the program with that code as its exit code; its line goes to stderr first.
    fn laufen(&self, lauf: &Lauf) -> Result<(), Startfehler>;
}

/// The stop of the process as a value that every thread may hold: the stop event of [`stop_ereignis`], which is never closed.
#[derive(Clone, Copy)]
pub struct Halt {
    /// The address of the stop event (a raw handle is neither `Send` nor `Sync`).
    adresse: usize,
}

impl Halt {
    /// Whether the stop event is signalled, waiting at most `ms`.
    #[must_use]
    pub fn gestoppt(&self, ms: u32) -> bool {
        gestoppt(std::ptr::with_exposed_provenance_mut(self.adresse), ms)
    }
}

/// The course of a [`FreierDienst`] as the frame hands it over: the report of `SERVICE_RUNNING` and the stop.
pub struct Lauf {
    halt: Halt,
}

impl Lauf {
    /// Reports `SERVICE_RUNNING`; from then on the handler takes stop and shutdown. Only the first call reports, and only before
    /// the stop ([`Verlauf::laeuft`]); every other call does nothing.
    pub fn laeuft(&self) {
        VERLAUF.laeuft(|| melden(SERVICE_RUNNING, NO_ERROR, 0, 0));
    }

    /// The stop of the process; the handler signals it at stop and shutdown.
    #[must_use]
    pub fn halt(&self) -> Halt {
        self.halt
    }
}

/// The program under Windows with a [`FreierDienst`]: the same dispatcher, handler, stop event, states and codes as [`starten`],
/// the same line and exit code [`crate::NICHT_GESTARTET`] when anything else started the program. A process runs at most one
/// service of the frame, of either kind.
#[must_use]
pub fn starten_frei<D: FreierDienst>(dienst: &'static D) -> ExitCode {
    ausfuehren(
        D::NAME,
        std::ptr::from_ref(dienst).cast_mut().cast(),
        frei_haupt::<D>,
    )
}

/// The common part of [`starten`] and [`starten_frei`]: stores the service once, hands the process to the dispatcher with `haupt`,
/// and chooses the exit code.
fn ausfuehren(
    name_text: &str,
    dienst: *mut c_void,
    haupt: unsafe extern "system" fn(u32, *mut *mut u16),
) -> ExitCode {
    // `DIENST` is set once per process: a second call (another `D` while the first dispatcher runs, or any later one) ends
    // without touching it, so `haupt` never reads a service of another type
    if DIENST
        .compare_exchange(
            std::ptr::null_mut(),
            dienst,
            Ordering::SeqCst,
            Ordering::SeqCst,
        )
        .is_err()
    {
        let _ = writeln!(
            io::stderr(),
            "{name_text}: der Dienstrahmen wurde in diesem Prozess schon gestartet; ein zweiter Start bleibt aus"
        );
        return ExitCode::FAILURE;
    }
    let mut name = breit(name_text);
    let tabelle = [
        DienstEintrag {
            name: name.as_mut_ptr(),
            haupt: Some(haupt),
        },
        DienstEintrag {
            name: std::ptr::null_mut(),
            haupt: None,
        },
    ];
    // SAFETY: the table ends with an entry of two null values; `name` and `tabelle` live until the call returns, which is after
    // the service has stopped.
    if unsafe { StartServiceCtrlDispatcherW(tabelle.as_ptr()) } == 0 {
        let code = letzter();
        let _ = writeln!(
            io::stderr(),
            "{name_text}: nur als Windows-Dienst startbar; der Dienststeuerungs-Manager hat das Programm nicht gestartet (Fehler {code})"
        );
        return ExitCode::from(crate::NICHT_GESTARTET);
    }
    match zustand::programmende(
        SPEZIFISCH.load(Ordering::SeqCst),
        ENDE.load(Ordering::SeqCst),
    ) {
        Programmende::Code(code) => ExitCode::from(code),
        Programmende::Erfolg => ExitCode::SUCCESS,
        Programmende::Fehler => ExitCode::FAILURE,
    }
}

/// Reports a state to the service control manager; `dienst_code` is read when `code` is `ERROR_SERVICE_SPECIFIC_ERROR`.
fn melden(zustand: u32, code: u32, dienst_code: u32, warten_ms: u32) {
    let griff = STATUS.load(Ordering::SeqCst);
    if griff.is_null() {
        return;
    }
    let status = zustand::status(zustand, code, dienst_code, warten_ms, &SCHRITT);
    // SAFETY: `griff` came from `RegisterServiceCtrlHandlerExW` and stays valid for the life of the service; `status` lives for
    // the call.
    unsafe { SetServiceStatus(griff, &raw const status) };
}

/// The handler of the service control manager: stop and shutdown report `STOP_PENDING` and signal the stop event.
unsafe extern "system" fn steuerung(
    befehl: u32,
    _art: u32,
    _daten: *mut c_void,
    _kontext: *mut c_void,
) -> u32 {
    let s = Steuerung::von(befehl);
    if s == Steuerung::Stop {
        VERLAUF.stop(|| melden(SERVICE_STOP_PENDING, NO_ERROR, 0, STOP_WARTEN_MS));
        let stop = STOP.load(Ordering::SeqCst);
        if !stop.is_null() {
            // SAFETY: the stop event is never closed (rules of the module).
            unsafe { SetEvent(stop) };
        }
    }
    s.antwort()
}

/// The beginning of every `ServiceMain`: registers the handler and reports `SERVICE_START_PENDING`. `false` when the handler cannot
/// be registered; the Win32 code is then stored for the exit code, and nothing can be reported.
fn anmelden(name_text: &str) -> bool {
    let name = breit(name_text);
    // SAFETY: `name` ends with NUL and lives for the call; `steuerung` has the signature of `LPHANDLER_FUNCTION_EX`.
    let griff = unsafe {
        RegisterServiceCtrlHandlerExW(name.as_ptr(), Some(steuerung), std::ptr::null_mut())
    };
    if griff.is_null() {
        ENDE.store(letzter().max(1), Ordering::SeqCst);
        return false;
    }
    STATUS.store(griff, Ordering::SeqCst);
    melden(SERVICE_START_PENDING, NO_ERROR, 0, START_WARTEN_MS);
    true
}

/// The service that [`ausfuehren`] stored, as a `&'static T`; without one the service ends at once with a Win32 code.
///
/// # Safety
/// `T` is the type of the service the caller of [`ausfuehren`] stored: [`starten`] and [`starten_frei`] hand the dispatcher only
/// the `ServiceMain` of their own `D`.
unsafe fn gespeichert<T>() -> Option<&'static T> {
    // SAFETY: the pointer is null or the `&'static T` that `starten::<T>` or `starten_frei::<T>` stored (the contract of this
    // function).
    let dienst = unsafe {
        DIENST
            .load(Ordering::SeqCst)
            .cast::<T>()
            .cast_const()
            .as_ref()
    };
    if dienst.is_none() {
        beenden(&Err(io::Error::other("kein Dienst")));
    }
    dienst
}

/// A red check or an end of the start: the line on stderr, `SERVICE_STOPPED` with `ERROR_SERVICE_SPECIFIC_ERROR` and the code.
fn rot(f: Startfehler) {
    let Startfehler { zeile, code } = f;
    let _ = writeln!(io::stderr(), "{zeile}");
    SPEZIFISCH.store(u32::from(code), Ordering::SeqCst);
    ENDE.store(ERROR_SERVICE_SPECIFIC_ERROR, Ordering::SeqCst);
    melden(
        SERVICE_STOPPED,
        ERROR_SERVICE_SPECIFIC_ERROR,
        u32::from(code),
        0,
    );
}

/// The end of a service that ran: `SERVICE_STOPPED` with the Win32 code of `aus` ([`zustand::ende_code`]).
fn beenden(aus: &io::Result<()>) {
    let code = zustand::ende_code(aus);
    ENDE.store(code, Ordering::SeqCst);
    melden(SERVICE_STOPPED, code, 0, 0);
}

/// `ServiceMain`: registers the handler, runs the check, serves the pipe until stop, reports the end.
unsafe extern "system" fn dienst_haupt<D: Dienst>(_anzahl: u32, _argumente: *mut *mut u16) {
    if !anmelden(D::NAME) {
        return;
    }
    // SAFETY: `starten::<D>` handed this function (of the same `D`) to the dispatcher.
    let Some(dienst) = (unsafe { gespeichert::<D>() }) else {
        return;
    };
    // the check of the service, before the stop event and the pipe exist; red ends the service (fail closed)
    if let Err(f) = dienst.pruefen() {
        rot(f);
        return;
    }
    beenden(&dienen(dienst));
}

/// `ServiceMain` of a [`FreierDienst`]: registers the handler, makes the stop event, runs the course of the service, reports the
/// end after it returned. A panic of the course ends the process with [`crate::PANIK`] without `SERVICE_STOPPED` (contract
/// `windows-einschluss`, section "Dienstrahmen", point 11).
unsafe extern "system" fn frei_haupt<D: FreierDienst>(_anzahl: u32, _argumente: *mut *mut u16) {
    if !anmelden(D::NAME) {
        return;
    }
    // SAFETY: `starten_frei::<D>` handed this function (of the same `D`) to the dispatcher.
    let Some(dienst) = (unsafe { gespeichert::<D>() }) else {
        return;
    };
    let lauf = match stop_ereignis() {
        Ok(stop) => Lauf {
            halt: Halt {
                adresse: stop.as_raw_handle().expose_provenance(),
            },
        },
        Err(e) => {
            beenden(&Err(e));
            return;
        }
    };
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| dienst.laufen(&lauf))) {
        Ok(Ok(())) => beenden(&Ok(())),
        Ok(Err(f)) => rot(f),
        Err(_) => {
            let _ = writeln!(
                io::stderr(),
                "{}: Panik im Dienst; Ende mit {} ohne SERVICE_STOPPED",
                D::NAME,
                crate::PANIK
            );
            std::process::exit(i32::from(crate::PANIK));
        }
    }
}

/// The service between start and stop.
fn dienen<D: Dienst>(dienst: &D) -> io::Result<()> {
    let stop = stop_ereignis()?;
    let server = Server::neu(D::PIPE, &dienst.sddl(&eigene_sid()?))?;
    let erste = server.instanz(true)?;
    dienst.vorbereiten()?;
    VERLAUF.laeuft(|| melden(SERVICE_RUNNING, NO_ERROR, 0, 0));
    server.laufen(erste, stop, dienst)
}

/// A security descriptor from `ConvertStringSecurityDescriptorToSecurityDescriptorW`, freed with `LocalFree`.
struct Beschreibung(*mut c_void);

impl Drop for Beschreibung {
    fn drop(&mut self) {
        // SAFETY: the memory came from the conversion (`LocalAlloc`) and is freed once, here.
        unsafe { LocalFree(self.0) };
    }
}

/// The text of a SID (`S-1-...`).
///
/// # Errors
/// When the conversion fails or its text is not UTF-16.
///
/// # Safety
/// `sid` points to a valid SID that stays valid for the call.
pub unsafe fn sid_text(sid: *const c_void) -> io::Result<String> {
    let mut text: *mut u16 = std::ptr::null_mut();
    // SAFETY: `sid` points to a valid SID (the contract of this function); `text` receives memory of `LocalAlloc`.
    if unsafe { ConvertSidToStringSidW(sid, &raw mut text) } == 0 || text.is_null() {
        return Err(io::Error::last_os_error());
    }
    let mut n = 0;
    // SAFETY: `text` ends with NUL (the contract of `ConvertSidToStringSidW`); the loop reads up to it.
    while unsafe { *text.add(n) } != 0 {
        n += 1;
    }
    // SAFETY: `n` units before the NUL are valid.
    let aus = String::from_utf16(unsafe { std::slice::from_raw_parts(text, n) });
    // SAFETY: `text` came from `LocalAlloc` of the conversion and is freed once.
    unsafe { LocalFree(text.cast()) };
    aus.map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "SID"))
}

/// The user SID of a token, as text.
///
/// # Errors
/// When `token` is no token with `TOKEN_QUERY`, or the SID cannot be read.
pub fn token_nutzer(token: &OwnedHandle) -> io::Result<String> {
    // TOKEN_USER is a SID_AND_ATTRIBUTES (pointer and flags) followed by the SID; 512 bytes hold the largest SID (68 bytes)
    let mut puffer = vec![0_u64; 64];
    let laenge = u32::try_from(puffer.len() * 8).unwrap_or(0);
    let mut noetig = 0_u32;
    // SAFETY: a valid handle (for a handle that is no token with `TOKEN_QUERY` the call fails); the buffer is as long as
    // `laenge` says, aligned to 8 bytes, and lives for the call.
    if unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TOKEN_USER_KLASSE,
            puffer.as_mut_ptr().cast(),
            laenge,
            &raw mut noetig,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the buffer starts with a TOKEN_USER, whose first field is the pointer to the SID inside the same buffer.
    let sid = unsafe { puffer.as_ptr().cast::<*const c_void>().read() };
    // SAFETY: the SID lies in `puffer`, which lives for the call.
    unsafe { sid_text(sid) }
}

/// The SID of the account of the own process (under the service control manager the SID of `NT SERVICE\<name>`).
///
/// # Errors
/// When the token of the process cannot be opened or read.
pub fn eigene_sid() -> io::Result<String> {
    let mut t: Handle = std::ptr::null_mut();
    // SAFETY: the pseudo handle of the own process; `t` receives a new handle, which goes into an `OwnedHandle` at once.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut t) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let t = besitzen(t).ok_or_else(io::Error::last_os_error)?;
    token_nutzer(&t)
}

/// The waiting of one instance for a client.
enum Warten {
    Verbunden,
    Stop,
    Fehler,
    /// The wait itself failed, with the error of the system (finding H-6): the service ends with this code.
    Ausfall(u32),
}

/// The server of a pipe: its name and its security descriptor.
pub struct Server {
    name: Vec<u16>,
    beschreibung: Beschreibung,
}

impl Server {
    /// The server of the pipe `name` with the access list `sddl`.
    ///
    /// # Errors
    /// When `sddl` is no valid security descriptor.
    pub fn neu(name: &str, sddl: &str) -> io::Result<Self> {
        let text = breit(sddl);
        let mut sd: *mut c_void = std::ptr::null_mut();
        // SAFETY: `text` ends with NUL; `sd` receives memory of `LocalAlloc`, which `Beschreibung` frees.
        if unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                text.as_ptr(),
                SDDL_REVISION_1,
                &raw mut sd,
                std::ptr::null_mut(),
            )
        } == 0
            || sd.is_null()
        {
            return Err(io::Error::last_os_error());
        }
        Ok(Self {
            name: breit(name),
            beschreibung: Beschreibung(sd),
        })
    }

    /// One instance of the pipe; the first with `FILE_FLAG_FIRST_PIPE_INSTANCE` ([`pipe::oeffnungsart`]).
    ///
    /// # Errors
    /// When the system makes no instance; for the first one error 5 when the name exists already.
    pub fn instanz(&self, erste: bool) -> io::Result<OwnedHandle> {
        let sa = Sicherheitsattribute {
            laenge: u32::try_from(size_of::<Sicherheitsattribute>()).unwrap_or(0),
            beschreibung: self.beschreibung.0,
            erben: 0,
        };
        // SAFETY: `name` ends with NUL; `sa` and the descriptor it points to live for the call; the handle goes into an
        // `OwnedHandle` at once.
        let h = unsafe {
            CreateNamedPipeW(
                self.name.as_ptr(),
                pipe::oeffnungsart(erste),
                pipe::PIPE_ART,
                pipe::PIPE_UNLIMITED_INSTANCES,
                pipe::PUFFER,
                pipe::PUFFER,
                0,
                &raw const sa,
            )
        };
        besitzen(h).ok_or_else(io::Error::last_os_error)
    }

    /// The next instance; tries again every [`pipe::NAECHSTE_MS`] until it exists or the service stops (`None`). The instance
    /// before stays open meanwhile, so the name of the pipe stays taken.
    fn naechste(&self, stop: Handle) -> Option<OwnedHandle> {
        loop {
            if let Ok(h) = self.instanz(false) {
                return Some(h);
            }
            if gestoppt(stop, pipe::NAECHSTE_MS) {
                return None;
            }
        }
    }

    /// Accepts connections on `erste` and its successors until `stop`; each admitted connection ([`Dienst::zulassen`]) gets a
    /// thread that runs [`Dienst::bedienen`]. Waits for every thread at the end; each of them ends at the stop event.
    ///
    /// # Errors
    /// When the wait for a client fails (finding H-6, fail closed): the error of the system.
    pub fn laufen<D: Dienst>(
        &self,
        erste: OwnedHandle,
        stop: BorrowedHandle<'_>,
        dienst: &D,
    ) -> io::Result<()> {
        let stop = stop.as_raw_handle();
        // the stop event as an address, so that the thread of a connection can take it (a raw handle is not `Send`)
        let stop_adresse = stop.expose_provenance();
        std::thread::scope(|s| {
            let mut aktuell = erste;
            let mut aus = Ok(());
            loop {
                match verbinden(&aktuell, stop) {
                    Warten::Stop => break,
                    Warten::Ausfall(fehler) => {
                        aus = Err(io::Error::from_raw_os_error(
                            i32::try_from(fehler).unwrap_or(-1),
                        ));
                        break;
                    }
                    Warten::Verbunden => {
                        // the next instance first, so the name of the pipe stays taken
                        let Some(naechste) = self.naechste(stop) else {
                            break;
                        };
                        let verbindung = std::mem::replace(&mut aktuell, naechste);
                        // without the session of the client, or when the service does not admit it: closed without an answer
                        let Some(sitzung) = client_sitzung(&verbindung) else {
                            continue;
                        };
                        let halt = Stop {
                            griff: stop,
                            _leben: PhantomData,
                        };
                        let Some(platz) = dienst.zulassen(sitzung, halt) else {
                            continue;
                        };
                        let _ = std::thread::Builder::new().spawn_scoped(s, move || {
                            // the place first, so that it is dropped after the instance
                            let platz = platz;
                            let pipe = verbindung;
                            if let Ok(ereignis) = ereignis() {
                                let mut v = WinVerbindung {
                                    pipe,
                                    ereignis,
                                    stop: std::ptr::with_exposed_provenance_mut(stop_adresse),
                                };
                                // The instance closes right after the handling, without `DisconnectNamedPipe`: the client still
                                // reads a written answer (measured 01.12.2026, the client read it 1 s after the close).
                                //
                                // U1 (decision of the orchestrator, 02.12.2026): a panic in `bedienen` is caught here, so it
                                // closes only this connection; the service runs on, and `std::thread::scope` does not resume the
                                // panic in `dienst_haupt` (which would abort the process). One line goes to stderr. The closure
                                // is unwind safe by assertion: the only state it shares is behind `dienst`, whose lock is fail
                                // closed on poisoning (`plattform::kern`, `dienst.intern`, never a grant); `v` and `platz` are
                                // dropped on the unwind and not read again.
                                let aus = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                    || dienst.bedienen(&mut v, &platz),
                                ));
                                if aus.is_err() {
                                    let _ = writeln!(
                                        io::stderr(),
                                        "{}: eine Verbindung endete mit einer Panik; der Dienst laeuft weiter",
                                        D::NAME
                                    );
                                    // the service decides whether it can run on (decision of the orchestrator, 02.12.2026)
                                    dienst.nach_panik();
                                }
                            }
                        });
                    }
                    Warten::Fehler => {
                        // the client went away before it was served; a fresh instance replaces this one (the new one first)
                        let Some(naechste) = self.naechste(stop) else {
                            break;
                        };
                        aktuell = naechste;
                        if gestoppt(stop, pipe::FEHLER_MS) {
                            break;
                        }
                    }
                }
            }
            drop(aktuell);
            aus
        })
    }
}

/// The session id of the client of a connected instance (`GetNamedPipeClientSessionId`); `None` if it cannot be read.
fn client_sitzung(instanz: &OwnedHandle) -> Option<u32> {
    let mut sitzung = 0_u32;
    // SAFETY: the own instance with a connected client; `sitzung` receives the session id. No impersonation is needed.
    (unsafe { GetNamedPipeClientSessionId(instanz.as_raw_handle(), &raw mut sitzung) } != 0)
        .then_some(sitzung)
}

/// The stop event, or the null handle when it cannot be made (every wait with it then fails at once).
#[cfg(test)]
fn stop() -> Handle {
    stop_ereignis().map_or(std::ptr::null_mut(), |h| h.as_raw_handle())
}

/// Whether the event `stop` is signalled, waiting at most `ms`.
fn gestoppt(stop: Handle, ms: u32) -> bool {
    // SAFETY: `stop` is the stop event, which is never closed (rules of the module), or an event the caller holds for the call.
    unsafe { WaitForSingleObject(stop, ms) == WAIT_OBJECT_0 }
}

/// Cancels the operation of `ov` on `h` and waits until it has ended, so that `ov` may go out of scope.
fn abbrechen(h: Handle, ov: &mut Ueberlappt) {
    let mut n = 0_u32;
    // SAFETY: `h` is a valid instance, `ov` the overlapped structure of an operation on it that is still pending or done.
    unsafe { CancelIoEx(h, ov) };
    // SAFETY: as above; waiting (`TRUE`) returns only when the operation has ended.
    unsafe { GetOverlappedResult(h, ov, &raw mut n, 1) };
}

/// Waits for a client on `instanz`, or for the stop event.
fn verbinden(instanz: &OwnedHandle, stop: Handle) -> Warten {
    let Ok(ev) = ereignis() else {
        return Warten::Fehler;
    };
    let h = instanz.as_raw_handle();
    let mut ov = Ueberlappt::neu(ev.as_raw_handle());
    // SAFETY: an overlapped connect on the own instance; `ov` and its event live until the operation has ended (below).
    if unsafe { ConnectNamedPipe(h, &raw mut ov) } != 0 {
        return Warten::Verbunden;
    }
    match letzter() {
        ERROR_PIPE_CONNECTED => Warten::Verbunden,
        ERROR_IO_PENDING => {
            let griffe = [ev.as_raw_handle(), stop];
            // SAFETY: two valid event handles; waiting for either.
            let w = unsafe { WaitForMultipleObjects(2, griffe.as_ptr(), 0, pipe::UNENDLICH) };
            if w == WAIT_OBJECT_0 {
                let mut n = 0_u32;
                // SAFETY: the operation of `ov` has ended (its event is signalled).
                if unsafe { GetOverlappedResult(h, &raw mut ov, &raw mut n, 0) } != 0 {
                    Warten::Verbunden
                } else {
                    Warten::Fehler
                }
            } else if w == WAIT_OBJECT_0 + 1 {
                // the stop event: end, after the operation has ended
                abbrechen(h, &mut ov);
                Warten::Stop
            } else {
                // a failed wait: end with its error, after the operation has ended (fail closed, finding H-6)
                let fehler = letzter();
                abbrechen(h, &mut ov);
                Warten::Ausfall(fehler)
            }
        }
        // ERROR_NO_DATA (connected and closed again) and every other error: this instance is not usable
        _ => Warten::Fehler,
    }
}

/// The outcome of one overlapped operation.
enum Io {
    Fertig(u32),
    Frist,
    Fehler(u32),
}

/// One connection of the pipe, in the thread the frame gave it. Its waits end at the deadline or at `stop`, the stop event that
/// [`Server::laufen`] got; only this module makes one, and the loop ends every connection before it returns, so `stop` outlives
/// each connection.
pub struct WinVerbindung {
    pipe: OwnedHandle,
    ereignis: OwnedHandle,
    stop: Handle,
}

impl WinVerbindung {
    /// Waits for the operation `ov` started with result `ok` until `bis`; cancels it past the deadline and at the stop.
    fn warten(&self, ok: i32, ov: &mut Ueberlappt, bis: Instant) -> Io {
        let h = self.pipe.as_raw_handle();
        if ok == 0 {
            let e = letzter();
            if e != ERROR_IO_PENDING {
                return Io::Fehler(e);
            }
            let griffe = [self.ereignis.as_raw_handle(), self.stop];
            let ms = pipe::ms(bis.saturating_duration_since(Instant::now()));
            // SAFETY: the event of `ov`, valid while `self` lives, and the stop event of the loop, which outlives the connection
            // (see the type); past the deadline and at the stop the operation is cancelled and waited for
            if unsafe { WaitForMultipleObjects(2, griffe.as_ptr(), 0, ms) } != WAIT_OBJECT_0 {
                abbrechen(h, ov);
                return Io::Frist;
            }
        }
        let mut n = 0_u32;
        // SAFETY: the operation of `ov` has ended (done at once, or its event is signalled).
        if unsafe { GetOverlappedResult(h, ov, &raw mut n, 0) } == 0 {
            return Io::Fehler(letzter());
        }
        Io::Fertig(n)
    }
}

impl Verbindung for WinVerbindung {
    fn lesen(&mut self, puffer: &mut [u8], bis: Instant) -> Lesen {
        let laenge = u32::try_from(puffer.len()).unwrap_or(u32::MAX);
        let mut ov = Ueberlappt::neu(self.ereignis.as_raw_handle());
        // SAFETY: an overlapped read on the own instance into `puffer` (`laenge` bytes); `puffer` and `ov` live until the read
        // has ended (`warten` waits, also after a cancel).
        let ok = unsafe {
            ReadFile(
                self.pipe.as_raw_handle(),
                puffer.as_mut_ptr(),
                laenge,
                std::ptr::null_mut(),
                &raw mut ov,
            )
        };
        match self.warten(ok, &mut ov, bis) {
            Io::Fertig(0) | Io::Fehler(ERROR_BROKEN_PIPE) => Lesen::Ende,
            Io::Fertig(n) => Lesen::Stueck(usize::try_from(n).unwrap_or(0)),
            Io::Frist => Lesen::Frist,
            Io::Fehler(_) => Lesen::Fehler,
        }
    }

    fn aufrufer(&mut self) -> Result<Aufrufer, OhneAufrufer> {
        let h = self.pipe.as_raw_handle();
        // SAFETY: the own instance; before its first read the call fails (error 1368), which is `OhneAufrufer`.
        if unsafe { ImpersonateNamedPipeClient(h) } == 0 {
            return Err(OhneAufrufer);
        }
        let mut t: Handle = std::ptr::null_mut();
        // SAFETY: the token of the own thread (the impersonation of the client), opened as the service itself (`TRUE`), since the
        // client allows only identification; `t` receives a new handle.
        let ok = unsafe { OpenThreadToken(GetCurrentThread(), TOKEN_QUERY, 1, &raw mut t) };
        // SAFETY: ends the impersonation of this thread. If that fails, the thread would go on with the identity of the client;
        // the process ends at once then (fail closed).
        if unsafe { RevertToSelf() } == 0 {
            std::process::abort();
        }
        if ok == 0 {
            return Err(OhneAufrufer);
        }
        let t = besitzen(t).ok_or(OhneAufrufer)?;
        let sid = token_nutzer(&t).map_err(|_| OhneAufrufer)?;
        let mut pid = 0_u32;
        // SAFETY: the own instance with a connected client; `pid` receives its process id.
        if unsafe { GetNamedPipeClientProcessId(h, &raw mut pid) } == 0 {
            return Err(OhneAufrufer);
        }
        Ok(Aufrufer { sid, pid })
    }

    fn schreiben(&mut self, zeile: &[u8]) -> bool {
        let bis = Instant::now() + pipe::SCHREIBFRIST;
        let mut rest = zeile;
        while !rest.is_empty() {
            let laenge = u32::try_from(rest.len()).unwrap_or(u32::MAX);
            let mut ov = Ueberlappt::neu(self.ereignis.as_raw_handle());
            // SAFETY: an overlapped write on the own instance from `rest` (`laenge` bytes); `rest` and `ov` live until the write
            // has ended (`warten` waits, also after a cancel).
            let ok = unsafe {
                WriteFile(
                    self.pipe.as_raw_handle(),
                    rest.as_ptr(),
                    laenge,
                    std::ptr::null_mut(),
                    &raw mut ov,
                )
            };
            match self.warten(ok, &mut ov, bis) {
                Io::Fertig(n) if n > 0 => {
                    rest = rest
                        .get(usize::try_from(n).unwrap_or(rest.len())..)
                        .unwrap_or(&[]);
                }
                _ => return false,
            }
        }
        true
    }
}

// ---- the configuration of a service (installer or test) ----------------------------------------------------------------

/// A handle of the service control manager or of a service, closed with `CloseServiceHandle`.
struct Steuergriff(Handle);

impl Drop for Steuergriff {
    fn drop(&mut self) {
        // SAFETY: the handle came from `OpenSCManagerW` or `OpenServiceW` and is closed once, here.
        unsafe { CloseServiceHandle(self.0) };
    }
}

/// The service `name`, opened with `zugriff`, together with the service control manager it came from.
fn dienst_oeffnen(name: &str, zugriff: u32) -> io::Result<(Steuergriff, Steuergriff)> {
    // SAFETY: the local machine and its active database (two null values); the handle goes into a `Steuergriff` at once.
    let verwaltung =
        unsafe { OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT) };
    if verwaltung.is_null() {
        return Err(io::Error::last_os_error());
    }
    let verwaltung = Steuergriff(verwaltung);
    let name = breit(name);
    // SAFETY: an open handle of the service control manager; `name` ends with NUL; the handle goes into a `Steuergriff` at once.
    let dienst = unsafe { OpenServiceW(verwaltung.0, name.as_ptr(), zugriff) };
    if dienst.is_null() {
        return Err(io::Error::last_os_error());
    }
    Ok((verwaltung, Steuergriff(dienst)))
}

/// Sets the required privileges of the service `name` to [`konfig::RECHTE`] (`SERVICE_CONFIG_REQUIRED_PRIVILEGES_INFO`); the
/// next start of the service gets a token with these privileges and no other. Needs an administrator.
///
/// # Errors
/// When the service cannot be opened with `SERVICE_CHANGE_CONFIG` or the configuration is refused.
pub fn rechte_setzen(name: &str) -> io::Result<()> {
    let (_verwaltung, dienst) = dienst_oeffnen(name, SERVICE_CHANGE_CONFIG)?;
    let mut liste = konfig::mehrfachtext(&konfig::RECHTE);
    let info = RechteInfo {
        liste: liste.as_mut_ptr(),
    };
    // SAFETY: a service handle with `SERVICE_CHANGE_CONFIG`; `info` and the list it points to (a `REG_MULTI_SZ` with its double
    // NUL) live for the call.
    if unsafe {
        ChangeServiceConfig2W(
            dienst.0,
            konfig::SERVICE_CONFIG_REQUIRED_PRIVILEGES_INFO,
            (&raw const info).cast(),
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Sets the restart of the service `name` after a crash: [`konfig::aktionen`] with the reset after [`konfig::RUECKSETZEN_S`]
/// (`SERVICE_CONFIG_FAILURE_ACTIONS`, reboot message and command unchanged), and the actions only after a crash
/// (`SERVICE_CONFIG_FAILURE_ACTIONS_FLAG` with [`konfig::AUCH_OHNE_ABSTURZ`]). Needs an administrator.
///
/// # Errors
/// When the service cannot be opened with `SERVICE_CHANGE_CONFIG | SERVICE_START` or a configuration is refused.
pub fn wiederanlauf_setzen(name: &str) -> io::Result<()> {
    // the flags have no bit in common
    let (_verwaltung, dienst) = dienst_oeffnen(name, SERVICE_CHANGE_CONFIG + SERVICE_START)?;
    let mut aktionen = konfig::aktionen();
    let info = Fehleraktionen {
        ruecksetzen_s: konfig::RUECKSETZEN_S,
        neustart_text: std::ptr::null_mut(),
        befehl: std::ptr::null_mut(),
        anzahl: u32::try_from(aktionen.len()).unwrap_or(0),
        aktionen: aktionen.as_mut_ptr(),
    };
    // SAFETY: a service handle with `SERVICE_CHANGE_CONFIG | SERVICE_START`; `info` and the actions it points to (`anzahl`
    // entries) live for the call.
    if unsafe {
        ChangeServiceConfig2W(
            dienst.0,
            konfig::SERVICE_CONFIG_FAILURE_ACTIONS,
            (&raw const info).cast(),
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    let schalter = AktionsSchalter {
        auch_ohne_absturz: i32::from(konfig::AUCH_OHNE_ABSTURZ),
    };
    // SAFETY: as above; `schalter` lives for the call.
    if unsafe {
        ChangeServiceConfig2W(
            dienst.0,
            konfig::SERVICE_CONFIG_FAILURE_ACTIONS_FLAG,
            (&raw const schalter).cast(),
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// The restart of the service `name` as the service control manager holds it: the reset in seconds, the actions in their
/// order, and whether they apply also without a crash. For the installer or a test, to check [`wiederanlauf_setzen`].
///
/// # Errors
/// When the service cannot be opened with `SERVICE_QUERY_CONFIG`, a query fails, or the list of actions does not lie in the
/// answer.
pub fn wiederanlauf_lesen(name: &str) -> io::Result<(u32, Vec<konfig::Aktion>, bool)> {
    let (_verwaltung, dienst) = dienst_oeffnen(name, SERVICE_QUERY_CONFIG)?;
    let mut puffer = vec![0_u64; 1024];
    let laenge = u32::try_from(puffer.len() * 8).unwrap_or(0);
    let mut noetig = 0_u32;
    // SAFETY: a service handle with `SERVICE_QUERY_CONFIG`; the buffer is as long as `laenge` says, aligned to 8, and lives for
    // the call.
    if unsafe {
        QueryServiceConfig2W(
            dienst.0,
            konfig::SERVICE_CONFIG_FAILURE_ACTIONS,
            puffer.as_mut_ptr().cast(),
            laenge,
            &raw mut noetig,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the call wrote a SERVICE_FAILURE_ACTIONSW at the start of the buffer, which is aligned to 8.
    let info = unsafe { puffer.as_ptr().cast::<Fehleraktionen>().read() };
    let anzahl = usize::try_from(info.anzahl).unwrap_or(usize::MAX);
    let aktionen = if anzahl == 0 {
        Vec::new()
    } else {
        // the list must lie in the buffer (the call places it behind the structure)
        let anfang = puffer.as_ptr().addr();
        let ende = anfang + puffer.len() * 8;
        let von = info.aktionen.addr();
        let bis = anzahl
            .checked_mul(size_of::<konfig::Aktion>())
            .and_then(|n| von.checked_add(n));
        if von < anfang || bis.is_none_or(|b| b > ende) || von % align_of::<konfig::Aktion>() != 0 {
            return Err(io::Error::other("die Aktionen liegen nicht in der Antwort"));
        }
        // SAFETY: `anzahl` actions at `info.aktionen`, which lie in `puffer` and are aligned (checked above).
        unsafe { std::slice::from_raw_parts(info.aktionen.cast_const(), anzahl) }.to_vec()
    };
    let mut schalter = AktionsSchalter {
        auch_ohne_absturz: 0,
    };
    // SAFETY: as above; `schalter` is a SERVICE_FAILURE_ACTIONS_FLAG of 4 bytes and lives for the call.
    if unsafe {
        QueryServiceConfig2W(
            dienst.0,
            konfig::SERVICE_CONFIG_FAILURE_ACTIONS_FLAG,
            (&raw mut schalter).cast(),
            4,
            &raw mut noetig,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok((
        info.ruecksetzen_s,
        aktionen,
        schalter.auch_ohne_absturz != 0,
    ))
}

/// The state and the account of the service `name`, for `wb pruefen`. `Ok(None)` when no service of this name is registered
/// (`ERROR_SERVICE_DOES_NOT_EXIST`); that is the only error code read as an answer. Any other failure is an error, so the caller
/// cannot take it for a missing service. The service is opened with `SERVICE_QUERY_STATUS | SERVICE_QUERY_CONFIG` and the service
/// control manager with `SC_MANAGER_CONNECT`: no right to change anything, none to start or stop. The standard list of a service
/// gives these rights to every logged on person (hergeleitet, not measured on `wb-halter`); a service with another list answers 5.
///
/// # Errors
/// The service control manager or the service cannot be opened (other than a missing service), a query fails, or an answer has not
/// the expected form ([`dienstlage::zustand_aus_status`], [`dienstlage::konto_aus_puffer`]).
pub fn dienst_lesen(name: &str) -> io::Result<Option<DienstLage>> {
    let (_verwaltung, dienst) =
        match dienst_oeffnen(name, SERVICE_QUERY_CONFIG | SERVICE_QUERY_STATUS) {
            Ok(paar) => paar,
            Err(e) if e.raw_os_error() == Some(ERROR_SERVICE_DOES_NOT_EXIST) => return Ok(None),
            Err(e) => return Err(e),
        };
    let mut woerter = [0_u32; STATUS_WOERTER];
    let mut noetig = 0_u32;
    // SAFETY: a service handle with `SERVICE_QUERY_STATUS`; the buffer is the nine words of `SERVICE_STATUS_PROCESS`, as long as
    // `laenge` says (36 bytes) and aligned to 4, and lives for the call.
    if unsafe {
        QueryServiceStatusEx(
            dienst.0,
            SC_STATUS_PROCESS_INFO,
            woerter.as_mut_ptr().cast(),
            u32::try_from(size_of_val(&woerter)).unwrap_or(0),
            &raw mut noetig,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    let zustand = dienstlage::zustand_aus_status(&woerter)
        .ok_or_else(|| io::Error::other("der Status des Dienstes hat nicht die erwartete Form"))?;
    let mut puffer = vec![0_u64; KONFIG_PUFFER / 8];
    // SAFETY: a service handle with `SERVICE_QUERY_CONFIG`; the buffer is as long as `laenge` says (the documented maximum of the
    // answer), aligned to 8, and lives for the call. The strings of the answer lie in this buffer; the call keeps no pointer.
    if unsafe {
        QueryServiceConfigW(
            dienst.0,
            puffer.as_mut_ptr().cast(),
            u32::try_from(KONFIG_PUFFER).unwrap_or(0),
            &raw mut noetig,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    let konto = dienstlage::konto_aus_puffer(&puffer, puffer.as_ptr().addr())
        .ok_or_else(|| io::Error::other("das Konto des Dienstes liegt nicht in der Antwort"))?;
    Ok(Some(DienstLage { zustand, konto }))
}

/// Unit tests of the system part without the service control manager: the taking of handles, the stop event, one connection of
/// an own pipe (deadline, cancel, write past the buffer, the session of the client), and the server loop with an admission that
/// refuses. Each test uses its own pipe name and events. They run in every test build under Windows.
#[cfg(test)]
// two tests print their measured line (`GEMESSEN`) on stderr
#[allow(clippy::print_stderr)]
mod tests {
    use super::*;
    use std::io::Read as _;
    use std::os::windows::io::AsHandle as _;
    use std::sync::atomic::AtomicUsize;
    use std::time::Duration;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn ProcessIdToSessionId(pid: u32, sitzung: *mut u32) -> i32;
    }

    /// A pipe name of this test program.
    fn name(wofuer: &str) -> String {
        format!(
            r"\\.\pipe\wb-dienstrahmen-test-{}-{wofuer}",
            std::process::id()
        )
    }

    /// One instance of an own pipe (overlapped, byte mode, buffers of `puffer` bytes, default security).
    fn instanz(name: &str, puffer: u32) -> OwnedHandle {
        let n = breit(name);
        // SAFETY: `n` ends with NUL; no security attributes; the handle goes into an `OwnedHandle` at once.
        let h = unsafe {
            CreateNamedPipeW(
                n.as_ptr(),
                pipe::oeffnungsart(true),
                0,
                1,
                puffer,
                puffer,
                0,
                std::ptr::null(),
            )
        };
        besitzen(h).expect("pipe instance")
    }

    /// The client end of the pipe `name`; tries again while every instance is busy.
    fn client(name: &str) -> std::fs::File {
        let bis = Instant::now() + Duration::from_secs(5);
        loop {
            match std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(name)
            {
                Ok(f) => return f,
                Err(e) if Instant::now() < bis => {
                    let _ = e;
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(e) => panic!("client of {name}: {e}"),
            }
        }
    }

    /// A connected connection of an own pipe and its client.
    fn paar(wofuer: &str, puffer: u32) -> (WinVerbindung, std::fs::File) {
        stop_ereignis().expect("stop event");
        let n = name(wofuer);
        let pipe = instanz(&n, puffer);
        let c = client(&n);
        let nie = ereignis().expect("event");
        assert!(matches!(
            verbinden(&pipe, nie.as_raw_handle()),
            Warten::Verbunden
        ));
        let v = WinVerbindung {
            pipe,
            ereignis: ereignis().expect("event"),
            stop: stop(),
        };
        (v, c)
    }

    #[test]
    fn besitzen_ohne_ungueltige() {
        assert!(besitzen(std::ptr::null_mut()).is_none());
        // INVALID_HANDLE_VALUE
        assert!(besitzen(-1_isize as Handle).is_none());
        assert!(ereignis().is_ok());
    }

    /// The stop event exists once and is not signalled outside a service; an own event ends a wait when it is signalled.
    #[test]
    fn stop_ereignis_einmal() {
        let a = stop_ereignis().expect("stop event").as_raw_handle();
        let b = stop_ereignis().expect("stop event").as_raw_handle();
        assert_eq!(a, b);
        assert_eq!(stop(), a);
        assert!(!gestoppt(a, 0));
        let ev = ereignis().expect("event");
        assert!(!gestoppt(ev.as_raw_handle(), 0));
        // SAFETY: the own event of this test.
        unsafe { SetEvent(ev.as_raw_handle()) };
        assert!(gestoppt(ev.as_raw_handle(), 0));
        let halt = Stop {
            griff: ev.as_raw_handle(),
            _leben: PhantomData,
        };
        assert!(halt.gestoppt(0));
    }

    /// Started by anything but the service control manager (this test program), the dispatcher fails: exit code 69.
    #[test]
    fn starten_ohne_dienststeuerung() {
        struct Nie;
        impl Dienst for Nie {
            const NAME: &'static str = "wb-dienstrahmen-test";
            const PIPE: &'static str = r"\\.\pipe\wb-dienstrahmen-test-nie";
            type Platz<'a> = ();
            fn sddl(&self, _eigen: &str) -> String {
                String::new()
            }
            fn pruefen(&self) -> Result<(), Startfehler> {
                Ok(())
            }
            fn vorbereiten(&self) -> io::Result<()> {
                Ok(())
            }
            fn zulassen(&self, _sitzung: u32, _stop: Stop<'_>) -> Option<()> {
                None
            }
            fn bedienen(&self, _verbindung: &mut WinVerbindung, _platz: &()) {}
        }
        static NIE: Nie = Nie;
        struct Anders(#[allow(dead_code)] u64);
        impl Dienst for Anders {
            const NAME: &'static str = "wb-dienstrahmen-test-anders";
            const PIPE: &'static str = r"\\.\pipe\wb-dienstrahmen-test-anders";
            type Platz<'a> = ();
            fn sddl(&self, _eigen: &str) -> String {
                String::new()
            }
            fn pruefen(&self) -> Result<(), Startfehler> {
                Ok(())
            }
            fn vorbereiten(&self) -> io::Result<()> {
                Ok(())
            }
            fn zulassen(&self, _sitzung: u32, _stop: Stop<'_>) -> Option<()> {
                None
            }
            fn bedienen(&self, _verbindung: &mut WinVerbindung, _platz: &()) {}
        }
        static ANDERS: Anders = Anders(7);
        assert_eq!(
            format!("{:?}", starten(&NIE)),
            format!("{:?}", ExitCode::from(crate::NICHT_GESTARTET))
        );
        // a second start, with another type, ends with a fault and leaves the service of the first one in place
        assert_eq!(
            format!("{:?}", starten(&ANDERS)),
            format!("{:?}", ExitCode::FAILURE)
        );
        assert_eq!(
            DIENST.load(Ordering::SeqCst).cast_const(),
            std::ptr::from_ref(&NIE).cast::<c_void>()
        );
    }

    /// A read past its deadline is cancelled: the line written afterwards goes to the next read, not to the cancelled one.
    #[test]
    fn lesen_nach_frist_abgebrochen() {
        let (mut v, mut c) = paar("frist", 4096);
        let mut puffer = [0_u8; 64];
        assert!(matches!(
            v.lesen(&mut puffer, Instant::now() + Duration::from_millis(50)),
            Lesen::Frist
        ));
        c.write_all(b"abc\n").expect("write");
        let r = v.lesen(&mut puffer, Instant::now() + Duration::from_secs(2));
        assert!(matches!(r, Lesen::Stueck(4)), "the next read gets the line");
        assert_eq!(&puffer[..4], b"abc\n");
    }

    /// A read waits up to its deadline for a line that comes later.
    #[test]
    fn lesen_wartet_bis_zur_frist() {
        let (mut v, mut c) = paar("spaet", 4096);
        let schreiber = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            c.write_all(b"spaet\n").expect("write");
            c
        });
        let mut puffer = [0_u8; 64];
        let r = v.lesen(&mut puffer, Instant::now() + Duration::from_secs(3));
        let _c = schreiber.join().expect("writer");
        assert!(matches!(r, Lesen::Stueck(6)));
    }

    /// An answer longer than the buffer of the instance: the write waits for the client, up to [`pipe::SCHREIBFRIST`], and
    /// reports it.
    #[test]
    fn schreiben_ueber_den_puffer() {
        let (mut v, mut c) = paar("gross", 512);
        let leser = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            let mut alles = vec![0_u8; 65536];
            c.read_exact(&mut alles).expect("read");
            alles
        });
        let zeile = vec![b'x'; 65536];
        assert!(v.schreiben(&zeile), "the whole answer is written");
        assert_eq!(leser.join().expect("reader"), zeile);
    }

    #[test]
    fn verbinden_endet_am_stop() {
        let pipe = instanz(&name("stop"), 4096);
        let stop = ereignis().expect("event");
        // SAFETY: the own event of this test.
        unsafe { SetEvent(stop.as_raw_handle()) };
        assert!(matches!(
            verbinden(&pipe, stop.as_raw_handle()),
            Warten::Stop
        ));
    }

    /// The client of a connection is in the session of this program.
    #[test]
    fn client_sitzung_ist_die_eigene() {
        let (v, _c) = paar("sitzung", 4096);
        let mut eigene = u32::MAX;
        // SAFETY: the own process id; `eigene` receives its session.
        assert_ne!(
            unsafe { ProcessIdToSessionId(std::process::id(), &raw mut eigene) },
            0
        );
        eprintln!("client_sitzung: GEMESSEN eigene={eigene}");
        assert_eq!(client_sitzung(&v.pipe), Some(eigene));
    }

    /// A service that admits `frei` connections and answers each with one line; it counts the admissions it refused.
    struct Zaehler {
        frei: AtomicUsize,
        abgelehnt: AtomicUsize,
    }

    impl Dienst for Zaehler {
        const NAME: &'static str = "wb-dienstrahmen-test";
        const PIPE: &'static str = r"\\.\pipe\wb-dienstrahmen-test-zaehler";
        type Platz<'a> = u32;
        fn sddl(&self, _eigen: &str) -> String {
            String::new()
        }
        fn pruefen(&self) -> Result<(), Startfehler> {
            Ok(())
        }
        fn vorbereiten(&self) -> io::Result<()> {
            Ok(())
        }
        fn zulassen(&self, sitzung: u32, _stop: Stop<'_>) -> Option<u32> {
            if self
                .frei
                .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1))
                .is_ok()
            {
                Some(sitzung)
            } else {
                self.abgelehnt.fetch_add(1, Ordering::SeqCst);
                None
            }
        }
        fn bedienen(&self, verbindung: &mut WinVerbindung, sitzung: &u32) {
            let mut b = [0_u8; 16];
            if let Lesen::Stueck(_) =
                verbindung.lesen(&mut b, Instant::now() + Duration::from_secs(3))
            {
                let _ = verbindung.schreiben(format!("sitzung {sitzung}\n").as_bytes());
            }
        }
    }

    /// The server loop on an own pipe: an admitted connection is served in its thread, a refused one is closed at once without
    /// an answer; the loop ends at the stop with `Ok`.
    #[test]
    fn laufen_bedient_und_schliesst_abgelehnte() {
        stop_ereignis().expect("stop event");
        let n = name("laufen");
        let server = Server::neu(&n, "D:(A;;GA;;;WD)").expect("server");
        let erste = server.instanz(true).expect("first instance");
        // the first instance holds the name: a second first instance fails with error 5
        assert_eq!(
            server.instanz(true).map(drop).map_err(|e| e.raw_os_error()),
            Err(Some(5))
        );
        let stop = ereignis().expect("event");
        let stop_roh = stop.as_raw_handle() as usize;
        let dienst = Zaehler {
            frei: AtomicUsize::new(1),
            abgelehnt: AtomicUsize::new(0),
        };
        let n2 = n.clone();
        let clients = std::thread::spawn(move || {
            let mut erster = client(&n2);
            erster.write_all(b"x\n").expect("write");
            let mut antwort = String::new();
            erster.read_to_string(&mut antwort).expect("read");
            let mut zweiter = client(&n2);
            let t0 = Instant::now();
            let mut b = [0_u8; 1];
            let r = zweiter.read(&mut b);
            let ms = t0.elapsed().as_millis();
            // SAFETY: the stop event of this test, alive until the loop has ended.
            unsafe { SetEvent(stop_roh as Handle) };
            (antwort, r.map_err(|e| e.raw_os_error()), ms)
        });
        let aus = server.laufen(erste, stop.as_handle(), &dienst);
        let (antwort, r, ms) = clients.join().expect("clients");
        eprintln!("laufen: GEMESSEN antwort={antwort:?} zweiter={r:?} ms={ms}");
        assert!(aus.is_ok(), "{aus:?}");
        assert!(antwort.starts_with("sitzung "), "{antwort:?}");
        assert!(
            matches!(r, Ok(0) | Err(Some(109 | 232))),
            "closed without an answer: {r:?}"
        );
        assert!(ms < 1500, "closed at once: {ms} ms");
        assert_eq!(dienst.abgelehnt.load(Ordering::SeqCst), 1);
    }

    /// A service whose connection reads with a deadline of 30 s and marks that it was served.
    struct Haengt {
        bedient: AtomicUsize,
    }

    impl Dienst for Haengt {
        const NAME: &'static str = "wb-dienstrahmen-test-haengt";
        const PIPE: &'static str = r"\\.\pipe\wb-dienstrahmen-test-haengt";
        type Platz<'a> = ();
        fn sddl(&self, _eigen: &str) -> String {
            String::new()
        }
        fn pruefen(&self) -> Result<(), Startfehler> {
            Ok(())
        }
        fn vorbereiten(&self) -> io::Result<()> {
            Ok(())
        }
        fn zulassen(&self, _sitzung: u32, _stop: Stop<'_>) -> Option<()> {
            Some(())
        }
        fn bedienen(&self, verbindung: &mut WinVerbindung, _platz: &()) {
            self.bedient.fetch_add(1, Ordering::SeqCst);
            let mut b = [0_u8; 16];
            let _ = verbindung.lesen(&mut b, Instant::now() + Duration::from_secs(30));
        }
    }

    /// The stop event given to `laufen` ends an open connection, not its deadline: a connection that reads with 30 s ends
    /// right after the event of this test is set (the global stop event stays unset), and the loop returns.
    #[test]
    fn laufen_endet_offene_verbindungen_am_ereignis() {
        let n = name("haengt");
        let server = Server::neu(&n, "D:(A;;GA;;;WD)").expect("server");
        let erste = server.instanz(true).expect("first instance");
        let eigenes = ereignis().expect("event");
        let eigenes_adresse = eigenes.as_raw_handle().expose_provenance();
        let dienst = Haengt {
            bedient: AtomicUsize::new(0),
        };
        std::thread::scope(|s| {
            let dienst = &dienst;
            let n2 = n.clone();
            let client = s.spawn(move || {
                let mut c = client(&n2);
                let bis = Instant::now() + Duration::from_secs(5);
                while dienst.bedient.load(Ordering::SeqCst) == 0 && Instant::now() < bis {
                    std::thread::sleep(Duration::from_millis(10));
                }
                let t0 = Instant::now();
                // SAFETY: the stop event of this test, alive until the loop has ended.
                unsafe { SetEvent(std::ptr::with_exposed_provenance_mut(eigenes_adresse)) };
                let mut b = [0_u8; 1];
                let r = c.read(&mut b);
                (t0, r.map_err(|e| e.raw_os_error()))
            });
            let aus = server.laufen(erste, eigenes.as_handle(), dienst);
            let ende = Instant::now();
            let (t0, r) = client.join().expect("client");
            let ms = ende.saturating_duration_since(t0).as_millis();
            eprintln!(
                "laufen_am_ereignis: GEMESSEN bedient={} ms={ms} client={r:?} global_gestoppt={}",
                dienst.bedient.load(Ordering::SeqCst),
                gestoppt(stop(), 0)
            );
            assert!(aus.is_ok(), "{aus:?}");
            assert_eq!(dienst.bedient.load(Ordering::SeqCst), 1);
            assert!(!gestoppt(stop(), 0), "the global stop event stays unset");
            assert!(ms < 2000, "the connection ended at the event: {ms} ms");
        });
    }

    /// A service whose first connection panics in `bedienen`; the next one answers `ok`. It counts the calls of `nach_panik`.
    struct Panikt {
        bedient: AtomicUsize,
        nach_panik: AtomicUsize,
    }

    impl Dienst for Panikt {
        const NAME: &'static str = "wb-dienstrahmen-test-panikt";
        const PIPE: &'static str = r"\\.\pipe\wb-dienstrahmen-test-panikt";
        type Platz<'a> = ();
        fn sddl(&self, _eigen: &str) -> String {
            String::new()
        }
        fn pruefen(&self) -> Result<(), Startfehler> {
            Ok(())
        }
        fn vorbereiten(&self) -> io::Result<()> {
            Ok(())
        }
        fn zulassen(&self, _sitzung: u32, _stop: Stop<'_>) -> Option<()> {
            Some(())
        }
        fn bedienen(&self, verbindung: &mut WinVerbindung, _platz: &()) {
            let n = self.bedient.fetch_add(1, Ordering::SeqCst);
            let mut b = [0_u8; 16];
            let _ = verbindung.lesen(&mut b, Instant::now() + Duration::from_secs(3));
            assert!(n != 0, "test: the first connection panics");
            let _ = verbindung.schreiben(b"ok\n");
        }
        fn nach_panik(&self) {
            self.nach_panik.fetch_add(1, Ordering::SeqCst);
        }
    }

    /// U1 (decision of the orchestrator, 02.12.2026): a panic in `bedienen` closes only that connection. The service runs on;
    /// a second client is served, and `laufen` returns `Ok` instead of resuming the panic in `dienst_haupt` (which would abort
    /// the process). That the test binary reaches its asserts is itself the proof that the process did not abort. The hook
    /// [`Dienst::nach_panik`] runs once, for the caught panic only (decision of the orchestrator, 02.12.2026).
    #[test]
    fn eine_panik_schliesst_nur_die_verbindung() {
        let n = name("panikt");
        let server = Server::neu(&n, "D:(A;;GA;;;WD)").expect("server");
        let erste = server.instanz(true).expect("first instance");
        let stop = ereignis().expect("event");
        let stop_roh = stop.as_raw_handle() as usize;
        let dienst = Panikt {
            bedient: AtomicUsize::new(0),
            nach_panik: AtomicUsize::new(0),
        };
        let n2 = n.clone();
        let clients = std::thread::spawn(move || {
            // the first connection: it panics in `bedienen` after the read, so nothing is read back
            let mut erster = client(&n2);
            erster.write_all(b"x\n").expect("write");
            let mut leer = Vec::new();
            let _ = erster.read_to_end(&mut leer);
            // the second connection: the service still runs and answers
            let mut zweiter = client(&n2);
            zweiter.write_all(b"y\n").expect("write");
            let mut antwort = String::new();
            let r = zweiter.read_to_string(&mut antwort);
            // SAFETY: the stop event of this test, alive until the loop has ended.
            unsafe { SetEvent(stop_roh as Handle) };
            (leer, antwort, r.is_ok())
        });
        let aus = server.laufen(erste, stop.as_handle(), &dienst);
        let (leer, antwort, _) = clients.join().expect("clients");
        eprintln!(
            "panik: GEMESSEN erste_antwort={} zweite={antwort:?} bedient={}",
            leer.len(),
            dienst.bedient.load(Ordering::SeqCst)
        );
        assert!(aus.is_ok(), "the loop ended without the panic: {aus:?}");
        assert!(leer.is_empty(), "the panicked connection sent nothing");
        assert_eq!(antwort, "ok\n", "the second connection was served");
        assert_eq!(dienst.bedient.load(Ordering::SeqCst), 2);
        // the hook ran once, for the one caught panic, and not for the connection that was served
        assert_eq!(dienst.nach_panik.load(Ordering::SeqCst), 1);
    }

    /// The configuration of a service that does not exist fails with `ERROR_SERVICE_DOES_NOT_EXIST` (1060), or with 5 without
    /// the rights of an administrator; it never succeeds.
    #[test]
    fn konfiguration_ohne_dienst() {
        let name = "wb-dienstrahmen-test-gibt-es-nicht";
        for r in [rechte_setzen(name), wiederanlauf_setzen(name)] {
            let code = r.map_err(|e| e.raw_os_error());
            assert!(matches!(code, Err(Some(1060 | 5))), "{code:?}");
        }
        let code = wiederanlauf_lesen(name).map_err(|e| e.raw_os_error());
        assert!(matches!(code, Err(Some(1060 | 5))), "{code:?}");
    }

    /// A name that is no service reads as "not registered" (1060), the one code that is an answer; with another failure (5 without
    /// the right to open the service control manager) the read is an error. It never gives a state of a missing service.
    #[test]
    fn lesen_ohne_dienst() {
        match dienst_lesen("wb-dienstrahmen-test-gibt-es-nicht") {
            Ok(None) => {}
            Err(e) => assert!(matches!(e.raw_os_error(), Some(5)), "{e:?}"),
            Ok(Some(lage)) => panic!("a service that does not exist has a state: {lage:?}"),
        }
    }

    /// A service every Windows has (`EventLog`) reads with a state of its own and an account; the person needs no administrator.
    #[test]
    fn lesen_eines_vorhandenen_dienstes() {
        let lage = dienst_lesen("EventLog")
            .expect("the read of EventLog")
            .expect("EventLog is registered");
        assert_eq!(lage.laeuft(), Some(true), "{lage:?}");
        assert!(
            lage.konto.to_ascii_lowercase().contains("localservice"),
            "{lage:?}"
        );
    }
}
