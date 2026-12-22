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
use std::io::{self, Read as _, Write as _};
use std::os::windows::ffi::OsStrExt as _;
use std::os::windows::fs::{MetadataExt as _, OpenOptionsExt as _};
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use winsys::{Art, Fehler, Sid};

use crate::einrichten::{self, Ende, Entfernt, Geprueft, Getauscht, Modus, Objekt, Rahmen, System};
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
    fn LocalFree(speicher: *mut c_void) -> *mut c_void;
    // the signatures of this function, `GetCurrentProcess`, `OpenProcessToken`, `LookupPrivilegeValueW` and
    // `AdjustTokenPrivileges` are those of `windows.rs` (one signature per crate)
    fn GetFileInformationByHandleEx(
        datei: Handle,
        klasse: i32,
        info: *mut c_void,
        laenge: u32,
    ) -> i32;
    fn GetCurrentProcess() -> Handle;
}

// `NtCreateFile` opens an entry by its name relative to the open handle of its folder (`OBJECT_ATTRIBUTES.RootDirectory`); the
// Win32 calls know only paths. The signature is that of `windows-sys` 0.61.2 (`Wdk::Storage::FileSystem`).
#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtCreateFile(
        griff: *mut Handle,
        zugriff: u32,
        attribute: *const ObjektAttribute,
        status: *mut IoStatus,
        groesse: *const i64,
        dateiattribute: u32,
        teilen: u32,
        anlage: u32,
        optionen: u32,
        ea: *const c_void,
        ea_laenge: u32,
    ) -> i32;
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
    // the signature of `ordner_windows.rs` (the program `wb-ordner`)
    fn SetKernelObjectSecurity(griff: Handle, teile: u32, sd: *mut c_void) -> i32;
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
    fn OpenProcessToken(prozess: Handle, zugriff: u32, token: *mut Handle) -> i32;
    fn LookupPrivilegeValueW(system: *const u16, name: *const u16, luid: *mut Luid) -> i32;
    fn AdjustTokenPrivileges(
        token: Handle,
        alle_aus: i32,
        neu: *const EinRecht,
        laenge: u32,
        vorher: *mut c_void,
        noetig: *mut u32,
    ) -> i32;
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
    fn FwpmProviderGetSecurityInfoByKey0(
        engine: Handle,
        schluessel: *const Guid,
        teile: u32,
        besitzer: *mut *mut c_void,
        gruppe: *mut *mut c_void,
        dacl: *mut *mut c_void,
        sacl: *mut *mut c_void,
        sd: *mut *mut c_void,
    ) -> u32;
    fn FwpmProviderSetSecurityInfoByKey0(
        engine: Handle,
        schluessel: *const Guid,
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
    // the own objects of the engine (Schritt N1; contract windows-einschluss, Nachtrag "Netzgrenze je AppContainer-SID",
    // point 7): enumerate the filters of a layer, delete a filter by its key, delete the own sublayer or provider by its
    // fixed key.
    fn FwpmFilterCreateEnumHandle0(
        engine: Handle,
        vorlage: *const FilterVorlage,
        aufzaehlung: *mut Handle,
    ) -> u32;
    fn FwpmFilterEnum0(
        engine: Handle,
        aufzaehlung: Handle,
        angefordert: u32,
        eintraege: *mut *mut *mut FilterObjekt,
        zurueck: *mut u32,
    ) -> u32;
    fn FwpmFilterDestroyEnumHandle0(engine: Handle, aufzaehlung: Handle) -> u32;
    fn FwpmFilterDeleteByKey0(engine: Handle, schluessel: *const Guid) -> u32;
    fn FwpmSubLayerDeleteByKey0(engine: Handle, schluessel: *const Guid) -> u32;
    fn FwpmProviderDeleteByKey0(engine: Handle, schluessel: *const Guid) -> u32;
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
#[derive(Clone, Copy, PartialEq, Eq)]
struct Guid {
    d1: u32,
    d2: u16,
    d3: u16,
    d4: [u8; 8],
}

/// `FWPM_DISPLAY_DATA0`: two pointers. Never read here; it only holds the layout of [`FilterObjekt`] at the right offset.
#[repr(C)]
struct Anzeige {
    name: *mut u16,
    beschreibung: *mut u16,
}

/// `FWP_BYTE_BLOB`. Never read here; it only holds the layout of [`FilterObjekt`] at the right offset.
#[repr(C)]
struct ByteBlob {
    groesse: u32,
    daten: *mut u8,
}

/// `FWP_VALUE0`: the type tag, then its union, which is at most one pointer wide on this target. Never read here; it only
/// holds the layout of [`FilterObjekt`] at the right offset.
#[repr(C)]
struct Wert {
    art: u32,
    wert: *mut c_void,
}

/// `FWPM_ACTION0`: the action type, then its union `{ GUID filterType; GUID calloutKey; }` — both arms are a `GUID`, so one
/// field holds either. Never read here; it only holds the layout of [`FilterObjekt`] at the right offset.
#[repr(C)]
struct Aktion {
    art: u32,
    schluessel: Guid,
}

/// The union `{ UINT64 rawContext; GUID providerContextKey; }` of `FWPM_FILTER0`: 16 bytes (the wider arm), aligned to 8 (the
/// narrower arm's alignment) like the real union. Never read here; it only holds the layout of [`FilterObjekt`] at the right
/// offset.
#[repr(C, align(8))]
struct Kontext([u8; 16]);

/// `FWPM_FILTER0`, exactly as [`FwpmFilterEnum0`] writes it: every field of the real structure, in order, so that
/// [`FilterObjekt::sublayer_key`] (the one it is enumerated for) and [`FilterObjekt::filter_key`] (the one its delete needs)
/// land at the offset the engine actually wrote. No other field is read.
#[repr(C)]
struct FilterObjekt {
    filter_key: Guid,
    anzeige: Anzeige,
    flags: u32,
    provider_key: *mut Guid,
    provider_data: ByteBlob,
    layer_key: Guid,
    sublayer_key: Guid,
    gewicht: Wert,
    anzahl_bedingungen: u32,
    bedingungen: *mut c_void,
    aktion: Aktion,
    kontext: Kontext,
    reserviert: *mut Guid,
    filter_id: u64,
    effektives_gewicht: Wert,
}

/// `FWPM_FILTER_ENUM_TEMPLATE0`, only as far as [`WinEinrichtung::wfp_filter_austragen`] needs it: every filter of one
/// layer, no condition of its own (so [`FilterVorlage::aufzaehlungsart`] does not matter in substance; `FWP_FILTER_ENUM_OVERLAPPING`
/// is the value every sample of the engine uses), every action type.
#[repr(C)]
struct FilterVorlage {
    provider_key: *const Guid,
    layer_key: Guid,
    aufzaehlungsart: u32,
    flags: u32,
    anbieter_vorlage: *const c_void,
    anzahl_bedingungen: u32,
    bedingungen: *const c_void,
    aktion_maske: u32,
    callout_key: *const Guid,
}

// The byte layout of a replicated Win32 structure above, checked against the offsets computed by hand from the official
// field list and types (Microsoft Learn, `FWPM_FILTER0`/`FWPM_FILTER_ENUM_TEMPLATE0`), so that a future change of a field's
// order or type that would silently shift `filter_key`/`sublayer_key` fails the build instead of the run.
const _: () = assert!(size_of::<Guid>() == 16 && align_of::<Guid>() == 4);
const _: () = assert!(size_of::<FilterObjekt>() == 200 && align_of::<FilterObjekt>() == 8);
const _: () = assert!(size_of::<FilterVorlage>() == 72 && align_of::<FilterVorlage>() == 8);

/// `LUID`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Luid {
    tief: u32,
    hoch: i32,
}

/// `TOKEN_PRIVILEGES` with one entry (the form of `windows.rs`).
#[repr(C)]
struct EinRecht {
    anzahl: u32,
    luid: Luid,
    attribute: u32,
}

/// `UNICODE_STRING`: the length in bytes, without a NUL.
#[repr(C)]
struct NtName {
    laenge: u16,
    hoechstens: u16,
    puffer: *const u16,
}

/// `OBJECT_ATTRIBUTES`.
#[repr(C)]
struct ObjektAttribute {
    laenge: u32,
    wurzel: Handle,
    name: *const NtName,
    attribute: u32,
    sicherheit: *const c_void,
    qos: *const c_void,
}

/// `IO_STATUS_BLOCK`: the status (a union with a pointer, so one word) and the information.
#[repr(C)]
struct IoStatus {
    status: usize,
    information: usize,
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
/// The own provider (`einrichten::WFP_PROVIDER`).
static PROVIDER_GUID: Guid = Guid {
    d1: 0xe3b7_e26e,
    d2: 0x8845,
    d3: 0x4759,
    d4: [0xb1, 0x2e, 0x37, 0x81, 0x8f, 0xcb, 0x62, 0x20],
};
/// The own sublayer (`einrichten::WFP_SUBLAYER`).
static SUBLAYER_GUID: Guid = Guid {
    d1: 0xbcfd_7911,
    d2: 0x9d24,
    d3: 0x48a5,
    d4: [0xb6, 0x0b, 0xdb, 0xd6, 0xd0, 0x98, 0xef, 0x71],
};

/// `SDDL_REVISION_1`.
const SDDL_FASSUNG: u32 = 1;
/// `OWNER_SECURITY_INFORMATION`.
const BESITZER: u32 = 0x1;
/// `DACL_SECURITY_INFORMATION`.
const DACL: u32 = 0x4;
/// `PROTECTED_DACL_SECURITY_INFORMATION`: the written DACL is protected, nothing is inherited from the parent.
const DACL_GESCHUETZT: u32 = 0x8000_0000;
/// `WRITE_DAC`.
const WRITE_DAC: u32 = 0x0004_0000;
/// `SE_FILE_OBJECT`.
const DATEIOBJEKT: i32 = 1;
/// `RPC_C_AUTHN_WINNT`.
const AUTHN_WINNT: u32 = 10;
/// `FWP_FILTER_ENUM_OVERLAPPING`: how [`FilterVorlage::aufzaehlungsart`] builds the enumeration. Without a condition of its
/// own (`numFilterConditions` 0) this never changes the result; it is the value every sample of the engine uses.
const FWP_FILTER_ENUM_OVERLAPPING: u32 = 1;
/// `FWP_E_PROVIDER_NOT_FOUND` (Microsoft, "WFP Error Codes").
const FWP_E_PROVIDER_NOT_FOUND: u32 = 0x8032_0005;
/// `FWP_E_SUBLAYER_NOT_FOUND` (Microsoft, "WFP Error Codes").
const FWP_E_SUBLAYER_NOT_FOUND: u32 = 0x8032_0007;
/// `FWP_E_IN_USE`: "the object is referenced by other objects, so it cannot be deleted" (Microsoft, "WFP Error Codes").
const FWP_E_IN_USE: u32 = 0x8032_000A;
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
/// `DELETE`.
const LOESCHEN: u32 = 0x0001_0000;
/// `READ_CONTROL`.
const READ_CONTROL: u32 = 0x0002_0000;
/// `SYNCHRONIZE`.
const SYNCHRONIZE: u32 = 0x0010_0000;
/// `FILE_READ_ATTRIBUTES`.
const FILE_READ_ATTRIBUTES: u32 = 0x80;
/// `FILE_READ_DATA`.
const FILE_READ_DATA: u32 = 0x1;
/// `FILE_SHARE_READ`: a file opened for deletion shares neither writing nor deletion.
const NUR_LESEN_TEILEN: u32 = 0x1;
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
/// `FILE_LIST_DIRECTORY`.
const FILE_LIST_DIRECTORY: u32 = 0x1;
/// The rights on every entry of a tree that [`System::baum_entfernen`] opens: deletion, the descriptor, the attributes and the
/// listing of a folder (for a file the same bit reads its data), synchronous.
const BAUM_ZUGRIFF: u32 =
    LOESCHEN | READ_CONTROL | FILE_READ_ATTRIBUTES | FILE_LIST_DIRECTORY | SYNCHRONIZE;
/// `FILE_OPEN` of `NtCreateFile`: only an existing entry.
const NT_OEFFNEN: u32 = 1;
/// `FILE_OPEN_REPARSE_POINT | FILE_OPEN_FOR_BACKUP_INTENT | FILE_SYNCHRONOUS_IO_NONALERT`: a reparse point is opened itself, never
/// its target; the privileges of a backup count; the handle is synchronous, as `GetFileInformationByHandleEx` needs it.
const NT_OPTIONEN: u32 = 0x0020_0000 | 0x0000_4000 | 0x20;
/// `FileFullDirectoryInfo` and `FileFullDirectoryRestartInfo` of `FILE_INFO_BY_HANDLE_CLASS`.
const VERZEICHNIS: i32 = 14;
const VERZEICHNIS_NEU: i32 = 15;
/// `FileDispositionInfoEx` of `FILE_INFO_BY_HANDLE_CLASS`.
const LOESCHVERMERK_EX: i32 = 21;
/// `FILE_DISPOSITION_FLAG_DELETE | FILE_DISPOSITION_FLAG_POSIX_SEMANTICS | FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE`.
const LOESCHEN_EX: u32 = 0x1 | 0x2 | 0x10;
/// `ERROR_NO_MORE_FILES`.
const ERROR_NO_MORE_FILES: u32 = 18;
/// `TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY`.
const TOKEN_ANPASSEN: u32 = 0x20 | 0x8;
/// `SE_PRIVILEGE_ENABLED`.
const RECHT_AN: u32 = 0x2;
/// `EVENTLOG_ERROR_TYPE`.
const EREIGNIS_FEHLER: u16 = 0x1;
/// `EVENTLOG_INFORMATION_TYPE`.
const EREIGNIS_INFO: u16 = 0x4;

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

/// Opens the file `pfad` without following a reparse point (it must be a file that is no reparse point, is not redirected and
/// has exactly one name), with the rights `zugriff` and without sharing deletion.
fn datei_ohne_umweg(pfad: &Path, zugriff: u32) -> Result<File, Fehler> {
    let f = OpenOptions::new()
        .access_mode(zugriff)
        .share_mode(TEILEN_OHNE_LOESCHEN)
        // a folder of that name opens as well and is then refused as another art
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(pfad)
        .map_err(|e| aus_io(&e))?;
    let m = f.metadata().map_err(|e| aus_io(&e))?;
    if m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(Fehler::Umgelenkt);
    }
    if !m.is_file() {
        return Err(Fehler::Art);
    }
    winsys::nicht_umgelenkt(pfad, &f)?;
    if winsys::link_zahl(&f)? != 1 {
        return Err(Fehler::Art);
    }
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

/// A handle of a filter enumeration over the session `engine`, closed with `FwpmFilterDestroyEnumHandle0`.
struct FilterAufzaehlung {
    engine: Handle,
    griff: Handle,
}

impl Drop for FilterAufzaehlung {
    fn drop(&mut self) {
        // SAFETY: `griff` came from `FwpmFilterCreateEnumHandle0` with this `engine` and is closed once, here.
        unsafe { FwpmFilterDestroyEnumHandle0(self.engine, self.griff) };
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

/// The privileges `SeBackupPrivilege` and `SeRestorePrivilege` of the token of this process, turned on for the delete of a tree
/// and set back to their earlier state when the value drops. `SYSTEM` holds both, turned off: with them an open with the intent
/// of a backup gets reading and deletion although the list of the holder names only its own SID (`halter\geheim\` and
/// `halter\protokoll\`, holder contract, table of the folders). A token without them (a standard account in a test) keeps them
/// off (`ERROR_NOT_ALL_ASSIGNED`, the call still succeeds); the opens then follow the lists alone. The privileges only widen what
/// an open may; every check of a list and an owner stays in the course.
struct Sicherungsrechte {
    token: OwnedHandle,
    vorher: Vec<EinRecht>,
}

impl Sicherungsrechte {
    fn an() -> Result<Self, Fehler> {
        let mut t: Handle = std::ptr::null_mut();
        // SAFETY: the pseudo handle of the own process needs no closing; `t` receives a new handle, which goes into an
        // `OwnedHandle` at once.
        if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_ANPASSEN, &raw mut t) } == 0
            || t.is_null()
        {
            return Err(os(letzter()));
        }
        // SAFETY: `t` is a valid handle that this function just got and owns alone.
        let token = unsafe { OwnedHandle::from_raw_handle(t) };
        let mut rechte = Self {
            token,
            vorher: Vec::new(),
        };
        for name in ["SeBackupPrivilege", "SeRestorePrivilege"] {
            let n = breit(std::ffi::OsStr::new(name))?;
            let mut luid = Luid { tief: 0, hoch: 0 };
            // SAFETY: the local system (null); `n` ends with NUL and lives for the call; `luid` receives the value.
            if unsafe { LookupPrivilegeValueW(std::ptr::null(), n.as_ptr(), &raw mut luid) } == 0 {
                return Err(os(letzter()));
            }
            let neu = EinRecht {
                anzahl: 1,
                luid,
                attribute: RECHT_AN,
            };
            let mut alt = EinRecht {
                anzahl: 0,
                luid,
                attribute: 0,
            };
            let mut noetig = 0u32;
            // SAFETY: the own token with `TOKEN_ADJUST_PRIVILEGES`; `neu` lives for the call; `alt` has room for one entry, which is
            // all one changed privilege can give back, and its size is passed.
            if unsafe {
                AdjustTokenPrivileges(
                    rechte.token.as_raw_handle(),
                    0,
                    &raw const neu,
                    u32::try_from(size_of::<EinRecht>()).unwrap_or(0),
                    (&raw mut alt).cast(),
                    &raw mut noetig,
                )
            } == 0
            {
                return Err(os(letzter()));
            }
            // only a privilege that changed is given back (one entry); a privilege the token does not hold gives none
            if alt.anzahl == 1 {
                rechte.vorher.push(alt);
            }
        }
        Ok(rechte)
    }
}

impl Drop for Sicherungsrechte {
    fn drop(&mut self) {
        for alt in &self.vorher {
            // SAFETY: the own token with `TOKEN_ADJUST_PRIVILEGES`, open until the end of this function; `alt` is the earlier state of
            // one privilege as the system gave it back; no new earlier state is asked.
            unsafe {
                AdjustTokenPrivileges(
                    self.token.as_raw_handle(),
                    0,
                    alt,
                    0,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
        }
    }
}

/// Opens the entry `name` of the open folder `ordner` by its name relative to that handle (`NtCreateFile` with
/// `RootDirectory`), never through a path: no reparse point is followed (`FILE_OPEN_REPARSE_POINT`), with the rights
/// [`BAUM_ZUGRIFF`] and the intent of a backup, without sharing deletion. A name that [`einrichten::name_gut`] refuses is
/// [`Fehler::Form`] before the call; a refused open is [`Fehler::Os`] with the `NTSTATUS`.
fn kind_oeffnen(ordner: &File, name: &[u16]) -> Result<File, Fehler> {
    if !einrichten::name_gut(name) {
        return Err(Fehler::Form);
    }
    let bytes = name
        .len()
        .checked_mul(2)
        .and_then(|n| u16::try_from(n).ok())
        .ok_or(Fehler::Form)?;
    let n = NtName {
        laenge: bytes,
        hoechstens: bytes,
        puffer: name.as_ptr(),
    };
    let attribute = ObjektAttribute {
        laenge: u32::try_from(size_of::<ObjektAttribute>()).unwrap_or(0),
        wurzel: ordner.as_raw_handle(),
        name: &raw const n,
        attribute: 0,
        sicherheit: std::ptr::null(),
        qos: std::ptr::null(),
    };
    let mut status = IoStatus {
        status: 0,
        information: 0,
    };
    let mut h: Handle = std::ptr::null_mut();
    // SAFETY: `ordner` is an open handle of a folder for the call; `n` points into `name` (`bytes` bytes, no NUL needed) and,
    // like `attribute` and `status`, lives for the call; no size, no attributes and no extended attributes are given; `h`
    // receives a new handle, which goes into an `OwnedHandle` below.
    let st = unsafe {
        NtCreateFile(
            &raw mut h,
            BAUM_ZUGRIFF,
            &raw const attribute,
            &raw mut status,
            std::ptr::null(),
            0,
            TEILEN_OHNE_LOESCHEN,
            NT_OEFFNEN,
            NT_OPTIONEN,
            std::ptr::null(),
            0,
        )
    };
    // only a call that succeeded (`NTSTATUS` not negative) gives a handle; after a failed one `h` is no handle of this function
    let griff = (st >= 0 && !h.is_null()).then(|| {
        // SAFETY: the call succeeded and wrote a handle that is not null into `h`: a new handle, owned here alone.
        File::from(unsafe { OwnedHandle::from_raw_handle(h) })
    });
    match griff {
        Some(f) => Ok(f),
        None => Err(Fehler::Os(st)),
    }
}

/// The names and attributes of the entries of the open folder `ordner`, read on its handle (`FileFullDirectoryRestartInfo`, then
/// `FileFullDirectoryInfo` until `ERROR_NO_MORE_FILES`), never through a path; at most [`einrichten::BAUM_HOECHSTENS`].
fn eintraege(ordner: &File) -> Result<Vec<(Vec<u16>, u32)>, Fehler> {
    // 64 KiB, aligned to 8 bytes as the records are
    let mut puffer = vec![0_u64; 8192];
    let groesse = u32::try_from(puffer.len() * 8).unwrap_or(0);
    let mut alle = Vec::new();
    let mut klasse = VERZEICHNIS_NEU;
    loop {
        // SAFETY: `ordner` is open with `FILE_LIST_DIRECTORY` and synchronous; the buffer has `groesse` bytes, is aligned to 8 and
        // lives for the call; the system writes only into it.
        let ok = unsafe {
            GetFileInformationByHandleEx(
                ordner.as_raw_handle(),
                klasse,
                puffer.as_mut_ptr().cast(),
                groesse,
            )
        };
        if ok == 0 {
            return match letzter() {
                ERROR_NO_MORE_FILES => Ok(alle),
                c => Err(os(c)),
            };
        }
        let bytes: Vec<u8> = puffer.iter().flat_map(|w| w.to_le_bytes()).collect();
        alle.extend(einrichten::verzeichnis_lesen(&bytes).ok_or(Fehler::Form)?);
        if alle.len() > einrichten::BAUM_HOECHSTENS {
            return Err(Fehler::Os(einrichten::ZU_VIELE));
        }
        klasse = VERZEICHNIS;
    }
}

/// One entry of a tree, open until it goes, with the entries below it (only for a folder that is no reparse point).
struct Knoten {
    griff: File,
    kinder: Vec<Knoten>,
}

/// Opens and checks every entry below the open folder `ordner` at the depth `tiefe`; `zahl` counts the entries of the whole tree.
/// `None` when `eintrag` does not hold for the list of one entry (nothing goes then).
fn einlesen(
    ordner: &File,
    tiefe: usize,
    zahl: &mut usize,
    eintrag: &dyn Fn(&str) -> bool,
) -> Result<Option<Vec<Knoten>>, Fehler> {
    if tiefe > einrichten::BAUM_TIEFE {
        return Err(Fehler::Os(einrichten::ZU_VIELE));
    }
    let mut kinder = Vec::new();
    for (name, _) in eintraege(ordner)? {
        *zahl += 1;
        if *zahl > einrichten::BAUM_HOECHSTENS {
            return Err(Fehler::Os(einrichten::ZU_VIELE));
        }
        let griff = kind_oeffnen(ordner, &name)?;
        if !eintrag(&sddl_von_griff(&griff)?) {
            return Ok(None);
        }
        // the attributes of the open handle decide, not those of the listing
        let attribute = griff.metadata().map_err(|e| aus_io(&e))?.file_attributes();
        let unter = if einrichten::absteigen(attribute) {
            match einlesen(&griff, tiefe + 1, zahl, eintrag)? {
                Some(k) => k,
                None => return Ok(None),
            }
        } else {
            Vec::new()
        };
        kinder.push(Knoten {
            griff,
            kinder: unter,
        });
    }
    Ok(Some(kinder))
}

/// Marks the entry of the open handle for deletion: first with POSIX semantics and without regard to the read-only attribute
/// (the name goes at once), else as `FileDispositionInfo` (the entry goes when its last handle closes). The error is the Win32
/// code of the second call.
fn markieren(griff: &File) -> Result<(), u32> {
    let ex: u32 = LOESCHEN_EX;
    // SAFETY: `griff` is open with `DELETE`; `ex` is a FILE_DISPOSITION_INFO_EX of four bytes and lives for the call.
    if unsafe {
        SetFileInformationByHandle(
            griff.as_raw_handle(),
            LOESCHVERMERK_EX,
            (&raw const ex).cast(),
            4,
        )
    } != 0
    {
        return Ok(());
    }
    let loeschen: u8 = 1;
    // SAFETY: as above; `loeschen` is a FILE_DISPOSITION_INFO of one byte.
    if unsafe {
        SetFileInformationByHandle(
            griff.as_raw_handle(),
            LOESCHVERMERK,
            (&raw const loeschen).cast(),
            1,
        )
    } != 0
    {
        return Ok(());
    }
    Err(letzter())
}

/// Deletes the entries `kinder`, the deepest first, each on its own handle, which closes right after; `false` when a folder got a
/// new entry meanwhile.
fn loeschen(kinder: Vec<Knoten>) -> Result<bool, Fehler> {
    for k in kinder {
        if !loeschen(k.kinder)? {
            return Ok(false);
        }
        match markieren(&k.griff) {
            Ok(()) => {}
            Err(ERROR_DIR_NOT_EMPTY) => return Ok(false),
            Err(c) => return Err(os(c)),
        }
        drop(k.griff);
    }
    Ok(true)
}

impl System for WinEinrichtung {
    fn nutzer_sid(&mut self) -> Result<String, Fehler> {
        dienstrahmen::sys::eigene_sid().map_err(|e| aus_io(&e))
    }

    /// The load check of the service (contract, addendum "Ladeprüfung der C-Laufzeit"): the one implementation in `windows.rs`,
    /// which the service and `wb pruefen` use as well.
    fn laufzeit(&mut self) -> Result<(), ladepfad::Befund> {
        super::windows::laufzeit_pruefen()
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

    fn datei_lesen(&mut self, pfad: &Path, leser: &[&str]) -> Result<String, Fehler> {
        let leser = leser
            .iter()
            .map(|l| Sid::aus_text(l))
            .collect::<Result<Vec<_>, _>>()?;
        let f = winsys::verwaltet_oeffnen_leser(pfad, Art::Datei, &leser)?;
        sddl_von_griff(&f)
    }

    fn liste_tauschen(
        &mut self,
        pfad: &Path,
        ordner: bool,
        wenn: &dyn Fn(&str) -> bool,
        neu: &str,
    ) -> Result<Getauscht, Fehler> {
        let zugriff = READ_CONTROL | WRITE_DAC | FILE_READ_ATTRIBUTES | SYNCHRONIZE;
        let f = if ordner {
            ordner_ohne_umweg(pfad, zugriff)?
        } else {
            datei_ohne_umweg(pfad, zugriff)?
        };
        let ist = sddl_von_griff(&f)?;
        if !wenn(&ist) {
            return Ok(Getauscht::Nein(ist));
        }
        let d = Deskriptor::aus(neu)?;
        // SAFETY: `f` is open with `WRITE_DAC`; `d` is a descriptor of `ConvertStringSecurityDescriptorToSecurityDescriptorW` that
        // lives for the call, the system only reads it. Only the DACL of this one object is written, protected; the owner stays.
        // The call walks no entry below it and follows no path.
        if unsafe { SetKernelObjectSecurity(f.as_raw_handle(), DACL | DACL_GESCHUETZT, d.0) } == 0 {
            return Err(os(letzter()));
        }
        Ok(Getauscht::Ja(sddl_von_griff(&f)?))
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
                Objekt::Provider => FwpmProviderGetSecurityInfoByKey0(
                    e,
                    std::ptr::null(),
                    DACL,
                    o,
                    g,
                    &raw mut dacl,
                    s,
                    &raw mut sd,
                ),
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
                Objekt::Provider => {
                    FwpmProviderSetSecurityInfoByKey0(e, std::ptr::null(), DACL, o, g, liste, s)
                }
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

    fn datei_entfernen(
        &mut self,
        pfad: &Path,
        eigen: &dyn Fn(&str) -> bool,
        inhalt: Option<&[u8]>,
    ) -> Result<Entfernt, Fehler> {
        let f = match OpenOptions::new()
            .access_mode(
                LOESCHEN | READ_CONTROL | FILE_READ_DATA | FILE_READ_ATTRIBUTES | SYNCHRONIZE,
            )
            .share_mode(NUR_LESEN_TEILEN)
            // a folder of that name opens as well and is then refused as another art
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(pfad)
        {
            Ok(f) => f,
            Err(e) => {
                return match aus_io(&e) {
                    Fehler::Os(einrichten::DATEI_FEHLT | einrichten::WEG_FEHLT) => {
                        Ok(Entfernt::Fehlt)
                    }
                    f => Err(f),
                };
            }
        };
        let m = f.metadata().map_err(|e| aus_io(&e))?;
        if m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(Fehler::Umgelenkt);
        }
        if !m.is_file() {
            return Err(Fehler::Art);
        }
        winsys::nicht_umgelenkt(pfad, &f)?;
        if !eigen(&sddl_von_griff(&f)?) {
            return Ok(Entfernt::Fremd);
        }
        if let Some(inhalt) = inhalt {
            // the content up to one byte more than `inhalt`: a longer file differs as well
            let mut gelesen = Vec::with_capacity(inhalt.len() + 1);
            (&f).take(u64::try_from(inhalt.len()).map_or(u64::MAX, |n| n.saturating_add(1)))
                .read_to_end(&mut gelesen)
                .map_err(|e| aus_io(&e))?;
            if gelesen != inhalt {
                return Ok(Entfernt::Fremd);
            }
        }
        let loeschen: u8 = 1;
        // SAFETY: `f` is open with `DELETE`; `loeschen` is a FILE_DISPOSITION_INFO of one byte and lives for the call. The file
        // goes when the handle closes; it shares no writing, so the content read above is the content that goes.
        if unsafe {
            SetFileInformationByHandle(
                f.as_raw_handle(),
                LOESCHVERMERK,
                (&raw const loeschen).cast(),
                1,
            )
        } == 0
        {
            return Err(os(letzter()));
        }
        drop(f);
        Ok(Entfernt::Ja)
    }

    /// The folder by its path as `ordner_entfernen` opens it (no reparse point, a folder, not redirected), with the right to
    /// list it; the names come from its handle (`eintraege`), and the handle closes before the return.
    fn namen_lesen(&mut self, pfad: &Path) -> Result<Vec<String>, Fehler> {
        let f = match ordner_ohne_umweg(
            pfad,
            READ_CONTROL | FILE_READ_ATTRIBUTES | FILE_LIST_DIRECTORY | SYNCHRONIZE,
        ) {
            Ok(f) => f,
            Err(Fehler::Fehlt | Fehler::Os(einrichten::DATEI_FEHLT | einrichten::WEG_FEHLT)) => {
                return Ok(Vec::new());
            }
            Err(e) => return Err(e),
        };
        Ok(eintraege(&f)?
            .into_iter()
            .filter(|(name, _)| einrichten::name_gut(name))
            .filter_map(|(name, _)| String::from_utf16(&name).ok())
            .collect())
    }

    type Baum = WinBaum;

    fn baum_pruefen(
        &mut self,
        pfad: &Path,
        wurzel: &dyn Fn(&str) -> bool,
        eintrag: &dyn Fn(&str) -> bool,
    ) -> Result<Geprueft<WinBaum>, Fehler> {
        // turned on before the first open, back when the tree drops (after every handle in it has closed)
        let rechte = Sicherungsrechte::an()?;
        // the root by its path, as `ordner_entfernen` opens a folder: no reparse point, a folder, not redirected
        let f = match ordner_ohne_umweg(pfad, BAUM_ZUGRIFF) {
            Ok(f) => f,
            Err(Fehler::Fehlt | Fehler::Os(einrichten::DATEI_FEHLT | einrichten::WEG_FEHLT)) => {
                return Ok(Geprueft::Fehlt);
            }
            Err(e) => return Err(e),
        };
        if !wurzel(&sddl_von_griff(&f)?) {
            return Ok(Geprueft::Fremd);
        }
        let mut zahl = 0;
        let Some(kinder) = einlesen(&f, 1, &mut zahl, eintrag)? else {
            return Ok(Geprueft::Fremd);
        };
        Ok(Geprueft::Bereit {
            zahl,
            baum: WinBaum {
                wurzel: f,
                kinder,
                rechte,
            },
        })
    }

    fn baum_loeschen(&mut self, baum: WinBaum) -> Result<Entfernt, Fehler> {
        let WinBaum {
            wurzel,
            kinder,
            rechte,
        } = baum;
        let ende = baum_weg(wurzel, kinder);
        // every handle of the tree has closed in `baum_weg`; only now do the privileges go back
        drop(rechte);
        ende
    }

    fn loeschen_melden(&mut self, daten: &[u8; 12]) -> Result<(), Fehler> {
        ereignis_schreiben(einrichten::LOESCHEN_ID, EREIGNIS_INFO, daten).map_err(os)
    }

    /// `winsys::installer_freigaben_setzen` and `winsys::installer_freigaben_entfernen`, under `SYSTEM`: the folder of the
    /// profiles comes from the registry, never from the profile of this process.
    fn einschluss_eintraege(&mut self, setzen: bool) -> Result<(), Fehler> {
        if setzen {
            winsys::installer_freigaben_setzen()
        } else {
            winsys::installer_freigaben_entfernen()
        }
    }

    fn wfp_filter_austragen(&mut self) -> Result<Entfernt, Fehler> {
        let e = self.engine()?;
        let mut rest = false;
        for schicht in [SCHICHT_V4, SCHICHT_V6] {
            let vorlage = FilterVorlage {
                provider_key: std::ptr::null(),
                layer_key: schicht,
                aufzaehlungsart: FWP_FILTER_ENUM_OVERLAPPING,
                flags: 0,
                anbieter_vorlage: std::ptr::null(),
                anzahl_bedingungen: 0,
                bedingungen: std::ptr::null(),
                aktion_maske: 0xFFFF_FFFF,
                callout_key: std::ptr::null(),
            };
            let mut griff: Handle = std::ptr::null_mut();
            // SAFETY: an open session of the engine; `vorlage` names one of the two connect layers and lives for the call;
            // the handle goes into a `FilterAufzaehlung` at once.
            let rc = unsafe { FwpmFilterCreateEnumHandle0(e, &raw const vorlage, &raw mut griff) };
            if rc != 0 {
                return Err(Fehler::Os(rc.cast_signed()));
            }
            let aufzaehlung = FilterAufzaehlung { engine: e, griff };
            loop {
                let mut eintraege: *mut *mut FilterObjekt = std::ptr::null_mut();
                let mut zurueck = 0u32;
                // SAFETY: an open session and a live enumeration handle; `eintraege` receives one array of pointers from
                // the engine, each pointing at one `FWPM_FILTER0` the engine owns until `FwpmFreeMemory0` below; freed once.
                let rc = unsafe {
                    FwpmFilterEnum0(
                        e,
                        aufzaehlung.griff,
                        64,
                        &raw mut eintraege,
                        &raw mut zurueck,
                    )
                };
                if rc != 0 {
                    return Err(Fehler::Os(rc.cast_signed()));
                }
                let n = usize::try_from(zurueck).unwrap_or(0);
                for i in 0..n {
                    // SAFETY: the engine wrote `zurueck` pointers at `eintraege`; `i` is below `n` (checked above).
                    let f = unsafe { eintraege.add(i).read() };
                    // SAFETY: `f` is one of the pointers the engine just wrote; it points at a live `FWPM_FILTER0` until
                    // `FwpmFreeMemory0` below.
                    let (schluessel, sub) = unsafe { ((*f).filter_key, (*f).sublayer_key) };
                    if sub != SUBLAYER_GUID {
                        continue;
                    }
                    // SAFETY: an open session of the engine; `schluessel` is the key of one of its own filters, live until
                    // the delete below.
                    if unsafe { FwpmFilterDeleteByKey0(e, &raw const schluessel) } != 0 {
                        rest = true;
                    }
                }
                if n > 0 {
                    // SAFETY: the array came from `FwpmFilterEnum0` above and is freed once, here; the entries it pointed
                    // at (not the array itself) stay the engine's own memory.
                    unsafe { FwpmFreeMemory0((&raw mut eintraege).cast()) };
                }
                if zurueck < 64 {
                    break;
                }
            }
            // `aufzaehlung` drops here, closing the handle before the next layer (or the return below)
        }
        if rest {
            Ok(Entfernt::NichtLeer)
        } else {
            // every filter of the own sublayer went, or there was none to begin with — also when the sublayer itself does
            // not exist, since then no filter could ever reference it; `wfp_sublayer_austragen` tells the two cases apart
            Ok(Entfernt::Ja)
        }
    }

    fn wfp_sublayer_austragen(&mut self) -> Result<Entfernt, Fehler> {
        let e = self.engine()?;
        // SAFETY: an open session of the engine; `SUBLAYER_GUID` is a GUID constant and lives for the call.
        let rc = unsafe { FwpmSubLayerDeleteByKey0(e, &raw const SUBLAYER_GUID) };
        match rc {
            0 => Ok(Entfernt::Ja),
            FWP_E_SUBLAYER_NOT_FOUND => Ok(Entfernt::Fehlt),
            FWP_E_IN_USE => Ok(Entfernt::NichtLeer),
            c => Err(Fehler::Os(c.cast_signed())),
        }
    }

    fn wfp_provider_austragen(&mut self) -> Result<Entfernt, Fehler> {
        let e = self.engine()?;
        // SAFETY: an open session of the engine; `PROVIDER_GUID` is a GUID constant and lives for the call.
        let rc = unsafe { FwpmProviderDeleteByKey0(e, &raw const PROVIDER_GUID) };
        match rc {
            0 => Ok(Entfernt::Ja),
            FWP_E_PROVIDER_NOT_FOUND => Ok(Entfernt::Fehlt),
            FWP_E_IN_USE => Ok(Entfernt::NichtLeer),
            c => Err(Fehler::Os(c.cast_signed())),
        }
    }
}

/// A tree read and checked whole by [`System::baum_pruefen`]: the root and every entry below it open without sharing
/// deletion, and the privileges of a backup on. The fields drop in their order: first every handle, then the privileges; a tree
/// that drops without [`System::baum_loeschen`] deletes nothing.
pub struct WinBaum {
    wurzel: File,
    kinder: Vec<Knoten>,
    rechte: Sicherungsrechte,
}

/// Deletes the checked tree: the entries `kinder`, the deepest first, then the root `wurzel`; every handle has closed when the
/// function returns.
fn baum_weg(wurzel: File, kinder: Vec<Knoten>) -> Result<Entfernt, Fehler> {
    if !loeschen(kinder)? {
        return Ok(Entfernt::NichtLeer);
    }
    match markieren(&wurzel) {
        Ok(()) => {}
        Err(ERROR_DIR_NOT_EMPTY) => return Ok(Entfernt::NichtLeer),
        Err(c) => return Err(os(c)),
    }
    drop(wurzel);
    Ok(Entfernt::Ja)
}

/// Writes the event of the run: source `wb-plattform`, [`einrichten::ereignis_id`] of the exit code (200 plus the code) as the
/// event ID, type information for 0 and error otherwise, the fixed line of the ID as the first insertion string
/// ([`einrichten::ereignis_zeile`]), the 8 bytes of [`einrichten::ereignisdaten`]. The error is the Win32 code.
fn ereignis(modus: Modus, ende: &Ende) -> Result<(), u32> {
    let art = if ende.code == 0 {
        EREIGNIS_INFO
    } else {
        EREIGNIS_FEHLER
    };
    ereignis_schreiben(
        einrichten::ereignis_id(ende.code),
        art,
        &einrichten::ereignisdaten(modus, ende.zahl),
    )
}

/// Writes one event of the source `wb-plattform` with the ID `id`, the type `art`, the fixed line of the ID as the first and
/// only insertion string ([`einrichten::ereignis_zeile`]; a message file that reports `%1` shows it) and the bytes `daten`
/// (the event of the run, and [`einrichten::LOESCHEN_ID`] before a tree goes). The error is the Win32 code.
fn ereignis_schreiben(id: u32, art: u16, daten: &[u8]) -> Result<(), u32> {
    let groesse = u32::try_from(daten.len()).map_err(|_| 0u32)?;
    let quelle = breit(std::ffi::OsStr::new("wb-plattform")).map_err(|_| 0u32)?;
    let zeile = einrichten::ereignis_zeile(id).unwrap_or_default();
    let zeile = breit(std::ffi::OsStr::new(&zeile)).map_err(|_| 0u32)?;
    let texte = [zeile.as_ptr()];
    // SAFETY: the local machine (null); `quelle` ends with NUL and lives for the call; the handle is closed below.
    let h = unsafe { RegisterEventSourceW(std::ptr::null(), quelle.as_ptr()) };
    if h.is_null() {
        return Err(letzter());
    }
    // SAFETY: `h` is the open source; no user SID; `texte` holds one pointer to `zeile`, which ends with NUL, and both live
    // for the call; `daten` holds `groesse` bytes and lives for the call.
    let ok = unsafe {
        ReportEventW(
            h,
            art,
            0,
            id,
            std::ptr::null(),
            1,
            groesse,
            texte.as_ptr(),
            daten.as_ptr().cast(),
        )
    };
    let code = letzter();
    // SAFETY: the handle came from `RegisterEventSourceW` and is closed once, here.
    unsafe { DeregisterEventSource(h) };
    if ok == 0 { Err(code) } else { Ok(()) }
}

/// The setup under Windows: the course of [`einrichten::ausfuehren`]; its line on stderr and its event; the exit code is the code
/// of the run. The search for libraries (`dllsuche`, 5 when it cannot be set) is the first step of `main` (`src/main.rs`), for the
/// setup and the service alike; alt: it was the first step here and the service ran without it.
#[must_use]
pub fn programm(modus: Modus) -> ExitCode {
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

    /// A fresh folder of the test below the folder of temporary files, by its long final path: the variable `TEMP` may name it
    /// in another form (a short 8.3 name, as on the hosted runners of the CI), and the paths of this module count every other
    /// form as redirected.
    fn ordner(name: &str) -> PathBuf {
        let tmp = std::env::temp_dir();
        let griff = winsys::ordner_oeffnen(Path::new(
            tmp.to_str().expect("UTF-8").trim_end_matches('\\'),
        ))
        .expect("temp folder");
        let lang = winsys::kanonisch(&griff).expect("final path");
        let p = PathBuf::from(lang.strip_prefix(r"\\?\").expect("prefix")).join(format!(
            "plattform-einrichten-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir(&p).expect("folder");
        p
    }

    /// An own list: `SYSTEM` and the own user full access, protected. Run as `SYSTEM` the own user is `SYSTEM`, and the list has
    /// one entry: two equal entries would be one on the folder (Windows joins them), so a test that counts the entries of the
    /// list it wrote failed under `SYSTEM` alone.
    fn eigene_liste() -> String {
        let sid = dienstrahmen::sys::eigene_sid().expect("own SID");
        if sid.eq_ignore_ascii_case(SYSTEM_SID) {
            "D:P(A;OICI;FA;;;SY)".to_owned()
        } else {
            format!("D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;{sid})")
        }
    }

    /// The SID of `SYSTEM` (`SY` in a list).
    const SYSTEM_SID: &str = "S-1-5-18";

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

    /// The setter of the readers on one handle: nothing is written when the check does not hold; otherwise the new DACL stands
    /// and is read back; a junction, a file with a second name and the wrong art are refused before anything is written.
    #[test]
    fn liste_tauschen_am_griff() {
        let basis = ordner("tauschen");
        let mut s = WinEinrichtung::default();
        let alt = eigene_liste();
        let neu = format!("{alt}(A;;FR;;;BU)");
        let o = basis.join("halter");
        s.ordner_anlegen(&o, &alt).expect("make");
        let d = basis.join("halter.json");
        assert_eq!(s.datei_anlegen(&d, &alt, b"{}"), Ok(true));
        for (p, ordner) in [(&o, true), (&d, false)] {
            let vorher = if ordner {
                s.ordner_lesen(p).expect("list")
            } else {
                sddl_von_griff(&File::open(p).expect("open")).expect("list")
            };
            assert!(matches!(
                s.liste_tauschen(p, ordner, &|_| false, &neu),
                Ok(Getauscht::Nein(ref ist)) if *ist == vorher
            ));
            let Ok(Getauscht::Ja(zurueck)) = s.liste_tauschen(p, ordner, &|_| true, &neu) else {
                panic!("not written: {}", p.display());
            };
            eprintln!("GEMESSEN tauschen {zurueck}");
            assert!(zurueck.contains(";;;BU)"), "{zurueck}");
            // the wrong art
            assert_eq!(
                s.liste_tauschen(p, !ordner, &|_| true, &neu),
                Err(Fehler::Art)
            );
        }
        // a second name of the file
        std::fs::hard_link(&d, basis.join("zweiter")).expect("link");
        assert_eq!(
            s.liste_tauschen(&d, false, &|_| true, &neu),
            Err(Fehler::Art)
        );
        // a junction
        let ziel = basis.join("ziel");
        std::fs::create_dir(&ziel).expect("target");
        let link = basis.join("umweg");
        let rc = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(&link)
            .arg(&ziel)
            .output()
            .expect("mklink");
        assert!(rc.status.success(), "mklink");
        assert_eq!(
            s.liste_tauschen(&link, true, &|_| true, &neu),
            Err(Fehler::Umgelenkt)
        );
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
    fn datei_entfernen_nur_eigen_und_mit_dem_inhalt() {
        let basis = ordner("datei-entfernen");
        let p = basis.join("halter.json");
        let mut s = WinEinrichtung::default();
        assert_eq!(
            s.datei_entfernen(&p, &|_| true, Some(b"eins".as_slice())),
            Ok(Entfernt::Fehlt)
        );
        assert_eq!(s.datei_anlegen(&p, &eigene_liste(), b"eins"), Ok(true));
        // another list, another content, a longer and a shorter one: the file stays
        assert_eq!(
            s.datei_entfernen(&p, &|_| false, Some(b"eins".as_slice())),
            Ok(Entfernt::Fremd)
        );
        assert_eq!(
            s.datei_entfernen(&p, &|_| true, Some(b"zwei".as_slice())),
            Ok(Entfernt::Fremd)
        );
        assert_eq!(
            s.datei_entfernen(&p, &|_| true, Some(b"ein".as_slice())),
            Ok(Entfernt::Fremd)
        );
        assert_eq!(
            s.datei_entfernen(&p, &|_| true, Some(b"einsx".as_slice())),
            Ok(Entfernt::Fremd)
        );
        assert!(p.is_file());
        assert_eq!(
            s.datei_entfernen(&p, &|_| true, Some(b"eins".as_slice())),
            Ok(Entfernt::Ja)
        );
        assert!(!p.exists());
        // without a content to compare (`--entfernen --alles`): any content of the own list goes
        assert_eq!(s.datei_anlegen(&p, &eigene_liste(), b"anders"), Ok(true));
        assert_eq!(s.datei_entfernen(&p, &|_| false, None), Ok(Entfernt::Fremd));
        assert_eq!(s.datei_entfernen(&p, &|_| true, None), Ok(Entfernt::Ja));
        assert!(!p.exists());
        // a folder of that name is not a file
        std::fs::create_dir(&p).expect("folder");
        assert_eq!(
            s.datei_entfernen(&p, &|_| true, Some(b"".as_slice())),
            Err(Fehler::Art)
        );
        std::fs::remove_dir_all(&basis).expect("remove");
    }

    /// A junction `link` to `ziel` (`mklink /J`, no right of an administrator needed).
    fn junction(link: &Path, ziel: &Path) {
        let rc = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(link)
            .arg(ziel)
            .output()
            .expect("mklink");
        assert!(rc.status.success(), "mklink");
    }

    /// The owner that this process gives a new object, read from a probe folder in `basis`: the user for a standard account,
    /// `BA` for an elevated administrator and for `SYSTEM` (the default owner of their tokens). Why: a folder an elevated
    /// administrator made in a Windows VM had the list `O:BAD:P(...)`, so a comparison with the own SID failed there. The tests of a
    /// tree compare the owner of each entry with it, so they hold under each of these accounts; the course compares with the SID of
    /// the holder.
    fn besitzer_neuer_objekte(basis: &Path) -> String {
        let p = basis.join("besitzer-probe");
        std::fs::create_dir(&p).expect("probe folder");
        let f = ordner_ohne_umweg(&p, READ_CONTROL).expect("open probe");
        let sddl = sddl_von_griff(&f).expect("list of the probe");
        drop(f);
        std::fs::remove_dir(&p).expect("remove probe");
        sddl_lesen(&sddl)
            .and_then(|b| b.besitzer)
            .expect("owner of the probe")
    }

    impl WinEinrichtung {
        /// Both phases in one call, as the course runs them without the event between.
        fn baum_entfernen(
            &mut self,
            pfad: &Path,
            wurzel: &dyn Fn(&str) -> bool,
            eintrag: &dyn Fn(&str) -> bool,
        ) -> Result<Entfernt, Fehler> {
            match self.baum_pruefen(pfad, wurzel, eintrag)? {
                Geprueft::Fehlt => Ok(Entfernt::Fehlt),
                Geprueft::Fremd => Ok(Entfernt::Fremd),
                Geprueft::Bereit { baum, .. } => self.baum_loeschen(baum),
            }
        }
    }

    /// A tree of the form of the data of the holder: files, a folder of an account with a file, a deeper folder, a read-only file
    /// (seven entries below the root).
    fn baum(wurzel: &Path) {
        std::fs::create_dir(wurzel).expect("root");
        std::fs::write(wurzel.join("modell.x"), b"x\n").expect("file");
        let konto = wurzel.join("S-1-5-21-1-2-3-1001");
        std::fs::create_dir_all(konto.join("tief").join("tiefer")).expect("folders");
        std::fs::write(konto.join("anmeldung.copilot"), b"y\n").expect("file");
        std::fs::write(konto.join("tief").join("tiefer").join("z"), b"z").expect("file");
        let nur_lesen = wurzel.join("nur-lesen");
        std::fs::write(&nur_lesen, b"r").expect("file");
        let mut r = std::fs::metadata(&nur_lesen).expect("meta").permissions();
        r.set_readonly(true);
        std::fs::set_permissions(&nur_lesen, r).expect("read-only");
    }

    #[test]
    fn baum_entfernen_nimmt_alles_unter_einer_eigenen_wurzel() {
        let basis = ordner("baum");
        let w = basis.join("geheim");
        baum(&w);
        let mut s = WinEinrichtung::default();
        let sid = besitzer_neuer_objekte(&basis);
        let eigen = |ist: &str| einrichten::besitzer_ist(ist, &sid);
        // a root not own, or one entry not own: everything stays
        assert_eq!(
            s.baum_entfernen(&w, &|_| false, &eigen),
            Ok(Entfernt::Fremd)
        );
        assert_eq!(
            s.baum_entfernen(&w, &eigen, &|_| false),
            Ok(Entfernt::Fremd)
        );
        assert!(w.join("nur-lesen").is_file());
        // the check counts every entry below the root; a checked tree that drops deletes nothing
        match s.baum_pruefen(&w, &eigen, &eigen) {
            Ok(Geprueft::Bereit { zahl, baum }) => {
                assert_eq!(zahl, 7);
                drop(baum);
            }
            _ => panic!("checked tree"),
        }
        assert!(
            w.join("S-1-5-21-1-2-3-1001")
                .join("tief")
                .join("tiefer")
                .join("z")
                .is_file()
        );
        assert_eq!(s.baum_entfernen(&w, &eigen, &eigen), Ok(Entfernt::Ja));
        assert!(!w.exists());
        assert_eq!(s.baum_entfernen(&w, &eigen, &eigen), Ok(Entfernt::Fehlt));
        // a file is no root
        std::fs::write(&w, b"x").expect("file");
        assert_eq!(s.baum_entfernen(&w, &eigen, &eigen), Err(Fehler::Art));
        std::fs::remove_dir_all(&basis).expect("remove");
    }

    /// A junction inside the tree goes as itself; its target and everything in it stay. A junction as the root ends with
    /// `Fehler::Umgelenkt` and removes nothing.
    #[test]
    fn baum_entfernen_folgt_keiner_junction() {
        let basis = ordner("baum-junction");
        let ziel = basis.join("ziel");
        std::fs::create_dir(&ziel).expect("target");
        std::fs::write(ziel.join("bleibt"), b"b").expect("file");
        let w = basis.join("protokoll");
        baum(&w);
        junction(&w.join("link"), &ziel);
        junction(
            &w.join("S-1-5-21-1-2-3-1001").join("tief").join("link"),
            &ziel,
        );
        let mut s = WinEinrichtung::default();
        let sid = besitzer_neuer_objekte(&basis);
        let eigen = |ist: &str| einrichten::besitzer_ist(ist, &sid);
        assert_eq!(s.baum_entfernen(&w, &eigen, &eigen), Ok(Entfernt::Ja));
        assert!(!w.exists());
        assert!(ziel.join("bleibt").is_file());
        // the root itself a junction: nothing goes, neither the junction nor the target
        let link = basis.join("geheim");
        junction(&link, &ziel);
        assert_eq!(
            s.baum_entfernen(&link, &eigen, &eigen),
            Err(Fehler::Umgelenkt)
        );
        assert!(ziel.join("bleibt").is_file());
        // a root below a junction on the way is redirected as well
        assert_eq!(
            s.baum_entfernen(&link.join("unter"), &eigen, &eigen),
            Ok(Entfernt::Fehlt)
        );
        std::fs::create_dir(ziel.join("unter")).expect("folder");
        assert_eq!(
            s.baum_entfernen(&link.join("unter"), &eigen, &eigen),
            Err(Fehler::Umgelenkt)
        );
        assert!(ziel.join("unter").is_dir());
        std::fs::remove_dir(&link).expect("remove junction");
        std::fs::remove_dir_all(&basis).expect("remove");
    }

    /// Only the open handles count: an entry that is held open elsewhere without sharing deletion stops the delete before anything
    /// goes (the check opens every entry first).
    #[test]
    fn baum_entfernen_nimmt_nichts_wenn_ein_eintrag_nicht_zu_oeffnen_ist() {
        use std::os::windows::fs::OpenOptionsExt as _;
        let basis = ordner("baum-offen");
        let w = basis.join("geheim");
        baum(&w);
        let gehalten = OpenOptions::new()
            .read(true)
            .share_mode(NUR_LESEN_TEILEN)
            .open(w.join("modell.x"))
            .expect("hold");
        let mut s = WinEinrichtung::default();
        let sid = besitzer_neuer_objekte(&basis);
        let eigen = |ist: &str| einrichten::besitzer_ist(ist, &sid);
        assert!(matches!(
            s.baum_entfernen(&w, &eigen, &eigen),
            Err(Fehler::Os(_))
        ));
        assert!(
            w.join("S-1-5-21-1-2-3-1001")
                .join("anmeldung.copilot")
                .is_file()
        );
        drop(gehalten);
        assert_eq!(s.baum_entfernen(&w, &eigen, &eigen), Ok(Entfernt::Ja));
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
