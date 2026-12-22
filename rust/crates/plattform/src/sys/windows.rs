//! Windows: the platform service in the service frame, and its system part (contract `windows-einschluss`, sections "Steuer-Pipe
//! des Plattformdienstes" and "Dienstrahmen"). Every `unsafe` of the crate stands here; every block names what it relies on. The
//! values of the declarations below are the values of the Windows SDK (`winbase.h`, `winnt.h`, `winerror.h`).
//!
//! Rules of the module: every handle goes into an [`OwnedHandle`] at once; the stop event belongs to the frame and lives until the
//! end of the process; every memory from `LocalAlloc` of the system is freed with `LocalFree` in the function that got it.
//!
//! - The frame (`dienstrahmen`): `StartServiceCtrlDispatcherW` with the one service `wb-plattform`, the handler, the states, the
//!   stop event, the pipe and one thread per connection. The exit code of the service is the Win32 code of the error that ended
//!   it (for example 5 when the name of the pipe was taken before the start), otherwise 0. alt: the frame stood in this module.
//! - The load check ([`Plattform::pruefen`]): before the stop event and the pipe, `laufzeit_pruefen` asks for the final paths of
//!   the system directory and of the loaded `vcruntime140.dll` and `ucrtbase.dll` and hands them to
//!   [`crate::ladepfad::entscheiden`]; red ends the service with `ERROR_SERVICE_SPECIFIC_ERROR` and the code
//!   [`super::LAUFZEIT_FREMD`] (78), the program with exit code 78.
//! - The pipe: the instances with the access list of [`steuerpipe::sddl`], owned by the account of the service. Right after the
//!   connection the frame reads the session id of the client and asks [`Plattform::zulassen`] for a place of
//!   [`steuerpipe::Plaetze`]; a session that holds its share gets its connection closed at once, without an answer. The thread
//!   runs [`steuerpipe::bedienen`], which after the read also takes a place of the person (user SID); every wait of it (read,
//!   write) ends at the stop event.

use std::ffi::c_void;
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::process::ExitCode;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use dienstrahmen::ereignis::Ereignistyp;
use dienstrahmen::sys::{Dienst, Stop, WinVerbindung, token_nutzer};
use dienstrahmen::{Startfehler, pipe::UNENDLICH};

use crate::antwort::{Antwort, Code};
use crate::ereignis;
use crate::form::Ordner;
use crate::kern::{self, Eintrag, Hoerer, Kern, Prozessdaten, System, Token, helfer};
use crate::ladepfad;
use crate::steuerpipe::{self, Bediener};
use crate::systemdaten;
use crate::wfp::{self, Kennung, Lebensdauer};

use super::wfp_windows::Filterengine;

type Handle = *mut c_void;

#[link(name = "advapi32")]
unsafe extern "system" {
    fn OpenProcessToken(prozess: Handle, zugriff: u32, token: *mut Handle) -> i32;
    fn GetTokenInformation(
        token: Handle,
        klasse: i32,
        info: *mut c_void,
        laenge: u32,
        noetig: *mut u32,
    ) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateEventW(
        sicherheit: *const c_void,
        manuell: i32,
        anfang: i32,
        name: *const u16,
    ) -> Handle;
    fn SetEvent(ereignis: Handle) -> i32;
    fn WaitForSingleObject(griff: Handle, ms: u32) -> u32;
    fn WaitForMultipleObjects(anzahl: u32, griffe: *const Handle, alle: i32, ms: u32) -> u32;
    fn GetCurrentProcess() -> Handle;
    fn LocalFree(speicher: *mut c_void) -> *mut c_void;
    fn QueryProcessCycleTime(prozess: Handle, zyklen: *mut u64) -> i32;
    fn GetProcessIoCounters(prozess: Handle, zaehler: *mut [u64; 6]) -> i32;
    fn GetProcessHeap() -> Handle;
    fn HeapFree(heap: Handle, flaggen: u32, speicher: *mut c_void) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LoadLibraryExW(name: *const u16, datei: Handle, flaggen: u32) -> Handle;
    fn GetProcAddress(modul: Handle, name: *const u8) -> *const c_void;
}

/// `LOAD_LIBRARY_SEARCH_SYSTEM32`: the library and every library it needs come from System32 only.
const NUR_SYSTEM32: u32 = 0x0000_0800;
/// `ERROR_PROC_NOT_FOUND`, the code of a missing function of `firewallapi.dll`.
const FUNKTION_FEHLT: u32 = 127;

/// `NetworkIsolationGetAppContainerConfig` (`netfw.h`):
/// `DWORD (DWORD *pdwNumPublicAppCs, PSID_AND_ATTRIBUTES *appContainerSids)`.
type AusnahmenHolen =
    unsafe extern "system" fn(anzahl: *mut u32, sids: *mut *mut SidUndFlags) -> u32;

/// `firewallapi.dll`, loaded at run time from System32 together with what it needs, once per process; `Err` holds the Win32 code
/// of the failed load or [`FUNKTION_FEHLT`]. The library is no static import: the loader would resolve its own imports
/// (`fwbase.dll`) through the folder of the program before `main` runs (block of 12.12.2026, contract `windows-einschluss`,
/// addendum "DLL-Suche im Dienstweg", point 3). The handle stays loaded until the end of the process.
fn ausnahmen_holen() -> Result<AusnahmenHolen, u32> {
    static FIREWALLAPI: OnceLock<Result<AusnahmenHolen, u32>> = OnceLock::new();
    *FIREWALLAPI.get_or_init(|| {
        let name = breit("firewallapi.dll");
        // SAFETY: `name` ends with NUL; the reserved file handle is null as the API demands.
        let modul = unsafe { LoadLibraryExW(name.as_ptr(), std::ptr::null_mut(), NUR_SYSTEM32) };
        if modul.is_null() {
            let code = io::Error::last_os_error()
                .raw_os_error()
                .map_or(0, i32::cast_unsigned);
            ereignis_schreiben(&ereignis::firewallapi_fehlt(code));
            return Err(code);
        }
        // SAFETY: `modul` is the loaded library and stays loaded; the name ends with NUL.
        let f = unsafe {
            GetProcAddress(
                modul,
                c"NetworkIsolationGetAppContainerConfig".as_ptr().cast(),
            )
        };
        if f.is_null() {
            ereignis_schreiben(&ereignis::firewallapi_fehlt(FUNKTION_FEHLT));
            return Err(FUNKTION_FEHLT);
        }
        // SAFETY: the export of this name has exactly the signature of `AusnahmenHolen` (`netfw.h`); a data pointer and an
        // `extern "system" fn` have the same size on Windows.
        Ok(unsafe { std::mem::transmute::<*const c_void, AusnahmenHolen>(f) })
    })
}

/// `SID_AND_ATTRIBUTES`, one entry of the list of the loopback exceptions.
#[repr(C)]
struct SidUndFlags {
    sid: *mut c_void,
    flags: u32,
}

/// `SecurityIdentification << 16` for `CreateFileW` on a pipe: the server may identify the service, never act as it. `std`
/// adds `SECURITY_SQOS_PRESENT` to these flags itself.
const SECURITY_IDENTIFICATION: u32 = 0x0001_0000;
/// The most bytes of an answer line of the helper, with its LF (contract: the request has at most 512 bytes; the answers are
/// shorter).
const HELFER_ZEILE: usize = 512;

/// `NO_ERROR`.
const NO_ERROR: u32 = 0;
/// `WAIT_OBJECT_0`.
const WAIT_OBJECT_0: u32 = 0;
/// `TOKEN_QUERY`.
const TOKEN_QUERY: u32 = 0x0008;
/// `PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ`: the rights of the one handle of [`WinSystem::lader_leer`] (decision of the
/// orchestrator, 01.12.2026; the starter allows `PROCESS_VM_READ` only until `{"ok":true}`). The flags have no bit in common.
const RECHTE_LADER: u32 = 0x1000 + 0x10;
/// `ProcessBasicInformation` of `PROCESSINFOCLASS`.
const PROZESS_GRUNDDATEN: u32 = 0;
/// The offset of `Ldr` in the PEB of a 64-bit process.
const PEB_LDR: u64 = 0x18;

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

/// The text of a SID, through the frame (`dienstrahmen::sys::sid_text`). Every caller in this module passes a SID that lies in a
/// buffer it holds for the call (a token buffer, or memory of `DeriveCapabilitySidsFromName` and
/// `DeriveAppContainerSidFromAppContainerName` freed after the call), as before, when this function stood here.
fn sid_text(sid: *const c_void) -> io::Result<String> {
    // SAFETY: `sid` points to a valid SID that the caller holds for the call (see above).
    unsafe { dienstrahmen::sys::sid_text(sid) }
}

/// The platform service in the frame: the places of the connections, and the core with its system part, made in
/// [`Dienst::vorbereiten`] by `bauen` (the service: [`kern_bauen`]; a test: an own answerer).
struct Plattform<B: 'static> {
    plaetze: steuerpipe::Plaetze,
    bauen: fn() -> io::Result<&'static B>,
    bediener: OnceLock<&'static B>,
    /// The flood brake of the protocol lines of refusals (contract, Nachtrag 03.12.2026 "Ereignisprotokoll des
    /// Plattformdienstes"), apart from the lock of the core: a poisoned brake writes no line and changes no decision.
    bremse: Mutex<ereignis::Bremse>,
}

impl<B: 'static> Plattform<B> {
    fn neu(bauen: fn() -> io::Result<&'static B>) -> Self {
        Self {
            plaetze: steuerpipe::Plaetze::default(),
            bauen,
            bediener: OnceLock::new(),
            bremse: Mutex::new(ereignis::Bremse::default()),
        }
    }
}

impl<B: Bediener + Sync + 'static> Dienst for Plattform<B> {
    const NAME: &'static str = "wb-plattform";
    const PIPE: &'static str = steuerpipe::NAME;
    type Platz<'a> = steuerpipe::Platz<'a>;

    fn sddl(&self, eigen: &str) -> String {
        steuerpipe::sddl(eigen)
    }

    /// The load check of the C runtime, before the stop event and the control pipe exist; red ends the service (fail closed).
    fn pruefen(&self) -> Result<(), Startfehler> {
        laufzeit_pruefen().map_err(|befund| Startfehler {
            zeile: befund.zeile(),
            code: super::LAUFZEIT_FREMD,
        })
    }

    fn vorbereiten(&self) -> io::Result<()> {
        let b = (self.bauen)()?;
        let _ = self.bediener.set(b);
        Ok(())
    }

    /// A place of [`steuerpipe::Plaetze`] for the session; when all places are taken by other sessions the connection waits for
    /// a free one, and a session that holds its share gets none.
    fn zulassen(&self, sitzung: u32, stop: Stop<'_>) -> Option<steuerpipe::Platz<'_>> {
        loop {
            if let Some(p) = self.plaetze.nehmen(sitzung) {
                return Some(p);
            }
            if self.plaetze.sitzung_voll(sitzung) || stop.gestoppt(10) {
                return None;
            }
        }
    }

    fn bedienen(&self, verbindung: &mut WinVerbindung, _platz: &steuerpipe::Platz<'_>) {
        if let Some(b) = self.bediener.get() {
            // There is no wait for the end of the client after the answer (contract, "Kein Nachlauf"). The protocol line of a
            // refusal comes after the answer was written, so it never delays the answer.
            let ausgang = steuerpipe::bedienen(verbindung, *b, Instant::now(), &self.plaetze);
            if let steuerpipe::Ausgang::Beantwortet {
                antwort: Antwort::Fehler(code),
                op,
                quelle,
                ..
            } = ausgang
            {
                // finding W16 (09.12.2026): the line of event 118 names the source of a `dienst.intern` of the core
                let zeilen = self
                    .bremse
                    .lock()
                    .map(|mut bremse| bremse.melden_mit(Instant::now(), code, op, quelle))
                    .unwrap_or_default();
                for e in &zeilen {
                    ereignis_schreiben(e);
                }
            }
        }
    }

    /// A caught panic of a connection: the core decides ([`Bediener::nach_panik`]); a poisoned lock ends the process.
    fn nach_panik(&self) {
        if let Some(b) = self.bediener.get() {
            b.nach_panik();
        }
    }
}

/// Writes one event of [`crate::ereignis`] into the Application log, source `wb-plattform`. A failed write changes no decision.
fn ereignis_schreiben(e: &ereignis::Ereignis) {
    let typ = match e.schwere {
        ereignis::Schwere::Warnung => Ereignistyp::Warnung,
        ereignis::Schwere::Fehler => Ereignistyp::Fehler,
    };
    let _ = dienstrahmen::sys::protokoll_ereignis_von("wb-plattform", typ, e.id, &e.text);
}

/// The program under Windows: hands the process to the service control manager through the frame. Started by anything else, the
/// dispatcher fails (`ERROR_FAILED_SERVICE_CONTROLLER_CONNECT`); then one line on stderr and exit code 69
/// ([`super::NICHT_WINDOWS`], the same as [`dienstrahmen::NICHT_GESTARTET`]).
#[must_use]
pub fn starten() -> ExitCode {
    let dienst: &'static Plattform<Kern<WinSystem>> =
        Box::leak(Box::new(Plattform::neu(kern_bauen)));
    dienstrahmen::sys::starten(dienst)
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
}

/// `FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE`.
const TEILEN_ALLE: u32 = 0x7;
/// `FILE_FLAG_BACKUP_SEMANTICS`: opens a folder as well as a file.
const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
/// The longest path in UTF-16 units (`\\?\` paths up to 32767).
const PFAD_MAX: usize = 32_768;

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

/// The final path of the file or folder `pfad`: long names, the spelling of the volume, every junction and link resolved
/// (`winsys::kanonisch` of a handle opened without access rights). A failed final path carries [`crate::einrichten::endpfad_code`],
/// never 0.
fn endpfad(pfad: &str) -> Result<String, ladepfad::Befund> {
    use std::os::windows::fs::OpenOptionsExt as _;
    let f = std::fs::OpenOptions::new()
        .access_mode(0)
        .share_mode(TEILEN_ALLE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(pfad)
        .map_err(|e| ladepfad::Befund::Abfrage {
            schritt: "CreateFileW",
            code: e.raw_os_error().map_or(0, i32::cast_unsigned),
        })?;
    winsys::kanonisch(&f).map_err(|e| ladepfad::Befund::Abfrage {
        schritt: "GetFinalPathNameByHandleW",
        code: crate::einrichten::endpfad_code(e),
    })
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
/// It checks the modules of the calling process: the service at its start, `wb pruefen` for the check `laufzeit` (decision of the
/// orchestrator, 03.12.2026) and the setup by the installer (`einrichten_windows.rs`, which has no copy of its own).
///
/// # Errors
///
/// The [`ladepfad::Befund`] of the first failed query or of [`ladepfad::entscheiden`].
pub fn laufzeit_pruefen() -> Result<(), ladepfad::Befund> {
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

/// The core of the service, made in [`Dienst::vorbereiten`] after the first instance of the control pipe exists and before
/// `SERVICE_RUNNING`: the system part with its completion port, the core (it lives until the end of the process, [`KERN`]), and
/// the thread of the completion port, which ends at the stop.
fn kern_bauen() -> io::Result<&'static Kern<WinSystem>> {
    let system = WinSystem::neu()?;
    let port = system.port.as_raw_handle();
    // every build lays the block of a project (decision of the orchestrator, 11.12.2026, EP3 lifted; fail closed in the core)
    let kern: &'static Kern<WinSystem> = Box::leak(Box::new(Kern::neu(system)));
    let _ = KERN.set(kern);
    // the completion port lives in the core until the end of the process; the thread ends at the stop
    let port_faden = port as usize;
    std::thread::Builder::new().spawn(move || port_lesen(port_faden as Handle))?;
    Ok(kern)
}

/// The stop event of the frame (never closed); the null handle when it cannot be made, so every wait with it fails at once.
fn stop() -> Handle {
    dienstrahmen::sys::stop_ereignis().map_or(std::ptr::null_mut(), |h| h.as_raw_handle())
}

/// Whether the event `stop` is signalled, waiting at most `ms`.
fn gestoppt(stop: Handle, ms: u32) -> bool {
    // SAFETY: the stop event of the frame, which is never closed, or an event the caller holds for the call.
    unsafe { WaitForSingleObject(stop, ms) == WAIT_OBJECT_0 }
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
        ov: *mut *mut c_void,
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

/// The core of the running service: set once in [`kern_bauen`], read by the thread of the completion port and the watchers of
/// the callers. It lives until the end of the process.
static KERN: OnceLock<&'static Kern<WinSystem>> = OnceLock::new();

/// The system part under Windows; it holds the completion port of all security jobs.
struct WinSystem {
    port: OwnedHandle,
    /// Handle B of the filter engine, the dynamic session of the permissions (point 2 of the addendum "Netzgrenze je
    /// AppContainer-SID"): opened at the first `lauf_start` and kept until the end of the process, since every permission falls
    /// with it. The mutex keeps one transaction at a time on it.
    dynamisch: Mutex<Option<GriffB>>,
}

/// Handle B in the mutex of [`WinSystem`].
struct GriffB(Filterengine);

// SAFETY: a handle of `FwpmEngineOpen0` names a session of the base filtering engine, not an object of one thread; the service
// uses it only behind the mutex of `WinSystem::dynamisch`, so never from two threads at a time.
unsafe impl Send for GriffB {}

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
            dynamisch: Mutex::new(None),
        })
    }

    /// Runs `lauf` on handle B, opened at the first use. A poisoned mutex is taken all the same: the state of the session lies in
    /// the engine, and a transaction left open makes the next start fail (fail closed).
    fn mit_griff_b<T>(
        &self,
        lauf: impl FnOnce(&mut Filterengine) -> Result<T, wfp::Fehler>,
    ) -> Result<T, wfp::Fehler> {
        let mut b = self
            .dynamisch
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if b.is_none() {
            let griff = Filterengine::oeffnen(Lebensdauer::Dynamisch).map_err(engine_fehler)?;
            *b = Some(GriffB(griff));
        }
        match b.as_mut() {
            Some(griff) => lauf(&mut griff.0),
            None => Err(engine_fehler(0)),
        }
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

    fn kennzahlen(&self, griff: &OwnedHandle) -> kern::Kennzahlen {
        // IO_COUNTERS: six `u64` in the order read, write, other operations, then read, write, other bytes
        let mut io = [0_u64; 6];
        // SAFETY: a valid process handle with `PROCESS_QUERY_LIMITED_INFORMATION` ([`RECHTE_AGENT`]); writes one `IO_COUNTERS`
        // (six `u64`, 48 bytes) into a field of the stack.
        let ok_io = unsafe { GetProcessIoCounters(griff.as_raw_handle(), &raw mut io) };
        let mut zyklen = 0_u64;
        // SAFETY: a valid process handle with `PROCESS_QUERY_LIMITED_INFORMATION` ([`RECHTE_AGENT`]); writes one `u64`.
        let ok_z = unsafe { QueryProcessCycleTime(griff.as_raw_handle(), &raw mut zyklen) };
        kern::Kennzahlen {
            io: (ok_io != 0).then_some(io),
            zyklen: (ok_z != 0).then_some(zyklen),
        }
    }

    fn protokoll_stufe12(&self, kennzahlen: &kern::Kennzahlen, abstand: u64, wechsel: u32) {
        use io::Write as _;
        // the measured values only, no contents (decision of the orchestrator, 02.12.2026): into the Application event log
        // (source wb-plattform), and additionally on stderr. A failed write changes no decision (fail closed already decided).
        let zeile = kern::stufe12_zeile(kennzahlen, abstand, wechsel);
        let _ = dienstrahmen::sys::protokoll_ereignis(&zeile);
        let _ = writeln!(io::stderr(), "{zeile}");
    }

    fn ereignis(&self, ereignis: &ereignis::Ereignis) {
        // contract, network boundary per AppContainer SID, point 22: the line of the core, without the brake
        ereignis_schreiben(ereignis);
    }

    fn faehigkeit_sid(&self, name: &str) -> Option<String> {
        faehigkeit_von(name)
    }

    /// The poisoned lock (decision of the orchestrator, 02.12.2026): one line with only the code into the Application event log
    /// and on stderr, then the end of the process with exit code 70 and without `SERVICE_STOPPED`, also when the line fails. The
    /// service control manager counts it as a crash and starts the service again (at most three times within a day, contract
    /// section "Dienstrahmen"); the end of the process closes every job of the service, and `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`
    /// ends every agent.
    fn vergiftet(&self) {
        use io::Write as _;
        // id 70, type error (contract, Nachtrag 03.12.2026 "Ereignisprotokoll des Plattformdienstes"); alt: id 12 through
        // `protokoll_ereignis`
        ereignis_schreiben(&ereignis::vergiftet());
        let _ = writeln!(io::stderr(), "{}", kern::VERGIFTET_ZEILE);
        std::process::exit(kern::VERGIFTET_CODE);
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

    fn jetzt(&self) -> Instant {
        Instant::now()
    }

    fn sperre(&self, sid: &str) -> Result<(), wfp::Fehler> {
        let sid = sid_von(sid)?;
        // handle A for this call only: nothing of it stays in the idle service
        let mut a = Filterengine::oeffnen(Lebensdauer::Dauerhaft).map_err(engine_fehler)?;
        wfp::sperre_anlegen(&mut a, &sid).map(|_| ())
    }

    fn sperre_weg(&self, sid: &str) -> Result<(), wfp::Fehler> {
        let sid = sid_von(sid)?;
        let mut a = Filterengine::oeffnen(Lebensdauer::Dauerhaft).map_err(engine_fehler)?;
        wfp::sperre_loeschen(&mut a, &sid).map(|_| ())
    }

    fn erlaubnis(&self, sid: &str, ports: &[u16]) -> Result<Vec<Kennung>, wfp::Fehler> {
        let sid = sid_von(sid)?;
        self.mit_griff_b(|b| wfp::erlaubnis_anlegen(b, &sid, ports))
    }

    fn erlaubnis_weg(&self, schluessel: &[Kennung]) -> Result<(), wfp::Fehler> {
        self.mit_griff_b(|b| wfp::erlaubnis_loeschen(b, schluessel))
    }

    fn helfer(&self, zeile: &str) -> Option<Vec<u8>> {
        helfer_anfrage(zeile)
    }

    fn ausnahmen(&self) -> Option<Vec<String>> {
        ausnahmen_lesen()
    }
}

/// The error of a step of the engine without a call of it: the handle cannot be opened, or a text is no SID.
fn engine_fehler(code: u32) -> wfp::Fehler {
    wfp::Fehler {
        schritt: wfp::Schritt::Engine,
        code,
    }
}

/// The SID of the text `sid`, as the conditions of the engine need it.
fn sid_von(sid: &str) -> Result<winsys::Sid, wfp::Fehler> {
    winsys::Sid::aus_text(sid).map_err(|_| engine_fehler(0))
}

/// The check that the server of the helper pipe is the helper (review H-5, point 19 of the addendum "Netzgrenze je
/// AppContainer-SID", with its addendum of 10.12.2026): the owner of the pipe, read on the client handle `pipe` itself, must
/// be `LocalSystem`. The measurement stands in `sys::helfer_windows::server_pruefen`, its decision in
/// `helfer_pruefen::server_pruefen`; every other owner and every failed measurement is stage 16, and nothing is written to an
/// unchecked server.
fn helfer_server_pruefen(pipe: &OwnedHandle) -> Result<(), Code> {
    super::helfer_windows::server_pruefen(pipe)
}

/// One request at the admin helper: opens `\\.\pipe\wb-helfer` with `SECURITY_IDENTIFICATION`, checks its server
/// ([`helfer_server_pruefen`]) before the first byte goes out, sends `zeile` with an LF and reads the answer line, all within
/// [`helfer::FRIST`]. `None` for every failure: no pipe, a server that fails the check, no line within the limit, a line too long,
/// or bytes after its LF.
///
/// The exchange runs in a thread of its own, so the limit holds for a blocking read; after the limit the service answers at
/// once, and the thread ends when the helper closes the connection (it does so after its own read limit of 3 s). Only a
/// checked helper ever gets a line, so no other process can keep the thread.
fn helfer_anfrage(zeile: &str) -> Option<Vec<u8>> {
    use std::os::windows::fs::OpenOptionsExt as _;
    let datei = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .security_qos_flags(SECURITY_IDENTIFICATION)
        .open(helfer::PIPE)
        .ok()?;
    let griff = OwnedHandle::from(datei);
    helfer_server_pruefen(&griff).ok()?;
    let mut datei = std::fs::File::from(griff);
    let mut anfrage = zeile.as_bytes().to_vec();
    anfrage.push(b'\n');
    let (sender, empfaenger) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .spawn(move || {
            let _ = sender.send(austausch(&mut datei, &anfrage));
        })
        .ok()?;
    empfaenger.recv_timeout(helfer::FRIST).ok().flatten()
}

/// Writes `anfrage` and reads one line: the bytes before the LF, `None` without an LF within [`HELFER_ZEILE`] bytes or with
/// bytes after it.
fn austausch(datei: &mut std::fs::File, anfrage: &[u8]) -> Option<Vec<u8>> {
    use std::io::{Read as _, Write as _};
    datei.write_all(anfrage).ok()?;
    let mut zeile = Vec::new();
    let mut stueck = [0_u8; HELFER_ZEILE];
    loop {
        let n = datei.read(&mut stueck).ok()?;
        if n == 0 {
            return None;
        }
        zeile.extend_from_slice(stueck.get(..n)?);
        if let Some(ende) = zeile.iter().position(|b| *b == b'\n') {
            if ende + 1 != zeile.len() {
                return None;
            }
            zeile.truncate(ende);
            return Some(zeile);
        }
        if zeile.len() >= HELFER_ZEILE {
            return None;
        }
    }
}

/// The SIDs of the list of the loopback exceptions (`NetworkIsolationGetAppContainerConfig`), read by the service itself; `None`
/// when the function cannot be loaded ([`ausnahmen_holen`]), when the call fails or a SID of the list cannot be read (the list
/// is then not whole). The memory of the call comes from the process heap and is freed with `HeapFree`, SID by SID and then the
/// array (measured with the prototype of the helper on 18.11.2026; the helper frees it the same way).
fn ausnahmen_lesen() -> Option<Vec<String>> {
    let mut anzahl = 0_u32;
    let mut liste: *mut SidUndFlags = std::ptr::null_mut();
    // fail closed: without the function from System32 the list is not read
    let holen = ausnahmen_holen().ok()?;
    // SAFETY: both out parameters live for the call; the memory it gives is freed below.
    let rc = unsafe { holen(&raw mut anzahl, &raw mut liste) };
    if rc != 0 {
        return None;
    }
    if liste.is_null() {
        return Some(Vec::new());
    }
    let n = usize::try_from(anzahl).unwrap_or(0);
    let mut sids = Vec::with_capacity(n);
    // SAFETY: the heap of this process, the one the call allocated from.
    let heap = unsafe { GetProcessHeap() };
    for i in 0..n {
        // SAFETY: the call wrote `anzahl` entries to `liste`; they stay valid until the array is freed below.
        let eintrag = unsafe { &*liste.add(i) };
        if eintrag.sid.is_null() {
            continue;
        }
        if let Ok(text) = sid_text(eintrag.sid) {
            sids.push(text);
        }
        // SAFETY: the SID of the entry came from the heap of this process and is freed once, here.
        unsafe { HeapFree(heap, 0, eintrag.sid) };
    }
    // SAFETY: the array came from the heap of this process and is freed once, here, after its last entry was read.
    unsafe { HeapFree(heap, 0, liste.cast()) };
    (sids.len() == n).then_some(sids)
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
        let mut ov: *mut c_void = std::ptr::null_mut();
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

/// Unit tests of the system part without the service: the taking of handles, the waits at the stop event, the server loop of the
/// frame with the admission of this service (its limit per session), and the process list, the TCP table, the job and the token past their first buffer. Each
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

    /// A pipe name of this test program.
    fn name(wofuer: &str) -> String {
        format!(
            r"\\.\pipe\wb-plattform-test-{}-{wofuer}",
            std::process::id()
        )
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
    /// The count is the one of the whole process, and the other tests of this program open and close handles meanwhile: so the
    /// test runs alone in a child.
    #[test]
    fn lader_leer_nur_vor_dem_ersten_lauf() {
        const NAME: &str = "sys::windows::tests::lader_leer_nur_vor_dem_ersten_lauf";
        if !crate::allein::im_kind(NAME) {
            crate::allein::bestehen(NAME);
            return;
        }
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
        // the stop event of the frame, never signalled outside the service
        assert!(!gestoppt(stop(), 0));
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

    struct Leer;

    impl Bediener for Leer {
        fn antworten(
            &self,
            _anfrage: &crate::form::Anfrage,
            _aufrufer: &steuerpipe::Aufrufer,
        ) -> Antwort {
            Antwort::Ok
        }
    }

    /// The server loop on an own pipe: a session that holds its 8 places gets its ninth connection closed at once, without an
    /// answer (finding W5); the loop ends at the stop with `Ok`.
    #[test]
    fn laufen_schliesst_die_neunte_verbindung() {
        let n = name("w5");
        let server = dienstrahmen::sys::Server::neu(&n, "D:(A;;GA;;;WD)").expect("server");
        let erste = server.instanz(true).expect("first instance");
        let dienst = Plattform::neu(|| Ok(&Leer));
        dienst.vorbereiten().expect("answerer");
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
        let aus = server.laufen(erste, stop.as_handle(), &dienst);
        let (r, ms) = clients.join().expect("clients");
        eprintln!("laufen_w5: GEMESSEN neunte={r:?} ms={ms}");
        assert!(aus.is_ok(), "{aus:?}");
        assert!(
            matches!(r, Ok(0) | Err(Some(109 | 232))),
            "closed without an answer: {r:?}"
        );
        assert!(ms < 1500, "closed at once, not after a free place: {ms} ms");
    }

    /// One request on its own connection: the bytes of the answer up to the LF (or up to the end of the connection) and the
    /// time it took in milliseconds.
    fn anfrage_zeile(name: &str, anfrage: &[u8]) -> (Vec<u8>, u128) {
        use std::io::Write as _;
        let t0 = Instant::now();
        let mut f = client(name);
        f.write_all(anfrage).expect("write");
        let mut antwort = Vec::new();
        let mut b = [0_u8; 1];
        while f.read(&mut b).unwrap_or(0) == 1 {
            if b[0] == b'\n' {
                break;
            }
            antwort.push(b[0]);
        }
        (antwort, t0.elapsed().as_millis())
    }

    /// The server loop under parallel load (contract windows-einschluss, open point 3): a connection that sends nothing holds
    /// its place up to [`steuerpipe::LESEFRIST`] and is then closed without an answer; six requests made at the same time on
    /// other connections are answered at once and are not held up by it; the place it frees serves the next connection.
    #[test]
    fn lesefrist_und_gleichzeitige_anfragen() {
        const ANFRAGE: &[u8] = b"{\"op\":\"lauf_ende\",\"sitzung\":\"s-1\"}\n";
        let n = name("w5b");
        let server = dienstrahmen::sys::Server::neu(&n, "D:(A;;GA;;;WD)").expect("server");
        let erste = server.instanz(true).expect("first instance");
        let dienst = Plattform::neu(|| Ok(&Leer));
        dienst.vorbereiten().expect("answerer");
        let stop = ereignis().expect("event");
        let stop_roh = stop.as_raw_handle() as usize;
        let n2 = n.clone();
        let clients = std::thread::spawn(move || {
            let mut stumm = client(&n2);
            let t0 = Instant::now();
            let stumm_faden = std::thread::spawn(move || {
                let mut b = [0_u8; 1];
                let r = stumm.read(&mut b);
                (r.map_err(|e| e.raw_os_error()), t0.elapsed().as_millis())
            });
            let sechs: Vec<_> = (0..6)
                .map(|_| {
                    let n3 = n2.clone();
                    std::thread::spawn(move || anfrage_zeile(&n3, ANFRAGE))
                })
                .collect();
            let gleichzeitig: Vec<_> = sechs
                .into_iter()
                .map(|h| h.join().expect("client"))
                .collect();
            let (r, ms) = stumm_faden.join().expect("silent client");
            let spaeter = anfrage_zeile(&n2, ANFRAGE);
            // SAFETY: the stop event of this test, alive until the loop has ended.
            unsafe { SetEvent(stop_roh as Handle) };
            (gleichzeitig, r, ms, spaeter)
        });
        let aus = server.laufen(erste, stop.as_handle(), &dienst);
        let (gleichzeitig, r, ms, spaeter) = clients.join().expect("clients");
        let langsamster = gleichzeitig.iter().map(|(_, ms)| *ms).max().unwrap_or(0);
        eprintln!(
            "lesefrist_w5b: GEMESSEN stumm={r:?} ms={ms} gleichzeitig={} langsamster_ms={langsamster} spaeter_ms={}",
            gleichzeitig.len(),
            spaeter.1
        );
        assert!(aus.is_ok(), "{aus:?}");
        assert!(
            matches!(r, Ok(0) | Err(Some(109 | 232))),
            "closed without an answer: {r:?}"
        );
        assert!(
            (2_900..4_500).contains(&ms),
            "closed at the end of the read deadline: {ms} ms"
        );
        for (antwort, _) in &gleichzeitig {
            assert_eq!(antwort, b"{\"ok\":true}", "every request is answered");
        }
        assert!(
            langsamster < 1_500,
            "not held up by the silent connection: {langsamster} ms"
        );
        assert_eq!(spaeter.0, b"{\"ok\":true}");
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
    use dienstrahmen::sys::eigene_sid;
    use std::io::{BufRead as _, BufReader, Read as _, Write as _};
    use std::net::{Shutdown, TcpListener, TcpStream};
    use std::os::windows::process::CommandExt as _;
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command, Stdio};
    use std::sync::atomic::Ordering;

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

    /// `SDDL_REVISION_1`.
    const SDDL_REVISION_1: u32 = 1;

    /// `SECURITY_ATTRIBUTES`.
    #[repr(C)]
    struct Sicherheitsattribute {
        laenge: u32,
        beschreibung: *mut c_void,
        erben: i32,
    }

    /// A security descriptor from `ConvertStringSecurityDescriptorToSecurityDescriptorW`, freed with `LocalFree`.
    struct Beschreibung(*mut c_void);

    impl Drop for Beschreibung {
        fn drop(&mut self) {
            // SAFETY: the memory came from the conversion (`LocalAlloc`) and is freed once, here.
            unsafe { LocalFree(self.0) };
        }
    }

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn ConvertStringSecurityDescriptorToSecurityDescriptorW(
            text: *const u16,
            revision: u32,
            beschreibung: *mut *mut c_void,
            laenge: *mut u32,
        ) -> i32;
    }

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

    // the thread calls of the forger roles of G5 OPEN 2 (test code only, decision of the orchestrator, 02.12.2026)
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateThread(
            sa: *const c_void,
            stapel: usize,
            start: unsafe extern "system" fn(*mut c_void) -> u32,
            wert: *mut c_void,
            flags: u32,
            id: *mut u32,
        ) -> Handle;
        fn CreateRemoteThread(
            prozess: Handle,
            sa: *const c_void,
            stapel: usize,
            start: *const c_void,
            wert: *mut c_void,
            flags: u32,
            id: *mut u32,
        ) -> Handle;
        fn SuspendThread(faden: Handle) -> u32;
        fn TerminateThread(faden: Handle, code: u32) -> i32;
        fn OpenThread(zugriff: u32, erben: i32, id: u32) -> Handle;
        fn GetCurrentThread() -> Handle;
        fn GetModuleHandleW(name: *const u16) -> Handle;
        fn TerminateProcess(prozess: Handle, code: u32) -> i32;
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
        static SPERRE: Mutex<()> = Mutex::new(());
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
        let (prozess, faden, pid) = agent_8a_mit(rolle, name, sitzung, ANGEHALTEN | ERWEITERT);
        drop(faden);
        (prozess, pid)
    }

    /// [`agent_8a`] with the creation flags `flags` (the forgers of G5 OPEN 2 start the agent without `CREATE_SUSPENDED`); returns
    /// the process, its first thread and its pid.
    fn agent_8a_mit(
        rolle: &str,
        name: &str,
        sitzung: &str,
        flags: u32,
    ) -> (OwnedHandle, OwnedHandle, u32) {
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
                flags,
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
        let faden = besitzen(info.faden).expect("thread");
        token_freigeben(&prozess, &dienst);
        (prozess, faden, info.pid)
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
        // G5 OPEN 2, proof (c) on the real path: the six I/O counters of the agent after step 8a (process made, rights of process
        // and token changed) and after the answer of the service (it read PEB.Ldr) and the withdrawal of PROCESS_VM_READ
        let (mut io_nach_8a, mut io_nach_start, mut io_max) = (0_u32, 0_u32, [0_u64; 6]);
        schreiben("w2", &format!("w2 vorher {:?}", dienst_zahlen()));
        for i in 0..100 {
            let sitzung = format!("w2-{i}");
            let (agent, pid) = agent_8a("nichts", &name, &sitzung);
            let io1 = io_zaehler(&agent);
            if io1 != Some([0; 6]) {
                io_nach_8a += 1;
            }
            let (a, _) = anfrage(&format!(
                r#"{{"op":"lauf_start","ordner":"{}","sitzung":"{sitzung}","pid":{pid},"ports":[{port}]}}"#,
                ordner()
            ));
            if a == r#"{"ok":true}"# {
                lesen_entziehen(&agent);
            }
            let io2 = io_zaehler(&agent);
            if io2 != Some([0; 6]) {
                io_nach_start += 1;
            }
            for z in [io1, io2].into_iter().flatten() {
                for (m, w) in io_max.iter_mut().zip(z) {
                    *m = (*m).max(w);
                }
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
        schreiben(
            "w2",
            &format!(
                "w2 io nicht_null_nach_8a={io_nach_8a} nicht_null_nach_start={io_nach_start} max={io_max:?} von=100"
            ),
        );
        schreiben("w2", &format!("w2 nach100 {:?} ok={ok}", dienst_zahlen()));
    }

    /// Whether the process `pid` that started at `start` is in the process list of the system (pid and start time, not the job).
    #[cfg(feature = "vergiftung_test")]
    fn lebt_in_liste(pid: u32, start: u64) -> bool {
        WinSystem::liste_ab(1 << 20)
            .expect("process list")
            .iter()
            .any(|e| e.pid == pid && e.start == start)
    }

    /// The caller of the measurement of a poisoned lock (decision of the orchestrator, 02.12.2026), in one run of "Lauf starten":
    /// two agents of two `lauf_start`, both in the process list; then the switch of the test build (`lauf_zustand` of
    /// [`kern::VERGIFTUNG_SITZUNG`]). Measured: the end of each agent by pid and start time in the process list (the caller holds
    /// no handle on them then) and the milliseconds from the switch; the time until the control pipe answers again; then
    /// `projekt_neu`, a new `lauf_start` and its `lauf_ende`. Lines in `vg.txt`.
    #[cfg(feature = "vergiftung_test")]
    fn aufrufer_vergiftung() {
        selbst_freigeben();
        // each run has a model way of its own: "Lauf starten" starts the second with `ZWEITER` (a port of another run is
        // `dienst.port_fremd`, measured in the first block)
        let ports = [
            std::env::var(PORT).unwrap_or_default(),
            std::env::var(PORT2).unwrap_or_default(),
        ];
        let port = ports[0].clone();
        let name = projekt_name(&eigene_sid().expect("own SID"), &ordner()).expect("name");
        let frist = Duration::from_secs(30);
        let mut agenten = Vec::new();
        for (i, port) in (1..=2).zip(&ports) {
            let sitzung = format!("vg-{i}");
            let (agent, pid) = agent_8a("nichts", &name, &sitzung);
            let (a, _) = anfrage(&format!(
                r#"{{"op":"lauf_start","ordner":"{}","sitzung":"{sitzung}","pid":{pid},"ports":[{port}]}}"#,
                ordner()
            ));
            if a == r#"{"ok":true}"# {
                lesen_entziehen(&agent);
            }
            let start = WinSystem::liste_ab(1 << 20)
                .expect("process list")
                .iter()
                .find(|e| e.pid == pid)
                .map_or(0, |e| e.start);
            // no handle of the caller keeps the agent: its end is read from the process list alone
            drop(agent);
            schreiben(
                "vg",
                &format!("vg lauf_start sitzung={sitzung} pid={pid} start={start} antwort={a}"),
            );
            agenten.push((pid, start));
        }
        let vorher = agenten
            .iter()
            .filter(|(pid, start)| *start != 0 && lebt_in_liste(*pid, *start))
            .count();
        schreiben(
            "vg",
            &format!("vg vorher lebend={vorher} von={}", agenten.len()),
        );
        let t0 = Instant::now();
        let (a, _) = anfrage(&format!(
            r#"{{"op":"lauf_zustand","sitzung":"{}"}}"#,
            kern::VERGIFTUNG_SITZUNG
        ));
        schreiben("vg", &format!("vg ausloeser antwort={a:?}"));
        let mut ende_ms: Vec<Option<u128>> = vec![None; agenten.len()];
        // the waits for the agents and for the pipe each have a time limit of their own
        while Instant::now() < t0 + frist && ende_ms.iter().any(Option::is_none) {
            for (i, (pid, start)) in agenten.iter().enumerate() {
                if ende_ms[i].is_none() && !lebt_in_liste(*pid, *start) {
                    ende_ms[i] = Some(t0.elapsed().as_millis());
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        // the final count: every agent once more by pid and start time
        let nachher = agenten
            .iter()
            .filter(|(pid, start)| lebt_in_liste(*pid, *start))
            .count();
        schreiben(
            "vg",
            &format!("vg nachher lebend={nachher} ende_ms={ende_ms:?}"),
        );
        // the control pipe again: a request of an unknown session is answered by a running service
        let mut pipe_ms = None;
        let mut letzte = String::new();
        let t1 = Instant::now();
        while Instant::now() < t1 + frist {
            let (z, _) = anfrage(r#"{"op":"lauf_zustand","sitzung":"vg-frage"}"#);
            if z.starts_with('{') {
                pipe_ms = Some(t0.elapsed().as_millis());
                letzte = z;
                break;
            }
            letzte = z;
            std::thread::sleep(Duration::from_millis(50));
        }
        schreiben("vg", &format!("vg pipe_ms={pipe_ms:?} antwort={letzte}"));
        if pipe_ms.is_none() {
            schreiben("vg", "vg danach lauf_start=keine_pipe");
            return;
        }
        // after the restart the table is empty: the project anew, then a new run
        let (p, _) = anfrage(&format!(
            r#"{{"op":"projekt_neu","ordner":"{}"}}"#,
            ordner()
        ));
        let (agent, pid) = agent_8a("nichts", &name, "vg-3");
        let (a, _) = anfrage(&format!(
            r#"{{"op":"lauf_start","ordner":"{}","sitzung":"vg-3","pid":{pid},"ports":[{port}]}}"#,
            ordner()
        ));
        if a == r#"{"ok":true}"# {
            lesen_entziehen(&agent);
        }
        let (e, _) = anfrage(r#"{"op":"lauf_ende","sitzung":"vg-3"}"#);
        drop(agent);
        schreiben(
            "vg",
            &format!(
                "vg danach projekt_neu_ok={} lauf_start={a} lauf_ende={e}",
                p.starts_with(r#"{"ok":true"#)
            ),
        );
    }

    /// The caller of the measurement of the protocol lines (contract, Nachtrag 03.12.2026 "Ereignisprotokoll des
    /// Plattformdienstes"), in one run of "Lauf starten", as a standard account. Each refusal the service can give from a client:
    /// stages 1 to 15 once each (16 and 17 have no path before the helper exists, 18 none from a client). Then the flood brake:
    /// 100 times `dienst.sitzung_unbekannt`, 61 s later one more; then 30 lines of five codes and four over the cap of all codes,
    /// 61 s later one more. Then a write of the person under the source `wb-plattform` (id 997). Last the switch of the test build
    /// (id 70) and, after the restart, `projekt_neu`, `lauf_start` and `lauf_ende`. Lines in `eg.txt`; the block script reads the
    /// Application log outside.
    #[cfg(feature = "vergiftung_test")]
    fn aufrufer_ereignis() {
        selbst_freigeben();
        let port = std::env::var(PORT).unwrap_or_default();
        let name = projekt_name(&eigene_sid().expect("own SID"), &ordner()).expect("name");
        let eigen = std::process::id();
        let fall = |code: &str, text: &str| {
            let (a, ms) = anfrage(text);
            schreiben(
                "eg",
                &format!(
                    "eg fall={code} ms={ms} gleich={} antwort={a}",
                    a.contains(&format!("\"{code}\""))
                ),
            );
        };
        fall("dienst.zu_gross", &"x".repeat(5000));
        fall("dienst.json_ungueltig", "{");
        fall("dienst.op_unbekannt", r#"{"op":"setze"}"#);
        fall(
            "dienst.schluessel_unbekannt",
            r#"{"op":"lauf_ende","sitzung":"eg-1","sid":"x"}"#,
        );
        fall("dienst.schluessel_fehlt", r#"{"op":"lauf_ende"}"#);
        fall("dienst.typ_falsch", r#"{"op":"lauf_ende","sitzung":4}"#);
        fall("dienst.form", r#"{"op":"projekt_neu","ordner":"X"}"#);
        fall("dienst.grenze", r#"{"op":"peer","pid":0}"#);
        fall(
            "dienst.projekt_unbekannt",
            &format!(
                r#"{{"op":"lauf_start","ordner":"{}","sitzung":"eg-9","pid":{eigen},"ports":[{port}]}}"#,
                "a".repeat(64)
            ),
        );
        // a real run, held open for stages 10 and 14
        let (agent, pid) = agent_8a("nichts", &name, "eg-10");
        let (a, _) = anfrage(&format!(
            r#"{{"op":"lauf_start","ordner":"{}","sitzung":"eg-10","pid":{pid},"ports":[{port}]}}"#,
            ordner()
        ));
        if a == r#"{"ok":true}"# {
            lesen_entziehen(&agent);
        }
        schreiben("eg", &format!("eg lauf_start eg-10 antwort={a}"));
        // the capability of an agent names its session: this one fits the request of stage 13; stage 10 comes before that check
        let (agent2, pid2) = agent_8a("nichts", &name, "eg-13");
        fall(
            "dienst.sitzung_besteht",
            &format!(
                r#"{{"op":"lauf_start","ordner":"{}","sitzung":"eg-10","pid":{pid2},"ports":[{port}]}}"#,
                ordner()
            ),
        );
        fall(
            "dienst.sitzung_unbekannt",
            r#"{"op":"lauf_ende","sitzung":"eg-nie"}"#,
        );
        fall(
            "dienst.prozess_falsch",
            &format!(
                r#"{{"op":"lauf_start","ordner":"{}","sitzung":"eg-12","pid":{eigen},"ports":[{port}]}}"#,
                ordner()
            ),
        );
        // a fresh agent and the port of the run eg-10: allowed for another run already
        fall(
            "dienst.port_fremd",
            &format!(
                r#"{{"op":"lauf_start","ordner":"{}","sitzung":"eg-13","pid":{pid2},"ports":[{port}]}}"#,
                ordner()
            ),
        );
        drop(agent2);
        fall(
            "dienst.lauf_lebt",
            &format!(r#"{{"op":"projekt_loeschen","ordner":"{}"}}"#, ordner()),
        );
        fall(
            "dienst.peer_unbekannt",
            &format!(r#"{{"op":"peer","pid":{eigen}}}"#),
        );
        let (e, _) = anfrage(r#"{"op":"lauf_ende","sitzung":"eg-10"}"#);
        drop(agent);
        schreiben("eg", &format!("eg lauf_ende eg-10 antwort={e}"));
        // the flood brake, code 111: one line above already, 100 more in the same window
        let t0 = Instant::now();
        let mut gleich = 0;
        for _ in 0..100 {
            let (a, _) = anfrage(r#"{"op":"lauf_ende","sitzung":"eg-flut"}"#);
            if a.contains("dienst.sitzung_unbekannt") {
                gleich += 1;
            }
        }
        schreiben(
            "eg",
            &format!(
                "eg flut anfragen=100 gleich={gleich} ms={}",
                t0.elapsed().as_millis()
            ),
        );
        std::thread::sleep(Duration::from_secs(61));
        fall(
            "dienst.sitzung_unbekannt",
            r#"{"op":"lauf_ende","sitzung":"eg-flut"}"#,
        );
        // the cap of all codes: one line in this window already, six of each of five codes (29 written, 1 held back), three more
        let mut gesamt = 0;
        for text in [
            "{",
            r#"{"op":"setze"}"#,
            r#"{"op":"lauf_ende","sitzung":"eg-1","sid":"x"}"#,
            r#"{"op":"lauf_ende"}"#,
            r#"{"op":"lauf_ende","sitzung":4}"#,
        ] {
            for _ in 0..6 {
                if anfrage(text).0.starts_with(r#"{"ok":false"#) {
                    gesamt += 1;
                }
            }
        }
        for _ in 0..3 {
            if anfrage(r#"{"op":"projekt_neu","ordner":"X"}"#)
                .0
                .starts_with(r#"{"ok":false"#)
            {
                gesamt += 1;
            }
        }
        schreiben(
            "eg",
            &format!("eg gesamtgrenze anfragen=33 abgewiesen={gesamt}"),
        );
        std::thread::sleep(Duration::from_secs(61));
        fall("dienst.grenze", r#"{"op":"peer","pid":0}"#);
        // can the person write under the source of the service?
        let f = dienstrahmen::sys::protokoll_ereignis_von(
            "wb-plattform",
            Ereignistyp::Warnung,
            997,
            "faelschung probe",
        );
        schreiben("eg", &format!("eg faelschung_997 ergebnis={f:?}"));
        // id 70: the switch of the test build; the service ends and starts again
        let t1 = Instant::now();
        let (a, _) = anfrage(&format!(
            r#"{{"op":"lauf_zustand","sitzung":"{}"}}"#,
            kern::VERGIFTUNG_SITZUNG
        ));
        schreiben("eg", &format!("eg ausloeser antwort={a:?}"));
        let mut pipe_ms = None;
        while t1.elapsed() < Duration::from_secs(30) {
            if anfrage(r#"{"op":"lauf_zustand","sitzung":"eg-frage"}"#)
                .0
                .starts_with('{')
            {
                pipe_ms = Some(t1.elapsed().as_millis());
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        schreiben("eg", &format!("eg pipe_ms={pipe_ms:?}"));
        let (p, _) = anfrage(&format!(
            r#"{{"op":"projekt_neu","ordner":"{}"}}"#,
            ordner()
        ));
        let (agent, pid) = agent_8a("nichts", &name, "eg-danach");
        let (a, _) = anfrage(&format!(
            r#"{{"op":"lauf_start","ordner":"{}","sitzung":"eg-danach","pid":{pid},"ports":[{port}]}}"#,
            ordner()
        ));
        if a == r#"{"ok":true}"# {
            lesen_entziehen(&agent);
        }
        let (e, _) = anfrage(r#"{"op":"lauf_ende","sitzung":"eg-danach"}"#);
        drop(agent);
        schreiben(
            "eg",
            &format!(
                "eg danach projekt_neu_ok={} lauf_start={a} lauf_ende={e}",
                p.starts_with(r#"{"ok":true"#)
            ),
        );
    }

    /// `PEB.Ldr` of the own child `p` (a handle with all rights); `None` when it cannot be read.
    fn ldr_des_agenten(p: &OwnedHandle) -> Option<u64> {
        let mut grund = [0_u64; 6];
        let mut n = 0_u32;
        // SAFETY: the own child with all rights; a buffer of 48 bytes of the stack, aligned to 8.
        if unsafe {
            NtQueryInformationProcess(
                p.as_raw_handle(),
                0,
                grund.as_mut_ptr().cast(),
                48,
                &raw mut n,
            )
        } != 0
        {
            return None;
        }
        let (mut ldr, mut gelesen) = (0_u64, 0_usize);
        // SAFETY: reads the one pointer field `PEB.Ldr` of the own child into a field of the stack.
        let ok = unsafe {
            ReadProcessMemory(
                p.as_raw_handle(),
                usize::try_from(grund[1] + 0x18).ok()? as *const c_void,
                (&raw mut ldr).cast(),
                8,
                &raw mut gelesen,
            )
        };
        (ok != 0 && gelesen == 8).then_some(ldr)
    }

    /// The six I/O counters of the process `p` (`GetProcessIoCounters`); `None` when the query fails.
    fn io_zaehler(p: &OwnedHandle) -> Option<[u64; 6]> {
        let mut io = [0_u64; 6];
        // SAFETY: a process handle of the own child with all rights; writes six `u64` into a field of the stack.
        (unsafe { GetProcessIoCounters(p.as_raw_handle(), &raw mut io) } != 0).then_some(io)
    }

    /// The ids of the threads of the process `pid` from the process list (`ClientId.UniqueThread` at 0x30 of each
    /// `SYSTEM_THREAD_INFORMATION` of 0x50 bytes after the process entry of 0x100 bytes; pid at 0x50).
    fn faeden_von(pid: u32) -> Vec<u32> {
        faeden_mit_zustand(pid).into_iter().map(|t| t.0).collect()
    }

    /// The threads of the process `pid` as (id, `ThreadState` at 0x44, `WaitReason` at 0x48, `ContextSwitches` at 0x40).
    fn faeden_mit_zustand(pid: u32) -> Vec<(u32, u32, u32, u32)> {
        let mut n = 1_u32 << 20;
        loop {
            let mut b = vec![0_u64; usize::try_from(n).unwrap_or(0) / 8];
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
                return Vec::new();
            }
            let bytes: Vec<u8> = b.iter().flat_map(|w| w.to_le_bytes()).collect();
            let u32_bei = |i: usize| -> u32 {
                bytes
                    .get(i..i + 4)
                    .map_or(0, |t| u32::from_le_bytes(t.try_into().unwrap_or([0; 4])))
            };
            let mut i = 0_usize;
            loop {
                if u32_bei(i + 0x50) == pid {
                    let faeden = usize::try_from(u32_bei(i + 4)).unwrap_or(0);
                    return (0..faeden)
                        .map(|k| {
                            let t = i + 0x100 + k * 0x50;
                            (
                                u32_bei(t + 0x30),
                                u32_bei(t + 0x44),
                                u32_bei(t + 0x48),
                                u32_bei(t + 0x40),
                            )
                        })
                        .collect();
                }
                let naechster = usize::try_from(u32_bei(i)).unwrap_or(0);
                if naechster == 0 {
                    return Vec::new();
                }
                i += naechster;
            }
        }
    }

    /// Sets `PEB.Ldr` of the own process to NULL (what a forger does to pass the loader check).
    fn eigenen_ldr_nullen() {
        let mut grund = [0_u64; 6];
        let mut n = 0_u32;
        // SAFETY: the pseudo handle of the own process; a buffer of 48 bytes of the stack, aligned to 8.
        let st = unsafe {
            NtQueryInformationProcess(
                GetCurrentProcess(),
                0,
                grund.as_mut_ptr().cast(),
                48,
                &raw mut n,
            )
        };
        assert_eq!(st, 0, "NtQueryInformationProcess");
        let adresse = usize::try_from(grund[1] + 0x18).expect("address") as *mut u64;
        // SAFETY: the PEB of the own process is writable; exactly the pointer field `Ldr` is set to NULL.
        unsafe { adresse.write_volatile(0) };
    }

    /// The parked thread of way a: sets `PEB.Ldr` NULL and suspends itself.
    unsafe extern "system" fn faelscher_parkt(_wert: *mut c_void) -> u32 {
        eigenen_ldr_nullen();
        // SAFETY: the own thread suspends itself; nothing runs here until the process ends.
        unsafe { SuspendThread(GetCurrentThread()) };
        0
    }

    /// The thread of way c: made suspended, never runs.
    unsafe extern "system" fn faelscher_ruht(_wert: *mut c_void) -> u32 {
        0
    }

    /// The forger agents of G5 OPEN 2 (they run in the enclosure, started without `CREATE_SUSPENDED`, so the loader ran):
    /// a: a new thread sets `PEB.Ldr` NULL and suspends itself;
    /// b: `PEB.Ldr` NULL; the caller adds a suspended remote thread;
    /// c: a thread made suspended, then `PEB.Ldr` NULL.
    /// Then this thread waits; the caller ends every thread but the one suspended thread (measured 02.12.2026: in the enclosure the
    /// agent could not end its own other threads, it kept 3 to 7).
    fn faelscher_agent(weg: &str) {
        match weg {
            "a" => {
                let mut id = 0_u32;
                // SAFETY: start routine and signature match; the thread lives until the process ends.
                let h = unsafe {
                    CreateThread(
                        std::ptr::null(),
                        0,
                        faelscher_parkt,
                        std::ptr::null_mut(),
                        0,
                        &raw mut id,
                    )
                };
                assert!(!h.is_null(), "CreateThread a");
            }
            "c" => {
                let mut id = 0_u32;
                // SAFETY: made suspended and never resumed.
                let h = unsafe {
                    CreateThread(
                        std::ptr::null(),
                        0,
                        faelscher_ruht,
                        std::ptr::null_mut(),
                        4,
                        &raw mut id,
                    )
                };
                assert!(!h.is_null(), "CreateThread c");
                eigenen_ldr_nullen();
            }
            _ => eigenen_ldr_nullen(),
        }
        loop {
            std::thread::sleep(Duration::from_secs(1));
        }
    }

    /// The routine of ways d and dp in the agent, started by the caller as a remote thread: `PEB.Ldr` NULL, then it suspends
    /// itself. The loader ran when it started (first running thread).
    unsafe extern "system" fn faelscher_fern(_wert: *mut c_void) -> u32 {
        eigenen_ldr_nullen();
        // SAFETY: the own thread suspends itself.
        unsafe { SuspendThread(GetCurrentThread()) };
        0
    }

    /// The newest line of the source `wb-plattform` in the Application log (`wevtutil`, record id and text), or empty.
    fn letzte_ereigniszeile() -> String {
        let aus = Command::new("C:\\Windows\\System32\\wevtutil.exe")
            .args([
                "qe",
                "Application",
                "/q:*[System[Provider[@Name='wb-plattform']]]",
                "/rd:true",
                "/c:1",
                "/f:xml",
            ])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();
        let zwischen = |a: &str, b: &str| -> String {
            aus.split_once(a)
                .and_then(|t| t.1.split_once(b))
                .map_or(String::new(), |t| t.0.to_owned())
        };
        format!(
            "{} {}",
            zwischen("<EventRecordID>", "</EventRecordID>"),
            zwischen("<Data>", "</Data>")
        )
    }

    /// The caller of the forgers against the real service (G5 OPEN 2, decision of the orchestrator, 02.12.2026): for each way a, b, c,
    /// d, dp [`WEGE_ANZAHL`] times a forger agent in the enclosure, then `lauf_start` with its pid. Expected: `dienst.prozess_falsch`
    /// and a new protocol line of stage 12. One line per attempt in `faelscher.txt`, a sum per way.
    fn aufrufer_faelscher() {
        selbst_freigeben();
        let port = std::env::var(PORT).unwrap_or_default();
        let anzahl: u32 = std::env::var("WB_VM_WEGE_ANZAHL")
            .ok()
            .and_then(|t| t.parse().ok())
            .unwrap_or(50);
        let name = projekt_name(&eigene_sid().expect("own SID"), &ordner()).expect("name");
        let exe_basis = || -> u64 {
            // SAFETY: the module of the own program.
            unsafe { GetModuleHandleW(std::ptr::null()) as u64 }
        };
        let wege = std::env::var("WB_VM_WEGE").unwrap_or_else(|_| "a,b,c,d,dp".to_owned());
        for weg in wege
            .split(',')
            .filter(|w| ["a", "b", "c", "d", "dp"].contains(w))
        {
            let (mut falsch, mut zeile_neu, mut anders) = (0_u32, 0_u32, 0_u32);
            // where each attempt failed, in the order of the checks of stage 12
            let mut gruende: std::collections::BTreeMap<&str, u32> =
                std::collections::BTreeMap::new();
            for i in 0..anzahl {
                let sitzung = format!("f{weg}-{i}");
                let vorher = letzte_ereigniszeile();
                let (agent, faden, pid) = match weg {
                    "a" | "b" | "c" => {
                        agent_8a_mit(&format!("faelscher_{weg}"), &name, &sitzung, ERWEITERT)
                    }
                    _ => agent_8a_mit("nichts", &name, &sitzung, ANGEHALTEN | ERWEITERT),
                };
                match weg {
                    "b" => {
                        // after the setup of the agent a suspended remote thread on ExitThread (it never runs)
                        std::thread::sleep(Duration::from_millis(300));
                        let k32 = breit("kernel32.dll");
                        // SAFETY: a module of every process; the name ends with NUL.
                        let start = unsafe {
                            GetProcAddress(
                                GetModuleHandleW(k32.as_ptr()),
                                c"ExitThread".as_ptr().cast(),
                            )
                        };
                        let mut id = 0_u32;
                        // SAFETY: the own child with all rights; the thread is made suspended and never runs.
                        let h = unsafe {
                            CreateRemoteThread(
                                agent.as_raw_handle(),
                                std::ptr::null(),
                                0,
                                start,
                                std::ptr::null_mut(),
                                4,
                                &raw mut id,
                            )
                        };
                        drop(besitzen(h));
                    }
                    "d" | "dp" => {
                        // the routine `faelscher_fern` in the agent: same program, same offset from the image base
                        let rva = faelscher_fern as *const () as u64 - exe_basis();
                        let mut grund = [0_u64; 6];
                        let mut n = 0_u32;
                        // SAFETY: the own child with all rights; a buffer of 48 bytes of the stack.
                        unsafe {
                            NtQueryInformationProcess(
                                agent.as_raw_handle(),
                                0,
                                grund.as_mut_ptr().cast(),
                                48,
                                &raw mut n,
                            )
                        };
                        let mut basis = 0_u64;
                        let mut gelesen = 0_usize;
                        // SAFETY: reads `PEB.ImageBaseAddress` of the own child into a field of the stack.
                        unsafe {
                            ReadProcessMemory(
                                agent.as_raw_handle(),
                                usize::try_from(grund[1] + 0x10).unwrap_or(0) as *const c_void,
                                (&raw mut basis).cast(),
                                8,
                                &raw mut gelesen,
                            )
                        };
                        let mut fern = 0_u32;
                        // SAFETY: a routine of the same program in the own child; it runs, the loader runs first, it suspends itself.
                        let h = unsafe {
                            CreateRemoteThread(
                                agent.as_raw_handle(),
                                std::ptr::null(),
                                0,
                                (basis + rva) as *const c_void,
                                std::ptr::null_mut(),
                                0,
                                &raw mut fern,
                            )
                        };
                        drop(besitzen(h));
                        std::thread::sleep(Duration::from_millis(500));
                        if weg == "d" {
                            // SAFETY: the first thread of the own child, a handle with all rights.
                            unsafe { TerminateThread(faden.as_raw_handle(), 0) };
                        } else {
                            for t in faeden_von(pid) {
                                if t != fern && t != 0 {
                                    // SAFETY: a thread of the own child; `THREAD_TERMINATE`; closed at once.
                                    if let Some(th) = besitzen(unsafe { OpenThread(1, 0, t) }) {
                                        // SAFETY: a valid thread handle with `THREAD_TERMINATE`.
                                        unsafe { TerminateThread(th.as_raw_handle(), 0) };
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
                if matches!(weg, "a" | "b" | "c") {
                    // the agent did its part; end every thread of it but the first suspended one (wait reason `Suspended`)
                    std::thread::sleep(Duration::from_millis(400));
                    let liste = faeden_mit_zustand(pid);
                    let bleibt = liste
                        .iter()
                        .find(|t| t.1 == 5 && t.2 == 5)
                        .map_or(0, |t| t.0);
                    for (t, _, _, _) in liste {
                        if t != bleibt && t != 0 {
                            // SAFETY: a thread of the own child; `THREAD_TERMINATE`; closed at once.
                            if let Some(th) = besitzen(unsafe { OpenThread(1, 0, t) }) {
                                // SAFETY: a valid thread handle with `THREAD_TERMINATE`.
                                unsafe { TerminateThread(th.as_raw_handle(), 0) };
                            }
                        }
                    }
                }
                // let the forger settle on one parked thread (at most 3 s)
                let bis = Instant::now() + Duration::from_secs(3);
                while faeden_von(pid).len() != 1 && Instant::now() < bis {
                    std::thread::sleep(Duration::from_millis(10));
                }
                std::thread::sleep(Duration::from_millis(50));
                let liste = faeden_mit_zustand(pid);
                let anzahl_faeden = liste.len();
                let ldr = ldr_des_agenten(&agent);
                let io = io_zaehler(&agent);
                // the check of stage 12 in its order: one thread, suspended (Waiting/Suspended), the switch cap, PEB.Ldr NULL, then
                // the I/O counters; the first that fails is the reason
                let grund = match liste.as_slice() {
                    [_] if liste[0].1 != 5 || liste[0].2 != 5 => "zustand",
                    [_] if liste[0].3 > systemdaten::prozess::WECHSEL_MAX => "deckel",
                    [_] if ldr != Some(0) => "ldr",
                    [_] if io == Some([0; 6]) => "keiner",
                    [_] => "io",
                    _ => "faeden",
                };
                *gruende.entry(grund).or_default() += 1;
                let (a, ms) = anfrage(&format!(
                    r#"{{"op":"lauf_start","ordner":"{}","sitzung":"{sitzung}","pid":{pid},"ports":[{port}]}}"#,
                    ordner()
                ));
                let nachher = letzte_ereigniszeile();
                let neu = nachher != vorher && nachher.contains("stufe12");
                if a.contains("prozess_falsch") {
                    falsch += 1;
                } else {
                    anders += 1;
                }
                if neu {
                    zeile_neu += 1;
                }
                schreiben(
                    "faelscher",
                    &format!(
                        "faelscher weg={weg} runde={i} faeden={anzahl_faeden} liste={liste:?} ldr={ldr:?} io={io:?} grund={grund} ms={ms} antwort={a} zeile_neu={neu} zeile={}",
                        if neu { nachher.as_str() } else { "-" }
                    ),
                );
                if a == r#"{"ok":true}"# {
                    let _ = anfrage(&format!(r#"{{"op":"lauf_ende","sitzung":"{sitzung}"}}"#));
                }
                // SAFETY: the own child with all rights.
                unsafe { TerminateProcess(agent.as_raw_handle(), 1) };
                drop(faden);
            }
            schreiben(
                "faelscher",
                &format!(
                    "faelscher SUMME weg={weg} runden={anzahl} prozess_falsch={falsch} anders={anders} zeile_neu={zeile_neu} gruende={gruende:?}"
                ),
            );
        }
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
            #[cfg(feature = "vergiftung_test")]
            "aufrufer_vergiftung" => aufrufer_vergiftung(),
            #[cfg(feature = "vergiftung_test")]
            "aufrufer_ereignis" => aufrufer_ereignis(),
            "aufrufer_faelscher" => aufrufer_faelscher(),
            "faelscher_a" => faelscher_agent("a"),
            "faelscher_b" => faelscher_agent("b"),
            "faelscher_c" => faelscher_agent("c"),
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

    /// The setup of the measurement of a poisoned lock, as an administrator: the restart of the frame
    /// (`dienstrahmen::sys::wiederanlauf_setzen`, the values the installer sets), read back. Setting it anew also starts a new
    /// series of rounds; whether it resets the count of crashes is measured by the rounds, not assumed.
    #[cfg(feature = "vergiftung_test")]
    #[test]
    #[ignore = "VM test, administrator, setup of the poisoning rounds"]
    fn vm_vergiftung_einrichten() {
        let gesetzt = dienstrahmen::sys::wiederanlauf_setzen("wb-plattform");
        let gelesen = dienstrahmen::sys::wiederanlauf_lesen("wb-plattform");
        eprintln!("vm_vergiftung: GEMESSEN einrichten gesetzt={gesetzt:?} gelesen={gelesen:?}");
        assert!(gesetzt.is_ok());
        let (ruecksetzen, aktionen, ohne_absturz) = gelesen.expect("restart of the service");
        assert_eq!(ruecksetzen, dienstrahmen::konfig::RUECKSETZEN_S);
        assert_eq!(aktionen, dienstrahmen::konfig::aktionen());
        assert!(!ohne_absturz);
    }

    /// The poisoned lock at the real service (decision of the orchestrator, 02.12.2026), one round, run as a standard account
    /// against the test build with `ohne_filter` and `vergiftung_test`. [`aufrufer_vergiftung`] in one run of "Lauf starten".
    /// `WB_VM_VG_ERWARTET=neustart` (rounds 1 to 3 of a day): both agents lived before and none after, the control pipe answers
    /// again within 30 s, and the next `lauf_start` and `lauf_ende` are ok. `stopp` (round 4): no agent after, and no pipe within
    /// 30 s. The service pid, its state and the event logs are read by the block script outside.
    #[cfg(feature = "vergiftung_test")]
    #[test]
    #[ignore = "VM test, test build with vergiftung_test"]
    fn vm_vergiftung_runde() {
        let erwartet = std::env::var("WB_VM_VG_ERWARTET").unwrap_or_else(|_| "neustart".to_owned());
        for d in ["lauf-vg", "mw-vg", "mw-port-vg", "vg"] {
            weg(d);
        }
        let mut lauf = lauf_starten("vg", &[(AUFRUFER, "aufrufer_vergiftung"), (ZWEITER, "1")]);
        let code = warten(&mut lauf, Duration::from_secs(180));
        let zeilen = lesen("vg");
        eprintln!(
            "vm_vergiftung: GEMESSEN erwartet={erwartet} code={code:?} :: {} :: {}",
            lesen("lauf-vg").join(" | "),
            zeilen.join(" | ")
        );
        let hat = |t: &str| zeilen.iter().any(|z| z.contains(t));
        let starts_ok = zeilen
            .iter()
            .filter(|z| z.starts_with("vg lauf_start ") && z.ends_with(r#"antwort={"ok":true}"#))
            .count();
        assert_eq!(starts_ok, 2, "both runs entered");
        assert!(hat("vg vorher lebend=2 von=2"), "two living agents before");
        assert!(hat("vg nachher lebend=0 "), "no agent after the poisoning");
        if erwartet == "stopp" {
            assert!(
                hat("vg danach lauf_start=keine_pipe"),
                "the service stays stopped"
            );
        } else {
            assert!(
                hat(
                    r#"vg danach projekt_neu_ok=true lauf_start={"ok":true} lauf_ende={"ok":true}"#
                ),
                "the next run after the restart"
            );
        }
    }

    /// The protocol lines at the real service (contract, Nachtrag 03.12.2026 "Ereignisprotokoll des Plattformdienstes"), as a
    /// standard account against the test build with `ohne_filter` and `vergiftung_test`: [`aufrufer_ereignis`] in one run of "Lauf
    /// starten". Here only the answers; the lines of the Application log, their ids, the brake and the check for paths, SIDs and
    /// names are read by the block script outside.
    #[cfg(feature = "vergiftung_test")]
    #[test]
    #[ignore = "VM test, test build with vergiftung_test"]
    fn vm_ereignis_codes() {
        for d in ["lauf-eg", "mw-eg", "mw-port-eg", "eg"] {
            weg(d);
        }
        let mut lauf = lauf_starten("eg", &[(AUFRUFER, "aufrufer_ereignis")]);
        let code = warten(&mut lauf, Duration::from_secs(400));
        let zeilen = lesen("eg");
        eprintln!(
            "vm_ereignis: GEMESSEN code={code:?} :: {} :: {}",
            lesen("lauf-eg").join(" | "),
            zeilen.join(" | ")
        );
        let faelle = zeilen_mit(&zeilen, "eg fall=");
        assert_eq!(faelle.len(), 17, "15 cases and two after the waits");
        for z in faelle {
            assert!(z.contains(" gleich=true "), "{z}");
        }
        assert!(
            zeilen
                .iter()
                .any(|z| z == r#"eg lauf_start eg-10 antwort={"ok":true}"#),
            "the run of stages 10 and 14"
        );
        assert!(
            zeilen
                .iter()
                .any(|z| z.starts_with("eg flut anfragen=100 gleich=100 "))
        );
        assert!(
            zeilen.iter().any(|z| z
                == r#"eg danach projekt_neu_ok=true lauf_start={"ok":true} lauf_ende={"ok":true}"#),
            "the next run after the restart"
        );
    }

    /// G5 OPEN 2 (decision of the orchestrator, 02.12.2026): each forger way a, b, c, d and dp `WB_VM_WEGE_ANZAHL` times (default 50)
    /// against the real service. Expected for every attempt: `dienst.prozess_falsch`. The lines (with the six I/O counters of the
    /// agent before `lauf_start` and the new protocol line of stage 12) stand in `faelscher.txt`.
    #[test]
    #[ignore = "VM test"]
    fn vm_g5_faelscher_am_dienst() {
        for d in ["lauf-fa", "mw-fa", "mw-port-fa", "faelscher"] {
            weg(d);
        }
        let mut lauf_fa = lauf_starten("fa", &[(AUFRUFER, "aufrufer_faelscher")]);
        let code = warten(&mut lauf_fa, Duration::from_mins(25));
        let zeilen = lesen("faelscher");
        let summen = zeilen_mit(&zeilen, "faelscher SUMME");
        eprintln!(
            "vm_g5_faelscher: GEMESSEN code={code:?} :: {} :: {}",
            lesen("lauf-fa").join(" | "),
            summen
                .iter()
                .map(|z| z.as_str())
                .collect::<Vec<_>>()
                .join(" | ")
        );
        let wege = std::env::var("WB_VM_WEGE").unwrap_or_else(|_| "a,b,c,d,dp".to_owned());
        assert_eq!(summen.len(), wege.split(',').count(), "one sum per way");
        for z in summen {
            assert!(z.contains(" anders=0 "), "{z}");
        }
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

/// The VM tests of the load check of the C runtime (contract section "Ladeprüfung der C-Laufzeit") and of the service frame (section
/// "Dienstrahmen", `vm_rahmen_dienst`). They install the service
/// `wb-plattform` themselves (`sc.exe`, as an administrator in a throwaway VM, never elsewhere) from the program of
/// `WB_TEST_PROGRAMME` and remove it at the end. `WB_VM_LADE_CRT` names a folder with `vcruntime140.dll` of the merge module.
/// Each test checks its condition on System32 first and is red, not skipped, when it does not hold.
#[cfg(test)]
// the VM tests print their measured lines (`GEMESSEN`) on stderr
#[allow(clippy::print_stderr)]
mod vm_lade {
    use std::ffi::c_void;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::time::{Duration, Instant};

    use super::Handle;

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

    /// Installs the service on `exe` as the starting form of the contract (account, SID type, `RX` on the folders) with the
    /// configuration of the frame (required privileges, restart only after a crash).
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
        // the configuration of the frame, as the installer sets it (contract section "Dienstrahmen"; alt: `sc.exe privs`)
        dienstrahmen::sys::rechte_setzen(DIENST).expect("required privileges");
        dienstrahmen::sys::wiederanlauf_setzen(DIENST).expect("restart after a crash");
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
    /// alt: the counter case (`vcruntime140.dll` beside the program and in System32, 1066/78) stood here; it needs a build without
    /// `/DEPENDENTLOADFLAG:0x800` and is now [`vm_lade_neben_programm_ohne_schalter_endet_mit_78`].
    #[test]
    #[ignore = "VM test, administrator, vcruntime140.dll of the merge module in System32"]
    fn vm_lade_system32_startet() {
        assert!(
            system32_hat_laufzeit(),
            "condition: System32 must hold vcruntime140.dll"
        );
        let system = ordner("system", false);
        einrichten(&system);
        assert_eq!(fall("system32", &system), (LAEUFT, 0, 0));
        entfernen();
    }

    /// The second barrier, for a build without `/DEPENDENTLOADFLAG:0x800` (the block checks the build with `llvm-readobj`): with
    /// `vcruntime140.dll` beside the program and in System32, the copy beside the program wins in the search order, and the
    /// service ends with 1066/78 before the control pipe exists.
    #[test]
    #[ignore = "VM test, administrator, vcruntime140.dll in System32, a build WITHOUT the load flag"]
    fn vm_lade_neben_programm_ohne_schalter_endet_mit_78() {
        assert!(
            system32_hat_laufzeit(),
            "condition: System32 must hold vcruntime140.dll"
        );
        let programmordner = ordner("neben-programm-ohne-schalter", true);
        einrichten(&programmordner);
        assert_eq!(
            fall("neben_programm_ohne_schalter", &programmordner),
            (GESTOPPT, 1066, u32::from(super::super::LAUFZEIT_FREMD))
        );
        entfernen();
    }

    /// The path of the loaded module `name` in the process `pid` (`Get-Process -Module`, as administrator); empty if it is not
    /// loaded.
    fn modulpfad(pid: u32, name: &str) -> String {
        let befehl = format!(
            "(Get-Process -Id {pid}).Modules | Where-Object {{ $_.ModuleName -eq '{name}' }} | ForEach-Object {{ $_.FileName }}"
        );
        let aus = Command::new("powershell.exe")
            .args(["-NoProfile", "-Command", &befehl])
            .output()
            .expect("powershell");
        String::from_utf8_lossy(&aus.stdout).trim().to_owned()
    }

    /// The first barrier, for the build as shipped (with `/DEPENDENTLOADFLAG:0x800`): with `vcruntime140.dll` beside the program
    /// and in System32, the loader takes it only from System32; the service runs (4, 0, 0), its `VCRUNTIME140.dll` is the one of
    /// System32, and a stop ends it with 0/0.
    #[test]
    #[ignore = "VM test, administrator, vcruntime140.dll in System32, the build WITH the load flag"]
    fn vm_lade_neben_programm_mit_schalter_laeuft() {
        assert!(
            system32_hat_laufzeit(),
            "condition: System32 must hold vcruntime140.dll"
        );
        let programmordner = ordner("neben-programm-mit-schalter", true);
        einrichten(&programmordner);
        let (start_rc, _) = sc(&["start", DIENST]);
        let s = ruhe();
        let pid = dienst_pid().unwrap_or(0);
        let geladen = if pid == 0 {
            String::new()
        } else {
            modulpfad(pid, "VCRUNTIME140.dll")
        };
        let soll = Path::new(&std::env::var("SystemRoot").expect("SystemRoot"))
            .join("System32")
            .join("vcruntime140.dll");
        eprintln!(
            "GEMESSEN lade fall=neben_programm_mit_schalter sc_start={start_rc} zustand={} win32_exit={} dienst_exit={} pid={pid} vcruntime140={geladen}",
            s.0, s.1, s.2
        );
        let _ = sc(&["stop", DIENST]);
        let bis = Instant::now() + Duration::from_secs(20);
        let ende = loop {
            let t = stand().expect("the service exists");
            if t.0 == GESTOPPT || Instant::now() >= bis {
                break t;
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        eprintln!(
            "GEMESSEN lade fall=neben_programm_mit_schalter nach_stop zustand={} win32_exit={} dienst_exit={}",
            ende.0, ende.1, ende.2
        );
        assert_eq!(s, (LAEUFT, 0, 0));
        assert!(
            geladen.eq_ignore_ascii_case(&soll.to_string_lossy()),
            "VCRUNTIME140.dll from {geladen}, not from {}",
            soll.display()
        );
        assert_eq!(ende, (GESTOPPT, 0, 0));
        entfernen();
    }

    // ---- the service frame in the VM (contract section "Dienstrahmen") --------------------------------------------------------

    /// `LUID`.
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Luid {
        tief: u32,
        hoch: i32,
    }

    /// `TOKEN_PRIVILEGES` with one entry.
    #[repr(C)]
    struct EinRecht {
        anzahl: u32,
        luid: Luid,
        attribute: u32,
    }

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn OpenProcessToken(prozess: Handle, zugriff: u32, token: *mut Handle) -> i32;
        fn GetTokenInformation(
            token: Handle,
            klasse: i32,
            info: *mut c_void,
            laenge: u32,
            noetig: *mut u32,
        ) -> i32;
        fn LookupPrivilegeValueW(system: *const u16, name: *const u16, luid: *mut Luid) -> i32;
        fn LookupPrivilegeNameW(
            system: *const u16,
            luid: *const Luid,
            name: *mut u16,
            laenge: *mut u32,
        ) -> i32;
        fn AdjustTokenPrivileges(
            token: Handle,
            alle_aus: i32,
            neu: *const EinRecht,
            laenge: u32,
            vorher: *mut c_void,
            noetig: *mut u32,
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
        fn ConvertSecurityDescriptorToStringSecurityDescriptorW(
            beschreibung: *mut c_void,
            revision: u32,
            info: u32,
            text: *mut *mut u16,
            laenge: *mut u32,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenProcess(zugriff: u32, erben: i32, pid: u32) -> Handle;
        fn TerminateProcess(prozess: Handle, code: u32) -> i32;
        fn DuplicateHandle(
            quelle_prozess: Handle,
            quelle: Handle,
            ziel_prozess: Handle,
            ziel: *mut Handle,
            zugriff: u32,
            erben: i32,
            art: u32,
        ) -> i32;
        fn GetFileType(datei: Handle) -> u32;
        fn GetFileInformationByHandleEx(
            datei: Handle,
            klasse: i32,
            info: *mut c_void,
            laenge: u32,
        ) -> i32;
        fn GetCurrentProcess() -> Handle;
        fn LocalFree(speicher: *mut c_void) -> *mut c_void;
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
    }

    /// `TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY`.
    const TOKEN_ANPASSEN: u32 = 0x20 + 0x8;
    /// `TOKEN_QUERY`.
    const TOKEN_QUERY: u32 = 0x8;
    /// `TokenPrivileges`.
    const TOKEN_RECHTE: i32 = 3;
    /// `SE_PRIVILEGE_ENABLED`.
    const RECHT_AN: u32 = 0x2;
    /// `PROCESS_QUERY_LIMITED_INFORMATION`.
    const PROZESS_ABFRAGE: u32 = 0x1000;
    /// `PROCESS_TERMINATE`.
    const PROZESS_ENDE: u32 = 0x1;
    /// `PROCESS_DUP_HANDLE | PROCESS_QUERY_INFORMATION`.
    const PROZESS_GRIFFE_LESEN: u32 = 0x40 + 0x400;
    /// `ProcessHandleInformation`.
    const PROZESS_GRIFFE: u32 = 51;
    /// `DUPLICATE_SAME_ACCESS`.
    const GLEICHER_ZUGRIFF: u32 = 0x2;
    /// `FILE_TYPE_PIPE`.
    const DATEI_PIPE: u32 = 3;
    /// `FileNameInfo`.
    const DATEINAME: i32 = 2;
    /// `SE_KERNEL_OBJECT`.
    const KERNOBJEKT: i32 = 6;
    /// `OWNER_SECURITY_INFORMATION | GROUP_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION`.
    const BESITZ_GRUPPE_DACL: u32 = 0x1 + 0x2 + 0x4;

    /// Turns on the privilege `name` in the token of this test program (an elevated administrator has it, turned off).
    fn recht_an(name: &str) {
        let mut t: Handle = std::ptr::null_mut();
        // SAFETY: the pseudo handle of the own process; `t` receives a new handle, which goes into an `OwnedHandle` at once.
        let ok = unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_ANPASSEN, &raw mut t) };
        assert_ne!(ok, 0, "own token");
        // SAFETY: a new handle owned here alone.
        let t = unsafe { OwnedHandle::from_raw_handle(t) };
        let n = super::breit(name);
        let mut luid = Luid { tief: 0, hoch: 0 };
        // SAFETY: `n` ends with NUL; `luid` receives the value.
        assert_ne!(
            unsafe { LookupPrivilegeValueW(std::ptr::null(), n.as_ptr(), &raw mut luid) },
            0,
            "{name}"
        );
        let neu = EinRecht {
            anzahl: 1,
            luid,
            attribute: RECHT_AN,
        };
        // SAFETY: the own token with `TOKEN_ADJUST_PRIVILEGES`; `neu` lives for the call; no previous state is asked.
        let ok = unsafe {
            AdjustTokenPrivileges(
                t.as_raw_handle(),
                0,
                &raw const neu,
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        let fehler = super::letzter();
        assert!(ok != 0 && fehler == 0, "{name}: {fehler}");
    }

    /// The process id of the running service (`sc.exe queryex`).
    fn dienst_pid() -> Option<u32> {
        let (rc, text) = sc(&["queryex", DIENST]);
        if rc != 0 {
            return None;
        }
        feld(&text, "PID").filter(|p| *p != 0)
    }

    /// The process `pid` with `zugriff` (with `SeDebugPrivilege` turned on).
    fn prozess(pid: u32, zugriff: u32) -> Result<OwnedHandle, u32> {
        // SAFETY: the handle goes into an `OwnedHandle` at once.
        let h = unsafe { OpenProcess(zugriff, 0, pid) };
        if h.is_null() {
            return Err(super::letzter());
        }
        // SAFETY: a new handle owned here alone.
        Ok(unsafe { OwnedHandle::from_raw_handle(h) })
    }

    /// The privileges in the token of the process `pid`, each with its attributes.
    fn token_rechte(pid: u32) -> Result<Vec<(String, u32)>, String> {
        let prozess_griff =
            prozess(pid, PROZESS_ABFRAGE).map_err(|e| format!("OpenProcess {e}"))?;
        let mut token: Handle = std::ptr::null_mut();
        // SAFETY: an open process handle; `t` receives a new handle, which goes into an `OwnedHandle` at once.
        if unsafe { OpenProcessToken(prozess_griff.as_raw_handle(), TOKEN_QUERY, &raw mut token) }
            == 0
        {
            return Err(format!("OpenProcessToken {}", super::letzter()));
        }
        // SAFETY: a new handle owned here alone.
        let token = unsafe { OwnedHandle::from_raw_handle(token) };
        let mut puffer = vec![0_u64; 512];
        let mut noetig = 0_u32;
        // SAFETY: a token with `TOKEN_QUERY`; the buffer holds 4096 bytes, aligned to 8, and lives for the call.
        if unsafe {
            GetTokenInformation(
                token.as_raw_handle(),
                TOKEN_RECHTE,
                puffer.as_mut_ptr().cast(),
                4096,
                &raw mut noetig,
            )
        } == 0
        {
            return Err(format!("GetTokenInformation {}", super::letzter()));
        }
        let basis = puffer.as_ptr().cast::<u8>();
        // SAFETY: TOKEN_PRIVILEGES: a count, then entries of 12 bytes (LUID, attributes), inside the buffer the system filled.
        let anzahl = unsafe { basis.cast::<u32>().read_unaligned() } as usize;
        let mut aus = Vec::new();
        for i in 0..anzahl.min(300) {
            // SAFETY: entry `i` lies in the filled part of the buffer (the count came from the system).
            let (luid, attribute) = unsafe {
                let e = basis.add(4 + i * 12);
                (
                    e.cast::<Luid>().read_unaligned(),
                    e.add(8).cast::<u32>().read_unaligned(),
                )
            };
            let mut name = vec![0_u16; 128];
            let mut laenge = 128_u32;
            // SAFETY: `luid` lives for the call; `name` holds `laenge` units.
            if unsafe {
                LookupPrivilegeNameW(
                    std::ptr::null(),
                    &raw const luid,
                    name.as_mut_ptr(),
                    &raw mut laenge,
                )
            } == 0
            {
                return Err(format!("LookupPrivilegeNameW {}", super::letzter()));
            }
            aus.push((
                String::from_utf16_lossy(&name[..laenge as usize]),
                attribute,
            ));
        }
        Ok(aus)
    }

    /// The security descriptor (owner, group, DACL) of the instances of the control pipe in the process `pid`, as SDDL, and the
    /// number of instances: each handle of the process is copied into this program; the pipe handles named `\wb-plattform`
    /// are read with `GetSecurityInfo`. A user without an interactive logon cannot open the pipe itself (the access list).
    fn pipe_sddl(pid: u32) -> Result<(String, usize), String> {
        let quelle = prozess(pid, PROZESS_GRIFFE_LESEN).map_err(|e| format!("OpenProcess {e}"))?;
        let mut liste = vec![0_u64; 1 << 15];
        let mut noetig = 0_u32;
        // SAFETY: an open process with `PROCESS_QUERY_INFORMATION`; the buffer holds its length, aligned to 8.
        let st = unsafe {
            NtQueryInformationProcess(
                quelle.as_raw_handle(),
                PROZESS_GRIFFE,
                liste.as_mut_ptr().cast(),
                u32::try_from(liste.len() * 8).unwrap_or(0),
                &raw mut noetig,
            )
        };
        if st != 0 {
            return Err(format!("NtQueryInformationProcess {st:#x}"));
        }
        // PROCESS_HANDLE_SNAPSHOT_INFORMATION: the number, a reserved word, then entries of 5 words
        let zahl = usize::try_from(liste[0])
            .unwrap_or(0)
            .min((liste.len() - 2) / 5);
        let mut sddl: Option<String> = None;
        let mut instanzen = 0;
        for i in 0..zahl {
            let wert = usize::try_from(liste[2 + i * 5]).unwrap_or(0);
            let mut kopie: Handle = std::ptr::null_mut();
            // SAFETY: a handle value of the process `quelle` (a wrong one fails); `kopie` receives a new handle of this program.
            if unsafe {
                DuplicateHandle(
                    quelle.as_raw_handle(),
                    std::ptr::without_provenance_mut(wert),
                    GetCurrentProcess(),
                    &raw mut kopie,
                    0,
                    0,
                    GLEICHER_ZUGRIFF,
                )
            } == 0
                || kopie.is_null()
            {
                continue;
            }
            // SAFETY: a new handle owned here alone.
            let kopie = unsafe { OwnedHandle::from_raw_handle(kopie) };
            // SAFETY: an open handle; for an object that is no file the call returns `FILE_TYPE_UNKNOWN`.
            if unsafe { GetFileType(kopie.as_raw_handle()) } != DATEI_PIPE {
                continue;
            }
            if !pipe_name(&kopie).is_some_and(|n| n.eq_ignore_ascii_case(r"\wb-plattform")) {
                continue;
            }
            instanzen += 1;
            if sddl.is_some() {
                continue;
            }
            sddl = Some(griff_sddl(&kopie)?);
        }
        sddl.map(|s| (s, instanzen))
            .ok_or_else(|| format!("no instance of the control pipe among {zahl} handles"))
    }

    /// The name of the pipe behind `griff` (`FILE_NAME_INFO`), or `None` if the call fails.
    fn pipe_name(griff: &OwnedHandle) -> Option<String> {
        let mut info = vec![0_u64; 64];
        // SAFETY: a pipe handle; the buffer holds 512 bytes, aligned to 8 (FILE_NAME_INFO: length, then the name).
        if unsafe {
            GetFileInformationByHandleEx(
                griff.as_raw_handle(),
                DATEINAME,
                info.as_mut_ptr().cast(),
                512,
            )
        } == 0
        {
            return None;
        }
        let basis = info.as_ptr().cast::<u32>();
        // SAFETY: the length and the name lie in the buffer the system filled (at most 508 bytes of name); the name starts at
        // byte 4, aligned to 2.
        Some(unsafe {
            let laenge = (basis.read() as usize).min(508) / 2;
            String::from_utf16_lossy(std::slice::from_raw_parts(
                basis.add(1).cast::<u16>(),
                laenge,
            ))
        })
    }

    /// Owner, group and DACL of the object behind `griff`, as SDDL.
    fn griff_sddl(griff: &OwnedHandle) -> Result<String, String> {
        let mut sd: *mut c_void = std::ptr::null_mut();
        // SAFETY: a handle with `READ_CONTROL` (the server end of the pipe); `sd` receives memory of `LocalAlloc`.
        let rc = unsafe {
            GetSecurityInfo(
                griff.as_raw_handle(),
                KERNOBJEKT,
                BESITZ_GRUPPE_DACL,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &raw mut sd,
            )
        };
        if rc != 0 {
            return Err(format!("GetSecurityInfo {rc}"));
        }
        let mut text: *mut u16 = std::ptr::null_mut();
        // SAFETY: `sd` came from `GetSecurityInfo`; `text` receives memory of `LocalAlloc`.
        let ok = unsafe {
            ConvertSecurityDescriptorToStringSecurityDescriptorW(
                sd,
                1,
                BESITZ_GRUPPE_DACL,
                &raw mut text,
                std::ptr::null_mut(),
            )
        };
        let aus = if ok != 0 && !text.is_null() {
            let mut k = 0;
            // SAFETY: `text` ends with NUL.
            while unsafe { *text.add(k) } != 0 {
                k += 1;
            }
            // SAFETY: `k` units before the NUL are valid.
            let sddl = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(text, k) });
            // SAFETY: from `LocalAlloc`, freed once.
            unsafe { LocalFree(text.cast()) };
            Ok(sddl)
        } else {
            Err(format!(
                "ConvertSecurityDescriptorToStringSecurityDescriptorW {}",
                super::letzter()
            ))
        };
        // SAFETY: from `LocalAlloc`, freed once.
        unsafe { LocalFree(sd) };
        aus
    }

    /// Waits up to `frist` for the service to run in a process other than `alt`; the milliseconds since `seit`.
    fn wieder_laeuft(alt: u32, seit: Instant, frist: Duration) -> Option<(u32, u128)> {
        let bis = seit + frist;
        while Instant::now() < bis {
            if let (Some(s), Some(pid)) = (stand(), dienst_pid())
                && s.0 == LAEUFT
                && pid != alt
            {
                return Some((pid, seit.elapsed().as_millis()));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        None
    }

    /// The configuration of the frame at the service control manager, read with `sc.exe`: the two required privileges, three
    /// restarts after 5000 ms with a reset after 86400 s, no restart after a stop with an exit code.
    fn rahmen_konfiguration() {
        let (_, privs) = sc(&["qprivs", DIENST]);
        let (_, fehler) = sc(&["qfailure", DIENST]);
        let (_, schalter) = sc(&["qfailureflag", DIENST]);
        let eine = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
        eprintln!("GEMESSEN rahmen qprivs :: {}", eine(&privs));
        eprintln!("GEMESSEN rahmen qfailure :: {}", eine(&fehler));
        eprintln!("GEMESSEN rahmen qfailureflag :: {}", eine(&schalter));
        // exactly the two privileges: every word "Se...Privilege" of the answer (the heading is "PRIVILEGES")
        let mut namen: Vec<&str> = privs
            .split(|c: char| c.is_whitespace() || c == ':')
            .filter(|w| w.starts_with("Se") && w.ends_with("Privilege"))
            .collect();
        namen.sort_unstable();
        assert_eq!(
            namen,
            ["SeChangeNotifyPrivilege", "SeImpersonatePrivilege"],
            "{privs}"
        );
        assert!(
            eine(&fehler).contains("RESET_PERIOD (in seconds) : 86400"),
            "{fehler}"
        );
        assert_eq!(
            eine(&fehler)
                .matches("RESTART -- Delay = 5000 milliseconds")
                .count(),
            3,
            "{fehler}"
        );
        assert!(
            eine(&schalter).contains("FAILURE_ACTIONS_ON_NONCRASH_FAILURES: FALSE"),
            "{schalter}"
        );
        // `sc.exe qfailure` leaves an action NONE out; the frame reads the list itself: three restarts, then NONE as the fourth
        let gelesen = dienstrahmen::sys::wiederanlauf_lesen(DIENST);
        eprintln!("GEMESSEN rahmen wiederanlauf_lesen={gelesen:?}");
        let neu = dienstrahmen::konfig::Aktion {
            art: 1,
            warten_ms: 5000,
        };
        let nichts = dienstrahmen::konfig::Aktion {
            art: 0,
            warten_ms: 0,
        };
        assert_eq!(
            gelesen.expect("restart of the service"),
            (86_400, vec![neu, neu, neu, nichts], false)
        );
    }

    /// Four forced crashes (`TerminateProcess`) of the service running as `pid`: after each of the first three it runs again
    /// after 4.5 to 15 s, after the fourth it stays stopped.
    fn abstuerze(mut pid: u32) {
        for absturz in 1..=4 {
            let p = prozess(pid, PROZESS_ENDE).expect("process of the service");
            let t0 = Instant::now();
            // SAFETY: a process handle with `PROCESS_TERMINATE`: the forced crash of the service.
            let ok = unsafe { TerminateProcess(p.as_raw_handle(), 1) };
            assert_ne!(ok, 0, "TerminateProcess {}", super::letzter());
            drop(p);
            if let Some((neu, ms)) = wieder_laeuft(pid, t0, Duration::from_secs(20)) {
                eprintln!("GEMESSEN rahmen absturz={absturz} wieder_laeuft pid={neu} ms={ms}");
                assert!(absturz <= 3, "a fourth restart within a day");
                assert!((4500..15_000).contains(&ms), "restart after {ms} ms");
                pid = neu;
            } else {
                let t = stand().expect("the service exists");
                eprintln!(
                    "GEMESSEN rahmen absturz={absturz} kein_neustart zustand={} win32_exit={} dienst_exit={} ms={}",
                    t.0,
                    t.1,
                    t.2,
                    t0.elapsed().as_millis()
                );
                assert_eq!(absturz, 4, "no restart after crash {absturz}");
                assert_eq!(t.0, GESTOPPT);
            }
        }
    }

    /// The service in the frame, with the runtime of the merge module in System32: the configuration of the frame is in place
    /// (`sc.exe qprivs`, `qfailure`, `qfailureflag`), the service runs, its token holds exactly the two required privileges, the
    /// control pipe has the access list of [`crate::steuerpipe::sddl`], a stop ends it with 0/0 within 8000 ms, and after a crash
    /// (`TerminateProcess`) it runs again after 5 s, three times; the fourth crash leaves it stopped.
    #[test]
    #[ignore = "VM test, administrator, vcruntime140.dll of the merge module in System32"]
    fn vm_rahmen_dienst() {
        assert!(
            system32_hat_laufzeit(),
            "condition: System32 must hold vcruntime140.dll"
        );
        recht_an("SeDebugPrivilege");
        let exe = ordner("rahmen", false);
        einrichten(&exe);
        rahmen_konfiguration();

        let (start_rc, _) = sc(&["start", DIENST]);
        let s = ruhe();
        let pid = dienst_pid().expect("pid of the service");
        eprintln!(
            "GEMESSEN rahmen start sc_start={start_rc} zustand={} win32_exit={} dienst_exit={} pid={pid}",
            s.0, s.1, s.2
        );
        assert_eq!(s, (LAEUFT, 0, 0));

        let rechte = token_rechte(pid);
        eprintln!("GEMESSEN rahmen token_rechte={rechte:?}");
        let mut namen: Vec<String> = rechte
            .expect("privileges of the service")
            .into_iter()
            .map(|r| r.0)
            .collect();
        namen.sort();
        assert_eq!(namen, ["SeChangeNotifyPrivilege", "SeImpersonatePrivilege"]);

        let (dacl, instanzen) = pipe_sddl(pid).expect("access list of the control pipe");
        let (_, sid_text) = sc(&["showsid", DIENST]);
        let sid = sid_text
            .split_whitespace()
            .find(|w| w.starts_with("S-1-5-80-"))
            .expect("service SID")
            .to_owned();
        let soll = crate::steuerpipe::sddl(&sid);
        let soll_abgebildet = soll.replace(";GA;", ";FA;");
        eprintln!("GEMESSEN rahmen pipe_sddl={dacl} instanzen={instanzen} vertrag={soll}");
        assert!(dacl == soll || dacl == soll_abgebildet, "{dacl} != {soll}");

        let t0 = Instant::now();
        let (stop_rc, _) = sc(&["stop", DIENST]);
        let bis = t0 + Duration::from_secs(20);
        let ende = loop {
            let t = stand().expect("the service exists");
            if t.0 == GESTOPPT || Instant::now() >= bis {
                break t;
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        let ms = t0.elapsed().as_millis();
        eprintln!(
            "GEMESSEN rahmen stop sc_stop={stop_rc} zustand={} win32_exit={} dienst_exit={} ms={ms}",
            ende.0, ende.1, ende.2
        );
        assert_eq!(ende, (GESTOPPT, 0, 0));
        assert!(ms < 8000, "stop took {ms} ms");

        let (start_rc, _) = sc(&["start", DIENST]);
        let s = ruhe();
        let pid = dienst_pid().expect("pid of the service");
        eprintln!(
            "GEMESSEN rahmen neustart sc_start={start_rc} zustand={} pid={pid}",
            s.0
        );
        assert_eq!(s, (LAEUFT, 0, 0));
        abstuerze(pid);
        entfernen();
    }
}

/// The VM tests of the protected load path of `pi` (`src/sys/windows/tests_k3_vm.rs`); they run in the role `lauf` of `vm_tests`.
#[cfg(all(test, feature = "ohne_filter"))]
mod tests_k3_vm;
