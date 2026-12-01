//! Win32 over `windows-sys` 0.61.2. Every `unsafe` block of the crate stands here, each with a `SAFETY` comment.
//!
//! Rules of the module: every handle the system returns goes into an [`OwnedHandle`] (or a [`File`], an [`OwnedSocket`]) at
//! once; every memory the system allocates is freed in the same function; a pointer into memory of the system is never kept
//! past that function: its bytes are copied, and the pure functions of `liste`, `pfad` and `sid` read the copy. Every
//! decision falls in those pure functions; this module only calls the system and copies.

use std::fs::{File, OpenOptions};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{
    AsRawHandle, AsRawSocket, FromRawHandle, FromRawSocket, OwnedHandle, OwnedSocket, RawHandle,
};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command};
use std::ptr;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, ERROR_BROKEN_PIPE, ERROR_FILE_EXISTS, ERROR_FILE_NOT_FOUND,
    ERROR_INSUFFICIENT_BUFFER, ERROR_IO_PENDING, ERROR_MORE_DATA, ERROR_NO_DATA, ERROR_NOT_FOUND,
    ERROR_PATH_NOT_FOUND, ERROR_PIPE_BUSY, ERROR_PIPE_NOT_CONNECTED, ERROR_UNTRUSTED_MOUNT_POINT,
    GENERIC_READ, GENERIC_WRITE, GetLastError, HANDLE, INVALID_HANDLE_VALUE, LocalFree,
    WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::Globalization::{CSTR_EQUAL, CompareStringOrdinal};
use windows_sys::Win32::Networking::WinSock::{
    AF_UNIX, INVALID_SOCKET, SD_BOTH, SO_RCVTIMEO, SO_SNDTIMEO, SOCK_STREAM, SOCKADDR_UN,
    SOL_SOCKET, WSA_FLAG_NO_HANDLE_INHERIT, WSA_FLAG_OVERLAPPED, WSADATA, WSAETIMEDOUT,
    WSAGetLastError, WSASocketW, WSAStartup, connect, recv, send, setsockopt, shutdown,
};
use windows_sys::Win32::Security::Authorization::{
    GetSecurityInfo, SE_FILE_OBJECT, SE_KERNEL_OBJECT, SetSecurityInfo,
};
use windows_sys::Win32::Security::Isolation::{
    CreateAppContainerProfile, DeleteAppContainerProfile, DeriveAppContainerSidFromAppContainerName,
};
use windows_sys::Win32::Security::{
    DACL_SECURITY_INFORMATION, FreeSid, GetLengthSid, GetSecurityDescriptorLength,
    GetTokenInformation, IsValidSid, LookupAccountNameW, OWNER_SECURITY_INFORMATION,
    PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES,
    SID_NAME_USE, SetKernelObjectSecurity, TOKEN_QUERY, TokenUser,
    UNPROTECTED_DACL_SECURITY_INFORMATION,
};
use windows_sys::Win32::Storage::FileSystem::{
    CREATE_NEW, CreateDirectoryW, CreateFileW, DELETE, FILE_ATTRIBUTE_NORMAL,
    FILE_ATTRIBUTE_TAG_INFO, FILE_DISPOSITION_INFO, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_FLAG_OPEN_REPARSE_POINT, FILE_FLAG_OVERLAPPED, FILE_GENERIC_READ, FILE_LIST_DIRECTORY,
    FILE_NAME_NORMALIZED, FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_TYPE_DISK,
    FileAttributeTagInfo, FileDispositionInfo, GetFileInformationByHandleEx, GetFileType,
    GetFinalPathNameByHandleW, OPEN_EXISTING, READ_CONTROL, ReadFile, SECURITY_IDENTIFICATION,
    SECURITY_SQOS_PRESENT, SYNCHRONIZE, SetFileInformationByHandle, VOLUME_NAME_DOS, WRITE_DAC,
    WriteFile,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, IsProcessInJob,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    QueryInformationJobObject, SetInformationJobObject,
};
use windows_sys::Win32::System::Pipes::WaitNamedPipeW;
use windows_sys::Win32::System::Threading::{
    CREATE_SUSPENDED, CreateEventW, GetCurrentProcess, OpenProcessToken, OpenThread, ResumeThread,
    THREAD_SUSPEND_RESUME, WaitForSingleObject,
};

use crate::freigabe::{self, Freigabe};
use crate::liste::{self, Art, Sicherheit};
use crate::{Fehler, Sid};
use crate::{job, name, pfad, zeile, zeit};

// ---- Handles, errors, text ----------------------------------------------------------------------------------------------

/// The error of the last Win32 call of this thread.
fn letzter() -> Fehler {
    // SAFETY: `GetLastError` has no preconditions; it reads a value of this thread.
    os(unsafe { GetLastError() })
}

/// A Win32 error code as an error of this crate, through the one translation [`Fehler::aus_win32`].
fn os(code: u32) -> Fehler {
    Fehler::aus_win32(code)
}

// The codes of the translation are the codes of the system.
const _: () = {
    use crate::fehler::win32;
    assert!(win32::ERROR_FILE_NOT_FOUND == ERROR_FILE_NOT_FOUND);
    assert!(win32::ERROR_PATH_NOT_FOUND == ERROR_PATH_NOT_FOUND);
    assert!(win32::ERROR_FILE_EXISTS == ERROR_FILE_EXISTS);
    assert!(win32::ERROR_ALREADY_EXISTS == ERROR_ALREADY_EXISTS);
    assert!(win32::ERROR_UNTRUSTED_MOUNT_POINT == ERROR_UNTRUSTED_MOUNT_POINT);
};

/// An error of `std` as an error of this crate.
fn io(e: &std::io::Error) -> Fehler {
    match e.raw_os_error() {
        Some(c) => os(c.cast_unsigned()),
        None if e.kind() == std::io::ErrorKind::NotFound => Fehler::Fehlt,
        None => Fehler::Os(0),
    }
}

/// Takes a handle the system just returned. `None` for the null handle and for `INVALID_HANDLE_VALUE`.
fn besitzen(h: HANDLE) -> Option<OwnedHandle> {
    if h.is_null() || h == INVALID_HANDLE_VALUE {
        return None;
    }
    // SAFETY: the system returned this handle to us just now; it is valid and nobody else owns it.
    Some(unsafe { OwnedHandle::from_raw_handle(h as RawHandle) })
}

fn roh(datei: &File) -> HANDLE {
    datei.as_raw_handle().cast()
}

/// The bytes `b` in DWORD-aligned memory, as the system reads a descriptor or a list.
fn ausgerichtet(b: &[u8]) -> Vec<u32> {
    b.chunks(4)
        .map(|c| {
            let mut w = [0_u8; 4];
            w[..c.len()].copy_from_slice(c);
            u32::from_ne_bytes(w)
        })
        .collect()
}

/// A text as UTF-16 with a closing NUL; [`Fehler::Form`] when it holds a NUL itself.
fn breit(text: &str) -> Result<Vec<u16>, Fehler> {
    if text.contains('\0') {
        return Err(Fehler::Form);
    }
    Ok(text.encode_utf16().chain(std::iter::once(0)).collect())
}

/// The path as UTF-16 with a closing NUL; [`Fehler::Form`] when it holds a NUL itself.
fn breit_pfad(pfad: &Path) -> Result<Vec<u16>, Fehler> {
    let mut w: Vec<u16> = pfad.as_os_str().encode_wide().collect();
    if w.contains(&0) {
        return Err(Fehler::Form);
    }
    w.push(0);
    Ok(w)
}

// ---- The own user ---------------------------------------------------------------------------------------------------------

/// The SID of the user of this process, read once per process.
pub(crate) fn eigene_sid() -> Result<Sid, Fehler> {
    static SID: OnceLock<Result<Sid, Fehler>> = OnceLock::new();
    SID.get_or_init(sid_lesen).clone()
}

fn sid_lesen() -> Result<Sid, Fehler> {
    let mut token: HANDLE = ptr::null_mut();
    // SAFETY: the pseudo handle of this process; `token` receives a new handle that goes into an OwnedHandle at once.
    let ok = unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token) } != 0;
    let token = if ok { besitzen(token) } else { None }.ok_or_else(letzter)?;
    // 1024 bytes, aligned to 8: room for TOKEN_USER (a pointer and a DWORD) and the largest SID (68 bytes).
    let mut puffer = vec![0_u64; 128];
    let groesse = u32::try_from(puffer.len() * 8).unwrap_or(0);
    let mut laenge = 0_u32;
    // SAFETY: valid token with TOKEN_QUERY; `puffer` is as long as `groesse` says and lives for the call.
    let ok = unsafe {
        GetTokenInformation(
            token.as_raw_handle().cast(),
            TokenUser,
            puffer.as_mut_ptr().cast(),
            groesse,
            &raw mut laenge,
        )
    } != 0;
    if !ok {
        return Err(letzter());
    }
    // TOKEN_USER begins with the pointer to the SID, which the system placed inside `puffer`. The pointer is read as a number
    // from a copy of the bytes, and only bytes of the copy are read through it.
    let anfang = puffer.as_ptr() as usize;
    let bytes: Vec<u8> = puffer.iter().flat_map(|w| w.to_ne_bytes()).collect();
    let bytes = bytes
        .get(..usize::try_from(laenge).unwrap_or(0))
        .ok_or(Fehler::Form)?;
    let zeiger = bytes
        .get(..size_of::<usize>())
        .and_then(|b| b.try_into().ok())
        .map(usize::from_ne_bytes)
        .ok_or(Fehler::Form)?;
    let versatz = zeiger.checked_sub(anfang).ok_or(Fehler::Form)?;
    bytes
        .get(versatz..)
        .and_then(Sid::am_anfang)
        .ok_or(Fehler::Form)
}

// ---- Access lists of open handles ------------------------------------------------------------------------------------------

/// Attributes and whether the entry lies on a disk.
fn art_lesen(datei: &File) -> Result<(u32, bool), Fehler> {
    let mut info = FILE_ATTRIBUTE_TAG_INFO {
        FileAttributes: 0,
        ReparseTag: 0,
    };
    // SAFETY: valid handle; `info` has the layout of FILE_ATTRIBUTE_TAG_INFO, its size is passed, and it lives for the call.
    let ok = unsafe {
        GetFileInformationByHandleEx(
            roh(datei),
            FileAttributeTagInfo,
            (&raw mut info).cast(),
            u32::try_from(size_of::<FILE_ATTRIBUTE_TAG_INFO>()).unwrap_or(0),
        )
    } != 0;
    if !ok {
        return Err(letzter());
    }
    // SAFETY: valid handle; the call only reads its type.
    let platte = unsafe { GetFileType(roh(datei)) } == FILE_TYPE_DISK;
    Ok((info.FileAttributes, platte))
}

/// Owner and access list of the open handle `datei`, read as a copy of its self-relative descriptor.
pub(crate) fn sicherheit(griff: HANDLE, art: i32) -> Result<Sicherheit, Fehler> {
    let mut sd: PSECURITY_DESCRIPTOR = ptr::null_mut();
    // SAFETY: valid handle with READ_CONTROL; only the descriptor is asked for (owner and list lie inside it); it is freed
    // below with LocalFree, after its bytes are copied.
    let rc = unsafe {
        GetSecurityInfo(
            griff,
            art,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            &raw mut sd,
        )
    };
    if rc != 0 {
        return Err(os(rc));
    }
    if sd.is_null() {
        return Err(Fehler::Offen);
    }
    // SAFETY: `sd` is the valid self-relative descriptor of the call above; its length covers it whole, and the copy reads
    // exactly that many bytes before the descriptor is freed once.
    let kopie = unsafe {
        let n = GetSecurityDescriptorLength(sd) as usize;
        let kopie = std::slice::from_raw_parts(sd.cast::<u8>(), n).to_vec();
        LocalFree(sd);
        kopie
    };
    liste::beschreibung_lesen(&kopie)
}

/// The art check and the check "own list" on an open handle.
fn eigen_pruefen(datei: &File, art: Art) -> Result<(), Fehler> {
    let (attribute, platte) = art_lesen(datei)?;
    liste::art_pruefen(attribute, platte, art)?;
    let eigen = eigene_sid()?;
    liste::eigen_pruefen(&sicherheit(roh(datei), SE_FILE_OBJECT)?, &eigen, art)
}

pub(crate) fn eigen_oeffnen(pfad: &Path, art: Art, lesen: bool) -> Result<File, Fehler> {
    // no alternate data stream, no UNC share, no device path: the form before the first system call
    pfad::form(pfad)?;
    let zugriff = READ_CONTROL
        | FILE_READ_ATTRIBUTES
        | SYNCHRONIZE
        | if lesen { FILE_GENERIC_READ } else { 0 };
    let datei = OpenOptions::new()
        .access_mode(zugriff)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .security_qos_flags(SECURITY_IDENTIFICATION)
        .open(pfad)
        .map_err(|e| io(&e))?;
    eigen_pruefen(&datei, art)?;
    Ok(datei)
}

/// Marks the entry of the open handle for deletion; it goes when the last handle closes. For an entry this crate just made.
fn loeschen(datei: &File) {
    let info = FILE_DISPOSITION_INFO { DeleteFile: true };
    // SAFETY: valid handle opened with DELETE; `info` has the layout of FILE_DISPOSITION_INFO and lives for the call.
    unsafe {
        SetFileInformationByHandle(
            roh(datei),
            FileDispositionInfo,
            (&raw const info).cast(),
            u32::try_from(size_of::<FILE_DISPOSITION_INFO>()).unwrap_or(0),
        );
    }
}

pub(crate) fn eigen_anlegen(pfad: &Path, art: Art) -> Result<File, Fehler> {
    pfad::form(pfad)?;
    let eigen = eigene_sid()?;
    let name = breit_pfad(pfad)?;
    let bytes = liste::eigene_beschreibung(&eigen, art);
    // The descriptor in DWORD-aligned memory, as the system reads it.
    let mut sd = ausgerichtet(&bytes);
    let attribute = SECURITY_ATTRIBUTES {
        nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>()).unwrap_or(0),
        lpSecurityDescriptor: sd.as_mut_ptr().cast(),
        bInheritHandle: 0,
    };
    let datei = match art {
        Art::Datei => {
            // SAFETY: `name` ends with NUL; `attribute` and the descriptor it points to live for the call; CREATE_NEW never opens
            // an existing entry, and FILE_FLAG_OPEN_REPARSE_POINT follows no link at the name. The handle goes into a File at once.
            let h = unsafe {
                CreateFileW(
                    name.as_ptr(),
                    GENERIC_READ | GENERIC_WRITE | READ_CONTROL | DELETE,
                    FILE_SHARE_READ,
                    &raw const attribute,
                    CREATE_NEW,
                    FILE_ATTRIBUTE_NORMAL | FILE_FLAG_OPEN_REPARSE_POINT,
                    ptr::null_mut(),
                )
            };
            File::from(besitzen(h).ok_or_else(letzter)?)
        }
        Art::Ordner => {
            // SAFETY: `name` ends with NUL; `attribute` and the descriptor it points to live for the call. The call fails on an
            // existing entry.
            if unsafe { CreateDirectoryW(name.as_ptr(), &raw const attribute) } == 0 {
                return Err(letzter());
            }
            match OpenOptions::new()
                .access_mode(
                    READ_CONTROL
                        | FILE_READ_ATTRIBUTES
                        | FILE_LIST_DIRECTORY
                        | SYNCHRONIZE
                        | DELETE,
                )
                .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
                .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
                .security_qos_flags(SECURITY_IDENTIFICATION)
                .open(pfad)
            {
                Ok(d) => d,
                Err(e) => {
                    // The folder was made by this call and is empty; it goes by its path, the best that is left without a handle.
                    let _ = std::fs::remove_dir(pfad);
                    return Err(io(&e));
                }
            }
        }
    };
    let geprueft = art_lesen(&datei)
        .and_then(|(attribute, platte)| liste::art_pruefen(attribute, platte, art))
        .and_then(|()| sicherheit(roh(&datei), SE_FILE_OBJECT))
        .and_then(|s| liste::genau_eigen(&s, &eigen, art));
    if let Err(e) = geprueft {
        loeschen(&datei);
        return Err(e);
    }
    Ok(datei)
}

// ---- Canonical path ----------------------------------------------------------------------------------------------------------

pub(crate) fn kanonisch(griff: &File) -> Result<String, Fehler> {
    let mut puffer = vec![0_u16; 512];
    for _ in 0..2 {
        let laenge = u32::try_from(puffer.len()).unwrap_or(u32::MAX);
        // SAFETY: valid handle; `puffer` holds `laenge` UTF-16 units and lives for the call.
        let n = unsafe {
            GetFinalPathNameByHandleW(
                roh(griff),
                puffer.as_mut_ptr(),
                laenge,
                FILE_NAME_NORMALIZED | VOLUME_NAME_DOS,
            )
        } as usize;
        if n == 0 {
            return Err(letzter());
        }
        if n < puffer.len() {
            return String::from_utf16(&puffer[..n]).map_err(|_| Fehler::Form);
        }
        // too small: `n` is the length needed with the NUL
        puffer = vec![0_u16; n];
    }
    Err(os(ERROR_INSUFFICIENT_BUFFER))
}

/// Whether the two paths are equal by the upper-case table of the system: `CompareStringOrdinal` with `bIgnoreCase` TRUE
/// (decision on the case rule: no rule of this crate). A failure of the call is "not equal" (fail closed).
fn gleich_ordinal(a: &str, b: &str) -> bool {
    let wa: Vec<u16> = a.encode_utf16().collect();
    let wb: Vec<u16> = b.encode_utf16().collect();
    let (Ok(na), Ok(nb)) = (i32::try_from(wa.len()), i32::try_from(wb.len())) else {
        return false;
    };
    // SAFETY: both buffers hold exactly the given number of UTF-16 units and live for the call; the lengths are passed, so no
    // closing NUL is read.
    unsafe { CompareStringOrdinal(wa.as_ptr(), na, wb.as_ptr(), nb, 1) == CSTR_EQUAL }
}

pub(crate) fn nicht_umgelenkt(pfad: &Path, griff: &File) -> Result<(), Fehler> {
    let text = pfad::form(pfad)?;
    pfad::nicht_umgelenkt(text, &kanonisch(griff)?, gleich_ordinal)
}

/// Opens `pfad` with `zugriff`, following links, and checks art and canonical path.
pub(crate) fn kanonisch_oeffnen(pfad: &Path, art: Art, zugriff: u32) -> Result<File, Fehler> {
    let text = pfad::form(pfad)?;
    let datei = OpenOptions::new()
        .access_mode(zugriff | FILE_READ_ATTRIBUTES | SYNCHRONIZE)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .security_qos_flags(SECURITY_IDENTIFICATION)
        .open(pfad)
        .map_err(|e| io(&e))?;
    let (attribute, platte) = art_lesen(&datei)?;
    liste::art_pruefen(attribute, platte, art)?;
    pfad::nicht_umgelenkt(text, &kanonisch(&datei)?, gleich_ordinal)?;
    Ok(datei)
}

pub(crate) fn nicht_umgelenkt_oeffnen(pfad: &Path, art: Art) -> Result<File, Fehler> {
    kanonisch_oeffnen(pfad, art, READ_CONTROL)
}

// ---- AF_UNIX client ----------------------------------------------------------------------------------------------------------

/// `WSAStartup` once per process (version 2.2); `std` starts Winsock only for its own sockets.
fn winsock() -> Result<(), Fehler> {
    static START: OnceLock<i32> = OnceLock::new();
    let code = *START.get_or_init(|| {
        // SAFETY: WSADATA is plain data; all zero is a valid value to be overwritten.
        let mut daten: WSADATA = unsafe { std::mem::zeroed() };
        // SAFETY: `daten` has the layout of WSADATA and lives for the call.
        unsafe { WSAStartup(0x0202, &raw mut daten) }
    });
    if code == 0 {
        Ok(())
    } else {
        Err(Fehler::Os(code))
    }
}

fn wsa_fehler() -> i32 {
    // SAFETY: no argument; reads the error of the last Winsock call of this thread.
    unsafe { WSAGetLastError() }
}

/// The client of an `AF_UNIX` stream socket (Windows 10 and later). Each read and write has its own time limit; once a limit
/// has passed in a call, the stream is never used again ([`Fehler::Unbrauchbar`]), because Winsock leaves a stream whose
/// blocking call timed out in an undefined state. The socket is not inherited by children (`WSA_FLAG_NO_HANDLE_INHERIT`) and is
/// closed on drop.
#[derive(Debug)]
pub struct UnixKlient {
    sockel: OwnedSocket,
    kaputt: bool,
}

impl UnixKlient {
    /// Connects to the socket at `pfad` (its UTF-8 bytes, fewer than 108). Before the connection the parent folder of the socket
    /// is checked, because under Windows an `AF_UNIX` client cannot ask who the server is (no `SO_PEERCRED`); only the folder
    /// decides who may bind there. The path must have the form of [`crate::windows_pfad`]; the parent must be an own folder like
    /// 0700 ([`crate::eigen_oeffnen`] with [`Art::Ordner`]) and not redirected ([`crate::nicht_umgelenkt`]). Its handle stays open
    /// until the connection stands, so the folder cannot be renamed or removed in between.
    ///
    /// # Errors
    /// [`Fehler::Form`] for a path that is not UTF-8, holds a NUL, does not fit or has not the form; the errors of
    /// [`crate::eigen_oeffnen`] for the parent ([`Fehler::Fremd`], [`Fehler::Offen`], [`Fehler::Umgelenkt`], ...);
    /// [`Fehler::Umgelenkt`] when the parent is redirected on the way; [`Fehler::Os`] with the Winsock code when the socket
    /// cannot be made or the connection fails (no socket, no access).
    pub fn verbinden(pfad: &Path) -> Result<Self, Fehler> {
        let (adresse, eltern) = pfad::socket_pruefen(pfad.to_str().ok_or(Fehler::Form)?)?;
        let eltern = Path::new(eltern);
        let ordner = eigen_oeffnen(eltern, Art::Ordner, false)?;
        nicht_umgelenkt(eltern, &ordner)?;
        winsock()?;
        // SAFETY: plain values; a null protocol info is allowed.
        let s = unsafe {
            WSASocketW(
                i32::from(AF_UNIX),
                SOCK_STREAM,
                0,
                ptr::null(),
                0,
                WSA_FLAG_OVERLAPPED | WSA_FLAG_NO_HANDLE_INHERIT,
            )
        };
        if s == INVALID_SOCKET {
            return Err(Fehler::Os(wsa_fehler()));
        }
        // SAFETY: `s` is a new, valid socket that nothing else owns.
        let sockel = unsafe { OwnedSocket::from_raw_socket(s as u64) };
        let mut a = SOCKADDR_UN {
            sun_family: AF_UNIX,
            sun_path: [0; pfad::SUN_PATH],
        };
        for (z, b) in a.sun_path.iter_mut().zip(adresse) {
            *z = b.cast_signed();
        }
        let laenge = i32::try_from(size_of::<SOCKADDR_UN>()).unwrap_or(0);
        // SAFETY: valid socket; `a` is a whole SOCKADDR_UN that lives for the call, and its size is passed.
        if unsafe { connect(s, (&raw const a).cast(), laenge) } != 0 {
            return Err(Fehler::Os(wsa_fehler()));
        }
        // the checked parent was held open up to here
        drop(ordner);
        Ok(Self {
            sockel,
            kaputt: false,
        })
    }

    fn roh(&self) -> usize {
        usize::try_from(self.sockel.as_raw_socket()).unwrap_or(INVALID_SOCKET)
    }

    /// Sets the time limit `name` (`SO_RCVTIMEO` or `SO_SNDTIMEO`) to the time left.
    fn frist_setzen(&self, name: i32, bleibt: Duration) -> Result<(), Fehler> {
        let ms = zeit::millis(bleibt).to_ne_bytes();
        // SAFETY: valid socket; a DWORD of 4 bytes as the value of the option, alive for the call.
        if unsafe { setsockopt(self.roh(), SOL_SOCKET, name, ms.as_ptr(), 4) } == 0 {
            Ok(())
        } else {
            Err(Fehler::Os(wsa_fehler()))
        }
    }

    /// The error of a failed send or receive; a time limit makes the stream unusable.
    fn fehler(&mut self) -> Fehler {
        let code = wsa_fehler();
        if code == WSAETIMEDOUT {
            self.kaputt = true;
            Fehler::Frist
        } else {
            Fehler::Os(code)
        }
    }

    /// Writes all of `daten` within `frist`.
    ///
    /// # Errors
    /// [`Fehler::Unbrauchbar`] after an earlier time limit; [`Fehler::Frist`]; [`Fehler::Ende`] when the other side takes no
    /// byte; [`Fehler::Os`].
    pub fn schreiben(&mut self, daten: &[u8], frist: Duration) -> Result<(), Fehler> {
        if self.kaputt {
            return Err(Fehler::Unbrauchbar);
        }
        let ende = Instant::now() + frist;
        let mut rest = daten;
        while !rest.is_empty() {
            let bleibt = zeit::rest(ende).ok_or(Fehler::Frist)?;
            self.frist_setzen(SO_SNDTIMEO, bleibt)?;
            let n = i32::try_from(rest.len()).unwrap_or(i32::MAX);
            // SAFETY: valid socket; at most `n` bytes are read from `rest`, which lives for the call.
            let r = unsafe { send(self.roh(), rest.as_ptr(), n, 0) };
            match usize::try_from(r) {
                Ok(0) => return Err(Fehler::Ende),
                Ok(k) if k <= rest.len() => rest = &rest[k..],
                Ok(_) => return Err(Fehler::Os(0)),
                Err(_) => return Err(self.fehler()),
            }
        }
        Ok(())
    }

    /// Reads at most `puffer.len()` bytes within `frist`; 0 means the other side has closed.
    ///
    /// # Errors
    /// [`Fehler::Unbrauchbar`] after an earlier time limit; [`Fehler::Form`] for an empty buffer; [`Fehler::Frist`];
    /// [`Fehler::Os`].
    pub fn lesen(&mut self, puffer: &mut [u8], frist: Duration) -> Result<usize, Fehler> {
        if self.kaputt {
            return Err(Fehler::Unbrauchbar);
        }
        if puffer.is_empty() {
            return Err(Fehler::Form);
        }
        let bleibt = zeit::rest(Instant::now() + frist).ok_or(Fehler::Frist)?;
        self.frist_setzen(SO_RCVTIMEO, bleibt)?;
        let n = i32::try_from(puffer.len()).unwrap_or(i32::MAX);
        // SAFETY: valid socket; at most `n` bytes are written into `puffer`, which lives for the call.
        let r = unsafe { recv(self.roh(), puffer.as_mut_ptr(), n, 0) };
        match usize::try_from(r) {
            Ok(k) if k <= puffer.len() => Ok(k),
            Ok(_) => Err(Fehler::Os(0)),
            Err(_) => Err(self.fehler()),
        }
    }

    /// Ends both directions and closes the socket.
    ///
    /// # Errors
    /// [`Fehler::Os`] when `shutdown` fails; the socket is closed all the same.
    pub fn schliessen(self) -> Result<(), Fehler> {
        // SAFETY: valid socket; the call ends both directions, the drop of `self` closes it.
        if unsafe { shutdown(self.roh(), SD_BOTH) } == 0 {
            Ok(())
        } else {
            Err(Fehler::Os(wsa_fehler()))
        }
    }
}

// ---- Accounts ------------------------------------------------------------------------------------------------------------------

/// A copy of the SID at `sid` (memory of the system), if it is valid.
fn sid_kopie(sid: PSID) -> Option<Sid> {
    if sid.is_null() {
        return None;
    }
    // SAFETY: `sid` is not null and points at a SID that the system just returned; `IsValidSid` checks its form before
    // `GetLengthSid` reads its length, and the copy reads exactly that many bytes.
    unsafe {
        if IsValidSid(sid) == 0 {
            return None;
        }
        let n = GetLengthSid(sid) as usize;
        Sid::aus_bytes(std::slice::from_raw_parts(sid.cast::<u8>(), n))
    }
}

pub(crate) fn konto_sid(konto: &str) -> Result<Sid, Fehler> {
    if konto.is_empty() {
        return Err(Fehler::Form);
    }
    let name = breit(konto)?;
    // 128 bytes, aligned to 8: the largest SID has 68.
    let mut sid = vec![0_u64; 16];
    let mut laenge = u32::try_from(sid.len() * 8).unwrap_or(0);
    let mut domaene = vec![0_u16; 256];
    let mut domaene_laenge = u32::try_from(domaene.len()).unwrap_or(0);
    let mut art: SID_NAME_USE = 0;
    // SAFETY: `name` ends with NUL; `sid` and `domaene` are as long as their lengths say and live for the call, as do the out
    // values.
    let ok = unsafe {
        LookupAccountNameW(
            ptr::null(),
            name.as_ptr(),
            sid.as_mut_ptr().cast(),
            &raw mut laenge,
            domaene.as_mut_ptr(),
            &raw mut domaene_laenge,
            &raw mut art,
        )
    } != 0;
    if !ok {
        return Err(letzter());
    }
    // The documentation promises nothing about `laenge` after a success (measured in the VM: it stays the size of the buffer),
    // so the length comes from the head of the SID itself.
    let bytes: Vec<u8> = sid.iter().flat_map(|w| w.to_ne_bytes()).collect();
    Sid::am_anfang(&bytes).ok_or(Fehler::Form)
}

// ---- Control pipe ---------------------------------------------------------------------------------------------------------------

/// The time limit of a line at the control pipe (contract windows-einschluss: "Lesefrist 3 s je Zeile").
const STEUER_FRIST: Duration = Duration::from_secs(3);

/// The owner of the kernel object of the open handle `griff`.
fn besitzer_von(griff: HANDLE) -> Result<Option<Sid>, Fehler> {
    let mut sd: PSECURITY_DESCRIPTOR = ptr::null_mut();
    // SAFETY: valid handle with READ_CONTROL (in GENERIC_READ); only the owner is asked for; the descriptor is freed below with
    // LocalFree after its bytes are copied.
    let rc = unsafe {
        GetSecurityInfo(
            griff,
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            &raw mut sd,
        )
    };
    if rc != 0 {
        return Err(os(rc));
    }
    if sd.is_null() {
        return Err(Fehler::Besitzer);
    }
    // SAFETY: as in `sicherheit`: the valid self-relative descriptor of the call, copied whole and then freed once.
    let kopie = unsafe {
        let n = GetSecurityDescriptorLength(sd) as usize;
        let kopie = std::slice::from_raw_parts(sd.cast::<u8>(), n).to_vec();
        LocalFree(sd);
        kopie
    };
    liste::beschreibung_lesen(&kopie).map(|s| s.besitzer)
}

/// One overlapped call on `h` and its end within `frist`. `start` starts the call with the given `OVERLAPPED`. When the limit
/// passes, the call is cancelled and its end is still waited for, so that the `OVERLAPPED` and the buffer of the call are free
/// when the function returns. `ERROR_MORE_DATA` (a message longer than the buffer) counts as data.
fn ueberlappt(
    h: HANDLE,
    frist: Duration,
    start: impl FnOnce(*mut OVERLAPPED) -> i32,
) -> Result<u32, Fehler> {
    // SAFETY: an unnamed manual-reset event without security attributes; the handle goes into an OwnedHandle at once.
    let ereignis =
        besitzen(unsafe { CreateEventW(ptr::null(), 1, 0, ptr::null()) }).ok_or_else(letzter)?;
    // SAFETY: OVERLAPPED is plain data; all zero is its initial state.
    let mut ov: OVERLAPPED = unsafe { std::mem::zeroed() };
    ov.hEvent = ereignis.as_raw_handle().cast();
    let ovp = &raw mut ov;
    if start(ovp) == 0 {
        // SAFETY: no preconditions.
        let e = unsafe { GetLastError() };
        if e != ERROR_IO_PENDING {
            return Err(ende_oder(e));
        }
    }
    // SAFETY: waits on our own event.
    let w = unsafe { WaitForSingleObject(ereignis.as_raw_handle().cast(), zeit::millis(frist)) };
    let mut n = 0_u32;
    if w != WAIT_OBJECT_0 {
        // the error of the wait, read before the calls below overwrite it
        let fehler = if w == WAIT_TIMEOUT {
            Fehler::Frist
        } else {
            letzter()
        };
        // SAFETY: cancels our own pending call and waits for its end, so `ov` and the buffer are no longer used afterwards.
        unsafe {
            CancelIoEx(h, ovp);
            GetOverlappedResult(h, ovp, &raw mut n, 1);
        }
        return Err(fehler);
    }
    // SAFETY: the call started with `ov` has ended (its event is set); this reads its result.
    if unsafe { GetOverlappedResult(h, ovp, &raw mut n, 0) } == 0 {
        // SAFETY: no preconditions.
        let e = unsafe { GetLastError() };
        if e != ERROR_MORE_DATA {
            return Err(ende_oder(e));
        }
    }
    Ok(n)
}

/// The end of the connection is [`Fehler::Ende`], every other error stays.
fn ende_oder(e: u32) -> Fehler {
    if [ERROR_BROKEN_PIPE, ERROR_PIPE_NOT_CONNECTED, ERROR_NO_DATA].contains(&e) {
        Fehler::Ende
    } else {
        os(e)
    }
}

pub(crate) fn steuer_anfrage(
    pipe: &str,
    besitzer: &Sid,
    anfrage: &[u8],
) -> Result<Vec<u8>, Fehler> {
    if !pfad::pipe_name_gut(pipe) {
        return Err(Fehler::Form);
    }
    let zeile = zeile::anfrage_zeile(anfrage)?;
    let name = breit(pipe)?;
    let ende = Instant::now() + STEUER_FRIST;
    let griff = loop {
        // SAFETY: `name` ends with NUL; no security attributes; with SECURITY_SQOS_PRESENT the server may only identify the
        // caller, never act as it. The handle goes into an OwnedHandle at once.
        let h = unsafe {
            CreateFileW(
                name.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                0,
                ptr::null(),
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                ptr::null_mut(),
            )
        };
        // SAFETY: no preconditions; read before any other call of this thread.
        let e = unsafe { GetLastError() };
        if let Some(g) = besitzen(h) {
            break g;
        }
        if e != ERROR_PIPE_BUSY {
            return Err(os(e));
        }
        let bleibt = zeit::rest(ende).ok_or(Fehler::Frist)?;
        // SAFETY: `name` ends with NUL; the call only waits.
        unsafe { WaitNamedPipeW(name.as_ptr(), zeit::millis(bleibt)) };
    };
    let h: HANDLE = griff.as_raw_handle().cast();
    // the owner of the instance is checked before the first byte goes out
    if besitzer_von(h)?.as_ref() != Some(besitzer) {
        return Err(Fehler::Besitzer);
    }
    let mut rest = zeile.as_slice();
    while !rest.is_empty() {
        let bleibt = zeit::rest(ende).ok_or(Fehler::Frist)?;
        let laenge = u32::try_from(rest.len()).unwrap_or(u32::MAX);
        let daten = rest.as_ptr();
        // SAFETY: the data outlive the call, because `ueberlappt` waits for its end.
        let n = ueberlappt(h, bleibt, |ov| unsafe {
            WriteFile(h, daten, laenge, ptr::null_mut(), ov)
        })? as usize;
        if n == 0 || n > rest.len() {
            return Err(Fehler::Ende);
        }
        rest = &rest[n..];
    }
    let mut leser = zeile::Leser::default();
    let mut stueck = [0_u8; 512];
    loop {
        let bleibt = zeit::rest(ende).ok_or(Fehler::Frist)?;
        let laenge = u32::try_from(stueck.len()).unwrap_or(0);
        let ziel = stueck.as_mut_ptr();
        // SAFETY: the buffer outlives the call, because `ueberlappt` waits for its end.
        let n = ueberlappt(h, bleibt, |ov| unsafe {
            ReadFile(h, ziel, laenge, ptr::null_mut(), ov)
        })? as usize;
        if n == 0 || n > stueck.len() {
            return Err(Fehler::Ende);
        }
        if let Some(antwort) = leser.nehmen(&stueck[..n])? {
            return Ok(antwort);
        }
    }
}

// ---- App container -------------------------------------------------------------------------------------------------------------

/// `HRESULT_FROM_WIN32`.
fn hresult(code: u32) -> i32 {
    (0x8007_0000 | (code & 0xFFFF)).cast_signed()
}

pub(crate) fn appcontainer_sid(name: &str) -> Result<Sid, Fehler> {
    if !name::name_gut(name) {
        return Err(Fehler::Form);
    }
    let w = breit(name)?;
    let mut p: PSID = ptr::null_mut();
    // SAFETY: `w` ends with NUL; `p` receives a SID that is freed below with FreeSid after it is copied.
    let hr = unsafe { DeriveAppContainerSidFromAppContainerName(w.as_ptr(), &raw mut p) };
    if hr != 0 || p.is_null() {
        return Err(Fehler::Os(hr));
    }
    let sid = sid_kopie(p);
    // SAFETY: `p` came from DeriveAppContainerSidFromAppContainerName and is freed once; `sid` is a copy.
    unsafe { FreeSid(p) };
    sid.filter(Sid::ist_appcontainer).ok_or(Fehler::Form)
}

pub(crate) fn profil_anlegen(name: &str) -> Result<Sid, Fehler> {
    if !name::name_gut(name) {
        return Err(Fehler::Form);
    }
    let w = breit(name)?;
    let beschreibung = breit("Werkbank")?;
    let mut p: PSID = ptr::null_mut();
    // SAFETY: the three texts end with NUL; no capabilities (null, 0); `p` receives a SID that is freed below with FreeSid.
    let hr = unsafe {
        CreateAppContainerProfile(
            w.as_ptr(),
            w.as_ptr(),
            beschreibung.as_ptr(),
            ptr::null(),
            0,
            &raw mut p,
        )
    };
    let sid = if hr == 0 && !p.is_null() {
        let s = sid_kopie(p);
        // SAFETY: `p` came from CreateAppContainerProfile, is not null and is freed once; `s` is a copy.
        unsafe { FreeSid(p) };
        s.ok_or(Fehler::Form)?
    } else if hr == hresult(ERROR_ALREADY_EXISTS) {
        appcontainer_sid(name)?
    } else {
        return Err(Fehler::Os(hr));
    };
    // the SID of the profile is the SID of its name, also for a profile that existed
    if sid.ist_appcontainer() && sid == appcontainer_sid(name)? {
        Ok(sid)
    } else {
        Err(Fehler::Zurueckgelesen)
    }
}

pub(crate) fn profil_loeschen(name: &str) -> Result<(), Fehler> {
    if !name::name_gut(name) {
        return Err(Fehler::Form);
    }
    let w = breit(name)?;
    // SAFETY: `w` ends with NUL.
    let hr = unsafe { DeleteAppContainerProfile(w.as_ptr()) };
    let fehlt = [ERROR_NOT_FOUND, ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND].map(hresult);
    if hr == 0 || fehlt.contains(&hr) {
        Ok(())
    } else {
        Err(Fehler::Os(hr))
    }
}

// ---- Grants per SID -----------------------------------------------------------------------------------------------------------

/// Writes the list `acl` of the folder `griff`. With inheritance (`vererben`) through `SetSecurityInfo`, which hands the entries
/// down to what lies inside already; without, through `SetKernelObjectSecurity`, which changes the folder alone (a parent such
/// as `C:\` is never walked through). Protection and automatic inheritance of the old control word `alt` stay.
fn liste_schreiben(griff: &File, acl: &[u8], alt: u16, vererben: bool) -> Result<(), Fehler> {
    if vererben {
        let a = ausgerichtet(acl);
        let schutz = if alt & liste::SE_DACL_PROTECTED != 0 {
            PROTECTED_DACL_SECURITY_INFORMATION
        } else {
            UNPROTECTED_DACL_SECURITY_INFORMATION
        };
        // SAFETY: valid handle with WRITE_DAC; the list lies in DWORD-aligned memory that lives for the call; the system copies it.
        let rc = unsafe {
            SetSecurityInfo(
                roh(griff),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION | schutz,
                ptr::null_mut(),
                ptr::null_mut(),
                a.as_ptr().cast(),
                ptr::null(),
            )
        };
        if rc == 0 { Ok(()) } else { Err(os(rc)) }
    } else {
        let mut sd = ausgerichtet(&liste::listen_beschreibung(acl, alt));
        // SAFETY: valid handle with WRITE_DAC; a whole self-relative descriptor in DWORD-aligned memory that lives for the call.
        let ok = unsafe {
            SetKernelObjectSecurity(
                roh(griff),
                DACL_SECURITY_INFORMATION,
                sd.as_mut_ptr().cast(),
            )
        } != 0;
        if ok { Ok(()) } else { Err(letzter()) }
    }
}

/// Sets (`setzen`) or removes the grant `f` of `sid` on the open folder `griff` and reads the list back.
fn eine_freigabe(griff: &File, sid: &Sid, f: Freigabe, setzen: bool) -> Result<(), Fehler> {
    let vorher = sicherheit(roh(griff), SE_FILE_OBJECT)?;
    let liste = vorher.liste.as_ref().ok_or(Fehler::Offen)?;
    let neu = if setzen {
        freigabe::setzen(liste, sid, f)?
    } else {
        freigabe::entfernen(liste, sid, f)
    };
    let Some(neu) = neu else {
        return Ok(());
    };
    liste_schreiben(griff, &neu, vorher.steuerung, f.flags != 0)?;
    let nachher = sicherheit(roh(griff), SE_FILE_OBJECT)?;
    let gleich_geschuetzt = nachher.geschuetzt() == vorher.geschuetzt();
    match nachher.liste {
        Some(l) if gleich_geschuetzt && freigabe::hat(&l, sid, f) == setzen => Ok(()),
        _ => Err(Fehler::Zurueckgelesen),
    }
}

pub(crate) fn freigaben(
    sid: &Sid,
    arbeitsordner: &Path,
    programmordner: &[&Path],
    setzen: bool,
) -> Result<(), Fehler> {
    if !sid.ist_appcontainer() {
        return Err(Fehler::Form);
    }
    let a = arbeitsordner.to_str().ok_or(Fehler::Form)?;
    let p = programmordner
        .iter()
        .map(|p| p.to_str().ok_or(Fehler::Form))
        .collect::<Result<Vec<_>, _>>()?;
    let plan = freigabe::plan(a, &p)?;
    // every folder is opened and checked before the first list changes: a folder that cannot be written stops the call
    // before any change
    let griffe = plan
        .iter()
        .map(|(pfad, f)| {
            kanonisch_oeffnen(Path::new(pfad), Art::Ordner, READ_CONTROL | WRITE_DAC)
                .map(|g| (g, *f))
        })
        .collect::<Result<Vec<_>, _>>()?;
    for (g, f) in &griffe {
        eine_freigabe(g, sid, *f, setzen)?;
    }
    Ok(())
}

// ---- Job of a helper process --------------------------------------------------------------------------------------------------

/// A helper process in a job of its own with `KILL_ON_JOB_CLOSE` and without a way out (no `BREAKAWAY_OK`). Only this value holds
/// the handle of the job (it is not inherited); when it is dropped, the job closes and every process in it ends, also one that
/// the helper started. The process is not ended otherwise: its exit is the business of the caller ([`HilfsJob::kind`]).
#[derive(Debug)]
pub struct HilfsJob {
    kind: Child,
    _job: OwnedHandle,
}

impl HilfsJob {
    /// The process, for its pipes, its id and its exit.
    pub fn kind(&mut self) -> &mut Child {
        &mut self.kind
    }
}

/// The one thread of the process `pid`, opened to let it go on.
fn einziger_faden(pid: u32) -> Result<OwnedHandle, Fehler> {
    // SAFETY: plain values; the handle goes into an OwnedHandle at once.
    let bild =
        besitzen(unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) }).ok_or_else(letzter)?;
    let b: HANDLE = bild.as_raw_handle().cast();
    // SAFETY: THREADENTRY32 is plain data; all zero and then its size is the form the calls ask for.
    let mut e: THREADENTRY32 = unsafe { std::mem::zeroed() };
    e.dwSize = u32::try_from(size_of::<THREADENTRY32>()).unwrap_or(0);
    let mut ids = Vec::new();
    // SAFETY: valid snapshot; `e` lives for the calls and carries its size.
    let mut weiter = unsafe { Thread32First(b, &raw mut e) } != 0;
    while weiter {
        if e.th32OwnerProcessID == pid {
            ids.push(e.th32ThreadID);
        }
        // SAFETY: as above.
        weiter = unsafe { Thread32Next(b, &raw mut e) } != 0;
    }
    let id = job::ein_faden(&ids)?;
    // SAFETY: plain values; the thread cannot end while its process is suspended; the handle goes into an OwnedHandle at once.
    besitzen(unsafe { OpenThread(THREAD_SUSPEND_RESUME, 0, id) }).ok_or_else(letzter)
}

/// Makes the job, checks its limits, puts the suspended process `kind` into it and lets its thread go on.
fn einrichten(kind: &Child) -> Result<OwnedHandle, Fehler> {
    // SAFETY: no security attributes (the handle is not inherited) and no name; the handle goes into an OwnedHandle at once.
    let job =
        besitzen(unsafe { CreateJobObjectW(ptr::null(), ptr::null()) }).ok_or_else(letzter)?;
    let j: HANDLE = job.as_raw_handle().cast();
    let groesse = u32::try_from(size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>()).unwrap_or(0);
    // SAFETY: plain data; all zero means "no limit".
    let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
    info.BasicLimitInformation.LimitFlags = job::BEENDEN_BEIM_SCHLIESSEN;
    // SAFETY: valid job; `info` has the layout of the class and its size is passed.
    if unsafe {
        SetInformationJobObject(
            j,
            JobObjectExtendedLimitInformation,
            (&raw const info).cast(),
            groesse,
        )
    } == 0
    {
        return Err(letzter());
    }
    // SAFETY: plain data, overwritten by the call below.
    let mut zurueck: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: valid job; `zurueck` has the layout of the class and its size is passed.
    let gelesen = unsafe {
        QueryInformationJobObject(
            j,
            JobObjectExtendedLimitInformation,
            (&raw mut zurueck).cast(),
            groesse,
            ptr::null_mut(),
        )
    } != 0;
    if !gelesen {
        return Err(letzter());
    }
    if !job::grenzen_gut(zurueck.BasicLimitInformation.LimitFlags) {
        return Err(Fehler::Job);
    }
    let p: HANDLE = kind.as_raw_handle().cast();
    // SAFETY: valid job and process handle (the process handle of `Child` has PROCESS_ALL_ACCESS).
    if unsafe { AssignProcessToJobObject(j, p) } == 0 {
        return Err(letzter());
    }
    let mut drin = 0;
    // SAFETY: valid handles; `drin` lives for the call.
    if unsafe { IsProcessInJob(p, j, &raw mut drin) } == 0 {
        return Err(letzter());
    }
    if drin == 0 {
        return Err(Fehler::Job);
    }
    let faden = einziger_faden(kind.id())?;
    // SAFETY: valid thread handle with THREAD_SUSPEND_RESUME.
    let vorher = unsafe { ResumeThread(faden.as_raw_handle().cast()) };
    if !job::fortgesetzt(vorher) {
        return Err(Fehler::Job);
    }
    Ok(job)
}

pub(crate) fn im_job_starten(befehl: &mut Command) -> Result<HilfsJob, Fehler> {
    befehl.creation_flags(CREATE_SUSPENDED);
    let mut kind = befehl.spawn().map_err(|e| io(&e))?;
    match einrichten(&kind) {
        Ok(job) => Ok(HilfsJob { kind, _job: job }),
        Err(e) => {
            // the process never ran: it is ended before its thread goes on
            let _ = kind.kill();
            let _ = kind.wait();
            Err(e)
        }
    }
}

// ---- Tests (Windows only; they run in the Windows VM) --------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::process::Command;
    use std::sync::atomic::{AtomicU32, Ordering};

    use windows_sys::Win32::Networking::WinSock::{accept, bind, listen};

    use super::*;

    /// A fresh own folder of the test (made with [`eigen_anlegen`]) below the folder of temporary files, by its long path.
    pub(super) fn ordner() -> PathBuf {
        static N: AtomicU32 = AtomicU32::new(0);
        let tmp = std::env::temp_dir();
        let griff = OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(&tmp)
            .expect("temp folder");
        let lang = kanonisch(&griff).expect("canonical temp folder");
        let lang = lang.strip_prefix(r"\\?\").expect("prefix").to_owned();
        let pfad = PathBuf::from(lang).join(format!(
            "winsys-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        drop(eigen_anlegen(&pfad, Art::Ordner).expect("own folder"));
        pfad
    }

    fn icacls(pfad: &Path, args: &[&str]) {
        let st = Command::new("icacls")
            .arg(pfad)
            .args(args)
            .status()
            .expect("icacls");
        assert!(st.success(), "icacls {args:?}");
    }

    fn junction(link: &Path, ziel: &Path) {
        let st = Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(link)
            .arg(ziel)
            .status()
            .expect("mklink");
        assert!(st.success(), "mklink /J");
    }

    /// The own SID is a user SID of `NT AUTHORITY`.
    #[test]
    fn eigene_sid_ist_ein_nutzer() {
        let s = eigene_sid().expect("own SID");
        assert_eq!(s.autoritaet(), 5);
        assert!(s.text().starts_with("S-1-5-"));
        assert_eq!(eigene_sid(), Ok(s));
    }

    /// A made folder and file pass the own check; the counter probes: the other art, a second creation, a file with inherited
    /// entries, a file of another owner, a file with an entry for everyone, a junction and the device `NUL`.
    #[test]
    fn eigen_anlegen_und_pruefen_mit_gegenproben() {
        let o = ordner();
        assert!(eigen_oeffnen(&o, Art::Ordner, true).is_ok());
        let d = o.join("start.json");
        {
            let mut f = eigen_anlegen(&d, Art::Datei).expect("own file");
            std::io::Write::write_all(&mut f, b"{}").expect("write");
        }
        let f = eigen_oeffnen(&d, Art::Datei, true).expect("own file passes");
        assert_eq!(std::io::read_to_string(&f).expect("read"), "{}");
        drop(f);
        assert_eq!(
            eigen_oeffnen(&d, Art::Ordner, false).err(),
            Some(Fehler::Art)
        );
        assert_eq!(
            eigen_oeffnen(&o, Art::Datei, false).err(),
            Some(Fehler::Art)
        );
        assert_eq!(eigen_anlegen(&d, Art::Datei).err(), Some(Fehler::Besteht));
        assert_eq!(eigen_anlegen(&o, Art::Ordner).err(), Some(Fehler::Besteht));
        assert_eq!(
            eigen_oeffnen(&o.join("fehlt"), Art::Datei, false).err(),
            Some(Fehler::Fehlt)
        );
        // inherited: an own file (owner is the own SID, also under an elevated token, because `eigen_anlegen` names it) whose
        // list then takes the entries of its parent
        let geerbt = o.join("geerbt.json");
        drop(eigen_anlegen(&geerbt, Art::Datei).expect("own file"));
        assert!(eigen_oeffnen(&geerbt, Art::Datei, false).is_ok());
        icacls(&geerbt, &["/inheritance:e"]);
        assert_eq!(
            besitzer_der_datei(&geerbt),
            eigene_sid().expect("own SID"),
            "the owner stays the own SID"
        );
        assert_eq!(
            eigen_oeffnen(&geerbt, Art::Datei, false).err(),
            Some(Fehler::Offen)
        );
        // another owner
        let fremd = Path::new(r"C:\Windows\win.ini");
        assert_eq!(
            eigen_oeffnen(fremd, Art::Datei, false).err(),
            Some(Fehler::Fremd)
        );
        // an entry for everyone
        let jeder = o.join("jeder.json");
        drop(eigen_anlegen(&jeder, Art::Datei).expect("own file"));
        assert!(eigen_oeffnen(&jeder, Art::Datei, false).is_ok());
        icacls(&jeder, &["/grant", "*S-1-1-0:(R)"]);
        assert_eq!(
            eigen_oeffnen(&jeder, Art::Datei, false).err(),
            Some(Fehler::Offen)
        );
        // a junction to the own folder
        let ziel = o.join("ziel");
        drop(eigen_anlegen(&ziel, Art::Ordner).expect("own folder"));
        let link = o.join("link");
        junction(&link, &ziel);
        assert_eq!(
            eigen_oeffnen(&link, Art::Ordner, false).err(),
            Some(Fehler::Umgelenkt)
        );
        // a device name has no path form: refused before the system is asked
        assert_eq!(
            eigen_oeffnen(&o.join("NUL"), Art::Datei, false).err(),
            Some(Fehler::Form)
        );
        let _ = std::fs::remove_dir(&link);
        let _ = std::fs::remove_dir_all(&o);
    }

    /// The owner of the file at `pfad`, read from a handle that follows no link.
    fn besitzer_der_datei(pfad: &Path) -> Sid {
        let g = OpenOptions::new()
            .access_mode(READ_CONTROL | FILE_READ_ATTRIBUTES)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(pfad)
            .expect("open");
        sicherheit(roh(&g), SE_FILE_OBJECT)
            .expect("descriptor")
            .besitzer
            .expect("an owner")
    }

    /// W1: an alternate data stream, a UNC path and a `\\?\` path of an own file are refused with `Form` by both functions, also
    /// where the stream really exists. Counter probe: the file itself passes, and std reads the stream.
    #[test]
    fn eigen_oeffnen_und_anlegen_ohne_strom_unc_und_geraetepfad() {
        let o = ordner();
        let d = o.join("start.json");
        drop(eigen_anlegen(&d, Art::Datei).expect("own file"));
        assert!(
            eigen_oeffnen(&d, Art::Datei, true).is_ok(),
            "the file itself passes"
        );
        let text = d.to_str().expect("utf-8").to_owned();
        let strom = PathBuf::from(format!("{text}:strom"));
        std::fs::write(&strom, b"anders").expect("a stream of the own file");
        assert_eq!(std::fs::read(&strom).expect("read the stream"), b"anders");
        let unc = PathBuf::from(format!(r"\\localhost\{}$\{}", &text[..1], &text[3..]));
        let geraet = PathBuf::from(format!(r"\\?\{text}"));
        let unc_geraet =
            PathBuf::from(format!(r"\\?\UNC\localhost\{}$\{}", &text[..1], &text[3..]));
        for p in [&strom, &unc, &geraet, &unc_geraet] {
            assert_eq!(
                eigen_oeffnen(p, Art::Datei, true).err(),
                Some(Fehler::Form),
                "{p:?}"
            );
            assert_eq!(
                eigen_oeffnen(p, Art::Datei, false).err(),
                Some(Fehler::Form),
                "{p:?}"
            );
            assert_eq!(
                eigen_anlegen(p, Art::Datei).err(),
                Some(Fehler::Form),
                "{p:?}"
            );
        }
        let neu = PathBuf::from(format!(r"{text}-neu:strom"));
        assert_eq!(eigen_anlegen(&neu, Art::Datei).err(), Some(Fehler::Form));
        assert!(
            std::fs::symlink_metadata(o.join("start.json-neu")).is_err(),
            "nothing was made"
        );
        let _ = std::fs::remove_dir_all(&o);
    }

    /// `BUILTIN\Administrators`.
    fn administratoren() -> Sid {
        Sid::aus_text("S-1-5-32-544").expect("form")
    }

    /// An owner `BUILTIN\Administrators` is another owner (`Fremd`), as for the service. Under an elevated token std makes a file
    /// with that owner by default, and the check refuses it. Without elevation that owner cannot be had; then the test says so
    /// on stderr and checks that the default owner is the own SID and that the file fails only on its inherited list.
    #[test]
    #[allow(clippy::print_stderr)]
    fn besitzer_administratoren_ist_fremd() {
        let o = ordner();
        let d = o.join("von-std.json");
        std::fs::write(&d, b"x").expect("write");
        let besitzer = besitzer_der_datei(&d);
        if besitzer == administratoren() {
            assert_eq!(
                eigen_oeffnen(&d, Art::Datei, false).err(),
                Some(Fehler::Fremd)
            );
            eprintln!(
                "besitzer_administratoren_ist_fremd: GEMESSEN unter erhoehtem Token (Besitzer Administrators -> Fremd)"
            );
        } else {
            assert_eq!(
                besitzer,
                eigene_sid().expect("own SID"),
                "the default owner without elevation"
            );
            assert_eq!(
                eigen_oeffnen(&d, Art::Datei, false).err(),
                Some(Fehler::Offen)
            );
            eprintln!(
                "besitzer_administratoren_ist_fremd: NICHT GEMESSEN, das Token ist nicht erhoeht; der Fall Besitzer Administrators \
                 braucht einen Lauf als erhoehter Administrator"
            );
        }
        let _ = std::fs::remove_dir_all(&o);
    }

    /// The canonical path of an own folder is itself, also in another case; a junction and a short 8.3 name are redirections.
    #[test]
    fn kanonisch_und_nicht_umgelenkt_mit_gegenproben() {
        let o = ordner();
        let g = nicht_umgelenkt_oeffnen(&o, Art::Ordner).expect("own folder not redirected");
        let k = kanonisch(&g).expect("canonical");
        assert!(k.starts_with(r"\\?\"), "{k}");
        assert!(
            k.to_lowercase()
                .ends_with(&o.to_string_lossy().to_lowercase()[2..])
        );
        let gross = PathBuf::from(o.to_string_lossy().to_uppercase());
        assert!(nicht_umgelenkt(&gross, &g).is_ok(), "case does not matter");
        assert_eq!(
            nicht_umgelenkt_oeffnen(&o, Art::Datei).err(),
            Some(Fehler::Art)
        );
        let innen = o.join("innen");
        drop(eigen_anlegen(&innen, Art::Ordner).expect("own folder"));
        let link = o.join("link");
        junction(&link, &innen);
        assert_eq!(
            nicht_umgelenkt_oeffnen(&link, Art::Ordner).err(),
            Some(Fehler::Umgelenkt)
        );
        let lang = o.join("ein-recht-langer-name-fuer-kurz");
        drop(eigen_anlegen(&lang, Art::Ordner).expect("own folder"));
        // cmd reads its command line itself and knows no backslash escaping, so the line goes to it unchanged (`raw_arg`)
        let aus = Command::new("cmd")
            .raw_arg(format!(
                "/c for %I in (\"{}\") do @echo %~sI",
                lang.display()
            ))
            .output()
            .expect("short name");
        let kurz = String::from_utf8_lossy(&aus.stdout).trim().to_owned();
        // The VM has 8.3 names on C:; a volume without them makes this red, never skipped.
        assert!(
            pfad::windows_pfad(&kurz)
                && kurz.contains('~')
                && !kurz.eq_ignore_ascii_case(&lang.to_string_lossy()),
            "no 8.3 name for {}: {kurz:?} (8dot3 off on this volume?)",
            lang.display()
        );
        assert!(
            Path::new(&kurz).is_dir(),
            "the short name names the folder: {kurz}"
        );
        assert_eq!(
            nicht_umgelenkt_oeffnen(Path::new(&kurz), Art::Ordner).err(),
            Some(Fehler::Umgelenkt),
            "{kurz}"
        );
        assert_eq!(
            nicht_umgelenkt_oeffnen(Path::new(r"\\?\C:\Windows"), Art::Ordner).err(),
            Some(Fehler::Form)
        );
        drop(g);
        let _ = std::fs::remove_dir(&link);
        let _ = std::fs::remove_dir_all(&o);
    }

    /// A listening `AF_UNIX` socket of the test at `pfad`.
    fn hoerer(pfad: &Path) -> OwnedSocket {
        winsock().expect("winsock");
        // SAFETY: plain values.
        let s = unsafe {
            WSASocketW(
                i32::from(AF_UNIX),
                SOCK_STREAM,
                0,
                ptr::null(),
                0,
                WSA_FLAG_NO_HANDLE_INHERIT,
            )
        };
        assert_ne!(s, INVALID_SOCKET);
        // SAFETY: a new socket that nothing else owns.
        let sockel = unsafe { OwnedSocket::from_raw_socket(s as u64) };
        let mut a = SOCKADDR_UN {
            sun_family: AF_UNIX,
            sun_path: [0; pfad::SUN_PATH],
        };
        for (z, b) in a
            .sun_path
            .iter_mut()
            .zip(pfad::sun_path(pfad.to_str().expect("utf-8")).expect("fits"))
        {
            *z = b.cast_signed();
        }
        let laenge = i32::try_from(size_of::<SOCKADDR_UN>()).expect("size");
        // SAFETY: valid socket and a whole address that lives for the calls.
        unsafe {
            assert_eq!(
                bind(s, (&raw const a).cast(), laenge),
                0,
                "bind {}",
                wsa_fehler()
            );
            assert_eq!(listen(s, 4), 0);
        }
        sockel
    }

    fn annehmen(h: &OwnedSocket) -> OwnedSocket {
        let roh = usize::try_from(h.as_raw_socket()).expect("socket");
        // SAFETY: valid listening socket; no address is asked for.
        let s = unsafe { accept(roh, ptr::null_mut(), ptr::null_mut()) };
        assert_ne!(s, INVALID_SOCKET);
        // SAFETY: a new socket that nothing else owns.
        unsafe { OwnedSocket::from_raw_socket(s as u64) }
    }

    /// The client writes and reads within its limits; a read past its limit gives `Frist` and makes the stream unusable;
    /// a missing socket and a path that does not fit are refused.
    #[test]
    fn unix_klient_mit_gegenproben() {
        let o = ordner();
        let pfad = o.join("m.sock");
        let h = hoerer(&pfad);
        let mut k = UnixKlient::verbinden(&pfad).expect("connect");
        let server = annehmen(&h);
        let roh_s = usize::try_from(server.as_raw_socket()).expect("socket");
        k.schreiben(b"66 lauf.datei_modus\n", Duration::from_secs(3))
            .expect("write");
        let mut puffer = [0_u8; 64];
        // SAFETY: valid socket; at most 64 bytes into `puffer`.
        let gelesen = unsafe { recv(roh_s, puffer.as_mut_ptr(), 64, 0) };
        assert_eq!(
            &puffer[..usize::try_from(gelesen).expect("read")],
            b"66 lauf.datei_modus\n"
        );
        // SAFETY: valid socket; 6 bytes from a literal.
        assert_eq!(unsafe { send(roh_s, b"laeuft".as_ptr(), 6, 0) }, 6);
        let mut antwort = [0_u8; 16];
        assert_eq!(k.lesen(&mut antwort, Duration::from_secs(3)), Ok(6));
        assert_eq!(&antwort[..6], b"laeuft");
        assert_eq!(k.lesen(&mut [], Duration::from_secs(1)), Err(Fehler::Form));
        let start = Instant::now();
        assert_eq!(
            k.lesen(&mut antwort, Duration::from_millis(200)),
            Err(Fehler::Frist)
        );
        assert!(start.elapsed() < Duration::from_secs(2));
        assert_eq!(
            k.lesen(&mut antwort, Duration::from_secs(1)),
            Err(Fehler::Unbrauchbar)
        );
        assert_eq!(
            k.schreiben(b"x", Duration::from_secs(1)),
            Err(Fehler::Unbrauchbar)
        );
        drop(k);
        let mut k2 = UnixKlient::verbinden(&pfad).expect("connect again");
        let s2 = annehmen(&h);
        drop(s2);
        assert_eq!(
            k2.lesen(&mut antwort, Duration::from_secs(3)),
            Ok(0),
            "end of the other side"
        );
        // after the end of the other side `shutdown` may fail; the socket is closed either way
        let _ = k2.schliessen();
        assert!(matches!(
            UnixKlient::verbinden(&o.join("fehlt.sock")),
            Err(Fehler::Os(_))
        ));
        let lang = o.join("a".repeat(120));
        assert_eq!(UnixKlient::verbinden(&lang).err(), Some(Fehler::Form));
        drop(h);
        let _ = std::fs::remove_dir_all(&o);
    }

    /// Connects a client to `pfad` and closes it again.
    fn verbindet(pfad: &Path) -> Result<(), Fehler> {
        UnixKlient::verbinden(pfad).map(drop)
    }

    /// W3: the client connects only when the parent folder of the socket is an own folder that is not redirected. Counter
    /// probes, each with a listening server that would take the connection: a folder of another owner, a folder whose list is
    /// opened to everyone (it connected before), a junction on the way, and a path without the form.
    #[test]
    fn unix_klient_prueft_den_elternordner() {
        let o = ordner();
        let lauf = o.join("lauf");
        drop(eigen_anlegen(&lauf, Art::Ordner).expect("own folder"));
        let sock = lauf.join("m.sock");
        let h = hoerer(&sock);
        assert_eq!(
            verbindet(&sock),
            Ok(()),
            "an own folder: the connection stands"
        );
        drop(annehmen(&h));
        // a junction to the own folder: the same server, but the parent is a reparse point
        let link = o.join("link");
        junction(&link, &lauf);
        assert_eq!(verbindet(&link.join("m.sock")), Err(Fehler::Umgelenkt));
        // a junction further up: the parent itself is a plain own folder, but its path is redirected
        let oben = o.join("oben");
        junction(&oben, &o);
        assert_eq!(
            verbindet(&oben.join("lauf").join("m.sock")),
            Err(Fehler::Umgelenkt)
        );
        // the list of the parent opened to everyone
        icacls(&lauf, &["/grant", "*S-1-1-0:(OI)(CI)(F)"]);
        assert_eq!(verbindet(&sock), Err(Fehler::Offen));
        drop(h);
        // a folder of another owner (made by std below the temporary folder, so its list is inherited, too) and one of the
        // system
        let fremd = std::env::temp_dir().join(format!("winsys-fremd-{}", std::process::id()));
        std::fs::create_dir(&fremd).expect("folder");
        let fremd = PathBuf::from(
            kanonisch(&nicht_umgelenkt_oeffnen(&fremd, Art::Ordner).expect("open"))
                .expect("canonical")
                .strip_prefix(r"\\?\")
                .expect("prefix")
                .to_owned(),
        );
        let fremd_sock = fremd.join("m.sock");
        let h2 = hoerer(&fremd_sock);
        assert!(
            matches!(verbindet(&fremd_sock), Err(Fehler::Offen | Fehler::Fremd)),
            "a folder not made as an own folder"
        );
        drop(h2);
        assert_eq!(
            verbindet(Path::new(r"C:\Windows\m.sock")),
            Err(Fehler::Fremd)
        );
        assert_eq!(
            verbindet(Path::new(r"\\?\C:\Windows\m.sock")),
            Err(Fehler::Form)
        );
        let _ = std::fs::remove_dir(&oben);
        let _ = std::fs::remove_dir(&link);
        let _ = std::fs::remove_dir_all(&fremd);
        let _ = std::fs::remove_dir_all(&o);
    }

    /// W2, the three outer tests of the review: (a) a folder opened in another spelling gives the final path in the spelling on
    /// the disk and the same key; (b) the folders `k` and U+212A KELVIN SIGN side by side are two folders with two keys; (c) a
    /// work folder with `ß` passes "not redirected" and gets a key.
    #[test]
    fn ordner_schluessel_am_griff() {
        let o = ordner();
        let text = o.to_str().expect("utf-8").to_owned();
        // (a)
        let gemischt = o.join("GeMischt");
        drop(eigen_anlegen(&gemischt, Art::Ordner).expect("own folder"));
        let gross = PathBuf::from(format!(r"{text}\GEMISCHT"));
        let g1 = nicht_umgelenkt_oeffnen(&gemischt, Art::Ordner).expect("open");
        let g2 = nicht_umgelenkt_oeffnen(&gross, Art::Ordner)
            .expect("another spelling is not redirected");
        let k2 = kanonisch(&g2).expect("canonical");
        assert_eq!(
            k2,
            format!(r"\\?\{text}\GeMischt"),
            "the spelling on the disk"
        );
        let s = crate::ordner_schluessel_von(&g1).expect("key");
        assert_eq!(crate::ordner_schluessel_von(&g2), Ok(s.clone()));
        assert_eq!(
            crate::ordner_schluessel(&format!(r"{text}\GeMischt")),
            Ok(s.clone())
        );
        assert_ne!(
            crate::ordner_schluessel(&format!(r"{text}\GEMISCHT")),
            Ok(s),
            "the key of the given spelling is another one"
        );
        // (b)
        let klein = o.join("k");
        let kelvin = o.join("\u{212A}");
        drop(eigen_anlegen(&klein, Art::Ordner).expect("folder k"));
        drop(
            eigen_anlegen(&kelvin, Art::Ordner)
                .expect("folder KELVIN SIGN beside k: NTFS keeps them apart"),
        );
        let gk = nicht_umgelenkt_oeffnen(&klein, Art::Ordner).expect("open k");
        let gkelvin = nicht_umgelenkt_oeffnen(&kelvin, Art::Ordner).expect("open KELVIN SIGN");
        let sk = crate::ordner_schluessel_von(&gk).expect("key k");
        let skelvin = crate::ordner_schluessel_von(&gkelvin).expect("key KELVIN SIGN");
        assert_ne!(sk, skelvin, "two folders, two keys");
        assert_eq!(
            nicht_umgelenkt(&kelvin, &gk),
            Err(Fehler::Umgelenkt),
            "k is not KELVIN SIGN"
        );
        assert_eq!(nicht_umgelenkt(&o.join("K"), &gk), Ok(()), "K is k");
        // (c)
        let strasse = o.join("Straße");
        drop(eigen_anlegen(&strasse, Art::Ordner).expect("folder with ß"));
        let gs = nicht_umgelenkt_oeffnen(&strasse, Art::Ordner).expect("ß is not redirected");
        let ss = crate::ordner_schluessel_von(&gs).expect("key with ß");
        assert_eq!(crate::ordner_schluessel(&format!("{text}\\Straße")), Ok(ss));
        assert!(nicht_umgelenkt(&o.join("STRAßE"), &gs).is_ok());
        assert_eq!(
            nicht_umgelenkt(&o.join("Strasse"), &gs),
            Err(Fehler::Umgelenkt),
            "ss is not ß"
        );
        drop((g1, g2, gk, gkelvin, gs));
        let _ = std::fs::remove_dir_all(&o);
    }

    // ---- Part B --------------------------------------------------------------------------------------------------------------

    use windows_sys::Win32::Foundation::{CloseHandle, WAIT_FAILED};
    use windows_sys::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE, PIPE_WAIT,
    };
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE};

    /// Known accounts resolve to their SIDs; an unknown one and an empty name are refused.
    #[test]
    fn konten() {
        assert_eq!(konto_sid(r"NT AUTHORITY\SYSTEM"), Ok(Sid::system()));
        assert_eq!(konto_sid("SYSTEM"), Ok(Sid::system()));
        assert!(matches!(
            konto_sid(r"NT SERVICE\wb-gibt-es-nicht"),
            Err(Fehler::Os(_))
        ));
        assert_eq!(konto_sid(""), Err(Fehler::Form));
        assert_eq!(konto_sid("a\0b"), Err(Fehler::Form));
        let eigen = eigene_sid().expect("own SID");
        let dienstkonto =
            konto_sid(r"NT SERVICE\TrustedInstaller").expect("a service account of every Windows");
        assert_ne!(dienstkonto, eigen);
        assert_eq!(dienstkonto.autoritaet(), 5);
        assert_eq!(
            dienstkonto.unter().first(),
            Some(&80),
            "a service SID S-1-5-80-…"
        );
        assert_eq!(dienstkonto.unter().len(), 6);
    }

    /// The account of the platform service (H4, outer test of the review). It exists only where the service is installed; a
    /// missing account makes this test red with that message, it is never skipped.
    #[test]
    fn konto_der_plattform() {
        let sid = match konto_sid(crate::PLATTFORM_KONTO) {
            Ok(s) => s,
            Err(e) => panic!(
                "the account {} is missing or cannot be read on this machine ({e:?}); install the platform service in the VM",
                crate::PLATTFORM_KONTO
            ),
        };
        assert_eq!(sid.autoritaet(), 5);
        assert_eq!(
            sid.unter().first(),
            Some(&80),
            "a service SID S-1-5-80-…: {sid:?}"
        );
        assert_eq!(sid.unter().len(), 6, "{sid:?}");
        assert_eq!(
            Sid::aus_bytes(sid.bytes()),
            Some(sid.clone()),
            "the copy holds the SID exactly"
        );
    }

    /// What the test server does after the connection.
    enum Antwort {
        /// Sends these bytes, then closes.
        Senden(Vec<u8>),
        /// Sends nothing and holds the connection this long.
        Schweigen(Duration),
    }

    /// A pipe server of this process with one instance at `name` (owner: the default owner of this token). Returns the owner of the
    /// instance and a thread that serves one connection and gives back the bytes it read up to an LF or the end.
    fn pipe_server(name: &str, antwort: Antwort) -> (Sid, std::thread::JoinHandle<Vec<u8>>) {
        let w = breit(name).expect("name");
        // SAFETY: a valid name; one instance in byte mode, blocking; default security; the handle goes into an OwnedHandle.
        let h = unsafe {
            CreateNamedPipeW(
                w.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                1,
                8192,
                8192,
                0,
                ptr::null(),
            )
        };
        let griff = besitzen(h).expect("pipe server");
        let besitzer = besitzer_von(griff.as_raw_handle().cast())
            .expect("owner")
            .expect("an owner");
        let faden = std::thread::spawn(move || {
            let h: HANDLE = griff.as_raw_handle().cast();
            // SAFETY: our own blocking pipe; no overlapped I/O.
            unsafe { ConnectNamedPipe(h, ptr::null_mut()) };
            let mut gelesen = Vec::new();
            let mut stueck = [0_u8; 1024];
            loop {
                let mut n = 0_u32;
                // SAFETY: our own pipe; at most 1024 bytes into `stueck`.
                let ok =
                    unsafe { ReadFile(h, stueck.as_mut_ptr(), 1024, &raw mut n, ptr::null_mut()) }
                        != 0;
                if !ok || n == 0 {
                    break;
                }
                gelesen.extend_from_slice(&stueck[..n as usize]);
                if gelesen.contains(&b'\n') {
                    break;
                }
            }
            match antwort {
                Antwort::Senden(b) => {
                    let mut n = 0_u32;
                    let laenge = u32::try_from(b.len()).expect("small");
                    // SAFETY: our own pipe; `b` lives for the call.
                    unsafe { WriteFile(h, b.as_ptr(), laenge, &raw mut n, ptr::null_mut()) };
                }
                Antwort::Schweigen(d) => std::thread::sleep(d),
            }
            drop(griff);
            gelesen
        });
        (besitzer, faden)
    }

    fn pipe_name() -> String {
        static N: AtomicU32 = AtomicU32::new(0);
        format!(
            r"\\.\pipe\winsys-test-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        )
    }

    /// One line out and one back; the counter probes: a wrong owner (no byte reaches the server), an answer too long, bytes after
    /// the LF, the end before the LF, no answer within 3 s, a request too long, a missing pipe and a name that is no pipe.
    #[test]
    fn steuer_pipe_mit_gegenproben() {
        let name = pipe_name();
        let (besitzer, s) = pipe_server(&name, Antwort::Senden(b"{\"ok\":true}\n".to_vec()));
        assert_eq!(
            steuer_anfrage(&name, &besitzer, b"{\"op\":\"peer\"}"),
            Ok(b"{\"ok\":true}".to_vec())
        );
        assert_eq!(s.join().expect("server"), b"{\"op\":\"peer\"}\n");

        let name = pipe_name();
        let (besitzer, s) = pipe_server(&name, Antwort::Senden(b"{}\n".to_vec()));
        assert_ne!(besitzer, Sid::system());
        assert_eq!(
            steuer_anfrage(&name, &Sid::system(), b"{}"),
            Err(Fehler::Besitzer)
        );
        assert_eq!(
            s.join().expect("server"),
            b"",
            "no byte before the owner check"
        );

        let name = pipe_name();
        let (besitzer, s) = pipe_server(&name, Antwort::Senden(vec![b'a'; 5000]));
        assert_eq!(steuer_anfrage(&name, &besitzer, b"{}"), Err(Fehler::ZuLang));
        let _ = s.join();

        let name = pipe_name();
        let (besitzer, s) = pipe_server(&name, Antwort::Senden(b"{}\n{}\n".to_vec()));
        assert_eq!(steuer_anfrage(&name, &besitzer, b"{}"), Err(Fehler::ZuLang));
        let _ = s.join();

        let name = pipe_name();
        let (besitzer, s) = pipe_server(&name, Antwort::Senden(b"{\"ok\":".to_vec()));
        assert_eq!(steuer_anfrage(&name, &besitzer, b"{}"), Err(Fehler::Ende));
        let _ = s.join();

        let name = pipe_name();
        let (besitzer, s) = pipe_server(&name, Antwort::Schweigen(Duration::from_secs(5)));
        let start = Instant::now();
        assert_eq!(steuer_anfrage(&name, &besitzer, b"{}"), Err(Fehler::Frist));
        let dauer = start.elapsed();
        assert!(
            dauer >= Duration::from_millis(2900) && dauer < Duration::from_secs(4),
            "{dauer:?}"
        );
        let _ = s.join();

        assert_eq!(
            steuer_anfrage(
                &pipe_name(),
                &Sid::system(),
                &vec![b'a'; crate::ZEILE_MAX + 1]
            ),
            Err(Fehler::ZuLang)
        );
        assert_eq!(
            steuer_anfrage(&pipe_name(), &Sid::system(), b"{}"),
            Err(Fehler::Fehlt)
        );
        assert_eq!(
            steuer_anfrage(r"C:\Windows\win.ini", &Sid::system(), b"{}"),
            Err(Fehler::Form)
        );
        assert_eq!(
            steuer_anfrage(&pipe_name(), &Sid::system(), b"{}\n"),
            Err(Fehler::Form)
        );
    }

    /// A name of a test container for this run.
    fn test_name() -> String {
        static N: AtomicU32 = AtomicU32::new(0);
        let schluessel = crate::ordner_schluessel(&format!(
            r"C:\winsys-test\{}\{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ))
        .expect("key");
        crate::appcontainer_name(&eigene_sid().expect("own SID"), &schluessel).expect("name")
    }

    /// A profile is made once and then taken as it is; its SID is the SID of its name; removing it twice succeeds. Counter
    /// probes: names without the form.
    #[test]
    fn profil_mit_gegenproben() {
        let name = test_name();
        let sid = profil_anlegen(&name).expect("profile");
        assert!(sid.ist_appcontainer(), "{sid:?}");
        assert_eq!(profil_anlegen(&name), Ok(sid.clone()), "idempotent");
        assert_eq!(appcontainer_sid(&name), Ok(sid.clone()));
        assert_ne!(appcontainer_sid(&test_name()), Ok(sid));
        assert_eq!(profil_loeschen(&name), Ok(()));
        assert_eq!(profil_loeschen(&name), Ok(()), "repeatable");
        for falsch in [
            "",
            "wb.",
            "WB.0123456789abcdef0123456789abcdef",
            "wb.0123456789abcdef0123456789abcdeX",
        ] {
            assert_eq!(appcontainer_sid(falsch), Err(Fehler::Form), "{falsch}");
            assert_eq!(profil_anlegen(falsch), Err(Fehler::Form), "{falsch}");
            assert_eq!(profil_loeschen(falsch), Err(Fehler::Form), "{falsch}");
        }
    }

    fn liste_von(pfad: &Path) -> liste::Liste {
        let g = kanonisch_oeffnen(pfad, Art::Ordner, READ_CONTROL).expect("open");
        sicherheit(roh(&g), SE_FILE_OBJECT)
            .expect("read")
            .liste
            .expect("list")
    }

    /// A grant on one folder is set once, reaches a file that lay there already when it is handed down, and is removed exactly;
    /// a parent grant is not handed down.
    #[test]
    fn eine_freigabe_setzen_und_entfernen() {
        let o = ordner();
        // a folder that lay there already and takes the entries of its parent (made by std, so its list is not protected)
        let innen = o.join("schon-da");
        std::fs::create_dir(&innen).expect("folder");
        let sid = Sid::aus_text("S-1-15-2-11-22-33-44-55-66-77").expect("form");
        let geerbt_von = |l: &liste::Liste| {
            l.eintraege
                .iter()
                .any(|e| e.sid.as_ref() == Some(&sid) && e.flags & liste::GEERBT != 0)
        };
        let g = kanonisch_oeffnen(&o, Art::Ordner, READ_CONTROL | WRITE_DAC).expect("open");
        let vorher = liste_von(&o);
        eine_freigabe(&g, &sid, freigabe::ARBEIT, true).expect("set");
        let l = liste_von(&o);
        assert!(freigabe::hat(&l, &sid, freigabe::ARBEIT));
        assert_eq!(l.eintraege.len(), vorher.eintraege.len() + 1);
        eine_freigabe(&g, &sid, freigabe::ARBEIT, true).expect("set again");
        assert_eq!(
            liste_von(&o).eintraege.len(),
            l.eintraege.len(),
            "idempotent"
        );
        assert!(
            geerbt_von(&liste_von(&innen)),
            "the folder inside took the entry"
        );
        eine_freigabe(&g, &sid, freigabe::ARBEIT, false).expect("remove");
        assert_eq!(liste_von(&o), vorher, "exactly the old list");
        assert!(
            !geerbt_von(&liste_von(&innen)),
            "and the folder inside lost it"
        );
        eine_freigabe(&g, &sid, freigabe::ARBEIT, false).expect("remove again");
        eine_freigabe(&g, &sid, freigabe::ELTERN, true).expect("parent");
        let l = liste_von(&o);
        assert!(freigabe::hat(&l, &sid, freigabe::ELTERN));
        assert!(!freigabe::hat(&l, &sid, freigabe::ARBEIT));
        assert!(
            !geerbt_von(&liste_von(&innen)),
            "a parent grant is not handed down"
        );
        eine_freigabe(&g, &sid, freigabe::ELTERN, false).expect("remove parent");
        assert_eq!(liste_von(&o), vorher);
        drop(g);
        let _ = std::fs::remove_dir_all(&o);
    }

    /// H2, outer test of the review: a grant with inheritance on a folder whose child file is open without any sharing. The
    /// documentation of `SetSecurityInfo` says that it then does not hand the entry down to that child. The test measures it:
    /// green when the child took the entry; red with that message when the call reported success but left the child out.
    #[test]
    fn freigabe_mit_offenem_kind() {
        let o = ordner();
        let kind = o.join("offen.txt");
        std::fs::write(&kind, b"x").expect("child");
        let sid = Sid::aus_text("S-1-15-2-11-22-33-44-55-66-79").expect("form");
        let erbt = |pfad: &Path| {
            let g = OpenOptions::new()
                .access_mode(READ_CONTROL | FILE_READ_ATTRIBUTES)
                .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
                .open(pfad)
                .expect("open child");
            sicherheit(roh(&g), SE_FILE_OBJECT)
                .expect("read")
                .liste
                .expect("list")
                .eintraege
                .iter()
                .any(|e| e.sid.as_ref() == Some(&sid) && e.flags & liste::GEERBT != 0)
        };
        assert!(!erbt(&kind));
        let g = kanonisch_oeffnen(&o, Art::Ordner, READ_CONTROL | WRITE_DAC).expect("open");
        let gesperrt = OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&kind)
            .expect("child open without sharing");
        let ergebnis = eine_freigabe(&g, &sid, freigabe::ARBEIT, true);
        drop(gesperrt);
        assert_eq!(ergebnis, Ok(()), "the call itself");
        assert!(freigabe::hat(&liste_von(&o), &sid, freigabe::ARBEIT));
        let geerbt = erbt(&kind);
        eine_freigabe(&g, &sid, freigabe::ARBEIT, false).expect("remove");
        assert!(
            geerbt,
            "H2 measured: SetSecurityInfo reported success, but the child that was open without sharing did not take the entry"
        );
        drop(g);
        let _ = std::fs::remove_dir_all(&o);
    }

    /// The grants of a project: either every folder takes them (and they go again exactly), or a folder that the person may not
    /// change stops the call before any change. Counter probes: `ALL APPLICATION PACKAGES`, a junction as program folder, the
    /// work folder as program folder.
    ///
    /// The plan of the grants always begins at the drive root, so an account without `WRITE_DAC` on `C:\` (a standard user)
    /// gets `Os(5)` there before any program folder is opened. The test measures that right first and expects `Os(5)` and no
    /// change without it; the junction gives `Umgelenkt` only where `C:\` may be changed.
    #[test]
    fn freigaben_des_projekts_mit_gegenproben() {
        let wurzel_aenderbar =
            match kanonisch_oeffnen(Path::new(r"C:\"), Art::Ordner, READ_CONTROL | WRITE_DAC) {
                Ok(_) => true,
                Err(Fehler::Os(5)) => false,
                Err(e) => panic!("C:\\ with WRITE_DAC: {e:?}"),
            };
        let o = ordner();
        let arbeit = o.join("projekt");
        let programm = o.join("programme");
        drop(eigen_anlegen(&arbeit, Art::Ordner).expect("folder"));
        drop(eigen_anlegen(&programm, Art::Ordner).expect("folder"));
        let sid = Sid::aus_text("S-1-15-2-11-22-33-44-55-66-78").expect("form");
        let vorher = liste_von(&arbeit);
        let ergebnis = crate::freigaben_setzen(&sid, &arbeit, &[&programm]);
        if !wurzel_aenderbar {
            assert_eq!(ergebnis, Err(Fehler::Os(5)), "C:\\ stops the call");
        }
        match ergebnis {
            Ok(()) => {
                assert!(freigabe::hat(&liste_von(&arbeit), &sid, freigabe::ARBEIT));
                assert!(freigabe::hat(
                    &liste_von(&programm),
                    &sid,
                    freigabe::PROGRAMM
                ));
                assert!(freigabe::hat(&liste_von(&o), &sid, freigabe::ELTERN));
                assert!(freigabe::hat(
                    &liste_von(Path::new(r"C:\")),
                    &sid,
                    freigabe::ELTERN
                ));
                assert_eq!(
                    crate::freigaben_setzen(&sid, &arbeit, &[&programm]),
                    Ok(()),
                    "idempotent"
                );
                assert_eq!(
                    crate::freigaben_entfernen(&sid, &arbeit, &[&programm]),
                    Ok(())
                );
                assert_eq!(liste_von(&arbeit), vorher);
                assert!(!freigabe::hat(&liste_von(&o), &sid, freigabe::ELTERN));
                assert!(!freigabe::hat(
                    &liste_von(Path::new(r"C:\")),
                    &sid,
                    freigabe::ELTERN
                ));
                assert_eq!(
                    crate::freigaben_entfernen(&sid, &arbeit, &[&programm]),
                    Ok(()),
                    "repeatable"
                );
            }
            Err(e) => {
                // OPEN of the result: a parent such as `C:\` that the person may not change; nothing changed
                assert_eq!(e, Fehler::Os(5));
                assert_eq!(liste_von(&arbeit), vorher);
                assert!(!freigabe::hat(&liste_von(&o), &sid, freigabe::ELTERN));
            }
        }
        let alle = Sid::aus_text("S-1-15-2-1").expect("form");
        assert_eq!(
            crate::freigaben_setzen(&alle, &arbeit, &[]),
            Err(Fehler::Form)
        );
        assert_eq!(
            crate::freigaben_setzen(&Sid::system(), &arbeit, &[]),
            Err(Fehler::Form)
        );
        let link = o.join("link");
        junction(&link, &programm);
        assert_eq!(
            crate::freigaben_setzen(&sid, &arbeit, &[&link]),
            Err(if wurzel_aenderbar {
                Fehler::Umgelenkt
            } else {
                Fehler::Os(5)
            })
        );
        assert_eq!(
            liste_von(&arbeit),
            vorher,
            "nothing changed before the redirection was found"
        );
        assert_eq!(
            crate::freigaben_setzen(&sid, &arbeit, &[&arbeit]),
            Err(Fehler::Form)
        );
        let _ = std::fs::remove_dir(&link);
        let _ = std::fs::remove_dir_all(&o);
    }

    /// The children of process `pid` in a snapshot.
    fn kinder_von(pid: u32) -> Vec<u32> {
        // SAFETY: plain values; the handle goes into an OwnedHandle.
        let bild =
            besitzen(unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }).expect("snapshot");
        let b: HANDLE = bild.as_raw_handle().cast();
        // SAFETY: plain data with its size.
        let mut e: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
        e.dwSize = u32::try_from(size_of::<PROCESSENTRY32W>()).expect("size");
        let mut aus = Vec::new();
        // SAFETY: valid snapshot; `e` carries its size.
        let mut weiter = unsafe { Process32FirstW(b, &raw mut e) } != 0;
        while weiter {
            if e.th32ParentProcessID == pid {
                aus.push(e.th32ProcessID);
            }
            // SAFETY: as above.
            weiter = unsafe { Process32NextW(b, &raw mut e) } != 0;
        }
        aus
    }

    /// Whether process `pid` ends within `ms` milliseconds (`None`: it cannot be opened, so it has ended already).
    fn endet(pid: u32, ms: u32) -> bool {
        // SAFETY: plain values.
        let h = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
        if h.is_null() {
            return true;
        }
        // SAFETY: valid handle with SYNCHRONIZE, closed once below.
        let w = unsafe { WaitForSingleObject(h, ms) };
        // SAFETY: the handle came from OpenProcess.
        unsafe { CloseHandle(h) };
        assert_ne!(w, WAIT_FAILED);
        w == WAIT_OBJECT_0
    }

    /// A helper process runs in its job and ends with the job, together with its child; the counter probe: the same program
    /// without the job outlives the drop of its `Child`. A missing program is refused.
    #[test]
    fn hilfsjob_mit_gegenprobe() {
        let mut befehl = Command::new("cmd");
        befehl.args(["/c", "ping -n 30 127.0.0.1 > nul"]);
        let mut job = im_job_starten(&mut befehl).expect("in a job");
        let pid = job.kind().id();
        let mut enkel = Vec::new();
        for _ in 0..50 {
            enkel = kinder_von(pid);
            if !enkel.is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        assert!(!enkel.is_empty(), "cmd started its child");
        assert!(job.kind().try_wait().expect("state").is_none(), "runs");
        let mut drin = 0;
        // SAFETY: the process handle of the child; `drin` lives for the call; a null job asks for any job.
        assert_ne!(
            unsafe {
                IsProcessInJob(
                    job.kind().as_raw_handle().cast(),
                    ptr::null_mut(),
                    &raw mut drin,
                )
            },
            0
        );
        assert_ne!(drin, 0);
        drop(job);
        assert!(endet(pid, 5000), "the helper ends with the job");
        for e in enkel {
            assert!(endet(e, 5000), "its child ends with the job");
        }
        // counter probe: without the job the process outlives its Child
        let mut ohne = Command::new("cmd")
            .args(["/c", "ping -n 30 127.0.0.1 > nul"])
            .spawn()
            .expect("spawn");
        let pid = ohne.id();
        assert!(!endet(pid, 1000), "without the job it runs on");
        let _ = ohne.kill();
        let _ = ohne.wait();
        let mut fehlt = Command::new(r"C:\winsys-gibt-es-nicht\x.exe");
        assert_eq!(im_job_starten(&mut fehlt).err(), Some(Fehler::Fehlt));
    }
}
