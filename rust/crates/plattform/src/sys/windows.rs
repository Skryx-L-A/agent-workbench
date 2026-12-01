//! Windows: the service frame and the control pipe (contract `windows-einschluss`, section "Steuer-Pipe des Plattformdienstes").
//! Every `unsafe` of the crate stands here; every block names what it relies on. The values of the declarations below are the
//! values of the Windows SDK (`winsvc.h`, `winbase.h`, `winnt.h`, `winerror.h`, `sddl.h`).
//!
//! Rules of the module: every handle goes into an [`OwnedHandle`] at once, except the stop event, which lives until the end of
//! the process (the handler of the service control manager may use it at any time); every memory from `LocalAlloc` of the
//! system is freed with `LocalFree` in the function that got it, or by [`Beschreibung`]; every [`Ueberlappt`] lives on the stack
//! of one function and is waited for before the function returns, also after `CancelIoEx`.
//!
//! - The frame: `StartServiceCtrlDispatcherW` with one service `wb-plattform`, a handler for stop and shutdown, the states
//!   `START_PENDING`, `RUNNING`, `STOP_PENDING` and `STOPPED`. The exit code of the service is the Win32 code of the error that
//!   ended it (for example 5 when the name of the pipe was taken before the start), otherwise 0.
//! - The pipe: the first instance with `FILE_FLAG_FIRST_PIPE_INSTANCE`, each further one without it, all with the access list
//!   of [`steuerpipe::sddl`] and owned by the account of the service. One thread per connection; the next instance exists before
//!   a connection is handed on, so the name never disappears while the service runs. Right after the connection the service
//!   reads the session id of the client (`GetNamedPipeClientSessionId`, no impersonation) and takes a place of
//!   [`steuerpipe::Plaetze`]; a session that holds its share gets its connection closed at once, without an answer. The thread
//!   runs [`steuerpipe::bedienen`], which after the read also takes a place of the person (user SID); every wait of it (read,
//!   write, the time after the answer) ends at the stop event.

use std::ffi::c_void;
use std::io::{self, Write as _};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::process::ExitCode;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use crate::form::Ordner;
use crate::kern::{self, Eintrag, Hoerer, Kern, Prozessdaten, System, Token};
use crate::steuerpipe::{self, Aufrufer, Ausgang, Bediener, Lesen, OhneAufrufer, Verbindung};
use crate::systemdaten;

type Handle = *mut c_void;

/// The name of the service at the service control manager.
const DIENSTNAME: &str = "wb-plattform";

/// `SERVICE_TABLE_ENTRYW`.
#[repr(C)]
struct DienstEintrag {
    name: *mut u16,
    haupt: Option<unsafe extern "system" fn(u32, *mut *mut u16)>,
}

/// `SERVICE_STATUS`.
#[repr(C)]
struct DienstStatus {
    art: u32,
    zustand: u32,
    annahme: u32,
    code: u32,
    dienst_code: u32,
    schritt: u32,
    warten: u32,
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

/// `LPHANDLER_FUNCTION_EX`.
type Steuerung = unsafe extern "system" fn(u32, u32, *mut c_void, *mut c_void) -> u32;

#[link(name = "advapi32")]
unsafe extern "system" {
    fn StartServiceCtrlDispatcherW(tabelle: *const DienstEintrag) -> i32;
    fn RegisterServiceCtrlHandlerExW(
        name: *const u16,
        steuerung: Option<Steuerung>,
        kontext: *mut c_void,
    ) -> Handle;
    fn SetServiceStatus(status: Handle, wert: *const DienstStatus) -> i32;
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

/// `SERVICE_WIN32_OWN_PROCESS`.
const SERVICE_WIN32_OWN_PROCESS: u32 = 0x0000_0010;
/// `SERVICE_STOPPED`.
const SERVICE_STOPPED: u32 = 1;
/// `SERVICE_START_PENDING`.
const SERVICE_START_PENDING: u32 = 2;
/// `SERVICE_STOP_PENDING`.
const SERVICE_STOP_PENDING: u32 = 3;
/// `SERVICE_RUNNING`.
const SERVICE_RUNNING: u32 = 4;
/// `SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN`.
const ANNAHME_LAUFEND: u32 = 0x1 | 0x4;
/// `SERVICE_CONTROL_STOP`.
const SERVICE_CONTROL_STOP: u32 = 1;
/// `SERVICE_CONTROL_INTERROGATE`.
const SERVICE_CONTROL_INTERROGATE: u32 = 4;
/// `SERVICE_CONTROL_SHUTDOWN`.
const SERVICE_CONTROL_SHUTDOWN: u32 = 5;
/// `NO_ERROR`.
const NO_ERROR: u32 = 0;
/// `ERROR_CALL_NOT_IMPLEMENTED`: the answer of the handler to every other control.
const ERROR_CALL_NOT_IMPLEMENTED: u32 = 120;
/// `ERROR_BROKEN_PIPE`: the client closed its end.
const ERROR_BROKEN_PIPE: u32 = 109;
/// `ERROR_PIPE_CONNECTED`: a client connected between `CreateNamedPipeW` and `ConnectNamedPipe`.
const ERROR_PIPE_CONNECTED: u32 = 535;
/// `ERROR_IO_PENDING`.
const ERROR_IO_PENDING: u32 = 997;
/// `WAIT_OBJECT_0`.
const WAIT_OBJECT_0: u32 = 0;
/// `INFINITE`.
const UNENDLICH: u32 = 0xFFFF_FFFF;
/// `TOKEN_QUERY`.
const TOKEN_QUERY: u32 = 0x0008;
/// `TokenUser` of `TOKEN_INFORMATION_CLASS`.
const TOKEN_USER_KLASSE: i32 = 1;
/// `SDDL_REVISION_1`.
const SDDL_REVISION_1: u32 = 1;
/// `PIPE_UNLIMITED_INSTANCES`; the service itself serves at most [`steuerpipe::VERBINDUNGEN_MAX`] connections at a time.
const PIPE_UNLIMITED_INSTANCES: u32 = 255;
/// The buffer sizes of an instance (advisory): one line of a request and one answer.
const PUFFER: u32 = 8192;
/// The longest wait of the state `STOP_PENDING`. Every wait of a connection ends at the stop event, so a stop takes the time
/// of the cancelled operations, not a read limit; this value is only the bound reported to the service control manager.
const STOP_WARTEN_MS: u32 = 8000;
/// How long a written answer waits for the client to close its end before the service closes the instance (closing at once
/// could take the answer away from a client that has not read it yet).
const NACHLAUF: Duration = Duration::from_secs(3);
/// The deadline of writing one answer.
const SCHREIBFRIST: Duration = Duration::from_secs(3);

/// The handle of the status at the service control manager (`SERVICE_STATUS_HANDLE`), set once in [`dienst_haupt`].
static STATUS: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
/// The stop event; it is never closed (see the rules of the module).
static STOP: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
/// The check point of the pending states.
static SCHRITT: AtomicU32 = AtomicU32::new(0);
/// The Win32 code the service ended with; the exit code of the program follows it.
static ENDE: AtomicU32 = AtomicU32::new(0);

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

/// The program under Windows: hands the process to the service control manager. Started by anything else, the dispatcher fails
/// (`ERROR_FAILED_SERVICE_CONTROLLER_CONNECT`); then one line on stderr and exit code 69.
#[must_use]
pub fn starten() -> ExitCode {
    let mut name = breit(DIENSTNAME);
    let tabelle = [
        DienstEintrag {
            name: name.as_mut_ptr(),
            haupt: Some(dienst_haupt),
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
            "wb-plattform: nur als Windows-Dienst startbar; der Dienststeuerungs-Manager hat das Programm nicht gestartet (Fehler {code})"
        );
        return ExitCode::from(super::NICHT_WINDOWS);
    }
    if ENDE.load(Ordering::SeqCst) == NO_ERROR {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Reports a state to the service control manager.
fn melden(zustand: u32, code: u32, warten_ms: u32) {
    let griff = STATUS.load(Ordering::SeqCst);
    if griff.is_null() {
        return;
    }
    let ruhend = zustand == SERVICE_RUNNING || zustand == SERVICE_STOPPED;
    let status = DienstStatus {
        art: SERVICE_WIN32_OWN_PROCESS,
        zustand,
        annahme: if zustand == SERVICE_RUNNING {
            ANNAHME_LAUFEND
        } else {
            0
        },
        code,
        dienst_code: 0,
        schritt: if ruhend {
            0
        } else {
            SCHRITT.fetch_add(1, Ordering::SeqCst) + 1
        },
        warten: warten_ms,
    };
    // SAFETY: `griff` came from `RegisterServiceCtrlHandlerExW` and stays valid for the life of the service; `status` lives for
    // the call.
    unsafe { SetServiceStatus(griff, &raw const status) };
}

/// The handler of the service control manager: stop and shutdown signal the stop event.
unsafe extern "system" fn steuerung(
    befehl: u32,
    _art: u32,
    _daten: *mut c_void,
    _kontext: *mut c_void,
) -> u32 {
    match befehl {
        SERVICE_CONTROL_STOP | SERVICE_CONTROL_SHUTDOWN => {
            melden(SERVICE_STOP_PENDING, NO_ERROR, STOP_WARTEN_MS);
            let stop = STOP.load(Ordering::SeqCst);
            if !stop.is_null() {
                // SAFETY: the stop event is never closed (rules of the module).
                unsafe { SetEvent(stop) };
            }
            NO_ERROR
        }
        SERVICE_CONTROL_INTERROGATE => NO_ERROR,
        _ => ERROR_CALL_NOT_IMPLEMENTED,
    }
}

/// `ServiceMain`: registers the handler, serves the pipe until stop, reports the end.
unsafe extern "system" fn dienst_haupt(_anzahl: u32, _argumente: *mut *mut u16) {
    let name = breit(DIENSTNAME);
    // SAFETY: `name` ends with NUL and lives for the call; `steuerung` has the signature of `LPHANDLER_FUNCTION_EX`.
    let griff = unsafe {
        RegisterServiceCtrlHandlerExW(name.as_ptr(), Some(steuerung), std::ptr::null_mut())
    };
    if griff.is_null() {
        ENDE.store(letzter().max(1), Ordering::SeqCst);
        return;
    }
    STATUS.store(griff, Ordering::SeqCst);
    melden(SERVICE_START_PENDING, NO_ERROR, 3000);
    let code = match dienen() {
        Ok(()) => NO_ERROR,
        Err(e) => e
            .raw_os_error()
            .and_then(|c| u32::try_from(c).ok())
            .filter(|c| *c != 0)
            .unwrap_or(ERROR_CALL_NOT_IMPLEMENTED),
    };
    ENDE.store(code, Ordering::SeqCst);
    melden(SERVICE_STOPPED, code, 0);
}

/// The service between start and stop.
fn dienen() -> io::Result<()> {
    let stop = ereignis()?;
    let stop_roh = stop.as_raw_handle();
    // the event lives until the end of the process: the handler may signal it at any time
    std::mem::forget(stop);
    STOP.store(stop_roh, Ordering::SeqCst);
    let server = Server::neu()?;
    let erste = server.instanz(true)?;
    let system = WinSystem::neu()?;
    let port = system.port.as_raw_handle();
    // EP3: only the test build answers `projekt_neu` with success while the network limit does not exist
    let kern: &'static Kern<WinSystem> =
        Box::leak(Box::new(Kern::neu(system, cfg!(feature = "ohne_filter"))));
    let _ = KERN.set(kern);
    // the completion port lives in the core until the end of the process; the thread ends at the stop
    let port_faden = port as usize;
    std::thread::Builder::new().spawn(move || port_lesen(port_faden as Handle))?;
    melden(SERVICE_RUNNING, NO_ERROR, 0);
    server.laufen(erste, stop_roh, kern);
    Ok(())
}

/// A security descriptor from `ConvertStringSecurityDescriptorToSecurityDescriptorW`, freed with `LocalFree`.
struct Beschreibung(*mut c_void);

impl Drop for Beschreibung {
    fn drop(&mut self) {
        // SAFETY: the memory came from the conversion (`LocalAlloc`) and is freed once, here.
        unsafe { LocalFree(self.0) };
    }
}

/// The text of a SID.
fn sid_text(sid: *const c_void) -> io::Result<String> {
    let mut text: *mut u16 = std::ptr::null_mut();
    // SAFETY: `sid` points to a valid SID inside a buffer the caller holds for the call; `text` receives memory of `LocalAlloc`.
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
fn token_nutzer(token: &OwnedHandle) -> io::Result<String> {
    // TOKEN_USER is a SID_AND_ATTRIBUTES (pointer and flags) followed by the SID; 512 bytes hold the largest SID (68 bytes)
    let mut puffer = vec![0_u64; 64];
    let laenge = u32::try_from(puffer.len() * 8).unwrap_or(0);
    let mut noetig = 0_u32;
    // SAFETY: valid token handle with `TOKEN_QUERY`; the buffer is as long as `laenge` says, aligned to 8 bytes, and lives for the
    // call.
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
    sid_text(sid)
}

/// The SID of the account of the own process (under the service control manager the SID of `NT SERVICE\wb-plattform`).
fn eigene_sid() -> io::Result<String> {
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
}

/// The server of the control pipe.
struct Server {
    name: Vec<u16>,
    beschreibung: Beschreibung,
}

impl Server {
    fn neu() -> io::Result<Self> {
        let text = breit(&steuerpipe::sddl(&eigene_sid()?));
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
            name: breit(steuerpipe::NAME),
            beschreibung: Beschreibung(sd),
        })
    }

    /// One instance of the pipe; the first with `FILE_FLAG_FIRST_PIPE_INSTANCE` ([`steuerpipe::oeffnungsart`]).
    fn instanz(&self, erste: bool) -> io::Result<OwnedHandle> {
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
                steuerpipe::oeffnungsart(erste),
                steuerpipe::PIPE_ART,
                PIPE_UNLIMITED_INSTANCES,
                PUFFER,
                PUFFER,
                0,
                &raw const sa,
            )
        };
        besitzen(h).ok_or_else(io::Error::last_os_error)
    }

    /// The next instance; tries again every 100 ms until it exists or the service stops (`None`). The instance before stays
    /// open meanwhile, so the name of the pipe stays taken.
    fn naechste(&self, stop: Handle) -> Option<OwnedHandle> {
        loop {
            if let Ok(h) = self.instanz(false) {
                return Some(h);
            }
            if gestoppt(stop, 100) {
                return None;
            }
        }
    }

    /// Accepts connections until the stop event; each connection gets a thread with a place of [`steuerpipe::Plaetze`]. Waits
    /// for every thread at the end; each of them ends at the stop event.
    fn laufen<B: Bediener + Sync>(&self, erste: OwnedHandle, stop: Handle, bediener: &B) {
        let plaetze = &steuerpipe::Plaetze::default();
        std::thread::scope(|s| {
            let mut aktuell = erste;
            loop {
                match verbinden(&aktuell, stop) {
                    Warten::Stop => break,
                    Warten::Verbunden => {
                        // the next instance first, so the name of the pipe stays taken
                        let Some(naechste) = self.naechste(stop) else {
                            break;
                        };
                        let verbindung = std::mem::replace(&mut aktuell, naechste);
                        // without the session of the client, or when that session holds its share: closed without an answer
                        let Some(sitzung) = client_sitzung(&verbindung) else {
                            continue;
                        };
                        let platz = loop {
                            if let Some(p) = plaetze.nehmen(sitzung) {
                                break Some(p);
                            }
                            // all places taken by other sessions: the connection waits for a free one
                            if plaetze.sitzung_voll(sitzung) || gestoppt(stop, 10) {
                                break None;
                            }
                        };
                        let Some(platz) = platz else {
                            continue;
                        };
                        let _ = std::thread::Builder::new().spawn_scoped(s, move || {
                            let _platz = platz;
                            bedienen(verbindung, bediener, plaetze);
                        });
                    }
                    Warten::Fehler => {
                        // the client went away before it was served; a fresh instance replaces this one (the new one first)
                        let Some(naechste) = self.naechste(stop) else {
                            break;
                        };
                        aktuell = naechste;
                        if gestoppt(stop, 10) {
                            break;
                        }
                    }
                }
            }
            drop(aktuell);
        });
    }
}

/// The session id of the client of a connected instance (`GetNamedPipeClientSessionId`); `None` if it cannot be read.
fn client_sitzung(instanz: &OwnedHandle) -> Option<u32> {
    let mut sitzung = 0_u32;
    // SAFETY: the own instance with a connected client; `sitzung` receives the session id. No impersonation is needed.
    (unsafe { GetNamedPipeClientSessionId(instanz.as_raw_handle(), &raw mut sitzung) } != 0)
        .then_some(sitzung)
}

/// The stop event (never closed, see the rules of the module).
fn stop() -> Handle {
    STOP.load(Ordering::SeqCst)
}

/// Whether the stop event is signalled, waiting at most `ms`.
fn gestoppt(stop: Handle, ms: u32) -> bool {
    // SAFETY: the stop event is never closed (rules of the module).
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
            let w = unsafe { WaitForMultipleObjects(2, griffe.as_ptr(), 0, UNENDLICH) };
            if w == WAIT_OBJECT_0 {
                let mut n = 0_u32;
                // SAFETY: the operation of `ov` has ended (its event is signalled).
                if unsafe { GetOverlappedResult(h, &raw mut ov, &raw mut n, 0) } != 0 {
                    Warten::Verbunden
                } else {
                    Warten::Fehler
                }
            } else {
                // the stop event, or a failed wait: end, after the operation has ended (fail closed)
                abbrechen(h, &mut ov);
                Warten::Stop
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

/// The milliseconds until `bis`, rounded up; 0 when it has passed.
fn ms_bis(bis: Instant) -> u32 {
    let rest = bis.saturating_duration_since(Instant::now());
    u32::try_from(rest.as_micros().div_ceil(1000)).unwrap_or(UNENDLICH - 1)
}

/// One connection of the pipe.
struct WinVerbindung {
    pipe: OwnedHandle,
    ereignis: OwnedHandle,
}

impl WinVerbindung {
    /// Waits for the operation `ov` started with result `ok` until `bis`; cancels it past the deadline.
    fn warten(&self, ok: i32, ov: &mut Ueberlappt, bis: Instant) -> Io {
        let h = self.pipe.as_raw_handle();
        if ok == 0 {
            let e = letzter();
            if e != ERROR_IO_PENDING {
                return Io::Fehler(e);
            }
            let griffe = [self.ereignis.as_raw_handle(), stop()];
            // SAFETY: the event of `ov`, valid while `self` lives, and the stop event, which is never closed; past the deadline
            // and at the stop the operation is cancelled and waited for
            if unsafe { WaitForMultipleObjects(2, griffe.as_ptr(), 0, ms_bis(bis)) }
                != WAIT_OBJECT_0
            {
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

    /// After the answer: reads until the client closes its end, at most [`NACHLAUF`]; bytes after the answer are dropped.
    fn nachlauf(&mut self) {
        let bis = Instant::now() + NACHLAUF;
        let mut rest = [0_u8; 256];
        while let Lesen::Stueck(_) = self.lesen(&mut rest, bis) {}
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
        // SAFETY: the own instance, after its first read (`steuerpipe::bedienen` calls this only then; before, error 1368).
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
        let bis = Instant::now() + SCHREIBFRIST;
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

/// The thread of one connection: [`steuerpipe::bedienen`], then the end of the connection.
fn bedienen<B: Bediener>(pipe: OwnedHandle, bediener: &B, plaetze: &steuerpipe::Plaetze) {
    let Ok(ereignis) = ereignis() else {
        return;
    };
    let mut v = WinVerbindung { pipe, ereignis };
    if let Ausgang::Beantwortet {
        geschrieben: true, ..
    } = steuerpipe::bedienen(&mut v, bediener, Instant::now(), plaetze)
    {
        v.nachlauf();
    }
}

// ---- the system part of the runs (stages 9 to 13) -----------------------------------------------------------------------

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtQuerySystemInformation(
        klasse: u32,
        info: *mut c_void,
        laenge: u32,
        noetig: *mut u32,
    ) -> i32;
}

#[link(name = "iphlpapi")]
unsafe extern "system" {
    fn GetExtendedTcpTable(
        tabelle: *mut c_void,
        groesse: *mut u32,
        sortiert: i32,
        familie: u32,
        klasse: i32,
        reserviert: u32,
    ) -> u32;
}

#[link(name = "bcrypt")]
unsafe extern "system" {
    fn BCryptHash(
        verfahren: Handle,
        geheim: *const u8,
        geheim_laenge: u32,
        eingabe: *const u8,
        eingabe_laenge: u32,
        ausgabe: *mut u8,
        ausgabe_laenge: u32,
    ) -> i32;
}

#[link(name = "userenv")]
unsafe extern "system" {
    fn DeriveAppContainerSidFromAppContainerName(name: *const u16, sid: *mut *mut c_void) -> i32;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn FreeSid(sid: *mut c_void) -> *mut c_void;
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

/// `TokenCapabilities` of `TOKEN_INFORMATION_CLASS`.
const TOKEN_FAEHIGKEITEN: i32 = 30;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn OpenProcess(zugriff: u32, erben: i32, pid: u32) -> Handle;
    fn GetProcessTimes(
        prozess: Handle,
        start: *mut u64,
        ende: *mut u64,
        kern: *mut u64,
        nutzer: *mut u64,
    ) -> i32;
    fn IsProcessInJob(prozess: Handle, job: Handle, ergebnis: *mut i32) -> i32;
    fn GetExitCodeProcess(prozess: Handle, code: *mut u32) -> i32;
    fn CreateJobObjectW(sicherheit: *const c_void, name: *const u16) -> Handle;
    fn SetInformationJobObject(job: Handle, klasse: i32, info: *const c_void, laenge: u32) -> i32;
    fn QueryInformationJobObject(
        job: Handle,
        klasse: i32,
        info: *mut c_void,
        laenge: u32,
        noetig: *mut u32,
    ) -> i32;
    fn AssignProcessToJobObject(job: Handle, prozess: Handle) -> i32;
    fn TerminateJobObject(job: Handle, code: u32) -> i32;
    fn CreateIoCompletionPort(
        datei: Handle,
        port: Handle,
        schluessel: usize,
        faeden: u32,
    ) -> Handle;
    fn GetQueuedCompletionStatus(
        port: Handle,
        nachricht: *mut u32,
        schluessel: *mut usize,
        ov: *mut *mut Ueberlappt,
        ms: u32,
    ) -> i32;
}

/// `SystemProcessInformation`.
const SYSTEM_PROCESS_INFORMATION: u32 = 5;
/// `STATUS_INFO_LENGTH_MISMATCH`.
const STATUS_INFO_LENGTH_MISMATCH: i32 = 0xC000_0004_u32.cast_signed();
/// `AF_INET`, `AF_INET6`.
const AF_INET: u32 = 2;
const AF_INET6: u32 = 23;
/// `TCP_TABLE_OWNER_PID_LISTENER`, `TCP_TABLE_OWNER_PID_ALL`.
const TCP_TABLE_OWNER_PID_LISTENER: i32 = 3;
const TCP_TABLE_OWNER_PID_ALL: i32 = 5;
/// `STILL_ACTIVE`, the exit code of a process that runs.
const STILL_ACTIVE: u32 = 259;
/// `ERROR_INSUFFICIENT_BUFFER`, `ERROR_MORE_DATA`.
const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
const ERROR_MORE_DATA: u32 = 234;
/// `BCRYPT_SHA256_ALG_HANDLE`, a pseudo handle of `bcrypt.h` (Windows 10 and later).
const BCRYPT_SHA256_ALG_HANDLE: usize = 0x41;
/// `TokenIsAppContainer`, `TokenAppContainerSid` of `TOKEN_INFORMATION_CLASS`.
const TOKEN_IST_APPCONTAINER: i32 = 29;
const TOKEN_APPCONTAINER_SID: i32 = 31;
/// `JobObjectBasicAccountingInformation`, `JobObjectBasicProcessIdList`, `JobObjectAssociateCompletionPortInformation`,
/// `JobObjectExtendedLimitInformation` of `JOBOBJECTINFOCLASS`.
const JOB_ABRECHNUNG: i32 = 1;
const JOB_PID_LISTE: i32 = 3;
const JOB_ABSCHLUSSPORT: i32 = 7;
const JOB_GRENZEN_ERWEITERT: i32 = 9;
/// `JOB_OBJECT_MSG_ACTIVE_PROCESS_ZERO`.
const JOB_OBJECT_MSG_ACTIVE_PROCESS_ZERO: u32 = 4;
/// The most entries of the process list of a job the service asks for (as the starter of the service, 21a point 2).
const JOB_PIDS_MAX: usize = 262_144;
/// The exit code of the processes of a job the service ends itself.
const ENDE_DURCH_DIENST: u32 = 1;

/// `JOBOBJECT_ASSOCIATE_COMPLETION_PORT`.
#[repr(C)]
struct Abschlussport {
    schluessel: usize,
    port: Handle,
}

/// The core of the running service: set once in [`dienen`], read by the thread of the completion port and the watchers of
/// the callers. It lives until the end of the process.
static KERN: OnceLock<&'static Kern<WinSystem>> = OnceLock::new();

/// The system part under Windows; it holds the completion port of all security jobs.
struct WinSystem {
    port: OwnedHandle,
}

/// A security job; dropping it closes the job, and `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` ends every process in it.
struct WinJob(OwnedHandle);

impl WinSystem {
    fn neu() -> io::Result<Self> {
        // SAFETY: a new completion port without a file (`INVALID_HANDLE_VALUE`); the handle goes into an `OwnedHandle` at once.
        let p = unsafe { CreateIoCompletionPort(-1_isize as Handle, std::ptr::null_mut(), 0, 1) };
        Ok(Self {
            port: besitzen(p).ok_or_else(io::Error::last_os_error)?,
        })
    }

    /// One table of `familie` and `klasse` (`GetExtendedTcpTable`), the buffer grown until it fits.
    fn tcp_tabelle(familie: u32, klasse: i32) -> Option<Vec<u8>> {
        let mut groesse = 4096_u32;
        for _ in 0..8 {
            let mut puffer = vec![0_u64; usize::try_from(groesse).ok()?.div_ceil(8)];
            let mut n = groesse;
            // SAFETY: the buffer holds `n` bytes, aligned to 8, and lives for the call.
            let rc = unsafe {
                GetExtendedTcpTable(
                    puffer.as_mut_ptr().cast(),
                    &raw mut n,
                    0,
                    familie,
                    klasse,
                    0,
                )
            };
            if rc == NO_ERROR {
                let bytes: Vec<u8> = puffer.iter().flat_map(|w| w.to_le_bytes()).collect();
                return bytes.get(..usize::try_from(n).ok()?).map(<[u8]>::to_vec);
            }
            if rc != ERROR_INSUFFICIENT_BUFFER {
                return None;
            }
            groesse = n.max(groesse).checked_mul(2)?;
        }
        None
    }

    /// One query of a job into a buffer of `groesse` bytes; the bytes, or the Win32 code of the failure.
    fn job_abfrage(job: &WinJob, klasse: i32, groesse: usize) -> Result<Vec<u8>, u32> {
        let mut puffer = vec![0_u64; groesse.div_ceil(8)];
        let laenge = u32::try_from(groesse).map_err(|_| 0_u32)?;
        // SAFETY: a valid job handle; the buffer holds `laenge` bytes, aligned to 8, and lives for the call.
        if unsafe {
            QueryInformationJobObject(
                job.0.as_raw_handle(),
                klasse,
                puffer.as_mut_ptr().cast(),
                laenge,
                std::ptr::null_mut(),
            )
        } == 0
        {
            return Err(letzter());
        }
        Ok(puffer
            .iter()
            .flat_map(|w| w.to_le_bytes())
            .take(groesse)
            .collect())
    }
}

/// The token of an opened process (`TOKEN_QUERY`; only the agent, see [`kern::Token`]).
fn token_lesen(prozess: &OwnedHandle) -> Option<Token> {
    let mut t: Handle = std::ptr::null_mut();
    // SAFETY: a process handle with `PROCESS_QUERY_LIMITED_INFORMATION`; `t` receives a new handle.
    if unsafe { OpenProcessToken(prozess.as_raw_handle(), TOKEN_QUERY, &raw mut t) } == 0 {
        return None;
    }
    let t = besitzen(t)?;
    let nutzer = token_nutzer(&t).ok()?;
    let mut puffer = vec![0_u64; 64];
    let laenge = u32::try_from(puffer.len() * 8).ok()?;
    let mut noetig = 0_u32;
    // SAFETY: valid token with `TOKEN_QUERY`; the buffer holds `laenge` bytes, aligned to 8, and lives for the call.
    if unsafe {
        GetTokenInformation(
            t.as_raw_handle(),
            TOKEN_IST_APPCONTAINER,
            puffer.as_mut_ptr().cast(),
            laenge,
            &raw mut noetig,
        )
    } == 0
    {
        return None;
    }
    // the answer of `TokenIsAppContainer` is a DWORD in the low 32 bits of the first word
    let appcontainer = if puffer[0].trailing_zeros() >= 32 {
        None
    } else {
        // SAFETY: as above; the buffer then starts with a `TOKEN_APPCONTAINER_INFORMATION`, a pointer into the same buffer.
        if unsafe {
            GetTokenInformation(
                t.as_raw_handle(),
                TOKEN_APPCONTAINER_SID,
                puffer.as_mut_ptr().cast(),
                laenge,
                &raw mut noetig,
            )
        } == 0
        {
            return None;
        }
        // SAFETY: the first field of the buffer is the pointer to the SID inside it.
        let sid = unsafe { puffer.as_ptr().cast::<*const c_void>().read() };
        Some(sid_text(sid).ok()?)
    };
    let faehigkeiten = token_faehigkeiten(&t)?;
    Some(Token {
        nutzer,
        appcontainer,
        faehigkeiten,
    })
}

/// The capability SIDs of a token (`TokenCapabilities`, a `TOKEN_GROUPS`: the count, then `SID_AND_ATTRIBUTES` of 16 bytes).
fn token_faehigkeiten(t: &OwnedHandle) -> Option<Vec<String>> {
    let mut puffer = vec![0_u64; 512];
    let laenge = u32::try_from(puffer.len() * 8).ok()?;
    let mut noetig = 0_u32;
    // SAFETY: valid token with `TOKEN_QUERY`; the buffer holds `laenge` bytes, aligned to 8, and lives for the call.
    if unsafe {
        GetTokenInformation(
            t.as_raw_handle(),
            TOKEN_FAEHIGKEITEN,
            puffer.as_mut_ptr().cast(),
            laenge,
            &raw mut noetig,
        )
    } == 0
    {
        return None;
    }
    let zahl = usize::try_from(puffer[0] & 0xFFFF_FFFF).ok()?;
    // each entry takes two words after the first (the count and its padding); more than fit is a broken answer
    if zahl > (puffer.len() - 1) / 2 {
        return None;
    }
    (0..zahl)
        .map(|i| {
            // SAFETY: entry `i` lies in the buffer (checked above); its first word is the pointer to its SID inside the buffer.
            let sid = unsafe {
                puffer
                    .as_ptr()
                    .add(1 + 2 * i)
                    .cast::<*const c_void>()
                    .read()
            };
            sid_text(sid).ok()
        })
        .collect()
}

/// The start time of an opened process, whether it lies in a job and whether it still runs (`PROCESS_QUERY_LIMITED_INFORMATION`).
fn daten_lesen(prozess: &OwnedHandle) -> Option<Prozessdaten> {
    let (mut start, mut ende, mut k, mut u) = (0_u64, 0_u64, 0_u64, 0_u64);
    // SAFETY: a process handle with `PROCESS_QUERY_LIMITED_INFORMATION`; four FILETIME fields of the stack.
    if unsafe {
        GetProcessTimes(
            prozess.as_raw_handle(),
            &raw mut start,
            &raw mut ende,
            &raw mut k,
            &raw mut u,
        )
    } == 0
    {
        return None;
    }
    let mut im_job = 0_i32;
    // SAFETY: as above; a null job asks for any job.
    if unsafe {
        IsProcessInJob(
            prozess.as_raw_handle(),
            std::ptr::null_mut(),
            &raw mut im_job,
        )
    } == 0
    {
        return None;
    }
    let mut code = 0_u32;
    // SAFETY: as above; the exit code goes into a field of the stack.
    if unsafe { GetExitCodeProcess(prozess.as_raw_handle(), &raw mut code) } == 0 {
        return None;
    }
    // a process that ended with the code 259 is told apart by its signalled handle where the handle has `SYNCHRONIZE` (the
    // caller of `lauf_start`); without it (a peer, `kern::RECHTE_PEER`) the wait fails, and only the exit code counts
    // SAFETY: as above; a wait of 0 ms.
    let warten = unsafe { WaitForSingleObject(prozess.as_raw_handle(), 0) };
    Some(Prozessdaten {
        start,
        im_job: im_job != 0,
        lebt: code == STILL_ACTIVE && warten != WAIT_OBJECT_0,
    })
}

impl System for WinSystem {
    type Griff = OwnedHandle;
    type Job = WinJob;

    fn projekt_sid(&self, nutzer: &str, ordner: &Ordner) -> Option<String> {
        let eingabe = systemdaten::name_eingabe(nutzer, ordner.as_str());
        let mut hash = [0_u8; 32];
        // SAFETY: the pseudo handle of SHA-256, no secret, the input and the output of 32 bytes live for the call.
        if unsafe {
            BCryptHash(
                BCRYPT_SHA256_ALG_HANDLE as Handle,
                std::ptr::null(),
                0,
                eingabe.as_ptr(),
                u32::try_from(eingabe.len()).ok()?,
                hash.as_mut_ptr(),
                32,
            )
        } != 0
        {
            return None;
        }
        let name = breit(&systemdaten::appcontainer_name(&hash));
        let mut sid: *mut c_void = std::ptr::null_mut();
        // SAFETY: `name` ends with NUL; `sid` receives memory freed with `FreeSid` below.
        if unsafe { DeriveAppContainerSidFromAppContainerName(name.as_ptr(), &raw mut sid) } != 0
            || sid.is_null()
        {
            return None;
        }
        let text = sid_text(sid);
        // SAFETY: the SID of the call above, freed once.
        unsafe { FreeSid(sid) };
        text.ok()
    }

    fn liste(&self) -> Option<Vec<Eintrag>> {
        let mut groesse = 1_usize << 20;
        let roh = loop {
            let mut puffer = vec![0_u64; groesse / 8];
            let mut noetig = 0_u32;
            // SAFETY: the buffer holds `groesse` bytes, aligned to 8, and lives for the call.
            let status = unsafe {
                NtQuerySystemInformation(
                    SYSTEM_PROCESS_INFORMATION,
                    puffer.as_mut_ptr().cast(),
                    u32::try_from(groesse).ok()?,
                    &raw mut noetig,
                )
            };
            if status == 0 {
                break puffer
                    .iter()
                    .flat_map(|w| w.to_le_bytes())
                    .collect::<Vec<u8>>();
            }
            if status != STATUS_INFO_LENGTH_MISMATCH || groesse >= 1 << 28 {
                return None;
            }
            groesse = (usize::try_from(noetig).ok()? + 65536)
                .next_power_of_two()
                .max(groesse * 2);
        };
        systemdaten::prozesse(&roh)
    }

    fn oeffnen(&self, pid: u32, rechte: u32) -> Option<(OwnedHandle, Prozessdaten)> {
        // SAFETY: opens the process `pid` with `rechte` (never more than `kern::RECHTE_AGENT`, `kern::RECHTE_AUFRUFER` or
        // `kern::RECHTE_PEER`); the handle goes into an `OwnedHandle` at once.
        let h = besitzen(unsafe { OpenProcess(rechte, 0, pid) })?;
        let d = daten_lesen(&h)?;
        Some((h, d))
    }

    fn token(&self, griff: &OwnedHandle) -> Option<Token> {
        token_lesen(griff)
    }

    fn faehigkeit_sid(&self) -> Option<String> {
        let name = breit(kern::FAEHIGKEIT);
        let (mut gruppen, mut gz, mut faehig, mut fz) =
            (std::ptr::null_mut(), 0_u32, std::ptr::null_mut(), 0_u32);
        // SAFETY: `name` ends with NUL; the call fills two arrays of SIDs from `LocalAlloc`, freed below element by element.
        let ok = unsafe {
            DeriveCapabilitySidsFromName(
                name.as_ptr(),
                &raw mut gruppen,
                &raw mut gz,
                &raw mut faehig,
                &raw mut fz,
            )
        };
        if ok == 0 {
            return None;
        }
        let mut aus = None;
        for (liste, zahl, nehmen) in [(gruppen, gz, false), (faehig, fz, true)] {
            if liste.is_null() {
                continue;
            }
            for i in 0..usize::try_from(zahl).unwrap_or(0) {
                // SAFETY: `zahl` SIDs lie in `liste`; each is freed once after it was read.
                let sid = unsafe { liste.add(i).read() };
                if nehmen && i == 0 {
                    aus = sid_text(sid).ok();
                }
                // SAFETY: as above.
                unsafe { LocalFree(sid) };
            }
            // SAFETY: the array of the call, freed once.
            unsafe { LocalFree(liste.cast()) };
        }
        // exactly one capability SID belongs to one name
        if fz == 1 { aus } else { None }
    }

    fn hoerer(&self, port: u16) -> Option<Hoerer> {
        Some(Hoerer {
            v4: systemdaten::hoerer_v4(
                &Self::tcp_tabelle(AF_INET, TCP_TABLE_OWNER_PID_LISTENER)?,
                port,
            )?,
            v6: systemdaten::hoerer_v6(
                &Self::tcp_tabelle(AF_INET6, TCP_TABLE_OWNER_PID_LISTENER)?,
                port,
            )?,
        })
    }

    fn verbindung(&self, quelle: u16, ziel: u16) -> Option<Vec<u32>> {
        let mut aus = systemdaten::verbindungen_v4(
            &Self::tcp_tabelle(AF_INET, TCP_TABLE_OWNER_PID_ALL)?,
            quelle,
            ziel,
        )?;
        aus.extend(systemdaten::verbindungen_v6(
            &Self::tcp_tabelle(AF_INET6, TCP_TABLE_OWNER_PID_ALL)?,
            quelle,
            ziel,
        )?);
        Some(aus)
    }

    fn im_job(&self, griff: &OwnedHandle, job: &WinJob) -> Option<bool> {
        let mut drin = 0_i32;
        // SAFETY: a process handle with `PROCESS_QUERY_LIMITED_INFORMATION` and a valid job handle of the service; the result
        // goes into a field of the stack.
        (unsafe { IsProcessInJob(griff.as_raw_handle(), job.0.as_raw_handle(), &raw mut drin) }
            != 0)
            .then_some(drin != 0)
    }

    fn job_pids(&self, job: &WinJob) -> Option<Vec<u32>> {
        let mut n = 64_usize;
        while n <= JOB_PIDS_MAX {
            match Self::job_abfrage(job, JOB_PID_LISTE, 8 + n * 8) {
                Ok(b) => match systemdaten::job_pids(&b) {
                    Some(l) => return Some(l),
                    None => n *= 2,
                },
                Err(ERROR_MORE_DATA) => n *= 2,
                Err(_) => return None,
            }
        }
        None
    }

    fn job(&self, agent: OwnedHandle, aufrufer: OwnedHandle, id: u64) -> Option<WinJob> {
        // SAFETY: an unnamed job without security attributes; the handle goes into an `OwnedHandle` at once.
        let job = WinJob(besitzen(unsafe {
            CreateJobObjectW(std::ptr::null(), std::ptr::null())
        })?);
        let grenzen = systemdaten::grenzen(kern::JOB_GRENZEN);
        // SAFETY: a valid job; the limits are a whole `JOBOBJECT_EXTENDED_LIMIT_INFORMATION` that lives for the call.
        if unsafe {
            SetInformationJobObject(
                job.0.as_raw_handle(),
                JOB_GRENZEN_ERWEITERT,
                grenzen.as_ptr().cast(),
                u32::try_from(grenzen.len()).ok()?,
            )
        } == 0
        {
            return None;
        }
        let port = Abschlussport {
            schluessel: usize::try_from(id).ok()?,
            port: self.port.as_raw_handle(),
        };
        // SAFETY: a valid job and the own completion port; the structure lives for the call. Before the assignment, so the
        // message of the emptying is never lost to a late association.
        if unsafe {
            SetInformationJobObject(
                job.0.as_raw_handle(),
                JOB_ABSCHLUSSPORT,
                (&raw const port).cast(),
                u32::try_from(size_of::<Abschlussport>()).ok()?,
            )
        } == 0
        {
            return None;
        }
        // SAFETY: a valid job and the agent opened with `PROCESS_SET_QUOTA | PROCESS_TERMINATE`.
        if unsafe { AssignProcessToJobObject(job.0.as_raw_handle(), agent.as_raw_handle()) } == 0 {
            return None;
        }
        // the end of the caller ends the run (decision of the orchestrator, 30.11.2026); the watcher holds its own handle
        std::thread::Builder::new()
            .spawn(move || aufrufer_wachen(&aufrufer, id))
            .ok()?;
        Some(job)
    }

    fn aktive(&self, job: &WinJob) -> Option<u32> {
        systemdaten::aktive(&Self::job_abfrage(job, JOB_ABRECHNUNG, 48).ok()?)
    }

    fn beenden(&self, job: &WinJob) {
        // SAFETY: a valid job handle with all rights (the service made it).
        unsafe { TerminateJobObject(job.0.as_raw_handle(), ENDE_DURCH_DIENST) };
    }

    fn schlafen(&self, dauer: Duration) -> bool {
        !gestoppt(
            stop(),
            u32::try_from(dauer.as_millis()).unwrap_or(UNENDLICH - 1),
        )
    }
}

/// Waits for the end of the caller of `lauf_start` (its handle has `SYNCHRONIZE`) or the stop; at the end of the caller the
/// run `id` ends.
fn aufrufer_wachen(aufrufer: &OwnedHandle, id: u64) {
    let griffe = [aufrufer.as_raw_handle(), stop()];
    // SAFETY: the handle of the caller lives for the call, the stop event is never closed.
    if unsafe { WaitForMultipleObjects(2, griffe.as_ptr(), 0, UNENDLICH) } == WAIT_OBJECT_0
        && let Some(kern) = KERN.get()
    {
        kern.aufrufer_beendet(id);
    }
}

/// The thread of the completion port: each message `JOB_OBJECT_MSG_ACTIVE_PROCESS_ZERO` goes to the core with the key of its
/// run; the thread ends at the stop.
fn port_lesen(port: Handle) {
    while !gestoppt(stop(), 0) {
        let (mut nachricht, mut schluessel) = (0_u32, 0_usize);
        let mut ov: *mut Ueberlappt = std::ptr::null_mut();
        // SAFETY: the own completion port, which lives until the end of the process; waiting at most 200 ms.
        let ok = unsafe {
            GetQueuedCompletionStatus(
                port,
                &raw mut nachricht,
                &raw mut schluessel,
                &raw mut ov,
                200,
            )
        };
        if ok != 0
            && nachricht == JOB_OBJECT_MSG_ACTIVE_PROCESS_ZERO
            && let (Some(kern), Ok(id)) = (KERN.get(), u64::try_from(schluessel))
        {
            kern.null_gemeldet(id);
        }
    }
}
