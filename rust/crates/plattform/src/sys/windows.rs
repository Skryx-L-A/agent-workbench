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
//!   a connection is handed on, so the name never disappears while the service runs. The thread runs [`steuerpipe::bedienen`].

use std::ffi::c_void;
use std::io::{self, Write as _};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicPtr, AtomicU32, AtomicUsize, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::steuerpipe::{self, Aufrufer, Ausgang, Lesen, OhneAufrufer, Verbindung};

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
/// The longest wait of the state `STOP_PENDING`: the read limit of a connection and the time after the answer.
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
    melden(SERVICE_RUNNING, NO_ERROR, 0);
    server.laufen(erste, stop_roh);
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

    /// Accepts connections until the stop event; each connection gets a thread. Waits for every thread at the end.
    fn laufen(&self, erste: OwnedHandle, stop: Handle) {
        let aktiv = Arc::new(AtomicUsize::new(0));
        let mut faeden: Vec<JoinHandle<()>> = Vec::new();
        let mut aktuell = erste;
        loop {
            faeden.retain(|f| !f.is_finished());
            match verbinden(&aktuell, stop) {
                Warten::Stop => break,
                Warten::Verbunden => {
                    // at most VERBINDUNGEN_MAX at a time; the connected instance waits and keeps the name taken
                    while aktiv.load(Ordering::SeqCst) >= steuerpipe::VERBINDUNGEN_MAX {
                        if gestoppt(stop, 10) {
                            return warten_auf(faeden);
                        }
                    }
                    let Some(naechste) = self.naechste(stop) else {
                        break;
                    };
                    let verbindung = std::mem::replace(&mut aktuell, naechste);
                    let zaehler = Zaehler::neu(&aktiv);
                    if let Ok(f) = std::thread::Builder::new().spawn(move || {
                        let _zaehler = zaehler;
                        bedienen(verbindung);
                    }) {
                        faeden.push(f);
                    }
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
        warten_auf(faeden);
    }
}

fn warten_auf(faeden: Vec<JoinHandle<()>>) {
    for f in faeden {
        let _ = f.join();
    }
}

/// Counts a running connection from its start to the end of its thread, also when the thread panics.
struct Zaehler(Arc<AtomicUsize>);

impl Zaehler {
    fn neu(aktiv: &Arc<AtomicUsize>) -> Self {
        aktiv.fetch_add(1, Ordering::SeqCst);
        Self(Arc::clone(aktiv))
    }
}

impl Drop for Zaehler {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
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
            // SAFETY: the event of `ov`, valid while `self` lives.
            if unsafe { WaitForSingleObject(self.ereignis.as_raw_handle(), ms_bis(bis)) }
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
fn bedienen(pipe: OwnedHandle) {
    let Ok(ereignis) = ereignis() else {
        return;
    };
    let mut v = WinVerbindung { pipe, ereignis };
    if let Ausgang::Beantwortet {
        geschrieben: true, ..
    } = steuerpipe::bedienen(&mut v, Instant::now())
    {
        v.nachlauf();
    }
}
