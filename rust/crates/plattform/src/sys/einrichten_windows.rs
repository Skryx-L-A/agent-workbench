//! Windows: the system part of the setup by the installer ([`crate::einrichten`]; contract windows-einschluss, addendum
//! "Einrichtung durch den Installer"). Every `unsafe` of the setup stands here; every block names what it relies on. The values
//! of the declarations are those of the Windows SDK (`winbase.h`, `winnt.h`, `winerror.h`, `winsvc.h`, `sddl.h`, `aclapi.h`,
//! `fwpmu.h`, `fwpmtypes.h`).
//!
//! Rules of the module: every handle goes into an owner at once (`File`, [`Steuergriff`], [`Engine`]); every memory of the system
//! is freed in the function that got it (`LocalFree`, `FwpmFreeMemory0`), a descriptor made from SDDL by [`Deskriptor`] when it
//! drops. A list is never set after the creation of a folder or file: it is given to `CreateDirectoryW` and `CreateFileW`.

use std::ffi::c_void;
use std::fs::{File, OpenOptions};
use std::io::{self, Write as _};
use std::os::windows::ffi::OsStrExt as _;
use std::os::windows::fs::{MetadataExt as _, OpenOptionsExt as _};
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use winsys::{Art, Fehler, Sid};

use crate::einrichten::{self, Ende, Entfernt, Modus, Objekt, Rahmen, System};
use crate::ladepfad;

type Handle = *mut c_void;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateDirectoryW(name: *const u16, sicherheit: *const Sicherheit) -> i32;
    fn CreateFileW(
        name: *const u16,
        zugriff: u32,
        teilen: u32,
        sicherheit: *const c_void,
        art: u32,
        merkmale: u32,
        vorlage: Handle,
    ) -> Handle;
    fn SetFileInformationByHandle(
        datei: Handle,
        klasse: i32,
        info: *const c_void,
        laenge: u32,
    ) -> i32;
    fn GetSystemDirectoryW(puffer: *mut u16, laenge: u32) -> u32;
    fn K32EnumProcessModules(
        prozess: Handle,
        module: *mut Handle,
        groesse: u32,
        noetig: *mut u32,
    ) -> i32;
    fn GetModuleFileNameW(modul: Handle, puffer: *mut u16, laenge: u32) -> u32;
    fn GetCurrentProcess() -> Handle;
    fn LocalFree(speicher: *mut c_void) -> *mut c_void;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn ConvertStringSecurityDescriptorToSecurityDescriptorW(
        text: *const u16,
        fassung: u32,
        sd: *mut *mut c_void,
        laenge: *mut u32,
    ) -> i32;
    // the signatures of this function, `CreateFileW` and `GetSecurityInfo` are those of `windows.rs` (one signature per crate)
    fn ConvertSecurityDescriptorToStringSecurityDescriptorW(
        sd: *mut c_void,
        fassung: u32,
        teile: u32,
        text: *mut *mut u16,
        laenge: *mut u32,
    ) -> i32;
    fn GetSecurityInfo(
        griff: Handle,
        art: i32,
        teile: u32,
        besitzer: *mut *mut c_void,
        gruppe: *mut *mut c_void,
        dacl: *mut *mut c_void,
        sacl: *mut *mut c_void,
        sd: *mut *mut c_void,
    ) -> u32;
    fn GetSecurityDescriptorDacl(
        sd: *const c_void,
        vorhanden: *mut i32,
        dacl: *mut *mut c_void,
        vorgabe: *mut i32,
    ) -> i32;
    fn OpenSCManagerW(rechner: *const u16, datenbank: *const u16, zugriff: u32) -> Handle;
    fn OpenServiceW(verwaltung: Handle, name: *const u16, zugriff: u32) -> Handle;
    fn CloseServiceHandle(griff: Handle) -> i32;
    fn ChangeServiceConfig2W(dienst: Handle, stufe: u32, info: *const c_void) -> i32;
    fn QueryServiceConfig2W(
        dienst: Handle,
        stufe: u32,
        puffer: *mut u8,
        laenge: u32,
        noetig: *mut u32,
    ) -> i32;
    fn RegisterEventSourceW(rechner: *const u16, quelle: *const u16) -> Handle;
    fn ReportEventW(
        quelle: Handle,
        art: u16,
        gruppe: u16,
        kennung: u32,
        nutzer: *const c_void,
        texte: u16,
        daten: u32,
        text: *const *const u16,
        roh: *const c_void,
    ) -> i32;
    fn DeregisterEventSource(quelle: Handle) -> i32;
}

// The filter engine (`fwpuclnt.dll` in System32). `raw-dylib`, as `kernelbase` in `windows.rs`: no import library is needed.
#[link(name = "fwpuclnt", kind = "raw-dylib")]
unsafe extern "system" {
    fn FwpmEngineOpen0(
        server: *const u16,
        authn: u32,
        identitaet: *const c_void,
        sitzung: *const c_void,
        engine: *mut Handle,
    ) -> u32;
    fn FwpmEngineClose0(engine: Handle) -> u32;
    fn FwpmFreeMemory0(speicher: *mut *mut c_void);
    fn FwpmEngineGetSecurityInfo0(
        engine: Handle,
        teile: u32,
        besitzer: *mut *mut c_void,
        gruppe: *mut *mut c_void,
        dacl: *mut *mut c_void,
        sacl: *mut *mut c_void,
        sd: *mut *mut c_void,
    ) -> u32;
    fn FwpmEngineSetSecurityInfo0(
        engine: Handle,
        teile: u32,
        besitzer: *const c_void,
        gruppe: *const c_void,
        dacl: *const c_void,
        sacl: *const c_void,
    ) -> u32;
    fn FwpmSubLayerGetSecurityInfoByKey0(
        engine: Handle,
        schluessel: *const Guid,
        teile: u32,
        besitzer: *mut *mut c_void,
        gruppe: *mut *mut c_void,
        dacl: *mut *mut c_void,
        sacl: *mut *mut c_void,
        sd: *mut *mut c_void,
    ) -> u32;
    fn FwpmSubLayerSetSecurityInfoByKey0(
        engine: Handle,
        schluessel: *const Guid,
        teile: u32,
        besitzer: *const c_void,
        gruppe: *const c_void,
        dacl: *const c_void,
        sacl: *const c_void,
    ) -> u32;
    fn FwpmFilterGetSecurityInfoByKey0(
        engine: Handle,
        schluessel: *const Guid,
        teile: u32,
        besitzer: *mut *mut c_void,
        gruppe: *mut *mut c_void,
        dacl: *mut *mut c_void,
        sacl: *mut *mut c_void,
        sd: *mut *mut c_void,
    ) -> u32;
    fn FwpmFilterSetSecurityInfoByKey0(
        engine: Handle,
        schluessel: *const Guid,
        teile: u32,
        besitzer: *const c_void,
        gruppe: *const c_void,
        dacl: *const c_void,
        sacl: *const c_void,
    ) -> u32;
    fn FwpmLayerGetSecurityInfoByKey0(
        engine: Handle,
        schluessel: *const Guid,
        teile: u32,
        besitzer: *mut *mut c_void,
        gruppe: *mut *mut c_void,
        dacl: *mut *mut c_void,
        sacl: *mut *mut c_void,
        sd: *mut *mut c_void,
    ) -> u32;
    fn FwpmLayerSetSecurityInfoByKey0(
        engine: Handle,
        schluessel: *const Guid,
        teile: u32,
        besitzer: *const c_void,
        gruppe: *const c_void,
        dacl: *const c_void,
        sacl: *const c_void,
    ) -> u32;
}

/// `SECURITY_ATTRIBUTES`.
#[repr(C)]
struct Sicherheit {
    laenge: u32,
    sd: *mut c_void,
    erben: i32,
}

/// `GUID`.
#[repr(C)]
struct Guid {
    d1: u32,
    d2: u16,
    d3: u16,
    d4: [u8; 8],
}

/// `SERVICE_SID_INFO`.
#[repr(C)]
struct SidInfo {
    art: u32,
}

/// `SERVICE_REQUIRED_PRIVILEGES_INFOW`.
#[repr(C)]
struct RechteInfo {
    liste: *mut u16,
}

/// `FWPM_LAYER_ALE_AUTH_CONNECT_V4` (a `static`, so that its address can be handed to the engine).
static SCHICHT_V4: Guid = Guid {
    d1: 0xc38d_57d1,
    d2: 0x05a7,
    d3: 0x4c33,
    d4: [0x90, 0x4f, 0x7f, 0xbc, 0xee, 0xe6, 0x0e, 0x82],
};
/// `FWPM_LAYER_ALE_AUTH_CONNECT_V6`.
static SCHICHT_V6: Guid = Guid {
    d1: 0x4a72_393b,
    d2: 0x319f,
    d3: 0x44bc,
    d4: [0x84, 0xc3, 0xba, 0x54, 0xdc, 0xb3, 0xb6, 0xb4],
};

/// `SDDL_REVISION_1`.
const SDDL_FASSUNG: u32 = 1;
/// `OWNER_SECURITY_INFORMATION`.
const BESITZER: u32 = 0x1;
/// `DACL_SECURITY_INFORMATION`.
const DACL: u32 = 0x4;
/// `SE_FILE_OBJECT`.
const DATEIOBJEKT: i32 = 1;
/// `RPC_C_AUTHN_WINNT`.
const AUTHN_WINNT: u32 = 10;
/// `SC_MANAGER_CONNECT`.
const SC_MANAGER_CONNECT: u32 = 0x1;
/// `SERVICE_QUERY_CONFIG`.
const SERVICE_QUERY_CONFIG: u32 = 0x1;
/// `SERVICE_CHANGE_CONFIG`.
const SERVICE_CHANGE_CONFIG: u32 = 0x2;
/// `SERVICE_CONFIG_SERVICE_SID_INFO`.
const SERVICE_CONFIG_SERVICE_SID_INFO: u32 = 5;
/// `SERVICE_CONFIG_REQUIRED_PRIVILEGES_INFO`.
const SERVICE_CONFIG_REQUIRED_PRIVILEGES_INFO: u32 =
    dienstrahmen::konfig::SERVICE_CONFIG_REQUIRED_PRIVILEGES_INFO;
/// `GENERIC_WRITE`.
const GENERIC_WRITE: u32 = 0x4000_0000;
/// `CREATE_NEW`.
const CREATE_NEW: u32 = 1;
/// `FILE_ATTRIBUTE_NORMAL`.
const FILE_ATTRIBUTE_NORMAL: u32 = 0x80;
/// `FILE_ATTRIBUTE_REPARSE_POINT`.
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
/// `FILE_FLAG_BACKUP_SEMANTICS`: opens a folder as well as a file.
const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
/// `FILE_FLAG_OPEN_REPARSE_POINT`: opens a reparse point itself, never its target.
const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
/// `FILE_SHARE_READ | FILE_SHARE_WRITE`: never `FILE_SHARE_DELETE`, so a held folder is not renamed or deleted.
const TEILEN_OHNE_LOESCHEN: u32 = 0x3;
/// `FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE`.
const TEILEN_ALLE: u32 = 0x7;
/// `DELETE`.
const LOESCHEN: u32 = 0x0001_0000;
/// `READ_CONTROL`.
const READ_CONTROL: u32 = 0x0002_0000;
/// `SYNCHRONIZE`.
const SYNCHRONIZE: u32 = 0x0010_0000;
/// `FILE_READ_ATTRIBUTES`.
const FILE_READ_ATTRIBUTES: u32 = 0x80;
/// `FILE_TRAVERSE`.
const FILE_TRAVERSE: u32 = 0x20;
/// `FileDispositionInfo` of `FILE_INFO_BY_HANDLE_CLASS`.
const LOESCHVERMERK: i32 = 4;
/// `ERROR_FILE_EXISTS`.
const ERROR_FILE_EXISTS: u32 = 80;
/// `ERROR_ALREADY_EXISTS`.
const ERROR_ALREADY_EXISTS: u32 = 183;
/// `ERROR_DIR_NOT_EMPTY`.
const ERROR_DIR_NOT_EMPTY: u32 = 145;
/// `EVENTLOG_ERROR_TYPE`.
const EREIGNIS_FEHLER: u16 = 0x1;
/// `EVENTLOG_INFORMATION_TYPE`.
const EREIGNIS_INFO: u16 = 0x4;
/// The longest path in UTF-16 units (`\\?\` paths up to 32767).
const PFAD_MAX: usize = 32_768;

fn letzter() -> u32 {
    io::Error::last_os_error()
        .raw_os_error()
        .map_or(0, i32::cast_unsigned)
}

/// An existing entry is [`Fehler::Besteht`]; every other code stays [`Fehler::Os`], also 2 and 3 for a missing entry, so that
/// line and event name them ([`einrichten::code_von`] makes them 71).
fn os(code: u32) -> Fehler {
    match code {
        ERROR_FILE_EXISTS | ERROR_ALREADY_EXISTS => Fehler::Besteht,
        c => Fehler::Os(c.cast_signed()),
    }
}

fn aus_io(e: &io::Error) -> Fehler {
    os(e.raw_os_error().map_or(0, i32::cast_unsigned))
}

/// `text` in UTF-16 with its NUL; a NUL inside is [`Fehler::Form`].
fn breit(text: &std::ffi::OsStr) -> Result<Vec<u16>, Fehler> {
    let mut v: Vec<u16> = text.encode_wide().collect();
    if v.contains(&0) {
        return Err(Fehler::Form);
    }
    v.push(0);
    Ok(v)
}

/// A security descriptor made from SDDL, freed with `LocalFree` when it drops.
struct Deskriptor(*mut c_void);

impl Deskriptor {
    fn aus(sddl: &str) -> Result<Self, Fehler> {
        let text = breit(std::ffi::OsStr::new(sddl))?;
        let mut sd: *mut c_void = std::ptr::null_mut();
        // SAFETY: `text` ends with NUL and lives for the call; `sd` receives memory of `LocalAlloc`, which `Drop` frees.
        let ok = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                text.as_ptr(),
                SDDL_FASSUNG,
                &raw mut sd,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 || sd.is_null() {
            return Err(os(letzter()));
        }
        Ok(Self(sd))
    }

    fn attribute(&self) -> Sicherheit {
        Sicherheit {
            laenge: u32::try_from(size_of::<Sicherheit>()).unwrap_or(0),
            sd: self.0,
            erben: 0,
        }
    }
}

impl Drop for Deskriptor {
    fn drop(&mut self) {
        // SAFETY: the memory came from `ConvertStringSecurityDescriptorToSecurityDescriptorW` and is freed once, here.
        unsafe { LocalFree(self.0) };
    }
}

/// The SDDL text of the parts `teile` of the descriptor `sd`.
///
/// # Safety
/// `sd` points to a valid security descriptor that lives for the call.
unsafe fn sddl_von(sd: *const c_void, teile: u32) -> Result<String, Fehler> {
    let mut text: *mut u16 = std::ptr::null_mut();
    let mut laenge = 0u32;
    // SAFETY: `sd` is valid (contract of the function); `text` receives memory of `LocalAlloc`, freed below.
    let ok = unsafe {
        ConvertSecurityDescriptorToStringSecurityDescriptorW(
            sd.cast_mut(),
            SDDL_FASSUNG,
            teile,
            &raw mut text,
            &raw mut laenge,
        )
    };
    if ok == 0 || text.is_null() {
        return Err(os(letzter()));
    }
    let n = usize::try_from(laenge).unwrap_or(0);
    // SAFETY: the call wrote `laenge` units at `text` (the length may count the NUL); the slice lives until `LocalFree`.
    let einheiten = unsafe { std::slice::from_raw_parts(text, n) };
    let ende = einheiten.iter().position(|&u| u == 0).unwrap_or(n);
    let aus = String::from_utf16(&einheiten[..ende]).map_err(|_| Fehler::Form);
    // SAFETY: the memory came from the call above and is freed once, here; `einheiten` is not used after this.
    unsafe { LocalFree(text.cast()) };
    aus
}

/// Owner and DACL of the open file or folder `griff` as SDDL. The handle needs `READ_CONTROL`.
fn sddl_von_griff(griff: &File) -> Result<String, Fehler> {
    let mut sd: *mut c_void = std::ptr::null_mut();
    // SAFETY: `griff` is open; only `sd` is asked for (memory of `LocalAlloc`, freed below), the four pointers into it stay null.
    let rc = unsafe {
        GetSecurityInfo(
            griff.as_raw_handle(),
            DATEIOBJEKT,
            BESITZER | DACL,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &raw mut sd,
        )
    };
    if rc != 0 || sd.is_null() {
        return Err(os(rc));
    }
    // SAFETY: `sd` is the descriptor the call above returned; it lives until `LocalFree` below.
    let aus = unsafe { sddl_von(sd, BESITZER | DACL) };
    // SAFETY: the memory came from `GetSecurityInfo` and is freed once, here.
    unsafe { LocalFree(sd) };
    aus
}

/// Opens the entry `pfad` without following a reparse point (it must be a folder that is no reparse point and is not
/// redirected), with the rights `zugriff` and without sharing deletion.
fn ordner_ohne_umweg(pfad: &Path, zugriff: u32) -> Result<File, Fehler> {
    let f = OpenOptions::new()
        .access_mode(zugriff)
        .share_mode(TEILEN_OHNE_LOESCHEN)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(pfad)
        .map_err(|e| aus_io(&e))?;
    let m = f.metadata().map_err(|e| aus_io(&e))?;
    if m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(Fehler::Umgelenkt);
    }
    if !m.is_dir() {
        return Err(Fehler::Art);
    }
    winsys::nicht_umgelenkt(pfad, &f)?;
    Ok(f)
}

/// A handle of the service control manager or of a service, closed with `CloseServiceHandle`.
struct Steuergriff(Handle);

impl Drop for Steuergriff {
    fn drop(&mut self) {
        // SAFETY: the handle came from `OpenSCManagerW` or `OpenServiceW` and is closed once, here.
        unsafe { CloseServiceHandle(self.0) };
    }
}

/// The service `name`, opened with `zugriff`, together with the service control manager it came from. A service that is not
/// installed is `Fehler::Os(1060)`.
fn dienst_oeffnen(name: &str, zugriff: u32) -> Result<(Steuergriff, Steuergriff), Fehler> {
    // SAFETY: the local machine and its active database (two null values); the handle goes into a `Steuergriff` at once.
    let verwaltung =
        unsafe { OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT) };
    if verwaltung.is_null() {
        return Err(os(letzter()));
    }
    let verwaltung = Steuergriff(verwaltung);
    let name = breit(std::ffi::OsStr::new(name))?;
    // SAFETY: an open handle of the service control manager; `name` ends with NUL; the handle goes into a `Steuergriff` at once.
    let dienst = unsafe { OpenServiceW(verwaltung.0, name.as_ptr(), zugriff) };
    if dienst.is_null() {
        return Err(os(letzter()));
    }
    Ok((verwaltung, Steuergriff(dienst)))
}

fn sid_typ_setzen(name: &str) -> Result<(), Fehler> {
    let (_verwaltung, dienst) = dienst_oeffnen(name, SERVICE_CHANGE_CONFIG)?;
    let info = SidInfo {
        art: einrichten::SID_UNBESCHRAENKT,
    };
    // SAFETY: a service handle with `SERVICE_CHANGE_CONFIG`; `info` is a SERVICE_SID_INFO and lives for the call.
    if unsafe {
        ChangeServiceConfig2W(
            dienst.0,
            SERVICE_CONFIG_SERVICE_SID_INFO,
            (&raw const info).cast(),
        )
    } == 0
    {
        return Err(os(letzter()));
    }
    Ok(())
}

fn sid_typ_lesen(dienst: &Steuergriff) -> Result<u32, Fehler> {
    let mut info = SidInfo { art: u32::MAX };
    let mut noetig = 0u32;
    // SAFETY: a service handle with `SERVICE_QUERY_CONFIG`; `info` is a SERVICE_SID_INFO of 4 bytes and lives for the call.
    if unsafe {
        QueryServiceConfig2W(
            dienst.0,
            SERVICE_CONFIG_SERVICE_SID_INFO,
            (&raw mut info).cast(),
            4,
            &raw mut noetig,
        )
    } == 0
    {
        return Err(os(letzter()));
    }
    Ok(info.art)
}

/// Sets the required privileges of the service `name` to `rechte` (`SERVICE_CONFIG_REQUIRED_PRIVILEGES_INFO`), as
/// `dienstrahmen::sys::rechte_setzen` does with the list of the frame; the list here is the one of the service
/// ([`einrichten::rechte_von`]).
fn rechte_setzen(name: &str, rechte: &[&str]) -> Result<(), Fehler> {
    let (_verwaltung, dienst) = dienst_oeffnen(name, SERVICE_CHANGE_CONFIG)?;
    let mut liste = dienstrahmen::konfig::mehrfachtext(rechte);
    let info = RechteInfo {
        liste: liste.as_mut_ptr(),
    };
    // SAFETY: a service handle with `SERVICE_CHANGE_CONFIG`; `info` and the list it points to (a `REG_MULTI_SZ` with its double
    // NUL) live for the call.
    if unsafe {
        ChangeServiceConfig2W(
            dienst.0,
            SERVICE_CONFIG_REQUIRED_PRIVILEGES_INFO,
            (&raw const info).cast(),
        )
    } == 0
    {
        return Err(os(letzter()));
    }
    Ok(())
}

fn rechte_lesen(dienst: &Steuergriff) -> Result<Vec<String>, Fehler> {
    let mut puffer = vec![0_u64; 1024];
    let bytes = puffer.len() * 8;
    let laenge = u32::try_from(bytes).unwrap_or(0);
    let mut noetig = 0u32;
    // SAFETY: a service handle with `SERVICE_QUERY_CONFIG`; the buffer is as long as `laenge` says, aligned to 8, and lives for
    // the call.
    if unsafe {
        QueryServiceConfig2W(
            dienst.0,
            SERVICE_CONFIG_REQUIRED_PRIVILEGES_INFO,
            puffer.as_mut_ptr().cast(),
            laenge,
            &raw mut noetig,
        )
    } == 0
    {
        return Err(os(letzter()));
    }
    // SAFETY: the call wrote a SERVICE_REQUIRED_PRIVILEGES_INFOW (one pointer) at the start of the buffer, which is aligned to 8.
    let liste = unsafe { puffer.as_ptr().cast::<*const u16>().read() };
    if liste.is_null() {
        return Ok(Vec::new());
    }
    // the list must lie in the buffer behind the structure (the call places it there)
    let anfang = puffer.as_ptr().addr();
    let ende = anfang + bytes;
    let von = liste.addr();
    if von < anfang + 8 || von >= ende || von % 2 != 0 {
        return Err(Fehler::Form);
    }
    // SAFETY: `(ende - von) / 2` units from `von` lie in `puffer` (checked above), which lives until the end of the function.
    let einheiten = unsafe { std::slice::from_raw_parts(liste, (ende - von) / 2) };
    einrichten::mehrfach_lesen(einheiten).ok_or(Fehler::Form)
}

/// A session of the filter engine, closed with `FwpmEngineClose0`.
struct Engine(Handle);

impl Drop for Engine {
    fn drop(&mut self) {
        // SAFETY: the handle came from `FwpmEngineOpen0` and is closed once, here.
        unsafe { FwpmEngineClose0(self.0) };
    }
}

/// The system part under Windows; it holds the level from [`System::ebene_halten`] and the session of the filter engine until
/// the end of the run.
#[derive(Default)]
struct WinEinrichtung {
    ebene: Option<File>,
    engine: Option<Engine>,
}

impl WinEinrichtung {
    fn engine(&mut self) -> Result<Handle, Fehler> {
        if let Some(e) = &self.engine {
            return Ok(e.0);
        }
        let mut h: Handle = std::ptr::null_mut();
        // SAFETY: the local engine (null server), Windows authentication, no identity and no session; the handle goes into an
        // `Engine` at once.
        let rc = unsafe {
            FwpmEngineOpen0(
                std::ptr::null(),
                AUTHN_WINNT,
                std::ptr::null(),
                std::ptr::null(),
                &raw mut h,
            )
        };
        if rc != 0 || h.is_null() {
            return Err(Fehler::Os(rc.cast_signed()));
        }
        self.engine = Some(Engine(h));
        Ok(h)
    }
}

fn abfrage(schritt: &'static str) -> ladepfad::Befund {
    ladepfad::Befund::Abfrage {
        schritt,
        code: letzter(),
    }
}

fn text(puffer: &[u16], n: u32, schritt: &'static str) -> Result<String, ladepfad::Befund> {
    let n = usize::try_from(n).unwrap_or(usize::MAX);
    puffer
        .get(..n)
        .and_then(|t| String::from_utf16(t).ok())
        .ok_or(ladepfad::Befund::Abfrage { schritt, code: 0 })
}

/// The final path of the file or folder `pfad` (`winsys::kanonisch` of a handle opened without access rights).
fn endpfad(pfad: &str) -> Result<String, ladepfad::Befund> {
    let f = OpenOptions::new()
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
        code: einrichten::endpfad_code(e),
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
        module.resize(anzahl + 16, std::ptr::null_mut());
    }
    let mut puffer = vec![0u16; PFAD_MAX];
    let laenge = u32::try_from(puffer.len()).unwrap_or(u32::MAX);
    module
        .into_iter()
        .map(|m| {
            // SAFETY: `m` is a module of this process from the list above (no module is unloaded during the setup, and an
            // unloaded one makes the call fail, which is red); `puffer` holds `laenge` units.
            let n = unsafe { GetModuleFileNameW(m, puffer.as_mut_ptr(), laenge) };
            if n == 0 || n >= laenge {
                return Err(abfrage("GetModuleFileNameW"));
            }
            text(&puffer, n, "GetModuleFileNameW")
        })
        .collect()
}

impl System for WinEinrichtung {
    fn nutzer_sid(&mut self) -> Result<String, Fehler> {
        dienstrahmen::sys::eigene_sid().map_err(|e| aus_io(&e))
    }

    /// The load check of the service (contract, addendum "Ladeprüfung der C-Laufzeit"), with the final paths through
    /// `winsys::kanonisch`.
    fn laufzeit(&mut self) -> Result<(), ladepfad::Befund> {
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

    fn programmdaten(&mut self) -> Result<PathBuf, Fehler> {
        winsys::programmdaten()
    }

    fn dienst_sid(&mut self, name: &str) -> Result<String, Fehler> {
        // the service is installed (1060 otherwise), then the SID of its virtual account
        dienst_oeffnen(name, SERVICE_QUERY_CONFIG)?;
        Ok(winsys::konto_sid(&format!(r"NT SERVICE\{name}"))?.text())
    }

    fn ordner_anlegen(&mut self, pfad: &Path, sddl: &str) -> Result<(), Fehler> {
        let d = Deskriptor::aus(sddl)?;
        let sa = d.attribute();
        let name = breit(pfad.as_os_str())?;
        // SAFETY: `name` ends with NUL; `sa` points to the descriptor of `d`; both live for the call. The folder gets the list
        // at its creation; an entry of that name (also a link or a junction) makes the call fail with 183.
        if unsafe { CreateDirectoryW(name.as_ptr(), &raw const sa) } == 0 {
            return Err(os(letzter()));
        }
        Ok(())
    }

    fn ebene_halten(&mut self, pfad: &Path) -> Result<String, Fehler> {
        let f = winsys::eltern_oeffnen(pfad)?;
        let sddl = sddl_von_griff(&f)?;
        self.ebene = Some(f);
        Ok(sddl)
    }

    fn ebene_pruefen(&mut self, pfad: &Path) -> Result<(), Fehler> {
        // the handle closes here: it does not share deletion, so `ordner_entfernen` could not open the level while it is held
        winsys::eltern_oeffnen(pfad).map(drop)
    }

    fn eintrag_da(&mut self, pfad: &Path) -> Result<bool, Fehler> {
        // `symlink_metadata` does not follow a link at the end; a link of that name exists as well
        match std::fs::symlink_metadata(pfad) {
            Ok(_) => Ok(true),
            Err(e) => match aus_io(&e) {
                Fehler::Os(einrichten::DATEI_FEHLT | einrichten::WEG_FEHLT) => Ok(false),
                f => Err(f),
            },
        }
    }

    fn ordner_lesen(&mut self, pfad: &Path) -> Result<String, Fehler> {
        let f = ordner_ohne_umweg(
            pfad,
            READ_CONTROL | FILE_READ_ATTRIBUTES | FILE_TRAVERSE | SYNCHRONIZE,
        )?;
        sddl_von_griff(&f)
    }

    fn datei_anlegen(&mut self, pfad: &Path, sddl: &str, inhalt: &[u8]) -> Result<bool, Fehler> {
        let d = Deskriptor::aus(sddl)?;
        let sa = d.attribute();
        let name = breit(pfad.as_os_str())?;
        // SAFETY: `name` ends with NUL; `sa` points to the descriptor of `d`; both live for the call. `CREATE_NEW` never opens
        // an existing entry (also no link); the handle goes into an `OwnedHandle` at once.
        let h = unsafe {
            CreateFileW(
                name.as_ptr(),
                GENERIC_WRITE,
                0,
                (&raw const sa).cast(),
                CREATE_NEW,
                FILE_ATTRIBUTE_NORMAL,
                std::ptr::null_mut(),
            )
        };
        if h.is_null() || h as isize == -1 {
            let code = letzter();
            return match code {
                ERROR_FILE_EXISTS | ERROR_ALREADY_EXISTS => Ok(false),
                c => Err(os(c)),
            };
        }
        // SAFETY: `h` is a valid handle that this function just got and owns alone.
        let mut f = File::from(unsafe { OwnedHandle::from_raw_handle(h) });
        f.write_all(inhalt).map_err(|e| aus_io(&e))?;
        f.sync_all().map_err(|e| aus_io(&e))?;
        Ok(true)
    }

    fn datei_lesen(&mut self, pfad: &Path, leser: &str) -> Result<String, Fehler> {
        let leser = Sid::aus_text(leser)?;
        let f = winsys::verwaltet_oeffnen(pfad, Art::Datei, &leser)?;
        sddl_von_griff(&f)
    }

    fn rahmen_setzen(&mut self, name: &str, rechte: &[&str]) -> Result<(), Fehler> {
        rechte_setzen(name, rechte)?;
        dienstrahmen::sys::wiederanlauf_setzen(name).map_err(|e| aus_io(&e))?;
        sid_typ_setzen(name)
    }

    fn rahmen_lesen(&mut self, name: &str) -> Result<Rahmen, Fehler> {
        let (ruecksetzen_s, aktionen, auch_ohne_absturz) =
            dienstrahmen::sys::wiederanlauf_lesen(name).map_err(|e| aus_io(&e))?;
        let (_verwaltung, dienst) = dienst_oeffnen(name, SERVICE_QUERY_CONFIG)?;
        Ok(Rahmen {
            rechte: rechte_lesen(&dienst)?,
            ruecksetzen_s,
            aktionen,
            auch_ohne_absturz,
            sid_typ: sid_typ_lesen(&dienst)?,
        })
    }

    fn filter_lesen(&mut self, objekt: Objekt) -> Result<String, Fehler> {
        let e = self.engine()?;
        let mut sd: *mut c_void = std::ptr::null_mut();
        let mut dacl: *mut c_void = std::ptr::null_mut();
        let (o, g, s) = (
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        );
        // SAFETY: an open session of the engine; the key of a container is null, the key of a layer a GUID constant; `dacl` and
        // `sd` receive memory of the engine (one block, freed below with `FwpmFreeMemory0`).
        let rc = unsafe {
            match objekt {
                Objekt::Engine => {
                    FwpmEngineGetSecurityInfo0(e, DACL, o, g, &raw mut dacl, s, &raw mut sd)
                }
                Objekt::Unterschichten => FwpmSubLayerGetSecurityInfoByKey0(
                    e,
                    std::ptr::null(),
                    DACL,
                    o,
                    g,
                    &raw mut dacl,
                    s,
                    &raw mut sd,
                ),
                Objekt::Filter => FwpmFilterGetSecurityInfoByKey0(
                    e,
                    std::ptr::null(),
                    DACL,
                    o,
                    g,
                    &raw mut dacl,
                    s,
                    &raw mut sd,
                ),
                Objekt::VerbindenV4 => FwpmLayerGetSecurityInfoByKey0(
                    e,
                    &raw const SCHICHT_V4,
                    DACL,
                    o,
                    g,
                    &raw mut dacl,
                    s,
                    &raw mut sd,
                ),
                Objekt::VerbindenV6 => FwpmLayerGetSecurityInfoByKey0(
                    e,
                    &raw const SCHICHT_V6,
                    DACL,
                    o,
                    g,
                    &raw mut dacl,
                    s,
                    &raw mut sd,
                ),
            }
        };
        if rc != 0 || sd.is_null() {
            return Err(Fehler::Os(rc.cast_signed()));
        }
        // SAFETY: `sd` is the descriptor the engine returned; it lives until `FwpmFreeMemory0` below.
        let aus = unsafe { sddl_von(sd, DACL) };
        // SAFETY: the memory came from the engine and is freed once, here.
        unsafe { FwpmFreeMemory0(&raw mut sd) };
        aus
    }

    fn filter_setzen(&mut self, objekt: Objekt, dacl: &str) -> Result<(), Fehler> {
        let e = self.engine()?;
        let beschreibung = Deskriptor::aus(dacl)?;
        let (mut da, mut vorgabe) = (0i32, 0i32);
        let mut liste: *mut c_void = std::ptr::null_mut();
        // SAFETY: `beschreibung` holds a valid descriptor; `liste` points into it and lives as long as `beschreibung`.
        if unsafe {
            GetSecurityDescriptorDacl(
                beschreibung.0,
                &raw mut da,
                &raw mut liste,
                &raw mut vorgabe,
            )
        } == 0
            || da == 0
            || liste.is_null()
        {
            return Err(Fehler::Form);
        }
        let (o, g, s) = (std::ptr::null(), std::ptr::null(), std::ptr::null());
        let liste = liste.cast_const();
        // SAFETY: an open session of the engine; the key of a container is null, the key of a layer a GUID constant; `liste` is
        // the DACL of `beschreibung`, which lives for the call. Only the DACL is written (owner, group and SACL stay).
        let rc = unsafe {
            match objekt {
                Objekt::Engine => FwpmEngineSetSecurityInfo0(e, DACL, o, g, liste, s),
                Objekt::Unterschichten => {
                    FwpmSubLayerSetSecurityInfoByKey0(e, std::ptr::null(), DACL, o, g, liste, s)
                }
                Objekt::Filter => {
                    FwpmFilterSetSecurityInfoByKey0(e, std::ptr::null(), DACL, o, g, liste, s)
                }
                Objekt::VerbindenV4 => {
                    FwpmLayerSetSecurityInfoByKey0(e, &raw const SCHICHT_V4, DACL, o, g, liste, s)
                }
                Objekt::VerbindenV6 => {
                    FwpmLayerSetSecurityInfoByKey0(e, &raw const SCHICHT_V6, DACL, o, g, liste, s)
                }
            }
        };
        if rc != 0 {
            return Err(Fehler::Os(rc.cast_signed()));
        }
        Ok(())
    }

    fn ordner_entfernen(
        &mut self,
        pfad: &Path,
        eigen: &dyn Fn(&str) -> bool,
    ) -> Result<Entfernt, Fehler> {
        let f = match ordner_ohne_umweg(
            pfad,
            LOESCHEN | READ_CONTROL | FILE_READ_ATTRIBUTES | SYNCHRONIZE,
        ) {
            Ok(f) => f,
            Err(Fehler::Fehlt | Fehler::Os(einrichten::DATEI_FEHLT | einrichten::WEG_FEHLT)) => {
                return Ok(Entfernt::Fehlt);
            }
            Err(e) => return Err(e),
        };
        if !eigen(&sddl_von_griff(&f)?) {
            return Ok(Entfernt::Fremd);
        }
        let loeschen: u8 = 1;
        // SAFETY: `f` is open with `DELETE`; `loeschen` is a FILE_DISPOSITION_INFO of one byte and lives for the call. The folder
        // goes when the handle closes; a folder that is not empty refuses with 145.
        if unsafe {
            SetFileInformationByHandle(
                f.as_raw_handle(),
                LOESCHVERMERK,
                (&raw const loeschen).cast(),
                1,
            )
        } == 0
        {
            return match letzter() {
                ERROR_DIR_NOT_EMPTY => Ok(Entfernt::NichtLeer),
                c => Err(os(c)),
            };
        }
        drop(f);
        Ok(Entfernt::Ja)
    }
}

/// Writes the event of the run: source `wb-plattform`, [`einrichten::ereignis_id`] of the exit code (200 plus the code) as the
/// event ID, type information for 0 and error otherwise,
/// no text, the 8 bytes of [`einrichten::ereignisdaten`]. The error is the Win32 code.
fn ereignis(modus: Modus, ende: &Ende) -> Result<(), u32> {
    let quelle = breit(std::ffi::OsStr::new("wb-plattform")).map_err(|_| 0u32)?;
    // SAFETY: the local machine (null); `quelle` ends with NUL and lives for the call; the handle is closed below.
    let h = unsafe { RegisterEventSourceW(std::ptr::null(), quelle.as_ptr()) };
    if h.is_null() {
        return Err(letzter());
    }
    let daten = einrichten::ereignisdaten(modus, ende.zahl);
    let art = if ende.code == 0 {
        EREIGNIS_INFO
    } else {
        EREIGNIS_FEHLER
    };
    // SAFETY: `h` is the open source; no user SID, no text; `daten` holds 8 bytes and lives for the call.
    let ok = unsafe {
        ReportEventW(
            h,
            art,
            0,
            einrichten::ereignis_id(ende.code),
            std::ptr::null(),
            0,
            8,
            std::ptr::null(),
            daten.as_ptr().cast(),
        )
    };
    let code = letzter();
    // SAFETY: the handle came from `RegisterEventSourceW` and is closed once, here.
    unsafe { DeregisterEventSource(h) };
    if ok == 0 { Err(code) } else { Ok(()) }
}

/// The setup under Windows: first the search for libraries (`dllsuche`, 5 when it cannot be set), then the course of
/// [`einrichten::ausfuehren`]; its line on stderr and its event; the exit code is the code of the run.
#[must_use]
pub fn programm(modus: Modus) -> ExitCode {
    if let Some(code) = dllsuche::haerten("wb-plattform") {
        return ExitCode::from(code);
    }
    let ende = {
        let mut sys = WinEinrichtung::default();
        einrichten::ausfuehren(&mut sys, modus)
    };
    let mut e = io::stderr();
    if let Some(z) = ende.zeile(modus) {
        let _ = writeln!(e, "{z}");
    }
    if let Err(c) = ereignis(modus, &ende) {
        let _ = writeln!(
            e,
            "wb-plattform {}: Ereignis nicht geschrieben (Fehler {c})",
            modus.wort()
        );
    }
    ExitCode::from(ende.code)
}

/// Unit tests of the system part without `SYSTEM` and without a service of the frame, each in an own folder below the
/// temporary folder. They run in every test build under Windows, also as a standard account; only the lists of the filter engine
/// need an administrator (ignored, run by name with `--ignored --exact`).
#[cfg(test)]
#[allow(clippy::print_stderr)]
mod tests {
    use super::*;
    use crate::einrichten::{Teil, sddl_gleich, sddl_lesen};

    fn ordner(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "plattform-einrichten-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir(&p).expect("folder");
        p
    }

    /// An own list: `SYSTEM` and the own user full access, protected.
    fn eigene_liste() -> String {
        let sid = dienstrahmen::sys::eigene_sid().expect("own SID");
        format!("D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;{sid})")
    }

    #[test]
    fn ordner_bekommt_die_liste_beim_anlegen_und_besteht_danach() {
        let basis = ordner("anlegen");
        let p = basis.join("ebene");
        let mut s = WinEinrichtung::default();
        let soll = eigene_liste();
        s.ordner_anlegen(&p, &soll).expect("make");
        let ist = s.ordner_lesen(&p).expect("read");
        eprintln!("GEMESSEN ordner {ist}");
        let (a, b) = (
            sddl_lesen(&ist).expect("form"),
            sddl_lesen(&soll).expect("form"),
        );
        assert_eq!(a.eintraege.len(), b.eintraege.len());
        assert!(a.schalter.expect("dacl").contains(&"P".to_owned()));
        assert_eq!(s.ordner_anlegen(&p, &soll), Err(Fehler::Besteht));
        std::fs::remove_dir_all(&basis).expect("remove");
    }

    #[test]
    fn junction_ist_besteht_beim_anlegen_und_umgelenkt_beim_lesen() {
        let basis = ordner("junction");
        let ziel = basis.join("ziel");
        std::fs::create_dir(&ziel).expect("target");
        let link = basis.join("ebene");
        let rc = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(&link)
            .arg(&ziel)
            .output()
            .expect("mklink");
        assert!(rc.status.success(), "mklink");
        let mut s = WinEinrichtung::default();
        assert_eq!(
            s.ordner_anlegen(&link, &eigene_liste()),
            Err(Fehler::Besteht)
        );
        assert_eq!(s.ordner_lesen(&link), Err(Fehler::Umgelenkt));
        assert_eq!(s.ordner_entfernen(&link, &|_| true), Err(Fehler::Umgelenkt));
        assert!(ziel.is_dir());
        std::fs::remove_dir(&link).expect("remove junction");
        std::fs::remove_dir_all(&basis).expect("remove");
    }

    #[test]
    fn datei_mit_liste_neu_und_dann_unveraendert() {
        let basis = ordner("datei");
        let p = basis.join("halter.json");
        let mut s = WinEinrichtung::default();
        let liste = eigene_liste();
        assert_eq!(s.datei_anlegen(&p, &liste, b"eins"), Ok(true));
        assert_eq!(s.datei_anlegen(&p, &liste, b"zwei"), Ok(false));
        assert_eq!(std::fs::read(&p).expect("read"), b"eins");
        std::fs::remove_dir_all(&basis).expect("remove");
    }

    #[test]
    fn entfernen_nur_leer_und_eigen() {
        let basis = ordner("entfernen");
        let p = basis.join("lauf");
        let mut s = WinEinrichtung::default();
        let liste = eigene_liste();
        s.ordner_anlegen(&p, &liste).expect("make");
        std::fs::write(p.join("x"), b"x").expect("file");
        assert_eq!(s.ordner_entfernen(&p, &|_| true), Ok(Entfernt::NichtLeer));
        std::fs::remove_file(p.join("x")).expect("remove file");
        assert_eq!(s.ordner_entfernen(&p, &|_| false), Ok(Entfernt::Fremd));
        assert!(p.is_dir());
        let soll = s.ordner_lesen(&p).expect("read");
        assert_eq!(
            s.ordner_entfernen(&p, &|ist| sddl_gleich(ist, &soll)),
            Ok(Entfernt::Ja)
        );
        assert!(!p.exists());
        assert_eq!(s.ordner_entfernen(&p, &|_| true), Ok(Entfernt::Fehlt));
        std::fs::remove_dir_all(&basis).expect("remove");
    }

    #[test]
    fn fehlender_pfad_behaelt_seinen_code() {
        let basis = ordner("fehlt");
        let mut s = WinEinrichtung::default();
        let weg = basis.join("gibt-es-nicht").join("ebene");
        assert_eq!(
            s.ordner_anlegen(&weg, &eigene_liste()),
            Err(Fehler::Os(einrichten::WEG_FEHLT))
        );
        assert_eq!(
            s.ordner_lesen(&basis.join("gibt-es-nicht")),
            Err(Fehler::Os(einrichten::DATEI_FEHLT))
        );
        assert_eq!(s.eintrag_da(&weg), Ok(false));
        assert_eq!(s.eintrag_da(&basis.join("halter.json")), Ok(false));
        std::fs::write(basis.join("halter.json"), b"x").expect("file");
        assert_eq!(s.eintrag_da(&basis.join("halter.json")), Ok(true));
        std::fs::remove_dir_all(&basis).expect("remove");
    }

    #[test]
    fn ladepruefung_des_testprogramms_gruen() {
        let mut s = WinEinrichtung::default();
        assert_eq!(s.laufzeit(), Ok(()));
    }

    #[test]
    fn fehlender_dienst_ist_1060() {
        let mut s = WinEinrichtung::default();
        assert_eq!(
            s.dienst_sid("wb-gibt-es-nicht-einrichten"),
            Err(Fehler::Os(einrichten::DIENST_FEHLT))
        );
        assert_eq!(
            s.rahmen_lesen("wb-gibt-es-nicht-einrichten").map(|_| ()),
            Err(Fehler::Os(einrichten::DIENST_FEHLT))
        );
    }

    #[test]
    #[ignore = "VM test, administrator: a standard account may not read the lists of the filter engine"]
    fn filter_engine_liste_lesbar() {
        let mut s = WinEinrichtung::default();
        for o in Objekt::ALLE {
            let d = s.filter_lesen(o).expect("read");
            eprintln!("GEMESSEN filter {} {d}", o.wort());
            assert!(sddl_lesen(&d).is_some(), "{d}");
        }
    }

    #[test]
    fn pfade_der_ebene_unter_programmdaten() {
        let mut s = WinEinrichtung::default();
        let pd = s.programmdaten().expect("ProgramData");
        assert!(Teil::Ebene.pfad(&pd).ends_with("agent-workbench"));
    }
}
