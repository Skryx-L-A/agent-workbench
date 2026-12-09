//! Windows: the system part of `wb-ordner` ([`super`]). Every `unsafe` of the program stands here; every block names what it
//! relies on. The values of the declarations are those of the Windows SDK (`winnt.h`, `winbase.h`, `winternl.h`, `ntifs.h`,
//! `sddl.h`, `aclapi.h`, `winerror.h`).
//!
//! The program imports only from `kernel32.dll`, `advapi32.dll`, `ntdll.dll` and the API set
//! `api-ms-win-core-synch-l1-2-0.dll` of the standard library (`ORDNER_PROGRAMM_IMPORTE` in `rust/paket/bau.py`, decision of
//! the orchestrator, 05.12.2026); the build checks that list word for word. Rules: every handle goes into a `File` at once;
//! every memory of the system is freed once (`LocalFree`), in the function that got it or in the `Drop` of [`Deskriptor`]. A
//! handle never shares deletion, so a folder on the way cannot be renamed while the program holds it; a file is opened sharing
//! only reading.

use std::ffi::c_void;
use std::fs::{File, OpenOptions};
use std::io::{self, Read as _, Write as _};
use std::os::windows::ffi::OsStrExt as _;
use std::os::windows::fs::{MetadataExt as _, OpenOptionsExt as _};
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle};
use std::process::ExitCode;

use super::{
    BESTEHT_ZAHL, FEHLT_DATEI, FEHLT_WEG, Info, Modus, Sha256, System, Ziel, ausfuehren,
    verzeichnis_lesen,
};

type Handle = *mut c_void;

// SAFETY: the declarations match the documented Win32 signatures of kernel32 (64-bit); each call below states its own conditions.
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetFileInformationByHandleEx(
        datei: Handle,
        klasse: i32,
        info: *mut c_void,
        laenge: u32,
    ) -> i32;
    fn SetFileInformationByHandle(
        datei: Handle,
        klasse: i32,
        info: *const c_void,
        laenge: u32,
    ) -> i32;
    fn LocalFree(speicher: *mut c_void) -> *mut c_void;
}

// `NtCreateFile` opens or makes an entry by its name relative to the open handle of its folder (`OBJECT_ATTRIBUTES.RootDirectory`);
// the Win32 calls know only paths. The signature is that of `windows-sys` 0.61.2 (`Wdk::Storage::FileSystem`).
// SAFETY: the declaration matches the signature named above; each call below states its own conditions.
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

// SAFETY: the declarations match the documented Win32 signatures of advapi32 (64-bit); each call below states its own conditions.
#[link(name = "advapi32")]
unsafe extern "system" {
    fn ConvertStringSecurityDescriptorToSecurityDescriptorW(
        text: *const u16,
        fassung: u32,
        sd: *mut *mut c_void,
        laenge: *mut u32,
    ) -> i32;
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
    fn SetKernelObjectSecurity(griff: Handle, teile: u32, sd: *mut c_void) -> i32;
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

/// `FILE_STANDARD_INFO`; the system writes every field, the program reads the size and the number of names.
#[repr(C)]
#[allow(
    dead_code,
    reason = "the layout of the system; not every field is read"
)]
#[derive(Default)]
struct StandardInfo {
    belegt: i64,
    ende: i64,
    verweise: u32,
    loeschen: u8,
    ordner: u8,
}

/// `FILE_DISPOSITION_INFO`; only the system reads it.
#[repr(C)]
#[allow(dead_code, reason = "the system reads the field")]
struct Loeschvermerk {
    loeschen: u8,
}

/// `SDDL_REVISION_1`.
const SDDL_FASSUNG: u32 = 1;
/// `OWNER_SECURITY_INFORMATION | GROUP_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION`.
const BESITZER_GRUPPE_DACL: u32 = 0x1 | 0x2 | 0x4;
/// `SE_FILE_OBJECT`.
const DATEIOBJEKT: i32 = 1;
/// `PROTECTED_DACL_SECURITY_INFORMATION` and `UNPROTECTED_DACL_SECURITY_INFORMATION`.
const DACL_GESCHUETZT: u32 = 0x8000_0000;
const DACL_OFFEN: u32 = 0x2000_0000;
/// `DACL_SECURITY_INFORMATION`.
const DACL: u32 = 0x4;
/// `WRITE_DAC` and `WRITE_OWNER`.
const WRITE_DAC: u32 = 0x0004_0000;
const WRITE_OWNER: u32 = 0x0008_0000;
/// `DELETE`.
const LOESCHEN: u32 = 0x0001_0000;
/// `READ_CONTROL`.
const READ_CONTROL: u32 = 0x0002_0000;
/// `SYNCHRONIZE`.
const SYNCHRONIZE: u32 = 0x0010_0000;
/// `FILE_READ_ATTRIBUTES`.
const FILE_READ_ATTRIBUTES: u32 = 0x80;
/// `FILE_READ_DATA`, for a folder `FILE_LIST_DIRECTORY`.
const FILE_READ_DATA: u32 = 0x1;
/// The rights of every open: the descriptor, the attributes, the data or the listing, synchronous.
const LESEN: u32 = READ_CONTROL | FILE_READ_ATTRIBUTES | FILE_READ_DATA | SYNCHRONIZE;
/// `FILE_SHARE_READ | FILE_SHARE_WRITE`: never `FILE_SHARE_DELETE`; for the folders.
const TEILEN_OHNE_LOESCHEN: u32 = 0x3;
/// `FILE_SHARE_READ`: for a file that is read or hashed; an open writer makes the open fail, and none can come while it is held.
const TEILEN_LESEN: u32 = 0x1;
/// `FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE`, only for the delete of the empty product folder.
const TEILEN_ALLES: u32 = 0x7;
/// `FILE_FLAG_BACKUP_SEMANTICS`.
const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
/// `FILE_FLAG_OPEN_REPARSE_POINT`.
const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
/// `OBJ_CASE_INSENSITIVE`: a name is found as Win32 finds it.
const OBJ_CASE_INSENSITIVE: u32 = 0x40;
/// `FILE_OPEN` and `FILE_CREATE` of `NtCreateFile`.
const NT_OEFFNEN: u32 = 1;
const NT_ANLEGEN: u32 = 2;
/// `FILE_OPEN_REPARSE_POINT | FILE_OPEN_FOR_BACKUP_INTENT | FILE_SYNCHRONOUS_IO_NONALERT`: a reparse point is opened itself,
/// never its target; the handle is synchronous, as `GetFileInformationByHandleEx` and `read` need it.
const NT_OPTIONEN: u32 = 0x0020_0000 | 0x0000_4000 | 0x20;
/// `FILE_DIRECTORY_FILE`.
const NT_ORDNER: u32 = 0x1;
/// `STATUS_OBJECT_NAME_NOT_FOUND`, `STATUS_OBJECT_PATH_NOT_FOUND`, `STATUS_OBJECT_NAME_COLLISION`.
const NT_NAME_FEHLT: u32 = 0xC000_0034;
const NT_WEG_FEHLT: u32 = 0xC000_003A;
const NT_BESTEHT: u32 = 0xC000_0035;
/// `FileStandardInfo`, `FileDispositionInfo`, `FileFullDirectoryInfo` and `FileFullDirectoryRestartInfo` of
/// `FILE_INFO_BY_HANDLE_CLASS`.
const STANDARD: i32 = 1;
const LOESCHVERMERK: i32 = 4;
const VERZEICHNIS: i32 = 14;
const VERZEICHNIS_NEU: i32 = 15;
/// `ERROR_NO_MORE_FILES`.
const ERROR_NO_MORE_FILES: u32 = 18;
/// `EVENTLOG_ERROR_TYPE`.
const EREIGNIS_FEHLER: u16 = 0x1;

fn letzter() -> u32 {
    io::Error::last_os_error()
        .raw_os_error()
        .map_or(0, i32::cast_unsigned)
}

fn io_code(e: &io::Error) -> u32 {
    e.raw_os_error().map_or(0, i32::cast_unsigned)
}

/// `text` in UTF-16 with its NUL; `None` with a NUL inside.
fn breit(text: &str) -> Option<Vec<u16>> {
    let mut v: Vec<u16> = std::ffi::OsStr::new(text).encode_wide().collect();
    if v.contains(&0) {
        return None;
    }
    v.push(0);
    Some(v)
}

/// The number of an `NTSTATUS`: a missing entry 2, a missing folder on the way 3, an existing entry 183, otherwise the status.
fn nt_zahl(status: i32) -> u32 {
    match status.cast_unsigned() {
        NT_NAME_FEHLT => FEHLT_DATEI,
        NT_WEG_FEHLT => FEHLT_WEG,
        NT_BESTEHT => BESTEHT_ZAHL,
        s => s,
    }
}

/// A security descriptor made from SDDL, freed with `LocalFree` when it drops.
struct Deskriptor(*mut c_void);

impl Deskriptor {
    fn aus(sddl: &str) -> Result<Self, u32> {
        let text = breit(sddl).ok_or(0u32)?;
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
            return Err(letzter());
        }
        Ok(Self(sd))
    }
}

impl Drop for Deskriptor {
    fn drop(&mut self) {
        // SAFETY: the memory came from `ConvertStringSecurityDescriptorToSecurityDescriptorW` and is freed once, here.
        unsafe { LocalFree(self.0) };
    }
}

/// Opens or makes the entry `name` of the open folder `ordner` by its name relative to that handle (`NtCreateFile` with
/// `RootDirectory`), never through a path, never following a reparse point. `anlage` is [`NT_OEFFNEN`] or [`NT_ANLEGEN`],
/// `optionen` are added to [`NT_OPTIONEN`]; `sd` is the descriptor of a new entry. The error is [`nt_zahl`].
fn nt_oeffnen(
    ordner: &File,
    name: &str,
    zugriff: u32,
    teilen: u32,
    anlage: u32,
    optionen: u32,
    sd: Option<&Deskriptor>,
) -> Result<File, u32> {
    if !super::stufe_gut(name) {
        return Err(FEHLT_DATEI);
    }
    let einheiten: Vec<u16> = std::ffi::OsStr::new(name).encode_wide().collect();
    let bytes = einheiten
        .len()
        .checked_mul(2)
        .and_then(|n| u16::try_from(n).ok())
        .ok_or(FEHLT_DATEI)?;
    let n = NtName {
        laenge: bytes,
        hoechstens: bytes,
        puffer: einheiten.as_ptr(),
    };
    let attribute = ObjektAttribute {
        laenge: u32::try_from(size_of::<ObjektAttribute>()).unwrap_or(0),
        wurzel: ordner.as_raw_handle(),
        name: &raw const n,
        attribute: OBJ_CASE_INSENSITIVE,
        sicherheit: sd.map_or(std::ptr::null(), |d| d.0.cast_const()),
        qos: std::ptr::null(),
    };
    let mut status = IoStatus {
        status: 0,
        information: 0,
    };
    let mut h: Handle = std::ptr::null_mut();
    // SAFETY: `ordner` is an open handle of a folder for the call; `n` points into `einheiten` (`bytes` bytes, no NUL needed)
    // and, like `attribute`, the descriptor behind `sd` and `status`, lives for the call; no size, no attributes and no
    // extended attributes are given; `h` receives a new handle, which goes into an `OwnedHandle` below.
    let st = unsafe {
        NtCreateFile(
            &raw mut h,
            zugriff,
            &raw const attribute,
            &raw mut status,
            std::ptr::null(),
            0,
            teilen,
            anlage,
            NT_OPTIONEN | optionen,
            std::ptr::null(),
            0,
        )
    };
    if st < 0 || h.is_null() {
        return Err(nt_zahl(st));
    }
    // SAFETY: the call succeeded and wrote a handle that is not null into `h`: a new handle, owned here alone.
    Ok(File::from(unsafe { OwnedHandle::from_raw_handle(h) }))
}

/// The system part under Windows; a handle is a `File`.
struct Win;

impl System for Win {
    type Griff = File;

    fn laufwerk(&mut self, laufwerk: u8) -> Result<File, u32> {
        let pfad = format!("\\\\?\\{}:\\", char::from(laufwerk));
        OpenOptions::new()
            .access_mode(LESEN)
            .share_mode(TEILEN_OHNE_LOESCHEN)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(pfad)
            .map_err(|e| io_code(&e))
    }

    fn oeffnen(&mut self, ordner: &File, name: &str) -> Result<File, u32> {
        nt_oeffnen(
            ordner,
            name,
            LESEN,
            TEILEN_OHNE_LOESCHEN,
            NT_OEFFNEN,
            0,
            None,
        )
    }

    fn oeffnen_datei(&mut self, ordner: &File, name: &str) -> Result<File, u32> {
        nt_oeffnen(ordner, name, LESEN, TEILEN_LESEN, NT_OEFFNEN, 0, None)
    }

    fn anlegen(&mut self, ordner: &File, name: &str, sddl: &str) -> Result<File, u32> {
        let sd = Deskriptor::aus(sddl)?;
        nt_oeffnen(
            ordner,
            name,
            // DELETE too: a folder that fails its read-back goes again over this handle ([`System::verwerfen`])
            LESEN | LOESCHEN,
            TEILEN_OHNE_LOESCHEN,
            NT_ANLEGEN,
            NT_ORDNER,
            Some(&sd),
        )
    }

    fn info(&mut self, griff: &File) -> Result<Info, u32> {
        let m = griff.metadata().map_err(|e| io_code(&e))?;
        let mut s = StandardInfo::default();
        // SAFETY: `griff` is open; `s` is a `FILE_STANDARD_INFO` of the given size and lives for the call; the system writes
        // only into it.
        let ok = unsafe {
            GetFileInformationByHandleEx(
                griff.as_raw_handle(),
                STANDARD,
                (&raw mut s).cast(),
                u32::try_from(size_of::<StandardInfo>()).unwrap_or(0),
            )
        };
        if ok == 0 {
            return Err(letzter());
        }
        Ok(Info {
            attribute: m.file_attributes(),
            groesse: u64::try_from(s.ende).map_err(|_| 0u32)?,
            verweise: s.verweise,
        })
    }

    fn eintraege(&mut self, griff: &File) -> Result<Vec<(Vec<u16>, u32)>, u32> {
        // 64 KiB, aligned to 8 bytes as the records are
        let mut puffer = vec![0_u64; 8192];
        let groesse = u32::try_from(puffer.len() * 8).unwrap_or(0);
        let mut alle = Vec::new();
        let mut klasse = VERZEICHNIS_NEU;
        loop {
            // SAFETY: `griff` is open with `FILE_LIST_DIRECTORY` and synchronous; the buffer has `groesse` bytes, is aligned
            // to 8 and lives for the call; the system writes only into it.
            let ok = unsafe {
                GetFileInformationByHandleEx(
                    griff.as_raw_handle(),
                    klasse,
                    puffer.as_mut_ptr().cast(),
                    groesse,
                )
            };
            if ok == 0 {
                return match letzter() {
                    ERROR_NO_MORE_FILES => Ok(alle),
                    c => Err(c),
                };
            }
            let bytes: Vec<u8> = puffer.iter().flat_map(|w| w.to_le_bytes()).collect();
            alle.extend(verzeichnis_lesen(&bytes).ok_or(0u32)?);
            if alle.len() > super::EINTRAEGE_HOECHSTENS {
                // the walk counts the same limit and ends with `zu_viele`
                return Ok(alle);
            }
            klasse = VERZEICHNIS;
        }
    }

    fn sddl(&mut self, griff: &File) -> Result<String, u32> {
        let mut sd: *mut c_void = std::ptr::null_mut();
        // SAFETY: `griff` is open with `READ_CONTROL`; owner, group and DACL are asked for, only `sd` comes back (memory of
        // `LocalAlloc`, freed below), the four pointers into it stay null.
        let rc = unsafe {
            GetSecurityInfo(
                griff.as_raw_handle(),
                DATEIOBJEKT,
                BESITZER_GRUPPE_DACL,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &raw mut sd,
            )
        };
        if rc != 0 || sd.is_null() {
            return Err(rc);
        }
        let mut text: *mut u16 = std::ptr::null_mut();
        let mut laenge = 0u32;
        // SAFETY: `sd` is the descriptor `GetSecurityInfo` returned and lives until `LocalFree` below; `text` receives memory
        // of `LocalAlloc`, freed below.
        let ok = unsafe {
            ConvertSecurityDescriptorToStringSecurityDescriptorW(
                sd,
                SDDL_FASSUNG,
                BESITZER_GRUPPE_DACL,
                &raw mut text,
                &raw mut laenge,
            )
        };
        let fehler = letzter();
        let aus = if ok == 0 || text.is_null() {
            Err(fehler)
        } else {
            let n = usize::try_from(laenge).unwrap_or(0);
            // SAFETY: the call wrote `laenge` units at `text` (the length may count the NUL); the slice lives until
            // `LocalFree` below and is not used after it.
            let einheiten = unsafe { std::slice::from_raw_parts(text, n) };
            let ende = einheiten.iter().position(|&u| u == 0).unwrap_or(n);
            let s = String::from_utf16(&einheiten[..ende]).map_err(|_| 0u32);
            // SAFETY: the memory came from the call above and is freed once, here.
            unsafe { LocalFree(text.cast()) };
            s
        };
        // SAFETY: the memory came from `GetSecurityInfo` and is freed once, here.
        unsafe { LocalFree(sd) };
        aus
    }

    fn lesen(&mut self, griff: &File, hoechstens: u64) -> Result<Vec<u8>, u32> {
        let mut aus = Vec::new();
        griff
            .take(hoechstens.saturating_add(1))
            .read_to_end(&mut aus)
            .map_err(|e| io_code(&e))?;
        Ok(aus)
    }

    fn hash(&mut self, griff: &File) -> Result<[u8; 32], u32> {
        let mut h = Sha256::default();
        let mut puffer = vec![0u8; 65536];
        let mut r = griff;
        loop {
            let n = r.read(&mut puffer).map_err(|e| io_code(&e))?;
            if n == 0 {
                return Ok(h.ende());
            }
            h.dazu(&puffer[..n]);
        }
    }

    fn loeschen(&mut self, ordner: &File, name: &str) -> Result<(), u32> {
        let g = nt_oeffnen(
            ordner,
            name,
            LOESCHEN | FILE_READ_ATTRIBUTES | SYNCHRONIZE,
            TEILEN_ALLES,
            NT_OEFFNEN,
            NT_ORDNER,
            None,
        )?;
        vermerken(g)
    }

    fn verwerfen(&mut self, griff: File) -> Result<(), u32> {
        vermerken(griff)
    }

    fn oeffnen_setzen(&mut self, ordner: &File, name: &str, ist_ordner: bool) -> Result<File, u32> {
        // no FILE_READ_DATA for a file: without access to the data an open of another never makes this open fail
        let daten = if ist_ordner { FILE_READ_DATA } else { 0 };
        nt_oeffnen(
            ordner,
            name,
            READ_CONTROL | FILE_READ_ATTRIBUTES | SYNCHRONIZE | WRITE_DAC | WRITE_OWNER | daten,
            TEILEN_OHNE_LOESCHEN,
            NT_OEFFNEN,
            0,
            None,
        )
    }

    fn setzen(&mut self, griff: &File, sddl: &str, wurzel: bool) -> Result<(), u32> {
        let sd = Deskriptor::aus(sddl)?;
        let teile = if wurzel {
            BESITZER_GRUPPE_DACL | DACL_GESCHUETZT
        } else {
            DACL | DACL_OFFEN
        };
        // SAFETY: `griff` is open with `WRITE_DAC` and `WRITE_OWNER`; `sd` is a descriptor of
        // `ConvertStringSecurityDescriptorToSecurityDescriptorW` that lives for the call; the system only reads it. The call sets
        // the descriptor of this one object; it walks no entry below it and follows no path.
        let ok = unsafe { SetKernelObjectSecurity(griff.as_raw_handle(), teile, sd.0) };
        if ok == 0 { Err(letzter()) } else { Ok(()) }
    }
}

/// Marks the entry of the handle `g` (open with `DELETE`) for deletion; the system removes it when the last handle closes,
/// here at the end of this function. No path: the handle names the entry.
fn vermerken(g: File) -> Result<(), u32> {
    let vermerk = Loeschvermerk { loeschen: 1 };
    // SAFETY: `g` is open with `DELETE`; `vermerk` is a `FILE_DISPOSITION_INFO` of the given size and lives for the call.
    let ok = unsafe {
        SetFileInformationByHandle(
            g.as_raw_handle(),
            LOESCHVERMERK,
            (&raw const vermerk).cast(),
            u32::try_from(size_of::<Loeschvermerk>()).unwrap_or(0),
        )
    };
    if ok == 0 {
        return Err(letzter());
    }
    drop(g);
    Ok(())
}

/// Writes one event of the source `wb-plattform` with the ID `id`, type error, and `text` as the only insertion string (the
/// message file of the source reports `%1`). The error is the Win32 code.
fn ereignis(id: u32, text: &str) -> Result<(), u32> {
    let quelle = breit("wb-plattform").ok_or(0u32)?;
    let zeile = breit(text).ok_or(0u32)?;
    let texte = [zeile.as_ptr()];
    // SAFETY: the local machine (null); `quelle` ends with NUL and lives for the call; the handle is closed below.
    let h = unsafe { RegisterEventSourceW(std::ptr::null(), quelle.as_ptr()) };
    if h.is_null() {
        return Err(letzter());
    }
    // SAFETY: `h` is the open source; no user SID and no data; `texte` holds one pointer to `zeile`, which ends with NUL, and
    // both live for the call.
    let ok = unsafe {
        ReportEventW(
            h,
            EREIGNIS_FEHLER,
            0,
            id,
            std::ptr::null(),
            1,
            0,
            texte.as_ptr(),
            std::ptr::null(),
        )
    };
    let code = letzter();
    // SAFETY: the handle came from `RegisterEventSourceW` and is closed once, here.
    unsafe { DeregisterEventSource(h) };
    if ok == 0 { Err(code) } else { Ok(()) }
}

/// Runs `modus` for `ziel`: success is 0 without a line and without an event; an error gives its line on stderr, its event and
/// its exit code.
pub(super) fn lauf(modus: Modus, ziel: &Ziel) -> ExitCode {
    let Err(f) = ausfuehren(&mut Win, modus, ziel) else {
        return ExitCode::SUCCESS;
    };
    let mut e = io::stderr();
    let _ = writeln!(e, "{}", f.zeile(modus));
    if let Err(c) = ereignis(f.ereignis_id(), &f.ereignis_text(modus)) {
        let _ = writeln!(
            e,
            "wb-ordner {}: Ereignis nicht geschrieben (Fehler {c})",
            modus.wort()
        );
    }
    ExitCode::from(f.code)
}
