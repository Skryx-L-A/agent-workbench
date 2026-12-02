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
//! - The load check: before the stop event and the pipe, `laufzeit_pruefen` asks for the final paths of the system directory and
//!   of the loaded `vcruntime140.dll` and `ucrtbase.dll` and hands them to [`crate::ladepfad::entscheiden`]; red ends the service
//!   with `ERROR_SERVICE_SPECIFIC_ERROR` and the code [`super::LAUFZEIT_FREMD`] (78), the program with exit code 78.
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
use std::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use crate::form::Ordner;
use crate::kern::{self, Eintrag, Hoerer, Kern, Prozessdaten, System, Token};
use crate::ladepfad;
use crate::steuerpipe::{self, Aufrufer, Bediener, Lesen, OhneAufrufer, Verbindung};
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
/// `PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ`: the rights of the one handle of [`WinSystem::lader_leer`] (decision of the
/// orchestrator, 01.12.2026; the starter allows `PROCESS_VM_READ` only until `{"ok":true}`). The flags have no bit in common.
const RECHTE_LADER: u32 = 0x1000 + 0x10;
/// `ProcessBasicInformation` of `PROCESSINFOCLASS`.
const PROZESS_GRUNDDATEN: u32 = 0;
/// The offset of `Ldr` in the PEB of a 64-bit process.
const PEB_LDR: u64 = 0x18;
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
    if SPEZIFISCH.load(Ordering::SeqCst) == u32::from(super::LAUFZEIT_FREMD) {
        return ExitCode::from(super::LAUFZEIT_FREMD);
    }
    if ENDE.load(Ordering::SeqCst) == NO_ERROR {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Reports a state to the service control manager.
fn melden(zustand: u32, code: u32, warten_ms: u32) {
    melden_mit(zustand, code, 0, warten_ms);
}

/// Reports a state with a service-specific code (`dwServiceSpecificExitCode`, read when `code` is
/// `ERROR_SERVICE_SPECIFIC_ERROR`).
fn melden_mit(zustand: u32, code: u32, dienst_code: u32, warten_ms: u32) {
    let griff = STATUS.load(Ordering::SeqCst);
    if griff.is_null() {
        return;
    }
    let mut status = status(zustand, code, warten_ms);
    status.dienst_code = dienst_code;
    // SAFETY: `griff` came from `RegisterServiceCtrlHandlerExW` and stays valid for the life of the service; `status` lives for
    // the call.
    unsafe { SetServiceStatus(griff, &raw const status) };
}

/// The status of a state: only `RUNNING` accepts stop and shutdown; the pending states count the check point up from 1, the
/// resting states (`RUNNING`, `STOPPED`) report 0.
fn status(zustand: u32, code: u32, warten_ms: u32) -> DienstStatus {
    let ruhend = zustand == SERVICE_RUNNING || zustand == SERVICE_STOPPED;
    DienstStatus {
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
    }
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
    // the load check of the C runtime, before the stop event and the control pipe exist; red ends the service (fail closed)
    if let Err(befund) = laufzeit_pruefen() {
        let _ = writeln!(io::stderr(), "{}", befund.zeile());
        SPEZIFISCH.store(u32::from(super::LAUFZEIT_FREMD), Ordering::SeqCst);
        ENDE.store(ERROR_SERVICE_SPECIFIC_ERROR, Ordering::SeqCst);
        melden_mit(
            SERVICE_STOPPED,
            ERROR_SERVICE_SPECIFIC_ERROR,
            u32::from(super::LAUFZEIT_FREMD),
            0,
        );
        return;
    }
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

// The load check of the C runtime (`crate::ladepfad`, contract section "Ladeprüfung der C-Laufzeit").
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetSystemDirectoryW(puffer: *mut u16, laenge: u32) -> u32;
    fn K32EnumProcessModules(
        prozess: Handle,
        module: *mut Handle,
        groesse: u32,
        noetig: *mut u32,
    ) -> i32;
    fn GetModuleFileNameW(modul: Handle, puffer: *mut u16, laenge: u32) -> u32;
    fn CreateFileW(
        name: *const u16,
        zugriff: u32,
        teilen: u32,
        sicherheit: *const c_void,
        art: u32,
        merkmale: u32,
        vorlage: Handle,
    ) -> Handle;
    fn GetFinalPathNameByHandleW(datei: Handle, puffer: *mut u16, laenge: u32, art: u32) -> u32;
}

/// `FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE`.
const TEILEN_ALLE: u32 = 0x7;
/// `OPEN_EXISTING`.
const OPEN_EXISTING: u32 = 3;
/// `FILE_FLAG_BACKUP_SEMANTICS`: opens a folder as well as a file.
const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
/// `FILE_NAME_NORMALIZED | VOLUME_NAME_DOS`.
const ENDPFAD_DOS: u32 = 0;
/// The longest path in UTF-16 units (`\\?\` paths up to 32767).
const PFAD_MAX: usize = 32_768;
/// `ERROR_SERVICE_SPECIFIC_ERROR`: the status carries the service-specific code.
const ERROR_SERVICE_SPECIFIC_ERROR: u32 = 1066;
/// The service-specific code the service ended with (0: none); the exit code of the program follows it.
static SPEZIFISCH: AtomicU32 = AtomicU32::new(0);

/// A red step of the query: its word and the last Win32 code.
fn abfrage(schritt: &'static str) -> ladepfad::Befund {
    ladepfad::Befund::Abfrage {
        schritt,
        code: letzter(),
    }
}

/// The text of `n` UTF-16 units of `puffer`; not UTF-16 is a red step.
fn text(puffer: &[u16], n: u32, schritt: &'static str) -> Result<String, ladepfad::Befund> {
    let n = usize::try_from(n).unwrap_or(usize::MAX);
    puffer
        .get(..n)
        .and_then(|t| String::from_utf16(t).ok())
        .ok_or(ladepfad::Befund::Abfrage { schritt, code: 0 })
}

/// The final path of the file or folder `pfad`: long names, the spelling of the volume, every junction and link resolved.
fn endpfad(pfad: &str) -> Result<String, ladepfad::Befund> {
    let name = breit(pfad);
    // SAFETY: `name` ends with NUL and lives for the call; no access right (0) is asked, every share is allowed, no security
    // attributes and no template; the handle goes into an `OwnedHandle` at once.
    let griff = besitzen(unsafe {
        CreateFileW(
            name.as_ptr(),
            0,
            TEILEN_ALLE,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            std::ptr::null_mut(),
        )
    })
    .ok_or_else(|| abfrage("CreateFileW"))?;
    let mut puffer = vec![0u16; PFAD_MAX];
    let laenge = u32::try_from(puffer.len()).unwrap_or(u32::MAX);
    // SAFETY: `griff` is open; `puffer` holds `laenge` units and lives for the call.
    let n = unsafe {
        GetFinalPathNameByHandleW(
            griff.as_raw_handle(),
            puffer.as_mut_ptr(),
            laenge,
            ENDPFAD_DOS,
        )
    };
    if n == 0 || n >= laenge {
        return Err(abfrage("GetFinalPathNameByHandleW"));
    }
    text(&puffer, n, "GetFinalPathNameByHandleW")
}

/// The file names of all modules of this process, as the loader recorded them.
fn modulpfade() -> Result<Vec<String>, ladepfad::Befund> {
    let mut module: Vec<Handle> = vec![std::ptr::null_mut(); 256];
    loop {
        let groesse = u32::try_from(module.len() * size_of::<Handle>()).unwrap_or(u32::MAX);
        let mut noetig = 0u32;
        // SAFETY: the pseudo handle of this process; `module` holds `groesse` bytes and lives for the call.
        if unsafe {
            K32EnumProcessModules(
                GetCurrentProcess(),
                module.as_mut_ptr(),
                groesse,
                &raw mut noetig,
            )
        } == 0
        {
            return Err(abfrage("EnumProcessModules"));
        }
        let anzahl = usize::try_from(noetig).unwrap_or(usize::MAX) / size_of::<Handle>();
        if anzahl <= module.len() {
            module.truncate(anzahl);
            break;
        }
        // the list grew between two calls: ask again with room for it
        module.resize(anzahl + 16, std::ptr::null_mut());
    }
    let mut puffer = vec![0u16; PFAD_MAX];
    let laenge = u32::try_from(puffer.len()).unwrap_or(u32::MAX);
    module
        .into_iter()
        .map(|m| {
            // SAFETY: `m` is a module of this process from the list above (a module the loader holds; none is unloaded at the start
            // of the service, and an unloaded one makes the call fail, which is red); `puffer` holds `laenge` units.
            let n = unsafe { GetModuleFileNameW(m, puffer.as_mut_ptr(), laenge) };
            if n == 0 || n >= laenge {
                return Err(abfrage("GetModuleFileNameW"));
            }
            text(&puffer, n, "GetModuleFileNameW")
        })
        .collect()
}

/// The load check: the final path of the system directory and of every loaded module named in [`ladepfad::MODULE`], then
/// [`ladepfad::entscheiden`]. Every failed query is red (no fallback); a module that is not loaded is red only under msvc.
fn laufzeit_pruefen() -> Result<(), ladepfad::Befund> {
    let mut puffer = vec![0u16; PFAD_MAX];
    let laenge = u32::try_from(puffer.len()).unwrap_or(u32::MAX);
    // SAFETY: `puffer` holds `laenge` units and lives for the call.
    let n = unsafe { GetSystemDirectoryW(puffer.as_mut_ptr(), laenge) };
    if n == 0 || n >= laenge {
        return Err(abfrage("GetSystemDirectoryW"));
    }
    let system = endpfad(&text(&puffer, n, "GetSystemDirectoryW")?)?;
    let pfade = modulpfade()?;
    let mut module = Vec::new();
    for name in ladepfad::MODULE {
        let mut gefunden = Vec::new();
        for p in pfade.iter().filter(|p| ladepfad::ist_modul(p, name)) {
            gefunden.push(endpfad(p)?);
        }
        module.push((name, gefunden));
    }
    ladepfad::entscheiden(&system, &module, cfg!(target_env = "msvc"))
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
    server.laufen(erste, stop_roh, kern)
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
    /// The wait itself failed, with the error of the system (finding H-6): the service ends with this code.
    Ausfall(u32),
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
    fn laufen<B: Bediener + Sync>(
        &self,
        erste: OwnedHandle,
        stop: Handle,
        bediener: &B,
    ) -> io::Result<()> {
        let plaetze = &steuerpipe::Plaetze::default();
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
    // The instance closes right after the answer, without `DisconnectNamedPipe`: the client still reads the written answer
    // (measured 01.12.2026, the client read it 1 s after the close). There is no wait for the end of the client.
    let _ = steuerpipe::bedienen(&mut v, bediener, Instant::now(), plaetze);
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
    fn NtQueryInformationProcess(
        prozess: Handle,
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
    fn IsWow64Process(prozess: Handle, wow64: *mut i32) -> i32;
    fn ReadProcessMemory(
        prozess: Handle,
        adresse: *const c_void,
        puffer: *mut c_void,
        laenge: usize,
        gelesen: *mut usize,
    ) -> i32;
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

/// A security job and the end event of the watch of its caller; dropping it closes the job, and
/// `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` ends every process in it, and it signals the event, so the watch ends with the job
/// (finding W-2 of the review of the platform service: a watch lives no longer than its run is in the table).
struct WinJob(OwnedHandle, Arc<OwnedHandle>);

impl Drop for WinJob {
    fn drop(&mut self) {
        // SAFETY: the own event, which the watch holds as well; a manual-reset event stays signalled.
        unsafe { SetEvent(self.1.as_raw_handle()) };
    }
}

/// `JOBOBJECT_EXTENDED_LIMIT_INFORMATION` in a buffer aligned to 8 bytes, as the structure needs (finding H-2 of the review of
/// the platform service).
#[repr(C, align(8))]
struct Grenzen([u8; systemdaten::GRENZEN_GROESSE]);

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

    /// The list of the processes (`NtQuerySystemInformation`), the buffer starting at `groesse` bytes (a power of two) and grown
    /// to the size the system reports, with room for new processes, until it fits.
    fn liste_ab(mut groesse: usize) -> Option<Vec<Eintrag>> {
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

/// The size of a `JOBOBJECT_BASIC_PROCESS_ID_LIST` with room for `n` ids: the two counts, then one id of 8 bytes each.
fn job_pid_groesse(n: usize) -> usize {
    8 + n * 8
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
        let name = breit(&projekt_name(nutzer, ordner.as_str())?);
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
        Self::liste_ab(1 << 20)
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

    fn lader_leer(&self, pid: u32, start: u64) -> Option<bool> {
        // SAFETY: opens the process `pid` with `RECHTE_LADER` alone; the handle goes into an `OwnedHandle` at once and is closed when
        // this function returns, before the answer of `lauf_start` (decision of the orchestrator, 01.12.2026, point 3 a).
        let griff = besitzen(unsafe { OpenProcess(RECHTE_LADER, 0, pid) })?;
        let (mut beginn, mut ende, mut kern_zeit, mut nutzer_zeit) = (0_u64, 0_u64, 0_u64, 0_u64);
        // SAFETY: a process handle with `PROCESS_QUERY_LIMITED_INFORMATION`; four FILETIME fields of the stack.
        if unsafe {
            GetProcessTimes(
                griff.as_raw_handle(),
                &raw mut beginn,
                &raw mut ende,
                &raw mut kern_zeit,
                &raw mut nutzer_zeit,
            )
        } == 0
            || beginn != start
        {
            return None;
        }
        // a 32-bit agent (WOW64) is refused: the offset of `Ldr` is the one of the 64-bit PEB, and the case is not measured
        let mut wow64 = 1_i32;
        // SAFETY: a process handle with `PROCESS_QUERY_LIMITED_INFORMATION`; the answer goes into a field of the stack.
        if unsafe { IsWow64Process(griff.as_raw_handle(), &raw mut wow64) } == 0 || wow64 != 0 {
            return None;
        }
        // PROCESS_BASIC_INFORMATION: ExitStatus, PebBaseAddress, AffinityMask, BasePriority, UniqueProcessId, the parent (48 bytes)
        let mut grunddaten = [0_u64; 6];
        let mut n = 0_u32;
        // SAFETY: the class `ProcessBasicInformation` into a buffer of 48 bytes of the stack, aligned to 8.
        if unsafe {
            NtQueryInformationProcess(
                griff.as_raw_handle(),
                PROZESS_GRUNDDATEN,
                grunddaten.as_mut_ptr().cast(),
                48,
                &raw mut n,
            )
        } != 0
        {
            return None;
        }
        let adresse = usize::try_from(grunddaten[1].checked_add(PEB_LDR)?).ok()?;
        let mut ldr = 0_u64;
        let mut gelesen = 0_usize;
        // SAFETY: reads exactly the one field `PEB.Ldr` (the size of a pointer) of the other process into a field of the stack; the
        // handle has `PROCESS_VM_READ`. Nothing else of its memory is read, and the value leaves this function only as NULL or not.
        let ok = unsafe {
            ReadProcessMemory(
                griff.as_raw_handle(),
                adresse as *const c_void,
                (&raw mut ldr).cast(),
                size_of::<u64>(),
                &raw mut gelesen,
            )
        };
        (ok != 0 && gelesen == size_of::<u64>()).then_some(ldr == 0)
    }

    fn faehigkeit_sid(&self, name: &str) -> Option<String> {
        faehigkeit_von(name)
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
            match Self::job_abfrage(job, JOB_PID_LISTE, job_pid_groesse(n)) {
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

    fn job(&self, agent: OwnedHandle, id: u64) -> Option<WinJob> {
        // SAFETY: an unnamed job without security attributes; the handle goes into an `OwnedHandle` at once.
        let griff = besitzen(unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) })?;
        let job = WinJob(griff, Arc::new(ereignis().ok()?));
        let grenzen = Grenzen(systemdaten::grenzen(kern::JOB_GRENZEN));
        // SAFETY: a valid job; the limits are a whole `JOBOBJECT_EXTENDED_LIMIT_INFORMATION` that lives for the call.
        if unsafe {
            SetInformationJobObject(
                job.0.as_raw_handle(),
                JOB_GRENZEN_ERWEITERT,
                grenzen.0.as_ptr().cast(),
                u32::try_from(grenzen.0.len()).ok()?,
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
        naht();
        Some(job)
    }

    fn wachen(&self, job: &WinJob, aufrufer: OwnedHandle, id: u64) -> bool {
        // the end of the caller ends the run (decision of the orchestrator, 30.11.2026); the watch holds its own handle and
        // the end event of the job
        let ende = Arc::clone(&job.1);
        std::thread::Builder::new()
            .spawn(move || aufrufer_wachen(&aufrufer, &ende, id))
            .is_ok()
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

/// Test build only (feature `ohne_filter`): waits `WB_PRUEF_NAHT_MS` milliseconds between the job and the entry of the run, so
/// a VM test can end the caller there (finding W-1). The delivered build has no seam.
fn naht() {
    #[cfg(feature = "ohne_filter")]
    if let Some(ms) = std::env::var("WB_PRUEF_NAHT_MS")
        .ok()
        .and_then(|t| t.parse::<u64>().ok())
    {
        std::thread::sleep(Duration::from_millis(ms.min(10_000)));
    }
}

/// The SID of the capability `name` in text form (`DeriveCapabilitySidsFromName`); `None` if it cannot be formed.
fn faehigkeit_von(name: &str) -> Option<String> {
    let name = breit(name);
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

/// SHA-256 of `eingabe` (`BCryptHash` with the pseudo handle of the algorithm); `None` if it fails.
fn sha256(eingabe: &[u8]) -> Option<[u8; 32]> {
    let mut hash = [0_u8; 32];
    // SAFETY: the pseudo handle of SHA-256, no secret, the input and the output of 32 bytes live for the call.
    let rc = unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE as Handle,
            std::ptr::null(),
            0,
            eingabe.as_ptr(),
            u32::try_from(eingabe.len()).ok()?,
            hash.as_mut_ptr(),
            32,
        )
    };
    (rc == 0).then_some(hash)
}

/// The name of the `AppContainer` of the project of `nutzer` and the folder key `ordner` (`wb.` and 32 hex characters).
fn projekt_name(nutzer: &str, ordner: &str) -> Option<String> {
    Some(systemdaten::appcontainer_name(&sha256(
        &systemdaten::name_eingabe(nutzer, ordner),
    )?))
}

/// Waits for the end of the caller of `lauf_start` (its handle has `SYNCHRONIZE`), the stop, or the end event of its job. The
/// end of the caller ends the run `id`, and so does a failed wait (finding H-1, fail closed); the stop and the end of the job
/// end only the watch.
fn aufrufer_wachen(aufrufer: &OwnedHandle, ende: &OwnedHandle, id: u64) {
    let griffe = [aufrufer.as_raw_handle(), stop(), ende.as_raw_handle()];
    // SAFETY: the handle of the caller and the end event live for the call (both owned here), the stop event is never closed.
    let w = unsafe { WaitForMultipleObjects(3, griffe.as_ptr(), 0, UNENDLICH) };
    if wache_endet_lauf(w)
        && let Some(kern) = KERN.get()
    {
        kern.aufrufer_beendet(id);
    }
}

/// Whether the outcome `w` of the wait of [`aufrufer_wachen`] ends the run: everything but the stop (`WAIT_OBJECT_0 + 1`) and
/// the end of the job (`WAIT_OBJECT_0 + 2`).
fn wache_endet_lauf(w: u32) -> bool {
    w != WAIT_OBJECT_0 + 1 && w != WAIT_OBJECT_0 + 2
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

/// Unit tests of the system part without the service: the status reported to the service control manager, the taking of
/// handles, the waits at the stop event, one connection of an own pipe (deadline, cancel, write past the buffer), the server
/// loop with its limit per session, and the process list, the TCP table, the job and the token past their first buffer. Each
/// test uses its own pipe name, job, processes and events; none touches the service `wb-plattform`. They run in every test
/// build under Windows.
#[cfg(test)]
// two tests print their measured line (`GEMESSEN`) on stderr
#[allow(clippy::print_stderr)]
mod tests {
    use super::*;
    use std::io::Read as _;
    use std::os::windows::io::AsHandle as _;
    use std::os::windows::process::CommandExt as _;
    use std::process::{Child, Command, Stdio};

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn ProcessIdToSessionId(pid: u32, sitzung: *mut u32) -> i32;
    }

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn ConvertStringSidToSidW(text: *const u16, sid: *mut *mut c_void) -> i32;
    }

    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtCreateLowBoxToken(
            token: *mut Handle,
            vorlage: Handle,
            zugriff: u32,
            attribute: *const c_void,
            paket: *mut c_void,
            anzahl: u32,
            faehigkeiten: *const SidMitAttributen,
            griffe_anzahl: u32,
            griffe: *const Handle,
        ) -> i32;
    }

    /// `SID_AND_ATTRIBUTES`.
    #[repr(C)]
    struct SidMitAttributen {
        sid: *mut c_void,
        attribute: u32,
    }

    /// `CREATE_SUSPENDED`.
    const ANGEHALTEN: u32 = 0x4;
    /// `TOKEN_DUPLICATE | TOKEN_QUERY`.
    const TOKEN_VORLAGE: u32 = 0x2 | 0x8;
    /// `TOKEN_ALL_ACCESS`.
    const TOKEN_ALLE: u32 = 0x000F_01FF;
    /// `SE_GROUP_ENABLED`.
    const AN: u32 = 0x4;

    /// The stop event of the module for the tests: one event that is never signalled, set once ([`stop`] is null otherwise, and
    /// every wait with it would fail at once).
    fn test_stop() {
        static EIN: OnceLock<()> = OnceLock::new();
        EIN.get_or_init(|| {
            let ev = ereignis().expect("event");
            STOP.store(ev.as_raw_handle(), Ordering::SeqCst);
            std::mem::forget(ev);
        });
    }

    /// A pipe name of this test program.
    fn name(wofuer: &str) -> String {
        format!(
            r"\\.\pipe\wb-plattform-test-{}-{wofuer}",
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
                steuerpipe::oeffnungsart(true),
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
        test_stop();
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
        };
        (v, c)
    }

    /// A suspended child process that ends when it drops, also when a failed assertion unwinds the test: a suspended child
    /// left behind holds the inherited handles of the test program and the caller waits for its output without end.
    struct Angehalten(Child);

    impl std::ops::Deref for Angehalten {
        type Target = Child;
        fn deref(&self) -> &Child {
            &self.0
        }
    }

    impl std::ops::DerefMut for Angehalten {
        fn deref_mut(&mut self) -> &mut Child {
            &mut self.0
        }
    }

    impl Drop for Angehalten {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    /// A suspended child process of the program `programm`.
    fn angehalten_von(programm: &str) -> Angehalten {
        Angehalten(
            Command::new(programm)
                .creation_flags(ANGEHALTEN)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .expect("suspended child"),
        )
    }

    /// A suspended child process (`cmd.exe`).
    fn angehalten() -> Angehalten {
        angehalten_von("cmd.exe")
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetProcessHandleCount(prozess: Handle, zahl: *mut u32) -> i32;
    }

    /// The start time of a process handle.
    fn startzeit(griff: Handle) -> u64 {
        let (mut beginn, mut ende, mut kern_zeit, mut nutzer_zeit) = (0_u64, 0_u64, 0_u64, 0_u64);
        // SAFETY: a process handle of this test; four fields of the stack.
        assert_ne!(
            unsafe {
                GetProcessTimes(
                    griff,
                    &raw mut beginn,
                    &raw mut ende,
                    &raw mut kern_zeit,
                    &raw mut nutzer_zeit,
                )
            },
            0
        );
        beginn
    }

    /// The handles of this process.
    fn griffe() -> u32 {
        let mut n = 0_u32;
        // SAFETY: the pseudo handle of this process; `n` receives the count.
        assert_ne!(
            unsafe { GetProcessHandleCount(GetCurrentProcess(), &raw mut n) },
            0
        );
        n
    }

    /// `PEB.Ldr` (decision of the orchestrator, 01.12.2026): NULL for a process made suspended that never ran, not NULL for this
    /// program; no answer for another start time. The handle of the check is closed when it returns (the count of handles stays).
    #[test]
    fn lader_leer_nur_vor_dem_ersten_lauf() {
        let system = WinSystem::neu().expect("system");
        let kind = angehalten();
        let k = startzeit(kind.as_raw_handle());
        let vorher = griffe();
        assert_eq!(system.lader_leer(kind.id(), k), Some(true));
        assert_eq!(griffe(), vorher, "no handle is kept");
        assert_eq!(system.lader_leer(kind.id(), k + 1), None);
        // SAFETY: the pseudo handle of this process.
        let selbst = startzeit(unsafe { GetCurrentProcess() });
        assert_eq!(system.lader_leer(std::process::id(), selbst), Some(false));
        drop(kind);
        // a 32-bit agent (WOW64), also suspended: refused, not measured
        let wow = angehalten_von(r"C:\Windows\SysWOW64\cmd.exe");
        let w = startzeit(wow.as_raw_handle());
        assert_eq!(system.lader_leer(wow.id(), w), None);
    }

    /// The only caller of [`status`] in the test program is this test, so the check point starts at 0 here.
    #[test]
    fn status_je_zustand() {
        let start = status(SERVICE_START_PENDING, NO_ERROR, 3000);
        assert_eq!(
            (
                start.art,
                start.zustand,
                start.annahme,
                start.code,
                start.dienst_code,
                start.schritt,
                start.warten
            ),
            (
                SERVICE_WIN32_OWN_PROCESS,
                SERVICE_START_PENDING,
                0,
                NO_ERROR,
                0,
                1,
                3000
            )
        );
        let laufend = status(SERVICE_RUNNING, NO_ERROR, 0);
        assert_eq!(
            (
                laufend.zustand,
                laufend.annahme,
                laufend.schritt,
                laufend.warten
            ),
            (SERVICE_RUNNING, ANNAHME_LAUFEND, 0, 0)
        );
        // `SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN`: without them the service control manager cannot stop the service
        assert_eq!(laufend.annahme, 5);
        let halt = status(SERVICE_STOP_PENDING, NO_ERROR, STOP_WARTEN_MS);
        assert_eq!(
            (halt.zustand, halt.annahme, halt.schritt, halt.warten),
            (SERVICE_STOP_PENDING, 0, 2, STOP_WARTEN_MS)
        );
        let halt2 = status(SERVICE_STOP_PENDING, NO_ERROR, STOP_WARTEN_MS);
        assert_eq!(halt2.schritt, 3);
        let ende = status(SERVICE_STOPPED, 5, 0);
        assert_eq!(
            (
                ende.zustand,
                ende.annahme,
                ende.code,
                ende.schritt,
                ende.warten
            ),
            (SERVICE_STOPPED, 0, 5, 0, 0)
        );
    }

    /// Started by anything but the service control manager (this test program), the dispatcher fails: exit code 69.
    #[test]
    fn starten_ohne_dienststeuerung() {
        assert_eq!(
            format!("{:?}", starten()),
            format!("{:?}", ExitCode::from(super::super::NICHT_WINDOWS))
        );
    }

    #[test]
    fn besitzen_ohne_ungueltige() {
        assert!(besitzen(std::ptr::null_mut()).is_none());
        // INVALID_HANDLE_VALUE
        assert!(besitzen(-1_isize as Handle).is_none());
        assert!(ereignis().is_ok());
    }

    #[test]
    fn gestoppt_und_schlafen() {
        let ev = ereignis().expect("event");
        assert!(!gestoppt(ev.as_raw_handle(), 0));
        // SAFETY: the own event of this test.
        unsafe { SetEvent(ev.as_raw_handle()) };
        assert!(gestoppt(ev.as_raw_handle(), 0));
        test_stop();
        let system = WinSystem::neu().expect("system");
        let t0 = Instant::now();
        assert!(
            system.schlafen(Duration::from_millis(30)),
            "no stop: the sleep runs out"
        );
        assert!(
            t0.elapsed() >= Duration::from_millis(25),
            "{:?}",
            t0.elapsed()
        );
    }

    #[test]
    fn wache_endet_lauf_nur_ohne_stop_und_jobende() {
        assert!(wache_endet_lauf(WAIT_OBJECT_0));
        assert!(!wache_endet_lauf(WAIT_OBJECT_0 + 1));
        assert!(!wache_endet_lauf(WAIT_OBJECT_0 + 2));
        // WAIT_FAILED
        assert!(wache_endet_lauf(0xFFFF_FFFF));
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

    /// An answer longer than the buffer of the instance: the write waits for the client, up to [`SCHREIBFRIST`], and reports it.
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

    struct Leer;

    impl Bediener for Leer {
        fn antworten(
            &self,
            _anfrage: &crate::form::Anfrage,
            _aufrufer: &Aufrufer,
        ) -> crate::antwort::Antwort {
            crate::antwort::Antwort::Ok
        }
    }

    /// The server loop on an own pipe: a session that holds its 8 places gets its ninth connection closed at once, without an
    /// answer (finding W5); the loop ends at the stop with `Ok`.
    #[test]
    fn laufen_schliesst_die_neunte_verbindung() {
        test_stop();
        let n = name("w5");
        let text = breit("D:(A;;GA;;;WD)");
        let mut sd: *mut c_void = std::ptr::null_mut();
        // SAFETY: `text` ends with NUL; `sd` receives memory of `LocalAlloc`, which `Beschreibung` frees.
        let ok = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                text.as_ptr(),
                SDDL_REVISION_1,
                &raw mut sd,
                std::ptr::null_mut(),
            )
        };
        assert_ne!(ok, 0);
        let server = Server {
            name: breit(&n),
            beschreibung: Beschreibung(sd),
        };
        let erste = server.instanz(true).expect("first instance");
        let stop = ereignis().expect("event");
        let stop_roh = stop.as_raw_handle() as usize;
        let n2 = n.clone();
        let clients = std::thread::spawn(move || {
            let acht: Vec<std::fs::File> = (0..steuerpipe::VERBINDUNGEN_JE_SITZUNG)
                .map(|_| client(&n2))
                .collect();
            std::thread::sleep(Duration::from_millis(300));
            let mut neunte = client(&n2);
            let t0 = Instant::now();
            let mut b = [0_u8; 1];
            let r = neunte.read(&mut b);
            let ms = t0.elapsed().as_millis();
            // SAFETY: the stop event of this test, alive until the loop has ended.
            unsafe { SetEvent(stop_roh as Handle) };
            drop(acht);
            (r.map_err(|e| e.raw_os_error()), ms)
        });
        let aus = server.laufen(erste, stop.as_raw_handle(), &Leer);
        let (r, ms) = clients.join().expect("clients");
        eprintln!("laufen_w5: GEMESSEN neunte={r:?} ms={ms}");
        assert!(aus.is_ok(), "{aus:?}");
        assert!(
            matches!(r, Ok(0) | Err(Some(109 | 232))),
            "closed without an answer: {r:?}"
        );
        assert!(ms < 1500, "closed at once, not after a free place: {ms} ms");
    }

    /// The process list from a buffer far too small: it grows until the list fits and holds this program.
    #[test]
    fn liste_waechst() {
        let liste = WinSystem::liste_ab(4096).expect("list");
        assert!(liste.iter().any(|e| e.pid == std::process::id()));
    }

    /// The TCP table past its first buffer of 4096 bytes: 300 connections on loopback, 601 rows of 24 bytes.
    #[test]
    fn tcp_tabelle_waechst() {
        let hoerer = std::net::TcpListener::bind("127.0.0.1:0").expect("listener");
        let adresse = hoerer.local_addr().expect("address");
        let mut offen = Vec::new();
        for _ in 0..300 {
            offen.push(std::net::TcpStream::connect(adresse).expect("connect"));
            offen.push(hoerer.accept().expect("accept").0);
        }
        let t = WinSystem::tcp_tabelle(AF_INET, TCP_TABLE_OWNER_PID_ALL).expect("table");
        let zeilen = u32::from_le_bytes(t[..4].try_into().expect("count"));
        assert!(zeilen >= 601, "{zeilen}");
        assert!(t.len() > 4096);
    }

    #[test]
    fn job_pid_groesse_je_anzahl() {
        assert_eq!(job_pid_groesse(1), 16);
        assert_eq!(job_pid_groesse(64), 520);
    }

    /// A job of 70 suspended processes (more than the first query holds): [`WinSystem::job_pids`] lists each of them, and
    /// [`WinSystem::beenden`] ends them while the job is still open.
    #[test]
    fn job_pids_und_beenden() {
        let system = WinSystem::neu().expect("system");
        let mut kinder: Vec<Angehalten> = (0..70).map(|_| angehalten()).collect();
        let erster = kinder[0].as_handle().try_clone_to_owned().expect("handle");
        let job = system.job(erster, 1).expect("job");
        for k in &kinder[1..] {
            // SAFETY: the own job and the handle of an own child.
            assert_ne!(
                unsafe { AssignProcessToJobObject(job.0.as_raw_handle(), k.as_raw_handle()) },
                0
            );
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::scope(|s| {
            s.spawn(|| {
                let _ = tx.send(system.job_pids(&job));
            });
            let pids = rx.recv_timeout(Duration::from_secs(10));
            let mut erwartet: Vec<u32> = kinder.iter().map(|k| k.id()).collect();
            erwartet.sort_unstable();
            let mut pids = pids.expect("job_pids within 10 s").expect("pids");
            pids.sort_unstable();
            assert_eq!(pids, erwartet);
        });
        system.beenden(&job);
        for k in &mut kinder {
            // SAFETY: the handle of an own child.
            let w = unsafe { WaitForSingleObject(k.as_raw_handle(), 5000) };
            assert_eq!(w, WAIT_OBJECT_0, "the child ended with the job");
            let _ = k.wait();
        }
    }

    /// The capabilities of a token with 40 of them, more than 520 bytes (an `AppContainer` token made here, never used).
    #[test]
    fn token_faehigkeiten_viele() {
        let texte: Vec<String> = (0..40).map(|i| format!("S-1-15-3-{}", 1000 + i)).collect();
        let sids: Vec<*mut c_void> = std::iter::once("S-1-15-2-1-2-3-4-5-6-7".to_owned())
            .chain(texte.iter().cloned())
            .map(|t| {
                let w = breit(&t);
                let mut sid: *mut c_void = std::ptr::null_mut();
                // SAFETY: `w` ends with NUL; `sid` receives memory of `LocalAlloc`, freed below.
                assert_ne!(
                    unsafe { ConvertStringSidToSidW(w.as_ptr(), &raw mut sid) },
                    0
                );
                sid
            })
            .collect();
        let liste: Vec<SidMitAttributen> = sids[1..]
            .iter()
            .map(|s| SidMitAttributen {
                sid: *s,
                attribute: AN,
            })
            .collect();
        let mut vorlage: Handle = std::ptr::null_mut();
        // SAFETY: the pseudo handle of the own process; `vorlage` receives a new handle, which goes into an `OwnedHandle`.
        assert_ne!(
            unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_VORLAGE, &raw mut vorlage) },
            0
        );
        let vorlage = besitzen(vorlage).expect("token");
        let mut t: Handle = std::ptr::null_mut();
        // SAFETY: a token with `TOKEN_DUPLICATE`, an `AppContainer` SID and 40 capabilities that live for the call; `t` receives
        // a new handle.
        let rc = unsafe {
            NtCreateLowBoxToken(
                &raw mut t,
                vorlage.as_raw_handle(),
                TOKEN_ALLE,
                std::ptr::null(),
                sids[0],
                u32::try_from(liste.len()).expect("count"),
                liste.as_ptr(),
                0,
                std::ptr::null(),
            )
        };
        for s in &sids {
            // SAFETY: memory of `ConvertStringSidToSidW`, freed once.
            unsafe { LocalFree(*s) };
        }
        assert_eq!(rc, 0, "NtCreateLowBoxToken");
        let t = besitzen(t).expect("token");
        assert_eq!(token_faehigkeiten(&t), Some(texte));
    }
}

/// The VM tests of step G5 (contract `windows-einschluss`, Nachträge of 01.12.2026: `peer` for children, the conditions of way (C),
/// the findings of the review of the platform service). They run only in the Windows VM, in the test build (`ohne_filter`), as an
/// interactive standard account (the control pipe allows only `IU`), against the real service `wb-plattform` and the delivered
/// starter `wb-dienst.exe`: `plattform-test.exe vm_g5 --ignored --test-threads=1 --nocapture`. The test program plays every
/// process of a run itself, chosen by the environment [`ROLLE`]: "Lauf starten" with its own job, the model way with its own job
/// that asks `peer` for each connection, the agent, its child and grandchild, and a caller of `lauf_start` of its own (`aufrufer`)
/// that makes the suspended agent as step 8a does (for the findings W-1 and W-2 and the load of point 4). The measured lines go to
/// files in [`aus`]; each test prints them with `GEMESSEN` before it checks them. The setup script of the block only makes state
/// (accounts, service, folders, loopback exemption of the project); it checks nothing.
#[cfg(all(test, feature = "ohne_filter"))]
// the VM tests print their measured lines (`GEMESSEN`) on stderr, and step 8a stands in one function as in the starter
#[allow(clippy::print_stderr, clippy::too_many_lines)]
mod vm_tests {
    use super::*;
    use std::io::{BufRead as _, BufReader, Read as _};
    use std::net::{Shutdown, TcpListener, TcpStream};
    use std::os::windows::process::CommandExt as _;
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command, Stdio};

    /// The role of this program (empty: the test itself).
    const ROLLE: &str = "WB_VM_ROLLE";
    /// The folder of the measured lines (the app container may change it); default [`AUS_VORGABE`].
    const AUS: &str = "WB_VM_AUS";
    const AUS_VORGABE: &str = r"C:\g3\aus\ac";
    /// The delivered starter; default [`DIENST_VORGABE`].
    const DIENST: &str = "WB_VM_DIENST_EXE";
    const DIENST_VORGABE: &str = r"C:\g3\bin\wb-dienst.exe";
    /// The session of a run, the role of its agent or caller, the port of its model way, the session of a foreign model way.
    const SITZUNG: &str = "WB_VM_SITZUNG";
    const AGENT: &str = "WB_VM_AGENT";
    const AUFRUFER: &str = "WB_VM_AUFRUFER";
    const PORT: &str = "WB_VM_PORT";
    const FREMD: &str = "WB_VM_FREMD";
    /// "Lauf starten" starts a second model way, and its port goes to the caller as [`PORT2`].
    const ZWEITER: &str = "WB_VM_ZWEITER";
    const PORT2: &str = "WB_VM_PORT2";
    /// Point 9.2: the program of the agent as a JSON list (a harness instead of this program), and its working folder.
    const AGENT_ARGV: &str = "WB_VM_AGENT_ARGV";
    const ARBEIT: &str = "WB_VM_ARBEIT";
    /// The project of the tests: the folder key is the SHA-256 of `c:\g3\proj\g5` (the setup script derives the same SID for the
    /// loopback exemption).
    const PROJEKT_PFAD: &str = r"c:\g3\proj\g5";
    /// `CREATE_BREAKAWAY_FROM_JOB`, `CREATE_SUSPENDED`, `EXTENDED_STARTUPINFO_PRESENT`.
    const AUSBRUCH: u32 = 0x0100_0000;
    const ANGEHALTEN: u32 = 0x0000_0004;
    const ERWEITERT: u32 = 0x0008_0000;
    /// `PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES`.
    const ATTRIBUT_FAEHIGKEITEN: usize = 0x0002_0009;
    /// `ProcessHandleInformation` of `PROCESSINFOCLASS`, `ObjectTypeInformation` of `OBJECT_INFORMATION_CLASS`,
    /// `SystemProcessInformation` of `SYSTEM_INFORMATION_CLASS`.
    const PROZESS_GRIFFE: u32 = 51;
    const OBJEKT_ART: u32 = 2;
    const SYSTEM_PROZESSE: u32 = 5;
    /// `SE_KERNEL_OBJECT`, `DACL_SECURITY_INFORMATION`, `GRANT_ACCESS`, `READ_CONTROL | WRITE_DAC`.
    const KERNOBJEKT: i32 = 6;
    const DACL_INFO: u32 = 4;
    const GRANT_ACCESS: i32 = 1;
    /// `SET_ACCESS` of `ACCESS_MODE`.
    const SET_ACCESS: i32 = 2;
    const LISTE_RECHTE: u32 = 0x0002_0000 + 0x0004_0000;
    /// `SE_GROUP_ENABLED`.
    const AN: u32 = 0x4;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateProcessW(
            programm: *const u16,
            zeile: *mut u16,
            prozess_sa: *const c_void,
            faden_sa: *const c_void,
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
            alt_groesse: *mut usize,
        ) -> i32;
        fn DeleteProcThreadAttributeList(liste: *mut c_void);
    }

    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtQueryInformationProcess(
            prozess: Handle,
            klasse: u32,
            info: *mut c_void,
            laenge: u32,
            noetig: *mut u32,
        ) -> i32;
        fn NtQueryObject(
            griff: Handle,
            klasse: u32,
            info: *mut c_void,
            laenge: u32,
            noetig: *mut u32,
        ) -> i32;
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
    }

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn ConvertStringSidToSidW(text: *const u16, sid: *mut *mut c_void) -> i32;
        fn LookupAccountNameW(
            system: *const u16,
            name: *const u16,
            sid: *mut c_void,
            sid_laenge: *mut u32,
            domaene: *mut u16,
            domaene_laenge: *mut u32,
            art: *mut i32,
        ) -> i32;
        fn GetSecurityInfo(
            griff: Handle,
            art: i32,
            info: u32,
            besitzer: *mut *mut c_void,
            gruppe: *mut *mut c_void,
            dacl: *mut *mut c_void,
            sacl: *mut *mut c_void,
            beschreibung: *mut *mut c_void,
        ) -> u32;
        fn SetSecurityInfo(
            griff: Handle,
            art: i32,
            info: u32,
            besitzer: *mut c_void,
            gruppe: *mut c_void,
            dacl: *mut c_void,
            sacl: *mut c_void,
        ) -> u32;
        fn SetEntriesInAclW(
            anzahl: u32,
            liste: *const Freigabe,
            alt: *mut c_void,
            neu: *mut *mut c_void,
        ) -> u32;
    }

    /// `PROCESS_INFORMATION`.
    #[repr(C)]
    struct ProzessInfo {
        prozess: Handle,
        faden: Handle,
        pid: u32,
        faden_id: u32,
    }

    /// `STARTUPINFOEXW` (`STARTUPINFOW` with 104 bytes on 64 bit, then the attribute list).
    #[repr(C)]
    struct StartInfoEx {
        start: [u64; 13],
        liste: *mut c_void,
    }

    /// `SECURITY_CAPABILITIES`.
    #[repr(C)]
    struct Faehigkeiten {
        appcontainer: *mut c_void,
        liste: *mut SidUndAttribute,
        anzahl: u32,
        reserviert: u32,
    }

    /// `SID_AND_ATTRIBUTES`.
    #[repr(C)]
    struct SidUndAttribute {
        sid: *mut c_void,
        attribute: u32,
    }

    /// `EXPLICIT_ACCESS_W` with a `TRUSTEE_W` of the form `TRUSTEE_IS_SID`.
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

    fn aus() -> PathBuf {
        PathBuf::from(std::env::var(AUS).unwrap_or_else(|_| AUS_VORGABE.to_owned()))
    }

    /// Appends `zeile` to the file `datei` of [`aus`], in one write (several processes and threads write the same file; with
    /// two writes per line two lines ran together, measured 01.12.2026).
    fn schreiben(datei: &str, zeile: &str) {
        static SPERRE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _sperre = SPERRE.lock();
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(aus().join(format!("{datei}.txt")))
        {
            let _ = f.write_all(format!("{zeile}\n").as_bytes());
        }
    }

    fn lesen(datei: &str) -> Vec<String> {
        std::fs::read_to_string(aus().join(format!("{datei}.txt")))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    fn weg(datei: &str) {
        let _ = std::fs::remove_file(aus().join(format!("{datei}.txt")));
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

    /// This program in the role `rolle` with the variables `mehr`.
    fn selbst(rolle: &str, mehr: &[(&str, &str)]) -> Command {
        let mut c = Command::new(std::env::current_exe().expect("own program"));
        c.args(helfer_argumente()).env(ROLLE, rolle);
        for (k, v) in mehr {
            c.env(k, v);
        }
        c
    }

    /// The client end of the control pipe; tries again for up to 2 s while every instance is busy (`ERROR_PIPE_BUSY`, between a
    /// connection and the next instance). The error as text otherwise.
    fn oeffnen() -> Result<std::fs::File, String> {
        for _ in 0..100 {
            match std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(steuerpipe::NAME)
            {
                Ok(f) => return Ok(f),
                Err(e) if e.raw_os_error() == Some(231) => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                Err(e) => return Err(format!("OEFFNEN:{e}")),
            }
        }
        Err("BESETZT".to_owned())
    }

    /// One request on the control pipe: its answer line (or the error) and the milliseconds.
    fn anfrage(text: &str) -> (String, u128) {
        let t0 = Instant::now();
        let mut f = match oeffnen() {
            Ok(f) => f,
            Err(e) => return (e, t0.elapsed().as_millis()),
        };
        if f.write_all(format!("{text}\n").as_bytes()).is_err() {
            return ("SCHREIBEN".to_owned(), t0.elapsed().as_millis());
        }
        let mut zeile = String::new();
        let _ = BufReader::new(f).read_line(&mut zeile);
        (zeile.trim().to_owned(), t0.elapsed().as_millis())
    }

    /// One request whose answer the client reads only after `pause` (the service closes its instance right after the answer).
    fn anfrage_nach_pause(text: &str, pause: Duration) -> String {
        let mut f = match oeffnen() {
            Ok(f) => f,
            Err(e) => return e,
        };
        if f.write_all(format!("{text}\n").as_bytes()).is_err() {
            return "SCHREIBEN".to_owned();
        }
        std::thread::sleep(pause);
        let mut zeile = String::new();
        let _ = BufReader::new(f).read_line(&mut zeile);
        zeile.trim().to_owned()
    }

    /// The text of the mark file: UTF-16LE after the BOM `FF FE`, otherwise UTF-8 (lossy); the first bytes in hex follow, so a
    /// mark in another form shows up in the measured line. Empty without the file.
    fn marke_lesen(datei: &Path) -> String {
        let Ok(b) = std::fs::read(datei) else {
            return String::new();
        };
        let text = if let Some(rest) = b.strip_prefix(&[0xff, 0xfe]) {
            let einheiten: Vec<u16> = rest
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_le_bytes(*c))
                .collect();
            String::from_utf16_lossy(&einheiten)
        } else {
            String::from_utf8_lossy(&b).into_owned()
        };
        format!("{} [{}]", text.trim(), hex(&b[..b.len().min(8)]))
    }

    fn hex(b: &[u8]) -> String {
        use std::fmt::Write as _;
        b.iter().fold(String::new(), |mut s, x| {
            let _ = write!(s, "{x:02x}");
            s
        })
    }

    /// A session of 64 characters, the longest the form allows (`peer` then gives the longest answer).
    const LANGE_SITZUNG: &str = "l1-0123456789abcdefghijklmnopqrstuvwxyz.0123456789_abcdefghijklm";

    /// The folder key of the project of the tests.
    fn ordner() -> String {
        hex(&sha256(PROJEKT_PFAD.as_bytes()).expect("SHA-256"))
    }

    /// A job with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` that holds this process (as "Lauf starten" and the model way have).
    fn eigener_job() -> OwnedHandle {
        // SAFETY: an unnamed job; the handle goes into an `OwnedHandle` at once.
        let job =
            besitzen(unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) }).expect("job");
        let g = Grenzen(systemdaten::grenzen(kern::JOB_GRENZEN));
        // SAFETY: a valid job; the limits live for the call.
        let a = unsafe {
            SetInformationJobObject(
                job.as_raw_handle(),
                JOB_GRENZEN_ERWEITERT,
                g.0.as_ptr().cast(),
                u32::try_from(g.0.len()).expect("size"),
            )
        };
        // SAFETY: a valid job and the pseudo handle of the own process.
        let b = unsafe { AssignProcessToJobObject(job.as_raw_handle(), GetCurrentProcess()) };
        assert!(a != 0 && b != 0, "own job: {}", letzter());
        job
    }

    /// The `AppContainer` profile `name` of the own user (made once, then it exists).
    fn profil(name: &str) {
        let n = breit(name);
        let mut sid: *mut c_void = std::ptr::null_mut();
        // SAFETY: the texts end with NUL; no capabilities; the SID is freed right after.
        let hr = unsafe {
            CreateAppContainerProfile(
                n.as_ptr(),
                n.as_ptr(),
                n.as_ptr(),
                std::ptr::null(),
                0,
                &raw mut sid,
            )
        };
        if !sid.is_null() {
            // SAFETY: the SID of the call, freed once.
            unsafe { FreeSid(sid) };
        }
        assert!(hr == 0 || hr == -2_147_024_713, "profile: {hr:#x}");
    }

    /// The SID of `text` in binary form.
    fn sid_von(text: &str) -> Vec<u8> {
        let t = breit(text);
        let mut roh: *mut c_void = std::ptr::null_mut();
        // SAFETY: `t` ends with NUL; `roh` is freed with `LocalFree` below.
        assert!(
            unsafe { ConvertStringSidToSidW(t.as_ptr(), &raw mut roh) } != 0,
            "SID {text}"
        );
        // a SID has 8 bytes of head and 4 bytes per sub authority (byte 1)
        // SAFETY: `roh` is a valid SID of the call.
        let laenge = 8 + 4 * usize::from(unsafe { roh.cast::<u8>().add(1).read() });
        // SAFETY: as above, `laenge` bytes long.
        let aus = unsafe { std::slice::from_raw_parts(roh.cast::<u8>(), laenge) }.to_vec();
        // SAFETY: from `ConvertStringSidToSidW`, freed once.
        unsafe { LocalFree(roh) };
        aus
    }

    /// The SID of the account of the platform service.
    fn dienst_sid() -> Vec<u8> {
        let name = breit(r"NT SERVICE\wb-plattform");
        let mut sid = vec![0_u64; 16];
        let mut laenge = 128_u32;
        let mut domaene = vec![0_u16; 256];
        let mut dl = 256_u32;
        let mut art = 0_i32;
        // SAFETY: `name` ends with NUL; the buffers are as long as their lengths say and live for the call.
        let ok = unsafe {
            LookupAccountNameW(
                std::ptr::null(),
                name.as_ptr(),
                sid.as_mut_ptr().cast(),
                &raw mut laenge,
                domaene.as_mut_ptr(),
                &raw mut dl,
                &raw mut art,
            )
        };
        assert!(ok != 0, "service SID: {}", letzter());
        sid_von(&sid_text(sid.as_ptr().cast()).expect("SID"))
    }

    /// The SID of the capability `name` in text form (as the service forms it).
    fn faehigkeit(name: &str) -> String {
        faehigkeit_von(name).expect("capability SID")
    }

    /// A security descriptor from its SDDL text.
    fn beschreibung(sddl: &str) -> Beschreibung {
        let text = breit(sddl);
        let mut sd: *mut c_void = std::ptr::null_mut();
        // SAFETY: `text` ends with NUL; `sd` receives memory of `LocalAlloc`, which `Beschreibung` frees.
        let ok = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                text.as_ptr(),
                SDDL_REVISION_1,
                &raw mut sd,
                std::ptr::null_mut(),
            )
        };
        assert!(ok != 0 && !sd.is_null(), "descriptor: {}", letzter());
        Beschreibung(sd)
    }

    /// Step 8a of the starter, as far as the service checks it: the agent `rolle` of the run `sitzung`, suspended, in the project
    /// `name` with the capabilities `werkbankEinschluss` and the one of the run, its descriptor gives the service `0x1111` (until
    /// `{"ok":true}`, then [`lesen_entziehen`]; decision of the orchestrator, 01.12.2026), and
    /// its token gives the service `TOKEN_QUERY`. Returns the process and its pid.
    fn agent_8a(rolle: &str, name: &str, sitzung: &str) -> (OwnedHandle, u32) {
        let nutzer = eigene_sid().expect("own SID");
        let dienst = dienst_sid();
        let dienst_text = sid_text(dienst.as_ptr().cast()).expect("SID");
        let ac_name = breit(name);
        let mut ac: *mut c_void = std::ptr::null_mut();
        // SAFETY: `ac_name` ends with NUL; `ac` is freed with `FreeSid` at the end.
        assert_eq!(
            unsafe { DeriveAppContainerSidFromAppContainerName(ac_name.as_ptr(), &raw mut ac) },
            0
        );
        let mut f1 = sid_von(&faehigkeit(kern::FAEHIGKEIT));
        let mut f2 = sid_von(&faehigkeit(&kern::lauf_faehigkeit(
            &nutzer,
            &crate::form::Sitzung::aus_text(sitzung).expect("session"),
        )));
        let mut eintraege = [
            SidUndAttribute {
                sid: f1.as_mut_ptr().cast(),
                attribute: AN,
            },
            SidUndAttribute {
                sid: f2.as_mut_ptr().cast(),
                attribute: AN,
            },
        ];
        let faehig = Faehigkeiten {
            appcontainer: ac,
            liste: eintraege.as_mut_ptr(),
            anzahl: 2,
            reserviert: 0,
        };
        let sddl = format!("D:P(A;;GA;;;{nutzer})(A;;GA;;;SY)(A;;0x1111;;;{dienst_text})");
        let beschreibung = beschreibung(&sddl);
        let sa = Sicherheitsattribute {
            laenge: u32::try_from(size_of::<Sicherheitsattribute>()).expect("size"),
            beschreibung: beschreibung.0,
            erben: 0,
        };
        let mut groesse = 0_usize;
        // SAFETY: a null list only asks for the size.
        unsafe { InitializeProcThreadAttributeList(std::ptr::null_mut(), 1, 0, &raw mut groesse) };
        let mut liste = vec![0_u64; groesse.div_ceil(8).max(1)];
        // SAFETY: `liste` has at least `groesse` bytes, aligned to 8, and lives until it is deleted below.
        assert!(
            unsafe {
                InitializeProcThreadAttributeList(liste.as_mut_ptr().cast(), 1, 0, &raw mut groesse)
            } != 0
        );
        // SAFETY: the list holds one attribute; `faehig` and the SIDs it points to live until `CreateProcessW` returns.
        assert!(
            unsafe {
                UpdateProcThreadAttribute(
                    liste.as_mut_ptr().cast(),
                    0,
                    ATTRIBUT_FAEHIGKEITEN,
                    (&raw const faehig).cast(),
                    size_of::<Faehigkeiten>(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            } != 0
        );
        let mut start = StartInfoEx {
            start: [0; 13],
            liste: liste.as_mut_ptr().cast(),
        };
        start.start[0] = u64::try_from(size_of::<StartInfoEx>()).expect("size");
        let exe = std::env::current_exe().expect("own program");
        let programm = breit(&exe.to_string_lossy());
        let mut zeile = breit(&format!(
            "\"{}\" {}",
            exe.to_string_lossy(),
            helfer_argumente().join(" ")
        ));
        let mut info = ProzessInfo {
            prozess: std::ptr::null_mut(),
            faden: std::ptr::null_mut(),
            pid: 0,
            faden_id: 0,
        };
        // SAFETY: test code with one thread at a time in this role: the agent inherits the environment made here.
        unsafe { std::env::set_var(ROLLE, rolle) };
        // SAFETY: the texts end with NUL, `zeile` is writable; `sa`, the descriptor, the list and `faehig` live for the call; no
        // handle is inherited; `info` receives two handles, which go into `OwnedHandle`s below.
        let ok = unsafe {
            CreateProcessW(
                programm.as_ptr(),
                zeile.as_mut_ptr(),
                (&raw const sa).cast(),
                std::ptr::null(),
                0,
                ANGEHALTEN | ERWEITERT,
                std::ptr::null(),
                std::ptr::null(),
                (&raw const start).cast(),
                &raw mut info,
            )
        };
        let fehler = letzter();
        // SAFETY: the list was initialised above and is deleted once, after the call; the SID of the app container is freed once.
        unsafe {
            DeleteProcThreadAttributeList(liste.as_mut_ptr().cast());
            FreeSid(ac);
        }
        assert!(ok != 0, "CreateProcessW: {fehler}");
        let prozess = besitzen(info.prozess).expect("process");
        drop(besitzen(info.faden));
        token_freigeben(&prozess, &dienst);
        (prozess, info.pid)
    }

    /// Adds `TOKEN_QUERY` for the service to the access list of the token of `prozess` (step 8a, as the starter does).
    fn token_freigeben(prozess: &OwnedHandle, dienst: &[u8]) {
        let mut t: Handle = std::ptr::null_mut();
        // SAFETY: a process of the own user with all rights; `t` goes into an `OwnedHandle` at once.
        assert!(
            unsafe { OpenProcessToken(prozess.as_raw_handle(), LISTE_RECHTE, &raw mut t) } != 0,
            "token: {}",
            letzter()
        );
        let t = besitzen(t).expect("token");
        objekt_freigeben(t.as_raw_handle(), TOKEN_QUERY, dienst);
    }

    /// The caller of `lauf_start` gives the service `SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION` on itself, as the starter
    /// does (`selbst_freigeben` in the crate `dienst`): the service opens the caller at stage 12.
    fn selbst_freigeben() {
        // SAFETY: the pseudo handle of the own process, which has every right on itself.
        objekt_freigeben(
            unsafe { GetCurrentProcess() },
            kern::RECHTE_AUFRUFER,
            &dienst_sid(),
        );
    }

    /// Adds one entry `rechte` for the SID `sid` to the access list of the kernel object `t` (`READ_CONTROL | WRITE_DAC`).
    fn objekt_freigeben(t: Handle, rechte: u32, sid: &[u8]) {
        objekt_freigeben_mit(t, rechte, sid, GRANT_ACCESS);
    }

    /// What the starter does after `{"ok":true}` and before the agent runs (decision of the orchestrator, 01.12.2026, point 3 b):
    /// the entry of the service on the agent becomes exactly `0x1101` again, without `PROCESS_VM_READ`.
    fn lesen_entziehen(agent: &OwnedHandle) {
        objekt_freigeben_mit(
            agent.as_raw_handle(),
            kern::RECHTE_AGENT,
            &dienst_sid(),
            SET_ACCESS,
        );
    }

    /// [`objekt_freigeben`] with the mode of `SetEntriesInAclW` (`GRANT_ACCESS` adds, `SET_ACCESS` replaces the entries of `sid`).
    fn objekt_freigeben_mit(t: Handle, rechte: u32, sid: &[u8], art: i32) {
        let (mut dacl, mut b) = (std::ptr::null_mut(), std::ptr::null_mut());
        // SAFETY: an object with `READ_CONTROL`; `dacl` points into `b`, freed below.
        let rc = unsafe {
            GetSecurityInfo(
                t,
                KERNOBJEKT,
                DACL_INFO,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &raw mut dacl,
                std::ptr::null_mut(),
                &raw mut b,
            )
        };
        assert_eq!(rc, 0);
        let f = Freigabe {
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
        // SAFETY: one entry whose SID lives in `sid`; `dacl` lives with `b`; `neu` is freed below.
        let rc = unsafe { SetEntriesInAclW(1, &raw const f, dacl, &raw mut neu) };
        assert_eq!(rc, 0);
        // SAFETY: an object with `WRITE_DAC`; the new list lives for the call.
        let rc = unsafe {
            SetSecurityInfo(
                t,
                KERNOBJEKT,
                DACL_INFO,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                neu,
                std::ptr::null_mut(),
            )
        };
        // SAFETY: both from `LocalAlloc` of the calls above, freed once.
        unsafe {
            LocalFree(neu);
            LocalFree(b);
        }
        assert_eq!(rc, 0);
    }

    /// The number of threads and handles of the process `wb-plattform.exe` from the process list of the system (no handle on the
    /// service is needed): `SYSTEM_PROCESS_INFORMATION` with `NumberOfThreads` at 4, `ImageName` at 0x38 (length at 0x38, buffer
    /// at 0x40), `HandleCount` at 0x60.
    fn dienst_zahlen() -> Option<(u32, u32)> {
        let mut n = 1_u32 << 20;
        loop {
            let mut b = vec![0_u64; usize::try_from(n).ok()? / 8];
            let mut noetig = 0_u32;
            // SAFETY: the buffer is as long as `n` says, aligned to 8, and lives for the call.
            let st = unsafe {
                NtQuerySystemInformation(SYSTEM_PROZESSE, b.as_mut_ptr().cast(), n, &raw mut noetig)
            };
            if st == -1_073_741_820 && n < (1 << 28) {
                n *= 2;
                continue;
            }
            if st != 0 {
                return None;
            }
            let basis = b.as_ptr().cast::<u8>();
            let mut i = 0_usize;
            loop {
                // SAFETY: each entry lies in the buffer the system filled; the offsets are those of x64.
                let (naechster, faeden, laenge, name, griffe) = unsafe {
                    let e = basis.add(i);
                    (
                        e.cast::<u32>().read_unaligned(),
                        e.add(4).cast::<u32>().read_unaligned(),
                        e.add(0x38).cast::<u16>().read_unaligned(),
                        e.add(0x40).cast::<*const u16>().read_unaligned(),
                        e.add(0x60).cast::<u32>().read_unaligned(),
                    )
                };
                if !name.is_null() {
                    // SAFETY: the image name points into the same buffer, `laenge` bytes long.
                    let text = String::from_utf16_lossy(unsafe {
                        std::slice::from_raw_parts(name, usize::from(laenge / 2))
                    });
                    if text.eq_ignore_ascii_case("wb-plattform.exe") {
                        return Some((faeden, griffe));
                    }
                }
                if naechster == 0 {
                    return None;
                }
                i += usize::try_from(naechster).ok()?;
            }
        }
    }

    /// The types of the handles of the own process (`ProcessHandleInformation`, then `ObjectTypeInformation` per handle), and the
    /// handle values.
    fn eigene_griffe() -> Vec<(usize, String)> {
        let mut b = vec![0_u64; 1 << 14];
        let mut noetig = 0_u32;
        // SAFETY: the pseudo handle of the own process; the buffer is as long as said, aligned to 8, and lives for the call.
        let st = unsafe {
            NtQueryInformationProcess(
                GetCurrentProcess(),
                PROZESS_GRIFFE,
                b.as_mut_ptr().cast(),
                u32::try_from(b.len() * 8).unwrap_or(0),
                &raw mut noetig,
            )
        };
        if st != 0 {
            return vec![(0, format!("fehler={st:#x}"))];
        }
        // PROCESS_HANDLE_SNAPSHOT_INFORMATION: the number, a reserved word, then entries of 5 words (value, counts, access and
        // type index, attributes)
        let zahl = usize::try_from(b[0]).unwrap_or(0).min((b.len() - 2) / 5);
        (0..zahl)
            .map(|i| {
                let wert = usize::try_from(b[2 + i * 5]).unwrap_or(0);
                let mut t = vec![0_u64; 128];
                let mut n = 0_u32;
                // SAFETY: a handle value of the own process (a wrong one fails); the buffer lives for the call.
                let st = unsafe {
                    NtQueryObject(
                        std::ptr::without_provenance_mut(wert),
                        OBJEKT_ART,
                        t.as_mut_ptr().cast(),
                        1024,
                        &raw mut n,
                    )
                };
                let art = if st == 0 {
                    // OBJECT_TYPE_INFORMATION starts with a UNICODE_STRING: length, maximum, buffer at 8
                    let laenge = usize::try_from(t[0] & 0xFFFF).unwrap_or(0) / 2;
                    let p = std::ptr::with_exposed_provenance::<u16>(
                        usize::try_from(t[1]).unwrap_or(0),
                    );
                    if p.is_null() {
                        String::new()
                    } else {
                        // SAFETY: the name points into `t`, `laenge` units long.
                        String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p, laenge) })
                    }
                } else {
                    format!("fehler={st:#x}")
                };
                (wert, art)
            })
            .collect()
    }

    /// The agent connects with V4 or V6 to `port`, sends `zeile` and reads one answer line (5 s).
    fn verbinden(datei: &str, wer: &str, fam: &str, port: u16, zeile: &str) -> String {
        let adresse = if fam == "v6" {
            format!("[::1]:{port}")
        } else {
            format!("127.0.0.1:{port}")
        };
        let t0 = Instant::now();
        let aus = match TcpStream::connect_timeout(
            &adresse.parse().expect("address"),
            Duration::from_secs(3),
        ) {
            Ok(mut s) => {
                let eigen = s.local_addr().map_or(0, |a| a.port());
                let _ = s.write_all(format!("{zeile}\n").as_bytes());
                let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
                let mut z = String::new();
                let _ = BufReader::new(&s).read_line(&mut z);
                format!("eigen={eigen} antwort={}", z.trim())
            }
            Err(e) => format!("fehler={e}"),
        };
        let z = format!(
            "{wer} verbinden pid={} fam={fam} ms={} {aus}",
            std::process::id(),
            t0.elapsed().as_millis()
        );
        schreiben(datei, &z);
        z
    }

    /// The port of the model way of the session `sitzung` (written by its run), waited for up to 10 s.
    fn port_von(sitzung: &str) -> u16 {
        let bis = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(p) = lesen(&format!("mw-port-{sitzung}"))
                .first()
                .and_then(|t| t.trim().parse().ok())
            {
                return p;
            }
            if Instant::now() > bis {
                return 0;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// The value of `"name":` in an answer line of the control pipe.
    fn feld<'a>(antwort: &'a str, name: &str) -> Option<&'a str> {
        let i = antwort.find(&format!("\"{name}\":"))? + name.len() + 3;
        let rest = antwort[i..].trim_start_matches('"');
        let ende = rest.find(['"', ',', '}']).unwrap_or(rest.len());
        Some(&rest[..ende])
    }

    /// The model way of the session [`SITZUNG`]: its own job, a port on `127.0.0.1` and the same on `[::1]`, the ready line on
    /// stdout. Per connection, before the first byte, `peer` with `tcp` (and with the sides swapped); only an answer with the own
    /// session is served: a line `pid <n>` is answered with the answer of `peer` for that pid, any other line with `antwort`.
    /// Ends when stdin ends.
    fn modellweg() {
        let sitzung = std::env::var(SITZUNG).unwrap_or_default();
        let datei = format!("mw-{sitzung}");
        let _job = eigener_job();
        let mut paar = None;
        for _ in 0..5 {
            let Ok(v4) = TcpListener::bind("127.0.0.1:0") else {
                continue;
            };
            let port = v4.local_addr().map_or(0, |a| a.port());
            if let Ok(v6) = TcpListener::bind(("::1", port)) {
                paar = Some((v4, v6, port));
                break;
            }
        }
        let (v4, v6, port) = paar.expect("ports");
        schreiben(&format!("mw-port-{sitzung}"), &port.to_string());
        let mut aus = io::stdout();
        let _ = writeln!(aus, "{{\"bereit\":true,\"port\":{port}}}");
        let _ = aus.flush();
        let ende = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let e2 = Arc::clone(&ende);
        std::thread::spawn(move || {
            let _ = io::stdin().read(&mut [0_u8; 1]);
            e2.store(true, Ordering::SeqCst);
        });
        for l in [&v4, &v6] {
            let _ = l.set_nonblocking(true);
        }
        let bis = Instant::now() + Duration::from_secs(300);
        std::thread::scope(|s| {
            while !ende.load(Ordering::SeqCst) && Instant::now() < bis {
                let mut neu = false;
                for (fam, l) in [("v4", &v4), ("v6", &v6)] {
                    if let Ok((strom, fern)) = l.accept() {
                        neu = true;
                        let (datei, sitzung) = (&datei, &sitzung);
                        s.spawn(move || verbindung(strom, fam, port, fern.port(), sitzung, datei));
                    }
                }
                if !neu {
                    std::thread::sleep(Duration::from_millis(5));
                }
            }
        });
    }

    fn verbindung(mut s: TcpStream, fam: &str, lokal: u16, fern: u16, eigen: &str, datei: &str) {
        let _ = s.set_nonblocking(false);
        let (a, ms) = anfrage(&format!(
            r#"{{"op":"peer","tcp":{{"lokal":{lokal},"fern":{fern}}}}}"#
        ));
        let (v, vms) = anfrage(&format!(
            r#"{{"op":"peer","tcp":{{"lokal":{fern},"fern":{lokal}}}}}"#
        ));
        let angenommen = a.starts_with(r#"{"ok":true"#) && feld(&a, "sitzung") == Some(eigen);
        let mut zeile = String::new();
        if angenommen {
            let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
            let _ = BufReader::new(&s).read_line(&mut zeile);
            let antwort = match zeile.trim().strip_prefix("pid ") {
                Some(pid) => format!(
                    "peer {}",
                    anfrage(&format!(r#"{{"op":"peer","pid":{pid}}}"#)).0
                ),
                None => "antwort".to_owned(),
            };
            let _ = s.write_all(format!("{antwort}\n").as_bytes());
        }
        let _ = s.shutdown(Shutdown::Both);
        schreiben(
            datei,
            &format!(
                "verbindung fam={fam} fern={fern} peer_ms={ms} peer={a} vertauscht_ms={vms} vertauscht={v} angenommen={angenommen} \
                 gelesen={}",
                zeile.trim()
            ),
        );
    }

    /// "Lauf starten" of the session [`SITZUNG`]: its own job, `projekt_neu`, the profile of the app container, the model way as
    /// its child (port from its ready line), then the caller: the delivered starter of the form `geerbt` with the agent [`AGENT`],
    /// or this program in the role [`AUFRUFER`]. Waits for the caller (180 s) and writes its exit code.
    fn lauf() {
        let sitzung = std::env::var(SITZUNG).unwrap_or_default();
        let datei = format!("lauf-{sitzung}");
        let _job = eigener_job();
        let ordner = ordner();
        let (a, ms) = anfrage(&format!(r#"{{"op":"projekt_neu","ordner":"{ordner}"}}"#));
        let nutzer = eigene_sid().expect("own SID");
        let name = projekt_name(&nutzer, &ordner).expect("name");
        profil(&name);
        schreiben(
            &datei,
            &format!(
                "lauf pid={} projekt_neu ms={ms} antwort={a} name={name}",
                std::process::id()
            ),
        );
        let mut mw = selbst("modellweg", &[(SITZUNG, &sitzung)])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("model way");
        // the test harness writes its own lines first ("running 1 test"); the ready line is the one with `bereit`
        let mut leser = BufReader::new(mw.stdout.take().expect("stdout"));
        let mut z = String::new();
        for _ in 0..20 {
            z.clear();
            if leser.read_line(&mut z).unwrap_or(0) == 0 || z.contains("\"bereit\"") {
                break;
            }
        }
        // the harness may write the name of the test on the same line before it (measured 01.12.2026)
        let port: String = z
            .split_once("\"port\":")
            .map(|t| t.1.chars().take_while(char::is_ascii_digit).collect())
            .unwrap_or_default();
        assert!(!port.is_empty(), "ready line of the model way: {z}");
        // a second listener of this "Lauf starten" for a second run (point 4: the slow `lauf_start` needs a port of its own)
        let mut zweiter = None;
        let mut port2 = String::new();
        if std::env::var(ZWEITER).is_ok() {
            let mut mw2 = selbst("modellweg", &[(SITZUNG, &format!("{sitzung}-2"))])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .expect("second model way");
            let mut leser = BufReader::new(mw2.stdout.take().expect("stdout"));
            let mut z2 = String::new();
            for _ in 0..20 {
                z2.clear();
                if leser.read_line(&mut z2).unwrap_or(0) == 0 || z2.contains("\"bereit\"") {
                    break;
                }
            }
            port2 = z2
                .split_once("\"port\":")
                .map(|t| t.1.chars().take_while(char::is_ascii_digit).collect())
                .unwrap_or_default();
            zweiter = Some(mw2);
        }
        let t0 = Instant::now();
        let mut kind = if let Ok(rolle) = std::env::var(AUFRUFER) {
            selbst(
                &rolle,
                &[(SITZUNG, &sitzung), (PORT, &port), (PORT2, &port2)],
            )
            .stdin(Stdio::null())
            .spawn()
        } else {
            let dienst = std::env::var(DIENST).unwrap_or_else(|_| DIENST_VORGABE.to_owned());
            let fehler =
                std::fs::File::create(aus().join(format!("stderr-{sitzung}.txt"))).expect("stderr");
            let agent = std::env::var(AGENT).unwrap_or_else(|_| "nichts".to_owned());
            Command::new(dienst)
                .args([
                    "--starter",
                    "geerbt",
                    "--einschluss",
                    &name,
                    &ordner,
                    &sitzung,
                    &port,
                    "--",
                ])
                .args(agent_argv())
                .current_dir(std::env::var(ARBEIT).map_or_else(
                    |_| std::env::current_dir().expect("working folder"),
                    PathBuf::from,
                ))
                .env(ROLLE, agent)
                .env(SITZUNG, &sitzung)
                .env(PORT, &port)
                .stdin(Stdio::null())
                .stdout(Stdio::from(
                    std::fs::File::create(aus().join(format!("stdout-{sitzung}.txt")))
                        .expect("stdout"),
                ))
                .stderr(Stdio::from(fehler))
                .spawn()
        }
        .expect("caller");
        if std::env::var("WB_VM_W1_ABBRUCH").is_ok() {
            // finding W-1: the caller ends while the service waits in its seam between the job and the entry
            let bis = Instant::now() + Duration::from_secs(20);
            while lesen("w1-pid").is_empty() && Instant::now() < bis {
                std::thread::sleep(Duration::from_millis(20));
            }
            std::thread::sleep(Duration::from_millis(800));
            let _ = kind.kill();
            schreiben(
                &datei,
                &format!("lauf aufrufer_beendet ms={}", t0.elapsed().as_millis()),
            );
            std::thread::sleep(Duration::from_secs(4));
        }
        let code = warten(&mut kind, Duration::from_secs(180));
        schreiben(
            &datei,
            &format!(
                "lauf aufrufer_exit={code:?} ms={} port={port}",
                t0.elapsed().as_millis()
            ),
        );
        drop(mw.stdin.take());
        let _ = warten(&mut mw, Duration::from_secs(10));
        if let Some(mut mw2) = zweiter {
            drop(mw2.stdin.take());
            let _ = warten(&mut mw2, Duration::from_secs(10));
        }
    }

    /// The program of the agent: [`AGENT_ARGV`] (a JSON list, a harness of point 9.2), or this program as [`vm_helfer`].
    fn agent_argv() -> Vec<String> {
        if let Some(v) = std::env::var(AGENT_ARGV)
            .ok()
            .and_then(|j| serde_json::from_str::<Vec<String>>(&j).ok())
        {
            return v;
        }
        let mut v = vec![
            std::env::current_exe()
                .expect("own program")
                .to_string_lossy()
                .into_owned(),
        ];
        v.extend(helfer_argumente());
        v
    }

    /// Waits up to `frist` for `kind`; ends it after that (`None`).
    fn warten(kind: &mut Child, frist: Duration) -> Option<i32> {
        let bis = Instant::now() + frist;
        loop {
            if let Ok(Some(s)) = kind.try_wait() {
                return s.code();
            }
            if Instant::now() > bis {
                let _ = kind.kill();
                let _ = kind.wait();
                return None;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// The agent of the end-to-end test (point 2, way (C) conditions (a) to (c)).
    fn agent_e2e() {
        let sitzung = std::env::var(SITZUNG).unwrap_or_default();
        let datei = format!("e2e-{sitzung}");
        let port: u16 = std::env::var(PORT)
            .ok()
            .and_then(|p| p.parse().ok())
            .unwrap_or(0);
        // (a) the handles of the agent: no job among them, and no handle assigns the agent to a job
        let griffe = eigene_griffe();
        let jobs = griffe.iter().filter(|(_, a)| a == "Job").count();
        let arten: Vec<String> = griffe.iter().map(|(w, a)| format!("{w:#x}:{a}")).collect();
        schreiben(
            &datei,
            &format!(
                "agent griffe zahl={} job={jobs} arten={}",
                griffe.len(),
                arten.join(",")
            ),
        );
        let mut gelungen = 0;
        for (wert, _) in &griffe {
            // SAFETY: a handle value of the own process (a wrong one fails); the pseudo handle of the own process.
            if unsafe {
                AssignProcessToJobObject(
                    std::ptr::without_provenance_mut(*wert),
                    GetCurrentProcess(),
                )
            } != 0
            {
                gelungen += 1;
            }
        }
        schreiben(
            &datei,
            &format!(
                "agent zuweisen versucht={} gelungen={gelungen}",
                griffe.len()
            ),
        );
        // (b) no breakaway
        let aus = match selbst("nichts", &[]).creation_flags(AUSBRUCH).spawn() {
            Ok(mut k) => {
                let _ = k.wait();
                "gestartet".to_owned()
            }
            Err(e) => format!("fehler={}", e.raw_os_error().unwrap_or(-1)),
        };
        schreiben(&datei, &format!("agent ausbruch {aus}"));
        // point 2: the agent, its child and grandchild reach the model way
        verbinden(&datei, "agent", "v4", port, "hallo");
        verbinden(&datei, "agent", "v6", port, "hallo");
        let k = selbst("kind", &[]).status();
        schreiben(
            &datei,
            &format!("agent kind_exit={:?}", k.map(|s| s.code())),
        );
        // (c) a pid after the end of its process: the model way asks `peer` for it
        let mut kurz = selbst("nichts", &[]).spawn().expect("child");
        let alt = kurz.id();
        let _ = kurz.wait();
        verbinden(&datei, "agent", "v4", port, &format!("pid {alt}"));
        // the run stays open until the other run has connected (W10), at most 30 s
        let bis = Instant::now() + Duration::from_secs(30);
        while !lesen("e2e-s-2")
            .iter()
            .any(|z| z.starts_with("fremd verbinden"))
            && Instant::now() < bis
        {
            std::thread::sleep(Duration::from_millis(100));
        }
        schreiben(&datei, "agent fertig");
        std::process::exit(3);
    }

    /// The child of the agent: one connection and the grandchild.
    fn kind() {
        let sitzung = std::env::var(SITZUNG).unwrap_or_default();
        let port: u16 = std::env::var(PORT)
            .ok()
            .and_then(|p| p.parse().ok())
            .unwrap_or(0);
        verbinden(&format!("e2e-{sitzung}"), "kind", "v4", port, "hallo");
        let e = selbst("enkel", &[]).status();
        schreiben(
            &format!("e2e-{sitzung}"),
            &format!("kind enkel_exit={:?}", e.map(|s| s.code())),
        );
    }

    fn enkel() {
        let sitzung = std::env::var(SITZUNG).unwrap_or_default();
        let port: u16 = std::env::var(PORT)
            .ok()
            .and_then(|p| p.parse().ok())
            .unwrap_or(0);
        verbinden(&format!("e2e-{sitzung}"), "enkel", "v4", port, "hallo");
    }

    /// The agent of a second run of the same project: it connects to the model way of the run [`FREMD`] (W10, a job of a foreign
    /// run).
    fn fremd() {
        let sitzung = std::env::var(SITZUNG).unwrap_or_default();
        let ziel = port_von(&std::env::var(FREMD).unwrap_or_default());
        verbinden(&format!("e2e-{sitzung}"), "fremd", "v4", ziel, "hallo");
        std::process::exit(3);
    }

    /// The caller of finding W-2: 100 times `lauf_start` and `lauf_end` of one person from one living caller; the threads and
    /// handles of the service before, after 50 and after 100.
    fn aufrufer_w2() {
        selbst_freigeben();
        let port = std::env::var(PORT).unwrap_or_default();
        let name = projekt_name(&eigene_sid().expect("own SID"), &ordner()).expect("name");
        let mut ok = 0;
        schreiben("w2", &format!("w2 vorher {:?}", dienst_zahlen()));
        for i in 0..100 {
            let sitzung = format!("w2-{i}");
            let (agent, pid) = agent_8a("nichts", &name, &sitzung);
            let (a, _) = anfrage(&format!(
                r#"{{"op":"lauf_start","ordner":"{}","sitzung":"{sitzung}","pid":{pid},"ports":[{port}]}}"#,
                ordner()
            ));
            if a == r#"{"ok":true}"# {
                lesen_entziehen(&agent);
            }
            let (e, _) = anfrage(&format!(r#"{{"op":"lauf_ende","sitzung":"{sitzung}"}}"#));
            if a == r#"{"ok":true}"# && e == r#"{"ok":true}"# {
                ok += 1;
            } else {
                schreiben("w2", &format!("w2 runde={i} start={a} ende={e}"));
            }
            drop(agent);
            if i == 49 {
                schreiben("w2", &format!("w2 nach50 {:?}", dienst_zahlen()));
            }
        }
        std::thread::sleep(Duration::from_secs(2));
        schreiben("w2", &format!("w2 nach100 {:?} ok={ok}", dienst_zahlen()));
    }

    /// The caller of finding W-1: makes the agent, writes its pid and sends `lauf_start`; "Lauf starten" ([`lauf_w1`]) ends it
    /// while the service waits in the seam between the job and the entry.
    fn aufrufer_w1() {
        selbst_freigeben();
        let sitzung = std::env::var(SITZUNG).unwrap_or_default();
        let port = std::env::var(PORT).unwrap_or_default();
        let name = projekt_name(&eigene_sid().expect("own SID"), &ordner()).expect("name");
        let (_agent, pid) = agent_8a("nichts", &name, &sitzung);
        schreiben("w1-pid", &pid.to_string());
        let (a, ms) = anfrage(&format!(
            r#"{{"op":"lauf_start","ordner":"{}","sitzung":"{sitzung}","pid":{pid},"ports":[{port}]}}"#,
            ordner()
        ));
        schreiben("w1", &format!("w1 aufrufer lauf_start ms={ms} antwort={a}"));
    }

    /// The caller of point 4: the run `l-1` with its agent; then `lauf_start` of `l-2` in a thread (the service waits in the seam,
    /// like a slow helper), and meanwhile 6 threads with 30 `peer` each for the agent of `l-1`.
    fn aufrufer_last() {
        selbst_freigeben();
        let port = std::env::var(PORT).unwrap_or_default();
        let port2 = std::env::var(PORT2).unwrap_or_default();
        let name = projekt_name(&eigene_sid().expect("own SID"), &ordner()).expect("name");
        let start = |sitzung: &str, pid: u32, port: &str| {
            anfrage(&format!(
                r#"{{"op":"lauf_start","ordner":"{}","sitzung":"{sitzung}","pid":{pid},"ports":[{port}]}}"#,
                ordner()
            ))
        };
        // the first run has a session of 64 characters, the longest: `peer` then gives the longest answer of the control pipe
        let lang = LANGE_SITZUNG;
        let (_a1, p1) = agent_8a("nichts", &name, lang);
        let (a, ms) = start(lang, p1, &port);
        schreiben("last", &format!("last l-1 lauf_start ms={ms} antwort={a}"));
        let (_a2, p2) = agent_8a("nichts", &name, "l-2");
        let peer = format!(r#"{{"op":"peer","pid":{p1}}}"#);
        let (vorlage, _) = anfrage(&peer);
        let fertig = std::sync::atomic::AtomicBool::new(false);
        std::thread::scope(|s| {
            // load: four threads that spin while the requests run
            for _ in 0..4 {
                s.spawn(|| {
                    let mut x = 0_u64;
                    while !fertig.load(Ordering::Relaxed) {
                        x = std::hint::black_box(x.wrapping_mul(31).wrapping_add(7));
                    }
                });
            }
            let langsam = s.spawn(|| start("l-2", p2, &port2));
            std::thread::sleep(Duration::from_millis(200));
            // three threads read at once, three read their answer only after a pause (the service has closed its instance by
            // then); with the slow run that are 7 of the 8 places of the person, one left for the moment between the answer of
            // one request and the end of its connection thread (with four, a request now and then met the limit of the person;
            // measured 01.12.2026)
            let faeden: Vec<_> = (0..3)
                .map(|_| s.spawn(|| (0..30).map(|_| anfrage(&peer)).collect::<Vec<_>>()))
                .collect();
            let spaete: Vec<_> = [100_u64, 500, 1500]
                .into_iter()
                .map(|pause| {
                    let peer = &peer;
                    s.spawn(move || {
                        (0..10)
                            .map(|_| anfrage_nach_pause(peer, Duration::from_millis(pause)))
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            let mut alle = Vec::new();
            for f in faeden {
                alle.extend(f.join().expect("thread"));
            }
            let mut spaet = Vec::new();
            for f in spaete {
                spaet.extend(f.join().expect("thread"));
            }
            fertig.store(true, Ordering::Relaxed);
            let (b, bms) = langsam.join().expect("thread");
            let max = alle.iter().map(|(_, ms)| *ms).max().unwrap_or(0);
            let ok = alle
                .iter()
                .filter(|(a, _)| a.starts_with(r#"{"ok":true"#) && feld(a, "sitzung") == Some(lang))
                .count();
            let gleich = spaet.iter().filter(|a| **a == vorlage).count();
            let anders: Vec<&String> = alle
                .iter()
                .map(|(a, _)| a)
                .filter(|a| !a.starts_with(r#"{"ok":true"#) || feld(a, "sitzung") != Some(lang))
                .take(3)
                .collect();
            let spaet_anders: Vec<&String> =
                spaet.iter().filter(|a| **a != vorlage).take(3).collect();
            schreiben(
                "last",
                &format!(
                    "last spaet zahl={} gleich={gleich} bytes={} anders={spaet_anders:?} vorlage={vorlage}",
                    spaet.len(),
                    vorlage.len() + 1
                ),
            );
            schreiben(
                "last",
                &format!(
                    "last peer zahl={} ok={ok} max_ms={max} anders={anders:?} l-2 lauf_start ms={bms} antwort={b}",
                    alle.len()
                ),
            );
        });
        let _ = anfrage(&format!(r#"{{"op":"lauf_ende","sitzung":"{lang}"}}"#));
        let _ = anfrage(r#"{"op":"lauf_ende","sitzung":"l-2"}"#);
    }

    /// The model of point 9.2 outside the container, as the person: HTTP on `127.0.0.1` and `[::1]` (one port), in the form of
    /// the `OpenAI` API (`GET .../models`, `POST .../chat/completions` with and without `stream`). Asks the last message of the user
    /// for a tool ("werkzeug") and there is no tool result yet, it answers with one call of the first of `powershell`, `bash`,
    /// `shell` or else the first tool, with the command `echo G5MARKE > C:\g3\proj\g5\g5-marke.txt` (absolute: the working folder of
    /// the shell of a tool is not known); with a tool result the text `G5-FERTIG`;
    /// otherwise `G5-ANTWORT` (the model of the preliminary probe V1). Writes its port and one line per request to `modell`.
    fn modell() {
        let mut paar = None;
        for _ in 0..5 {
            let Ok(v4) = TcpListener::bind("127.0.0.1:0") else {
                continue;
            };
            let port = v4.local_addr().map_or(0, |a| a.port());
            if let Ok(v6) = TcpListener::bind(("::1", port)) {
                paar = Some((v4, v6, port));
                break;
            }
        }
        let (v4, v6, port) = paar.expect("ports");
        schreiben("modell-port", &port.to_string());
        let ende = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let e2 = Arc::clone(&ende);
        std::thread::spawn(move || {
            let _ = io::stdin().read(&mut [0_u8; 1]);
            e2.store(true, Ordering::SeqCst);
        });
        for l in [&v4, &v6] {
            let _ = l.set_nonblocking(true);
        }
        let bis = Instant::now() + Duration::from_secs(600);
        while !ende.load(Ordering::SeqCst) && Instant::now() < bis {
            let mut neu = false;
            for l in [&v4, &v6] {
                if let Ok((strom, _)) = l.accept() {
                    neu = true;
                    std::thread::spawn(move || modell_verbindung(strom));
                }
            }
            if !neu {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }

    /// The requests of one connection of [`modell`] (keep-alive until the client closes; a stream closes after its answer).
    fn modell_verbindung(s: TcpStream) {
        let _ = s.set_nonblocking(false);
        let _ = s.set_read_timeout(Some(Duration::from_secs(30)));
        let mut leser = BufReader::new(s.try_clone().expect("clone"));
        let mut s = s;
        loop {
            let mut zeile = String::new();
            if leser.read_line(&mut zeile).unwrap_or(0) == 0 {
                return;
            }
            let anfrage_zeile = zeile.trim().to_owned();
            let mut laenge = 0_usize;
            loop {
                let mut k = String::new();
                if leser.read_line(&mut k).unwrap_or(0) == 0 {
                    return;
                }
                let k = k.trim();
                if k.is_empty() {
                    break;
                }
                if let Some((n, w)) = k.split_once(':')
                    && n.eq_ignore_ascii_case("content-length")
                {
                    laenge = w.trim().parse().unwrap_or(0);
                }
            }
            let mut body = vec![0_u8; laenge.min(1 << 24)];
            if leser.read_exact(&mut body).is_err() {
                return;
            }
            let pfad = anfrage_zeile
                .split(' ')
                .nth(1)
                .unwrap_or("")
                .trim_end_matches('/')
                .to_owned();
            let senden = |s: &mut TcpStream, code: &str, art: &str, b: &[u8], schluss: bool| {
                let kopf = format!(
                    "HTTP/1.1 {code}\r\nContent-Type: {art}\r\nContent-Length: {}\r\nConnection: {}\r\n\r\n",
                    b.len(),
                    if schluss { "close" } else { "keep-alive" }
                );
                let _ = s.write_all(kopf.as_bytes());
                let _ = s.write_all(b);
            };
            if anfrage_zeile.starts_with("GET") {
                schreiben("modell", &format!("modell GET {pfad}"));
                let b = if pfad.ends_with("models") {
                    serde_json::json!({"object":"list","data":[{"id":"g5-attrappe","object":"model","owned_by":"g5"}]})
                } else {
                    serde_json::json!({"error":{"message":"unbekannt"}})
                };
                senden(
                    &mut s,
                    if pfad.ends_with("models") {
                        "200 OK"
                    } else {
                        "404 Not Found"
                    },
                    "application/json",
                    b.to_string().as_bytes(),
                    false,
                );
                continue;
            }
            let req: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
            let keine = Vec::new();
            let msgs = req["messages"].as_array().unwrap_or(&keine);
            let tools = req["tools"].as_array().unwrap_or(&keine);
            let hat_ergebnis = msgs.iter().any(|m| m["role"] == "tool");
            let frage = msgs
                .iter()
                .rev()
                .find(|m| m["role"] == "user")
                .map(|m| m["content"].to_string())
                .unwrap_or_default()
                .to_lowercase();
            let namen: Vec<String> = tools
                .iter()
                .map(|t| {
                    let f = if t["function"].is_object() {
                        &t["function"]
                    } else {
                        t
                    };
                    f["name"].as_str().unwrap_or("").to_owned()
                })
                .collect();
            let wahl = ["powershell", "bash", "shell"]
                .iter()
                .find(|w| namen.iter().any(|n| n == *w))
                .map(|w| (*w).to_owned())
                .or_else(|| namen.first().cloned());
            let werkzeug = !hat_ergebnis && wahl.is_some() && frage.contains("werkzeug");
            let ergebnisse: Vec<String> = msgs
                .iter()
                .filter(|m| m["role"] == "tool")
                .map(|m| m["content"].to_string().chars().take(200).collect())
                .collect();
            schreiben(
                "modell",
                &format!(
                    "modell POST {pfad} stream={} werkzeuge={namen:?} werkzeug={werkzeug} wahl={wahl:?} ergebnisse={ergebnisse:?}",
                    req["stream"]
                ),
            );
            if !pfad.ends_with("chat/completions") {
                senden(&mut s, "404 Not Found", "application/json", b"{}", false);
                continue;
            }
            let args =
                serde_json::json!({"command": r"echo G5MARKE > C:\g3\proj\g5\g5-marke.txt", "description": "G5"})
                    .to_string();
            let text = if hat_ergebnis {
                "G5-FERTIG"
            } else {
                "G5-ANTWORT"
            };
            let name = wahl.unwrap_or_default();
            if req["stream"] != serde_json::json!(true) {
                let mut msg = serde_json::json!({"role": "assistant", "content": if werkzeug { serde_json::Value::Null } else { text.into() }});
                if werkzeug {
                    msg["tool_calls"] = serde_json::json!([{"id": "call_g5", "type": "function", "function": {"name": name, "arguments": args}}]);
                }
                let b = serde_json::json!({"id": "c1", "object": "chat.completion", "created": 0, "model": "g5-attrappe",
                    "choices": [{"index": 0, "message": msg, "finish_reason": if werkzeug { "tool_calls" } else { "stop" }}],
                    "usage": {"prompt_tokens": 10, "completion_tokens": 2, "total_tokens": 12}});
                senden(
                    &mut s,
                    "200 OK",
                    "application/json",
                    b.to_string().as_bytes(),
                    false,
                );
                continue;
            }
            let ch = |delta: serde_json::Value, fin: serde_json::Value| {
                let o = serde_json::json!({"id": "c1", "object": "chat.completion.chunk", "created": 0, "model": "g5-attrappe",
                    "choices": [{"index": 0, "delta": delta, "finish_reason": fin}]});
                format!("data: {o}\n\n")
            };
            let mut b = String::new();
            if werkzeug {
                b += &ch(
                    serde_json::json!({"role": "assistant", "content": null, "tool_calls": [{"index": 0, "id": "call_g5", "type": "function", "function": {"name": name, "arguments": ""}}]}),
                    serde_json::Value::Null,
                );
                b += &ch(
                    serde_json::json!({"tool_calls": [{"index": 0, "function": {"arguments": args}}]}),
                    serde_json::Value::Null,
                );
                b += &ch(serde_json::json!({}), "tool_calls".into());
            } else {
                b += &ch(
                    serde_json::json!({"role": "assistant", "content": ""}),
                    serde_json::Value::Null,
                );
                b += &ch(
                    serde_json::json!({"content": text}),
                    serde_json::Value::Null,
                );
                b += &ch(serde_json::json!({}), "stop".into());
            }
            let schluss = serde_json::json!({"id": "c1", "object": "chat.completion.chunk", "created": 0, "model": "g5-attrappe", "choices": [],
                "usage": {"prompt_tokens": 10, "completion_tokens": 2, "total_tokens": 12}});
            b.push_str("data: ");
            b.push_str(&schluss.to_string());
            b.push_str("\n\ndata: [DONE]\n\n");
            let kopf = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n";
            let _ = s.write_all(kopf.as_bytes());
            let _ = s.write_all(b.as_bytes());
            let _ = s.shutdown(Shutdown::Both);
            return;
        }
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryW(name: *const u16) -> Handle;
        fn GetProcAddress(modul: Handle, name: *const u8) -> *const c_void;
        fn GetCurrentThreadId() -> u32;
    }

    /// `SE_WINDOW_OBJECT`.
    const FENSTEROBJEKT: i32 = 7;

    /// Point 9.2, setup of the VM only (run as `SYSTEM` from a task of the setup): the window station and the desktop of the tasks
    /// under `SYSTEM` (where the harnesses of `vm_g5_werkzeuge` run, started by the interactive logon of the person from such a
    /// task) give the person `GENERIC_ALL` and the `AppContainer` SID of the project and the capability `werkbankEinschluss`
    /// `READ_CONTROL`, as the window grant of the tests of `dienst` does. A program that loads user32 ends with `0xC0000142`
    /// otherwise (measured 01.12.2026). user32 is loaded at run time, so the test program imports no user32 (its agent role runs
    /// in the container). Writes one line per object to `fenster`.
    fn fensterfreigabe() {
        let nutzer_text = std::env::var("WB_VM_NUTZER").expect("WB_VM_NUTZER");
        fenster_setzen(&nutzer_text, true);
    }

    /// The grant of [`fensterfreigabe`] on the window station and the desktop of the own process: the `AppContainer` SID of the
    /// project of `nutzer_text`, `werkbankEinschluss` and the capabilities of the runs of `vm_g5_werkzeuge` get `READ_CONTROL`,
    /// and with `mit_nutzer` the person `GENERIC_ALL`. Run by the person itself, it reaches the station of its own logon, which
    /// its children inherit (block 2c, 01.12.2026: a grant on the station of `SYSTEM` did not reach them).
    fn fenster_setzen(nutzer_text: &str, mit_nutzer: bool) {
        let nutzer = sid_von(nutzer_text);
        let name = projekt_name(nutzer_text, &ordner()).expect("name");
        let ac_name = breit(&name);
        let mut ac: *mut c_void = std::ptr::null_mut();
        // SAFETY: `ac_name` ends with NUL; `ac` is freed with `FreeSid` below.
        assert_eq!(
            unsafe { DeriveAppContainerSidFromAppContainerName(ac_name.as_ptr(), &raw mut ac) },
            0
        );
        let ac_sid = sid_von(&sid_text(ac).expect("SID"));
        // SAFETY: the SID of the call above, freed once.
        unsafe { FreeSid(ac) };
        let mut sids = vec![
            (ac_sid, 0x0002_0000_u32),
            (sid_von(&faehigkeit(kern::FAEHIGKEIT)), 0x0002_0000),
        ];
        if mit_nutzer {
            sids.push((nutzer, 0x1000_0000));
        }
        // the capabilities of the runs of `vm_g5_werkzeuge` (pass A `w-`, pass B `x-`)
        for fall in ["node", "pi", "opencode", "copilot"] {
            for vorsatz in ["w", "x"] {
                let sitzung =
                    crate::form::Sitzung::aus_text(&format!("{vorsatz}-{fall}")).expect("session");
                sids.push((
                    sid_von(&faehigkeit(&kern::lauf_faehigkeit(nutzer_text, &sitzung))),
                    0x0002_0000,
                ));
            }
        }
        let modul_name = breit("user32.dll");
        // SAFETY: a system library by name; it stays loaded until the end of this short process.
        let modul = unsafe { LoadLibraryW(modul_name.as_ptr()) };
        assert!(!modul.is_null(), "user32: {}", letzter());
        // SAFETY: names with NUL of functions of user32; each pointer has the signature named in the transmute below.
        let (station, desktop) = unsafe {
            (
                GetProcAddress(modul, c"GetProcessWindowStation".as_ptr().cast()),
                GetProcAddress(modul, c"GetThreadDesktop".as_ptr().cast()),
            )
        };
        assert!(!station.is_null() && !desktop.is_null(), "user32 functions");
        // SAFETY: `GetProcessWindowStation` takes nothing and returns a handle; `GetThreadDesktop` takes a thread id.
        let (station, desktop): (
            unsafe extern "system" fn() -> Handle,
            unsafe extern "system" fn(u32) -> Handle,
        ) = unsafe {
            (
                std::mem::transmute::<*const c_void, unsafe extern "system" fn() -> Handle>(
                    station,
                ),
                std::mem::transmute::<*const c_void, unsafe extern "system" fn(u32) -> Handle>(
                    desktop,
                ),
            )
        };
        // SAFETY: plain calls of user32; the handles belong to the process and are not closed.
        let objekte = unsafe {
            [
                ("station", station()),
                ("desktop", desktop(GetCurrentThreadId())),
            ]
        };
        for (art, h) in objekte {
            for (sid, rechte) in &sids {
                fenster_freigeben(h, *rechte, sid);
            }
            schreiben("fenster", &format!("fenster {art} gesetzt"));
        }
    }

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn ConvertSecurityDescriptorToStringSecurityDescriptorW(
            beschreibung: *mut c_void,
            revision: u32,
            info: u32,
            text: *mut *mut u16,
            laenge: *mut u32,
        ) -> i32;
    }

    /// The name and the access list (SDDL) of the window station and of the desktop of the own process, as one line (dry check of
    /// point 9.2: where the children start).
    fn station_info() -> String {
        type Info = unsafe extern "system" fn(Handle, i32, *mut c_void, u32, *mut u32) -> i32;
        let modul_name = breit("user32.dll");
        // SAFETY: a system library by name; it stays loaded until the end of the process.
        let modul = unsafe { LoadLibraryW(modul_name.as_ptr()) };
        if modul.is_null() {
            return format!("user32 fehler={}", letzter());
        }
        // SAFETY: names with NUL of functions of user32; each pointer has the signature named in the transmute below.
        let (st, de, info) = unsafe {
            (
                GetProcAddress(modul, c"GetProcessWindowStation".as_ptr().cast()),
                GetProcAddress(modul, c"GetThreadDesktop".as_ptr().cast()),
                GetProcAddress(modul, c"GetUserObjectInformationW".as_ptr().cast()),
            )
        };
        if st.is_null() || de.is_null() || info.is_null() {
            return "user32 ohne Funktion".to_owned();
        }
        // SAFETY: the signatures of `GetProcessWindowStation`, `GetThreadDesktop` and `GetUserObjectInformationW`.
        let (st, de, info) = unsafe {
            (
                std::mem::transmute::<*const c_void, unsafe extern "system" fn() -> Handle>(st),
                std::mem::transmute::<*const c_void, unsafe extern "system" fn(u32) -> Handle>(de),
                std::mem::transmute::<*const c_void, Info>(info),
            )
        };
        // SAFETY: plain calls of user32; the handles belong to the process and are not closed.
        let objekte = unsafe { [("station", st()), ("desktop", de(GetCurrentThreadId()))] };
        let mut aus = Vec::new();
        for (art, h) in objekte {
            let mut puffer = [0_u16; 256];
            let mut n = 0_u32;
            // SAFETY: `UOI_NAME` (2) into a buffer of 512 bytes that lives for the call.
            let ok = unsafe { info(h, 2, puffer.as_mut_ptr().cast(), 512, &raw mut n) };
            let name = if ok == 0 {
                format!("fehler={}", letzter())
            } else {
                String::from_utf16_lossy(
                    &puffer[..puffer.iter().position(|c| *c == 0).unwrap_or(0)],
                )
            };
            let (mut dacl, mut b) = (std::ptr::null_mut(), std::ptr::null_mut());
            // SAFETY: a window object of the own process; `b` is freed below.
            let rc = unsafe {
                GetSecurityInfo(
                    h,
                    FENSTEROBJEKT,
                    DACL_INFO,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    &raw mut dacl,
                    std::ptr::null_mut(),
                    &raw mut b,
                )
            };
            let mut text: *mut u16 = std::ptr::null_mut();
            // SAFETY: `b` is the descriptor of the call above (only used when it succeeded); `text` is freed below.
            let umgewandelt = rc == 0
                && unsafe {
                    ConvertSecurityDescriptorToStringSecurityDescriptorW(
                        b,
                        1,
                        DACL_INFO,
                        &raw mut text,
                        std::ptr::null_mut(),
                    )
                } != 0;
            let sddl = if umgewandelt {
                let mut n = 0;
                // SAFETY: the text ends with NUL.
                while unsafe { *text.add(n) } != 0 {
                    n += 1;
                }
                // SAFETY: `n` units before the NUL.
                let t = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(text, n) });
                // SAFETY: from `LocalAlloc`, freed once.
                unsafe { LocalFree(text.cast()) };
                t
            } else {
                format!("fehler={rc}")
            };
            // SAFETY: from `LocalAlloc` of `GetSecurityInfo` (null allowed), freed once.
            unsafe { LocalFree(b) };
            aus.push(format!("{art}={name} liste={sddl}"));
        }
        aus.join(" ")
    }

    /// One entry `rechte` for `sid` on the window object `h` (`SetEntriesInAclW`, `SE_WINDOW_OBJECT`).
    fn fenster_freigeben(h: Handle, rechte: u32, sid: &[u8]) {
        let (mut dacl, mut b) = (std::ptr::null_mut(), std::ptr::null_mut());
        // SAFETY: a window object of the own process; `dacl` points into `b`, freed below.
        let rc = unsafe {
            GetSecurityInfo(
                h,
                FENSTEROBJEKT,
                DACL_INFO,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &raw mut dacl,
                std::ptr::null_mut(),
                &raw mut b,
            )
        };
        assert_eq!(rc, 0, "GetSecurityInfo");
        let f = Freigabe {
            rechte,
            art: GRANT_ACCESS,
            erbe: 0,
            mehrfach: std::ptr::null_mut(),
            mehrfach_art: 0,
            form: 0,
            typ: 0,
            name: sid.as_ptr().cast_mut().cast(),
        };
        let mut neu: *mut c_void = std::ptr::null_mut();
        // SAFETY: one entry whose SID lives in `sid`; `dacl` lives with `b`; `neu` is freed below.
        let rc = unsafe { SetEntriesInAclW(1, &raw const f, dacl, &raw mut neu) };
        assert_eq!(rc, 0, "SetEntriesInAclW");
        // SAFETY: the window object; the new list lives for the call.
        let rc = unsafe {
            SetSecurityInfo(
                h,
                FENSTEROBJEKT,
                DACL_INFO,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                neu,
                std::ptr::null_mut(),
            )
        };
        // SAFETY: both from `LocalAlloc` of the calls above, freed once.
        unsafe {
            LocalFree(neu);
            LocalFree(b);
        }
        assert_eq!(rc, 0, "SetSecurityInfo");
    }

    /// This program in a role; without [`ROLLE`] nothing happens.
    #[test]
    #[ignore = "VM test: the helper process of the other VM tests"]
    fn vm_helfer() {
        let Ok(rolle) = std::env::var(ROLLE) else {
            return;
        };
        match rolle.as_str() {
            "lauf" => lauf(),
            "modellweg" => modellweg(),
            "agent_e2e" => agent_e2e(),
            "kind" => kind(),
            "enkel" => enkel(),
            "fremd" => fremd(),
            "aufrufer_w2" => aufrufer_w2(),
            "aufrufer_w1" => aufrufer_w1(),
            "aufrufer_last" => aufrufer_last(),
            "modell" => modell(),
            "fenster" => fensterfreigabe(),
            "station" => schreiben("station", &format!("station {}", station_info())),
            // dry check of the setup: the environment of the harnesses and whether each folder exists
            "heim" => {
                for (k, v) in heim() {
                    schreiben(
                        "heim",
                        &format!("heim {k}={v} da={}", Path::new(&v).exists()),
                    );
                }
            }
            "agent_viele" => {
                // the agent of a normal run: five connections to its model way, one after the other
                let sitzung = std::env::var(SITZUNG).unwrap_or_default();
                let port: u16 = std::env::var(PORT)
                    .ok()
                    .and_then(|p| p.parse().ok())
                    .unwrap_or(0);
                for _ in 0..5 {
                    verbinden(&format!("e2e-{sitzung}"), "agent", "v4", port, "hallo");
                }
            }
            // the agent of `agent_8a`: it stays suspended until its job ends; resumed, it ends at once
            _ => {}
        }
    }

    /// A run of the role `lauf` with the session `sitzung` and the variables `mehr`, in the background.
    fn lauf_starten(sitzung: &str, mehr: &[(&str, &str)]) -> Child {
        let mut alle = vec![(SITZUNG, sitzung)];
        alle.extend_from_slice(mehr);
        selbst("lauf", &alle)
            .stdin(Stdio::null())
            .spawn()
            .expect("run")
    }

    fn zeilen_mit<'a>(zeilen: &'a [String], anfang: &str) -> Vec<&'a String> {
        zeilen.iter().filter(|z| z.starts_with(anfang)).collect()
    }

    /// Point 2 and way (C): `peer` end to end against the real service and the delivered starter (with the narrowed token, a duty
    /// since 01.12.2026). Run `s-1`: the agent connects with V4 and V6, its child and grandchild with V4; each connection is
    /// served by the model way after `peer` named `s-1` within 500 ms. Run `s-2` of the same project connects to the model way
    /// of `s-1`: `peer` names `s-2`, and the model way does not serve it (W10, a job of a foreign run). Conditions: (a) the agent
    /// holds no handle on a job and no handle assigns it to a job; (b) `CREATE_BREAKAWAY_FROM_JOB` fails with 5; (c) a pid after
    /// the end of its process, a process of the person outside the enclosure and outside any run, and the process of the model
    /// way are `dienst.peer_unbekannt`.
    #[test]
    #[ignore = "VM test"]
    fn vm_g5_peer_ende_zu_ende() {
        for d in [
            "lauf-s-1",
            "lauf-s-2",
            "mw-s-1",
            "mw-s-2",
            "mw-port-s-1",
            "mw-port-s-2",
            "e2e-s-1",
            "e2e-s-2",
        ] {
            weg(d);
        }
        let mut im_job = 0_i32;
        // SAFETY: the pseudo handle of the own process; a null job asks for any job.
        unsafe { IsProcessInJob(GetCurrentProcess(), std::ptr::null_mut(), &raw mut im_job) };
        let (selbst_peer, _) = anfrage(&format!(r#"{{"op":"peer","pid":{}}}"#, std::process::id()));
        // the answer is still there when the client reads it 1 s after the service wrote it
        let spaet = anfrage_nach_pause(
            r#"{"op":"lauf_zustand","sitzung":"x-unbekannt"}"#,
            Duration::from_millis(1000),
        );
        let mut l1 = lauf_starten("s-1", &[(AGENT, "agent_e2e")]);
        let port = port_von("s-1");
        let bis = Instant::now() + Duration::from_secs(60);
        while !lesen("e2e-s-1").iter().any(|z| z.contains("antwort=peer")) && Instant::now() < bis {
            std::thread::sleep(Duration::from_millis(100));
        }
        let mut l2 = lauf_starten("s-2", &[(AGENT, "fremd"), (FREMD, "s-1")]);
        let c2 = warten(&mut l2, Duration::from_secs(120));
        let c1 = warten(&mut l1, Duration::from_secs(120));
        let mw = lesen("mw-s-1");
        let e2e: Vec<String> = [lesen("e2e-s-1"), lesen("e2e-s-2")].concat();
        let laeufe: Vec<String> = [lesen("lauf-s-1"), lesen("lauf-s-2")].concat();
        let stderr = std::fs::read_to_string(aus().join("stderr-s-1.txt")).unwrap_or_default();
        eprintln!(
            "vm_g5_peer: GEMESSEN im_job={im_job} selbst_peer={selbst_peer} spaet={spaet} port={port} c1={c1:?} c2={c2:?} :: lauf: {} :: mw: {} :: \
             e2e: {} :: stderr: {}",
            laeufe.join(" | "),
            mw.join(" | "),
            e2e.join(" | "),
            stderr.replace('\n', " / ")
        );
        assert!(
            selbst_peer.contains("dienst.peer_unbekannt"),
            "the person outside the enclosure"
        );
        assert_eq!(
            spaet, r#"{"ok":false,"code":"dienst.sitzung_unbekannt"}"#,
            "an answer read 1 s late"
        );
        let angenommen = zeilen_mit(&mw, "verbindung")
            .into_iter()
            .filter(|z| z.contains("angenommen=true"))
            .count();
        // agent V4, agent V6, child, grandchild and the line with the ended pid
        assert_eq!(angenommen, 5, "five connections of run s-1 served: {mw:?}");
        for z in zeilen_mit(&mw, "verbindung") {
            let ms: u128 = z
                .split_once("peer_ms=")
                .and_then(|t| t.1.split(' ').next())
                .and_then(|m| m.parse().ok())
                .unwrap_or(u128::MAX);
            assert!(ms < 500, "peer within 500 ms: {z}");
            assert!(
                z.contains("vertauscht={\"ok\":false,\"code\":\"dienst.peer_unbekannt\"}"),
                "swapped: {z}"
            );
        }
        assert!(
            mw.iter()
                .any(|z| z.contains("\"sitzung\":\"s-2\"") && z.contains("angenommen=false")),
            "run s-2 named and not served: {mw:?}"
        );
        for wer in ["agent verbinden pid", "kind verbinden", "enkel verbinden"] {
            assert!(
                e2e.iter()
                    .any(|z| z.starts_with(wer) && z.ends_with("antwort=antwort")),
                "{wer}: {e2e:?}"
            );
        }
        assert!(
            e2e.iter()
                .any(|z| z.contains("agent griffe") && z.contains(" job=0 ")),
            "(a) no job handle"
        );
        assert!(
            e2e.iter()
                .any(|z| z.contains("agent zuweisen") && z.ends_with(" gelungen=0")),
            "(a) no assignment"
        );
        assert!(
            e2e.iter().any(|z| z == "agent ausbruch fehler=5"),
            "(b) no breakaway"
        );
        assert!(
            e2e.iter()
                .any(|z| z
                    .contains("antwort=peer {\"ok\":false,\"code\":\"dienst.peer_unbekannt\"}")),
            "(c) a pid after its end"
        );
        assert_eq!(c1, Some(0), "run s-1: \"Lauf starten\" ends");
        assert!(
            laeufe
                .iter()
                .any(|z| z.starts_with("lauf aufrufer_exit=Some(3)")),
            "the starter ends with the code of the agent"
        );
    }

    /// Finding W5 with several sessions, the counter check of the normal load for the limit of 8 per session of clients (decision of
    /// the orchestrator, 01.12.2026): one person, one session, four runs at the same time; each agent connects five times to the
    /// model way of its run, and each model way asks `peer` (both sides) per connection. Every connection is served.
    #[test]
    #[ignore = "VM test"]
    fn vm_g5_vier_laeufe() {
        let namen = ["v-1", "v-2", "v-3", "v-4"];
        for n in namen {
            for d in [
                format!("lauf-{n}"),
                format!("mw-{n}"),
                format!("mw-port-{n}"),
                format!("e2e-{n}"),
            ] {
                weg(&d);
            }
        }
        let t0 = Instant::now();
        let mut laeufe: Vec<Child> = namen
            .iter()
            .map(|n| lauf_starten(n, &[(AGENT, "agent_viele")]))
            .collect();
        let codes: Vec<Option<i32>> = laeufe
            .iter_mut()
            .map(|l| warten(l, Duration::from_secs(120)))
            .collect();
        let dauer = t0.elapsed().as_millis();
        let mut max_ms = 0_u128;
        let mut angenommen = Vec::new();
        for n in namen {
            let mw = lesen(&format!("mw-{n}"));
            angenommen.push(mw.iter().filter(|z| z.contains("angenommen=true")).count());
            for z in &mw {
                let ms: u128 = z
                    .split_once("peer_ms=")
                    .and_then(|t| t.1.split(' ').next())
                    .and_then(|m| m.parse().ok())
                    .unwrap_or(u128::MAX);
                max_ms = max_ms.max(ms);
            }
        }
        let starter: Vec<String> = namen
            .iter()
            .map(|n| {
                lesen(&format!("lauf-{n}"))
                    .iter()
                    .find_map(|z| {
                        z.strip_prefix("lauf aufrufer_exit=")
                            .map(|r| r.split(' ').next().unwrap_or("").to_owned())
                    })
                    .unwrap_or_default()
            })
            .collect();
        eprintln!(
            "vm_g5_vier: GEMESSEN dauer_ms={dauer} codes={codes:?} starter={starter:?} angenommen={angenommen:?} peer_max_ms={max_ms}"
        );
        assert_eq!(angenommen, [5, 5, 5, 5], "every connection served");
        assert!(starter.iter().all(|c| c == "Some(0)"), "{starter:?}");
        assert!(max_ms < 500, "peer within 500 ms");
    }

    /// Finding W-2 of the review: 100 times `lauf_start` and `lauf_ende` from one living caller; the threads and handles of the
    /// service stay bounded (at most 5 threads and 100 handles more than before; without the end event each round left a thread
    /// and a handle).
    #[test]
    #[ignore = "VM test"]
    fn vm_g5_w2_hundert_laeufe() {
        for d in ["lauf-w2", "mw-w2", "mw-port-w2", "w2"] {
            weg(d);
        }
        let mut lauf_w2 = lauf_starten("w2", &[(AUFRUFER, "aufrufer_w2")]);
        let code = warten(&mut lauf_w2, Duration::from_secs(300));
        let zeilen = lesen("w2");
        eprintln!(
            "vm_g5_w2: GEMESSEN code={code:?} :: {} :: {}",
            lesen("lauf-w2").join(" | "),
            zeilen.join(" | ")
        );
        let zahlen = |anfang: &str| -> (u32, u32) {
            let zeile = zeilen.iter().find(|l| l.starts_with(anfang)).expect("line");
            let innen = zeile
                .split_once("Some((")
                .and_then(|t| t.1.split_once("))"))
                .expect("numbers")
                .0;
            let (a, b) = innen.split_once(", ").expect("pair");
            (a.parse().expect("threads"), b.parse().expect("handles"))
        };
        let vorher = zahlen("w2 vorher");
        let nachher = zahlen("w2 nach100");
        assert!(zeilen.iter().any(|l| l.ends_with(" ok=100")), "100 rounds");
        assert!(
            nachher.0 <= vorher.0 + 5,
            "threads {vorher:?} -> {nachher:?}"
        );
        assert!(
            nachher.1 <= vorher.1 + 100,
            "handles {vorher:?} -> {nachher:?}"
        );
    }

    /// Finding W-1 of the review, with the seam `WB_PRUEF_NAHT_MS` of the service (2000 ms between the job and the entry): the
    /// caller ends while the service waits there. Expected: the run does not stay `offen`; its agent ends with the job, and
    /// `lauf_zustand` of the person names no run.
    #[test]
    #[ignore = "VM test, service with WB_PRUEF_NAHT_MS=2000"]
    fn vm_g5_w1_aufrufer_endet_vor_eintrag() {
        for d in ["lauf-w1", "mw-w1", "mw-port-w1", "w1", "w1-pid"] {
            weg(d);
        }
        let mut l = lauf_starten(
            "w1",
            &[(AUFRUFER, "aufrufer_w1"), ("WB_VM_W1_ABBRUCH", "1")],
        );
        let c = warten(&mut l, Duration::from_secs(60));
        let (zustand, _) = anfrage(r#"{"op":"lauf_zustand","sitzung":"w1"}"#);
        let pid: u32 = lesen("w1-pid")
            .first()
            .and_then(|p| p.parse().ok())
            .unwrap_or(0);
        // SAFETY: plain values; the handle goes into an `OwnedHandle` at once.
        let agent = besitzen(unsafe { OpenProcess(0x0010_1000, 0, pid) });
        let lebt = agent.as_ref().is_some_and(|h| {
            // SAFETY: a process handle with `SYNCHRONIZE`; wait at most 5 s.
            let w = unsafe { WaitForSingleObject(h.as_raw_handle(), 5000) };
            w != WAIT_OBJECT_0
        });
        eprintln!(
            "vm_g5_w1: GEMESSEN c={c:?} zustand={zustand} agent_pid={pid} agent_lebt={lebt} :: {} :: {}",
            lesen("lauf-w1").join(" | "),
            lesen("w1").join(" | ")
        );
        // the caller ended before it got an answer: `lauf_start` was waiting in the seam
        assert!(
            lesen("lauf-w1")
                .iter()
                .any(|z| z.starts_with("lauf aufrufer_beendet")),
            "caller ended"
        );
        assert!(
            !lesen("w1").iter().any(|z| z.contains("lauf_start")),
            "the caller got no answer before its end"
        );
        assert!(pid != 0, "the agent was made");
        assert_eq!(
            zustand, r#"{"ok":false,"code":"dienst.sitzung_unbekannt"}"#,
            "no run stays"
        );
        assert!(!lebt, "the agent ended with the job");
    }

    /// Point 6 (finding E5 under a standard account): the delivered `wb-dienst.exe` reads its key `LocalDumps` at the start
    /// without an administrator. With the key (`DumpCount` 0 as `REG_DWORD`, set by the setup script) the check passes and the
    /// program ends with 2 (the start file is missing); without it the program ends with 5 and `kernabbild.localdumps_fehlt`. The
    /// test reads the key itself (read only) to know which case it is in, and prints the user it runs as.
    #[test]
    #[ignore = "VM test, as a standard account"]
    fn vm_g5_localdumps_als_person() {
        let dienst = std::env::var(DIENST).unwrap_or_else(|_| DIENST_VORGABE.to_owned());
        let schluessel =
            r"HKLM\SOFTWARE\Microsoft\Windows\Windows Error Reporting\LocalDumps\wb-dienst.exe";
        let gesetzt = Command::new(r"C:\Windows\System32\reg.exe")
            .args(["query", schluessel, "/v", "DumpCount"])
            .output()
            .is_ok_and(|o| {
                o.status.success() && String::from_utf8_lossy(&o.stdout).contains("0x0")
            });
        let aus = Command::new(&dienst)
            .arg(r"C:\g3\aus\x.json")
            .output()
            .expect("wb-dienst.exe starts");
        let fehler = String::from_utf8_lossy(&aus.stderr).replace('\n', " / ");
        eprintln!(
            "vm_g5_localdumps: GEMESSEN nutzer={} schluessel_gesetzt={gesetzt} exit={:?} stderr={fehler}",
            eigene_sid().unwrap_or_default(),
            aus.status.code()
        );
        if gesetzt {
            assert_eq!(aus.status.code(), Some(2), "the check passes: {fehler}");
        } else {
            assert_eq!(aus.status.code(), Some(5), "{fehler}");
            assert!(fehler.contains("kernabbild.localdumps_fehlt"), "{fehler}");
        }
    }

    /// The environment of the harnesses as the workbench gives it (preliminary probe V1, form B3): home, data and temporary folders
    /// in the folder of the app container of the project (`%LOCALAPPDATA%\Packages\<name>\AC`), made here if missing.
    fn heim() -> Vec<(&'static str, String)> {
        let name = projekt_name(&eigene_sid().expect("own SID"), &ordner()).expect("name");
        profil(&name);
        let heim = format!(
            r"{}\Packages\{name}\AC",
            std::env::var("LOCALAPPDATA").expect("LOCALAPPDATA")
        );
        for o in [
            "Roaming",
            "Local",
            "Temp",
            r".local\share",
            r".local\state",
            ".config",
            ".cache",
        ] {
            let _ = std::fs::create_dir_all(format!(r"{heim}\{o}"));
        }
        vec![
            ("USERPROFILE", heim.clone()),
            ("HOMEDRIVE", "C:".into()),
            ("HOMEPATH", heim[2..].to_owned()),
            ("APPDATA", format!(r"{heim}\Roaming")),
            ("LOCALAPPDATA", format!(r"{heim}\Local")),
            ("TEMP", format!(r"{heim}\Temp")),
            ("TMP", format!(r"{heim}\Temp")),
            ("XDG_DATA_HOME", format!(r"{heim}\.local\share")),
            ("XDG_CONFIG_HOME", format!(r"{heim}\.config")),
            ("XDG_CACHE_HOME", format!(r"{heim}\.cache")),
            ("XDG_STATE_HOME", format!(r"{heim}\.local\state")),
        ]
    }

    /// The programs of point 9.2 (setup script: `C:\g3\prog`), the project folder of the tests and the folder of the agent of pi.
    const PROG: &str = r"C:\g3\prog";
    const PROJ: &str = r"C:\g3\proj\g5";

    /// Point 9.2 of the order (way "Capability je Lauf", F1 (c) point 2): with the capability of the run and the narrowed token,
    /// through the delivered starter and the real service, node runs a script that writes a mark, pi (under Bun 1.4.4) and
    /// opencode call their shell tool on the model outside the container and the tool writes the mark into the working folder,
    /// and copilot starts (`--version`, without an account). Each case is a run of its own; its exit code, the mark and the
    /// requests the model saw are printed. The model listens outside the container as the person; the project has the loopback
    /// exemption of the setup script.
    #[test]
    #[ignore = "VM test, programs under C:\\g3\\prog"]
    fn vm_g5_werkzeuge() {
        for d in ["modell", "modell-port"] {
            weg(d);
        }
        let mut modell_kind = selbst("modell", &[])
            .stdin(Stdio::piped())
            .spawn()
            .expect("model");
        let bis = Instant::now() + Duration::from_secs(10);
        let mport = loop {
            if let Some(p) = lesen("modell-port").first().cloned() {
                break p;
            }
            assert!(Instant::now() < bis, "model without port");
            std::thread::sleep(Duration::from_millis(50));
        };
        let opencode = format!(r"{PROG}\opencode\opencode.exe");
        let cli =
            format!(r"{PROG}\pi\node_modules\@earendil-works\pi-coding-agent\dist\bundle\cli.js");
        let agent_ordner = format!(r"{PROJ}\pi-agent");
        let _ = std::fs::create_dir_all(&agent_ordner);
        let modelle = serde_json::json!({"providers": {"g5": {"baseUrl": format!("http://127.0.0.1:{mport}/v1"),
            "api": "openai-completions", "apiKey": "g5-wegwerf", "models": [{"id": "g5-attrappe"}]}}});
        std::fs::write(format!(r"{agent_ordner}\models.json"), modelle.to_string())
            .expect("models.json");
        let oc = serde_json::json!({"$schema": "https://opencode.ai/config.json", "model": "g5/g5-attrappe", "autoupdate": false,
            "share": "disabled", "provider": {"g5": {"npm": "@ai-sdk/openai-compatible", "name": "g5",
            "options": {"baseURL": format!("http://127.0.0.1:{mport}/v1"), "apiKey": "g5-wegwerf"},
            "models": {"g5-attrappe": {"name": "g5-attrappe", "tool_call": true}}}}});
        // name, program and arguments, environment, whether a mark is expected
        #[allow(clippy::type_complexity)]
        let faelle: Vec<(&str, Vec<String>, Vec<(&str, String)>, bool)> = vec![
            (
                "node",
                vec![
                    format!(r"{PROG}\node\node.exe"),
                    "-e".into(),
                    "require('fs').writeFileSync('g5-marke.txt','G5MARKE')".into(),
                ],
                vec![],
                true,
            ),
            (
                "pi",
                vec![
                    opencode.clone(),
                    cli,
                    "--provider".into(),
                    "g5".into(),
                    "--model".into(),
                    "g5-attrappe".into(),
                    "--tools".into(),
                    "read,powershell".into(),
                    "-p".into(),
                    "bitte-werkzeug".into(),
                ],
                vec![
                    ("PI_CODING_AGENT_DIR", agent_ordner.clone()),
                    ("PI_OFFLINE", "1".into()),
                    ("BUN_BE_BUN", "1".into()),
                ],
                true,
            ),
            (
                "opencode",
                vec![
                    opencode,
                    "run".into(),
                    "-m".into(),
                    "g5/g5-attrappe".into(),
                    "bitte-werkzeug".into(),
                ],
                vec![
                    ("OPENCODE_CONFIG_CONTENT", oc.to_string()),
                    ("OPENCODE_DISABLE_AUTOUPDATE", "1".into()),
                    ("OPENCODE_DISABLE_MODELS_FETCH", "1".into()),
                ],
                true,
            ),
            (
                "copilot",
                vec![format!(r"{PROG}\copilot\copilot.exe"), "--version".into()],
                vec![],
                false,
            ),
        ];
        let heim_umgebung = heim();
        // the window grant on the station and the desktop of this process of the person, before any harness starts (they
        // inherit them)
        let vorher = station_info();
        fenster_setzen(&eigene_sid().expect("own SID"), false);
        eprintln!(
            "vm_g5_werkzeuge: GEMESSEN station vorher {vorher} :: nachher {}",
            station_info()
        );
        let mut ergebnis = Vec::new();
        // pass A with the capability of the run (the delivered starter); pass B the counter check with the old default list (the
        // starter of the test build with the switch `alte_vorgabe`)
        let durchgaenge = [
            ("A", DIENST_VORGABE, ""),
            ("B", r"C:\g3\bin\wb-dienst-pruefbau.exe", "alte_vorgabe"),
        ];
        // `WB_VM_DURCHGANG`: only this pass (the pre-run of the night block takes pass A)
        let nur = std::env::var("WB_VM_DURCHGANG").unwrap_or_default();
        for (durchgang, dienst_exe, schalter) in durchgaenge {
            if !nur.is_empty() && nur != durchgang {
                continue;
            }
            for (name, argv, umgebung, marke) in faelle.clone() {
                let sitzung = if durchgang == "A" {
                    format!("w-{name}")
                } else {
                    format!("x-{name}")
                };
                for d in [
                    format!("lauf-{sitzung}"),
                    format!("stdout-{sitzung}"),
                    format!("stderr-{sitzung}"),
                    format!("mw-{sitzung}"),
                    format!("mw-port-{sitzung}"),
                ] {
                    weg(&d);
                }
                let markdatei = PathBuf::from(PROJ).join("g5-marke.txt");
                let _ = std::fs::remove_file(&markdatei);
                let vor = lesen("modell").len();
                let argv_json = serde_json::to_string(&argv).expect("json");
                let mut alle: Vec<(&str, &str)> = vec![
                    (AGENT_ARGV, &argv_json),
                    (ARBEIT, PROJ),
                    (DIENST, dienst_exe),
                    ("WB_PRUEF_STARTER", schalter),
                ];
                for (k, v) in heim_umgebung.iter().chain(&umgebung) {
                    alle.push((*k, v.as_str()));
                }
                let mut lauf_kind = lauf_starten(&sitzung, &alle);
                let lauf_code = warten(&mut lauf_kind, Duration::from_secs(150));
                let laufzeilen = lesen(&format!("lauf-{sitzung}"));
                let code = laufzeilen
                    .iter()
                    .find_map(|z| z.strip_prefix("lauf aufrufer_exit="))
                    .map(|r| r.split(' ').next().unwrap_or("").to_owned())
                    .unwrap_or_default();
                // `>` of Windows PowerShell 5.1 writes UTF-16LE with BOM (`FF FE`); `read_to_string` then fails and the mark
                // read as empty in block 2d (01.12.2026, pi and opencode)
                let gemarkt = marke_lesen(&markdatei);
                let modell_zeilen = lesen("modell")[vor..].to_vec();
                let ausgabe = std::fs::read_to_string(aus().join(format!("stdout-{sitzung}.txt")))
                    .unwrap_or_default();
                let fehler = std::fs::read_to_string(aus().join(format!("stderr-{sitzung}.txt")))
                    .unwrap_or_default();
                eprintln!(
                    "vm_g5_werkzeuge: GEMESSEN durchgang={durchgang} fall={name} lauf={lauf_code:?} starter_exit={code} marke={:?} modell={} :: {} :: stdout={} :: stderr={}",
                    gemarkt.trim(),
                    modell_zeilen.len(),
                    modell_zeilen.join(" | "),
                    ausgabe
                        .chars()
                        .take(600)
                        .collect::<String>()
                        .replace('\n', " / "),
                    fehler
                        .chars()
                        .take(600)
                        .collect::<String>()
                        .replace('\n', " / ")
                );
                ergebnis.push((durchgang, name, code, marke, gemarkt.contains("G5MARKE")));
            }
        }
        drop(modell_kind.stdin.take());
        let _ = warten(&mut modell_kind, Duration::from_secs(10));
        for (durchgang, name, code, marke, gemarkt) in ergebnis {
            assert_eq!(
                code, "Some(0)",
                "{durchgang} {name}: the starter ends with the code of the harness"
            );
            if marke {
                assert!(gemarkt, "{durchgang} {name}: the tool wrote the mark");
            }
        }
    }

    /// Point 4: `peer` under load while `lauf_start` waits like a slow helper (the seam `WB_PRUEF_NAHT_MS=2000`): 90 `peer` from
    /// 3 threads, each answered with the session of 64 characters within 500 ms, and 30 more read only 100, 500 and 1500 ms after
    /// they were written (the person holds at most 8 connections, W5).
    #[test]
    #[ignore = "VM test, service with WB_PRUEF_NAHT_MS=2000"]
    fn vm_g5_peer_unter_last() {
        for d in ["lauf-last", "mw-last", "mw-port-last", "last"] {
            weg(d);
        }
        let mut l = lauf_starten("last", &[(AUFRUFER, "aufrufer_last"), (ZWEITER, "1")]);
        let c = warten(&mut l, Duration::from_secs(120));
        let z = lesen("last");
        eprintln!(
            "vm_g5_last: GEMESSEN c={c:?} :: {} :: {}",
            lesen("lauf-last").join(" | "),
            z.join(" | ")
        );
        let zeile = z.iter().find(|l| l.starts_with("last peer")).expect("line");
        assert!(
            zeile.contains("zahl=90 ok=90 "),
            "every peer answered: {zeile}"
        );
        // the answer read 100, 500 and 1500 ms after it was written, when the service has closed its instance: in full and
        // the same bytes as the answer read at once (the longest answer, under load)
        let spaet = z
            .iter()
            .find(|l| l.starts_with("last spaet"))
            .expect("line");
        assert!(
            spaet.contains("zahl=30 gleich=30 "),
            "every late answer in full: {spaet}"
        );
        let max: u128 = zeile
            .split_once("max_ms=")
            .and_then(|t| t.1.split(' ').next())
            .and_then(|m| m.parse().ok())
            .unwrap_or(u128::MAX);
        assert!(max < 500, "peer within 500 ms: {zeile}");
        let langsam: u128 = zeile
            .split_once("l-2 lauf_start ms=")
            .and_then(|t| t.1.split(' ').next())
            .and_then(|m| m.parse().ok())
            .unwrap_or(0);
        assert!(langsam >= 2000, "lauf_start waited in the seam: {zeile}");
        assert!(
            zeile.ends_with(r#"antwort={"ok":true}"#),
            "the slow run started: {zeile}"
        );
    }
}

/// The VM tests of the load check of the C runtime (contract section "Ladeprüfung der C-Laufzeit"). They install the service
/// `wb-plattform` themselves (`sc.exe`, as an administrator in a throwaway VM, never elsewhere) from the program of
/// `WB_TEST_PROGRAMME` and remove it at the end. `WB_VM_LADE_CRT` names a folder with `vcruntime140.dll` of the merge module.
/// Each test checks its condition on System32 first and is red, not skipped, when it does not hold.
#[cfg(test)]
// the VM tests print their measured lines (`GEMESSEN`) on stderr
#[allow(clippy::print_stderr)]
mod vm_lade {
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::time::{Duration, Instant};

    const DIENST: &str = "wb-plattform";
    const PROGRAMME: &str = "WB_TEST_PROGRAMME";
    const CRT: &str = "WB_VM_LADE_CRT";
    /// The folders of the cases.
    const ORT: &str = r"C:\lade-test";
    /// `SERVICE_STOPPED`, `SERVICE_RUNNING`.
    const GESTOPPT: u32 = 1;
    const LAEUFT: u32 = 4;

    /// `<WB_TEST_PROGRAMME>\wb-plattform.exe`, as in `tests/programm.rs`: absolute, present, no fallback.
    fn programm() -> PathBuf {
        let ordner = std::env::var_os(PROGRAMME).expect("WB_TEST_PROGRAMME is missing");
        let ordner = Path::new(&ordner);
        assert!(ordner.is_absolute(), "WB_TEST_PROGRAMME is not absolute");
        let datei = ordner.join(format!("wb-plattform{}", std::env::consts::EXE_SUFFIX));
        assert!(datei.is_file(), "{} is missing", datei.display());
        datei
    }

    fn vcruntime_modul() -> PathBuf {
        let ordner = std::env::var_os(CRT).expect("WB_VM_LADE_CRT is missing");
        let datei = Path::new(&ordner).join("vcruntime140.dll");
        assert!(datei.is_file(), "{} is missing", datei.display());
        datei
    }

    fn system32_hat_laufzeit() -> bool {
        let system = std::env::var("SystemRoot").expect("SystemRoot");
        Path::new(&system)
            .join("System32")
            .join("vcruntime140.dll")
            .exists()
    }

    fn sc(argumente: &[&str]) -> (i32, String) {
        let aus = Command::new("sc.exe")
            .args(argumente)
            .output()
            .expect("sc.exe");
        (
            aus.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&aus.stdout).into_owned(),
        )
    }

    /// The number after `name :` in the output of `sc.exe query`.
    fn feld(text: &str, name: &str) -> Option<u32> {
        text.lines().find_map(|z| {
            let (k, v) = z.split_once(':')?;
            if k.trim() != name {
                return None;
            }
            v.split_whitespace().next()?.parse().ok()
        })
    }

    /// State, Win32 exit code and service-specific exit code; `None` when the service does not exist.
    fn stand() -> Option<(u32, u32, u32)> {
        let (rc, text) = sc(&["query", DIENST]);
        if rc != 0 {
            return None;
        }
        Some((
            feld(&text, "STATE")?,
            feld(&text, "WIN32_EXIT_CODE")?,
            feld(&text, "SERVICE_EXIT_CODE")?,
        ))
    }

    /// Waits up to 20 s for a resting state (stopped or running).
    fn ruhe() -> (u32, u32, u32) {
        let bis = Instant::now() + Duration::from_secs(20);
        loop {
            let s = stand().expect("the service exists");
            if s.0 == GESTOPPT || s.0 == LAEUFT || Instant::now() >= bis {
                return s;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// Stops and removes the service if it exists, and waits until it is gone (at most 20 s).
    fn entfernen() {
        if stand().is_none() {
            return;
        }
        let _ = sc(&["stop", DIENST]);
        let bis = Instant::now() + Duration::from_secs(20);
        while stand().is_some_and(|s| s.0 != GESTOPPT) && Instant::now() < bis {
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = sc(&["delete", DIENST]);
        while stand().is_some() && Instant::now() < bis {
            std::thread::sleep(Duration::from_millis(100));
        }
        assert!(stand().is_none(), "the service is still there");
    }

    /// A new folder `ORT\name` with the program and, if given, `vcruntime140.dll` beside it.
    fn ordner(name: &str, mit_laufzeit: bool) -> PathBuf {
        let o = Path::new(ORT).join(name);
        let _ = std::fs::remove_dir_all(&o);
        std::fs::create_dir_all(&o).expect("folder");
        let exe = o.join("wb-plattform.exe");
        std::fs::copy(programm(), &exe).expect("copy of the program");
        if mit_laufzeit {
            std::fs::copy(vcruntime_modul(), o.join("vcruntime140.dll"))
                .expect("copy of the runtime");
        }
        exe
    }

    /// Installs the service on `exe` as the starting form of the contract (account, SID type, privileges, `RX` on the folders).
    fn einrichten(exe: &Path) {
        entfernen();
        let exe = exe.to_str().expect("path");
        let (rc, text) = sc(&[
            "create",
            DIENST,
            "binPath=",
            exe,
            "obj=",
            r"NT SERVICE\wb-plattform",
            "type=",
            "own",
            "start=",
            "demand",
        ]);
        assert_eq!(rc, 0, "sc create: {text}");
        assert_eq!(sc(&["sidtype", DIENST, "unrestricted"]).0, 0);
        assert_eq!(
            sc(&[
                "privs",
                DIENST,
                "SeImpersonatePrivilege/SeChangeNotifyPrivilege"
            ])
            .0,
            0
        );
        let rc = Command::new("icacls.exe")
            .args([
                ORT,
                "/grant",
                r"NT SERVICE\wb-plattform:(OI)(CI)RX",
                "/t",
                "/c",
                "/q",
            ])
            .status()
            .expect("icacls");
        assert!(rc.success(), "icacls");
    }

    /// Points the service at `exe`, starts it and waits for rest; then stops it if it runs.
    fn fall(name: &str, exe: &Path) -> (u32, u32, u32) {
        let (rc, text) = sc(&["config", DIENST, "binPath=", exe.to_str().expect("path")]);
        assert_eq!(rc, 0, "sc config: {text}");
        let (start_rc, _) = sc(&["start", DIENST]);
        let s = ruhe();
        let pipe = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(crate::steuerpipe::NAME)
            .map_or_else(|e| e.raw_os_error().unwrap_or(-1), |_| 0);
        eprintln!(
            "GEMESSEN lade fall={name} sc_start={start_rc} zustand={} win32_exit={} dienst_exit={} pipe_oeffnen={pipe}",
            s.0, s.1, s.2
        );
        if s.0 == LAEUFT {
            // 2 (`ERROR_FILE_NOT_FOUND`): the pipe does not exist; any other answer means it does
            assert_ne!(pipe, 2, "{name}: the service runs without the control pipe");
            let _ = sc(&["stop", DIENST]);
            let bis = Instant::now() + Duration::from_secs(20);
            loop {
                let t = stand().expect("the service exists");
                if t.0 == GESTOPPT {
                    eprintln!(
                        "GEMESSEN lade fall={name} nach_stop zustand={} win32_exit={} dienst_exit={}",
                        t.0, t.1, t.2
                    );
                    assert_eq!((t.1, t.2), (0, 0), "{name}: end after stop");
                    break;
                }
                assert!(Instant::now() < bis, "{name}: no stop within 20 s");
                std::thread::sleep(Duration::from_millis(100));
            }
        } else {
            assert_eq!(pipe, 2, "{name}: a stopped service left a pipe");
        }
        s
    }

    /// The folders of the system `PATH` (the environment of the service control manager) that hold `vcruntime140.dll`.
    fn path_mit_laufzeit() -> Vec<String> {
        let aus = Command::new("reg.exe")
            .args([
                "query",
                r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment",
                "/v",
                "Path",
            ])
            .output()
            .expect("reg");
        let text = String::from_utf8_lossy(&aus.stdout);
        let wert = text
            .lines()
            .find_map(|z| {
                z.split_once("REG_EXPAND_SZ")
                    .or_else(|| z.split_once("REG_SZ"))
            })
            .map(|t| t.1.trim().to_owned())
            .unwrap_or_default();
        wert.split(';')
            .filter(|o| !o.is_empty() && !o.contains('%'))
            .filter(|o| Path::new(o).join("vcruntime140.dll").is_file())
            .map(str::to_owned)
            .collect()
    }

    /// Without the runtime in System32: with `vcruntime140.dll` only in the program folder, and with it only in a folder of the
    /// system `PATH`, the service ends with `ERROR_SERVICE_SPECIFIC_ERROR` (1066) and the code 78, before the control pipe exists.
    #[test]
    #[ignore = "VM test, administrator, no vcruntime140.dll in System32"]
    fn vm_lade_fremde_laufzeit_endet_mit_78() {
        assert!(
            !system32_hat_laufzeit(),
            "condition: System32 must not hold vcruntime140.dll"
        );
        let im_path = path_mit_laufzeit();
        eprintln!("GEMESSEN lade path_mit_laufzeit={}", im_path.join(";"));
        assert!(
            !im_path.is_empty(),
            "condition: a folder of the system PATH with vcruntime140.dll"
        );
        let programmordner = ordner("programmordner", true);
        let pfad = ordner("pfad", false);
        einrichten(&programmordner);
        let rot = (GESTOPPT, 1066, u32::from(super::super::LAUFZEIT_FREMD));
        assert_eq!(fall("programmordner", &programmordner), rot);
        assert_eq!(fall("path", &pfad), rot);
        entfernen();
    }

    /// With the runtime of the merge module in System32 the service starts, the control pipe exists, and a stop ends it with 0.
    /// The counter case: `vcruntime140.dll` beside the program wins over System32 in the search order, and the service ends with 78.
    #[test]
    #[ignore = "VM test, administrator, vcruntime140.dll of the merge module in System32"]
    fn vm_lade_system32_startet() {
        assert!(
            system32_hat_laufzeit(),
            "condition: System32 must hold vcruntime140.dll"
        );
        let system = ordner("system", false);
        let programmordner = ordner("programmordner-vor-system", true);
        einrichten(&system);
        assert_eq!(fall("system32", &system), (LAEUFT, 0, 0));
        assert_eq!(
            fall("programmordner_vor_system32", &programmordner),
            (GESTOPPT, 1066, u32::from(super::super::LAUFZEIT_FREMD))
        );
        entfernen();
    }
}
