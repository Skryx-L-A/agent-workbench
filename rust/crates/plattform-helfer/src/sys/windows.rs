//! Windows: the admin helper in the service frame, and its system part (contract `rust/spec/windows-einschluss/README.md`,
//! section "Admin-Helfer"). Every `unsafe` of the crate stands here; every block names what it relies on. The values of the
//! declarations below are the values of the Windows SDK (`winnt.h`, `winerror.h`, `fwpmtypes.h`, `accctrl.h`).
//!
//! Rules of the module: every handle goes into an [`OwnedHandle`] at once; memory of `LocalAlloc` is freed with `LocalFree`
//! and memory of the filter engine with `FwpmFreeMemory0`, each in the function that got it; the list of the loopback
//! exceptions comes from the process heap and is freed with `HeapFree` (measured on 18.11.2026 with the prototype of the
//! helper).
//!
//! - The frame (`dienstrahmen`): the dispatcher with the one service `wb-helfer`, the handler, the states, the stop event,
//!   the pipe with [`FILE_FLAG_FIRST_PIPE_INSTANCE`](dienstrahmen::pipe::FILE_FLAG_FIRST_PIPE_INSTANCE) and one thread per
//!   connection.
//! - The check before the pipe ([`Helfer::pruefen`]): the SID of the account of the platform service
//!   ([`helfer::PLATTFORMKONTO`]). Without it the access list of the pipe would have no allowed caller, so the helper ends
//!   with [`super::KONTO_FEHLT`] and never opens the pipe.
//! - The step before `SERVICE_RUNNING` ([`Helfer::vorbereiten`]): the one entry `FR` for the capability of the workbench on
//!   `\\.\MountPointManager`, only when it is missing. It holds until the next start of the system, which is why the helper
//!   (`start= auto`) looks every time it starts. A failure writes an event and does not end the service: without the helper
//!   no project could be made at all, while the missing entry costs the agent only the final path of a folder.
//! - A connection ([`Helfer::bedienen`]): the course of [`helfer::bedienen`] against [`WinLage`], the state of the system.
//!   Stage 1 is measured twice, through the impersonation of the client and through the token of its process.

use std::ffi::c_void;
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle};
use std::process::ExitCode;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use dienstrahmen::ereignis::Ereignistyp;
use dienstrahmen::sys::{self, Dienst, Stop, WinVerbindung, protokoll_ereignis_von, sid_text};
use dienstrahmen::{Aufrufer, Lesen, Startfehler, Verbindung};

use crate::dienst::{
    self as helfer, Antwort, Ausgang, Ausnahme, Bedingung, Bedingungswert, Eintrag, FWP_SID,
    Helferverbindung, Lage, Sperren,
};
use crate::schluessel::{self, Guid};
use crate::zeile::Sid;

/// A handle of the system (`HANDLE`).
type Handle = RawHandle;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateFileW(
        name: *const u16,
        zugriff: u32,
        teilen: u32,
        sicherheit: *const c_void,
        erzeugen: u32,
        flaggen: u32,
        vorlage: Handle,
    ) -> Handle;
    fn OpenProcess(zugriff: u32, erben: i32, pid: u32) -> Handle;
    fn LocalFree(speicher: *mut c_void) -> *mut c_void;
    fn GetProcessHeap() -> Handle;
    fn HeapFree(heap: Handle, flaggen: u32, speicher: *mut c_void) -> i32;
    fn GetSystemTimeAsFileTime(zeit: *mut u64);
    fn GetProcessTimes(
        prozess: Handle,
        erzeugt: *mut u64,
        beendet: *mut u64,
        kern: *mut u64,
        nutzer: *mut u64,
    ) -> i32;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn OpenProcessToken(prozess: Handle, zugriff: u32, token: *mut Handle) -> i32;
    fn LookupAccountNameW(
        system: *const u16,
        konto: *const u16,
        sid: *mut c_void,
        sid_laenge: *mut u32,
        bereich: *mut u16,
        bereich_laenge: *mut u32,
        art: *mut i32,
    ) -> i32;
    fn ConvertStringSidToSidW(text: *const u16, sid: *mut *mut c_void) -> i32;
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
    fn SetSecurityInfo(
        griff: Handle,
        art: i32,
        teile: u32,
        besitzer: *const c_void,
        gruppe: *const c_void,
        dacl: *const c_void,
        sacl: *const c_void,
    ) -> u32;
    fn SetEntriesInAclW(
        anzahl: u32,
        eintraege: *const ExplizitZugriff,
        alt: *const c_void,
        neu: *mut *mut c_void,
    ) -> u32;
    fn GetAce(acl: *const c_void, nummer: u32, ace: *mut *mut c_void) -> i32;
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

// The filter engine (`fwpuclnt.dll` in System32) and the loopback exceptions (`FirewallAPI.dll`). `raw-dylib`, the pattern of
// `plattform/src/sys/einrichten_windows.rs`: no import library is needed.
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
    fn FwpmFilterCreateEnumHandle0(
        engine: Handle,
        vorlage: *const c_void,
        aufzaehlung: *mut Handle,
    ) -> u32;
    fn FwpmFilterEnum0(
        engine: Handle,
        aufzaehlung: Handle,
        verlangt: u32,
        filter: *mut *mut *mut FwpmFilter,
        geliefert: *mut u32,
    ) -> u32;
    fn FwpmFilterDestroyEnumHandle0(engine: Handle, aufzaehlung: Handle) -> u32;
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
type ListeHolen = unsafe extern "system" fn(anzahl: *mut u32, sids: *mut *mut SidUndFlags) -> u32;
/// `NetworkIsolationSetAppContainerConfig` (`netfw.h`):
/// `DWORD (DWORD dwNumPublicAppCs, PSID_AND_ATTRIBUTES appContainerSids)`.
type ListeSetzen = unsafe extern "system" fn(anzahl: u32, sids: *const SidUndFlags) -> u32;

/// The two functions of `firewallapi.dll` the helper calls.
#[derive(Clone, Copy)]
struct Firewallapi {
    holen: ListeHolen,
    setzen: ListeSetzen,
}

/// `firewallapi.dll`, loaded at run time from System32 together with what it needs, once per process; `Err` holds the Win32 code
/// of the failed load or [`FUNKTION_FEHLT`], and the first failure writes event [`EREIGNIS_FIREWALLAPI`]. The library is no
/// static import: the loader would resolve its own imports (`fwbase.dll`) through the folder of the program before `main` runs
/// (block of 12.12.2026, contract `windows-einschluss`, addendum "DLL-Suche im Dienstweg", point 3). The handle stays loaded
/// until the end of the process.
fn firewallapi() -> Result<Firewallapi, u32> {
    static FIREWALLAPI: OnceLock<Result<Firewallapi, u32>> = OnceLock::new();
    *FIREWALLAPI.get_or_init(|| {
        let geladen = firewallapi_laden();
        if let Err(code) = geladen {
            Helfer::ereignis(
                EREIGNIS_FIREWALLAPI,
                &format!("firewallapi_fehlt code=0x{code:08X}"),
            );
        }
        geladen
    })
}

/// The load of [`firewallapi`].
fn firewallapi_laden() -> Result<Firewallapi, u32> {
    let name = breit("firewallapi.dll");
    // SAFETY: `name` ends with NUL; the reserved file handle is null as the API demands.
    let modul = unsafe { LoadLibraryExW(name.as_ptr(), std::ptr::null_mut(), NUR_SYSTEM32) };
    if modul.is_null() {
        return Err(io::Error::last_os_error()
            .raw_os_error()
            .map_or(0, i32::cast_unsigned));
    }
    // SAFETY: `modul` is the loaded library and stays loaded; the name ends with NUL.
    let holen = unsafe {
        GetProcAddress(
            modul,
            c"NetworkIsolationGetAppContainerConfig".as_ptr().cast(),
        )
    };
    // SAFETY: `modul` is the loaded library and stays loaded; the name ends with NUL.
    let setzen = unsafe {
        GetProcAddress(
            modul,
            c"NetworkIsolationSetAppContainerConfig".as_ptr().cast(),
        )
    };
    if holen.is_null() || setzen.is_null() {
        return Err(FUNKTION_FEHLT);
    }
    Ok(Firewallapi {
        // SAFETY: the export of this name has exactly the signature of `ListeHolen` (`netfw.h`); a data pointer and an
        // `extern "system" fn` have the same size on Windows.
        holen: unsafe { std::mem::transmute::<*const c_void, ListeHolen>(holen) },
        // SAFETY: the export of this name has exactly the signature of `ListeSetzen` (`netfw.h`); a data pointer and an
        // `extern "system" fn` have the same size on Windows.
        setzen: unsafe { std::mem::transmute::<*const c_void, ListeSetzen>(setzen) },
    })
}

/// `SID_AND_ATTRIBUTES`.
#[repr(C)]
struct SidUndFlags {
    sid: *mut c_void,
    flags: u32,
}

/// `FWPM_DISPLAY_DATA0`.
#[repr(C)]
#[derive(Clone)]
struct FwpmAnzeige {
    name: *mut u16,
    beschreibung: *mut u16,
}

/// `FWP_BYTE_BLOB`.
#[repr(C)]
#[derive(Clone)]
struct FwpBlob {
    groesse: u32,
    daten: *mut u8,
}

/// `FWP_VALUE0` and `FWP_CONDITION_VALUE0`: the tag of the type and the union, which on this target is eight bytes (a
/// pointer or a 64-bit number).
#[repr(C)]
#[derive(Clone)]
struct FwpWert {
    art: u32,
    wert: u64,
}

/// `FWP_V4_ADDR_AND_MASK`: the address and the mask of a V4 range, both in host order. Only the cases build it: the address
/// form of a block up to 10.12.2026, which stage 6 no longer counts.
#[cfg(test)]
#[repr(C)]
#[derive(Clone)]
struct FwpV4AdrMaske {
    adresse: u32,
    maske: u32,
}

/// `FWP_V6_ADDR_AND_MASK`: the address of a V6 range and the length of its prefix. Only the cases build it, as
/// [`FwpV4AdrMaske`].
#[cfg(test)]
#[repr(C)]
#[derive(Clone)]
struct FwpV6AdrMaske {
    adresse: [u8; 16],
    praefix: u8,
}

/// `FWPM_FILTER_CONDITION0`.
#[repr(C)]
#[derive(Clone)]
struct FwpmBedingung {
    feld: Guid,
    vergleich: u32,
    wert: FwpWert,
}

/// `FWPM_ACTION0`: the type of the action and the union of two keys.
#[repr(C)]
#[derive(Clone)]
struct FwpmAktion {
    art: u32,
    schluessel: Guid,
}

/// `FWPM_FILTER0`, as the filter engine returns it. Only the fields up to [`FwpmFilter::aktion`] are read; the rest stands
/// here so that the layout is the one of the system. The two unions are mirrored by their size and alignment
/// (`rawContext`/`providerContextKey` are 16 bytes aligned to 8).
#[repr(C)]
#[derive(Clone)]
struct FwpmFilter {
    schluessel: Guid,
    anzeige: FwpmAnzeige,
    flaggen: u32,
    provider: *const Guid,
    providerdaten: FwpBlob,
    schicht: Guid,
    sublayer: Guid,
    gewicht: FwpWert,
    bedingungen: u32,
    bedingung: *const FwpmBedingung,
    aktion: FwpmAktion,
    kontext: [u64; 2],
    reserviert: *const Guid,
    kennung: u64,
    wirkgewicht: FwpWert,
}

// The layout of the structure is the one of the SDK on this target: 200 bytes, aligned to 8. A changed field order would
// make the build fail here instead of reading a wrong field at run time.
const _: () = assert!(size_of::<FwpmFilter>() == 200 && align_of::<FwpmFilter>() == 8);
const _: () = assert!(size_of::<FwpmBedingung>() == 40 && size_of::<FwpWert>() == 16);
// `FWP_V4_ADDR_AND_MASK` is two 32-bit numbers, `FWP_V6_ADDR_AND_MASK` sixteen bytes and one more.
#[cfg(test)]
const _: () = assert!(size_of::<FwpV4AdrMaske>() == 8 && align_of::<FwpV4AdrMaske>() == 4);
#[cfg(test)]
const _: () = assert!(size_of::<FwpV6AdrMaske>() == 17 && align_of::<FwpV6AdrMaske>() == 1);

/// `TRUSTEE_W`.
#[repr(C)]
struct Treuhaender {
    mehrfach: *const Treuhaender,
    mehrfach_art: u32,
    form: u32,
    art: u32,
    name: *const c_void,
}

/// `EXPLICIT_ACCESS_W`.
#[repr(C)]
struct ExplizitZugriff {
    rechte: u32,
    modus: u32,
    vererbung: u32,
    treuhaender: Treuhaender,
}

/// `ACL`.
#[repr(C)]
struct Acl {
    fassung: u8,
    s1: u8,
    groesse: u16,
    anzahl: u16,
    s2: u16,
}

/// `ACE_HEADER` with the fields of an `ACCESS_ALLOWED_ACE`: the mask and the first four bytes of the SID.
#[repr(C)]
struct ErlaubtAce {
    art: u8,
    flaggen: u8,
    groesse: u16,
    maske: u32,
    sid: u32,
}

/// `ACCESS_ALLOWED_ACE_TYPE`.
const ACE_ERLAUBT: u8 = 0;
/// `ACCESS_DENIED_ACE_TYPE`.
const ACE_VERBOTEN: u8 = 1;
/// `GRANT_ACCESS` of `ACCESS_MODE`.
const ZUGRIFF_GEBEN: u32 = 1;
/// `NO_INHERITANCE`.
const OHNE_VERERBUNG: u32 = 0;
/// `NO_MULTIPLE_TRUSTEE` of `MULTIPLE_TRUSTEE_OPERATION`.
const EIN_TREUHAENDER: u32 = 0;
/// `TRUSTEE_IS_SID` of `TRUSTEE_FORM`.
const TREUHAENDER_SID: u32 = 0;
/// `TRUSTEE_IS_UNKNOWN` of `TRUSTEE_TYPE`.
const TREUHAENDER_UNBEKANNT: u32 = 0;
/// `SE_FILE_OBJECT` of `SE_OBJECT_TYPE`.
const DATEIOBJEKT: i32 = 1;
/// `DACL_SECURITY_INFORMATION`.
const DACL: u32 = 0x4;
/// `READ_CONTROL`.
const READ_CONTROL: u32 = 0x0002_0000;
/// `WRITE_DAC`.
const WRITE_DAC: u32 = 0x0004_0000;
/// `OPEN_EXISTING`.
const VORHANDEN: u32 = 3;
/// `TOKEN_QUERY`.
const TOKEN_QUERY: u32 = 0x0008;
/// `PROCESS_QUERY_LIMITED_INFORMATION`: enough for the token of another process, and the least that is.
const PROZESS_FRAGEN: u32 = 0x1000;
/// `RPC_C_AUTHN_WINNT`.
const AUTHN_WINNT: u32 = 10;
/// `FWPM_FILTER_FLAG_PERSISTENT` (and `FWPM_SUBLAYER_FLAG_PERSISTENT`), measured on 18.11.2026.
const DAUERHAFT: u32 = 0x0000_0001;
/// `FWP_ACTION_BLOCK`, that is `0x1 | FWP_ACTION_FLAG_TERMINATING`.
const AKTION_BLOCK: u32 = 0x0000_1001;
// The types, comparisons and the flag of the two conditions of a block stand in `dienst` beside the decision
// (`helfer::ist_sperre`), so that it is tested on every system.
/// `FWP_V4_ADDR_MASK` of `FWP_DATA_TYPE`: the type of the value of the address condition of the old V4 block, a pointer to a
/// [`FwpV4AdrMaske`]. Only the cases of the old form use it.
#[cfg(test)]
const FWP_V4_ADDR_MASK: u32 = 0x0000_0100;
/// `FWP_V6_ADDR_MASK` of `FWP_DATA_TYPE`: the same for the old V6 block, a pointer to a [`FwpV6AdrMaske`].
#[cfg(test)]
const FWP_V6_ADDR_MASK: u32 = 0x0000_0101;
/// The loopback range of the old V4 block, `127.0.0.0/8`, in host order. Only the cases of the old form use it.
#[cfg(test)]
const LOOPBACK_V4: u32 = 0x7f00_0000;
/// The mask of [`LOOPBACK_V4`], that is `/8`.
#[cfg(test)]
const MASKE_V4: u32 = 0xff00_0000;
/// The loopback address of the old V6 block, `::1`.
#[cfg(test)]
const LOOPBACK_V6: [u8; 16] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];
/// The prefix length of [`LOOPBACK_V6`], that is `/128`.
#[cfg(test)]
const PRAEFIX_V6: u8 = 128;
/// The filters one call of the enumeration takes at a time.
const JE_RUNDE: u32 = 500;

/// The event id of a failed entry on the device (source `wb-helfer`, log `Application`, type warning).
const EREIGNIS_GERAET: u32 = 20;
/// The event id of a caller that is not the platform service although the access list let it open the pipe.
const EREIGNIS_AUFRUFER: u32 = 21;
/// The event id of a `firewallapi.dll` that cannot be loaded from System32 (text `firewallapi_fehlt code=0x<8 hex>`, at most
/// once per process); the list of the loopback exceptions is then neither read nor written.
const EREIGNIS_FIREWALLAPI: u32 = 22;
/// The most events of [`EREIGNIS_AUFRUFER`] one run of the process writes: a caller that gets this far is `SYSTEM` itself,
/// which should never happen, and no log is worth filling.
const AUFRUFER_EREIGNISSE_MAX: u32 = 16;

/// `text` as a NUL-terminated wide string.
fn breit(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// A handle of the system as an [`OwnedHandle`]; `None` for an invalid handle.
fn besitzen(h: Handle) -> Option<OwnedHandle> {
    if h.is_null() || h.addr() == usize::MAX {
        return None;
    }
    // SAFETY: `h` is a valid handle the caller got from the system and hands over here; it is closed once, with the value.
    Some(unsafe { OwnedHandle::from_raw_handle(h) })
}

/// The last error of the system as a number.
fn letzter() -> u32 {
    io::Error::last_os_error()
        .raw_os_error()
        .map_or(0, i32::unsigned_abs)
}

/// The SID of the account `konto` on this machine (`LookupAccountNameW`), as text.
fn konto_sid(konto: &str) -> io::Result<String> {
    let name = breit(konto);
    // the largest SID is 68 bytes; 256 hold it, aligned to 8 bytes for the structure of a SID
    let mut sid = vec![0_u64; 32];
    let mut laenge = u32::try_from(sid.len() * 8).unwrap_or(0);
    let mut bereich = vec![0_u16; 256];
    let mut bereich_laenge = u32::try_from(bereich.len()).unwrap_or(0);
    let mut art = 0_i32;
    // SAFETY: `name` ends with NUL; `sid` and `bereich` are as long as the two lengths say and live for the call.
    if unsafe {
        LookupAccountNameW(
            std::ptr::null(),
            name.as_ptr(),
            sid.as_mut_ptr().cast(),
            &raw mut laenge,
            bereich.as_mut_ptr(),
            &raw mut bereich_laenge,
            &raw mut art,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the call wrote a valid SID into `sid`, which lives for the call below.
    unsafe { sid_text(sid.as_ptr().cast()) }
}

/// The user SID of the token of the process `pid`, as text; `None` when the process or its token cannot be opened.
fn prozess_sid(pid: u32, bis: u64) -> Option<String> {
    // SAFETY: a process id of the system; the handle goes into an `OwnedHandle` at once.
    let p = besitzen(unsafe { OpenProcess(PROZESS_FRAGEN, 0, pid) })?;
    // the process must be older than the connection; a process id the system gave away again names a process that started
    // after it, and that one is not the caller (finding H-1 of the review of 04.12.2026)
    if prozess_erzeugt(&p)? > bis {
        return None;
    }
    let mut t: Handle = std::ptr::null_mut();
    // SAFETY: a valid process handle with `PROCESS_QUERY_LIMITED_INFORMATION`; `t` receives a new handle.
    if unsafe { OpenProcessToken(p.as_raw_handle(), TOKEN_QUERY, &raw mut t) } == 0 {
        return None;
    }
    sys::token_nutzer(&besitzen(t)?).ok()
}

/// The time the system holds now, as a `FILETIME` in one number.
fn jetzt_als_dateizeit() -> u64 {
    let mut t = 0_u64;
    // SAFETY: the out parameter lives for the call; a `FILETIME` is two 32-bit words, which `u64` holds with the alignment
    // the call needs.
    unsafe { GetSystemTimeAsFileTime(&raw mut t) };
    t
}

/// When the process of `p` was created, as a `FILETIME` in one number; `None` when it cannot be measured.
fn prozess_erzeugt(p: &OwnedHandle) -> Option<u64> {
    let (mut erzeugt, mut beendet, mut kern, mut nutzer) = (0_u64, 0_u64, 0_u64, 0_u64);
    // SAFETY: a valid process handle with `PROCESS_QUERY_LIMITED_INFORMATION`, which is enough for the times; all four out
    // parameters live for the call.
    let ok = unsafe {
        GetProcessTimes(
            p.as_raw_handle(),
            &raw mut erzeugt,
            &raw mut beendet,
            &raw mut kern,
            &raw mut nutzer,
        )
    };
    (ok != 0).then_some(erzeugt)
}

/// The capability SID of the name `name` (`DeriveCapabilitySidsFromName`), as text; exactly one capability SID belongs to one
/// name.
fn faehigkeit_sid(name: &str) -> Option<String> {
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
                // SAFETY: the SID of the call, valid until its `LocalFree` below.
                aus = unsafe { sid_text(sid) }.ok();
            }
            // SAFETY: as above.
            unsafe { LocalFree(sid) };
        }
        // SAFETY: the array of the call, freed once.
        unsafe { LocalFree(liste.cast()) };
    }
    if fz == 1 { aus } else { None }
}

/// A SID of `LocalAlloc`, made from its text (`ConvertStringSidToSidW`).
struct SidSpeicher(*mut c_void);

impl SidSpeicher {
    /// The SID of `text`; `None` when the text is no SID.
    fn aus(text: &str) -> Option<Self> {
        let w = breit(text);
        let mut sid: *mut c_void = std::ptr::null_mut();
        // SAFETY: `w` ends with NUL; `sid` receives memory of `LocalAlloc`, freed in `Drop`.
        if unsafe { ConvertStringSidToSidW(w.as_ptr(), &raw mut sid) } == 0 || sid.is_null() {
            return None;
        }
        Some(Self(sid))
    }
}

impl Drop for SidSpeicher {
    fn drop(&mut self) {
        // SAFETY: the memory came from `ConvertStringSidToSidW` (`LocalAlloc`) and is freed once, here.
        unsafe { LocalFree(self.0) };
    }
}

/// A security descriptor of `LocalAlloc`, as `GetSecurityInfo` returns it.
struct Beschreibung(*mut c_void);

impl Drop for Beschreibung {
    fn drop(&mut self) {
        // SAFETY: the memory came from `GetSecurityInfo` (`LocalAlloc`) and is freed once, here.
        unsafe { LocalFree(self.0) };
    }
}

/// A session of the filter engine, closed with `FwpmEngineClose0`.
struct Engine(Handle);

impl Drop for Engine {
    fn drop(&mut self) {
        // SAFETY: the handle came from `FwpmEngineOpen0` and is closed once, here.
        unsafe { FwpmEngineClose0(self.0) };
    }
}

impl Engine {
    /// The local engine, opened for reading (`FwpmEngineOpen0` without a session).
    fn lesend() -> Option<Self> {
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
            return None;
        }
        Some(Self(h))
    }
}

/// An open enumeration of filters, closed with `FwpmFilterDestroyEnumHandle0`.
struct Aufzaehlung<'a> {
    engine: &'a Engine,
    griff: Handle,
}

impl Drop for Aufzaehlung<'_> {
    fn drop(&mut self) {
        // SAFETY: the handle came from `FwpmFilterCreateEnumHandle0` of this engine and is destroyed once, here.
        unsafe { FwpmFilterDestroyEnumHandle0(self.engine.0, self.griff) };
    }
}

/// One batch of filters of an enumeration, freed with `FwpmFreeMemory0`.
struct Stapel {
    liste: *mut *mut FwpmFilter,
    anzahl: u32,
}

impl Drop for Stapel {
    fn drop(&mut self) {
        if self.liste.is_null() {
            return;
        }
        let mut speicher: *mut c_void = self.liste.cast();
        // SAFETY: the memory came from `FwpmFilterEnum0` and is freed once, here.
        unsafe { FwpmFreeMemory0(&raw mut speicher) };
    }
}

/// The lasting blocks of `sid` in the own sublayer, counted per layer ([`sperre_von`] says which filter is one).
///
/// `None` is an error of the engine (stage 7); `Some(s)` the blocks found, V4 and V6 apart. Every filter of the system is
/// looked at (no template), and only the six marks of [`sperre_von`] let one count, so a filter of another product, another
/// layer, another provider, another address or another SID never does.
fn sperren_zaehlen(sid: &Sid) -> Option<Sperren> {
    let engine = Engine::lesend()?;
    let mut griff: Handle = std::ptr::null_mut();
    // SAFETY: a valid engine; no template (every filter), the handle goes into an `Aufzaehlung` at once.
    if unsafe { FwpmFilterCreateEnumHandle0(engine.0, std::ptr::null(), &raw mut griff) } != 0 {
        return None;
    }
    let auf = Aufzaehlung {
        engine: &engine,
        griff,
    };
    let mut gefunden = Sperren::default();
    loop {
        let mut liste: *mut *mut FwpmFilter = std::ptr::null_mut();
        let mut anzahl = 0_u32;
        // SAFETY: a valid engine and enumeration; `liste` receives memory of the engine, which the `Stapel` frees.
        let rc = unsafe {
            FwpmFilterEnum0(
                engine.0,
                auf.griff,
                JE_RUNDE,
                &raw mut liste,
                &raw mut anzahl,
            )
        };
        let stapel = Stapel { liste, anzahl };
        if rc != 0 {
            return None;
        }
        if stapel.anzahl == 0 || stapel.liste.is_null() {
            break;
        }
        for i in 0..usize::try_from(stapel.anzahl).unwrap_or(0) {
            // SAFETY: `anzahl` pointers lie in `liste`, each to a filter of the engine, valid until the `Stapel` is dropped.
            let f = unsafe { &*stapel.liste.add(i).read() };
            match sperre_von(f, sid) {
                Some(Schicht::V4) => gefunden.v4 += 1,
                Some(Schicht::V6) => gefunden.v6 += 1,
                None => {}
            }
        }
    }
    Some(gefunden)
}

/// The caller of one connection, measured once and kept: before the first measurement, after a failed one, and the caller
/// itself.
enum Gemessen {
    /// Not measured yet.
    Offen,
    /// Measured, and the frame gave no caller.
    Fehlte,
    /// The caller of the connection.
    Da(Aufrufer),
}

/// The two layers a lasting block of this product can stand in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Schicht {
    /// `FWPM_LAYER_ALE_AUTH_CONNECT_V4`.
    V4,
    /// `FWPM_LAYER_ALE_AUTH_CONNECT_V6`.
    V6,
}

/// The layer of `f` when `f` is a lasting block of `sid` of this product, else `None`.
///
/// Six marks must hold, and every one of them is a mark the contract names (addendum N1, points 1 and 3): the sublayer of
/// the platform service, one of the two connect layers, the provider of the platform service, the action block, the flag
/// persistent, and exactly the two conditions — `ALE_PACKAGE_ID` on `sid` and `FLAGS` with `FWP_MATCH_FLAGS_ALL_SET` on
/// `FWP_CONDITION_FLAG_IS_LOOPBACK`, no further and no doubled one ([`helfer::ist_sperre`], which decides on every system;
/// this function only copies the conditions of the engine into its data). A filter that misses one of them is no block of
/// this product, so stage 6 does not count it (finding S-1 of the review of 04.12.2026). The address form up to 10.12.2026 (`IP_REMOTE_ADDRESS` on `127.0.0.0/8` or
/// `::1/128`) counts no more: it let the agent reach a listener on an own address of the computer (W16 run 8), so a SID with
/// only that form gets no exception (fail closed; project decision, 10.12.2026). The platform
/// service replaces the old form before it sends `SETZE`.
fn sperre_von(f: &FwpmFilter, sid: &Sid) -> Option<Schicht> {
    let schicht = if f.schicht == schluessel::SCHICHT_V4 {
        Schicht::V4
    } else if f.schicht == schluessel::SCHICHT_V6 {
        Schicht::V6
    } else {
        return None;
    };
    if f.sublayer != schluessel::SUBLAYER
        || f.aktion.art != AKTION_BLOCK
        || f.flaggen & DAUERHAFT == 0
        || f.bedingung.is_null()
    {
        return None;
    }
    // the provider of the platform service: a filter of another product in the same sublayer is foreign, and the contract
    // forbids the service to touch it; stage 6 does not count it either
    if f.provider.is_null() {
        return None;
    }
    // SAFETY: a non-null `providerKey` of `FWPM_FILTER0` points to a GUID of the engine, valid as long as `f` is.
    if unsafe { *f.provider } != schluessel::PROVIDER {
        return None;
    }
    let mut bedingungen = Vec::new();
    for i in 0..usize::try_from(f.bedingungen).unwrap_or(0) {
        // SAFETY: `bedingungen` conditions lie at `bedingung` (the contract of `FWPM_FILTER0`), valid as long as `f` is.
        let b = unsafe { &*f.bedingung.add(i) };
        let wert = if b.wert.art == FWP_SID {
            // a null pointer is no SID; the text of an unreadable one is `None`, so the condition is no package condition
            let text = if b.wert.wert == 0 {
                None
            } else {
                // SAFETY: the value of the type `FWP_SID` is a pointer to a SID of the engine, valid as long as `f` is.
                unsafe { sid_text(zeiger(b.wert.wert)) }.ok()
            };
            Bedingungswert::Sid(text)
        } else {
            Bedingungswert::Roh(b.wert.wert)
        };
        bedingungen.push(Bedingung {
            feld: b.feld,
            vergleich: b.vergleich,
            art: b.wert.art,
            wert,
        });
    }
    helfer::ist_sperre(&bedingungen, sid).then_some(schicht)
}

/// The value of a condition as a pointer of this process.
fn zeiger<T>(wert: u64) -> *const T {
    std::ptr::with_exposed_provenance(usize::try_from(wert).unwrap_or(0))
}

/// The list of the loopback exceptions as it stands (`NetworkIsolationGetAppContainerConfig`), each entry with its SID as
/// text and the attribute the system holds beside it.
///
/// The attribute is read and written back unchanged, so an entry of another product keeps its whole form and not only its
/// SID (finding H-3 of the review of 04.12.2026).
///
/// The memory of the call comes from the process heap and is freed with `HeapFree`, SID by SID and then the array (measured
/// on 18.11.2026 with the prototype of the helper).
fn liste_lesen() -> Option<Vec<Ausnahme>> {
    let mut anzahl = 0_u32;
    let mut liste: *mut SidUndFlags = std::ptr::null_mut();
    // fail closed: without the functions from System32 the list is not read
    let api = firewallapi().ok()?;
    // SAFETY: both out parameters live for the call; the memory it gives is freed below.
    let rc = unsafe { (api.holen)(&raw mut anzahl, &raw mut liste) };
    if rc != 0 {
        return None;
    }
    if liste.is_null() {
        // no exception is configured at all
        return Some(Vec::new());
    }
    let n = usize::try_from(anzahl).unwrap_or(0);
    let mut aus = Vec::with_capacity(n);
    // SAFETY: the process heap of this process; it is the heap the call allocated from.
    let heap = unsafe { GetProcessHeap() };
    for i in 0..n {
        // SAFETY: `anzahl` entries lie in `liste`, each with a valid SID, until they are freed below.
        let e = unsafe { &*liste.add(i) };
        // SAFETY: the SID of the entry, valid until its `HeapFree`.
        if let Ok(t) = unsafe { sid_text(e.sid) } {
            aus.push(Ausnahme {
                sid: t,
                merkmale: e.flags,
            });
        }
        // SAFETY: the SID came from the heap of this process and is freed once, here.
        unsafe { HeapFree(heap, 0, e.sid) };
    }
    // SAFETY: the array came from the heap of this process and is freed once, here.
    unsafe { HeapFree(heap, 0, liste.cast()) };
    // a SID the conversion could not read would silently leave the list; that is no write the helper may do
    if aus.len() == n { Some(aus) } else { None }
}

/// Writes `liste` as the whole list of the loopback exceptions (`NetworkIsolationSetAppContainerConfig`), each entry with
/// the attribute it carries.
fn liste_schreiben(liste: &[Ausnahme]) -> bool {
    let mut sids = Vec::with_capacity(liste.len());
    for e in liste {
        match SidSpeicher::aus(&e.sid) {
            Some(s) => sids.push(s),
            None => return false,
        }
    }
    let eintraege: Vec<SidUndFlags> = sids
        .iter()
        .zip(liste)
        .map(|(s, e)| SidUndFlags {
            sid: s.0,
            flags: e.merkmale,
        })
        .collect();
    let Ok(anzahl) = u32::try_from(eintraege.len()) else {
        return false;
    };
    // fail closed: without the functions from System32 nothing is written
    let Ok(api) = firewallapi() else {
        return false;
    };
    // SAFETY: `anzahl` entries lie in `eintraege`, each with a SID that lives until `sids` is dropped after the call.
    let rc = unsafe { (api.setzen)(anzahl, eintraege.as_ptr()) };
    rc == 0
}

/// The state of the system as one request of the helper sees it.
struct WinLage;

impl Lage for WinLage {
    fn sperren(&self, sid: &Sid) -> Option<Sperren> {
        sperren_zaehlen(sid)
    }
    fn liste(&self) -> Option<Vec<Ausnahme>> {
        liste_lesen()
    }
    fn schreiben(&self, liste: &[Ausnahme]) -> bool {
        liste_schreiben(liste)
    }
}

/// The one request at a time: the lock every connection takes for the whole of reading, changing and writing the list.
/// [`helfer::bedienen_einzeln`] takes it and says what a poisoned one gives.
static EINE_ANFRAGE: Mutex<()> = Mutex::new(());

/// The entries of the access list `dacl` that the decision needs; `None` when the list cannot be read.
///
/// Only the two kinds of a usual access list are read, allowing and denying (`ACCESS_ALLOWED_ACE_TYPE`,
/// `ACCESS_DENIED_ACE_TYPE`); an entry of another kind has another layout and is left out, so it never counts as the entry of
/// the helper.
fn eintraege_lesen(dacl: *const c_void) -> Option<Vec<Eintrag>> {
    if dacl.is_null() {
        // a null list means full access for everybody; the helper writes no entry into it
        return None;
    }
    // SAFETY: `dacl` points to a valid ACL (it came from `GetSecurityInfo`), which lives for this function.
    let kopf = unsafe { &*dacl.cast::<Acl>() };
    let mut aus = Vec::new();
    for i in 0..u32::from(kopf.anzahl) {
        let mut ace: *mut c_void = std::ptr::null_mut();
        // SAFETY: a valid ACL and an index below its count; `ace` receives a pointer into the same list.
        if unsafe { GetAce(dacl, i, &raw mut ace) } == 0 || ace.is_null() {
            return None;
        }
        // SAFETY: `ace` points to an entry of the list, which lives for this function.
        let e = unsafe { &*ace.cast::<ErlaubtAce>() };
        if e.art != ACE_ERLAUBT && e.art != ACE_VERBOTEN {
            continue;
        }
        // SAFETY: in an entry of these two kinds the SID begins at the field `sid` and lies inside the entry.
        let text = unsafe { sid_text(std::ptr::from_ref(&e.sid).cast()) };
        if let Ok(sid) = text {
            aus.push(Eintrag {
                sid,
                maske: e.maske,
                erlaubt: e.art == ACE_ERLAUBT,
            });
        }
    }
    Some(aus)
}

/// Which step of [`geraet_eintragen`] failed, and with which number of the system.
///
/// The event of a failed entry names the step, because the six steps fail for different reasons and the number alone does
/// not say which one it was (finding H-4 of the review of 04.12.2026).
struct Geraetfehler {
    /// The name of the step, as the event writes it.
    schritt: &'static str,
    /// The error of the system, or 0 where there is none.
    nummer: u32,
}

/// Sets the one entry `FR` for the capability of the workbench on `\\.\MountPointManager`, if it is missing.
///
/// Gives the step and the error of the system when a step failed; `Ok(false)` when the entry stood already, `Ok(true)` when
/// it was written. Every other entry of the device keeps its place: the new list is the old one plus this entry
/// (`SetEntriesInAclW`).
fn geraet_eintragen() -> Result<bool, Geraetfehler> {
    let faehigkeit = faehigkeit_sid(helfer::FAEHIGKEIT).ok_or(Geraetfehler {
        schritt: "faehigkeit_sid",
        nummer: letzter(),
    })?;
    let name = breit(helfer::GERAET);
    // SAFETY: `name` ends with NUL; the handle goes into an `OwnedHandle` at once.
    let geraet = besitzen(unsafe {
        CreateFileW(
            name.as_ptr(),
            READ_CONTROL | WRITE_DAC,
            0,
            std::ptr::null(),
            VORHANDEN,
            0,
            std::ptr::null_mut(),
        )
    })
    .ok_or(Geraetfehler {
        schritt: "oeffnen",
        nummer: letzter(),
    })?;
    let mut dacl: *mut c_void = std::ptr::null_mut();
    let mut sd: *mut c_void = std::ptr::null_mut();
    // SAFETY: a valid handle with `READ_CONTROL`; `dacl` points into `sd`, which comes from `LocalAlloc` and is freed by the
    // `Beschreibung` below.
    let rc = unsafe {
        GetSecurityInfo(
            geraet.as_raw_handle(),
            DATEIOBJEKT,
            DACL,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &raw mut dacl,
            std::ptr::null_mut(),
            &raw mut sd,
        )
    };
    if rc != 0 {
        return Err(Geraetfehler {
            schritt: "liste_lesen",
            nummer: rc,
        });
    }
    let _sd = Beschreibung(sd);
    let eintraege = eintraege_lesen(dacl).ok_or(Geraetfehler {
        schritt: "liste_deuten",
        nummer: 0,
    })?;
    if !helfer::eintrag_fehlt(&eintraege, &faehigkeit) {
        return Ok(false);
    }
    let sid = SidSpeicher::aus(&faehigkeit).ok_or(Geraetfehler {
        schritt: "sid_wandeln",
        nummer: letzter(),
    })?;
    let neu_eintrag = ExplizitZugriff {
        rechte: helfer::FR,
        modus: ZUGRIFF_GEBEN,
        vererbung: OHNE_VERERBUNG,
        treuhaender: Treuhaender {
            mehrfach: std::ptr::null(),
            mehrfach_art: EIN_TREUHAENDER,
            form: TREUHAENDER_SID,
            art: TREUHAENDER_UNBEKANNT,
            name: sid.0,
        },
    };
    let mut neu: *mut c_void = std::ptr::null_mut();
    // SAFETY: one entry with a SID that lives for the call, and the list read above; `neu` receives memory of `LocalAlloc`,
    // freed below.
    let rc = unsafe { SetEntriesInAclW(1, &raw const neu_eintrag, dacl, &raw mut neu) };
    if rc != 0 || neu.is_null() {
        return Err(Geraetfehler {
            schritt: "liste_bauen",
            nummer: rc,
        });
    }
    let neu = Beschreibung(neu);
    // SAFETY: a valid handle with `WRITE_DAC` and the list of the call above, which lives until after this call.
    let rc = unsafe {
        SetSecurityInfo(
            geraet.as_raw_handle(),
            DATEIOBJEKT,
            DACL,
            std::ptr::null(),
            std::ptr::null(),
            neu.0,
            std::ptr::null(),
        )
    };
    if rc == 0 {
        Ok(true)
    } else {
        Err(Geraetfehler {
            schritt: "liste_schreiben",
            nummer: rc,
        })
    }
}

/// One connection of the pipe as the helper sees it: the connection of the frame, and the caller measured twice.
///
/// The caller is measured once per connection and kept: the impersonation gives the user SID of the client, its process id
/// gives the token of the process. Both are the same measurement for the frame, so [`Verbindung`] only hands the calls on.
struct Sicht<'a> {
    verbindung: &'a mut WinVerbindung,
    gemessen: Gemessen,
    /// The `FILETIME` of the moment the helper took this connection: the process of the caller must be older.
    seit: u64,
}

impl Sicht<'_> {
    /// The caller of the connection, measured at the first call of this function.
    fn einmal(&mut self) -> Option<&Aufrufer> {
        if matches!(self.gemessen, Gemessen::Offen) {
            self.gemessen = match self.verbindung.aufrufer() {
                Ok(a) => Gemessen::Da(a),
                Err(dienstrahmen::OhneAufrufer) => Gemessen::Fehlte,
            };
        }
        match &self.gemessen {
            Gemessen::Da(a) => Some(a),
            Gemessen::Offen | Gemessen::Fehlte => None,
        }
    }
}

impl Verbindung for Sicht<'_> {
    fn lesen(&mut self, puffer: &mut [u8], bis: Instant) -> Lesen {
        self.verbindung.lesen(puffer, bis)
    }
    fn aufrufer(&mut self) -> Result<Aufrufer, dienstrahmen::OhneAufrufer> {
        self.verbindung.aufrufer()
    }
    fn schreiben(&mut self, zeile: &[u8]) -> bool {
        self.verbindung.schreiben(zeile)
    }
}

impl Helferverbindung for Sicht<'_> {
    fn token_sid(&mut self) -> Option<String> {
        self.einmal().map(|a| a.sid.clone())
    }
    fn prozess_sid(&mut self) -> Option<String> {
        let (pid, seit) = (self.einmal()?.pid, self.seit);
        prozess_sid(pid, seit)
    }
}

/// The admin helper as a service of the frame.
struct Helfer {
    /// The SID of the account of the platform service, measured once in [`Helfer::pruefen`].
    plattform: OnceLock<String>,
    /// How many events of a refused caller this run has written.
    aufrufer_ereignisse: AtomicU32,
}

/// The one value of the service; it lives for the whole process.
static HELFER: Helfer = Helfer {
    plattform: OnceLock::new(),
    aufrufer_ereignisse: AtomicU32::new(0),
};

impl Helfer {
    /// The SID of the account of the platform service. Before [`Helfer::pruefen`] succeeded there is none; the frame calls
    /// `pruefen` first, and a red check ends the service before the pipe exists.
    fn plattform(&self) -> &str {
        self.plattform.get().map_or("", String::as_str)
    }

    /// Writes one event of the source `wb-helfer` into the Application log; a failed write changes nothing.
    fn ereignis(id: u32, text: &str) {
        let _ = protokoll_ereignis_von("wb-helfer", Ereignistyp::Warnung, id, text);
    }
}

impl Dienst for Helfer {
    const NAME: &'static str = helfer::NAME;
    const PIPE: &'static str = helfer::PIPE;
    type Platz<'a> = ();

    fn sddl(&self, eigen: &str) -> String {
        helfer::sddl(eigen, self.plattform())
    }

    fn pruefen(&self) -> Result<(), Startfehler> {
        let sid = konto_sid(helfer::PLATTFORMKONTO).map_err(|e| Startfehler {
            zeile: format!(
                "{}: das Konto des Plattformdienstes hat keine SID (Fehler {})",
                Self::NAME,
                e.raw_os_error().unwrap_or(0)
            ),
            code: super::KONTO_FEHLT,
        })?;
        // `set` fails only when another thread was first; the value is the same either way
        let _ = self.plattform.set(sid);
        Ok(())
    }

    fn vorbereiten(&self) -> io::Result<()> {
        // the entry on the device is no condition of the service: a failure is one event, and the helper serves its pipe
        match geraet_eintragen() {
            Ok(_) => {}
            Err(e) => Self::ereignis(
                EREIGNIS_GERAET,
                &format!("geraet_eintrag {} {}", e.schritt, e.nummer),
            ),
        }
        Ok(())
    }

    fn zulassen(&self, _sitzung: u32, _stop: Stop<'_>) -> Option<()> {
        // only `SYSTEM` and the platform service can open the pipe at all, and the platform service holds one connection at a
        // time; every connection ends at its read limit of 3 s
        Some(())
    }

    fn bedienen(&self, verbindung: &mut WinVerbindung, _platz: &()) {
        let mut sicht = Sicht {
            verbindung,
            gemessen: Gemessen::Offen,
            seit: jetzt_als_dateizeit(),
        };
        // one request at a time, read to write (S-2); the lock and what a poisoned one gives stand in the pure part
        let aus = helfer::bedienen_einzeln(&mut sicht, &WinLage, self.plattform(), &EINE_ANFRAGE);
        if let Ausgang::Beantwortet {
            antwort: Antwort::Aufrufer,
            ..
        } = aus
            && self.aufrufer_ereignisse.fetch_add(1, Ordering::Relaxed) < AUFRUFER_EREIGNISSE_MAX
        {
            Self::ereignis(EREIGNIS_AUFRUFER, "aufrufer");
        }
    }
}

/// The program under Windows: hands the process to the service control manager and serves the helper until the stop.
#[must_use]
pub fn starten() -> ExitCode {
    sys::starten(&HELFER)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dienst::{FLAG_IST_LOOPBACK, FWP_UINT32, VERGLEICH_FLAGGEN_ALLE, VERGLEICH_GLEICH};

    /// The account of SYSTEM has a SID on every Windows machine; a name nobody has, none.
    #[test]
    fn die_sid_eines_kontos() {
        assert_eq!(
            konto_sid("NT AUTHORITY\\SYSTEM").ok(),
            Some("S-1-5-18".into())
        );
        assert!(konto_sid("NT SERVICE\\wb-kein-solches-konto").is_err());
    }

    /// The own process is the one the own token names.
    #[test]
    fn die_sid_des_eigenen_prozesses() {
        let eigen = sys::eigene_sid().expect("eigene SID");
        let pid = std::process::id();
        let jetzt = jetzt_als_dateizeit();
        assert_eq!(prozess_sid(pid, jetzt).as_deref(), Some(eigen.as_str()));
        // a process id nobody has gives no SID
        assert_eq!(prozess_sid(0xFFFF_FFF0, jetzt), None);
    }

    /// The time of a process: the own one started before now, and a process younger than the reference is not the caller.
    ///
    /// This is the addition of the finding H-1 of the review of 04.12.2026: a process id the system gave away again names a
    /// process that started after the connection, and that one is refused.
    #[test]
    fn die_zeit_eines_prozesses() {
        let jetzt = jetzt_als_dateizeit();
        assert!(jetzt > 0);
        let pid = std::process::id();
        // SAFETY: the own process id; the handle goes into an `OwnedHandle` at once.
        let p = besitzen(unsafe { OpenProcess(PROZESS_FRAGEN, 0, pid) }).expect("eigener Prozess");
        let erzeugt = prozess_erzeugt(&p).expect("Zeit");
        assert!(erzeugt > 0);
        assert!(erzeugt <= jetzt, "erzeugt={erzeugt} jetzt={jetzt}");
        // with a reference before the start of this process the measurement refuses it
        assert_eq!(prozess_sid(pid, erzeugt - 1), None);
        // with its own start time it passes: the test is "not younger", not "older"
        let eigen = sys::eigene_sid().expect("eigene SID");
        assert_eq!(prozess_sid(pid, erzeugt).as_deref(), Some(eigen.as_str()));
    }

    /// The capability of the workbench has one SID of the form `S-1-15-3-1024-…`.
    #[test]
    fn die_sid_der_faehigkeit() {
        let sid = faehigkeit_sid(helfer::FAEHIGKEIT).expect("Fähigkeit");
        assert!(sid.starts_with("S-1-15-3-1024-"), "{sid}");
        // the same name gives the same SID
        assert_eq!(
            faehigkeit_sid(helfer::FAEHIGKEIT).as_deref(),
            Some(sid.as_str())
        );
        // another name gives another SID
        assert_ne!(
            faehigkeit_sid("werkbankKeinEinschluss").as_deref(),
            Some(sid.as_str())
        );
    }

    /// A SID goes to text and back without a change.
    #[test]
    fn eine_sid_hin_und_zurueck() {
        for t in ["S-1-5-18", "S-1-15-3-1024-1-2-3-4-5-6-7-8", "S-1-1-0"] {
            let s = SidSpeicher::aus(t).expect("SID");
            // SAFETY: the SID of the conversion, valid until `s` is dropped.
            let zurueck = unsafe { sid_text(s.0) }.expect("Text");
            assert_eq!(zurueck, t);
        }
        assert!(SidSpeicher::aus("kein SID").is_none());
    }

    /// The access list of a file of the own test folder is read with at least one allowing entry.
    #[test]
    fn eine_zugriffsliste_lesen() {
        let pfad = std::env::temp_dir().join(format!("wb-helfer-liste-{}", std::process::id()));
        std::fs::write(&pfad, b"x").expect("Datei");
        let name = breit(&pfad.to_string_lossy());
        // SAFETY: `name` ends with NUL; the handle goes into an `OwnedHandle` at once.
        let griff = besitzen(unsafe {
            CreateFileW(
                name.as_ptr(),
                READ_CONTROL,
                0x7,
                std::ptr::null(),
                VORHANDEN,
                0,
                std::ptr::null_mut(),
            )
        })
        .expect("Griff");
        let mut dacl: *mut c_void = std::ptr::null_mut();
        let mut sd: *mut c_void = std::ptr::null_mut();
        // SAFETY: a valid handle with `READ_CONTROL`; `dacl` points into `sd`, freed by the `Beschreibung`.
        let rc = unsafe {
            GetSecurityInfo(
                griff.as_raw_handle(),
                DATEIOBJEKT,
                DACL,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &raw mut dacl,
                std::ptr::null_mut(),
                &raw mut sd,
            )
        };
        assert_eq!(rc, 0);
        let _sd = Beschreibung(sd);
        let eintraege = eintraege_lesen(dacl).expect("Einträge");
        assert_ne!(eintraege.len(), 0, "die Liste eines Objekts ist nie leer");
        assert!(eintraege.iter().all(|e| e.sid.starts_with("S-1-")));
        assert!(
            eintraege
                .iter()
                .any(|e| e.erlaubt && e.maske & helfer::FR == helfer::FR)
        );
        // the own SID has no entry of the capability, so the decision says the entry is missing
        assert!(helfer::eintrag_fehlt(
            &eintraege,
            "S-1-15-3-1024-1-2-3-4-5-6-7-8"
        ));
        drop(griff);
        let _ = std::fs::remove_file(&pfad);
    }

    /// The names of the service and of its pipe are the ones of the contract. That the program needs the service control
    /// manager is the case `ein_aufruf_ohne_argument_endet_mit_69` of `src/lib.rs`: the frame takes only one start per
    /// process, so only one test of this binary may call [`starten`].
    #[test]
    fn die_namen_des_dienstes() {
        assert_eq!(<Helfer as Dienst>::NAME, "wb-helfer");
        assert_eq!(<Helfer as Dienst>::PIPE, r"\\.\pipe\wb-helfer");
        assert_eq!(<Helfer as Dienst>::NAME, helfer::NAME);
    }

    /// Without the check before the pipe there is no SID of the platform service, and the access list names none either;
    /// after the check both hold it.
    #[test]
    fn die_liste_der_pipe_nennt_den_plattformdienst() {
        let ohne = Helfer {
            plattform: OnceLock::new(),
            aufrufer_ereignisse: AtomicU32::new(0),
        };
        assert_eq!(ohne.plattform(), "");
        assert!(ohne.sddl("S-1-5-18").ends_with(";;;)"));
        let sid = "S-1-5-80-1-2-3-4-5";
        let mit = Helfer {
            plattform: {
                let l = OnceLock::new();
                let _ = l.set(sid.to_owned());
                l
            },
            aufrufer_ereignisse: AtomicU32::new(0),
        };
        assert_eq!(mit.plattform(), sid);
        assert_eq!(mit.sddl("S-1-5-18"), helfer::sddl("S-1-5-18", sid));
    }

    /// The condition `ALE_PACKAGE_ID` on the SID of `s`.
    fn bedingung_paket(s: &SidSpeicher) -> FwpmBedingung {
        FwpmBedingung {
            feld: schluessel::ALE_PACKAGE_ID,
            vergleich: VERGLEICH_GLEICH,
            wert: FwpWert {
                art: FWP_SID,
                wert: u64::try_from(s.0.addr()).unwrap_or(0),
            },
        }
    }

    /// The condition `FLAGS` with the comparison `vergleich`, the type `art` and the number `wert`.
    fn bedingung_flaggen(vergleich: u32, art: u32, wert: u64) -> FwpmBedingung {
        FwpmBedingung {
            feld: schluessel::FLAGS,
            vergleich,
            wert: FwpWert { art, wert },
        }
    }

    /// The loopback flag of a block: `FLAGS`, all set, on `FWP_CONDITION_FLAG_IS_LOOPBACK`.
    fn bedingung_flagge() -> FwpmBedingung {
        bedingung_flaggen(
            VERGLEICH_FLAGGEN_ALLE,
            FWP_UINT32,
            u64::from(FLAG_IST_LOOPBACK),
        )
    }

    /// The condition `IP_REMOTE_ADDRESS` on the V4 range `m` (the old form).
    fn bedingung_v4(m: &FwpV4AdrMaske) -> FwpmBedingung {
        FwpmBedingung {
            feld: schluessel::IP_REMOTE_ADDRESS,
            vergleich: VERGLEICH_GLEICH,
            wert: FwpWert {
                art: FWP_V4_ADDR_MASK,
                wert: u64::try_from((&raw const *m).addr()).unwrap_or(0),
            },
        }
    }

    /// The condition `IP_REMOTE_ADDRESS` on the V6 range `m` (the old form).
    fn bedingung_v6(m: &FwpV6AdrMaske) -> FwpmBedingung {
        FwpmBedingung {
            feld: schluessel::IP_REMOTE_ADDRESS,
            vergleich: VERGLEICH_GLEICH,
            wert: FwpWert {
                art: FWP_V6_ADDR_MASK,
                wert: u64::try_from((&raw const *m).addr()).unwrap_or(0),
            },
        }
    }

    /// A filter like the lasting block of a project: the own sublayer, the layer `schicht`, the provider `provider`, the
    /// action block, the flag persistent, and the conditions `bedingungen`.
    ///
    /// The filter holds pointers into `provider` and `bedingungen`; the caller keeps both alive as long as it reads the
    /// filter, which is what the engine does as well.
    fn sperre_vorlage(schicht: Guid, provider: &Guid, bedingungen: &[FwpmBedingung]) -> FwpmFilter {
        FwpmFilter {
            schluessel: schluessel::PROVIDER,
            anzeige: FwpmAnzeige {
                name: std::ptr::null_mut(),
                beschreibung: std::ptr::null_mut(),
            },
            flaggen: DAUERHAFT,
            provider: &raw const *provider,
            providerdaten: FwpBlob {
                groesse: 0,
                daten: std::ptr::null_mut(),
            },
            schicht,
            sublayer: schluessel::SUBLAYER,
            gewicht: FwpWert { art: 0, wert: 0 },
            bedingungen: u32::try_from(bedingungen.len()).unwrap_or(0),
            bedingung: bedingungen.as_ptr(),
            aktion: FwpmAktion {
                art: AKTION_BLOCK,
                schluessel: schluessel::PROVIDER,
            },
            kontext: [0; 2],
            reserviert: std::ptr::null(),
            kennung: 0,
            wirkgewicht: FwpWert { art: 0, wert: 0 },
        }
    }

    /// The SID of the tests of the lasting blocks.
    fn sperr_sid() -> Sid {
        Sid::aus_text("S-1-15-2-1-2-3-4-5-6-7").expect("Form")
    }

    /// The V4 and the V6 loopback range of the old form (contract up to 10.12.2026).
    fn bereiche() -> (FwpV4AdrMaske, FwpV6AdrMaske) {
        (
            FwpV4AdrMaske {
                adresse: LOOPBACK_V4,
                maske: MASKE_V4,
            },
            FwpV6AdrMaske {
                adresse: LOOPBACK_V6,
                praefix: PRAEFIX_V6,
            },
        )
    }

    /// A whole lasting block counts, for its own SID and for its own layer: the package condition and the loopback flag, at
    /// V4 and at V6 alike. Finding S-1 of the review of 04.12.2026; the flag since 10.12.2026.
    #[test]
    fn die_merkmale_einer_sperre() {
        let sid = sperr_sid();
        let s = SidSpeicher::aus(sid.as_str()).expect("SID");
        let provider = schluessel::PROVIDER;
        let paare = [bedingung_paket(&s), bedingung_flagge()];
        let f4 = sperre_vorlage(schluessel::SCHICHT_V4, &provider, &paare);
        let f6 = sperre_vorlage(schluessel::SCHICHT_V6, &provider, &paare);
        assert_eq!(sperre_von(&f4, &sid), Some(Schicht::V4));
        assert_eq!(sperre_von(&f6, &sid), Some(Schicht::V6));
        // the order of the two conditions does not matter
        let umgekehrt = [bedingung_flagge(), bedingung_paket(&s)];
        let f4u = sperre_vorlage(schluessel::SCHICHT_V4, &provider, &umgekehrt);
        assert_eq!(sperre_von(&f4u, &sid), Some(Schicht::V4));
        // another SID is not this block
        let fremde = Sid::aus_text("S-1-15-2-9-9-9-9-9-9-9").expect("Form");
        assert_eq!(sperre_von(&f4, &fremde), None);
        assert_eq!(sperre_von(&f6, &fremde), None);
        // a layer that is neither of the two is none either
        let fremde_schicht = sperre_vorlage(schluessel::PROVIDER, &provider, &paare);
        assert_eq!(sperre_von(&fremde_schicht, &sid), None);
    }

    /// The address form up to 10.12.2026 counts no more, at V4 and at V6: with it the agent reached a listener on an own
    /// address of the computer (W16 run 8), so a SID with only that form gets no exception. The same filter with the loopback
    /// flag added counts no more either since 10.12.2026 (exactly two conditions); counter-check: package condition and flag
    /// alone count.
    #[test]
    fn die_alte_adressform_zaehlt_nicht() {
        let sid = sperr_sid();
        let s = SidSpeicher::aus(sid.as_str()).expect("SID");
        let provider = schluessel::PROVIDER;
        let (v4, v6) = bereiche();
        let alt_v4 = [bedingung_paket(&s), bedingung_v4(&v4)];
        let alt_v6 = [bedingung_paket(&s), bedingung_v6(&v6)];
        let f4 = sperre_vorlage(schluessel::SCHICHT_V4, &provider, &alt_v4);
        let f6 = sperre_vorlage(schluessel::SCHICHT_V6, &provider, &alt_v6);
        assert_eq!(sperre_von(&f4, &sid), None);
        assert_eq!(sperre_von(&f6, &sid), None);
        let mit_v4 = [bedingung_paket(&s), bedingung_v4(&v4), bedingung_flagge()];
        let mit_v6 = [bedingung_paket(&s), bedingung_v6(&v6), bedingung_flagge()];
        let g4 = sperre_vorlage(schluessel::SCHICHT_V4, &provider, &mit_v4);
        let g6 = sperre_vorlage(schluessel::SCHICHT_V6, &provider, &mit_v6);
        assert_eq!(sperre_von(&g4, &sid), None);
        assert_eq!(sperre_von(&g6, &sid), None);
        let genau = [bedingung_paket(&s), bedingung_flagge()];
        let h4 = sperre_vorlage(schluessel::SCHICHT_V4, &provider, &genau);
        let h6 = sperre_vorlage(schluessel::SCHICHT_V6, &provider, &genau);
        assert_eq!(sperre_von(&h4, &sid), Some(Schicht::V4));
        assert_eq!(sperre_von(&h6, &sid), Some(Schicht::V6));
    }

    /// The conditions of the engine reach the decision whole: a doubled flag, a doubled package condition, or a null SID pointer
    /// make the filter no block. Counter-check: the exact form in the other order counts.
    #[test]
    fn die_bedingungen_der_engine_ganz() {
        let sid = sperr_sid();
        let s = SidSpeicher::aus(sid.as_str()).expect("SID");
        let provider = schluessel::PROVIDER;
        let umgekehrt = [bedingung_flagge(), bedingung_paket(&s)];
        let f = sperre_vorlage(schluessel::SCHICHT_V6, &provider, &umgekehrt);
        assert_eq!(sperre_von(&f, &sid), Some(Schicht::V6));
        let mut ohne_zeiger = bedingung_paket(&s);
        ohne_zeiger.wert.wert = 0;
        for (name, liste) in [
            (
                "flagge_doppelt",
                vec![bedingung_paket(&s), bedingung_flagge(), bedingung_flagge()],
            ),
            (
                "paket_doppelt",
                vec![bedingung_paket(&s), bedingung_paket(&s), bedingung_flagge()],
            ),
            ("sid_null", vec![ohne_zeiger, bedingung_flagge()]),
        ] {
            let f = sperre_vorlage(schluessel::SCHICHT_V4, &provider, &liste);
            assert_eq!(sperre_von(&f, &sid), None, "{name}");
        }
    }

    /// Every one of the six marks of a lasting block, taken away one at a time: what is left is no block.
    #[test]
    fn jedes_merkmal_einer_sperre_einzeln() {
        let sid = sperr_sid();
        let s = SidSpeicher::aus(sid.as_str()).expect("SID");
        let provider = schluessel::PROVIDER;
        let fremder_provider = schluessel::SUBLAYER_HOERER;
        let paare = [bedingung_paket(&s), bedingung_flagge()];
        let nur_paket = [bedingung_paket(&s)];
        let nur_flagge = [bedingung_flagge()];
        let ganz = sperre_vorlage(schluessel::SCHICHT_V4, &provider, &paare);
        assert_eq!(sperre_von(&ganz, &sid), Some(Schicht::V4));
        let ohne_provider = {
            let mut g = ganz.clone();
            g.provider = std::ptr::null();
            g
        };
        let fremd_provider = sperre_vorlage(schluessel::SCHICHT_V4, &fremder_provider, &paare);
        let ohne = [
            ("sublayer", {
                let mut g = ganz.clone();
                g.sublayer = schluessel::SUBLAYER_HOERER;
                g
            }),
            ("aktion", {
                let mut g = ganz.clone();
                g.aktion.art = 0x1002;
                g
            }),
            ("dauerhaft", {
                let mut g = ganz.clone();
                g.flaggen = 0;
                g
            }),
            ("provider_fehlt", ohne_provider),
            ("provider_fremd", fremd_provider),
            ("ohne_bedingung", {
                let mut g = ganz.clone();
                g.bedingungen = 0;
                g.bedingung = std::ptr::null();
                g
            }),
            (
                "nur_paket",
                sperre_vorlage(schluessel::SCHICHT_V4, &provider, &nur_paket),
            ),
            (
                "nur_flagge",
                sperre_vorlage(schluessel::SCHICHT_V4, &provider, &nur_flagge),
            ),
        ];
        for (name, kaputt) in &ohne {
            assert_eq!(sperre_von(kaputt, &sid), None, "{name}");
        }
    }

    /// The flag of a lasting block: another flag, a further flag beside it, no flag, another comparison, another type and
    /// another field are no block of this product; neither is a package condition of another field, type or comparison.
    /// Counter-check: the flag with only the high four bytes of the union set still counts, as the number lies in the low
    /// four.
    #[test]
    fn die_flagge_einer_sperre() {
        let sid = sperr_sid();
        let s = SidSpeicher::aus(sid.as_str()).expect("SID");
        let provider = schluessel::PROVIDER;
        let eins = u64::from(FLAG_IST_LOOPBACK);
        for (name, flagge) in [
            (
                "fremde_flagge",
                bedingung_flaggen(VERGLEICH_FLAGGEN_ALLE, FWP_UINT32, 0x2),
            ),
            (
                "weitere_flagge",
                bedingung_flaggen(VERGLEICH_FLAGGEN_ALLE, FWP_UINT32, 0x3),
            ),
            (
                "keine_flagge",
                bedingung_flaggen(VERGLEICH_FLAGGEN_ALLE, FWP_UINT32, 0),
            ),
            (
                "vergleich_gleich",
                bedingung_flaggen(VERGLEICH_GLEICH, FWP_UINT32, eins),
            ),
            (
                "vergleich_irgendeine",
                bedingung_flaggen(7, FWP_UINT32, eins),
            ),
            (
                "art_uint16",
                bedingung_flaggen(VERGLEICH_FLAGGEN_ALLE, 2, eins),
            ),
            (
                "art_uint64",
                bedingung_flaggen(VERGLEICH_FLAGGEN_ALLE, 4, eins),
            ),
            ("feld", {
                let mut b = bedingung_flagge();
                b.feld = schluessel::IP_REMOTE_ADDRESS;
                b
            }),
        ] {
            let paare = [bedingung_paket(&s), flagge];
            let f = sperre_vorlage(schluessel::SCHICHT_V4, &provider, &paare);
            assert_eq!(sperre_von(&f, &sid), None, "{name}");
        }
        let hoch = [
            bedingung_paket(&s),
            bedingung_flaggen(
                VERGLEICH_FLAGGEN_ALLE,
                FWP_UINT32,
                0xffff_ffff_0000_0000 | eins,
            ),
        ];
        let f = sperre_vorlage(schluessel::SCHICHT_V6, &provider, &hoch);
        assert_eq!(sperre_von(&f, &sid), Some(Schicht::V6));
        // a package condition of another field, another type or another comparison does not count
        for (name, feld, art, vergleich) in [
            ("feld", schluessel::SUBLAYER, FWP_SID, VERGLEICH_GLEICH),
            ("art", schluessel::ALE_PACKAGE_ID, 12, VERGLEICH_GLEICH),
            ("vergleich", schluessel::ALE_PACKAGE_ID, FWP_SID, 1),
        ] {
            let mut paket = bedingung_paket(&s);
            paket.feld = feld;
            paket.wert.art = art;
            paket.vergleich = vergleich;
            let paare = [paket, bedingung_flagge()];
            let f = sperre_vorlage(schluessel::SCHICHT_V4, &provider, &paare);
            assert_eq!(sperre_von(&f, &sid), None, "{name}");
        }
    }

    /// The old address range in its variants (another network, another mask, another prefix) counts not either, with or
    /// without the loopback range.
    #[test]
    fn kein_adressbereich_zaehlt() {
        let sid = sperr_sid();
        let s = SidSpeicher::aus(sid.as_str()).expect("SID");
        let provider = schluessel::PROVIDER;
        for (name, adresse, maske) in [
            ("loopback", LOOPBACK_V4, MASKE_V4),
            ("fremdes_netz", 0x0a00_0000, MASKE_V4),
            ("ganzes_netz", LOOPBACK_V4, 0),
            ("eine_adresse", LOOPBACK_V4, u32::MAX),
        ] {
            let m = FwpV4AdrMaske { adresse, maske };
            let paare = [bedingung_paket(&s), bedingung_v4(&m)];
            let f = sperre_vorlage(schluessel::SCHICHT_V4, &provider, &paare);
            assert_eq!(sperre_von(&f, &sid), None, "{name}");
        }
        for (name, praefix) in [("praefix_128", PRAEFIX_V6), ("praefix_64", 64_u8)] {
            let m = FwpV6AdrMaske {
                adresse: LOOPBACK_V6,
                praefix,
            };
            let paare = [bedingung_paket(&s), bedingung_v6(&m)];
            let f = sperre_vorlage(schluessel::SCHICHT_V6, &provider, &paare);
            assert_eq!(sperre_von(&f, &sid), None, "{name}");
        }
    }

    /// The list of the loopback exceptions is read, and every SID of it has the form of a SID. The test reads the list of the
    /// machine and never writes it; an account that may not read it (the call then gives `None`) only skips the two
    /// assertions about its content.
    #[test]
    fn die_liste_der_ausnahmen_lesen() {
        if let Some(liste) = liste_lesen() {
            for e in &liste {
                assert!(e.sid.starts_with("S-1-"), "{}", e.sid);
            }
            // reading twice gives the same list, with the same attributes; the helper never writes it in a test
            assert_eq!(liste_lesen().as_deref(), Some(liste.as_slice()));
        }
        // a text that is no SID is never written, whoever runs the test
        assert!(!liste_schreiben(&[Ausnahme::neu("kein SID")]));
    }
}
