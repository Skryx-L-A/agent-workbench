//! Win32 over `windows-sys` 0.61.2. Every `unsafe` block of the crate stands here, each with a `SAFETY` comment.
//!
//! Rules of the module: every handle the system returns goes into an [`OwnedHandle`] (or a [`File`], an [`OwnedSocket`]) at
//! once; every memory the system allocates is freed in the same function; a pointer into memory of the system is never kept
//! past that function: its bytes are copied, and the pure functions of `liste`, `pfad` and `sid` read the copy. Every
//! decision falls in those pure functions; this module only calls the system and copies.

use std::fs::{File, OpenOptions};
use std::net::{SocketAddr, TcpListener};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{
    AsHandle, AsRawHandle, AsRawSocket, BorrowedHandle, FromRawHandle, FromRawSocket, OwnedHandle,
    OwnedSocket, RawHandle,
};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::ptr;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::LUID;
use windows_sys::Win32::Foundation::{
    CompareObjectHandles, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, ERROR_BROKEN_PIPE,
    ERROR_FILE_EXISTS, ERROR_FILE_NOT_FOUND, ERROR_INSUFFICIENT_BUFFER, ERROR_INVALID_HANDLE,
    ERROR_IO_PENDING, ERROR_MORE_DATA, ERROR_NO_DATA, ERROR_NO_MORE_ITEMS, ERROR_NOT_FOUND,
    ERROR_PATH_NOT_FOUND, ERROR_PIPE_BUSY, ERROR_PIPE_NOT_CONNECTED, ERROR_UNTRUSTED_MOUNT_POINT,
    FreeLibrary, GENERIC_READ, GENERIC_WRITE, GetLastError, HANDLE, INVALID_HANDLE_VALUE,
    LocalFree, WAIT_ABANDONED, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::Globalization::{CSTR_EQUAL, CompareStringOrdinal};
use windows_sys::Win32::Networking::WinSock::{
    AF_INET, AF_INET6, AF_UNIX, IN_ADDR, IN_ADDR_0, IN6_ADDR, IN6_ADDR_0, INVALID_SOCKET,
    IPPROTO_IPV6, IPPROTO_TCP, IPV6_V6ONLY, SD_BOTH, SO_EXCLUSIVEADDRUSE, SO_RCVTIMEO, SO_SNDTIMEO,
    SOCK_STREAM, SOCKADDR, SOCKADDR_IN, SOCKADDR_IN6, SOCKADDR_IN6_0, SOCKADDR_UN, SOL_SOCKET,
    WSA_FLAG_NO_HANDLE_INHERIT, WSA_FLAG_OVERLAPPED, WSADATA, WSAETIMEDOUT, WSAGetLastError,
    WSASocketW, WSAStartup, bind, connect, getsockopt, listen, recv, send, setsockopt, shutdown,
};
use windows_sys::Win32::Security::Authorization::{
    AUTHZ_ACCESS_REPLY, AUTHZ_ACCESS_REQUEST, AUTHZ_CLIENT_CONTEXT_HANDLE,
    AUTHZ_RESOURCE_MANAGER_HANDLE, AUTHZ_RM_FLAG_NO_AUDIT, AuthzAccessCheck, AuthzFreeContext,
    AuthzFreeResourceManager, AuthzInitializeContextFromToken, AuthzInitializeResourceManager,
    AuthzSetAppContainerInformation, GetSecurityInfo, SE_FILE_OBJECT, SE_KERNEL_OBJECT,
    SE_REGISTRY_KEY, SE_WINDOW_OBJECT, SetSecurityInfo,
};
use windows_sys::Win32::Security::Isolation::{
    CreateAppContainerProfile, DeleteAppContainerProfile,
    DeriveAppContainerSidFromAppContainerName, GetAppContainerFolderPath,
};
use windows_sys::Win32::Security::{
    CreatePrivateObjectSecurityEx, DestroyPrivateObjectSecurity, GENERIC_MAPPING,
    GROUP_SECURITY_INFORMATION, SEF_AVOID_OWNER_CHECK, SEF_AVOID_PRIVILEGE_CHECK,
    SEF_DACL_AUTO_INHERIT, SID_AND_ATTRIBUTES,
};
use windows_sys::Win32::Security::{
    DACL_SECURITY_INFORMATION, DeriveCapabilitySidsFromName, FreeSid, GetLengthSid,
    GetSecurityDescriptorLength, GetTokenInformation, IsValidSid, LookupAccountNameW,
    LookupAccountSidW, OWNER_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION,
    PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES, SID_NAME_USE, SetKernelObjectSecurity,
    SetUserObjectSecurity, SidTypeUser, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
    TokenIsAppContainer, TokenUser, UNPROTECTED_DACL_SECURITY_INFORMATION,
};
use windows_sys::Win32::Storage::FileSystem::{
    CREATE_NEW, CreateDirectoryW, CreateFileW, DELETE, FILE_ATTRIBUTE_NORMAL,
    FILE_ATTRIBUTE_TAG_INFO, FILE_DISPOSITION_INFO, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_FLAG_OPEN_REPARSE_POINT, FILE_FLAG_OVERLAPPED, FILE_GENERIC_READ, FILE_LIST_DIRECTORY,
    FILE_NAME_NORMALIZED, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ,
    FILE_SHARE_WRITE, FILE_TRAVERSE, FILE_TYPE_DISK, FileAttributeTagInfo, FileDispositionInfo,
    GetFileInformationByHandleEx, GetFileType, GetFinalPathNameByHandleW, OPEN_EXISTING,
    READ_CONTROL, ReadFile, SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT, SYNCHRONIZE,
    SetFileInformationByHandle, VOLUME_NAME_DOS, WRITE_DAC, WriteFile,
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ALL_ACCESS, FILE_GENERIC_EXECUTE, FILE_GENERIC_WRITE,
};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, IsProcessInJob,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    QueryInformationJobObject, SetInformationJobObject,
};
use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows_sys::Win32::System::Pipes::WaitNamedPipeW;
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_DWORD, RRF_RT_ANY, RRF_RT_REG_DWORD,
    RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW,
};
use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows_sys::Win32::System::StationsAndDesktops::{
    CloseDesktop, CloseWindowStation, DESKTOP_READOBJECTS, DESKTOP_WRITEOBJECTS,
    GetProcessWindowStation, GetThreadDesktop, GetUserObjectInformationW, OpenDesktopW,
    OpenWindowStationW, UOI_NAME,
};
use windows_sys::Win32::System::Threading::{
    CREATE_SUSPENDED, CreateEventW, CreateMutexW, GetCurrentProcess, GetCurrentProcessId,
    GetCurrentThreadId, OpenProcessToken, OpenThread, ReleaseMutex, ResumeThread,
    THREAD_SUSPEND_RESUME, WaitForSingleObject,
};

use windows_sys::Wdk::Foundation::OBJECT_ATTRIBUTES;
use windows_sys::Wdk::Storage::FileSystem::{
    FILE_DIRECTORY_FILE, FILE_SYNCHRONOUS_IO_NONALERT, NtOpenFile, NtOpenSymbolicLinkObject,
    NtQuerySymbolicLinkObject,
};
use windows_sys::Win32::Foundation::{
    DUPLICATE_SAME_ACCESS, DuplicateHandle, HANDLE_FLAG_INHERIT, SetHandleInformation,
};
use windows_sys::Win32::Foundation::{OBJ_CASE_INSENSITIVE, UNICODE_STRING};
use windows_sys::Win32::Security::TOKEN_IMPERSONATE;
use windows_sys::Win32::Storage::FileSystem::QueryDosDeviceW;
use windows_sys::Win32::Storage::FileSystem::VOLUME_NAME_GUID;
use windows_sys::Win32::System::Console::{
    GetStdHandle, STD_ERROR_HANDLE, STD_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
};
use windows_sys::Win32::System::IO::IO_STATUS_BLOCK;
use windows_sys::Win32::System::Registry::{
    REG_EXPAND_SZ, REG_SZ, RRF_NOEXPAND, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ,
};
use windows_sys::Win32::System::SystemInformation::GetSystemWindowsDirectoryW;
use windows_sys::Win32::System::Threading::{
    CREATE_UNICODE_ENVIRONMENT, CreateProcessW, DeleteProcThreadAttributeList,
    EXTENDED_STARTUPINFO_PRESENT, GetExitCodeProcess, INFINITE, InitializeProcThreadAttributeList,
    PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROCESS_INFORMATION, STARTF_USESTDHANDLES, STARTUPINFOEXW,
    STARTUPINFOW, TerminateProcess, UpdateProcThreadAttribute,
};
use windows_sys::Win32::UI::Shell::{
    FOLDERID_Profile, FOLDERID_ProgramData, FOLDERID_ProgramFiles, KF_FLAG_DEFAULT,
    KF_FLAG_DONT_UNEXPAND, SHGetKnownFolderPath,
};
use windows_sys::core::{GUID, PWSTR};

use crate::befehl;
use crate::freigabe::{self, Freigabe};
use crate::kernabbild::{self, Kernabbildfehler};
use crate::liste::{self, Art, Sicherheit};
use crate::{Fehler, Sid};
use crate::{
    fremd, job, leser, name, pfad, schreibrecht, sperre, verwaltet, zeile, zeit, zertspeicher,
};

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
    assert!(win32::ERROR_ACCESS_DENIED == ERROR_ACCESS_DENIED);
    assert!(win32::ERROR_INVALID_HANDLE == ERROR_INVALID_HANDLE);
    assert!(win32::ERROR_INSUFFICIENT_BUFFER == ERROR_INSUFFICIENT_BUFFER);
    assert!(win32::ERROR_FILE_NOT_FOUND == ERROR_FILE_NOT_FOUND);
    assert!(win32::ERROR_PATH_NOT_FOUND == ERROR_PATH_NOT_FOUND);
    assert!(win32::ERROR_FILE_EXISTS == ERROR_FILE_EXISTS);
    assert!(win32::ERROR_ALREADY_EXISTS == ERROR_ALREADY_EXISTS);
    assert!(win32::ERROR_UNTRUSTED_MOUNT_POINT == ERROR_UNTRUSTED_MOUNT_POINT);
};

// The two states of a service that `crate::dienste` names are those of the system.
const _: () = {
    use crate::dienste;
    use windows_sys::Win32::System::Services::{SERVICE_RUNNING, SERVICE_STOPPED};
    assert!(dienste::SERVICE_STOPPED == SERVICE_STOPPED);
    assert!(dienste::SERVICE_RUNNING == SERVICE_RUNNING);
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

/// The token of this process, opened to query it.
fn eigenes_token() -> Result<OwnedHandle, Fehler> {
    token_mit(TOKEN_QUERY)
}

/// The token of this process, opened with the rights `zugriff`.
fn token_mit(zugriff: u32) -> Result<OwnedHandle, Fehler> {
    let mut token: HANDLE = ptr::null_mut();
    // SAFETY: the pseudo handle of this process; `token` receives a new handle that goes into an OwnedHandle at once.
    let ok = unsafe { OpenProcessToken(GetCurrentProcess(), zugriff, &raw mut token) } != 0;
    let token = if ok { besitzen(token) } else { None };
    token.ok_or_else(letzter)
}

pub(crate) fn erhoeht() -> Result<bool, Fehler> {
    let token = eigenes_token()?;
    let mut info = TOKEN_ELEVATION { TokenIsElevated: 0 };
    let mut laenge = 0_u32;
    // SAFETY: valid token with TOKEN_QUERY; `info` has the layout of TOKEN_ELEVATION, its size is passed, and it lives for the
    // call, as does `laenge`.
    let ok = unsafe {
        GetTokenInformation(
            token.as_raw_handle().cast(),
            TokenElevation,
            (&raw mut info).cast(),
            u32::try_from(size_of::<TOKEN_ELEVATION>()).unwrap_or(0),
            &raw mut laenge,
        )
    } != 0;
    if !ok {
        return Err(letzter());
    }
    Ok(info.TokenIsElevated != 0)
}

/// Whether the token of this process is the token of an app container (`TokenIsAppContainer`, a lowbox token).
fn im_container() -> Result<bool, Fehler> {
    let token = eigenes_token()?;
    let mut info = 0_u32;
    let mut laenge = 0_u32;
    // SAFETY: valid token with TOKEN_QUERY; `TokenIsAppContainer` fills one DWORD ("a DWORD value that is nonzero if the token
    // is an app container token"), `info` is that DWORD, its size is passed, and it lives for the call, as does `laenge`. The
    // result is checked before `info` is read.
    let ok = unsafe {
        GetTokenInformation(
            token.as_raw_handle().cast(),
            TokenIsAppContainer,
            (&raw mut info).cast(),
            u32::try_from(size_of::<u32>()).unwrap_or(0),
            &raw mut laenge,
        )
    } != 0;
    if !ok {
        return Err(letzter());
    }
    Ok(info != 0)
}

fn sid_lesen() -> Result<Sid, Fehler> {
    let token = eigenes_token()?;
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

/// Owner and access list of the open handle `datei`, read as a copy of its self-relative descriptor. Another writer can make the
/// descriptor larger while the system reads it (`ERROR_INSUFFICIENT_BUFFER`, measured on the list of a window station); the
/// read then runs anew, which takes the size anew, at most [`sperre::PUFFER_VERSUCHE`] times in all, and after that the error
/// stays.
pub(crate) fn sicherheit(griff: HANDLE, art: i32) -> Result<Sicherheit, Fehler> {
    sperre::knapp_wiederholt(sperre::PUFFER_VERSUCHE, || sicherheit_einmal(griff, art))
}

/// One read of [`sicherheit`].
fn sicherheit_einmal(griff: HANDLE, art: i32) -> Result<Sicherheit, Fehler> {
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

/// The data right a handle of the art `art` asks for so that its sharing mode counts. The system checks the sharing of an open
/// only when the open asks for a data right (`FILE_READ_DATA`, `FILE_WRITE_DATA`, `FILE_APPEND_DATA`, `FILE_EXECUTE` or `DELETE`);
/// a folder held with attributes and the security descriptor alone can be renamed and deleted by another open although the
/// handle does not share deletion (measured under Windows 11 as a standard account: `rename` and `remove_dir` `Ok`). For a folder
/// it is `FILE_TRAVERSE` (the bit of `FILE_EXECUTE`), the smallest right an account needs to reach anything inside it, so it
/// also holds a folder where the account may only traverse (such as `0x100020`). A file gets nothing here: its ways ask for
/// reading where they hold it.
fn haltend(art: Art) -> u32 {
    match art {
        Art::Ordner => FILE_TRAVERSE,
        Art::Datei => 0,
    }
}

pub(crate) fn eigen_oeffnen(pfad: &Path, art: Art, lesen: bool) -> Result<File, Fehler> {
    // no alternate data stream, no UNC share, no device path: the form before the first system call
    pfad::form(pfad)?;
    let zugriff = READ_CONTROL
        | FILE_READ_ATTRIBUTES
        | SYNCHRONIZE
        | haltend(art)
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

// ---- Entries kept by the administrators (holder contract, section 2.2a) ------------------------------------------------------

/// Opens `pfad` without following a reparse point, checks its art, that it lies on the volume of the folder of Windows
/// ([`auf_windows_volume`]) and that it is not redirected, and judges its owner and list with `urteil`. A file is opened to read
/// its data, a folder with `FILE_TRAVERSE` ([`haltend`]); so the sharing counts for both. The volume comes before "not
/// redirected": a drive letter that the logon session moved to another volume makes every path redirected, and only
/// [`Fehler::Volume`] names that case (decision of the orchestrator, 02.12.2026, condition 2). alt: "not redirected" first. Both
/// refusals come before any byte is read. A holder that writes without sharing keeps the open out for every token; a holder that
/// only reads without sharing does not keep out a token with the backup right enabled, which opens with backup semantics
/// (measured in the VM on 13.12.2026; such a token reads every file anyway, decision of the orchestrator, 13.12.2026).
fn verwaltet_mit(
    pfad: &Path,
    art: Art,
    urteil: impl FnOnce(&Sicherheit) -> Result<(), Fehler>,
) -> Result<File, Fehler> {
    let datei = ungefolgt_oeffnen(pfad, art)?;
    urteil(&sicherheit(roh(&datei), SE_FILE_OBJECT)?)?;
    Ok(datei)
}

/// The way of [`verwaltet_mit`] without its judgement of owner and list: form, no reparse point followed and the entry none,
/// art, volume of the folder of Windows, not redirected. The handle shares reading only; the sharing of a holder counts as in
/// [`verwaltet_mit`] (a reading holder does not keep out a token with the backup right enabled).
pub(crate) fn ungefolgt_oeffnen(pfad: &Path, art: Art) -> Result<File, Fehler> {
    pfad::form(pfad)?;
    let lesen = if art == Art::Datei {
        FILE_GENERIC_READ
    } else {
        0
    };
    let datei = OpenOptions::new()
        .access_mode(READ_CONTROL | FILE_READ_ATTRIBUTES | SYNCHRONIZE | haltend(art) | lesen)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .security_qos_flags(SECURITY_IDENTIFICATION)
        .open(pfad)
        .map_err(|e| io(&e))?;
    let (attribute, platte) = art_lesen(&datei)?;
    liste::art_pruefen(attribute, platte, art)?;
    auf_windows_volume(&datei)?;
    nicht_umgelenkt(pfad, &datei)?;
    Ok(datei)
}

pub(crate) fn verwaltet_oeffnen(pfad: &Path, art: Art, leser: &Sid) -> Result<File, Fehler> {
    verwaltet_mit(pfad, art, |s| liste::verwaltet_pruefen(s, leser, art))
}

/// [`verwaltet_oeffnen`] with a list of readers ([`liste::verwaltet_pruefen_leser`]).
pub(crate) fn verwaltet_oeffnen_leser(
    pfad: &Path,
    art: Art,
    leser: &[Sid],
) -> Result<File, Fehler> {
    verwaltet_mit(pfad, art, |s| liste::verwaltet_pruefen_leser(s, leser, art))
}

pub(crate) fn eltern_oeffnen(pfad: &Path) -> Result<File, Fehler> {
    verwaltet_mit(pfad, Art::Ordner, liste::eltern_pruefen)
}

pub(crate) fn verwaltet_anlegen_mit_leser(
    pfad: &Path,
    art: Art,
    leser: &Sid,
) -> Result<File, Fehler> {
    pfad::form(pfad)?;
    verwaltet::leser_pruefen(leser)?;
    let oben = pfad.parent().ok_or(Fehler::Form)?;
    // held until the return: the checked parent cannot be renamed or deleted while the entry is made and checked
    let _eltern = eltern_oeffnen(oben)?;
    let datei = neu_mit_beschreibung(pfad, art, &verwaltet::beschreibung(leser, art))?;
    let geprueft = art_lesen(&datei)
        .and_then(|(attribute, platte)| liste::art_pruefen(attribute, platte, art))
        .and_then(|()| auf_windows_volume(&datei))
        .and_then(|()| nicht_umgelenkt(pfad, &datei))
        .and_then(|()| sicherheit(roh(&datei), SE_FILE_OBJECT))
        .and_then(|s| verwaltet::genau(&s, leser, art));
    if let Err(e) = geprueft {
        loeschen(&datei);
        return Err(e);
    }
    Ok(datei)
}

/// The level above the folder of `pfad` and the folder itself, checked and held: the level with [`eltern_oeffnen`], the folder with
/// the judgement of [`liste::verwaltet_pruefen_leser`]. The handle of the folder shares reading and writing, never deletion: the
/// rename inside it opens the folder to add a name, which a handle that shares only reading would refuse.
fn halter_ordner(pfad: &Path, leser: &[Sid]) -> Result<(File, File), Fehler> {
    pfad::form(pfad)?;
    let oben = pfad.parent().ok_or(Fehler::Form)?;
    let ebene = eltern_oeffnen(oben.parent().ok_or(Fehler::Form)?)?;
    let ordner = OpenOptions::new()
        .access_mode(READ_CONTROL | FILE_READ_ATTRIBUTES | SYNCHRONIZE | haltend(Art::Ordner))
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .security_qos_flags(SECURITY_IDENTIFICATION)
        .open(oben)
        .map_err(|e| io(&e))?;
    let (attribute, platte) = art_lesen(&ordner)?;
    liste::art_pruefen(attribute, platte, Art::Ordner)?;
    auf_windows_volume(&ordner)?;
    nicht_umgelenkt(oben, &ordner)?;
    liste::verwaltet_pruefen_leser(
        &sicherheit(roh(&ordner), SE_FILE_OBJECT)?,
        leser,
        Art::Ordner,
    )?;
    Ok((ebene, ordner))
}

/// The bytes of the file `pfad` with exactly the list of [`verwaltet::datei_eintraege`], at most `hoechstens`; its handle is closed
/// at the return, so that the file can be replaced afterwards.
fn genau_lesen(pfad: &Path, leser: &[Sid], hoechstens: u64) -> Result<Vec<u8>, Fehler> {
    use std::io::Read;
    let datei = verwaltet_mit(pfad, Art::Datei, |s| verwaltet::datei_genau(s, leser))?;
    let mut bytes = Vec::new();
    datei
        .take(hoechstens.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|e| io(&e))?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > hoechstens {
        return Err(Fehler::ZuLang);
    }
    Ok(bytes)
}

pub(crate) fn verwaltet_lesen_genau(
    pfad: &Path,
    leser: &[Sid],
    hoechstens: u64,
) -> Result<Vec<u8>, Fehler> {
    let _gehalten = halter_ordner(pfad, leser)?;
    genau_lesen(pfad, leser, hoechstens)
}

pub(crate) fn verwaltet_ersetzen(
    pfad: &Path,
    leser: &[Sid],
    alt: &[u8],
    neu: &[u8],
) -> Result<bool, Fehler> {
    let (_ebene, ordner) = halter_ordner(pfad, leser)?;
    let neben = pfad.with_file_name(format!("{}.neu", dateiname(pfad)?));
    let beschreibung = verwaltet::datei_beschreibung(leser);
    let datei = match neu_mit_beschreibung(&neben, Art::Datei, &beschreibung) {
        Err(Fehler::Besteht) => {
            rest_entfernen(&neben)?;
            neu_mit_beschreibung(&neben, Art::Datei, &beschreibung)
        }
        sonst => sonst,
    }?;
    let ergebnis = ersetzen_mit(&ordner, &datei, &neben, pfad, leser, alt, neu);
    if ergebnis != Ok(true) {
        loeschen(&datei);
    }
    ergebnis
}

/// The last segment of `pfad` as text.
fn dateiname(pfad: &Path) -> Result<&str, Fehler> {
    pfad.file_name()
        .and_then(std::ffi::OsStr::to_str)
        .ok_or(Fehler::Form)
}

/// The steps of [`verwaltet_ersetzen`] after the creation of `datei` at `neben`: the list read back, the bytes written to the disk,
/// the old file compared, the rename over it at the open handle.
fn ersetzen_mit(
    ordner: &File,
    datei: &File,
    neben: &Path,
    pfad: &Path,
    leser: &[Sid],
    alt: &[u8],
    neu: &[u8],
) -> Result<bool, Fehler> {
    use std::io::Write;
    let name = dateiname(pfad)?;
    let (attribute, platte) = art_lesen(datei)?;
    liste::art_pruefen(attribute, platte, Art::Datei)?;
    auf_windows_volume(datei)?;
    nicht_umgelenkt(neben, datei)?;
    verwaltet::datei_genau(&sicherheit(roh(datei), SE_FILE_OBJECT)?, leser).map_err(
        |f| match f {
            Fehler::Offen => Fehler::Zurueckgelesen,
            f => f,
        },
    )?;
    let mut schreiber = datei;
    schreiber
        .write_all(neu)
        .and_then(|()| datei.sync_all())
        .map_err(|e| io(&e))?;
    let grenze = u64::try_from(alt.len()).unwrap_or(u64::MAX);
    match genau_lesen(pfad, leser, grenze) {
        Ok(heute) if heute == alt => {}
        Ok(_) | Err(Fehler::ZuLang) => return Ok(false),
        Err(f) => return Err(f),
    }
    umbenennen_griff(
        ordner,
        datei,
        name,
        RENAME_POSIX | windows_sys::Wdk::Storage::FileSystem::FILE_RENAME_REPLACE_IF_EXISTS,
    )?;
    Ok(true)
}

/// Removes the file that an ended call of [`verwaltet_ersetzen`] left at `pfad`. While that call still runs, its handle shares no
/// deletion, and the open ends with the sharing error of the system.
fn rest_entfernen(pfad: &Path) -> Result<(), Fehler> {
    let datei = OpenOptions::new()
        .access_mode(READ_CONTROL | FILE_READ_ATTRIBUTES | SYNCHRONIZE | DELETE)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .security_qos_flags(SECURITY_IDENTIFICATION)
        .open(pfad)
        .map_err(|e| io(&e))?;
    let (attribute, platte) = art_lesen(&datei)?;
    liste::art_pruefen(attribute, platte, Art::Datei)?;
    entfernen(&datei)
}

// ---- The services of the holder (package contract, section "Halter einrichten") ------------------------------------------------

/// A handle of the service control manager or of a service, closed with `CloseServiceHandle`.
struct Dienstgriff(windows_sys::Win32::System::Services::SC_HANDLE);

impl Drop for Dienstgriff {
    fn drop(&mut self) {
        // SAFETY: the handle came from `OpenSCManagerW` or `OpenServiceW`, is not null and is closed once, here.
        unsafe { windows_sys::Win32::System::Services::CloseServiceHandle(self.0) };
    }
}

/// The service `name` of this machine, opened with `zugriff`. The handle of the manager is closed at the return; the one of the
/// service stays valid without it.
fn dienst_oeffnen(name: &str, zugriff: u32) -> Result<Dienstgriff, Fehler> {
    use windows_sys::Win32::System::Services::{OpenSCManagerW, OpenServiceW, SC_MANAGER_CONNECT};
    let name = breit(name)?;
    // SAFETY: the local machine and its active database (two null values); the handle goes into a `Dienstgriff` at once.
    let verwaltung = unsafe { OpenSCManagerW(ptr::null(), ptr::null(), SC_MANAGER_CONNECT) };
    if verwaltung.is_null() {
        return Err(letzter());
    }
    let verwaltung = Dienstgriff(verwaltung);
    // SAFETY: an open handle of the manager; `name` ends with NUL and lives for the call; the handle goes into a `Dienstgriff`.
    let dienst = unsafe { OpenServiceW(verwaltung.0, name.as_ptr(), zugriff) };
    if dienst.is_null() {
        return Err(letzter());
    }
    Ok(Dienstgriff(dienst))
}

pub(crate) fn dienst_zustand(name: &str) -> Result<crate::Dienstzustand, Fehler> {
    use windows_sys::Win32::System::Services::{
        QueryServiceStatus, SERVICE_QUERY_STATUS, SERVICE_STATUS,
    };
    let dienst = dienst_oeffnen(name, SERVICE_QUERY_STATUS)?;
    let mut status = SERVICE_STATUS::default();
    // SAFETY: a service handle with `SERVICE_QUERY_STATUS`; `status` is a SERVICE_STATUS and lives for the call.
    if unsafe { QueryServiceStatus(dienst.0, &raw mut status) } == 0 {
        return Err(letzter());
    }
    Ok(crate::dienste::zustand(status.dwCurrentState))
}

pub(crate) fn dienst_anhalten(name: &str) -> Result<(), Fehler> {
    use windows_sys::Win32::System::Services::{
        ControlService, SERVICE_CONTROL_STOP, SERVICE_STATUS, SERVICE_STOP,
    };
    let dienst = dienst_oeffnen(name, SERVICE_STOP)?;
    let mut status = SERVICE_STATUS::default();
    // SAFETY: a service handle with `SERVICE_STOP`; `status` is a SERVICE_STATUS and lives for the call.
    if unsafe { ControlService(dienst.0, SERVICE_CONTROL_STOP, &raw mut status) } == 0 {
        return Err(letzter());
    }
    Ok(())
}

pub(crate) fn dienst_starten(name: &str) -> Result<(), Fehler> {
    use windows_sys::Win32::System::Services::{SERVICE_START, StartServiceW};
    let dienst = dienst_oeffnen(name, SERVICE_START)?;
    // SAFETY: a service handle with `SERVICE_START`; no arguments (count 0 and a null list).
    if unsafe { StartServiceW(dienst.0, 0, ptr::null()) } == 0 {
        return Err(letzter());
    }
    Ok(())
}

// ---- The log folder of a person (package contract, step 5b) -------------------------------------------------------------------

/// The way of [`verwaltet_anlegen_mit_leser`] for a folder with the list of [`verwaltet::protokoll`]: the parent held, the
/// descriptor given to the creation, the list read back at the open handle, the new folder removed again on any difference.
pub(crate) fn protokoll_anlegen(pfad: &Path, person: &Sid) -> Result<File, Fehler> {
    pfad::form(pfad)?;
    verwaltet::protokoll::person_pruefen(person)?;
    let oben = pfad.parent().ok_or(Fehler::Form)?;
    // held until the return: the checked parent cannot be renamed or deleted while the folder is made and checked
    let _eltern = eltern_oeffnen(oben)?;
    let datei = neu_mit_beschreibung(
        pfad,
        Art::Ordner,
        &verwaltet::protokoll::beschreibung(person),
    )?;
    let geprueft = art_lesen(&datei)
        .and_then(|(attribute, platte)| liste::art_pruefen(attribute, platte, Art::Ordner))
        .and_then(|()| auf_windows_volume(&datei))
        .and_then(|()| nicht_umgelenkt(pfad, &datei))
        .and_then(|()| sicherheit(roh(&datei), SE_FILE_OBJECT))
        .and_then(|s| verwaltet::protokoll::genau(&s, person));
    if let Err(e) = geprueft {
        loeschen(&datei);
        return Err(e);
    }
    Ok(datei)
}

pub(crate) fn protokoll_oeffnen(pfad: &Path, person: &Sid) -> Result<File, Fehler> {
    verwaltet::protokoll::person_pruefen(person)?;
    verwaltet_mit(pfad, Art::Ordner, |s| {
        verwaltet::protokoll::pruefen(s, person)
    })
}

/// The number of hard links of `datei`: `GetFileInformationByHandleEx` with `FileStandardInfo`, the call and form of
/// [`art_lesen`] (one family of calls, a fixed small struct, no further import of `BY_HANDLE_FILE_INFORMATION`).
pub(crate) fn link_zahl(datei: &File) -> Result<u32, Fehler> {
    use windows_sys::Win32::Storage::FileSystem::{FILE_STANDARD_INFO, FileStandardInfo};
    let mut info = FILE_STANDARD_INFO::default();
    // SAFETY: valid handle; `info` has the layout of FILE_STANDARD_INFO, its size is passed, and it lives for the call.
    let ok = unsafe {
        GetFileInformationByHandleEx(
            roh(datei),
            FileStandardInfo,
            (&raw mut info).cast(),
            u32::try_from(size_of::<FILE_STANDARD_INFO>()).unwrap_or(0),
        )
    } != 0;
    if ok {
        Ok(info.NumberOfLinks)
    } else {
        Err(letzter())
    }
}

/// The rights of a handle of a file of the chain: `FILE_GENERIC_READ` (with `READ_CONTROL`, `FILE_READ_ATTRIBUTES` and
/// `SYNCHRONIZE`, which the checks need) and, to append, `FILE_APPEND_DATA`, never `FILE_WRITE_DATA`.
fn protokoll_datei_rechte(zugriff: crate::Zugriff) -> u32 {
    use windows_sys::Win32::Storage::FileSystem::FILE_APPEND_DATA;
    match zugriff {
        crate::Zugriff::Lesen => FILE_GENERIC_READ,
        crate::Zugriff::Anhaengen | crate::Zugriff::Sperre => FILE_GENERIC_READ | FILE_APPEND_DATA,
    }
}

/// The sharing of every handle of a file of the chain: reading, writing and deletion, as `std::fs::OpenOptions` gives them; the
/// creation holds `DELETE`, so a second writer must share deletion to open the file while the first holds it.
const PROTOKOLL_DATEI_TEILEN: u32 = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;

/// The checks of a file of the chain at its open handle `datei` of the path `pfad`: a file on a disk and no reparse point, on the
/// volume of the folder of Windows, not redirected, exactly 1 link (else `Fremd`), owner and inherited list of
/// [`verwaltet::protokoll::datei_pruefen`].
fn protokoll_datei_pruefen(pfad: &Path, datei: &File, person: &Sid) -> Result<(), Fehler> {
    let (attribute, platte) = art_lesen(datei)?;
    liste::art_pruefen(attribute, platte, Art::Datei)?;
    auf_windows_volume(datei)?;
    nicht_umgelenkt(pfad, datei)?;
    if link_zahl(datei)? != 1 {
        return Err(Fehler::Fremd);
    }
    verwaltet::protokoll::datei_pruefen(&sicherheit(roh(datei), SE_FILE_OBJECT)?, person)
}

pub(crate) fn protokoll_datei_anlegen(
    ordner: &File,
    ordnerpfad: &Path,
    name: &str,
    zugriff: crate::Zugriff,
) -> Result<File, Fehler> {
    if zugriff == crate::Zugriff::Lesen {
        return Err(Fehler::Form);
    }
    let (pfad, person) = verwaltet::protokoll::datei_pfad(ordnerpfad, name)?;
    pfad::form(&pfad)?;
    // the held handle is the folder of this path: a folder, not redirected
    let (attribute, platte) = art_lesen(ordner)?;
    liste::art_pruefen(attribute, platte, Art::Ordner)?;
    nicht_umgelenkt(ordnerpfad, ordner)?;
    // `append(true)` only lets std take CREATE_NEW; the rights are those of `access_mode`
    let datei = OpenOptions::new()
        .append(true)
        .create_new(true)
        .access_mode(protokoll_datei_rechte(zugriff) | DELETE)
        .share_mode(PROTOKOLL_DATEI_TEILEN)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .security_qos_flags(SECURITY_IDENTIFICATION)
        .open(&pfad)
        .map_err(|e| besteht_einordnen(&pfad, &e))?;
    if let Err(e) = protokoll_datei_pruefen(&pfad, &datei, &person) {
        loeschen(&datei);
        return Err(e);
    }
    Ok(datei)
}

pub(crate) fn protokoll_datei_oeffnen(
    ordnerpfad: &Path,
    name: &str,
    zugriff: crate::Zugriff,
) -> Result<File, Fehler> {
    let (pfad, person) = verwaltet::protokoll::datei_pfad(ordnerpfad, name)?;
    pfad::form(&pfad)?;
    let datei = OpenOptions::new()
        .access_mode(protokoll_datei_rechte(zugriff))
        .share_mode(PROTOKOLL_DATEI_TEILEN)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .security_qos_flags(SECURITY_IDENTIFICATION)
        .open(&pfad)
        .map_err(|e| abgelehnt_einordnen(&pfad, &e))?;
    protokoll_datei_pruefen(&pfad, &datei, &person)?;
    Ok(datei)
}

/// The error of a refused open of a file of the chain. A folder or a junction at the name cannot be opened as a file without
/// `FILE_FLAG_BACKUP_SEMANTICS`, so the system answers 5 (measured in the VM, 05.12.2026, for a junction). Only for that answer
/// the entry is looked at once more without following it (`symlink_metadata`, which opens the name itself): a reparse point is
/// [`Fehler::Umgelenkt`], a folder [`Fehler::Art`]. Every other answer, and 5 for any other entry, stays as the system gave it.
/// No handle comes out of this; it only names the refusal.
fn abgelehnt_einordnen(pfad: &Path, e: &std::io::Error) -> Fehler {
    use std::os::windows::fs::MetadataExt;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT,
    };
    let fehler = io(e);
    if fehler != Fehler::Os(ERROR_ACCESS_DENIED.cast_signed()) {
        return fehler;
    }
    match std::fs::symlink_metadata(pfad).map(|m| m.file_attributes()) {
        Ok(a) if a & FILE_ATTRIBUTE_REPARSE_POINT != 0 => Fehler::Umgelenkt,
        Ok(a) if a & FILE_ATTRIBUTE_DIRECTORY != 0 => Fehler::Art,
        _ => fehler,
    }
}

/// The error of a refused `CREATE_NEW` of a file of the chain. A junction (or a folder) at the name is refused with 5, not with
/// "exists" (measured in the VM, 05.12.2026, for a junction), while the contract names [`Fehler::Besteht`] for every entry that is
/// there. Only for that answer the name is looked at once more without following it (`symlink_metadata`): if an entry is there, the
/// refusal is [`Fehler::Besteht`]. Every other answer, and 5 without an entry, stays as the system gave it. No handle comes out of
/// this.
fn besteht_einordnen(pfad: &Path, e: &std::io::Error) -> Fehler {
    let fehler = io(e);
    if fehler == Fehler::Os(ERROR_ACCESS_DENIED.cast_signed())
        && std::fs::symlink_metadata(pfad).is_ok()
    {
        return Fehler::Besteht;
    }
    fehler
}

// `KF_FLAG_DEFAULT` is the 0 of the usual call.
const _: () = assert!(KF_FLAG_DEFAULT == 0);

/// The path of the known folder `ordner` as the system names it (`SHGetKnownFolderPath` with the flags `flags`, for the user of
/// this process; with `token` that token, else none). The one place of this call and of its `CoTaskMemFree`. The path must have
/// the form of [`crate::windows_pfad`]. Measured in a VM (02.12.2026): for `FOLDERID_ProgramData` the call follows `%SystemDrive%`
/// of the process, so [`programmdaten`] does not use it.
fn bekannter_ordner(
    ordner: GUID,
    flags: i32,
    token: Option<&OwnedHandle>,
) -> Result<PathBuf, Fehler> {
    let mut text: PWSTR = ptr::null_mut();
    let token: HANDLE = token.map_or(ptr::null_mut(), |t| t.as_raw_handle().cast());
    // SAFETY: the GUID is a local copy of the constant and lives for the call; the token is null or a valid handle held by the
    // caller for the call; `text` receives a buffer of the system that is freed below exactly once with CoTaskMemFree, also on
    // failure. Microsoft (SHGetKnownFolderPath, ppszPath): "The calling process is responsible for freeing this resource once it
    // is no longer needed by calling CoTaskMemFree, whether SHGetKnownFolderPath succeeds or not."
    let hr = unsafe {
        SHGetKnownFolderPath(
            &raw const ordner,
            flags.cast_unsigned(),
            token,
            &raw mut text,
        )
    };
    if text.is_null() {
        return Err(if hr < 0 { Fehler::Os(hr) } else { Fehler::Form });
    }
    // SAFETY: on success `text` is a text of the system that ends with NUL; it is read up to the NUL, copied and freed once. On
    // failure only the free runs.
    let gelesen = unsafe {
        let gelesen = if hr < 0 {
            None
        } else {
            let mut n = 0_usize;
            while *text.add(n) != 0 {
                n += 1;
            }
            Some(String::from_utf16(std::slice::from_raw_parts(text, n)))
        };
        CoTaskMemFree(text.cast_const().cast());
        gelesen
    };
    let pfad = match gelesen {
        None => return Err(Fehler::Os(hr)),
        Some(t) => PathBuf::from(t.map_err(|_| Fehler::Form)?),
    };
    pfad::form(&pfad)?;
    Ok(pfad)
}

/// The raw value `ProgramData` of [`crate::ort::PROFILLISTE`] ([`profilliste_roh`]).
fn programmdaten_roh() -> Result<String, Fehler> {
    profilliste_roh(crate::ort::PROGRAMMDATEN_WERT)
}

/// The raw value `name` of [`crate::ort::PROFILLISTE`], read without expansion (`RRF_NOEXPAND`), of the type `REG_EXPAND_SZ` or
/// `REG_SZ`. At most 1024 UTF-16 units; a longer value is the error of the system (`ERROR_MORE_DATA`).
fn profilliste_roh(name: &str) -> Result<String, Fehler> {
    let schluessel = breit(crate::ort::PROFILLISTE)?;
    let wert = breit(name)?;
    let mut typ: u32 = 0;
    let mut daten = vec![0_u16; 1024];
    let mut laenge = u32::try_from(daten.len() * 2).unwrap_or(0);
    // SAFETY: the predefined key `HKEY_LOCAL_MACHINE`; both names end with NUL and live for the call; `daten` holds `laenge` bytes
    // and the out values live for the call. `RRF_NOEXPAND` keeps the text as written; the system writes at most `laenge` bytes.
    let rc = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            schluessel.as_ptr(),
            wert.as_ptr(),
            RRF_RT_REG_EXPAND_SZ | RRF_RT_REG_SZ | RRF_NOEXPAND,
            &raw mut typ,
            daten.as_mut_ptr().cast(),
            &raw mut laenge,
        )
    };
    if rc != 0 {
        return Err(os(rc));
    }
    if typ != REG_EXPAND_SZ && typ != REG_SZ {
        return Err(Fehler::Form);
    }
    // the length counts bytes with the closing NUL; the text ends at the first NUL
    let n = (usize::try_from(laenge).unwrap_or(0) / 2).min(daten.len());
    let text = &daten[..n];
    let ende = text.iter().position(|&z| z == 0).unwrap_or(text.len());
    String::from_utf16(&text[..ende]).map_err(|_| Fehler::Form)
}

pub(crate) fn programmdaten() -> Result<PathBuf, Fehler> {
    let windows = windows_ordner()?;
    let laufwerk = crate::ort::laufwerk(windows.to_str().ok_or(Fehler::Form)?)?;
    let pfad = PathBuf::from(crate::ort::programmdaten_aus(
        &programmdaten_roh()?,
        &laufwerk,
    )?);
    pfad::form(&pfad)?;
    Ok(pfad)
}

pub(crate) fn programmdaten_shell(weg: crate::ShellWeg) -> Result<PathBuf, Fehler> {
    match weg {
        crate::ShellWeg::Standard => bekannter_ordner(FOLDERID_ProgramData, KF_FLAG_DEFAULT, None),
        crate::ShellWeg::OhneAufloesen => {
            bekannter_ordner(FOLDERID_ProgramData, KF_FLAG_DONT_UNEXPAND, None)
        }
        crate::ShellWeg::MitToken => {
            // Microsoft (SHGetKnownFolderPath, hToken): the token needs TOKEN_QUERY and TOKEN_IMPERSONATE
            let token = token_mit(TOKEN_QUERY | TOKEN_IMPERSONATE)?;
            bekannter_ordner(FOLDERID_ProgramData, KF_FLAG_DEFAULT, Some(&token))
        }
    }
}

/// The folder of the profiles of this machine (`C:\Users`) from the raw value `ProfilesDirectory` of the registry, with the
/// rules of [`programmdaten`]: only `%SystemDrive%` is replaced, by the drive of the folder of Windows; never from the
/// environment and never from the profile of this process (under `SYSTEM` that lies below the folder of Windows).
pub(crate) fn profile_wurzel() -> Result<PathBuf, Fehler> {
    let windows = windows_ordner()?;
    let laufwerk = crate::ort::laufwerk(windows.to_str().ok_or(Fehler::Form)?)?;
    let pfad = PathBuf::from(crate::ort::programmdaten_aus(
        &profilliste_roh(crate::ort::PROFILE_WERT)?,
        &laufwerk,
    )?);
    pfad::form(&pfad)?;
    Ok(pfad)
}

pub(crate) fn profilordner() -> Result<PathBuf, Fehler> {
    bekannter_ordner(FOLDERID_Profile, KF_FLAG_DEFAULT, None)
}

// The one type of `ProfileImagePath` is the one of the system.
const _: () = assert!(crate::profil::REG_EXPAND_SZ == REG_EXPAND_SZ);

/// The longest value [`registry_roh`] reads, in bytes: a path of the system has at most 32767 UTF-16 units and the NUL.
const REGISTRY_MAX: u32 = 32_768 * 2;

/// The raw value `name` of the key `schluessel` below `HKEY_LOCAL_MACHINE`, of any type, without expansion (`RRF_NOEXPAND`): its
/// type and its text up to the first NUL. `RegGetValueW` runs twice, first without a buffer for the length in bytes, then with a
/// buffer of that length. `Ok(None)` when the key or the value is missing (`ERROR_FILE_NOT_FOUND`, `ERROR_PATH_NOT_FOUND`).
///
/// # Errors
/// [`Fehler::Form`] for a value longer than [`REGISTRY_MAX`] or a text that is no UTF-16; [`Fehler::Os`] for every other failure,
/// also `ERROR_MORE_DATA` when the value grew between both calls.
pub(crate) fn registry_roh(schluessel: &str, name: &str) -> Result<Option<(u32, String)>, Fehler> {
    let schluessel = breit(schluessel)?;
    let name = breit(name)?;
    let mut typ: u32 = 0;
    let mut laenge: u32 = 0;
    // SAFETY: the predefined key `HKEY_LOCAL_MACHINE`; both names end with NUL and live for the call; no buffer is passed (null),
    // so the system writes nothing but the type and the length in bytes into the two out values, which live for the call. The
    // return value is checked below before `laenge` is used.
    let rc = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            schluessel.as_ptr(),
            name.as_ptr(),
            RRF_RT_ANY | RRF_NOEXPAND,
            &raw mut typ,
            ptr::null_mut(),
            &raw mut laenge,
        )
    };
    if rc == ERROR_FILE_NOT_FOUND || rc == ERROR_PATH_NOT_FOUND {
        return Ok(None);
    }
    if rc != 0 {
        return Err(os(rc));
    }
    if laenge > REGISTRY_MAX {
        return Err(Fehler::Form);
    }
    // whole UTF-16 units for the length in bytes, one more for a closing NUL the value may lack
    let mut daten = vec![
        0_u16;
        usize::try_from(laenge)
            .map_err(|_| Fehler::Form)?
            .div_ceil(2)
            + 1
    ];
    let mut laenge = u32::try_from(daten.len() * 2).map_err(|_| Fehler::Form)?;
    // SAFETY: as above; `daten` holds `laenge` bytes and lives for the call, and the system writes at most `laenge` bytes into it
    // and the count it wrote into `laenge`. The return value is checked before `daten` is read; the read stays inside `daten`.
    let rc = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            schluessel.as_ptr(),
            name.as_ptr(),
            RRF_RT_ANY | RRF_NOEXPAND,
            &raw mut typ,
            daten.as_mut_ptr().cast(),
            &raw mut laenge,
        )
    };
    if rc == ERROR_FILE_NOT_FOUND || rc == ERROR_PATH_NOT_FOUND {
        return Ok(None);
    }
    if rc != 0 {
        return Err(os(rc));
    }
    let n = (usize::try_from(laenge).unwrap_or(0) / 2).min(daten.len());
    let text = &daten[..n];
    let ende = text.iter().position(|&z| z == 0).unwrap_or(text.len());
    let text = String::from_utf16(&text[..ende]).map_err(|_| Fehler::Form)?;
    Ok(Some((typ, text)))
}

/// Owner and access list of the key `schluessel` below `HKEY_LOCAL_MACHINE`, as values for a caller that judges them itself. The key
/// is opened with `KEY_READ`, which holds `READ_CONTROL`, and never made; the descriptor is read as for a folder
/// ([`sicherheit`], `SE_REGISTRY_KEY`) and taken apart by the one reader of the crate. No `unsafe` of its own: it joins
/// [`schluessel_oeffnen`] and [`sicherheit`].
///
/// # Errors
/// [`Fehler::Fehlt`] for a missing key; [`Fehler::Os`] for another failure (also 5 without the right to read the key);
/// [`Fehler::Fremd`] for a descriptor without owner; [`Fehler::Offen`] for a missing or null list, an entry of another type than
/// allowing or denying, and every length that does not fit.
pub(crate) fn registry_deskriptor(schluessel: &str) -> Result<crate::Deskriptor, Fehler> {
    let name = breit(schluessel)?;
    let k = schluessel_oeffnen(HKEY_LOCAL_MACHINE, &name, KEY_READ)?;
    crate::deskriptor::zerlegen(&sicherheit(k.0, SE_REGISTRY_KEY)?)
}

/// The seam of [`crate::profil`] on this system.
struct Registrierung;

impl crate::profil::Naht for Registrierung {
    fn wert(&self, schluessel: &str, name: &str) -> Result<Option<(u32, String)>, Fehler> {
        registry_roh(schluessel, name)
    }

    fn laufwerk(&self) -> Result<String, Fehler> {
        crate::ort::laufwerk(windows_ordner()?.to_str().ok_or(Fehler::Form)?)
    }

    fn umgelenkt(&self, ebene: &str) -> Result<bool, Fehler> {
        use std::os::windows::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        pfad::form(Path::new(ebene))?;
        let a = std::fs::symlink_metadata(ebene)
            .map_err(|e| io(&e))?
            .file_attributes();
        Ok(a & FILE_ATTRIBUTE_REPARSE_POINT != 0)
    }

    fn kanonisch(&self, pfad: &str) -> Result<(), Fehler> {
        nicht_umgelenkt_oeffnen(Path::new(pfad), Art::Ordner).map(drop)
    }
}

pub(crate) fn profil_von(sid: &Sid) -> Result<PathBuf, Fehler> {
    crate::profil::profil_von(&Registrierung, sid)
}

/// `GetSystemWindowsDirectoryW`: the folder of Windows of the system, the same for every user, never from the environment. At most
/// 260 UTF-16 units (`MAX_PATH`, the limit Microsoft names for this folder); a longer answer is an error.
pub(crate) fn windows_ordner() -> Result<PathBuf, Fehler> {
    let mut puffer = vec![0_u16; 261];
    let laenge = u32::try_from(puffer.len()).unwrap_or(0);
    // SAFETY: `puffer` holds `laenge` UTF-16 units and lives for the call; the system writes at most that many with the NUL and
    // returns the number of units without the NUL, or the size needed (larger than `laenge`), or 0 on failure.
    let n = unsafe { GetSystemWindowsDirectoryW(puffer.as_mut_ptr(), laenge) } as usize;
    if n == 0 {
        return Err(letzter());
    }
    let text = puffer
        .get(..n)
        .filter(|_| n < puffer.len())
        .ok_or(Fehler::Form)?;
    let pfad = PathBuf::from(String::from_utf16(text).map_err(|_| Fehler::Form)?);
    pfad::form(&pfad)?;
    Ok(pfad)
}

pub(crate) fn programme_ordner() -> Result<PathBuf, Fehler> {
    bekannter_ordner(FOLDERID_ProgramFiles, KF_FLAG_DEFAULT, None)
}

// ---- The volume of the folder of Windows (decision of the orchestrator, 02.12.2026) ------------------------------------------

/// The final path of the open handle `griff` with the volume name of the mount manager (`VOLUME_NAME_GUID`, normalized):
/// `\\?\Volume{<GUID>}\…`.
fn volume_pfad(griff: &File) -> Result<String, Fehler> {
    endpfad_mit(griff, FILE_NAME_NORMALIZED | VOLUME_NAME_GUID)
}

/// The NT name of the folder of Windows of the booted system: the link `\SystemRoot` in the root of the namespace of the object
/// manager. The kernel sets it at boot; no account but the system writes into that root.
const SYSTEMROOT: &str = r"\SystemRoot";

/// Opens [`SYSTEMROOT`] by its NT name with `NtOpenFile` ([`nt_ordner_oeffnen`]). The name passes no DOS device: neither a drive
/// letter of the logon session (an own `DefineDosDevice` of the person, which reaches every process of that session) nor
/// `\??\GLOBALROOT`, which is looked up in the devices of the session before the global ones (derived, not measured; the VM test
/// `vm_umgelegtes_laufwerk` measures both). So the handle lies on the volume Windows booted from.
fn systemroot_oeffnen() -> Result<File, Fehler> {
    nt_ordner_oeffnen(SYSTEMROOT)
}

/// Gives `f` the `OBJECT_ATTRIBUTES` of the absolute NT name `name`: no root handle, `OBJ_CASE_INSENSITIVE`. The text of the name
/// lives until `f` returns. No call of the system.
///
/// # Errors
/// [`Fehler::Form`] for a name longer than a `UNICODE_STRING` holds.
fn mit_nt_namen<T>(name: &str, f: impl FnOnce(&OBJECT_ATTRIBUTES) -> T) -> Result<T, Fehler> {
    let mut einheiten: Vec<u16> = name.encode_utf16().collect();
    let laenge = u16::try_from(einheiten.len() * 2).map_err(|_| Fehler::Form)?;
    let text = UNICODE_STRING {
        Length: laenge,
        MaximumLength: laenge,
        Buffer: einheiten.as_mut_ptr(),
    };
    let attribute = OBJECT_ATTRIBUTES {
        Length: u32::try_from(size_of::<OBJECT_ATTRIBUTES>()).map_err(|_| Fehler::Form)?,
        RootDirectory: ptr::null_mut(),
        ObjectName: &raw const text,
        Attributes: OBJ_CASE_INSENSITIVE,
        SecurityDescriptor: ptr::null(),
        SecurityQualityOfService: ptr::null(),
    };
    Ok(f(&attribute))
}

/// Opens the folder with the absolute NT name `name` with `NtOpenFile`, only to read its attributes, with everything shared;
/// links on the way are followed (no `FILE_OPEN_REPARSE_POINT`), and the entry must be a folder (`FILE_DIRECTORY_FILE`).
///
/// # Errors
/// [`Fehler::Form`] for a name too long; [`Fehler::Os`] with the `NTSTATUS` of a refusal.
fn nt_ordner_oeffnen(name: &str) -> Result<File, Fehler> {
    let mut status = IO_STATUS_BLOCK::default();
    let mut griff: HANDLE = ptr::null_mut();
    let rc = mit_nt_namen(name, |attribute| {
        // SAFETY: `attribute` and the name it points to live for the call (`mit_nt_namen`), as do `griff` and `status`; the
        // absolute name needs no root handle; the system writes only the handle and the status block. On a status below 0 no
        // handle was made; on success the new handle goes into a `File` below at once.
        unsafe {
            NtOpenFile(
                &raw mut griff,
                FILE_READ_ATTRIBUTES | SYNCHRONIZE,
                attribute,
                &raw mut status,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                FILE_DIRECTORY_FILE | FILE_SYNCHRONOUS_IO_NONALERT,
            )
        }
    })?;
    if rc < 0 {
        return Err(Fehler::Os(rc));
    }
    besitzen(griff).map(File::from).ok_or(Fehler::Form)
}

/// `name` is the NT name of `crate::pfad::global_name`, checked before.
pub(crate) fn global_ordner_oeffnen(name: &str) -> Result<File, Fehler> {
    nt_ordner_oeffnen(name)
}

/// The right to read the target of a symbolic link of the object manager (`SYMBOLIC_LINK_QUERY` of `wdm.h`, 0x0001); the
/// feature of `windows-sys` that names it is not needed for anything else.
const VERWEIS_LESEN: u32 = 0x0001;

/// The target of the drive `laufwerk` (`C:`) as the logon session resolves it: the first target of `QueryDosDeviceW`
/// ([`crate::ort::erstes_ziel`]). At most 4096 UTF-16 units; a longer list is the error of the system.
fn sitzung_ziel(laufwerk: &str) -> Result<String, Fehler> {
    let name = breit(laufwerk)?;
    let mut puffer = vec![0_u16; 4096];
    let laenge = u32::try_from(puffer.len()).unwrap_or(0);
    // SAFETY: `name` ends with NUL; `puffer` holds `laenge` UTF-16 units; both live for the call. The system writes at most
    // `laenge` units and returns their number, or 0 on failure.
    let n = unsafe { QueryDosDeviceW(name.as_ptr(), puffer.as_mut_ptr(), laenge) } as usize;
    if n == 0 {
        return Err(letzter());
    }
    crate::ort::erstes_ziel(&puffer[..n.min(puffer.len())])
}

/// The target of the link `\GLOBAL??\<laufwerk>` in the global DOS devices (`NtOpenSymbolicLinkObject` with the absolute name,
/// then `NtQuerySymbolicLinkObject`); no device of the session takes part. At most 1024 UTF-16 units.
fn global_ziel(laufwerk: &str) -> Result<String, Fehler> {
    let mut griff: HANDLE = ptr::null_mut();
    let rc = mit_nt_namen(&format!("{}{laufwerk}", pfad::GLOBAL), |attribute| {
        // SAFETY: `attribute` and the name it points to live for the call (`mit_nt_namen`), as does `griff`; the system writes
        // only the handle. On a status below 0 no handle was made; on success it goes into an `OwnedHandle` below at once.
        unsafe { NtOpenSymbolicLinkObject(&raw mut griff, VERWEIS_LESEN, attribute) }
    })?;
    if rc < 0 {
        return Err(Fehler::Os(rc));
    }
    let griff = besitzen(griff).ok_or(Fehler::Form)?;
    let mut puffer = vec![0_u16; 1024];
    let groesse = u16::try_from(puffer.len() * 2).map_err(|_| Fehler::Form)?;
    let mut ziel = UNICODE_STRING {
        Length: 0,
        MaximumLength: groesse,
        Buffer: puffer.as_mut_ptr(),
    };
    // SAFETY: valid handle of a link opened with `SYMBOLIC_LINK_QUERY`, held for the call; `ziel` points to `puffer`, which holds
    // `MaximumLength` bytes and lives for the call; the system writes at most that many bytes and sets `Length`. The returned
    // length is not asked for (null).
    let rc = unsafe {
        NtQuerySymbolicLinkObject(griff.as_raw_handle().cast(), &raw mut ziel, ptr::null_mut())
    };
    if rc < 0 {
        return Err(Fehler::Os(rc));
    }
    let n = (usize::from(ziel.Length) / 2).min(puffer.len());
    String::from_utf16(&puffer[..n]).map_err(|_| Fehler::Form)
}

pub(crate) fn systemlaufwerk_eigen() -> Result<bool, Fehler> {
    let windows = windows_ordner()?;
    let laufwerk = crate::ort::laufwerk(windows.to_str().ok_or(Fehler::Form)?)?;
    crate::ort::eigene_belegung(&sitzung_ziel(&laufwerk)?, &global_ziel(&laufwerk)?)
}

/// The final path with the volume name of the folder of Windows of the booted system ([`systemroot_oeffnen`]), read once per
/// process. alt: "of the folder of Windows ([`windows_ordner`]), opened by its path"; that path `C:\WINDOWS` resolves its drive
/// letter in the DOS devices of the logon session, and a person can move `C:` there with `DefineDosDevice` (decision of the
/// orchestrator, 02.12.2026, condition 2).
fn windows_volume() -> Result<String, Fehler> {
    static VOLUME: OnceLock<Result<String, Fehler>> = OnceLock::new();
    VOLUME
        .get_or_init(|| volume_pfad(&systemroot_oeffnen()?))
        .clone()
}

/// Whether the open handle `griff` lies on the volume of the folder of Windows, judged by [`crate::ort::gleiches_volume`].
///
/// # Errors
/// [`Fehler::Volume`] for another volume; the errors of reading either volume name.
fn auf_windows_volume(griff: &File) -> Result<(), Fehler> {
    crate::ort::gleiches_volume(&volume_pfad(griff)?, &windows_volume()?)
}

// ---- Canonical path ----------------------------------------------------------------------------------------------------------

pub(crate) fn kanonisch(griff: &File) -> Result<String, Fehler> {
    endpfad_mit(griff, FILE_NAME_NORMALIZED | VOLUME_NAME_DOS)
}

/// `GetFinalPathNameByHandleW` of the open handle `griff` with the flags `flags`.
fn endpfad_mit(griff: &File, flags: u32) -> Result<String, Fehler> {
    let mut puffer = vec![0_u16; 512];
    for _ in 0..2 {
        let laenge = u32::try_from(puffer.len()).unwrap_or(u32::MAX);
        // SAFETY: valid handle; `puffer` holds `laenge` UTF-16 units and lives for the call.
        let n = unsafe { GetFinalPathNameByHandleW(roh(griff), puffer.as_mut_ptr(), laenge, flags) }
            as usize;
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
pub(crate) fn gleich_ordinal(a: &str, b: &str) -> bool {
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

/// Opens `pfad` with `zugriff`, following links, and checks its art; the canonical path is not checked here. A folder is opened
/// with `FILE_TRAVERSE` as well ([`haltend`]), so that it cannot be renamed or deleted while it is held.
fn folgend_oeffnen(pfad: &Path, art: Art, zugriff: u32) -> Result<File, Fehler> {
    pfad::form(pfad)?;
    let datei = OpenOptions::new()
        .access_mode(zugriff | FILE_READ_ATTRIBUTES | SYNCHRONIZE | haltend(art))
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .security_qos_flags(SECURITY_IDENTIFICATION)
        .open(pfad)
        .map_err(|e| io(&e))?;
    let (attribute, platte) = art_lesen(&datei)?;
    liste::art_pruefen(attribute, platte, art)?;
    Ok(datei)
}

/// Opens `pfad` with `zugriff`, following links, and checks art and canonical path.
pub(crate) fn kanonisch_oeffnen(pfad: &Path, art: Art, zugriff: u32) -> Result<File, Fehler> {
    let datei = folgend_oeffnen(pfad, art, zugriff)?;
    nicht_umgelenkt(pfad, &datei)?;
    Ok(datei)
}

/// Opens the folder `pfad` as [`kanonisch_oeffnen`] does, but without the check "not redirected": the caller makes it on the handle.
pub(crate) fn ordner_oeffnen(pfad: &Path) -> Result<File, Fehler> {
    folgend_oeffnen(pfad, Art::Ordner, READ_CONTROL)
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

// ---- Exclusive TCP listener -----------------------------------------------------------------------------------------------------

/// A socket address in the form Winsock reads, built from a `SocketAddr` (no `unsafe`: unions are made, never read).
enum Adresse {
    V4(SOCKADDR_IN),
    V6(SOCKADDR_IN6),
}

impl Adresse {
    fn von(addr: &SocketAddr) -> Self {
        match addr {
            SocketAddr::V4(a) => Adresse::V4(SOCKADDR_IN {
                sin_family: AF_INET,
                sin_port: a.port().to_be(),
                // the four bytes in network order, as they lie in memory
                sin_addr: IN_ADDR {
                    S_un: IN_ADDR_0 {
                        S_addr: u32::from_ne_bytes(a.ip().octets()),
                    },
                },
                sin_zero: [0; 8],
            }),
            SocketAddr::V6(a) => Adresse::V6(SOCKADDR_IN6 {
                sin6_family: AF_INET6,
                sin6_port: a.port().to_be(),
                sin6_flowinfo: a.flowinfo(),
                sin6_addr: IN6_ADDR {
                    u: IN6_ADDR_0 {
                        Byte: a.ip().octets(),
                    },
                },
                Anonymous: SOCKADDR_IN6_0 {
                    sin6_scope_id: a.scope_id(),
                },
            }),
        }
    }

    fn familie(&self) -> i32 {
        i32::from(match self {
            Adresse::V4(_) => AF_INET,
            Adresse::V6(_) => AF_INET6,
        })
    }

    /// The pointer and the length in bytes of the whole structure, for `bind`.
    fn roh(&self) -> (*const SOCKADDR, i32) {
        match self {
            Adresse::V4(a) => (
                (&raw const *a).cast(),
                i32::try_from(size_of::<SOCKADDR_IN>()).unwrap_or(0),
            ),
            Adresse::V6(a) => (
                (&raw const *a).cast(),
                i32::try_from(size_of::<SOCKADDR_IN6>()).unwrap_or(0),
            ),
        }
    }
}

/// The raw value of a socket for the calls of Winsock.
fn sockel_roh(s: &impl AsRawSocket) -> usize {
    usize::try_from(s.as_raw_socket()).unwrap_or(INVALID_SOCKET)
}

/// A new TCP socket of the family `familie`, overlapped as `std` makes its sockets, and not inherited by children.
fn tcp_sockel(familie: i32) -> Result<OwnedSocket, Fehler> {
    winsock()?;
    // SAFETY: plain values and a null protocol info: "If the lpProtocolInfo parameter is NULL, Winsock will utilize the first
    // available transport-service provider that supports the requested combination of address family, socket type and protocol"
    // (WSASocketW, learn.microsoft.com). The result is checked against INVALID_SOCKET before it is owned.
    let s = unsafe {
        WSASocketW(
            familie,
            SOCK_STREAM,
            IPPROTO_TCP,
            ptr::null(),
            0,
            WSA_FLAG_OVERLAPPED | WSA_FLAG_NO_HANDLE_INHERIT,
        )
    };
    if s == INVALID_SOCKET {
        return Err(Fehler::Os(wsa_fehler()));
    }
    // SAFETY: "If no error occurs, WSASocket returns a descriptor referencing the new socket" (WSASocketW,
    // learn.microsoft.com): a new, valid socket that nothing else owns.
    Ok(unsafe { OwnedSocket::from_raw_socket(s as u64) })
}

/// Sets the boolean option `name` of level `ebene` on `s`.
fn schalter_setzen(s: &impl AsRawSocket, ebene: i32, name: i32, an: bool) -> Result<(), Fehler> {
    let wert = i32::from(an).to_ne_bytes();
    // SAFETY: valid socket; a BOOL as an int of 4 bytes that lives for the call: "To enable a Boolean option, the optval
    // parameter points to a nonzero integer. ... The optlen parameter should be equal to sizeof(int) for Boolean options."
    // (setsockopt, learn.microsoft.com).
    if unsafe { setsockopt(sockel_roh(s), ebene, name, wert.as_ptr(), 4) } == 0 {
        Ok(())
    } else {
        Err(Fehler::Os(wsa_fehler()))
    }
}

/// Reads the boolean option `name` of level `ebene` of `s` back.
fn schalter_lesen(s: &impl AsRawSocket, ebene: i32, name: i32) -> Result<bool, Fehler> {
    let mut wert = [0_u8; 4];
    let mut laenge: i32 = 4;
    // SAFETY: valid socket; `wert` has 4 bytes and `laenge` says so; both live for the call: "The integer pointed to by optlen
    // should originally contain the size of this buffer; on return, it will be set to the size of the value returned"
    // (getsockopt, learn.microsoft.com).
    if unsafe {
        getsockopt(
            sockel_roh(s),
            ebene,
            name,
            wert.as_mut_ptr(),
            &raw mut laenge,
        )
    } != 0
    {
        return Err(Fehler::Os(wsa_fehler()));
    }
    match laenge {
        4 => Ok(i32::from_ne_bytes(wert) != 0),
        1 => Ok(wert[0] != 0),
        _ => Err(Fehler::Zurueckgelesen),
    }
}

/// Binds `s` to `addr`.
fn sockel_binden(s: &impl AsRawSocket, addr: &SocketAddr) -> Result<(), Fehler> {
    let a = Adresse::von(addr);
    let (zeiger, laenge) = a.roh();
    // SAFETY: valid socket of the family of `a`; `zeiger` points at the whole structure of `laenge` bytes in `a`, which lives
    // for the call: "Service providers are free to regard it as a pointer to a block of memory of size namelen" (bind,
    // learn.microsoft.com).
    if unsafe { bind(sockel_roh(s), zeiger, laenge) } == 0 {
        Ok(())
    } else {
        Err(Fehler::Os(wsa_fehler()))
    }
}

pub(crate) fn tcp_hoerer_exklusiv(addr: SocketAddr) -> Result<TcpListener, Fehler> {
    crate::netz::loopback(&addr)?;
    let s = tcp_sockel(Adresse::von(&addr).familie())?;
    // "the optval parameter set to a boolean value of TRUE before the socket is bound" (Using SO_REUSEADDR and
    // SO_EXCLUSIVEADDRUSE, learn.microsoft.com); read back, so that no bind runs without it
    schalter_setzen(&s, SOL_SOCKET, SO_EXCLUSIVEADDRUSE, true)?;
    if !schalter_lesen(&s, SOL_SOCKET, SO_EXCLUSIVEADDRUSE)? {
        return Err(Fehler::Zurueckgelesen);
    }
    if addr.is_ipv6() {
        // `[::1]` only, never IPv4 through this socket (the default of Windows, set here all the same)
        schalter_setzen(&s, IPPROTO_IPV6, IPV6_V6ONLY, true)?;
        if !schalter_lesen(&s, IPPROTO_IPV6, IPV6_V6ONLY)? {
            return Err(Fehler::Zurueckgelesen);
        }
    }
    sockel_binden(&s, &addr)?;
    // SAFETY: valid bound socket; a plain backlog (128, as `std` takes it).
    if unsafe { listen(sockel_roh(&s), 128) } != 0 {
        return Err(Fehler::Os(wsa_fehler()));
    }
    if !schalter_lesen(&s, SOL_SOCKET, SO_EXCLUSIVEADDRUSE)? {
        return Err(Fehler::Zurueckgelesen);
    }
    Ok(TcpListener::from(s))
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
    konto_nachschlagen(konto).map(|(sid, _)| sid)
}

// The kind of a user of the pure judgement is the kind of the system.
const _: () = assert!(verwaltet::SID_TYPE_USER == SidTypeUser);

pub(crate) fn konto_person(konto: &str) -> Result<Sid, Fehler> {
    let (sid, art) = konto_nachschlagen(konto)?;
    verwaltet::person(art, sid)
}

pub(crate) fn sid_person(sid: &Sid) -> Result<(), Fehler> {
    let art = sid_art(sid)?;
    verwaltet::person(art, sid.clone()).map(drop)
}

/// The kind the system names for the SID `sid` (`LookupAccountSidW`). Name and domain are read into buffers and dropped: only
/// the kind is used.
fn sid_art(sid: &Sid) -> Result<SID_NAME_USE, Fehler> {
    // The SID in DWORD-aligned memory, as the system reads it.
    let mut roh_sid = ausgerichtet(sid.bytes());
    // `UNLEN` is 256 and a domain name is shorter; a longer answer fails with 122 (`ERROR_INSUFFICIENT_BUFFER`), fail closed.
    let mut name = vec![0_u16; 512];
    let mut name_laenge = u32::try_from(name.len()).unwrap_or(0);
    let mut domaene = vec![0_u16; 512];
    let mut domaene_laenge = u32::try_from(domaene.len()).unwrap_or(0);
    let mut art: SID_NAME_USE = 0;
    // SAFETY: `roh_sid` holds the bytes of a SID of this crate (its form checked when it was made), aligned to 4, and lives for the
    // call; `name` and `domaene` are as long as their lengths say and live for the call, as do the out values.
    let ok = unsafe {
        LookupAccountSidW(
            ptr::null(),
            roh_sid.as_mut_ptr().cast(),
            name.as_mut_ptr(),
            &raw mut name_laenge,
            domaene.as_mut_ptr(),
            &raw mut domaene_laenge,
            &raw mut art,
        )
    } != 0;
    if ok { Ok(art) } else { Err(letzter()) }
}

/// The SID of the account `konto` and the kind the system names (`LookupAccountNameW`).
fn konto_nachschlagen(konto: &str) -> Result<(Sid, SID_NAME_USE), Fehler> {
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
    let sid = Sid::am_anfang(&bytes).ok_or(Fehler::Form)?;
    Ok((sid, art))
}

// ---- Control pipe ---------------------------------------------------------------------------------------------------------------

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

/// How long the end of a cancelled call is still waited for, after its time limit has passed (review H7: before, this wait had
/// no upper bound).
const ABBRUCH_NACHFRIST: Duration = Duration::from_millis(200);

/// An `OVERLAPPED` on the heap, from `Box::into_raw`. It is freed on drop; a value whose call may still be running is forgotten
/// instead (`mem::forget`), so its memory stays for the system.
struct Ueberlappung(*mut OVERLAPPED);

impl Drop for Ueberlappung {
    fn drop(&mut self) {
        // SAFETY: the pointer came from `Box::into_raw` in `ueberlappt` and is freed only here, once. `ueberlappt` drops the
        // value only when no call of the system uses it: the call did not start, or its event is set ("When the operation has
        // completed, the handle is set to the signaled state", OVERLAPPED, learn.microsoft.com); otherwise it forgets it.
        drop(unsafe { Box::from_raw(self.0) });
    }
}

/// Whether an overlapped call writes the buffer out or reads into it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Richtung {
    Schreiben,
    Lesen,
}

/// One overlapped write or read on `h` with the buffer `puffer` and its end within `frist`; returns the bytes moved and the
/// buffer. Buffer and `OVERLAPPED` lie on the heap and belong to the call. When the limit passes, the call is cancelled
/// (`CancelIoEx`) and its end is waited for at most [`ABBRUCH_NACHFRIST`] more; the end is the event of the call, which the
/// system sets only when the call has completed. Has it not ended then, buffer, `OVERLAPPED` and event are never freed
/// (`mem::forget`), because the system may still write into them; the function returns all the same. So no wait of this function
/// is without an upper bound. `ERROR_MORE_DATA` (a message longer than the buffer) counts as data.
fn ueberlappt(
    h: HANDLE,
    frist: Duration,
    mut puffer: Vec<u8>,
    richtung: Richtung,
) -> Result<(u32, Vec<u8>), Fehler> {
    let laenge = u32::try_from(puffer.len()).map_err(|_| Fehler::ZuLang)?;
    // SAFETY: an unnamed manual-reset event without security attributes; the handle goes into an OwnedHandle at once.
    let ereignis =
        besitzen(unsafe { CreateEventW(ptr::null(), 1, 0, ptr::null()) }).ok_or_else(letzter)?;
    let e: HANDLE = ereignis.as_raw_handle().cast();
    // all zero but the event: "Any unused members of this structure should always be initialized to zero before the structure
    // is used in a function call" (OVERLAPPED, learn.microsoft.com); `Default` of windows-sys is all zero
    let ov = Ueberlappung(Box::into_raw(Box::new(OVERLAPPED {
        hEvent: e,
        ..Default::default()
    })));
    let ovp = ov.0;
    let gestartet = match richtung {
        // SAFETY: `h` is a valid pipe handle opened with FILE_FLAG_OVERLAPPED; `puffer` holds `laenge` bytes on the heap and
        // `ov` is a fresh OVERLAPPED on the heap with its own manual-reset event; both stay valid until the call has ended or
        // are never freed (below): "The application must not free or reuse the OVERLAPPED structure associated with the
        // canceled I/O operations until they have completed" (CancelIoEx, learn.microsoft.com).
        Richtung::Schreiben => unsafe {
            WriteFile(h, puffer.as_ptr(), laenge, ptr::null_mut(), ovp)
        },
        // SAFETY: as for the write; the system writes at most `laenge` bytes into `puffer`.
        Richtung::Lesen => unsafe {
            ReadFile(h, puffer.as_mut_ptr(), laenge, ptr::null_mut(), ovp)
        },
    };
    if gestartet == 0 {
        // SAFETY: no preconditions; read before any other call of this thread.
        let code = unsafe { GetLastError() };
        if code != ERROR_IO_PENDING {
            // the call did not start, so nothing uses `ov` or `puffer`
            return Err(ende_oder(code));
        }
    }
    // SAFETY: waits on our own event, which lives in `ereignis` for the call; the limit is at least 1 ms and never INFINITE.
    let w = unsafe { WaitForSingleObject(e, zeit::millis(frist)) };
    if w != WAIT_OBJECT_0 {
        // the error of the wait, read before the calls below overwrite it
        let fehler = if w == WAIT_TIMEOUT {
            Fehler::Frist
        } else {
            letzter()
        };
        // SAFETY: `ovp` names our own pending call on `h`; the call only asks for its cancellation: "The CancelIoEx function does
        // not wait for all canceled operations to complete" (CancelIoEx, learn.microsoft.com). A failure (ERROR_NOT_FOUND: it
        // has ended already) changes nothing below, because the end is read from the event.
        unsafe { CancelIoEx(h, ovp) };
        // SAFETY: waits on our own event, bounded: "When the operation has completed, the handle is set to the signaled state"
        // (OVERLAPPED, member hEvent, learn.microsoft.com).
        let beendet =
            unsafe { WaitForSingleObject(e, zeit::millis(ABBRUCH_NACHFRIST)) } == WAIT_OBJECT_0;
        if !beendet {
            // The call may still write into `puffer` and `ov` and set the event: all three stay allocated for good.
            std::mem::forget(puffer);
            std::mem::forget(ov);
            std::mem::forget(ereignis);
        }
        return Err(fehler);
    }
    let mut n = 0_u32;
    // SAFETY: the call started with `ov` has ended (its event is set); this reads its result without waiting (bWait FALSE).
    if unsafe { GetOverlappedResult(h, ovp, &raw mut n, 0) } == 0 {
        // SAFETY: no preconditions.
        let code = unsafe { GetLastError() };
        if code != ERROR_MORE_DATA {
            return Err(ende_oder(code));
        }
    }
    Ok((n, puffer))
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
    ende: Instant,
) -> Result<Vec<u8>, Fehler> {
    if !pfad::pipe_name_gut(pipe) {
        return Err(Fehler::Form);
    }
    let zeile = zeile::anfrage_zeile(anfrage)?;
    let name = breit(pipe)?;
    zeit::rest(ende).ok_or(Fehler::Frist)?;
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
        let (n, _) = ueberlappt(h, bleibt, rest.to_vec(), Richtung::Schreiben)?;
        let n = n as usize;
        if n == 0 || n > rest.len() {
            return Err(Fehler::Ende);
        }
        rest = &rest[n..];
    }
    let mut leser = zeile::Leser::default();
    loop {
        let bleibt = zeit::rest(ende).ok_or(Fehler::Frist)?;
        let (n, stueck) = ueberlappt(h, bleibt, vec![0_u8; 512], Richtung::Lesen)?;
        let n = n as usize;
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

/// Writes the list `acl` of the object `griff` of the type `art` (a folder, a registry key) through `SetSecurityInfo`, which
/// hands its entries down to the objects below it that take entries; the protection of the old control word `alt` stays.
fn liste_weitergeben(griff: HANDLE, art: i32, acl: &[u8], alt: u16) -> Result<(), Fehler> {
    let a = ausgerichtet(acl);
    let schutz = if alt & liste::SE_DACL_PROTECTED != 0 {
        PROTECTED_DACL_SECURITY_INFORMATION
    } else {
        UNPROTECTED_DACL_SECURITY_INFORMATION
    };
    // SAFETY: valid handle with WRITE_DAC; the list lies in DWORD-aligned memory that lives for the call; the system copies it.
    let rc = unsafe {
        SetSecurityInfo(
            griff,
            art,
            DACL_SECURITY_INFORMATION | schutz,
            ptr::null_mut(),
            ptr::null_mut(),
            a.as_ptr().cast(),
            ptr::null(),
        )
    };
    if rc == 0 { Ok(()) } else { Err(os(rc)) }
}

/// Writes the list `acl` of the folder `griff`. With inheritance (`vererben`) through `SetSecurityInfo`, which hands the entries
/// down to what lies inside already; without, through `SetKernelObjectSecurity`, which changes the folder alone (a parent such
/// as `C:\` is never walked through). Protection and automatic inheritance of the old control word `alt` stay.
fn liste_schreiben(griff: &File, acl: &[u8], alt: u16, vererben: bool) -> Result<(), Fehler> {
    if vererben {
        liste_weitergeben(roh(griff), SE_FILE_OBJECT, acl, alt)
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

/// Reads the list of the open folder `griff`, builds the new one with `neu` (`None`: it stands as asked), writes it (with
/// inheritance when `vererben`) and reads it back: the list must then stand as `fertig` asks, and the protection of the list
/// must be the old one.
fn liste_aendern(
    griff: &File,
    vererben: bool,
    neu: impl Fn(&liste::Liste) -> Result<Option<Vec<u8>>, Fehler>,
    fertig: impl Fn(&liste::Liste) -> bool,
) -> Result<(), Fehler> {
    let vorher = sicherheit(roh(griff), SE_FILE_OBJECT)?;
    let liste = vorher.liste.as_ref().ok_or(Fehler::Offen)?;
    let Some(neu) = neu(liste)? else {
        return Ok(());
    };
    liste_schreiben(griff, &neu, vorher.steuerung, vererben)?;
    let nachher = sicherheit(roh(griff), SE_FILE_OBJECT)?;
    let gleich_geschuetzt = nachher.geschuetzt() == vorher.geschuetzt();
    match nachher.liste {
        Some(l) if gleich_geschuetzt && fertig(&l) => Ok(()),
        _ => Err(Fehler::Zurueckgelesen),
    }
}

/// Sets (`setzen`) or removes the grant `f` of `sid` on the open folder `griff` and reads the list back: set means the entry
/// stands and the old entry it replaces is gone; removed means both are gone.
fn eine_freigabe(griff: &File, sid: &Sid, f: Freigabe, setzen: bool) -> Result<(), Fehler> {
    liste_aendern(
        griff,
        f.flags != 0,
        |l| {
            if setzen {
                freigabe::setzen(l, sid, f)
            } else {
                Ok(freigabe::entfernen(l, sid, f))
            }
        },
        |l| {
            if setzen {
                freigabe::steht(l, sid, f)
            } else {
                freigabe::weg(l, sid, f)
            }
        },
    )
}

/// One grant on the folder `pfad` alone ([`crate::gitordner`]): opened as a folder that is not redirected, then [`eine_freigabe`].
pub(crate) fn ordner_freigabe(
    pfad: &Path,
    sid: &Sid,
    f: Freigabe,
    setzen: bool,
) -> Result<(), Fehler> {
    let griff = kanonisch_oeffnen(pfad, Art::Ordner, READ_CONTROL | WRITE_DAC)?;
    eine_freigabe(&griff, sid, f, setzen)
}

/// The SID of the capability `name` (`DeriveCapabilitySidsFromName`): exactly one capability SID of the form of
/// [`Sid::ist_faehigkeit`]. Every SID the call returns is freed here, also the group SIDs.
pub(crate) fn faehigkeit_sid(name: &str) -> Result<Sid, Fehler> {
    let w = breit(name)?;
    let (mut gruppen, mut gz, mut faehig, mut fz): (*mut PSID, u32, *mut PSID, u32) =
        (ptr::null_mut(), 0, ptr::null_mut(), 0);
    // SAFETY: `w` ends with NUL; the four out values live for the call. Microsoft (DeriveCapabilitySidsFromName): the arrays
    // and their SIDs are allocated by the system, "The caller is responsible for freeing the memory of each SID by calling
    // LocalFree. The caller is responsible for freeing the memory of the array by calling LocalFree." They are freed below.
    let ok = unsafe {
        DeriveCapabilitySidsFromName(
            w.as_ptr(),
            &raw mut gruppen,
            &raw mut gz,
            &raw mut faehig,
            &raw mut fz,
        )
    } != 0;
    let fehler = (!ok).then(letzter);
    let mut aus = None;
    for (liste, zahl, nehmen) in [(gruppen, gz, false), (faehig, fz, true)] {
        if liste.is_null() {
            continue;
        }
        for i in 0..zahl as usize {
            // SAFETY: the system wrote `zahl` SIDs into `liste`; each is read once, copied (`sid_kopie` copies the bytes) and
            // freed once.
            unsafe {
                let s = liste.add(i).read();
                if nehmen && ok && fz == 1 {
                    aus = sid_kopie(s);
                }
                LocalFree(s.cast());
            }
        }
        // SAFETY: the array of the call, freed once after its SIDs.
        unsafe { LocalFree(liste.cast()) };
    }
    if let Some(e) = fehler {
        return Err(e);
    }
    aus.filter(Sid::ist_faehigkeit).ok_or(Fehler::Form)
}

/// The folder of the app container `sid` as the system names it (`GetAppContainerFolderPath`), with the form of
/// [`crate::windows_pfad`].
pub(crate) fn containerordner(sid: &Sid) -> Result<PathBuf, Fehler> {
    if !sid.ist_appcontainer() {
        return Err(Fehler::Form);
    }
    let w = breit(&sid.text())?;
    let mut text: PWSTR = ptr::null_mut();
    // SAFETY: `w` ends with NUL and lives for the call; `text` receives a buffer of the system. Microsoft
    // (GetAppContainerFolderPath, ppszPath): "When it is no longer needed, the caller must free this by calling CoTaskMemFree."
    // It is freed below exactly once.
    let hr = unsafe { GetAppContainerFolderPath(w.as_ptr(), &raw mut text) };
    if text.is_null() {
        return Err(if hr < 0 { Fehler::Os(hr) } else { Fehler::Form });
    }
    // SAFETY: on success `text` is a text of the system that ends with NUL; it is read up to the NUL, copied and freed once. On
    // failure only the free runs.
    let gelesen = unsafe {
        let gelesen = if hr < 0 {
            None
        } else {
            let mut n = 0_usize;
            while *text.add(n) != 0 {
                n += 1;
            }
            Some(String::from_utf16(std::slice::from_raw_parts(text, n)))
        };
        CoTaskMemFree(text.cast_const().cast());
        gelesen
    };
    let t = gelesen.ok_or(Fehler::Os(hr))?.map_err(|_| Fehler::Form)?;
    if !crate::windows_pfad(&t) {
        return Err(Fehler::Form);
    }
    Ok(PathBuf::from(t))
}

/// The installer folders: the folder of the profiles ([`profile_wurzel`]) and the root of its drive
/// ([`freigabe::installer_ordner`]). The same for the installer under `SYSTEM` and for "Lauf starten" as the person.
fn installer_ordner() -> Result<Vec<String>, Fehler> {
    let wurzel = profile_wurzel()?;
    freigabe::installer_ordner(wurzel.to_str().ok_or(Fehler::Form)?)
}

/// The grants of a project ([`crate::freigaben_setzen`], [`crate::freigaben_entfernen`]): the folders ([`ordner_freigaben`]),
/// then the certificate stores of the person ([`zertspeicher::ausfuehren`]). Setting ends at the first error. Removing takes the
/// entries out of the stores also when the folders fail, and gives the first error: more taken out is the safe side.
pub(crate) fn freigaben(
    sid: &Sid,
    arbeitsordner: &Path,
    programmordner: &[&Path],
    leseordner: &[&Path],
    setzen: bool,
) -> Result<(), Fehler> {
    if setzen {
        ordner_freigaben(sid, arbeitsordner, programmordner, leseordner, true)?;
        zertifikatspeicher(sid, true)
    } else {
        let ordner = ordner_freigaben(sid, arbeitsordner, programmordner, leseordner, false);
        let speicher = zertifikatspeicher(sid, false);
        ordner.and(speicher)
    }
}

/// The entry of `sid` on the certificate stores of the person, set or taken out ([`zertspeicher::ausfuehren`]).
pub(crate) fn zertifikatspeicher(sid: &Sid, setzen: bool) -> Result<(), Fehler> {
    zertspeicher::ausfuehren(&Zertifikatspeicher, sid, setzen)
}

/// The grants of a project on the folders of its plan ([`freigabe::plan_kette`], [`plan_ausfuehren`]).
fn ordner_freigaben(
    sid: &Sid,
    arbeitsordner: &Path,
    programmordner: &[&Path],
    leseordner: &[&Path],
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
    let lese = leseordner
        .iter()
        .map(|p| p.to_str().ok_or(Fehler::Form))
        .collect::<Result<Vec<_>, _>>()?;
    let faehigkeit = faehigkeit_sid(crate::FAEHIGKEIT)?;
    // without a profile the system names no folder of the container: setting ends there, taking out goes on with `Packages`
    // (freigabe::kette_fuer)
    let container = containerordner(sid);
    let pakete = paketordner();
    let kette = freigabe::kette_fuer(
        container
            .as_ref()
            .map_err(|e| *e)
            .and_then(|c| c.to_str().ok_or(Fehler::Form)),
        pakete
            .as_ref()
            .map_err(|e| *e)
            .and_then(|c| c.to_str().ok_or(Fehler::Form)),
        setzen,
    )?;
    let installer = installer_ordner()?;
    let i: Vec<&str> = installer.iter().map(String::as_str).collect();
    let plan = freigabe::plan_kette(a, &p, &lese, kette, &i)?;
    plan_ausfuehren(sid, &faehigkeit, &plan, setzen)
}

/// The folder of the profiles of the app containers of this user, `Packages` in [`lokale_appdaten`]; it does not depend on a
/// profile of a container.
fn paketordner() -> Result<PathBuf, Fehler> {
    let lokal = lokale_appdaten()?;
    let pfad = PathBuf::from(format!("{}\\Packages", lokal.to_str().ok_or(Fehler::Form)?));
    pfad::form(&pfad)?;
    Ok(pfad)
}

/// Carries out the plan of the grants for the app container `sid` and the capability `faehigkeit`, in three rounds:
///
/// 1. Every folder is opened by its path with `READ_CONTROL` and checked ([`kanonisch_oeffnen`]: a folder, not redirected),
///    and its list is read: a missing entry of the installer ends here ([`Fehler::Fehlt`]). A folder of
///    [`freigabe::Wer::Geprueft`] (a program folder, a parent that only its chain needs) is only checked when the grants are
///    set ([`container_darf`]; [`Fehler::NichtFreigegeben`] when the container lacks a right) and never opened for writing;
///    removing the grants leaves it out. Stand bis 11.12.2026: the program folders got RX of `sid` and their parents the entry
///    of the capability, both written here.
/// 2. Every folder whose list must change is opened again with `WRITE_DAC`. A folder the person may not change (such as `C:\`
///    for a standard account) stops the call here, before any change; a folder whose entry stands already is never opened for
///    writing ("nur wenn er fehlt"). A parent of the capability outside the profiles that lacks its entry and that the person may
///    not open so ends with [`Fehler::ElternOhneEintrag`] ([`eltern_schreibfehler`]), every other refusal with its error.
/// 3. Each list is read again on the handle with `WRITE_DAC`, changed, written and read back.
fn plan_ausfuehren(
    sid: &Sid,
    faehigkeit: &Sid,
    plan: &[freigabe::Schritt],
    setzen: bool,
) -> Result<(), Fehler> {
    if !sid.ist_appcontainer() || !faehigkeit.ist_faehigkeit() {
        return Err(Fehler::Form);
    }
    let mut zu_aendern = Vec::new();
    let geprueft_da = plan.iter().any(|s| s.wer == freigabe::Wer::Geprueft);
    let pruefer = if setzen && geprueft_da {
        Some(Pruefer::neu(sid, faehigkeit)?)
    } else {
        None
    };
    for s in plan {
        let geprueft = s.wer == freigabe::Wer::Geprueft;
        if geprueft && !setzen {
            continue;
        }
        let g = kanonisch_oeffnen(Path::new(&s.pfad), Art::Ordner, READ_CONTROL)?;
        if geprueft {
            let p = pruefer.as_ref().ok_or(Fehler::Form)?;
            if !container_darf(p, &g, s)? {
                return Err(Fehler::NichtFreigegeben);
            }
            continue;
        }
        let liste = sicherheit(roh(&g), SE_FILE_OBJECT)?
            .liste
            .ok_or(Fehler::Offen)?;
        if freigabe::schritt_liste(&liste, s, sid, faehigkeit, setzen)?.is_some() {
            let fehlt = freigabe::ohne_eintrag::ohne_eintrag(&liste, s, faehigkeit, setzen);
            zu_aendern.push((s, fehlt));
        }
    }
    let griffe = zu_aendern
        .iter()
        .map(|&(s, fehlt)| {
            kanonisch_oeffnen(Path::new(&s.pfad), Art::Ordner, READ_CONTROL | WRITE_DAC)
                .map(|g| (g, s))
                .map_err(|f| eltern_schreibfehler(f, s, fehlt))
        })
        .collect::<Result<Vec<_>, _>>()?;
    for (g, s) in &griffe {
        liste_aendern(
            g,
            s.vererbt(),
            |l| freigabe::schritt_liste(l, s, sid, faehigkeit, setzen),
            |l| freigabe::schritt_fertig(l, s, sid, faehigkeit, setzen),
        )?;
    }
    Ok(())
}

/// The error of round 2 of [`plan_ausfuehren`] for the folder of step `s`: a parent of the capability outside the profiles whose
/// entry is missing (`fehlt`) and that the person may not open with `WRITE_DAC` is [`Fehler::ElternOhneEintrag`]
/// ([`freigabe::ohne_eintrag::schreibfehler`]); every other error stays. The folder of the profiles is read only then.
fn eltern_schreibfehler(f: Fehler, s: &freigabe::Schritt, fehlt: bool) -> Fehler {
    freigabe::ohne_eintrag::schreibfehler(f, s, fehlt, || {
        profile_wurzel()
            .ok()
            .and_then(|p| p.to_str().map(str::to_owned))
    })
}

// ---- The certificate stores of the person (step 6d) -----------------------------------------------------------------------

// `KEY_READ` of the pure module is the constant of `winnt.h`.
const _: () = assert!(zertspeicher::KEY_READ == KEY_READ);

/// The most keys below one store that [`Zertifikatspeicher`] walks; a store with more ends with [`Fehler::ZuLang`] (fail closed).
/// A store of a person holds one key per certificate below `Certificates`, a few dozen.
const SPEICHER_SCHLUESSEL_MAX: usize = 4096;
/// The deepest level below a store that is walked; deeper ends with [`Fehler::ZuLang`] (also against a loop through a link).
const SPEICHER_TIEFE_MAX: usize = 16;
/// The longest name of a key in UTF-16 units with its NUL: 255 characters ("Registry element size limits",
/// learn.microsoft.com).
const SCHLUESSEL_NAME_MAX: usize = 256;

/// An open registry key, closed when dropped.
struct Schluessel(HKEY);

impl Drop for Schluessel {
    fn drop(&mut self) {
        // SAFETY: the handle came from a successful `RegOpenKeyExW` and is closed once, here. The result is not checked: a
        // failed close leaves nothing to do.
        unsafe { RegCloseKey(self.0) };
    }
}

/// Opens the key `name` (UTF-16, ending with NUL) below `eltern` with the rights `recht`. It never makes a key: a missing key is
/// [`Fehler::Fehlt`].
fn schluessel_oeffnen(eltern: HKEY, name: &[u16], recht: u32) -> Result<Schluessel, Fehler> {
    if name.last() != Some(&0) {
        return Err(Fehler::Form);
    }
    let mut h: HKEY = ptr::null_mut();
    // SAFETY: `eltern` is a predefined key or an open key that lives for the call; `name` ends with NUL; `h` receives a handle
    // that goes into a `Schluessel` at once.
    let rc = unsafe { RegOpenKeyExW(eltern, name.as_ptr(), 0, recht, &raw mut h) };
    if rc != 0 {
        return Err(os(rc));
    }
    if h.is_null() {
        return Err(Fehler::Offen);
    }
    Ok(Schluessel(h))
}

/// The names of the keys right below the open key `k` (UTF-16, each ending with NUL).
fn unterschluessel(k: &Schluessel) -> Result<Vec<Vec<u16>>, Fehler> {
    let mut namen = Vec::new();
    for i in 0_u32.. {
        let mut puffer = [0_u16; SCHLUESSEL_NAME_MAX];
        let mut n = u32::try_from(puffer.len()).map_err(|_| Fehler::ZuLang)?;
        // SAFETY: `k` is open with `KEY_ENUMERATE_SUB_KEYS` (in `KEY_READ`); `puffer` holds `n` UTF-16 units and the system
        // writes at most that many, the NUL included; the class, its length and the time are not asked for (null).
        let rc = unsafe {
            RegEnumKeyExW(
                k.0,
                i,
                puffer.as_mut_ptr(),
                &raw mut n,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
            )
        };
        if rc == ERROR_NO_MORE_ITEMS {
            break;
        }
        if rc != 0 {
            return Err(os(rc));
        }
        let mut name = puffer.get(..n as usize).ok_or(Fehler::ZuLang)?.to_vec();
        name.push(0);
        namen.push(name);
        if namen.len() > SPEICHER_SCHLUESSEL_MAX {
            return Err(Fehler::ZuLang);
        }
    }
    Ok(namen)
}

/// Adds the descriptor of every key below `k` to `aus`, depth first. A key that went between the listing and the open is
/// skipped; every other error ends the walk.
fn baum(k: &Schluessel, tiefe: usize, aus: &mut Vec<Sicherheit>) -> Result<(), Fehler> {
    if tiefe > SPEICHER_TIEFE_MAX {
        return Err(Fehler::ZuLang);
    }
    for name in unterschluessel(k)? {
        let kind = match schluessel_oeffnen(k.0, &name, KEY_READ) {
            Ok(kind) => kind,
            Err(Fehler::Fehlt) => continue,
            Err(e) => return Err(e),
        };
        aus.push(sicherheit(kind.0, SE_REGISTRY_KEY)?);
        if aus.len() > SPEICHER_SCHLUESSEL_MAX {
            return Err(Fehler::ZuLang);
        }
        baum(&kind, tiefe + 1, aus)?;
    }
    Ok(())
}

/// The certificate stores of the person below `HKEY_CURRENT_USER` ([`zertspeicher`]).
struct Zertifikatspeicher;

impl zertspeicher::System for Zertifikatspeicher {
    type Schluessel = Schluessel;

    fn oeffnen(&self, name: &str) -> Result<Schluessel, Fehler> {
        let pfad = breit(&format!(r"{}\{name}", zertspeicher::WURZEL))?;
        schluessel_oeffnen(HKEY_CURRENT_USER, &pfad, KEY_READ | WRITE_DAC)
    }

    fn lesen(&self, k: &Schluessel) -> Result<Sicherheit, Fehler> {
        sicherheit(k.0, SE_REGISTRY_KEY)
    }

    fn schreiben(&self, k: &Schluessel, acl: &[u8], alt: u16) -> Result<(), Fehler> {
        liste_weitergeben(k.0, SE_REGISTRY_KEY, acl, alt)
    }

    fn darunter(&self, k: &Schluessel) -> Result<Vec<Sicherheit>, Fehler> {
        let mut aus = Vec::new();
        baum(k, 0, &mut aus)?;
        Ok(aus)
    }
}

// ---- The check of the program folders (step 6d) ---------------------------------------------------------------------------

/// `SE_GROUP_ENABLED` of `winnt.h`: the capability is on.
const SE_GROUP_ENABLED: u32 = 0x4;

/// The generic rights of files and folders, as the system maps them: `FILE_GENERIC_READ`, `FILE_GENERIC_WRITE`,
/// `FILE_GENERIC_EXECUTE`, `FILE_ALL_ACCESS`. An inherited entry with generic rights (such as `GXGR` of `C:\Program Files`) gets
/// its file rights through it.
const DATEI_ABBILDUNG: GENERIC_MAPPING = GENERIC_MAPPING {
    GenericRead: FILE_GENERIC_READ,
    GenericWrite: FILE_GENERIC_WRITE,
    GenericExecute: FILE_GENERIC_EXECUTE,
    GenericAll: FILE_ALL_ACCESS,
};

/// An `AuthZ` resource manager, freed when dropped.
struct Verwalter(AUTHZ_RESOURCE_MANAGER_HANDLE);

impl Drop for Verwalter {
    fn drop(&mut self) {
        // SAFETY: the handle came from a successful `AuthzInitializeResourceManager` and is freed once, here. The result is
        // not checked: a failed free leaves nothing to do.
        unsafe { AuthzFreeResourceManager(self.0) };
    }
}

/// An `AuthZ` client context, freed when dropped.
struct Kontext(AUTHZ_CLIENT_CONTEXT_HANDLE);

impl Drop for Kontext {
    fn drop(&mut self) {
        // SAFETY: the handle came from a successful `AuthzInitializeContextFromToken` and is freed once, here, before its
        // resource manager (the field order of `Pruefer`).
        unsafe { AuthzFreeContext(self.0) };
    }
}

/// The access check of the app container: the token of this process (the person) with the app container SID and the
/// capability of the workbench on top (`AuthzSetAppContainerInformation`), so the system judges a descriptor as for the agent
/// in its container, with every rule of app containers: `ALL APPLICATION PACKAGES` (`S-1-15-2-1`), `ALL RESTRICTED APPLICATION
/// PACKAGES` (`S-1-15-2-2`), the SID itself, the capability, and every denial in front of an allowing entry.
///
/// Why `AuthZ` and not an own reading of the entries, `GetEffectiveRightsFromAcl` or a token of the container: an own reading
/// repeats the order, the inheritance and the group rules of the system and can differ from it;
/// `GetEffectiveRightsFromAcl` knows no rules of app containers and judges a trustee without its groups; a token of the
/// container (`NtCreateLowBoxToken`) needs a call outside the documented interface. `AuthZ` is documented for app containers
/// since Windows 8 and judges the descriptor as `AccessCheck` does.
///
/// [`Pruefer::ohne_container`] is the same check without the app container: the token of this process alone, the person
/// itself (contract export-tor, 13.4: the hook folder must not be writable for the person either). One check, one way: both
/// contexts come from the same token and the same calls (decision of the owner of that contract, 14.12.2026).
///
/// The fields drop in their order: the context before its resource manager; the SIDs live as long as the context that
/// points to them.
struct Pruefer {
    kontext: Kontext,
    _verwalter: Verwalter,
    _sids: Option<(Vec<u32>, Vec<u32>)>,
    token: OwnedHandle,
    /// The app container SID and the capability, for the denials that step 6d reads itself
    /// ([`freigabe::verbot_fuer_container`]); `None` for [`Pruefer::ohne_container`].
    container: Option<(Sid, Sid)>,
}

impl Pruefer {
    fn neu(sid: &Sid, faehigkeit: &Sid) -> Result<Self, Fehler> {
        Self::bauen(Some((sid, faehigkeit)))
    }

    /// The check for the token of this process without an app container on top.
    fn ohne_container() -> Result<Self, Fehler> {
        Self::bauen(None)
    }

    fn bauen(container: Option<(&Sid, &Sid)>) -> Result<Self, Fehler> {
        if container.is_some_and(|(sid, faehigkeit)| {
            !sid.ist_appcontainer() || !faehigkeit.ist_faehigkeit()
        }) {
            return Err(Fehler::Form);
        }
        let token = eigenes_token()?;
        let mut rm: AUTHZ_RESOURCE_MANAGER_HANDLE = ptr::null_mut();
        // SAFETY: no callbacks and no name, as the documentation allows with AUTHZ_RM_FLAG_NO_AUDIT; `rm` lives for the call and
        // receives a handle that goes into a `Verwalter` at once. The result is checked before the handle is used.
        let ok = unsafe {
            AuthzInitializeResourceManager(
                AUTHZ_RM_FLAG_NO_AUDIT,
                None,
                None,
                None,
                ptr::null(),
                &raw mut rm,
            )
        } != 0;
        if !ok || rm.is_null() {
            return Err(letzter());
        }
        let verwalter = Verwalter(rm);
        let mut ctx: AUTHZ_CLIENT_CONTEXT_HANDLE = ptr::null_mut();
        // SAFETY: `token` is our token with TOKEN_QUERY ("The handle must have TOKEN_QUERY access"); `rm` is valid; no expiry,
        // a zero identifier and no dynamic groups; `ctx` lives for the call and goes into a `Kontext` at once. The result is
        // checked before the handle is used.
        let ok = unsafe {
            AuthzInitializeContextFromToken(
                0,
                token.as_raw_handle().cast(),
                rm,
                ptr::null(),
                LUID {
                    LowPart: 0,
                    HighPart: 0,
                },
                ptr::null(),
                &raw mut ctx,
            )
        } != 0;
        if !ok || ctx.is_null() {
            return Err(letzter());
        }
        let kontext = Kontext(ctx);
        let Some((sid, faehigkeit)) = container else {
            return Ok(Self {
                kontext,
                _verwalter: verwalter,
                _sids: None,
                token,
                container: None,
            });
        };
        let mut c = ausgerichtet(sid.bytes());
        let mut k = ausgerichtet(faehigkeit.bytes());
        let faehigkeiten = [SID_AND_ATTRIBUTES {
            Sid: k.as_mut_ptr().cast(),
            Attributes: SE_GROUP_ENABLED,
        }];
        // SAFETY: `ctx` is valid and has no app container yet; `c` and `k` hold SIDs of this crate (their form checked when they
        // were made, and above as app container SID and capability), aligned to 4, and live in the returned value as long as the
        // context; the array holds exactly the 1 entry its count says and lives for the call. The result is checked.
        let ok = unsafe {
            AuthzSetAppContainerInformation(ctx, c.as_mut_ptr().cast(), 1, faehigkeiten.as_ptr())
        } != 0;
        if !ok {
            return Err(letzter());
        }
        Ok(Self {
            kontext,
            _verwalter: verwalter,
            _sids: Some((c, k)),
            token,
            container: Some((sid.clone(), faehigkeit.clone())),
        })
    }

    /// The rights of `maske` that the container gets on the descriptor `sd` (self-relative, aligned); 0 when the system denies
    /// any of them.
    fn gewaehrt(&self, sd: &[u32], maske: u32) -> Result<u32, Fehler> {
        let (recht, fehler) = self.antwort(sd, maske)?;
        Ok(if fehler == 0 { recht } else { 0 })
    }

    /// The reply of the access check for `maske` on the descriptor `sd` (self-relative, aligned): the granted rights and the
    /// error code of the reply, both as the system gives them ([`crate::schreibbar`] judges them with
    /// [`schreibrecht::urteil`]).
    fn antwort(&self, sd: &[u32], maske: u32) -> Result<(u32, u32), Fehler> {
        let anfrage = AUTHZ_ACCESS_REQUEST {
            DesiredAccess: maske,
            PrincipalSelfSid: ptr::null_mut(),
            ObjectTypeList: ptr::null_mut(),
            ObjectTypeListLength: 0,
            OptionalArguments: ptr::null_mut(),
        };
        let mut recht = 0_u32;
        let mut fehler = 0_u32;
        let mut antwort = AUTHZ_ACCESS_REPLY {
            ResultListLength: 1,
            GrantedAccessMask: &raw mut recht,
            SaclEvaluationResults: ptr::null_mut(),
            Error: &raw mut fehler,
        };
        // SAFETY: the context is valid; the request asks for no object types, so the reply holds exactly 1 result, and its
        // two arrays are 1 value each (`recht`, `fehler`), living for the call; `sd` is a whole self-relative descriptor
        // (from the system, copied with its length) in aligned memory and lives for the call; no audit event, no further
        // descriptors, no result handle. The result is checked.
        let ok = unsafe {
            AuthzAccessCheck(
                0,
                self.kontext.0,
                &raw const anfrage,
                ptr::null_mut(),
                sd.as_ptr().cast_mut().cast(),
                ptr::null(),
                0,
                &raw mut antwort,
                ptr::null_mut(),
            )
        } != 0;
        if !ok {
            return Err(letzter());
        }
        Ok((recht, fehler))
    }

    /// The descriptor that a new folder (`ordner`) or file would get in the folder of `eltern` (self-relative, aligned), as the
    /// system builds it (`CreatePrivateObjectSecurityEx` with the rules of inheritance and the mapping of files), without a
    /// descriptor of its own and with the token of this process for owner and group.
    fn kind(&self, eltern: &[u32], ordner: bool) -> Result<Vec<u32>, Fehler> {
        let mut neu: PSECURITY_DESCRIPTOR = ptr::null_mut();
        let abbildung = DATEI_ABBILDUNG;
        // SAFETY: `eltern` is a whole self-relative descriptor in aligned memory and lives for the call; no creator descriptor
        // and no object type; `self.token` has TOKEN_QUERY ("must have TOKEN_QUERY access"); the mapping lives for the call;
        // `neu` receives a descriptor of the system that is copied and freed below with DestroyPrivateObjectSecurity. The
        // result is checked before `neu` is read.
        let ok = unsafe {
            CreatePrivateObjectSecurityEx(
                eltern.as_ptr().cast_mut().cast(),
                ptr::null_mut(),
                &raw mut neu,
                ptr::null(),
                i32::from(ordner),
                SEF_DACL_AUTO_INHERIT | SEF_AVOID_OWNER_CHECK | SEF_AVOID_PRIVILEGE_CHECK,
                self.token.as_raw_handle().cast(),
                &raw const abbildung,
            )
        } != 0;
        if !ok {
            return Err(letzter());
        }
        if neu.is_null() {
            return Err(Fehler::Offen);
        }
        // SAFETY: `neu` is the self-relative descriptor of the call above ("receives a pointer to the newly allocated
        // self-relative security descriptor"); its length covers it whole, the copy reads exactly that many bytes, and it is
        // freed once afterwards.
        let kopie = unsafe {
            let n = GetSecurityDescriptorLength(neu) as usize;
            let kopie = std::slice::from_raw_parts(neu.cast::<u8>(), n).to_vec();
            DestroyPrivateObjectSecurity(&raw const neu);
            kopie
        };
        Ok(ausgerichtet(&kopie))
    }
}

/// Owner, group and access list of the open handle `griff` (`READ_CONTROL`), as an aligned copy of its self-relative
/// descriptor, for the access check of the system.
fn beschreibung_ganz(griff: &File) -> Result<Vec<u32>, Fehler> {
    let mut sd: PSECURITY_DESCRIPTOR = ptr::null_mut();
    // SAFETY: valid handle with READ_CONTROL; only the descriptor is asked for, into `sd`, which the system allocates and which
    // is freed below with LocalFree after its bytes are copied. The result is checked before `sd` is read.
    let rc = unsafe {
        GetSecurityInfo(
            roh(griff),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | GROUP_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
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
    // SAFETY: `sd` is the valid self-relative descriptor of the call above; its length covers it whole, the copy reads exactly
    // that many bytes, and the descriptor is freed once afterwards.
    let kopie = unsafe {
        let n = GetSecurityDescriptorLength(sd) as usize;
        let kopie = std::slice::from_raw_parts(sd.cast::<u8>(), n).to_vec();
        LocalFree(sd);
        kopie
    };
    Ok(ausgerichtet(&kopie))
}

/// Step 6d on a folder of [`freigabe::Wer::Geprueft`]: whether the app container of `pruefer` gets every right of the entry of
/// `s` ([`freigabe::reicht`]) on the open folder `griff`, and for a program folder ([`freigabe::Schritt::kinder_pruefen`]) also
/// on a new folder and a new file in it. Nothing is written.
fn container_darf(pruefer: &Pruefer, griff: &File, s: &freigabe::Schritt) -> Result<bool, Fehler> {
    beschreibung_darf(pruefer, beschreibung_ganz(griff)?, s)
}

/// As [`container_darf`], on the descriptor `sd` of the folder (self-relative, aligned). A denying entry for the container
/// in the list of the folder ([`freigabe::verbot_fuer_container`]) refuses it before the access check, whatever that check
/// grants (decision of the orchestrator, 13.12.2026); a new file and a new folder take their denials from that list.
fn beschreibung_darf(
    pruefer: &Pruefer,
    sd: Vec<u32>,
    s: &freigabe::Schritt,
) -> Result<bool, Fehler> {
    let bytes: Vec<u8> = sd.iter().flat_map(|w| w.to_ne_bytes()).collect();
    // without a container (never so for step 6d) every list counts as a denial: refused (fail closed)
    let verbot = liste::beschreibung_lesen(&bytes)?.liste.is_some_and(|l| {
        pruefer
            .container
            .as_ref()
            .is_none_or(|(c, f)| freigabe::verbot_fuer_container(&l, c, f))
    });
    if verbot {
        return Ok(false);
    }
    let mut beschreibungen = Vec::with_capacity(3);
    if s.kinder_pruefen() {
        beschreibungen.push(pruefer.kind(&sd, true)?);
        beschreibungen.push(pruefer.kind(&sd, false)?);
    }
    beschreibungen.push(sd);
    for b in &beschreibungen {
        if !freigabe::reicht(pruefer.gewaehrt(b, s.f.maske)?, s.f) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// [`crate::schreibbar`]: whether the entry `pfad` is writable for the person `konto` or for the person in its app container
/// `container` (contract export-tor, 13.4, build note for Windows). Outside a container both contexts of [`Pruefer`] are asked,
/// in a container only the own token; each with `MAXIMUM_ALLOWED`, then cut to [`schreibrecht::maske`]. In a container a folder
/// whose list the token may not read is judged by [`proben`]. A denial for the package
/// part in the list ([`freigabe::verbot_fuer_container`]) counts as writable: the system does not enforce it beside a grant.
pub(crate) fn schreibbar(
    pfad: &Path,
    konto: &Sid,
    container: Option<&Sid>,
    oben: bool,
) -> Result<bool, Fehler> {
    if eigene_sid()? != *konto {
        return Ok(true);
    }
    let Some(container) = container else {
        return Ok(true);
    };
    let art = if std::fs::metadata(pfad).map_err(|e| io(&e))?.is_dir() {
        Art::Ordner
    } else {
        Art::Datei
    };
    let griff = match folgend_oeffnen(pfad, art, READ_CONTROL) {
        Ok(g) => g,
        // a folder above the hook folder, which an app container may not read (the capability holds only `(RA,S)` there)
        Err(Fehler::Os(5)) if art == Art::Ordner && im_container()? => {
            return proben(pfad, oben);
        }
        Err(e) => return Err(e),
    };
    let sd = beschreibung_ganz(&griff)?;
    let faehigkeit = faehigkeit_sid(crate::FAEHIGKEIT)?;
    let bytes: Vec<u8> = sd.iter().flat_map(|w| w.to_ne_bytes()).collect();
    // no list (a null list) grants everyone everything
    if liste::beschreibung_lesen(&bytes)?
        .liste
        .is_none_or(|l| freigabe::verbot_fuer_container(&l, container, &faehigkeit))
    {
        return Ok(true);
    }
    let pruefer = if im_container()? {
        vec![Pruefer::ohne_container()?]
    } else {
        vec![
            Pruefer::ohne_container()?,
            Pruefer::neu(container, &faehigkeit)?,
        ]
    };
    for p in &pruefer {
        let (recht, fehler) = p.antwort(&sd, schreibrecht::HOECHSTES)?;
        // every code of the reply but 0 and ERROR_ACCESS_DENIED is an error: writable for the caller (fail closed)
        if schreibrecht::urteil(recht, fehler, oben).map_err(os)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// [`schreibbar`] in an app container for a folder whose list it may not read: the system judges the token of this process
/// itself (contract export-tor, 13.4, build note for Windows, "Im Hook"). First one open of `pfad` with
/// [`schreibrecht::ZUSATZ`] alone, the addition `CreateFileW` asks for with every open; then one open per right of
/// [`schreibrecht::einzelrechte`], each with exactly that one right and the addition. A refusal of a probe speaks of its right
/// only where the addition alone is granted; a refused first open is writable ([`schreibrecht::urteil_proben`]). Each open
/// shares reading, writing and deleting with everyone, follows links, never deletes on close, reads and writes nothing, and
/// its handle closes at once. A right on its own changes nothing: even an open with `DELETE` only marks the right, and with
/// full sharing it keeps no other opener out that shares as well. An error code but `ERROR_ACCESS_DENIED` is an error, writable
/// for the caller.
fn proben(pfad: &Path, oben: bool) -> Result<bool, Fehler> {
    let oeffnen = |recht: u32| {
        OpenOptions::new()
            .access_mode(recht | schreibrecht::ZUSATZ)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .security_qos_flags(SECURITY_IDENTIFICATION)
            .open(pfad)
            .map(drop)
            .map_err(|e| e.raw_os_error().map_or(0, i32::cast_unsigned))
    };
    let grund = oeffnen(0);
    let ergebnisse: Vec<Result<(), u32>> = schreibrecht::einzelrechte(oben)
        .into_iter()
        .map(oeffnen)
        .collect();
    schreibrecht::urteil_proben(grund, &ergebnisse).map_err(os)
}

// The addition of a probe is what `CreateFileW` adds to every open.
const _: () = assert!(schreibrecht::ZUSATZ == SYNCHRONIZE | FILE_READ_ATTRIBUTES);

pub(crate) fn installer_freigaben(setzen: bool) -> Result<(), Fehler> {
    let faehigkeit = faehigkeit_sid(crate::FAEHIGKEIT)?;
    let ordner = installer_ordner()?;
    // every folder is opened with WRITE_DAC before the first change
    let griffe = ordner
        .iter()
        .map(|p| kanonisch_oeffnen(Path::new(p), Art::Ordner, READ_CONTROL | WRITE_DAC))
        .collect::<Result<Vec<_>, _>>()?;
    for g in &griffe {
        eine_freigabe(g, &faehigkeit, freigabe::ELTERN, setzen)?;
    }
    Ok(())
}

pub(crate) fn wurzel_eltern(wurzeln: &[&str], profil: &str) -> Result<Vec<(String, bool)>, Fehler> {
    let faehigkeit = faehigkeit_sid(crate::FAEHIGKEIT)?;
    let ordner = freigabe::wurzel_eltern(wurzeln, &installer_ordner()?, profil)?;
    // every folder is opened with WRITE_DAC before the first change: a missing right changes nothing
    let griffe = ordner
        .iter()
        .map(|p| kanonisch_oeffnen(Path::new(p), Art::Ordner, READ_CONTROL | WRITE_DAC))
        .collect::<Result<Vec<_>, _>>()?;
    let mut aus = Vec::with_capacity(ordner.len());
    for (p, g) in ordner.into_iter().zip(&griffe) {
        let stand = sicherheit(roh(g), SE_FILE_OBJECT)?
            .liste
            .is_some_and(|l| freigabe::steht(&l, &faehigkeit, freigabe::ELTERN));
        if !stand {
            eine_freigabe(g, &faehigkeit, freigabe::ELTERN, true)?;
        }
        aus.push((p, !stand));
    }
    Ok(aus)
}

// ---- Lock of the window grant per session -----------------------------------------------------------------------------------

/// The lock of the window grant, owned by the thread that took it. Dropping it releases the mutex and closes the handle, also
/// on every error after it was taken. Not `Send`: only the owning thread can release a mutex.
struct Sperre {
    h: OwnedHandle,
    _faden: std::marker::PhantomData<*const ()>,
}

impl Drop for Sperre {
    fn drop(&mut self) {
        // SAFETY: `h` is our valid mutex handle, and this thread owns the mutex once (a wait of `sperre_nehmen` returned
        // WAIT_OBJECT_0 or WAIT_ABANDONED on it); the value is not `Send`, so it drops in that thread: "The ReleaseMutex function
        // fails if the calling thread does not own the mutex object" and "to release its ownership, the thread must call
        // ReleaseMutex one time for each time that it obtained ownership" (ReleaseMutex, learn.microsoft.com). A failure leaves
        // the mutex owned until this thread ends; the handle closes after this body in either case.
        unsafe { ReleaseMutex(self.h.as_raw_handle().cast()) };
    }
}

/// The ID of the Remote Desktop Services session of this process.
fn sitzung() -> Result<u32, Fehler> {
    let mut id = 0_u32;
    // SAFETY: the ID of this process, for which this process holds every right, and an out value that lives for the call:
    // "Use the GetCurrentProcessId function to retrieve the process identifier for the current process" and "Callers must hold
    // the PROCESS_QUERY_INFORMATION access right for the specified process" (ProcessIdToSessionId, learn.microsoft.com).
    if unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &raw mut id) } == 0 {
        return Err(letzter());
    }
    Ok(id)
}

/// Makes or opens the mutex of this session ([`sperre::name`]) and waits for it at most `frist`. A new mutex gets the descriptor
/// of [`sperre::beschreibung`]; the object found under the name, new or old, must pass [`sperre::pruefen`] before the wait. A
/// mutex whose last owner ended without releasing it (`WAIT_ABANDONED`) counts as taken: the cycle of the caller reads, writes
/// and reads back the lists anyway.
///
/// # Errors
/// [`Fehler::Fremd`] for a squatter (another owner; access denied to the object; an object of another type under the name);
/// [`Fehler::Offen`] for a list beyond the own user and `SYSTEM`; [`Fehler::Frist`] when the limit passes; [`Fehler::Os`].
fn sperre_nehmen(frist: Duration) -> Result<Sperre, Fehler> {
    let eigen = eigene_sid()?;
    let name = breit(&sperre::name(sitzung()?))?;
    let mut sd = ausgerichtet(&sperre::beschreibung(&eigen));
    let attribute = SECURITY_ATTRIBUTES {
        nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>()).unwrap_or(0),
        lpSecurityDescriptor: sd.as_mut_ptr().cast(),
        bInheritHandle: 0,
    };
    // SAFETY: `name` ends with NUL; `attribute` and the DWORD-aligned descriptor it points to live for the call; no initial
    // ownership. "If lpName matches the name of an existing named mutex object, this function requests the MUTEX_ALL_ACCESS
    // access right. [...] its security-descriptor member is ignored" and "If the function fails, the return value is NULL"
    // (CreateMutexW, learn.microsoft.com). The handle goes into an OwnedHandle at once.
    let h = unsafe { CreateMutexW(&raw const attribute, 0, name.as_ptr()) };
    // SAFETY: no preconditions; read before any other call of this thread.
    let code = unsafe { GetLastError() };
    let griff = besitzen(h).ok_or_else(|| sperre::anlegen_fehler(code))?;
    let roh_griff: HANDLE = griff.as_raw_handle().cast();
    // the object under the name, new or found, is checked before the wait: a squatter never stands for our lock
    sperre::pruefen(&sicherheit(roh_griff, SE_KERNEL_OBJECT)?, &eigen)?;
    // SAFETY: our valid mutex handle with MUTEX_ALL_ACCESS, which holds SYNCHRONIZE, open for the whole wait; the limit is at
    // least 1 ms and never INFINITE. "WAIT_ABANDONED [...] Ownership of the mutex object is granted to the calling thread"
    // (WaitForSingleObject, learn.microsoft.com).
    let w = unsafe { WaitForSingleObject(roh_griff, zeit::millis(frist)) };
    match w {
        WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(Sperre {
            h: griff,
            _faden: std::marker::PhantomData,
        }),
        WAIT_TIMEOUT => Err(Fehler::Frist),
        _ => Err(letzter()),
    }
}

// ---- Window station and desktop ----------------------------------------------------------------------------------------------

/// A window station or a desktop of this session, opened by its name. It is closed with its own call (`CloseWindowStation`,
/// `CloseDesktop`), not with `CloseHandle`.
struct Fensterobjekt {
    h: HANDLE,
    station: bool,
}

impl Drop for Fensterobjekt {
    fn drop(&mut self) {
        // SAFETY: `h` came from OpenWindowStationW or OpenDesktopW and is closed once, here: "After you are done with the handle,
        // you must call CloseWindowStation to free the handle" (OpenWindowStationW) and "When you are finished using the handle,
        // call the CloseDesktop function to close it" (OpenDesktopW, learn.microsoft.com). It is never the handle of
        // GetProcessWindowStation or GetThreadDesktop, which must not be closed. A failure leaves only the handle open.
        unsafe {
            if self.station {
                CloseWindowStation(self.h);
            } else {
                CloseDesktop(self.h);
            }
        }
    }
}

/// The name of the window station or desktop `h` (`UOI_NAME`), without its closing NUL.
fn objekt_name(h: HANDLE) -> Result<Vec<u16>, Fehler> {
    let mut puffer = vec![0_u16; 256];
    for _ in 0..2 {
        let groesse = u32::try_from(puffer.len() * 2).map_err(|_| Fehler::Form)?;
        let mut noetig = 0_u32;
        // SAFETY: `h` is a valid window station or desktop handle; `puffer` holds `groesse` bytes and lives for the call, as does
        // `noetig`: "If this variable's value is greater than the value of the nLength parameter when the function returns, the
        // function returns FALSE, and none of the information is copied to the pvInfo buffer" (GetUserObjectInformationW,
        // learn.microsoft.com).
        let ok = unsafe {
            GetUserObjectInformationW(
                h,
                UOI_NAME,
                puffer.as_mut_ptr().cast(),
                groesse,
                &raw mut noetig,
            )
        } != 0;
        if ok {
            let n = puffer.iter().position(|&z| z == 0).unwrap_or(puffer.len());
            if n == 0 || n == puffer.len() {
                return Err(Fehler::Form);
            }
            puffer.truncate(n);
            return Ok(puffer);
        }
        if noetig <= groesse {
            return Err(letzter());
        }
        puffer = vec![0_u16; (noetig as usize).div_ceil(2)];
    }
    Err(os(ERROR_INSUFFICIENT_BUFFER))
}

/// Whether the handles `a` and `b` name the same kernel object. A failure of the call counts as two objects.
fn dasselbe_objekt(a: HANDLE, b: HANDLE) -> bool {
    // SAFETY: two valid handles of this process, only compared, never closed or kept: "Compares two object handles to determine
    // if they refer to the same underlying kernel object" and "without imposing a requirement that specific access rights be
    // granted to either handle in order to perform the comparison" (CompareObjectHandles, learn.microsoft.com). "TRUE if the
    // same, otherwise FALSE": FALSE, also of an error, is read as different objects.
    unsafe { CompareObjectHandles(a, b) != 0 }
}

/// Window station of this process and desktop of the calling thread, each opened by its name with `READ_CONTROL` and
/// `WRITE_DAC`, in this order. A name can stand for another object of the same name (a station of another session, a desktop
/// of another station); so each new handle must name the same object as the handle of `GetProcessWindowStation` or
/// `GetThreadDesktop`, else the result is [`Fehler::Zurueckgelesen`], before any list changes.
fn fensterobjekte_oeffnen() -> Result<[Fensterobjekt; 2], Fehler> {
    // SAFETY: no argument; "Do not close the handle returned by this function" (GetProcessWindowStation, learn.microsoft.com):
    // the handle is only read here, never owned.
    let eigene_station = unsafe { GetProcessWindowStation() };
    if eigene_station.is_null() {
        return Err(letzter());
    }
    let mut name = objekt_name(eigene_station)?;
    name.push(0);
    // SAFETY: `name` ends with NUL; not inherited; "This window station must belong to the current session"
    // (OpenWindowStationW, learn.microsoft.com): it is the station of this process. The handle goes into a Fensterobjekt at once.
    let h = unsafe { OpenWindowStationW(name.as_ptr(), 0, READ_CONTROL | WRITE_DAC) };
    if h.is_null() {
        return Err(letzter());
    }
    let station = Fensterobjekt { h, station: true };
    if !dasselbe_objekt(station.h, eigene_station) {
        return Err(Fehler::Zurueckgelesen);
    }
    // SAFETY: plain value; "You do not need to call the CloseDesktop function to close the returned handle" (GetThreadDesktop,
    // learn.microsoft.com): the handle is only read here, never owned.
    let eigener_desktop = unsafe { GetThreadDesktop(GetCurrentThreadId()) };
    if eigener_desktop.is_null() {
        return Err(letzter());
    }
    let mut name = objekt_name(eigener_desktop)?;
    name.push(0);
    // "If the dwDesiredAccess parameter specifies the READ_CONTROL, WRITE_DAC, or WRITE_OWNER standard access rights, you must
    // also request the DESKTOP_READOBJECTS and DESKTOP_WRITEOBJECTS access rights." (OpenDesktopW, learn.microsoft.com)
    let zugriff = READ_CONTROL | WRITE_DAC | DESKTOP_READOBJECTS | DESKTOP_WRITEOBJECTS;
    // SAFETY: `name` ends with NUL; no flags; not inherited; "This desktop must belong to the current window station"
    // (OpenDesktopW, learn.microsoft.com): it is the desktop of this thread, which lies on the station of this process. The
    // handle goes into a Fensterobjekt at once.
    let h = unsafe { OpenDesktopW(name.as_ptr(), 0, 0, zugriff) };
    if h.is_null() {
        return Err(letzter());
    }
    let desktop = Fensterobjekt { h, station: false };
    if !dasselbe_objekt(desktop.h, eigener_desktop) {
        return Err(Fehler::Zurueckgelesen);
    }
    Ok([station, desktop])
}

/// Sets (`setzen`) or removes the grant [`freigabe::FENSTER`] of `sid` on the window station or desktop `h` and reads the list
/// back: it must be exactly the list written, with the same protection.
fn fenster_eine(h: HANDLE, sid: &Sid, setzen: bool) -> Result<(), Fehler> {
    let f = freigabe::FENSTER;
    let vorher = sicherheit(h, SE_WINDOW_OBJECT)?;
    let liste = vorher.liste.as_ref().ok_or(Fehler::Offen)?;
    let neu = if setzen {
        freigabe::setzen(liste, sid, f)?
    } else {
        freigabe::entfernen(liste, sid, f)
    };
    let Some(neu) = neu else {
        return Ok(());
    };
    let mut sd = ausgerichtet(&liste::listen_beschreibung(&neu, vorher.steuerung));
    let was = DACL_SECURITY_INFORMATION;
    // SAFETY: valid handle with WRITE_DAC; `was` and a whole self-relative descriptor in DWORD-aligned memory live for the call:
    // "The handle specified by hObj must have WRITE_DAC access" and "This buffer must be aligned on a 4-byte boundary"
    // (SetUserObjectSecurity, learn.microsoft.com).
    if unsafe { SetUserObjectSecurity(h, &raw const was, sd.as_mut_ptr().cast()) } == 0 {
        return Err(letzter());
    }
    let nachher = sicherheit(h, SE_WINDOW_OBJECT)?;
    match nachher.liste {
        Some(l)
            if nachher.geschuetzt() == vorher.geschuetzt()
                && freigabe::wie_geschrieben(&neu, &l)
                && freigabe::hat(&l, sid, f) == setzen =>
        {
            Ok(())
        }
        _ => Err(Fehler::Zurueckgelesen),
    }
}

pub(crate) fn fensterfreigabe(sid: &Sid, setzen: bool) -> Result<(), Fehler> {
    if !sid.ist_appcontainer() {
        return Err(Fehler::Form);
    }
    // the lock of the session comes first: without it no list is read or written (fail closed)
    let _sperre = sperre_nehmen(sperre::FRIST)?;
    // both objects are opened with WRITE_DAC, and checked to be the objects of this process and thread, before the first list
    // changes
    let objekte = fensterobjekte_oeffnen()?;
    for o in &objekte {
        // a writer outside the lock (not a run of winsys) may write the same list between our read and our read-back: read
        // anew and write again
        freigabe::wiederholt(freigabe::FENSTER_VERSUCHE, || {
            fenster_eine(o.h, sid, setzen)
        })?;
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

/// Makes the job, checks its limits, puts the suspended process `prozess` with the id `pid` into it and lets its thread go on.
fn einrichten(prozess: BorrowedHandle<'_>, pid: u32) -> Result<OwnedHandle, Fehler> {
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
    let p: HANDLE = prozess.as_raw_handle().cast();
    // SAFETY: valid job and process handle (that of `Child` and that of `CreateProcessW` have PROCESS_ALL_ACCESS).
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
    let faden = einziger_faden(pid)?;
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
    match einrichten(kind.as_handle(), kind.id()) {
        Ok(job) => Ok(HilfsJob { kind, _job: job }),
        Err(e) => {
            // the process never ran: it is ended before its thread goes on
            let _ = kind.kill();
            let _ = kind.wait();
            Err(e)
        }
    }
}

/// A process with a channel in a job of its own ([`crate::im_job_starten_mit_kanal`]); dropping it ends every process of the job.
#[derive(Debug)]
pub struct KanalJob {
    prozess: OwnedHandle,
    pid: u32,
    _job: OwnedHandle,
}

impl KanalJob {
    /// The id of the process.
    #[must_use]
    pub fn id(&self) -> u32 {
        self.pid
    }

    /// Waits without a limit for the end of the process and gives its exit code; `None` when the system gives none.
    pub fn warten(&mut self) -> Option<i32> {
        prozess_warten(&self.prozess, INFINITE)
    }

    /// Ends the process (best effort).
    pub fn beenden(&mut self) {
        prozess_beenden(&self.prozess);
    }
}

/// Waits at most `ms` milliseconds for the end of `prozess` and gives its exit code.
fn prozess_warten(prozess: &OwnedHandle, ms: u32) -> Option<i32> {
    let p: HANDLE = prozess.as_raw_handle().cast();
    // SAFETY: valid process handle with SYNCHRONIZE (that of `CreateProcessW`).
    if unsafe { WaitForSingleObject(p, ms) } != WAIT_OBJECT_0 {
        return None;
    }
    let mut code: u32 = 0;
    // SAFETY: valid process handle; `code` lives for the call.
    (unsafe { GetExitCodeProcess(p, &raw mut code) } != 0).then(|| code.cast_signed())
}

/// Ends `prozess` with the exit code 1 (best effort); a process that ended already stays as it is.
fn prozess_beenden(prozess: &OwnedHandle) {
    // SAFETY: valid process handle with PROCESS_TERMINATE (that of `CreateProcessW`).
    unsafe { TerminateProcess(prozess.as_raw_handle().cast(), 1) };
}

/// The standard handle `nummer` of this process as a new handle that a child may inherit, as `std` does it for an inherited standard
/// handle; `None` when this process has none. The handle of this process itself stays as it is.
fn standardgriff(nummer: STD_HANDLE) -> Result<Option<OwnedHandle>, Fehler> {
    // SAFETY: the call reads the parameters of this process and takes a fixed constant.
    let h = unsafe { GetStdHandle(nummer) };
    if h.is_null() || h == INVALID_HANDLE_VALUE {
        return Ok(None);
    }
    let mut neu: HANDLE = ptr::null_mut();
    // SAFETY: the pseudo handle of this process needs no closing; `h` is a standard handle of this process (a stale value makes the call
    // fail, it touches nothing); `neu` lives for the call and goes into an OwnedHandle at once.
    let ok = unsafe {
        DuplicateHandle(
            GetCurrentProcess(),
            h,
            GetCurrentProcess(),
            &raw mut neu,
            0,
            1,
            DUPLICATE_SAME_ACCESS,
        )
    } != 0;
    if !ok {
        return Err(letzter());
    }
    besitzen(neu).map(Some).ok_or(Fehler::Os(0))
}

/// Lets a child inherit the own handle `g`.
fn vererbbar(g: &OwnedHandle) -> Result<(), Fehler> {
    // SAFETY: an own open handle; only its flag of inheritance changes.
    let ok = unsafe {
        SetHandleInformation(
            g.as_raw_handle().cast(),
            HANDLE_FLAG_INHERIT,
            HANDLE_FLAG_INHERIT,
        )
    } != 0;
    if ok { Ok(()) } else { Err(letzter()) }
}

/// The value of the handle `g`.
fn griffwert(g: &OwnedHandle) -> usize {
    g.as_raw_handle().expose_provenance()
}

/// A list of attributes for `CreateProcessW` with the one entry `PROC_THREAD_ATTRIBUTE_HANDLE_LIST`. It holds the array of the handles
/// itself, because the system keeps only its address.
struct Griffliste {
    liste: Vec<u64>,
    griffe: Vec<HANDLE>,
}

impl Griffliste {
    fn neu(griffe: &[usize]) -> Result<Self, Fehler> {
        let griffe: Vec<HANDLE> = griffe
            .iter()
            .map(|g| ptr::with_exposed_provenance_mut(*g))
            .collect();
        let mut groesse: usize = 0;
        // SAFETY: the first call with a null list only asks for the size (it fails with `ERROR_INSUFFICIENT_BUFFER`).
        unsafe { InitializeProcThreadAttributeList(ptr::null_mut(), 1, 0, &raw mut groesse) };
        let mut liste = vec![0_u64; groesse.div_ceil(8).max(1)];
        // SAFETY: `liste` has at least `groesse` bytes, aligned to 8; it moves into the value below, its memory stays where it is.
        if unsafe {
            InitializeProcThreadAttributeList(liste.as_mut_ptr().cast(), 1, 0, &raw mut groesse)
        } == 0
        {
            return Err(letzter());
        }
        // from here on the drop deletes the list
        let mut selbst = Self { liste, griffe };
        // SAFETY: the list is initialised for one attribute, this is it; `griffe` is an array of `HANDLE` of exactly the given size
        // whose memory lives as long as the list.
        let gesetzt = unsafe {
            UpdateProcThreadAttribute(
                selbst.liste.as_mut_ptr().cast(),
                0,
                PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
                selbst.griffe.as_ptr().cast(),
                size_of_val(selbst.griffe.as_slice()),
                ptr::null_mut(),
                ptr::null(),
            )
        };
        if gesetzt == 0 {
            return Err(letzter());
        }
        Ok(selbst)
    }
}

impl Drop for Griffliste {
    fn drop(&mut self) {
        // SAFETY: the list was initialised in `neu` and is deleted once.
        unsafe { DeleteProcThreadAttributeList(self.liste.as_mut_ptr().cast()) };
    }
}

pub(crate) fn im_job_starten_mit_kanal(
    argv: &[String],
    ordner: &Path,
    umgebung: &[(String, String)],
    variable: &str,
    wert: &[u8],
) -> Result<KanalJob, Fehler> {
    use std::io::Write;
    let mut zeile = befehl::befehlszeile(argv)?;
    let programm = breit(argv.first().ok_or(Fehler::Form)?)?;
    let ordner = breit_pfad(ordner)?;
    // both ends come without inheritance (`CreatePipe` without security attributes); the write end never leaves this function
    let (lesen, mut schreiben) = std::io::pipe().map_err(|e| io(&e))?;
    schreiben.write_all(wert).map_err(|e| io(&e))?;
    drop(schreiben);
    let lesen = OwnedHandle::from(lesen);
    let mut umgebung = umgebung.to_vec();
    umgebung.push((variable.to_owned(), griffwert(&lesen).to_string()));
    let block = befehl::umgebungsblock(&umgebung)?;
    let standard = [
        standardgriff(STD_INPUT_HANDLE)?,
        standardgriff(STD_OUTPUT_HANDLE)?,
        standardgriff(STD_ERROR_HANDLE)?,
    ];
    let werte = standard.each_ref().map(|g| g.as_ref().map(griffwert));
    let mut liste = Griffliste::neu(&befehl::griffliste(griffwert(&lesen), werte))?;
    // SAFETY: STARTUPINFOEXW is plain data; all zero is valid (null pointers, no flags); `cb` and the rest follow.
    let mut start: STARTUPINFOEXW = unsafe { std::mem::zeroed() };
    start.StartupInfo.cb = u32::try_from(size_of::<STARTUPINFOEXW>()).unwrap_or(0);
    start.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
    let [ein, aus, fehler] = werte.map(|w| ptr::with_exposed_provenance_mut(w.unwrap_or(0)));
    start.StartupInfo.hStdInput = ein;
    start.StartupInfo.hStdOutput = aus;
    start.StartupInfo.hStdError = fehler;
    start.lpAttributeList = liste.liste.as_mut_ptr().cast();
    // SAFETY: PROCESS_INFORMATION is plain data that the call fills.
    let mut info: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
    // the read end may be inherited from here to the end of this function, and only a process with a list that names it, or one
    // another thread starts right now without a list, gets it; this program starts no process at the same time
    vererbbar(&lesen)?;
    // SAFETY: `programm`, `ordner` and `zeile` end with NUL and `zeile` is writable; `block` is a Unicode environment block with its two
    // closing NUL; `start` is a STARTUPINFOEXW with its size, and its list, the handles of the list and the standard handles live
    // until after the call; the child inherits only the handles of the list; `info` lives for the call.
    let ok = unsafe {
        CreateProcessW(
            programm.as_ptr(),
            zeile.as_mut_ptr(),
            ptr::null(),
            ptr::null(),
            1,
            CREATE_SUSPENDED | CREATE_UNICODE_ENVIRONMENT | EXTENDED_STARTUPINFO_PRESENT,
            block.as_ptr().cast(),
            ordner.as_ptr(),
            (&raw const start).cast::<STARTUPINFOW>(),
            &raw mut info,
        )
    } != 0;
    let grund = letzter();
    // the own copies close at once, whether or not the process came to be
    drop(lesen);
    drop(liste);
    drop(standard);
    if !ok {
        return Err(grund);
    }
    let faden = besitzen(info.hThread);
    let prozess = besitzen(info.hProcess).ok_or(Fehler::Os(0))?;
    drop(faden);
    match einrichten(prozess.as_handle(), info.dwProcessId) {
        Ok(job) => Ok(KanalJob {
            prozess,
            pid: info.dwProcessId,
            _job: job,
        }),
        Err(e) => {
            // the process never ran: it is ended before its thread goes on
            prozess_beenden(&prozess);
            let _ = prozess_warten(&prozess, 5000);
            Err(e)
        }
    }
}

// ---- Core image (contract windows-einschluss, point "Kernabbild unter Windows") --------------------------------------------

/// `WerAddExcludedApplication` of `wer.dll`: the name of the program and whether for all users (`HRESULT`, 0 or more is success).
type WerAusschluss = unsafe extern "system" fn(*const u16, i32) -> i32;

/// The file name of the own program (such as `modellweg.exe`); `None` when it cannot be read or is no UTF-8.
fn eigener_dateiname() -> Option<String> {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().and_then(|n| n.to_str()).map(str::to_owned))
}

/// `WerAddExcludedApplication(<file name of the own program>, FALSE)` (the key of the person, no administrator); `false` when the
/// name, the library, the function or the call fails. `wer.dll` and its dependencies come from `System32` only.
pub(crate) fn wer_ausschliessen() -> bool {
    let Some(name) = eigener_dateiname().and_then(|n| breit(&n).ok()) else {
        return false;
    };
    let Ok(bibliothek) = breit("wer.dll") else {
        return false;
    };
    // SAFETY: `bibliothek` ends with NUL and lives for the call; `LOAD_LIBRARY_SEARCH_SYSTEM32` loads `wer.dll` and its dependencies
    // from `System32` only; no file handle is given.
    let modul = unsafe {
        LoadLibraryExW(
            bibliothek.as_ptr(),
            ptr::null_mut(),
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        )
    };
    if modul.is_null() {
        return false;
    }
    // SAFETY: `modul` is the library loaded above; the name of the export is a text with NUL that lives for the call.
    let adresse = unsafe { GetProcAddress(modul, c"WerAddExcludedApplication".as_ptr().cast()) };
    let ok = adresse.is_some_and(|f| {
        // SAFETY: the export `WerAddExcludedApplication` has the signature of `wer.h`, `HRESULT (PCWSTR, BOOL)`; it is called once
        // while the library is loaded, with `name` ending with NUL and living for the call.
        unsafe {
            let aufruf =
                std::mem::transmute::<unsafe extern "system" fn() -> isize, WerAusschluss>(f);
            aufruf(name.as_ptr(), 0) >= 0
        }
    });
    // SAFETY: `modul` was loaded above and is freed once; no address of it is used after this line.
    unsafe { FreeLibrary(modul) };
    ok
}

/// The value `DumpCount` of `HKLM\...\LocalDumps\<file name of the own program>`: its type and at most 16 of its bytes, or the
/// Win32 error (a missing key or value is `ERROR_FILE_NOT_FOUND`; a name that cannot be read is `ERROR_FILE_NOT_FOUND` too).
/// Reading needs no administrator.
pub(crate) fn localdumps_lesen() -> Result<(u32, Vec<u8>), u32> {
    let programm = eigener_dateiname().ok_or(ERROR_FILE_NOT_FOUND)?;
    let unter =
        breit(&kernabbild::localdumps_schluessel(&programm)).map_err(|_| ERROR_FILE_NOT_FOUND)?;
    let wert = breit(kernabbild::DUMPCOUNT).map_err(|_| ERROR_FILE_NOT_FOUND)?;
    let mut typ: u32 = 0;
    let mut daten = [0_u8; 16];
    let mut laenge = u32::try_from(daten.len()).unwrap_or(0);
    // SAFETY: the predefined key `HKEY_LOCAL_MACHINE`; both texts end with NUL and live for the call; `daten` holds `laenge` bytes
    // and the out values live for the call.
    let rc = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            unter.as_ptr(),
            wert.as_ptr(),
            RRF_RT_ANY,
            &raw mut typ,
            daten.as_mut_ptr().cast(),
            &raw mut laenge,
        )
    };
    if rc != 0 {
        return Err(rc);
    }
    let n = usize::try_from(laenge).unwrap_or(0).min(daten.len());
    Ok((typ, daten[..n].to_vec()))
}

/// The value `TextScaleFactor` of `HKCU\Software\Microsoft\Accessibility` ([`crate::textgroesse`]): the setting "Make text
/// bigger" of the person, read with `RegGetValueW` as a `REG_DWORD` only. Nothing is written.
pub(crate) fn textgroesse() -> Result<u32, Fehler> {
    let unter = breit("Software\\Microsoft\\Accessibility")?;
    let wert = breit("TextScaleFactor")?;
    let mut zahl: u32 = 0;
    let mut laenge = u32::try_from(size_of::<u32>()).unwrap_or(0);
    // SAFETY: the predefined key `HKEY_CURRENT_USER`; both texts end with NUL and live for the call; `RRF_RT_REG_DWORD` lets
    // only a value of 4 bytes through, `zahl` holds `laenge` (4) bytes, and the out values live for the call.
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            unter.as_ptr(),
            wert.as_ptr(),
            RRF_RT_REG_DWORD,
            ptr::null_mut(),
            (&raw mut zahl).cast(),
            &raw mut laenge,
        )
    };
    if rc != 0 {
        return Err(Fehler::aus_win32(rc));
    }
    Ok(zahl)
}

// The type of the pure decision is the type of the system.
const _: () = assert!(kernabbild::REG_DWORD == REG_DWORD);

pub(crate) fn kernabbild_abschirmen() -> Result<(), Kernabbildfehler> {
    kernabbild::schritt(wer_ausschliessen(), localdumps_lesen)
}

// ---- Own entries with one reader (holder contract, section 2.2a, "Rechte der Modellliste") ----------------------------------

/// Makes the entry `pfad` new with the self-relative descriptor `bytes` given to the creation itself, never over an existing entry.
/// A file is returned open for reading and writing, a folder open for listing; both with `READ_CONTROL` and `DELETE`, neither
/// shares deletion. A folder that cannot be opened after its creation goes again by its path.
fn neu_mit_beschreibung(pfad: &Path, art: Art, bytes: &[u8]) -> Result<File, Fehler> {
    let name = breit_pfad(pfad)?;
    // The descriptor in DWORD-aligned memory, as the system reads it.
    let mut sd = ausgerichtet(bytes);
    let attribute = SECURITY_ATTRIBUTES {
        nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>()).unwrap_or(0),
        lpSecurityDescriptor: sd.as_mut_ptr().cast(),
        bInheritHandle: 0,
    };
    match art {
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
            Ok(File::from(besitzen(h).ok_or_else(letzter)?))
        }
        Art::Ordner => {
            // SAFETY: `name` ends with NUL; `attribute` and the descriptor it points to live for the call. The call fails on an
            // existing entry.
            if unsafe { CreateDirectoryW(name.as_ptr(), &raw const attribute) } == 0 {
                return Err(letzter());
            }
            OpenOptions::new()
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
                .map_err(|e| {
                    // The folder was made by this call and is empty; it goes by its path, the best that is left without a handle.
                    let _ = std::fs::remove_dir(pfad);
                    io(&e)
                })
        }
    }
}

pub(crate) fn eigen_anlegen_mit_leser(pfad: &Path, art: Art, leser: &Sid) -> Result<File, Fehler> {
    pfad::form(pfad)?;
    let eigen = eigene_sid()?;
    if *leser == eigen {
        return Err(Fehler::Form);
    }
    let datei = neu_mit_beschreibung(pfad, art, &leser::beschreibung(&eigen, leser, art))?;
    let geprueft = art_lesen(&datei)
        .and_then(|(attribute, platte)| liste::art_pruefen(attribute, platte, art))
        .and_then(|()| sicherheit(roh(&datei), SE_FILE_OBJECT))
        .and_then(|s| leser::genau(&s, &eigen, leser, art));
    if let Err(e) = geprueft {
        loeschen(&datei);
        return Err(e);
    }
    Ok(datei)
}

pub(crate) fn eigen_anlegen_mit_unterordnern(pfad: &Path, leser: &Sid) -> Result<File, Fehler> {
    pfad::form(pfad)?;
    let eigen = eigene_sid()?;
    if *leser == eigen {
        return Err(Fehler::Form);
    }
    let datei = neu_mit_beschreibung(
        pfad,
        Art::Ordner,
        &leser::beschreibung_mit_unterordnern(&eigen, leser),
    )?;
    let geprueft = art_lesen(&datei)
        .and_then(|(attribute, platte)| liste::art_pruefen(attribute, platte, Art::Ordner))
        .and_then(|()| sicherheit(roh(&datei), SE_FILE_OBJECT))
        .and_then(|s| leser::genau_mit_unterordnern(&s, &eigen, leser));
    if let Err(e) = geprueft {
        loeschen(&datei);
        return Err(e);
    }
    Ok(datei)
}

pub(crate) fn eigen_anlegen_mit_schreiber(pfad: &Path, leser: &Sid) -> Result<File, Fehler> {
    pfad::form(pfad)?;
    let eigen = eigene_sid()?;
    if *leser == eigen {
        return Err(Fehler::Form);
    }
    let datei = neu_mit_beschreibung(
        pfad,
        Art::Ordner,
        &leser::beschreibung_mit_schreiber(&eigen, leser),
    )?;
    let geprueft = art_lesen(&datei)
        .and_then(|(attribute, platte)| liste::art_pruefen(attribute, platte, Art::Ordner))
        .and_then(|()| sicherheit(roh(&datei), SE_FILE_OBJECT))
        .and_then(|s| leser::genau_mit_schreiber(&s, &eigen, leser));
    if let Err(e) = geprueft {
        loeschen(&datei);
        return Err(e);
    }
    Ok(datei)
}

pub(crate) fn eigen_oeffnen_mit_leser(
    pfad: &Path,
    art: Art,
    mit_inhalt: bool,
    leser: &Sid,
) -> Result<File, Fehler> {
    pfad::form(pfad)?;
    let eigen = eigene_sid()?;
    if *leser == eigen {
        return Err(Fehler::Form);
    }
    let zugriff = READ_CONTROL
        | FILE_READ_ATTRIBUTES
        | SYNCHRONIZE
        | haltend(art)
        | if mit_inhalt { FILE_GENERIC_READ } else { 0 };
    let datei = OpenOptions::new()
        .access_mode(zugriff)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .security_qos_flags(SECURITY_IDENTIFICATION)
        .open(pfad)
        .map_err(|e| io(&e))?;
    let (attribute, platte) = art_lesen(&datei)?;
    liste::art_pruefen(attribute, platte, art)?;
    match leser::genau(
        &sicherheit(roh(&datei), SE_FILE_OBJECT)?,
        &eigen,
        leser,
        art,
    ) {
        Ok(()) => Ok(datei),
        Err(Fehler::Zurueckgelesen) => Err(Fehler::Offen),
        Err(e) => Err(e),
    }
}

// ---- The reader of an entry of a service (holder contract, section 2.2a, "Rechte der Modellliste"; OPEN 30) -----------------------

pub(crate) fn fremd_oeffnen(pfad: &Path, art: Art, besitzer: &Sid) -> Result<File, Fehler> {
    pfad::form(pfad)?;
    let eigen = eigene_sid()?;
    let lesen = if art == Art::Datei {
        FILE_GENERIC_READ
    } else {
        0
    };
    // no reparse point at the name; reading and deletion shared, so the service may rename a new list over this name
    let datei = OpenOptions::new()
        .access_mode(READ_CONTROL | FILE_READ_ATTRIBUTES | SYNCHRONIZE | lesen)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .security_qos_flags(SECURITY_IDENTIFICATION)
        .open(pfad)
        .map_err(|e| io(&e))?;
    let (attribute, platte) = art_lesen(&datei)?;
    let s = sicherheit(roh(&datei), SE_FILE_OBJECT)?;
    fremd::pruefen(attribute, platte, &s, besitzer, &eigen, art)?;
    // after the checks of art and list: a device or a pipe has no volume name and keeps the answer of the art
    auf_windows_volume(&datei)?;
    Ok(datei)
}

pub(crate) fn fremd_lesen(pfad: &Path, besitzer: &Sid, hoechstens: u64) -> Result<Vec<u8>, Fehler> {
    let datei = fremd_oeffnen(pfad, Art::Datei, besitzer)?;
    fremd::begrenzt(datei, hoechstens, io)
}

// ---- Part D: the sign-in under Windows (contract 9, section 3d) ---------------------------------------------------------------
// The names of this block are written in full, so that the lists of names at the top of the module stay as they are.

/// `<profilordner>\AppData\Local`, never from `USERPROFILE` (decision of the orchestrator, 02.12.2026).
pub(crate) fn lokale_appdaten() -> Result<PathBuf, Fehler> {
    let profil = profilordner()?;
    let pfad = PathBuf::from(format!(
        "{}\\AppData\\Local",
        profil.to_str().ok_or(Fehler::Form)?
    ));
    pfad::form(&pfad)?;
    Ok(pfad)
}

/// Opens the entry `pfad` to delete it: no reparse point is followed; the handle may delete, read the attributes and the
/// descriptor and list a folder (`FILE_LIST_DIRECTORY`, for a file the same bit reads its data). It shares reading and writing,
/// never deletion, so the entry cannot be renamed while it is held.
fn loeschbar_oeffnen(pfad: &Path) -> Result<File, Fehler> {
    pfad::form(pfad)?;
    OpenOptions::new()
        .access_mode(
            DELETE | READ_CONTROL | FILE_READ_ATTRIBUTES | FILE_LIST_DIRECTORY | SYNCHRONIZE,
        )
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .security_qos_flags(SECURITY_IDENTIFICATION)
        .open(pfad)
        .map_err(|e| io(&e))
}

/// Marks the entry of the open handle for deletion: first with POSIX semantics and without regard to the read-only attribute (the
/// name goes at once), else as `FileDispositionInfo` (the entry goes when its last handle closes).
fn entfernen(datei: &File) -> Result<(), Fehler> {
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_DISPOSITION_FLAG_DELETE, FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE,
        FILE_DISPOSITION_FLAG_POSIX_SEMANTICS, FILE_DISPOSITION_INFO_EX, FileDispositionInfoEx,
    };
    let ex = FILE_DISPOSITION_INFO_EX {
        Flags: FILE_DISPOSITION_FLAG_DELETE
            | FILE_DISPOSITION_FLAG_POSIX_SEMANTICS
            | FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE,
    };
    // SAFETY: valid handle opened with DELETE; `ex` has the layout of FILE_DISPOSITION_INFO_EX, its size is passed, and it lives for
    // the call.
    let ok = unsafe {
        SetFileInformationByHandle(
            roh(datei),
            FileDispositionInfoEx,
            (&raw const ex).cast(),
            u32::try_from(size_of::<FILE_DISPOSITION_INFO_EX>()).unwrap_or(0),
        )
    } != 0;
    if ok {
        return Ok(());
    }
    let info = FILE_DISPOSITION_INFO { DeleteFile: true };
    // SAFETY: as above, with the layout of FILE_DISPOSITION_INFO.
    let ok = unsafe {
        SetFileInformationByHandle(
            roh(datei),
            FileDispositionInfo,
            (&raw const info).cast(),
            u32::try_from(size_of::<FILE_DISPOSITION_INFO>()).unwrap_or(0),
        )
    } != 0;
    if ok { Ok(()) } else { Err(letzter()) }
}

/// The names and attributes of the entries of the open folder `ordner`, read on its handle (`FileFullDirectoryRestartInfo`, then
/// `FileFullDirectoryInfo` until `ERROR_NO_MORE_FILES`), never through a path.
fn eintraege(ordner: &File) -> Result<Vec<(String, u32)>, Fehler> {
    use windows_sys::Win32::Foundation::ERROR_NO_MORE_FILES;
    use windows_sys::Win32::Storage::FileSystem::{
        FileFullDirectoryInfo, FileFullDirectoryRestartInfo,
    };
    // 64 KiB, aligned to 8 bytes as the records are
    let mut puffer = vec![0_u64; 8192];
    let groesse = u32::try_from(puffer.len() * 8).unwrap_or(0);
    let mut alle = Vec::new();
    let mut klasse = FileFullDirectoryRestartInfo;
    loop {
        // SAFETY: valid handle opened with FILE_LIST_DIRECTORY and without FILE_FLAG_OVERLAPPED; the buffer has `groesse` bytes, is
        // aligned to 8 and lives for the call; the system writes only into it.
        let ok = unsafe {
            GetFileInformationByHandleEx(roh(ordner), klasse, puffer.as_mut_ptr().cast(), groesse)
        } != 0;
        if !ok {
            // SAFETY: `GetLastError` has no preconditions.
            let e = unsafe { GetLastError() };
            if e == ERROR_NO_MORE_FILES {
                return Ok(alle);
            }
            return Err(os(e));
        }
        let bytes: Vec<u8> = puffer.iter().flat_map(|w| w.to_le_bytes()).collect();
        alle.extend(crate::aufraeumen::namen_lesen(&bytes).ok_or(Fehler::Form)?);
        klasse = FileFullDirectoryInfo;
    }
}

/// Opens the entry `name` of the held folder `ordner` to delete it, relative to the handle of that folder (`NtOpenFile` with
/// `RootDirectory`), never through a path: a folder on the way that became a reparse point after it was opened is not followed, the
/// handle still names the folder that was opened. `FILE_OPEN_REPARSE_POINT`: a reparse point at the entry is opened as itself. The
/// access and the sharing are those of [`loeschbar_oeffnen`]. `name` is one member of a listing: no `\`, `/` or `:`.
///
/// # Errors
/// [`Fehler::Form`] for an empty name, one with `\`, `/` or `:`, or one longer than a `UNICODE_STRING` holds; [`Fehler::Os`] with
/// the `NTSTATUS` of a refusal.
fn kind_loeschbar_oeffnen(ordner: &File, name: &str) -> Result<File, Fehler> {
    kind_oeffnen(
        ordner,
        name,
        DELETE | READ_CONTROL | FILE_READ_ATTRIBUTES | FILE_LIST_DIRECTORY | SYNCHRONIZE,
    )
}

/// [`kind_loeschbar_oeffnen`] with the access `zugriff`, which holds `SYNCHRONIZE`.
fn kind_oeffnen(ordner: &File, name: &str, zugriff: u32) -> Result<File, Fehler> {
    use windows_sys::Wdk::Storage::FileSystem::FILE_OPEN_REPARSE_POINT;
    if name.is_empty() || name.contains(['\\', '/', ':']) {
        return Err(Fehler::Form);
    }
    let mut einheiten: Vec<u16> = name.encode_utf16().collect();
    let laenge = u16::try_from(einheiten.len() * 2).map_err(|_| Fehler::Form)?;
    let text = UNICODE_STRING {
        Length: laenge,
        MaximumLength: laenge,
        Buffer: einheiten.as_mut_ptr(),
    };
    let attribute = OBJECT_ATTRIBUTES {
        Length: u32::try_from(size_of::<OBJECT_ATTRIBUTES>()).map_err(|_| Fehler::Form)?,
        RootDirectory: roh(ordner),
        ObjectName: &raw const text,
        Attributes: OBJ_CASE_INSENSITIVE,
        SecurityDescriptor: ptr::null(),
        SecurityQualityOfService: ptr::null(),
    };
    let mut status = IO_STATUS_BLOCK::default();
    let mut griff: HANDLE = ptr::null_mut();
    // SAFETY: `attribute` names the valid handle `ordner` and `text`, whose buffer holds `laenge` bytes of `einheiten`; all of them,
    // `griff` and `status` live for the call. The system writes only the handle and the status block. On a status below 0 no
    // handle was made; on success the new handle goes into a `File` below at once.
    let rc = unsafe {
        NtOpenFile(
            &raw mut griff,
            zugriff,
            &raw const attribute,
            &raw mut status,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            FILE_OPEN_REPARSE_POINT | FILE_SYNCHRONOUS_IO_NONALERT,
        )
    };
    if rc < 0 {
        return Err(Fehler::Os(rc));
    }
    besitzen(griff).map(File::from).ok_or(Fehler::Form)
}

/// Deletes every entry below the held folder `ordner` at `pfad`: each one is opened by its name relative to the handle of that
/// folder without following a reparse point ([`kind_loeschbar_oeffnen`]); a folder that is no reparse point must not be redirected
/// and is emptied first; every entry goes on its own handle ([`entfernen`]), never by a path.
fn leeren(pfad: &Path, ordner: &File) -> Result<(), Fehler> {
    leeren_mit(pfad, ordner, &mut |_| {})
}

/// [`leeren`] with `nach_liste`, which gets the path of each folder after its names were read and before any entry of it is
/// opened: the cases put a race of the container there.
fn leeren_mit(pfad: &Path, ordner: &File, nach_liste: &mut dyn FnMut(&Path)) -> Result<(), Fehler> {
    let namen = eintraege(ordner)?;
    nach_liste(pfad);
    for (name, _) in namen {
        let kind = pfad.join(&name);
        pfad::form(&kind)?;
        let griff = kind_loeschbar_oeffnen(ordner, &name)?;
        let (attribute, _) = art_lesen(&griff)?;
        if crate::aufraeumen::eintrag(attribute) == crate::aufraeumen::Eintrag::Absteigen {
            nicht_umgelenkt(&kind, &griff)?;
            leeren_mit(&kind, &griff, nach_liste)?;
        }
        entfernen(&griff)?;
    }
    Ok(())
}

pub(crate) fn besessen_loeschen(pfad: &Path) -> Result<(), Fehler> {
    let griff = loeschbar_oeffnen(pfad)?;
    let (attribute, platte) = art_lesen(&griff)?;
    liste::art_pruefen(attribute, platte, Art::Ordner)?;
    liste::besessen_pruefen(&sicherheit(roh(&griff), SE_FILE_OBJECT)?, &eigene_sid()?)?;
    nicht_umgelenkt(pfad, &griff)?;
    leeren(pfad, &griff)?;
    entfernen(&griff)
}

pub(crate) fn eigen_loeschen(pfad: &Path) -> Result<(), Fehler> {
    let griff = loeschbar_oeffnen(pfad)?;
    eigen_pruefen(&griff, Art::Ordner)?;
    nicht_umgelenkt(pfad, &griff)?;
    leeren(pfad, &griff)?;
    entfernen(&griff)
}

pub(crate) fn prozess_lebt(pid: u32) -> Option<bool> {
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    // SAFETY: no pointer; the returned handle goes into an OwnedHandle at once.
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    let gelesen = match besitzen(h) {
        None => {
            // SAFETY: `GetLastError` has no preconditions.
            Err(unsafe { GetLastError() })
        }
        Some(prozess) => {
            let mut code = 0_u32;
            // SAFETY: valid process handle with PROCESS_QUERY_LIMITED_INFORMATION; `code` lives for the call.
            if unsafe { GetExitCodeProcess(prozess.as_raw_handle().cast(), &raw mut code) } == 0 {
                // SAFETY: `GetLastError` has no preconditions.
                Err(unsafe { GetLastError() })
            } else {
                Ok(code)
            }
        }
    };
    crate::aufraeumen::lebt_urteil(gelesen)
}

/// Whether the process object behind `prozess` is signaled within `frist` (`WaitForSingleObject` on the handle the value gives): a
/// process object is signaled only when the process has ended for good, after `ExitProcess` has run, while its exit code is
/// readable (`GetExitCodeProcess`, [`crate::prozess_lebt`]) already earlier. `Some(true)` for a signaled object; `Some(false)` when `frist`
/// has passed and it is not (a `frist` of zero asks without waiting); `None` for every other answer (no valid handle, no right to
/// wait on it, `WAIT_FAILED`, `WAIT_ABANDONED`): the caller counts it as not signaled. The wait is never `INFINITE`: a `frist`
/// above `u32::MAX - 1` milliseconds is cut to that. The handle stays with the caller. Limits: only for the handle of a process
/// (the call is `WaitForSingleObject`, which takes a mutex it finds signaled). The caller passes an own, open handle with the right
/// `SYNCHRONIZE` and keeps the object that owns the handle alive for the whole call. A wrong or closed handle gives `None`; a handle
/// value that was reused can point to another object, which gives that object's answer. Windows only.
#[must_use]
pub fn prozess_signalisiert(prozess: &impl AsRawHandle, frist: Duration) -> Option<bool> {
    // SAFETY: `WaitForSingleObject` takes a handle value and a limit and passes no pointer; the value is open for the call because the
    // caller borrows `prozess`. A null, closed or foreign handle gives `WAIT_FAILED` ("If the function fails, the return value is
    // WAIT_FAILED"), a handle without the right SYNCHRONIZE too; neither is undefined behaviour. The limit is never INFINITE
    // (`signal::millisekunden`), so the call returns (WaitForSingleObject, learn.microsoft.com).
    let antwort = unsafe {
        WaitForSingleObject(
            prozess.as_raw_handle().cast(),
            crate::signal::millisekunden(frist),
        )
    };
    crate::signal::urteil(antwort)
}

/// The first console event, or `u32::MAX` while none came.
static KONSOLE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(u32::MAX);

/// How long the handler holds `CTRL_CLOSE_EVENT` (the system gives about 5 s before it ends the process).
const SCHLIESSEN_NACHFRIST: Duration = Duration::from_millis(4500);

extern "system" fn konsole_halter(art: u32) -> windows_sys::core::BOOL {
    use std::sync::atomic::Ordering;
    use windows_sys::Win32::System::Console::{CTRL_BREAK_EVENT, CTRL_C_EVENT, CTRL_CLOSE_EVENT};
    if art != CTRL_C_EVENT && art != CTRL_BREAK_EVENT && art != CTRL_CLOSE_EVENT {
        return 0;
    }
    let _ = KONSOLE.compare_exchange(u32::MAX, art, Ordering::SeqCst, Ordering::SeqCst);
    if art == CTRL_CLOSE_EVENT {
        // the process ends itself after its clean-up; this thread only keeps the system from ending it earlier
        std::thread::sleep(SCHLIESSEN_NACHFRIST);
    }
    1
}

pub(crate) fn konsolenereignisse_fangen() -> Result<(), Fehler> {
    // SAFETY: the handler is a function of this module that lives as long as the process; it touches only an atomic and sleeps.
    if unsafe {
        windows_sys::Win32::System::Console::SetConsoleCtrlHandler(Some(konsole_halter), 1)
    } == 0
    {
        return Err(letzter());
    }
    Ok(())
}

pub(crate) fn konsolenereignis() -> Option<u32> {
    match KONSOLE.load(std::sync::atomic::Ordering::SeqCst) {
        u32::MAX => None,
        art => Some(art),
    }
}

// ---- The conversations of "Lauf starten": renaming without replacing ------------------------------------------------------------

/// `FILE_RENAME_POSIX_SEMANTICS`, set explicitly, and on purpose without `FILE_RENAME_REPLACE_IF_EXISTS` (0x1): the contract asks
/// for a rename that never replaces.
const RENAME_POSIX: u32 = windows_sys::Wdk::Storage::FileSystem::FILE_RENAME_POSIX_SEMANTICS;
// The offsets of `FILE_RENAME_INFORMATION_EX` below (handle at 8, length at 16, name at 20) hold for 64 bit only.
const _: () = assert!(
    size_of::<usize>() == 8,
    "FILE_RENAME_INFORMATION_EX layout assumes 64 bit"
);

pub(crate) fn eigen_umbenennen(ordner: &File, alt: &Path, neu: &str) -> Result<(), Fehler> {
    umbenennen_mit(ordner, alt, neu, RENAME_POSIX)
}

/// [`eigen_umbenennen`] with the flags `flags` of `FILE_RENAME_INFORMATION_EX`: opens and checks the old folder, then
/// [`umbenennen_griff`]. The new name is relative to the handle of the held folder (`NtSetInformationFile` with
/// `FileRenameInformationEx` and `RootDirectory`), never a path: `SetFileInformationByHandle` makes a full path of a name before it
/// calls the system and then refuses the root handle with it (`ERROR_INVALID_PARAMETER`, measured in the VM), and a full path
/// would pass the folders above the held one again.
///
/// # Errors
/// The errors of opening and checking the old folder; [`Fehler::Umgelenkt`] when it does not lie directly in the held folder;
/// [`Fehler::Form`] for a name the buffer cannot carry; [`Fehler::Besteht`] when the new name exists
/// (`STATUS_OBJECT_NAME_COLLISION`); [`Fehler::Os`] with the `NTSTATUS` of any other refusal.
fn umbenennen_mit(ordner: &File, alt: &Path, neu: &str, flags: u32) -> Result<(), Fehler> {
    let quelle = eigen_ordner_oeffnen_zum_umbenennen(alt)?;
    // the folder renamed lies directly in the held folder, which is the root of the new name
    let oben = kanonisch(ordner)?;
    let unten = kanonisch(&quelle)?;
    match unten.rsplit_once('\\') {
        Some((eltern, _)) if gleich_ordinal(eltern, &oben) => {}
        _ => return Err(Fehler::Umgelenkt),
    }
    umbenennen_griff(ordner, &quelle, neu, flags)
}

/// Opens the own folder `pfad` with `DELETE`, without following a reparse point, and checks it on the handle ([`eigen_pruefen`]).
fn eigen_ordner_oeffnen_zum_umbenennen(pfad: &Path) -> Result<File, Fehler> {
    let griff = OpenOptions::new()
        .access_mode(READ_CONTROL | FILE_READ_ATTRIBUTES | SYNCHRONIZE | DELETE)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .security_qos_flags(SECURITY_IDENTIFICATION)
        .open(pfad)
        .map_err(|e| io(&e))?;
    eigen_pruefen(&griff, Art::Ordner)?;
    Ok(griff)
}

pub(crate) fn eigen_verschieben(quelle: &Path, ziel: &Path) -> Result<(), Fehler> {
    let (eltern, name) = ziel
        .to_str()
        .and_then(|z| z.rsplit_once('\\'))
        .ok_or(Fehler::Form)?;
    let eltern = Path::new(eltern);
    let ordner = OpenOptions::new()
        .access_mode(READ_CONTROL | FILE_READ_ATTRIBUTES | SYNCHRONIZE | haltend(Art::Ordner))
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .security_qos_flags(SECURITY_IDENTIFICATION)
        .open(eltern)
        .map_err(|e| io(&e))?;
    let (attribute, platte) = art_lesen(&ordner)?;
    liste::art_pruefen(attribute, platte, Art::Ordner)?;
    liste::besessen_pruefen(&sicherheit(roh(&ordner), SE_FILE_OBJECT)?, &eigene_sid()?)?;
    nicht_umgelenkt(eltern, &ordner)?;
    let griff = eigen_ordner_oeffnen_zum_umbenennen(quelle)?;
    nicht_umgelenkt(quelle, &griff)?;
    umbenennen_griff(&ordner, &griff, name, RENAME_POSIX)
}

/// What [`eigen_baum_freigeben`] opens every entry with: read its attributes, its descriptor and, for a folder, its names, and write
/// its list.
const LISTE_AENDERN: u32 =
    READ_CONTROL | WRITE_DAC | FILE_READ_ATTRIBUTES | FILE_LIST_DIRECTORY | SYNCHRONIZE;

pub(crate) fn eigen_baum_freigeben(pfad: &Path, schreiber: Option<&Sid>) -> Result<(), Fehler> {
    let eigen = eigene_sid()?;
    let griff = OpenOptions::new()
        .access_mode(LISTE_AENDERN)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .security_qos_flags(SECURITY_IDENTIFICATION)
        .open(pfad)
        .map_err(|e| io(&e))?;
    let (attribute, platte) = art_lesen(&griff)?;
    liste::art_pruefen(attribute, platte, Art::Ordner)?;
    liste::besessen_pruefen(&sicherheit(roh(&griff), SE_FILE_OBJECT)?, &eigen)?;
    nicht_umgelenkt(pfad, &griff)?;
    // the whole tree is checked before the first list is written
    baum_listen(pfad, &griff, &eigen, Gang::Pruefen)?;
    baum_listen(pfad, &griff, &eigen, Gang::Schreiben(schreiber))?;
    let oben = leser::eintraege_baum(&eigen, schreiber, leser::Stelle::Oben);
    baum_liste_schreiben(&griff, &oben)?;
    // the top keeps the protection it had (checked above): without a writer it is an own folder again, with one it has the form of
    // `eigen_anlegen_mit_schreiber`
    let s = sicherheit(roh(&griff), SE_FILE_OBJECT)?;
    match schreiber {
        None => liste::genau_eigen(&s, &eigen, Art::Ordner),
        Some(w) => leser::genau_mit_schreiber(&s, &eigen, w),
    }
}

/// What [`baum_listen`] does with each entry after its check.
#[derive(Clone, Copy)]
enum Gang<'a> {
    /// Nothing.
    Pruefen,
    /// Writes its list, with the container as writer or for the own user alone.
    Schreiben(Option<&'a Sid>),
}

/// Walks every entry below the held folder `ordner` at `pfad`, each opened relative to the handle of its folder without following a
/// reparse point ([`kind_oeffnen`]). Each must be a folder or a file of the own user, no reparse point, a file with one name
/// only. With [`Gang::Schreiben`] the list of each entry is written on its handle ([`leser::eintraege_baum`]), never handed down by the
/// system, so nothing outside the tree is reached.
fn baum_listen(pfad: &Path, ordner: &File, eigen: &Sid, gang: Gang<'_>) -> Result<(), Fehler> {
    for (name, _) in eintraege(ordner)? {
        let kind = pfad.join(&name);
        pfad::form(&kind)?;
        let griff = kind_oeffnen(ordner, &name, LISTE_AENDERN)?;
        let (attribute, _) = art_lesen(&griff)?;
        if attribute & liste::ATTR_UMLENKUNG != 0 {
            return Err(Fehler::Umgelenkt);
        }
        let stelle = if attribute & liste::ATTR_ORDNER != 0 {
            baum_listen(&kind, &griff, eigen, gang)?;
            leser::Stelle::Ordner
        } else {
            // a second name of the file may lie outside the tree, and its list would change there too
            if link_zahl(&griff)? != 1 {
                return Err(Fehler::Offen);
            }
            leser::Stelle::Datei
        };
        if sicherheit(roh(&griff), SE_FILE_OBJECT)?.besitzer.as_ref() != Some(eigen) {
            return Err(Fehler::Fremd);
        }
        if let Gang::Schreiben(schreiber) = gang {
            baum_liste_schreiben(&griff, &leser::eintraege_baum(eigen, schreiber, stelle))?;
        }
    }
    Ok(())
}

/// Writes the list of the entries `neu` on the one entry `griff`, protected and never handed down, and reads it back.
fn baum_liste_schreiben(griff: &File, neu: &[Vec<u8>]) -> Result<(), Fehler> {
    let acl = liste::liste_bauen(liste::ACL_REVISION, neu.iter().map(Vec::as_slice))
        .ok_or(Fehler::Offen)?;
    liste_schreiben(griff, &acl, liste::SE_DACL_PROTECTED, false)?;
    match sicherheit(roh(griff), SE_FILE_OBJECT)?.liste {
        Some(l) if freigabe::wie_geschrieben(&acl, &l) => Ok(()),
        _ => Err(Fehler::Zurueckgelesen),
    }
}

/// The call of [`umbenennen_mit`] on the open handle `quelle` (opened with `DELETE`), with no check of its own: `quelle` gets the
/// name `neu` relative to the handle of the held folder `ordner`, with the flags `flags` of `FILE_RENAME_INFORMATION_EX`. The
/// tests call it with a file as `quelle` for the counter probe with `REPLACE_IF_EXISTS`, since a folder never replaces a file.
///
/// # Errors
/// [`Fehler::Form`] for a name the buffer cannot carry; [`Fehler::Besteht`] when the new name exists
/// (`STATUS_OBJECT_NAME_COLLISION`); [`Fehler::Os`] with the `NTSTATUS` of any other refusal.
fn umbenennen_griff(ordner: &File, quelle: &File, neu: &str, flags: u32) -> Result<(), Fehler> {
    use windows_sys::Wdk::Storage::FileSystem::{FileRenameInformationEx, NtSetInformationFile};
    use windows_sys::Win32::Foundation::STATUS_OBJECT_NAME_COLLISION;
    let name: Vec<u16> = neu.encode_utf16().collect();
    let laenge = name.len().checked_mul(2).ok_or(Fehler::Form)?;
    // `FILE_RENAME_INFORMATION_EX` (64 bit), built as `nt_info_setzen` of the service builds it: the flags (`u32`) at 0, the root
    // handle (the held folder) at 8, the length of the name in bytes (`u32`) at 16 and the name at 20; the buffer is a multiple of 8
    // bytes so that the handle lies aligned
    let gesamt = (24 + laenge).div_ceil(8) * 8;
    let mut b = vec![0_u8; gesamt];
    b[0..4].copy_from_slice(&flags.to_le_bytes());
    let wurzel = u64::try_from(roh(ordner).addr()).map_err(|_| Fehler::Form)?;
    b[8..16].copy_from_slice(&wurzel.to_le_bytes());
    b[16..20].copy_from_slice(
        &u32::try_from(laenge)
            .map_err(|_| Fehler::Form)?
            .to_le_bytes(),
    );
    for (i, z) in name.iter().enumerate() {
        b[20 + 2 * i..22 + 2 * i].copy_from_slice(&z.to_le_bytes());
    }
    let puffer: Vec<u64> = b
        .as_chunks::<8>()
        .0
        .iter()
        .map(|c| u64::from_le_bytes(*c))
        .collect();
    let groesse = u32::try_from(gesamt).map_err(|_| Fehler::Form)?;
    // the length is checked before the call: the buffer holds at least `groesse` bytes, and they cover the name
    let passt = puffer.len().checked_mul(8).is_some_and(|n| gesamt <= n) && 20 + laenge <= gesamt;
    if !passt {
        return Err(Fehler::Form);
    }
    let mut status = IO_STATUS_BLOCK::default();
    // SAFETY: `quelle` is a valid synchronous handle opened with `DELETE` (the contract of this function); `puffer` holds at least `groesse` bytes (checked above),
    // is aligned to 8 and holds a `FILE_RENAME_INFORMATION_EX` of 64 bit with the flags `flags`, the valid handle of the held folder
    // `ordner` as the root and the name of `laenge` bytes within the buffer; `puffer`, `status` and both handles live for the call.
    // The system only reads the buffer and writes only the status block.
    let rc = unsafe {
        NtSetInformationFile(
            roh(quelle),
            &raw mut status,
            puffer.as_ptr().cast(),
            groesse,
            FileRenameInformationEx,
        )
    };
    match rc {
        r if r >= 0 => Ok(()),
        STATUS_OBJECT_NAME_COLLISION => Err(Fehler::Besteht),
        r => Err(Fehler::Os(r)),
    }
}

// ---- Tests (Windows only; they run in the Windows VM) --------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::process::{Command, Stdio};
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::{Barrier, Mutex, PoisonError};

    use windows_sys::Win32::Networking::WinSock::{SO_REUSEADDR, WSAEACCES, WSAEADDRINUSE, accept};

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

    /// Whether the backup right (`SeBackupPrivilege`) is enabled in the token of this process, as `whoami /priv` reports it. The
    /// state is a word in the language of the system (`Enabled`, `Aktiviert`), so it is compared with the state of
    /// `SeChangeNotifyPrivilege`, which every token holds enabled (Microsoft Learn, "Privilege Constants", `SE_CHANGE_NOTIFY_NAME`:
    /// "It is enabled by default for all users"): the same word is enabled. A token without either row counts as not enabled.
    /// alt: the state compared with the English `Enabled`, so a German system always counted as not enabled.
    fn sicherungsrecht_aktiv() -> bool {
        let aus = Command::new("whoami")
            .args(["/priv", "/fo", "csv", "/nh"])
            .output()
            .expect("whoami");
        let text = String::from_utf8_lossy(&aus.stdout);
        let zustand = |name: &str| {
            text.lines().find_map(|z| {
                let felder: Vec<&str> = z.split(',').map(|f| f.trim().trim_matches('"')).collect();
                match felder.as_slice() {
                    [erstes, .., letztes] if *erstes == name => Some((*letztes).to_owned()),
                    _ => None,
                }
            })
        };
        match (
            zustand("SeBackupPrivilege"),
            zustand("SeChangeNotifyPrivilege"),
        ) {
            (Some(sicherung), Some(immer_an)) => sicherung == immer_an,
            _ => false,
        }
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

    /// Turns the empty folder `ordner`, which may be held by another handle that shares writing, into a junction to `ziel`
    /// (`FSCTL_SET_REPARSE_POINT` with a mount point), as a process with the right to write the folder can do in place.
    fn zur_junction_machen(ordner: &Path, ziel: &Path) {
        use windows_sys::Win32::System::IO::DeviceIoControl;
        const FSCTL_SET_REPARSE_POINT: u32 = 0x0009_00A4;
        const IO_REPARSE_TAG_MOUNT_POINT: u32 = 0xA000_0003;
        let ersatz: Vec<u16> = format!(r"\??\{}", ziel.display()).encode_utf16().collect();
        let anzeige: Vec<u16> = ziel.display().to_string().encode_utf16().collect();
        let ersatz_bytes = u16::try_from(ersatz.len() * 2).expect("length");
        let anzeige_bytes = u16::try_from(anzeige.len() * 2).expect("length");
        let mut namen: Vec<u8> = Vec::new();
        for e in ersatz.iter().chain(&[0]).chain(&anzeige).chain(&[0]) {
            namen.extend(e.to_le_bytes());
        }
        let daten_laenge = u16::try_from(8 + namen.len()).expect("length");
        let mut puffer: Vec<u8> = Vec::new();
        puffer.extend(IO_REPARSE_TAG_MOUNT_POINT.to_le_bytes());
        puffer.extend(daten_laenge.to_le_bytes());
        puffer.extend(0_u16.to_le_bytes());
        puffer.extend(0_u16.to_le_bytes());
        puffer.extend(ersatz_bytes.to_le_bytes());
        puffer.extend((ersatz_bytes + 2).to_le_bytes());
        puffer.extend(anzeige_bytes.to_le_bytes());
        puffer.extend(namen);
        let griff = OpenOptions::new()
            .access_mode(GENERIC_WRITE)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(ordner)
            .expect("open the folder to write");
        let mut zurueck = 0_u32;
        // SAFETY: valid handle with write access; `puffer` holds a REPARSE_DATA_BUFFER of a mount point of its own length and lives
        // for the call; no output buffer, no OVERLAPPED.
        let ok = unsafe {
            DeviceIoControl(
                roh(&griff),
                FSCTL_SET_REPARSE_POINT,
                puffer.as_ptr().cast(),
                u32::try_from(puffer.len()).expect("length"),
                ptr::null_mut(),
                0,
                &raw mut zurueck,
                ptr::null_mut(),
            )
        } != 0;
        assert!(
            ok,
            "FSCTL_SET_REPARSE_POINT: {}",
            std::io::Error::last_os_error()
        );
    }

    /// The delete of a session folder in a race of the container (only in a throwaway VM, against a dummy folder of the person with
    /// a marker file): the delete has read the names of the folder `x`; then the container deletes `x\foo` itself and turns the empty
    /// `x`, which the delete holds, into a junction to the folder of the person, which has a file `foo`. The delete opens `foo`
    /// relative to the handle of `x` and so never reaches the folder of the person: its marker file stays. Opened by the path
    /// `x\foo`, it would follow the junction and delete the marker file (the counter probe with the open by path).
    #[test]
    #[ignore = "VM only: turns a folder into a junction to a dummy folder of the person"]
    #[allow(clippy::print_stderr)]
    fn vm_leeren_folgt_keiner_junction_im_wettlauf() {
        let wurzel = ordner();
        let person = wurzel.join("person");
        std::fs::create_dir(&person).expect("folder of the person");
        std::fs::write(person.join("foo"), b"marke").expect("marker file");
        let sitzung = wurzel.join("sitzung");
        let x = sitzung.join("x");
        std::fs::create_dir_all(&x).expect("folder x");
        std::fs::write(x.join("foo"), b"agent").expect("file of the agent");
        let griff = loeschbar_oeffnen(&sitzung).expect("session folder");
        let mut gewechselt = false;
        let ende = leeren_mit(&sitzung, &griff, &mut |p| {
            if !gewechselt && p == x.as_path() {
                gewechselt = true;
                std::fs::remove_file(x.join("foo")).expect("the agent deletes its file");
                zur_junction_machen(&x, &person);
            }
        });
        drop(griff);
        let marke = std::fs::read(person.join("foo"));
        eprintln!(
            "leeren_junction gewechselt={gewechselt} ende={ende:?} marke={}",
            marke.is_ok()
        );
        assert!(gewechselt, "the race was not reached");
        assert_eq!(
            marke.ok().as_deref(),
            Some(&b"marke"[..]),
            "the marker file of the person is gone"
        );
        eigen_loeschen(&wurzel).expect("clean up");
    }

    /// The core image step: the exclusion from Windows Error Reporting succeeds as a standard user (the key of the person), and the
    /// key of this test program is read without an administrator. Whether the key exists depends on the machine, so the step ends
    /// either ready or with a reason of the key, never with `kernabbild.wer_ausschluss`. The start of `modellweg.exe` with and
    /// without the key is the VM test of that crate.
    #[test]
    #[allow(clippy::print_stderr)]
    fn kernabbild_ausschluss_gelingt_und_der_schluessel_wird_gelesen() {
        assert!(wer_ausschliessen(), "the call succeeds as a standard user");
        let gelesen = localdumps_lesen();
        eprintln!("winsys: GEMESSEN localdumps={gelesen:?}");
        if let Err(rc) = gelesen {
            assert_eq!(rc, ERROR_FILE_NOT_FOUND, "a missing key, no other error");
        }
        let urteil = kernabbild_abschirmen();
        assert_ne!(urteil, Err(Kernabbildfehler::WerAusschluss));
        assert_eq!(urteil, kernabbild::dumpcount_urteil(localdumps_lesen()));
    }

    /// `profil_von` on this system: the own SID gives the own profile folder (`profilordner`); a SID without a key is
    /// `ProfilFehlt`; the value `ProgramData` of the same list (type `REG_EXPAND_SZ`) and a missing value are read raw. The seam on
    /// the file system: a folder is no reparse point, a junction is, both looked at without following; the junction does not open
    /// canonically.
    #[test]
    fn profil_von_mit_gegenproben() {
        use crate::profil::Naht;
        let eigen = eigene_sid().expect("own SID");
        assert_eq!(profil_von(&eigen), profilordner());
        let fremd = Sid::aus_text("S-1-5-21-1-2-3-1001").expect("form");
        assert_eq!(profil_von(&fremd), Err(Fehler::ProfilFehlt));
        let (typ, roh) = registry_roh(crate::ort::PROFILLISTE, "ProgramData")
            .expect("read")
            .expect("value");
        assert_eq!(typ, REG_EXPAND_SZ);
        assert!(
            roh.to_ascii_lowercase().starts_with("%systemdrive%"),
            "{roh}"
        );
        assert_eq!(
            registry_roh(crate::ort::PROFILLISTE, "KeinWertDieserArt"),
            Ok(None)
        );

        let o = ordner();
        let ziel = o.join("ziel");
        let link = o.join("link");
        std::fs::create_dir(&ziel).expect("folder");
        junction(&link, &ziel);
        let r = Registrierung;
        assert_eq!(r.umgelenkt(o.to_str().expect("utf-8")), Ok(false));
        assert_eq!(r.umgelenkt(ziel.to_str().expect("utf-8")), Ok(false));
        assert_eq!(r.umgelenkt(link.to_str().expect("utf-8")), Ok(true));
        assert_eq!(r.kanonisch(ziel.to_str().expect("utf-8")), Ok(()));
        assert_eq!(
            r.kanonisch(link.to_str().expect("utf-8")),
            Err(Fehler::Umgelenkt)
        );
        assert_eq!(
            r.kanonisch(link.join("x").to_str().expect("utf-8")),
            Err(Fehler::Fehlt)
        );
        std::fs::remove_dir(&link).expect("junction");
        std::fs::remove_dir(&ziel).expect("folder");
        std::fs::remove_dir(&o).expect("folder");
    }

    /// `ungefolgt_oeffnen` and `deskriptor`: an own file with an inherited list and its folder open and read; the handle shares
    /// reading only. Counter probes: a relative path (`Form`), a missing entry (`Fehlt`), a junction as the entry and on the way
    /// (`Umgelenkt`), the other art (`Art`), a file held without sharing (`Os` 32).
    #[test]
    #[allow(clippy::print_stderr)]
    fn ungefolgt_oeffnen_und_deskriptor_mit_gegenproben() {
        let o = ordner();
        let eigen = eigene_sid().expect("own SID");
        let ziel = o.join("ziel");
        std::fs::create_dir(&ziel).expect("folder");
        let datei = ziel.join("vorlage.txt");
        std::fs::write(&datei, b"x").expect("file");

        let g = ungefolgt_oeffnen(&datei, Art::Datei).expect("file");
        let d = crate::deskriptor(&g).expect("descriptor");
        assert!(!d.geschuetzt, "a new file inherits its list");
        assert_ne!(d.eintraege, Vec::<crate::Ace>::new());
        assert!(d.eintraege.iter().all(|a| a.erlaubt != a.verboten));
        assert!(
            d.eintraege.iter().any(|a| a.flags & liste::GEERBT != 0),
            "{d:?}"
        );
        // reading is shared, writing and deletion are not
        assert!(File::open(&datei).is_ok());
        let schreiben = OpenOptions::new().write(true).open(&datei);
        assert_eq!(schreiben.err().and_then(|e| e.raw_os_error()), Some(32));
        assert!(std::fs::remove_file(&datei).is_err());
        drop(g);

        let g = ungefolgt_oeffnen(&o, Art::Ordner).expect("folder");
        let d = crate::deskriptor(&g).expect("descriptor");
        assert_eq!(d.besitzer, eigen);
        assert!(d.geschuetzt, "eigen_anlegen protects the list");
        assert!(d.eintraege.iter().any(|a| a.erlaubt && a.sid == eigen));
        drop(g);

        assert_eq!(
            ungefolgt_oeffnen(Path::new(r"ziel\vorlage.txt"), Art::Datei).err(),
            Some(Fehler::Form)
        );
        assert_eq!(
            ungefolgt_oeffnen(&o.join("fehlt"), Art::Datei).err(),
            Some(Fehler::Fehlt)
        );
        assert_eq!(
            ungefolgt_oeffnen(&datei, Art::Ordner).err(),
            Some(Fehler::Art)
        );
        assert_eq!(
            ungefolgt_oeffnen(&ziel, Art::Datei).err(),
            Some(Fehler::Art)
        );
        let link = o.join("link");
        junction(&link, &ziel);
        assert_eq!(
            ungefolgt_oeffnen(&link, Art::Ordner).err(),
            Some(Fehler::Umgelenkt)
        );
        assert_eq!(
            ungefolgt_oeffnen(&link.join("vorlage.txt"), Art::Datei).err(),
            Some(Fehler::Umgelenkt)
        );
        // a holder that writes without sharing keeps out the open, for a standard account as for an elevated one with the
        // backup right (measured in the VM on 13.12.2026): what `verwaltet_oeffnen` relies on
        let halter_schreibt = OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(0)
            .open(&datei)
            .expect("exclusive writer");
        assert_eq!(
            ungefolgt_oeffnen(&datei, Art::Datei).err(),
            Some(Fehler::Os(32))
        );
        drop(halter_schreibt);
        // a holder that only reads without sharing keeps out a standard account; a token with the backup right enabled passes
        // it with backup semantics (measured in the VM on 13.12.2026; such a token reads every file anyway)
        let halter_liest = OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&datei)
            .expect("exclusive reader");
        let r = ungefolgt_oeffnen(&datei, Art::Datei).err();
        let sicherung = sicherungsrecht_aktiv();
        eprintln!(
            "ungefolgt_oeffnen: GEMESSEN lesender Halter, sicherungsrecht_aktiv={sicherung}: {r:?}"
        );
        if sicherung {
            assert_eq!(r, None, "a reading holder, backup right enabled");
        } else {
            assert_eq!(r, Some(Fehler::Os(32)), "a reading holder, no backup right");
        }
        drop(halter_liest);

        std::fs::remove_dir(&link).expect("junction");
        std::fs::remove_file(&datei).expect("file");
        std::fs::remove_dir(&ziel).expect("folder");
        std::fs::remove_dir(&o).expect("folder");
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

    /// `erhoeht` reads the token. Elevated: a managed folder and a file in it are made below `%ProgramData%` for the own user as
    /// reader. While the handle of the creation is held, `verwaltet_oeffnen` of the folder ends with `Os(32)`
    /// (`ERROR_SHARING_VIOLATION`): that handle holds `DELETE`, and `verwaltet_mit` shares no delete, so nobody renames or
    /// deletes the entry while it is open (measured in a VM, 03.12.2026, elevated as NETWORK and BATCH; decision of the
    /// orchestrator, 03.12.2026). alt: "takes both at once (the folder while its handle is held)". With the handle closed it
    /// takes the folder and the file; a second creation is `Besteht`; another reader is refused. Not elevated: the creation ends
    /// with `Os` (the system refuses the owner) and leaves nothing. Both: a parent that is an own folder of the person fails the
    /// check of the parent, and nothing is made.
    #[test]
    #[allow(clippy::print_stderr)]
    fn verwaltet_anlegen_und_sofort_oeffnen() {
        static N: AtomicU32 = AtomicU32::new(0);
        let hoch = erhoeht().expect("token");
        eprintln!("winsys: GEMESSEN erhoeht={hoch}");
        let leser = eigene_sid().expect("own SID");
        let fremd_eltern = ordner();
        let darunter = fremd_eltern.join("lauf");
        assert_eq!(
            verwaltet_anlegen_mit_leser(&darunter, Art::Ordner, &leser).err(),
            Some(Fehler::Fremd)
        );
        assert!(!darunter.exists());
        let _ = std::fs::remove_dir_all(&fremd_eltern);
        let o = programmdaten().expect("ProgramData").join(format!(
            "winsys-verwaltet-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        if !hoch {
            let e = verwaltet_anlegen_mit_leser(&o, Art::Ordner, &leser).err();
            eprintln!("winsys: GEMESSEN ohne Erhoehung {e:?}");
            assert!(matches!(e, Some(Fehler::Os(_))), "{e:?}");
            assert!(!o.exists(), "nothing is left");
            return;
        }
        let griff = verwaltet_anlegen_mit_leser(&o, Art::Ordner, &leser).expect("managed folder");
        // 32 = ERROR_SHARING_VIOLATION: the handle of the creation holds DELETE, and the second open shares no delete.
        assert_eq!(
            verwaltet_oeffnen(&o, Art::Ordner, &leser).err(),
            Some(Fehler::Os(32))
        );
        drop(griff);
        assert!(verwaltet_oeffnen(&o, Art::Ordner, &leser).is_ok());
        assert_eq!(
            verwaltet_anlegen_mit_leser(&o, Art::Ordner, &leser).err(),
            Some(Fehler::Besteht)
        );
        let d = o.join("lauf.json");
        {
            let mut f = verwaltet_anlegen_mit_leser(&d, Art::Datei, &leser).expect("managed file");
            std::io::Write::write_all(&mut f, b"{}").expect("write");
        }
        let f = verwaltet_oeffnen(&d, Art::Datei, &leser).expect("managed file passes");
        assert_eq!(std::io::read_to_string(&f).expect("read"), "{}");
        drop(f);
        assert_eq!(
            verwaltet_anlegen_mit_leser(&d, Art::Datei, &leser).err(),
            Some(Fehler::Besteht)
        );
        let anderer = Sid::aus_text("S-1-5-21-1-2-3-1002").expect("form");
        assert_eq!(
            verwaltet_oeffnen(&o, Art::Ordner, &anderer).err(),
            Some(Fehler::Offen)
        );
        assert_eq!(
            verwaltet_oeffnen(&d, Art::Ordner, &leser).err(),
            Some(Fehler::Art)
        );
        std::fs::remove_file(&d).expect("remove file");
        std::fs::remove_dir(&o).expect("remove folder");
    }

    /// `halter.json` read and replaced (elevated only): the bytes change in one step, the list stays exactly the one of the setup,
    /// nothing is left next to the file, and a `.neu` that an ended call left is removed. Counter probes: other old bytes change
    /// nothing; a file with the former list (one reader) is `Offen` and stays; a larger file is `ZuLang`; a missing one `Fehlt`; a
    /// `.neu` held by another call ends with `Os(32)`.
    #[test]
    #[allow(clippy::print_stderr)]
    fn halter_datei_lesen_und_ersetzen() {
        use std::io::Write;
        static N: AtomicU32 = AtomicU32::new(0);
        let hoch = erhoeht().expect("token");
        eprintln!("winsys: GEMESSEN erhoeht={hoch}");
        if !hoch {
            eprintln!("winsys: GEMESSEN ohne Erhoehung: Fall nicht gelaufen");
            return;
        }
        let leser = ["wb-halter", crate::MODELLWEG_DIENST].map(crate::dienst_sid);
        let ebene = programmdaten().expect("ProgramData").join(format!(
            "winsys-halter-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        drop(verwaltet_anlegen_mit_leser(&ebene, Art::Ordner, &leser[0]).expect("level"));
        let o = ebene.join("halter");
        drop(verwaltet_anlegen_mit_leser(&o, Art::Ordner, &leser[0]).expect("folder"));
        let d = o.join("halter.json");
        let neben = o.join("halter.json.neu");
        let anlegen = |pfad: &Path, leser: &[Sid]| {
            let b = verwaltet::datei_beschreibung(leser);
            let mut f = neu_mit_beschreibung(pfad, Art::Datei, &b).expect("file");
            f.write_all(b"alt").expect("write");
            f
        };
        assert_eq!(verwaltet_lesen_genau(&d, &leser, 16), Err(Fehler::Fehlt));
        drop(anlegen(&d, &leser));
        assert_eq!(verwaltet_lesen_genau(&d, &leser, 3), Ok(b"alt".to_vec()));
        assert_eq!(verwaltet_lesen_genau(&d, &leser, 2), Err(Fehler::ZuLang));

        for falsch in [&b"al"[..], b"alx", b"altes"] {
            assert_eq!(verwaltet_ersetzen(&d, &leser, falsch, b"neu"), Ok(false));
            assert!(!neben.exists());
        }
        let rest = anlegen(&neben, &leser);
        assert_eq!(
            verwaltet_ersetzen(&d, &leser, b"alt", b"neu"),
            Err(Fehler::Os(32))
        );
        drop(rest);
        assert_eq!(verwaltet_lesen_genau(&d, &leser, 16), Ok(b"alt".to_vec()));
        // the rest of an ended call is in the way no longer
        assert!(neben.exists());
        assert_eq!(verwaltet_ersetzen(&d, &leser, b"alt", b"neu"), Ok(true));
        assert!(!neben.exists());
        assert_eq!(verwaltet_lesen_genau(&d, &leser, 16), Ok(b"neu".to_vec()));

        std::fs::remove_file(&d).expect("remove file");
        drop(anlegen(&d, &leser[..1]));
        assert_eq!(verwaltet_lesen_genau(&d, &leser, 16), Err(Fehler::Offen));
        assert_eq!(
            verwaltet_ersetzen(&d, &leser, b"alt", b"neu"),
            Err(Fehler::Offen)
        );
        assert_eq!(std::fs::read(&d).expect("read"), b"alt");
        assert!(!neben.exists());
        std::fs::remove_dir_all(&ebene).expect("remove folders");
    }

    /// A service that is not installed has no state (1060), and the service of the event log runs on every machine.
    #[test]
    fn dienst_zustand_nennt_laufend_und_fehlend() {
        assert_eq!(dienst_zustand("eventlog"), Ok(crate::Dienstzustand::Laeuft));
        assert_eq!(
            dienst_zustand("winsys-gibt-es-nicht"),
            Err(Fehler::Os(1060))
        );
        assert_eq!(dienst_zustand("a\0b"), Err(Fehler::Form));
    }

    /// The name and the domain the system gives for `sid` (`LookupAccountSidW`, the reverse of [`konto_nachschlagen`]). A SID
    /// the system cannot resolve is a panic of the test: the test is red, never skipped.
    fn sid_namen(sid: &Sid) -> (String, String) {
        let mut roh_sid = ausgerichtet(sid.bytes());
        let mut name = vec![0_u16; 512];
        let mut name_laenge = u32::try_from(name.len()).expect("length");
        let mut domaene = vec![0_u16; 512];
        let mut domaene_laenge = u32::try_from(domaene.len()).expect("length");
        let mut art: SID_NAME_USE = 0;
        // SAFETY: `roh_sid` holds the bytes of a SID of this crate, aligned to 4, and lives for the call; `name` and `domaene` are as
        // long as their lengths say and live for the call, as do the out values.
        let ok = unsafe {
            LookupAccountSidW(
                ptr::null(),
                roh_sid.as_mut_ptr().cast(),
                name.as_mut_ptr(),
                &raw mut name_laenge,
                domaene.as_mut_ptr(),
                &raw mut domaene_laenge,
                &raw mut art,
            )
        } != 0;
        assert!(ok, "the system cannot resolve {sid:?}: {:?}", letzter());
        // On success both lengths count the characters without the terminating NUL.
        let name = String::from_utf16(&name[..name_laenge as usize]).expect("name");
        let domaene = String::from_utf16(&domaene[..domaene_laenge as usize]).expect("domain");
        (name, domaene)
    }

    /// `konto_person` takes the own account and refuses `SYSTEM`, the domain of the built-in groups and two built-in groups;
    /// `konto_sid` still takes each of them. The names come from fixed SIDs on this machine (`S-1-5-18`, `S-1-5-32-544`,
    /// `S-1-5-32-545`, and the domain of `S-1-5-32-544`, which is `BUILTIN` in English and another word on other systems), never
    /// from a list of languages. The number is fixed: a SID that does not resolve makes the test red.
    #[test]
    fn konto_person_nur_fuer_nutzer() {
        let name = std::env::var("USERNAME").expect("USERNAME");
        assert_eq!(konto_person(&name), eigene_sid());
        assert_eq!(konto_person(""), Err(Fehler::Form));
        let administratoren = Sid::aus_text("S-1-5-32-544").expect("SID");
        let benutzer = Sid::aus_text("S-1-5-32-545").expect("SID");
        let (system_name, _) = sid_namen(&Sid::aus_text("S-1-5-18").expect("SID"));
        let (administratoren_name, builtin) = sid_namen(&administratoren);
        let (benutzer_name, _) = sid_namen(&benutzer);
        let namen = [system_name, builtin, administratoren_name, benutzer_name];
        assert_eq!(namen.len(), 4, "SYSTEM, the built-in domain and two groups");
        for k in &namen {
            assert!(!k.is_empty(), "a resolved name is never empty");
            assert!(konto_sid(k).is_ok(), "konto_sid takes {k:?}");
            assert_eq!(konto_person(k), Err(Fehler::Form), "{k:?}");
        }
        // The two groups resolve to their own SID by their name.
        assert_eq!(konto_sid(&namen[2]), Ok(administratoren));
        assert_eq!(konto_sid(&namen[3]), Ok(benutzer));
    }

    /// `sid_person` takes the own SID and refuses `SYSTEM` and the administrators (`S-1-5-32-544`, an alias); a SID of a domain
    /// that does not exist cannot be resolved and is an error of the system, not a judgement.
    #[test]
    fn sid_person_nur_fuer_nutzer() {
        assert_eq!(sid_person(&eigene_sid().expect("own SID")), Ok(()));
        assert_eq!(sid_person(&Sid::system()), Err(Fehler::Form));
        assert_eq!(sid_person(&Sid::administratoren()), Err(Fehler::Form));
        let fremd = Sid::aus_text("S-1-5-21-1-2-3-1001").expect("sid");
        assert!(
            matches!(sid_person(&fremd), Err(Fehler::Os(_))),
            "{:?}",
            sid_person(&fremd)
        );
    }

    /// The owner of the file at `pfad`, read from a handle that follows no link.
    pub(super) fn besitzer_der_datei(pfad: &Path) -> Sid {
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

    /// What renaming and deleting the folder `o` give from this process: `Ok` or the error code of the system. A rename that went
    /// through is undone first.
    fn umbenennen_und_loeschen(o: &Path) -> (String, String) {
        let anders = o.with_file_name(format!(
            "{}-anders",
            o.file_name().and_then(|n| n.to_str()).expect("name")
        ));
        let text = |r: std::io::Result<()>| match r {
            Ok(()) => "Ok".to_owned(),
            Err(e) => format!("Fehler {:?}", e.raw_os_error()),
        };
        let umbenannt = std::fs::rename(o, &anders);
        let war_ok = umbenannt.is_ok();
        let umbenannt = text(umbenannt);
        // a rename that went through is undone, so the delete meets the same folder
        if war_ok {
            std::fs::rename(&anders, o).expect("rename back");
        }
        (umbenannt, text(std::fs::remove_dir(o)))
    }

    /// Whether this test runs with an elevated token: a file that std makes in `o` then has the owner `BUILTIN\Administrators`
    /// (as in [`besitzer_administratoren_ist_fremd`]).
    fn erhoeht_gemessen(o: &Path) -> bool {
        let d = o.join("erhoeht-probe");
        std::fs::write(&d, b"x").expect("write");
        let ja = besitzer_der_datei(&d) == administratoren();
        std::fs::remove_file(&d).expect("remove the probe");
        ja
    }

    /// The owner and the list of `o` as SDDL (`Get-Acl`), or the output of `icacls` when PowerShell gives no SDDL: what an abort
    /// names, so that a refused list shows the entry that breaks the check.
    fn liste_text(o: &Path) -> String {
        let befehl = format!(
            "(Get-Acl -LiteralPath '{}').Sddl",
            o.to_string_lossy().replace('\'', "''")
        );
        let ps = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &befehl])
            .stdin(Stdio::null())
            .output();
        if let Ok(a) = ps {
            let t = String::from_utf8_lossy(&a.stdout).trim().to_owned();
            if a.status.success() && !t.is_empty() {
                return t;
            }
        }
        match Command::new("icacls").arg(o).stdin(Stdio::null()).output() {
            Ok(a) => format!("icacls {}", String::from_utf8_lossy(&a.stdout).trim()),
            Err(e) => format!("keine Liste lesbar: {e}"),
        }
    }

    /// Makes the own folder `o` (made by [`eigen_anlegen`]) a folder kept by the administrators with `leser` as its reader (as
    /// `halter`, holder contract, section 2.2a), with the whole list set, not added to: owner `BUILTIN\Administrators`, the
    /// protected list of the administrators and `SYSTEM` with full access and `leser` with read and traverse (`RX`), nothing
    /// else. The own list of `o` is one entry of the own user with full access, handed down (`(OI)(CI)`). With only
    /// `icacls /grant:r` for the same SID the check refused the folder (`Offen`, measured elevated); that the old entry stayed is
    /// derived, not measured. So the entry of `eigen` is removed with `/remove:g` after the administrators hold full access, and only then `leser` gets `RX`. Only an
    /// elevated token may set that owner.
    ///
    /// # Errors
    /// The call of `icacls` that failed, with its exit code or the error of the start.
    fn verwaltet_machen(o: &Path, eigen: &Sid, leser: &Sid) -> Result<(), String> {
        let e = format!("*{}", eigen.text());
        let l = format!("*{}:(RX)", leser.text());
        for args in [
            &["/setowner", "*S-1-5-32-544"][..],
            &[
                "/inheritance:r",
                "/grant:r",
                "*S-1-5-32-544:(OI)(CI)(F)",
                "*S-1-5-18:(OI)(CI)(F)",
            ][..],
            &["/remove:g", &e][..],
            &["/grant:r", &l][..],
        ] {
            let st = Command::new("icacls")
                .arg(o)
                .args(args)
                .status()
                .map_err(|e| format!("icacls {args:?}: {e}"))?;
            if !st.success() {
                return Err(format!("icacls {args:?}: {st}"));
            }
        }
        Ok(())
    }

    /// Every way that holds a folder asks for `FILE_TRAVERSE` ([`haltend`]) and does not share deletion, so while it is held a
    /// second open of this process can neither rename nor delete the folder: `std::fs::rename` and `std::fs::remove_dir` end with
    /// 32 (`ERROR_SHARING_VIOLATION`). Without that right the system did not check the sharing (measured before as a standard
    /// account: `ordner_oeffnen` held, `rename` and `remove_dir` `Ok`; `eigen_oeffnen` with `lesen` held, both 32). The ways of a folder
    /// kept by the administrators ([`verwaltet_oeffnen`], [`eltern_oeffnen`]) need that owner, which only an elevated token sets;
    /// without elevation the test says on stderr that they were not measured. Each result goes to stderr with `GEMESSEN`. After
    /// letting go both calls work.
    #[test]
    #[allow(clippy::print_stderr)]
    fn gehaltener_ordner_misst_umbenennen_und_loeschen() {
        let basis = ordner();
        let eigen = eigene_sid().expect("own SID");
        let leser = Sid::aus_text("S-1-5-21-1000-1000-1000-1001").expect("form");
        let mut wege = vec![
            "ordner_oeffnen",
            "nicht_umgelenkt_oeffnen",
            "eigen_oeffnen",
            "eigen_oeffnen-lesen",
            "eigen_oeffnen_mit_leser",
        ];
        if erhoeht_gemessen(&basis) {
            wege.extend(["verwaltet_oeffnen", "eltern_oeffnen"]);
        } else {
            eprintln!(
                "gehaltener_ordner_misst_umbenennen_und_loeschen: NICHT GEMESSEN verwaltet_oeffnen und eltern_oeffnen, das Token ist \
                 nicht erhoeht; der Besitzer Administrators braucht einen Lauf als erhoehter Administrator"
            );
        }
        // every abort first writes its error with `GEMESSEN`, so a run that breaks off still shows the cause
        let abbruch = |name: &str, schritt: &str, fehler: &str| -> ! {
            eprintln!(
                "gehaltener_ordner_misst_umbenennen_und_loeschen: GEMESSEN {name} Abbruch bei {schritt}: {fehler}"
            );
            panic!("{name}: {schritt}: {fehler}")
        };
        for name in wege {
            let o = basis.join(name);
            let angelegt = if name == "eigen_oeffnen_mit_leser" {
                eigen_anlegen_mit_leser(&o, Art::Ordner, &leser).map(drop)
            } else {
                eigen_anlegen(&o, Art::Ordner).map(drop)
            };
            if let Err(e) = angelegt {
                abbruch(name, "anlegen", &format!("{e:?}"));
            }
            if matches!(name, "verwaltet_oeffnen" | "eltern_oeffnen")
                && let Err(e) = verwaltet_machen(&o, &eigen, &eigen)
            {
                abbruch(
                    name,
                    "verwaltet_machen",
                    &format!("{e}; Liste {}", liste_text(&o)),
                );
            }
            let griff = match name {
                "ordner_oeffnen" => ordner_oeffnen(&o),
                "nicht_umgelenkt_oeffnen" => nicht_umgelenkt_oeffnen(&o, Art::Ordner),
                "eigen_oeffnen" => eigen_oeffnen(&o, Art::Ordner, false),
                "eigen_oeffnen-lesen" => eigen_oeffnen(&o, Art::Ordner, true),
                "eigen_oeffnen_mit_leser" => {
                    eigen_oeffnen_mit_leser(&o, Art::Ordner, false, &leser)
                }
                "verwaltet_oeffnen" => verwaltet_oeffnen(&o, Art::Ordner, &eigen),
                _ => eltern_oeffnen(&o),
            }
            .unwrap_or_else(|e| {
                abbruch(name, "oeffnen", &format!("{e:?}; Liste {}", liste_text(&o)))
            });
            let (umbenannt, geloescht) = umbenennen_und_loeschen(&o);
            eprintln!(
                "gehaltener_ordner_misst_umbenennen_und_loeschen: GEMESSEN {name} gehalten: umbenennen {umbenannt}, loeschen {geloescht}"
            );
            assert_eq!(umbenannt, "Fehler Some(32)", "{name}: rename while held");
            assert_eq!(geloescht, "Fehler Some(32)", "{name}: delete while held");
            drop(griff);
            let anders = o.with_file_name(format!("{name}-danach"));
            if let Err(e) = std::fs::rename(&o, &anders) {
                abbruch(name, "umbenennen nach dem Loslassen", &format!("{e:?}"));
            }
            if let Err(e) = std::fs::remove_dir(&anders) {
                abbruch(name, "loeschen nach dem Loslassen", &format!("{e:?}"));
            }
            assert!(std::fs::symlink_metadata(&o).is_err());
            assert!(std::fs::symlink_metadata(&anders).is_err());
        }
        let _ = std::fs::remove_dir_all(&basis);
    }

    /// A folder on which the account holds only `0x100020` (`FILE_TRAVERSE | SYNCHRONIZE`, what `BUILTIN\Users` holds on the folder
    /// `lauf` of the workbench): its protected list is `(A;;0x100020;;;BU)` and full access handed down for `SYSTEM` and the
    /// administrators, without an entry of the own user. The owner stays the own user, so `READ_CONTROL` comes from the ownership,
    /// and `FILE_READ_ATTRIBUTES` and `DELETE` come from the own parent folder (`FILE_LIST_DIRECTORY`, `FILE_DELETE_CHILD`). As a
    /// standard account [`ordner_oeffnen`] opens it. A second open of this process may delete the folder through its parent; while
    /// the handle is held `std::fs::rename` and `std::fs::remove_dir` still end with 32, and after letting go both work (a sharing
    /// violation, not a missing right). Counter-check: with only `SYNCHRONIZE` for
    /// `BUILTIN\Users` the open fails with 5, so the way asks for `FILE_TRAVERSE` indeed. An elevated
    /// token holds full access through the administrators; then the counter-check opens, and the test says on stderr that the
    /// narrow case was not measured. The token itself says whether it is elevated ([`erhoeht`]), not the owner of a new file: an
    /// administrator with the full token whose new files get the own SID as owner (the hosted runner of the CI) holds that access
    /// as well.
    #[test]
    #[allow(clippy::print_stderr)]
    fn nur_durchqueren_reicht_zum_halten() {
        let basis = ordner();
        let erhoeht = erhoeht().expect("token");
        let o = basis.join("lauf");
        drop(eigen_anlegen(&o, Art::Ordner).expect("own folder"));
        let eigen = format!("*{}", eigene_sid().expect("own SID").text());
        icacls(
            &o,
            &[
                "/grant:r",
                "*S-1-5-32-545:(S,X)",
                "*S-1-5-18:(OI)(CI)(F)",
                "*S-1-5-32-544:(OI)(CI)(F)",
            ],
        );
        icacls(&o, &["/remove:g", &eigen]);
        let griff = ordner_oeffnen(&o).expect("open with traverse only");
        let (umbenannt, geloescht) = umbenennen_und_loeschen(&o);
        eprintln!(
            "nur_durchqueren_reicht_zum_halten: GEMESSEN erhoeht={erhoeht} gehalten: umbenennen {umbenannt}, loeschen {geloescht}"
        );
        assert_eq!(umbenannt, "Fehler Some(32)", "rename while held");
        assert_eq!(geloescht, "Fehler Some(32)", "delete while held");
        drop(griff);
        icacls(&o, &["/grant:r", "*S-1-5-32-545:(S)"]);
        let gegen = ordner_oeffnen(&o).map(drop);
        eprintln!(
            "nur_durchqueren_reicht_zum_halten: GEMESSEN erhoeht={erhoeht} nur SYNCHRONIZE: {gegen:?}"
        );
        if erhoeht {
            assert_eq!(gegen, Ok(()), "the administrators hold full access");
            eprintln!(
                "nur_durchqueren_reicht_zum_halten: NICHT GEMESSEN die Gegenprobe, das Token ist erhoeht; sie braucht ein Standardkonto"
            );
        } else {
            assert_eq!(gegen, Err(Fehler::Os(5)), "no FILE_TRAVERSE, no open");
        }
        let anders = basis.join("lauf-danach");
        std::fs::rename(&o, &anders).expect("rename after letting go");
        std::fs::remove_dir(&anders).expect("delete after letting go");
        let _ = std::fs::remove_dir_all(&basis);
    }

    /// `BUILTIN\Administrators`.
    pub(super) fn administratoren() -> Sid {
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

    /// The known folders of the system equal the variables of the environment of this test by `CompareStringOrdinal` without case
    /// (the system and the environment may spell `C:\WINDOWS` differently); both values are written to stderr.
    #[test]
    #[allow(clippy::print_stderr)]
    fn bekannte_ordner_gleich_der_umgebung() {
        for (name, gelesen, variable) in [
            ("profilordner", profilordner(), "USERPROFILE"),
            ("windows_ordner", windows_ordner(), "SystemRoot"),
            ("programme_ordner", programme_ordner(), "ProgramFiles"),
            ("programmdaten", programmdaten(), "ProgramData"),
            ("lokale_appdaten", lokale_appdaten(), "LOCALAPPDATA"),
        ] {
            let pfad = gelesen.unwrap_or_else(|e| panic!("{name}: {e:?}"));
            let text = pfad.to_str().expect("UTF-8");
            let umgebung = std::env::var(variable).expect("variable of the environment");
            eprintln!("winsys: GEMESSEN {name}={text:?} %{variable}%={umgebung:?}");
            assert!(
                gleich_ordinal(text, &umgebung),
                "{name}: {text:?} {umgebung:?}"
            );
            assert_eq!(pfad::form(&pfad), Ok(text));
        }
    }

    /// `pfad_gleich_ordinal` by the upper-case table of the system: `k` is `K`, `ß` is not `SS`. The pair `k` and KELVIN SIGN
    /// (U+212A) is only measured and written to stderr; the test does not decide it.
    #[test]
    #[allow(clippy::print_stderr)]
    fn pfad_gleich_ordinal_mit_gegenproben() {
        assert!(crate::pfad_gleich_ordinal("k", "K"));
        assert!(crate::pfad_gleich_ordinal(
            r"C:\heim\beispiel",
            r"c:\HEIM\Beispiel"
        ));
        assert!(!crate::pfad_gleich_ordinal("ß", "SS"));
        assert!(!crate::pfad_gleich_ordinal("ß", "ss"));
        assert!(!crate::pfad_gleich_ordinal(
            r"C:\heim\beispiel",
            r"C:\heim\beispiel\"
        ));
        let kelvin = crate::pfad_gleich_ordinal("k", "\u{212A}");
        eprintln!("winsys: GEMESSEN pfad_gleich_ordinal(k, U+212A)={kelvin}");
    }

    /// `ordner_oeffnen` follows a junction: the handle shows the target, and only `nicht_umgelenkt` on the handle refuses it. A
    /// file is `Art`, a missing folder `Fehlt`.
    #[test]
    fn ordner_oeffnen_folgt_links_ohne_umlenkpruefung() {
        let o = ordner();
        let g = crate::ordner_oeffnen(&o).expect("own folder");
        assert_eq!(nicht_umgelenkt(&o, &g), Ok(()));
        let innen = o.join("innen");
        drop(eigen_anlegen(&innen, Art::Ordner).expect("own folder"));
        let link = o.join("link");
        junction(&link, &innen);
        let gl = crate::ordner_oeffnen(&link).expect("the junction is followed");
        assert_eq!(
            nicht_umgelenkt(&link, &gl),
            Err(Fehler::Umgelenkt),
            "the caller sees the junction on the handle"
        );
        assert_eq!(
            nicht_umgelenkt(&innen, &gl),
            Ok(()),
            "the handle is the target"
        );
        let datei = o.join("datei");
        drop(eigen_anlegen(&datei, Art::Datei).expect("own file"));
        assert_eq!(crate::ordner_oeffnen(&datei).err(), Some(Fehler::Art));
        assert_eq!(
            crate::ordner_oeffnen(&o.join("fehlt")).err(),
            Some(Fehler::Fehlt)
        );
        drop((g, gl));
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
        // the variable `TEMP` may name the folder in a short 8.3 form (as on the hosted runners of the CI): the folder is opened
        // following that form, and its long final path is the one the probe uses
        let fremd = std::env::temp_dir().join(format!("winsys-fremd-{}", std::process::id()));
        std::fs::create_dir(&fremd).expect("folder");
        let fremd = PathBuf::from(
            kanonisch(&ordner_oeffnen(&fremd).expect("open"))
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

    /// The account of the platform service (H4, outer test of the review). It exists only where the service is installed, so
    /// the test is not part of the general run: the VM block runs it by name after the installation of the service, with
    /// `cargo test -p winsys --lib -- --ignored --exact sys::windows::tests::konto_der_plattform`. When it runs, a missing
    /// account makes it red with that message, it is never skipped.
    #[test]
    #[ignore = "VM only, after the installation of the platform service: cargo test -p winsys --lib -- --ignored --exact sys::windows::tests::konto_der_plattform"]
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
            crate::steuer_anfrage(&name, &besitzer, b"{\"op\":\"peer\"}"),
            Ok(b"{\"ok\":true}".to_vec())
        );
        assert_eq!(s.join().expect("server"), b"{\"op\":\"peer\"}\n");

        let name = pipe_name();
        let (besitzer, s) = pipe_server(&name, Antwort::Senden(b"{}\n".to_vec()));
        assert_ne!(besitzer, Sid::system());
        assert_eq!(
            crate::steuer_anfrage(&name, &Sid::system(), b"{}"),
            Err(Fehler::Besitzer)
        );
        assert_eq!(
            s.join().expect("server"),
            b"",
            "no byte before the owner check"
        );

        let name = pipe_name();
        let (besitzer, s) = pipe_server(&name, Antwort::Senden(vec![b'a'; 5000]));
        assert_eq!(
            crate::steuer_anfrage(&name, &besitzer, b"{}"),
            Err(Fehler::ZuLang)
        );
        let _ = s.join();

        let name = pipe_name();
        let (besitzer, s) = pipe_server(&name, Antwort::Senden(b"{}\n{}\n".to_vec()));
        assert_eq!(
            crate::steuer_anfrage(&name, &besitzer, b"{}"),
            Err(Fehler::ZuLang)
        );
        let _ = s.join();

        let name = pipe_name();
        let (besitzer, s) = pipe_server(&name, Antwort::Senden(b"{\"ok\":".to_vec()));
        assert_eq!(
            crate::steuer_anfrage(&name, &besitzer, b"{}"),
            Err(Fehler::Ende)
        );
        let _ = s.join();

        let name = pipe_name();
        let (besitzer, s) = pipe_server(&name, Antwort::Schweigen(Duration::from_secs(5)));
        let start = Instant::now();
        assert_eq!(
            crate::steuer_anfrage(&name, &besitzer, b"{}"),
            Err(Fehler::Frist)
        );
        let dauer = start.elapsed();
        assert!(
            dauer >= Duration::from_millis(2900) && dauer < Duration::from_secs(4),
            "{dauer:?}"
        );
        let _ = s.join();

        assert_eq!(
            crate::steuer_anfrage(
                &pipe_name(),
                &Sid::system(),
                &vec![b'a'; crate::ZEILE_MAX + 1]
            ),
            Err(Fehler::ZuLang)
        );
        assert_eq!(
            crate::steuer_anfrage(&pipe_name(), &Sid::system(), b"{}"),
            Err(Fehler::Fehlt)
        );
        assert_eq!(
            crate::steuer_anfrage(r"C:\Windows\win.ini", &Sid::system(), b"{}"),
            Err(Fehler::Form)
        );
        assert_eq!(
            crate::steuer_anfrage(&pipe_name(), &Sid::system(), b"{}\n"),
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
    /// a parent grant is not handed down. An old RX entry of the SID on a parent goes out when the parent grant is set or removed.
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
        // a parent with the old RX entry of the SID from a grant before (RA,S): removing the parent grant takes it out
        eine_freigabe(&g, &sid, freigabe::ELTERN_RX_ALT, true).expect("old entry");
        assert!(freigabe::hat(&liste_von(&o), &sid, freigabe::ELTERN_RX_ALT));
        eine_freigabe(&g, &sid, freigabe::ELTERN, false).expect("remove old entry");
        assert_eq!(liste_von(&o), vorher, "the old RX entry is gone");
        // and setting the parent grant puts (RA,S) in place of the old entry
        eine_freigabe(&g, &sid, freigabe::ELTERN_RX_ALT, true).expect("old entry");
        eine_freigabe(&g, &sid, freigabe::ELTERN, true).expect("replace");
        let l = liste_von(&o);
        assert!(freigabe::steht(&l, &sid, freigabe::ELTERN));
        assert!(!freigabe::hat(&l, &sid, freigabe::ELTERN_RX_ALT));
        assert_eq!(l.eintraege.len(), vorher.eintraege.len() + 1);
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

    /// The capability of the workbench has the form of a named capability and is the same on each call; the folder of a new
    /// container profile is a folder of the form of a Windows path, and its parent bears the name of the container (the folder
    /// of the profile, `Packages\<Name>`, which the plan gives to the container).
    #[test]
    fn faehigkeit_und_containerordner() {
        let k = faehigkeit_sid(crate::FAEHIGKEIT).expect("capability");
        assert!(k.ist_faehigkeit(), "{k:?}");
        assert_eq!(faehigkeit_sid(crate::FAEHIGKEIT), Ok(k.clone()));
        assert_ne!(faehigkeit_sid("werkbankAnders"), Ok(k));
        let name = test_name();
        let sid = profil_anlegen(&name).expect("profile");
        let ac = containerordner(&sid).expect("folder of the container");
        let text = ac.to_str().expect("text").to_owned();
        assert!(crate::windows_pfad(&text), "{text}");
        let profil = ac.parent().expect("parent");
        let letzter = profil.file_name().and_then(|n| n.to_str()).expect("name");
        assert!(winpfad::pfad_gleich(letzter, &name), "{text}");
        drop(
            kanonisch_oeffnen(profil, Art::Ordner, READ_CONTROL)
                .expect("the folder of the profile is there"),
        );
        assert_eq!(
            containerordner(&Sid::aus_text("S-1-15-2-1").expect("form")),
            Err(Fehler::Form)
        );
        assert_eq!(containerordner(&Sid::system()), Err(Fehler::Form));
        assert_eq!(profil_loeschen(&name), Ok(()));
    }

    /// The grants of a project on all three chains, carried out on a test folder: the plan of [`freigabe::plan`] is cut at the
    /// test folder `o`, which stands for the installer folder, so that no folder of the machine above it changes. Measured:
    /// without the entry of the installer the call ends with `Fehlt` before any change; a parent that only the chain of the
    /// program folder needs (`werkzeuge`) and the program folder end with `NichtFreigegeben` before any change while
    /// `ALL APPLICATION PACKAGES` lacks `(RA,S)` there, or RX with inheritance on the program folder; with those entries
    /// each parent of the chains of work folder and container carries exactly one entry `(RA,S)` of the capability, the folder
    /// of the container profile one of the container, an old RX of the container on a parent goes out, and `werkzeuge` and the
    /// program folder keep their descriptors byte for byte; setting twice changes nothing; removing takes out the entries of
    /// the container only and leaves `werkzeuge` and the program folder as they are. Counter probes: `ALL APPLICATION
    /// PACKAGES`, a container SID as capability, a junction as program folder.
    #[test]
    #[allow(clippy::too_many_lines)]
    fn freigaben_des_projekts_mit_gegenproben() {
        let o = ordner();
        let arbeit = o.join("projekt");
        let werkzeuge = o.join("werkzeuge");
        let programm = werkzeuge.join("node");
        let pakete = o.join("pakete");
        let profil = pakete.join("wb.0");
        let ac = profil.join("AC");
        for p in [&arbeit, &programm, &ac] {
            std::fs::create_dir_all(p).expect("folder");
        }
        let text = |p: &Path| p.to_str().expect("text").to_owned();
        let sid = Sid::aus_text("S-1-15-2-11-22-33-44-55-66-78").expect("form");
        let k = Sid::aus_text("S-1-15-3-1024-11-22-33-44-55-66-77-88").expect("form");
        let o_text = text(&o);
        let plan_von = |programm: &Path| -> Result<Vec<freigabe::Schritt>, Fehler> {
            Ok(freigabe::plan(
                &text(&arbeit),
                &[&text(programm)],
                &[],
                &text(&ac),
                &[&o_text],
            )?
            .into_iter()
            .filter(|s| s.pfad.starts_with(&o_text))
            .collect())
        };
        let plan = plan_von(&programm).expect("plan");
        let kurz: Vec<(String, freigabe::Wer)> =
            plan.iter().map(|s| (s.pfad.clone(), s.wer)).collect();
        assert_eq!(
            kurz,
            vec![
                (o_text.clone(), freigabe::Wer::Installer),
                (text(&werkzeuge), freigabe::Wer::Geprueft),
                (text(&pakete), freigabe::Wer::Faehigkeit),
                (text(&profil), freigabe::Wer::Container),
                (text(&programm), freigabe::Wer::Geprueft),
                (text(&arbeit), freigabe::Wer::Container),
            ]
        );
        let alle = [&o, &werkzeuge, &pakete, &profil, &programm, &arbeit];
        let listen = || alle.map(|p| liste_von(p));
        let roh = || [&werkzeuge, &programm].map(|p| beschreibung_von_pfad(p));
        let vorher = listen();

        // without the entry of the installer: Fehlt, and nothing changed
        assert_eq!(plan_ausfuehren(&sid, &k, &plan, true), Err(Fehler::Fehlt));
        assert_eq!(listen(), vorher, "nothing changed");

        // the installer writes its entry on `o`
        let g = kanonisch_oeffnen(&o, Art::Ordner, READ_CONTROL | WRITE_DAC).expect("open");
        eine_freigabe(&g, &k, freigabe::ELTERN, true).expect("installer");
        drop(g);

        // the parent of only the program folder without (RA,S) for the container, then the program folder without RX with
        // inheritance: NichtFreigegeben, and nothing changed
        let davor = listen();
        assert_eq!(
            plan_ausfuehren(&sid, &k, &plan, true),
            Err(Fehler::NichtFreigegeben)
        );
        assert_eq!(listen(), davor, "nothing changed");
        icacls(&werkzeuge, &["/grant", "*S-1-15-2-1:(RA,S)"]);
        let davor = listen();
        assert_eq!(
            plan_ausfuehren(&sid, &k, &plan, true),
            Err(Fehler::NichtFreigegeben)
        );
        assert_eq!(listen(), davor, "nothing changed");
        icacls(&programm, &["/grant", "*S-1-15-2-1:(OI)(CI)(RX)"]);

        // an old RX of the container on a parent of the capability, from a grant before
        let g = kanonisch_oeffnen(&pakete, Art::Ordner, READ_CONTROL | WRITE_DAC).expect("open");
        eine_freigabe(&g, &sid, freigabe::ELTERN_RX_ALT, true).expect("old entry");
        drop(g);

        let vor_6d = listen();
        let roh_vor_6d = roh();
        assert_eq!(plan_ausfuehren(&sid, &k, &plan, true), Ok(()));
        let gesetzt = listen();
        gesetzt_pruefen(&gesetzt, &vor_6d, &sid, &k);
        assert_eq!(
            roh(),
            roh_vor_6d,
            "werkzeuge and program folder byte for byte"
        );
        assert_eq!(plan_ausfuehren(&sid, &k, &plan, true), Ok(()), "idempotent");
        assert_eq!(listen(), gesetzt, "no double entry");

        // removing: the entries of the container go, those of the capability stay; werkzeuge and the program folder stay
        assert_eq!(plan_ausfuehren(&sid, &k, &plan, false), Ok(()));
        let entfernt = listen();
        for (i, l) in entfernt.iter().enumerate() {
            assert_eq!(zahl(l, &sid), 0, "{:?}", alle[i]);
        }
        for i in [0, 2] {
            assert_eq!(
                zahl(&entfernt[i], &k),
                1,
                "{:?}: the entry of the capability stays",
                alle[i]
            );
        }
        assert_eq!(roh(), roh_vor_6d, "werkzeuge and program folder untouched");
        assert_eq!(
            [&entfernt[3], &entfernt[5]],
            [&vorher[3], &vorher[5]],
            "profile and work folder as before"
        );
        assert_eq!(
            plan_ausfuehren(&sid, &k, &plan, false),
            Ok(()),
            "repeatable"
        );
        assert_eq!(listen(), entfernt);

        // counter probes
        form_gegenproben(&sid, &k, &plan);
        let link = o.join("link");
        junction(&link, &programm);
        let mit_link = plan_von(&link).expect("plan");
        let davor = listen();
        assert_eq!(
            plan_ausfuehren(&sid, &k, &mit_link, true),
            Err(Fehler::Umgelenkt)
        );
        assert_eq!(
            listen(),
            davor,
            "nothing changed before the redirection was found"
        );
        let _ = std::fs::remove_dir(&link);
        let _ = std::fs::remove_dir_all(&o);
    }

    /// Owner, group and list of the folder `pfad` as the system gives them, for a comparison byte for byte.
    fn beschreibung_von_pfad(pfad: &Path) -> Vec<u32> {
        let g = kanonisch_oeffnen(pfad, Art::Ordner, READ_CONTROL).expect("open");
        beschreibung_ganz(&g).expect("descriptor")
    }

    /// Step 6d on a program folder and on a parent of only its chain (decision of the orchestrator, 11.12.2026): the access
    /// check of the system decides, and 6d never writes there, neither when it sets nor when it removes the grants (D: the
    /// descriptor byte for byte before and after every call). The cases of the order:
    ///
    /// - A: RX with inheritance `(OI)(CI)` for `ALL APPLICATION PACKAGES` passes, and so does the same for `ALL RESTRICTED
    ///   APPLICATION PACKAGES`.
    /// - B: without such an entry: `NichtFreigegeben`.
    /// - C: a denial for `ALL APPLICATION PACKAGES`, for the container SID or for the capability, beside the allowing entry:
    ///   `NichtFreigegeben`.
    /// - D: see above.
    /// - E: the old form of the step (a grant of the container) takes the folder of B and writes its list.
    ///
    /// Further: RX without inheritance, or for files only, is not enough for a program folder; `(RA,S)` is enough for a parent
    /// and not for a program folder.
    #[test]
    #[allow(clippy::print_stderr)]
    fn programmordner_pruefung_mit_gegenproben() {
        let o = ordner();
        let p = o.join("programm");
        std::fs::create_dir(&p).expect("folder");
        let pfad = p.to_str().expect("text").to_owned();
        let sid = Sid::aus_text("S-1-15-2-11-22-33-44-55-66-80").expect("form");
        let k = Sid::aus_text("S-1-15-3-1024-11-22-33-44-55-66-77-89").expect("form");
        let schritt = |wer, f| freigabe::Schritt {
            pfad: pfad.clone(),
            wer,
            f,
        };
        let programm = schritt(freigabe::Wer::Geprueft, freigabe::PROGRAMM);
        let eltern = schritt(freigabe::Wer::Geprueft, freigabe::ELTERN);
        let pruefer = Pruefer::neu(&sid, &k).expect("access check");
        let darf = |s: &freigabe::Schritt| {
            let g = kanonisch_oeffnen(&p, Art::Ordner, READ_CONTROL).expect("open");
            container_darf(&pruefer, &g, s).expect("check")
        };
        // 6d on the one folder, set and removed: the result of setting, and the descriptor stays byte for byte (D)
        let sechs_d = |s: &freigabe::Schritt| {
            let vorher = beschreibung_von_pfad(&p);
            let r = plan_ausfuehren(&sid, &k, std::slice::from_ref(s), true);
            assert_eq!(beschreibung_von_pfad(&p), vorher, "D: set wrote {s:?}");
            assert_eq!(
                plan_ausfuehren(&sid, &k, std::slice::from_ref(s), false),
                Ok(())
            );
            assert_eq!(beschreibung_von_pfad(&p), vorher, "D: remove wrote {s:?}");
            r
        };
        let ac = "*S-1-15-2-1";
        let lpac = "*S-1-15-2-2";

        // B: no entry for the container
        assert!(!darf(&programm));
        assert!(!darf(&eltern));
        assert_eq!(sechs_d(&programm), Err(Fehler::NichtFreigegeben));
        assert_eq!(sechs_d(&eltern), Err(Fehler::NichtFreigegeben));

        // A: ALL APPLICATION PACKAGES, RX with inheritance
        icacls(&p, &["/grant", &format!("{ac}:(OI)(CI)(RX)")]);
        assert!(darf(&programm));
        assert!(darf(&eltern));
        assert_eq!(sechs_d(&programm), Ok(()));
        assert_eq!(sechs_d(&eltern), Ok(()));

        // C: a denial for ALL APPLICATION PACKAGES, the container SID or the capability beside an allowing entry of ANOTHER SID.
        // `icacls /deny` also takes the denied rights out of an explicit grant of the same SID (in the VM on 13.12.2026 the
        // grant of ALL APPLICATION PACKAGES lost X and stayed without it after `/remove:d`), so a denial beside a grant of its
        // own SID would refuse without the denial itself counting. Each case writes the list it judges.
        icacls(&p, &["/remove:g", ac]);
        let container = format!("*{}", sid.text());
        let faehigkeit = format!("*{}", k.text());
        for (erlaubt, verboten) in [
            (container.as_str(), ac),
            (ac, container.as_str()),
            (ac, faehigkeit.as_str()),
        ] {
            icacls(&p, &["/grant", &format!("{erlaubt}:(OI)(CI)(RX)")]);
            assert!(darf(&programm), "allowed by {erlaubt}");
            icacls(&p, &["/deny", &format!("{verboten}:(OI)(CI)(X)")]);
            let r = darf(&programm);
            eprintln!(
                "programmordner: GEMESSEN C erlaubt={erlaubt} verboten={verboten} darf={r} liste={}",
                liste_text(&p)
            );
            assert!(!r, "C: {verboten} beside {erlaubt}");
            assert_eq!(
                sechs_d(&programm),
                Err(Fehler::NichtFreigegeben),
                "C: {verboten} beside {erlaubt}"
            );
            icacls(&p, &["/remove:d", verboten]);
            assert!(darf(&programm), "without the denial: {verboten}");
            icacls(&p, &["/remove:g", erlaubt]);
        }
        assert!(!darf(&programm));

        // ALL RESTRICTED APPLICATION PACKAGES alone, RX with inheritance: the access check (AuthZ) refuses it for a normal app
        // container, while the system itself grants reading through it (measured in the VM on 13.12.2026 with a real app
        // container process). The check is stricter than the system here, which fails closed; no step of the product relies on
        // such an entry alone (the package writes it together with `AC`)
        icacls(&p, &["/grant", &format!("{lpac}:(OI)(CI)(RX)")]);
        assert!(!darf(&programm));
        assert_eq!(sechs_d(&programm), Err(Fehler::NichtFreigegeben));
        icacls(&p, &["/remove:g", lpac]);

        // RX on the folder alone: enough for a parent, not for a program folder
        icacls(&p, &["/grant", &format!("{ac}:(RX)")]);
        assert!(darf(&eltern));
        assert!(!darf(&programm));
        assert_eq!(sechs_d(&programm), Err(Fehler::NichtFreigegeben));
        // and for files only (no folder inside gets it): not enough for a program folder
        icacls(&p, &["/grant", &format!("{ac}:(OI)(IO)(RX)")]);
        assert!(!darf(&programm));
        icacls(&p, &["/remove:g", ac]);
        // (RA,S): enough for a parent only
        icacls(&p, &["/grant", &format!("{ac}:(RA,S)")]);
        assert!(darf(&eltern));
        assert!(!darf(&programm));
        assert_eq!(sechs_d(&eltern), Ok(()));
        icacls(&p, &["/remove:g", ac]);
        assert!(!darf(&eltern));

        // E: the old form of the step takes the folder of B and writes its list
        let alt = schritt(freigabe::Wer::Container, freigabe::PROGRAMM);
        let vorher = beschreibung_von_pfad(&p);
        assert_eq!(
            plan_ausfuehren(&sid, &k, std::slice::from_ref(&alt), true),
            Ok(()),
            "E: the old form accepts the folder of B"
        );
        assert_ne!(beschreibung_von_pfad(&p), vorher, "E: and writes it");
        let _ = std::fs::remove_dir_all(&o);
    }

    /// A descriptor from its SDDL text, as the system reads it (`ConvertStringSecurityDescriptorToSecurityDescriptorW`), aligned.
    fn sddl(text: &str) -> Vec<u32> {
        use windows_sys::Win32::Security::Authorization::{
            ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
        };
        let w = breit(text).expect("text");
        let mut sd: PSECURITY_DESCRIPTOR = ptr::null_mut();
        let mut n = 0_u32;
        // SAFETY: `w` ends with NUL and lives for the call; `sd` and `n` live for it. The result is checked before `sd` is read;
        // the system wrote a self-relative descriptor of `n` bytes, which is copied and then freed once with LocalFree, as the
        // documentation asks.
        let kopie = unsafe {
            let ok = ConvertStringSecurityDescriptorToSecurityDescriptorW(
                w.as_ptr(),
                SDDL_REVISION_1,
                &raw mut sd,
                &raw mut n,
            ) != 0;
            assert!(ok && !sd.is_null(), "SDDL {text}");
            let kopie = std::slice::from_raw_parts(sd.cast::<u8>(), n as usize).to_vec();
            LocalFree(sd);
            kopie
        };
        ausgerichtet(&kopie)
    }

    /// The lists measured in the Windows VM after an installation of the package, as SDDL (decision of the orchestrator,
    /// 11.12.2026: `ALL APPLICATION PACKAGES` or `ALL RESTRICTED APPLICATION PACKAGES` with RX is enough on program folders and
    /// their parents; no entry of the capability is asked there):
    ///
    /// - `C:\Program Files` (owner `TrustedInstaller`, no entry of the capability) passes as a parent of only the program chain;
    ///   the same list without the entries of `AC` and `S-1-15-2-2` does not.
    /// - The product folder and its `bin` as the package writes them today (without `AC`) do not pass; with the entries of the
    ///   new package (`(A;OICI;0x1200a9;;;AC)` and `(A;OICI;0x1200a9;;;S-1-15-2-2)`, in `bin` inherited) they pass as program
    ///   folder and as parent. The entry of `AC` alone is enough. The entry of `S-1-15-2-2` alone is not for the access check
    ///   (`AuthZ`), while the system itself grants a normal app container reading through it (measured in the VM on 13.12.2026
    ///   with a real app container process): the check is stricter than the system there and fails closed. No step of the product
    ///   relies on that entry alone; the package writes both.
    #[test]
    fn gemessene_listen_der_installation() {
        const TI: &str = "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464";
        let program_files = format!(
            "O:{TI}G:{TI}D:PAI(A;OICIIO;GA;;;CO)(A;OICIIO;GA;;;SY)(A;;0x1301bf;;;SY)(A;OICIIO;GA;;;BA)(A;;0x1301bf;;;BA)\
             (A;OICIIO;GXGR;;;BU)(A;;0x1200a9;;;BU)(A;CIIO;GA;;;{TI})(A;;FA;;;{TI})(A;;0x1200a9;;;AC)(A;OICIIO;GXGR;;;AC)\
             (A;;0x1200a9;;;S-1-15-2-2)(A;OICIIO;GXGR;;;S-1-15-2-2)"
        );
        let ohne_pakete = program_files.replace(
            "(A;;0x1200a9;;;AC)(A;OICIIO;GXGR;;;AC)(A;;0x1200a9;;;S-1-15-2-2)(A;OICIIO;GXGR;;;S-1-15-2-2)",
            "",
        );
        assert_ne!(ohne_pakete, program_files);
        let produkt = "O:BAG:SYD:P(A;OICI;0x1200a9;;;OW)(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)";
        let bin = "O:SYG:SYD:(A;OICIID;FA;;;SY)(A;OICIID;FA;;;BA)(A;OICIID;0x1200a9;;;BU)(A;OICIID;0x1200a9;;;OW)";
        let sid = Sid::aus_text("S-1-15-2-11-22-33-44-55-66-81").expect("form");
        let k = faehigkeit_sid(crate::FAEHIGKEIT).expect("capability");
        let pruefer = Pruefer::neu(&sid, &k).expect("access check");
        let schritt = |f| freigabe::Schritt {
            pfad: r"C:\Program Files\x".to_owned(),
            wer: freigabe::Wer::Geprueft,
            f,
        };
        let eltern = schritt(freigabe::ELTERN);
        let programm = schritt(freigabe::PROGRAMM);
        let darf = |text: &str, s: &freigabe::Schritt| {
            beschreibung_darf(&pruefer, sddl(text), s).expect("check")
        };

        assert!(
            darf(&program_files, &eltern),
            "C:\\Program Files as measured"
        );
        assert!(!darf(&ohne_pakete, &eltern), "without AC and S-1-15-2-2");
        for (text, name) in [(produkt, "product folder"), (bin, "bin")] {
            assert!(!darf(text, &eltern), "{name} today");
            assert!(!darf(text, &programm), "{name} today");
        }
        let ac = "(A;OICI;0x1200a9;;;AC)";
        let arap = "(A;OICI;0x1200a9;;;S-1-15-2-2)";
        for zusatz in [format!("{ac}{arap}"), ac.to_owned()] {
            let produkt_neu = format!("{produkt}{zusatz}");
            let bin_neu = format!("{bin}{}", zusatz.replace("OICI;", "OICIID;"));
            assert!(darf(&produkt_neu, &eltern), "product folder with {zusatz}");
            assert!(
                darf(&produkt_neu, &programm),
                "product folder with {zusatz}"
            );
            assert!(darf(&bin_neu, &programm), "bin with {zusatz}");
        }
        // a denial for the container beside a grant: refused before the access check, the list of the Windows VM of 13.12.2026
        // (`(D;OICI;WP;;;AC)` beside the grant of the container SID) among them; the access check alone granted it. Counter
        // probe: the same denial for another user denies nothing the container needs here.
        let eigen = format!("(A;OICI;0x1200a9;;;{})", sid.text());
        for verbot in [
            "(D;OICI;WP;;;AC)".to_owned(),
            "(D;OICI;WP;;;S-1-15-2-2)".to_owned(),
            format!("(D;OICI;WP;;;{})", sid.text()),
            format!("(D;OICI;WP;;;{})", k.text()),
            "(D;OICIIO;WP;;;AC)".to_owned(),
        ] {
            for erlaubt in [eigen.as_str(), ac] {
                let text =
                    format!("O:BAG:SYD:P{verbot}{erlaubt}(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)");
                assert!(!darf(&text, &eltern), "{text}");
                assert!(!darf(&text, &programm), "{text}");
            }
        }
        for erlaubt in [eigen.as_str(), ac] {
            let text = format!(
                "O:BAG:SYD:P(D;OICI;WP;;;S-1-5-21-1-2-3-1234){erlaubt}(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)"
            );
            assert!(darf(&text, &eltern), "{text}");
            let ohne = format!("O:BAG:SYD:P{erlaubt}(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)");
            assert!(darf(&ohne, &programm), "{ohne}");
        }
        // `S-1-15-2-2` alone: refused by the check (stricter than the system, see above)
        let produkt_arap = format!("{produkt}{arap}");
        let bin_arap = format!("{bin}{}", arap.replace("OICI;", "OICIID;"));
        assert!(!darf(&produkt_arap, &eltern), "product folder with {arap}");
        assert!(
            !darf(&produkt_arap, &programm),
            "product folder with {arap}"
        );
        assert!(!darf(&bin_arap, &programm), "bin with {arap}");
    }

    /// The entries of `s` on `l` that are not inherited.
    fn zahl(l: &liste::Liste, s: &Sid) -> usize {
        l.eintraege
            .iter()
            .filter(|e| e.sid.as_ref() == Some(s) && e.flags & liste::GEERBT == 0)
            .count()
    }

    /// The lists after setting, in the order o, werkzeuge, pakete, profile, program, work folder: each parent of the capability
    /// (o, pakete) carries exactly one entry `(RA,S)` without inheritance of `k` and none of `sid`; the profile one of `sid`; the
    /// work folder its grant of `sid` and none of `k`; werkzeuge and the program folder their lists of `vor` (checked only).
    fn gesetzt_pruefen(gesetzt: &[liste::Liste; 6], vor: &[liste::Liste; 6], sid: &Sid, k: &Sid) {
        let [lo, lw, lp, lprofil, lprogramm, larbeit] = gesetzt;
        for (l, name) in [(lo, "o"), (lp, "pakete")] {
            assert!(freigabe::hat(l, k, freigabe::ELTERN), "{name}");
            assert_eq!(zahl(l, k), 1, "{name}: exactly one entry of the capability");
            assert_eq!(zahl(l, sid), 0, "{name}: no entry of the container");
            let e = l
                .eintraege
                .iter()
                .find(|e| e.sid.as_ref() == Some(k))
                .expect("entry");
            assert_eq!(
                (e.flags, e.maske),
                (0, 0x0010_0080),
                "{name}: (RA,S) without inheritance"
            );
        }
        assert_eq!(lw, &vor[1], "werkzeuge: checked only");
        assert_eq!(lprogramm, &vor[4], "program folder: checked only");
        assert_eq!(zahl(lprogramm, sid), 0);
        assert!(freigabe::hat(lprofil, sid, freigabe::ELTERN));
        assert_eq!((zahl(lprofil, sid), zahl(lprofil, k)), (1, 0));
        assert!(freigabe::hat(larbeit, sid, freigabe::ARBEIT));
        assert_eq!(
            zahl(lprogramm, k) + zahl(larbeit, k),
            0,
            "the capability gets no further right"
        );
    }

    /// `ALL APPLICATION PACKAGES`, a container SID as capability and SYSTEM end with `Form` before any change.
    fn form_gegenproben(sid: &Sid, k: &Sid, plan: &[freigabe::Schritt]) {
        let aap = Sid::aus_text("S-1-15-2-1").expect("form");
        assert_eq!(plan_ausfuehren(&aap, k, plan, true), Err(Fehler::Form));
        assert_eq!(plan_ausfuehren(sid, sid, plan, true), Err(Fehler::Form));
        assert_eq!(
            plan_ausfuehren(&Sid::system(), k, plan, true),
            Err(Fehler::Form)
        );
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

    /// A handle value the test fixes, for the case of no valid handle.
    struct FesterGriff(RawHandle);

    impl AsRawHandle for FesterGriff {
        fn as_raw_handle(&self) -> RawHandle {
            self.0
        }
    }

    /// The pure reading of `signal` takes the values the system names (`WAIT_OBJECT_0`, `WAIT_TIMEOUT`, `WAIT_ABANDONED`, `WAIT_FAILED`);
    /// a running process is not signaled (asked without waiting and after a short wait), an ended one is, and no valid handle gives
    /// no answer.
    #[test]
    fn prozess_signalisiert_laufend_beendet_und_ohne_griff() {
        use windows_sys::Win32::Foundation::WAIT_FAILED;
        assert_eq!(crate::signal::urteil(WAIT_OBJECT_0), Some(true));
        assert_eq!(crate::signal::urteil(WAIT_TIMEOUT), Some(false));
        assert_eq!(crate::signal::urteil(WAIT_ABANDONED), None);
        assert_eq!(crate::signal::urteil(WAIT_FAILED), None);
        let mut kind = Command::new("ping")
            .args(["-n", "30", "127.0.0.1"])
            .stdout(Stdio::null())
            .spawn()
            .expect("a running process");
        assert_eq!(prozess_signalisiert(&kind, Duration::ZERO), Some(false));
        assert_eq!(
            prozess_signalisiert(&kind, Duration::from_millis(100)),
            Some(false)
        );
        kind.kill().expect("ended");
        assert_eq!(
            prozess_signalisiert(&kind, Duration::from_secs(10)),
            Some(true),
            "the process object of the ended process is signaled"
        );
        assert_eq!(prozess_signalisiert(&kind, Duration::ZERO), Some(true));
        kind.wait().expect("collected");
        assert_eq!(
            prozess_signalisiert(&FesterGriff(ptr::null_mut()), Duration::ZERO),
            None,
            "a null handle is no answer"
        );
    }

    /// `prozess_lebt`: the own process and a running child live; the child after `kill` and `wait` does not (its id names no
    /// process any more, or one with another exit code than `STILL_ACTIVE`).
    #[test]
    fn prozess_lebt_eigener_laufender_und_beendeter() {
        assert_eq!(prozess_lebt(std::process::id()), Some(true));
        let mut kind = Command::new("ping")
            .args(["-n", "30", "127.0.0.1"])
            .stdout(Stdio::null())
            .spawn()
            .expect("a running process");
        let pid = kind.id();
        assert_eq!(prozess_lebt(pid), Some(true));
        kind.kill().expect("ended");
        kind.wait().expect("collected");
        drop(kind);
        assert_eq!(prozess_lebt(pid), Some(false));
    }

    /// The handler for console events notes the first of the three events for `konsolenereignis` and leaves the others to the
    /// system: before any event the answer is `None`, then the first event stays, and an event of another kind is not taken
    /// (the handler answers 0). `CTRL_CLOSE_EVENT` is not tried here, as its handler waits 4.5 s. This test is the only one that
    /// touches the note of the process.
    #[test]
    fn konsolenereignis_haelt_das_erste_ereignis() {
        use windows_sys::Win32::System::Console::{CTRL_BREAK_EVENT, CTRL_C_EVENT};
        assert_eq!(konsolenereignis(), None);
        assert_eq!(
            konsole_halter(5),
            0,
            "an event of another kind is left to the system"
        );
        assert_eq!(konsolenereignis(), None);
        assert_eq!(konsole_halter(CTRL_BREAK_EVENT), 1);
        assert_eq!(konsolenereignis(), Some(CTRL_BREAK_EVENT));
        assert_eq!(konsole_halter(CTRL_C_EVENT), 1);
        assert_eq!(
            konsolenereignis(),
            Some(CTRL_BREAK_EVENT),
            "the first event stays"
        );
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

    /// The case of a git call of the host whose helper starts a child that outlives the time limit (contract start, OPEN 83;
    /// contract windows-einschluss, case `win-g-enkel-frist`). The helper starts its child at once, before it does anything else;
    /// as the process starts suspended and goes on only in the job, the child is in the job too. Two ends of the call: the helper
    /// is still running at the limit, or it ended within the limit and left its child running. In both, after the drop of the job
    /// no process of the call is alive in the list of processes. The counter-probe without a job is in `hilfsjob_mit_gegenprobe`.
    #[test]
    fn ein_enkel_ueber_die_frist_endet_mit_dem_job() {
        for (befehl, helfer_endet) in [
            (
                "start /b ping -n 60 127.0.0.1 > nul & ping -n 60 127.0.0.1 > nul",
                false,
            ),
            ("start /b ping -n 60 127.0.0.1 > nul", true),
        ] {
            let mut c = Command::new("cmd");
            c.args(["/c", befehl]);
            let mut job = im_job_starten(&mut c).expect("in a job");
            let pid = job.kind().id();
            let mut enkel = Vec::new();
            for _ in 0..50 {
                enkel = kinder_von(pid);
                if !enkel.is_empty() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            assert!(!enkel.is_empty(), "the helper started its child: {befehl}");
            // the time limit of the call: one second
            std::thread::sleep(Duration::from_secs(1));
            let lebt = job.kind().try_wait().expect("state").is_none();
            assert_eq!(lebt, !helfer_endet, "{befehl}");
            for e in &enkel {
                assert!(!endet(*e, 0), "the child outlives the limit: {befehl}");
            }
            drop(job);
            assert!(endet(pid, 5000), "the helper ends with the job: {befehl}");
            for e in enkel {
                assert!(endet(e, 5000), "its child ends with the job: {befehl}");
            }
        }
    }

    /// The variables of [`kanal_kind`]: the one of the channel, and the value of a second inheritable handle the list does not name.
    const KANAL_VARIABLE: &str = "WB_WINSYS_TEST_KANAL";
    const KOEDER_VARIABLE: &str = "WB_WINSYS_TEST_KOEDER";
    /// The exit code of [`kanal_kind`] when everything holds; no Win32 error that a failed start could give by chance.
    const KANAL_GUT: i32 = 42;

    /// The child of [`kanal_mit_gegenprobe`], not a test of its own: with the variable set it reads the channel up to its end and ends
    /// with [`KANAL_GUT`] for 32 times `a`, no own write end (the read ends) and without the second handle; 43 and 44 name what
    /// differs. This process lies in no app container, so the question for a handle that is not open only gives an error.
    #[test]
    #[ignore = "the child of kanal_mit_gegenprobe; that case starts it"]
    fn kanal_kind() {
        use std::io::Read;
        use windows_sys::Win32::System::Pipes::PeekNamedPipe;
        let zahl = |n: &str| {
            std::env::var(n)
                .ok()
                .and_then(|w| w.parse::<usize>().ok())
                .map(ptr::with_exposed_provenance_mut::<std::ffi::c_void>)
        };
        let (Some(kanal), Some(koeder)) = (zahl(KANAL_VARIABLE), zahl(KOEDER_VARIABLE)) else {
            return;
        };
        // an own handle of this process may carry the same number: only the content of the second pipe counts
        let mut inhalt = [0_u8; 8];
        // SAFETY: `inhalt` lives for the call and is given with its size; a number that names no open handle or no pipe only gives an
        // error here, outside the app container.
        let geerbt = unsafe {
            PeekNamedPipe(
                koeder,
                inhalt.as_mut_ptr().cast(),
                8,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
            )
        } != 0
            && inhalt == [b'b'; 8];
        // SAFETY: the parent handed this process exactly this handle; nothing else here owns it.
        let mut lesen = unsafe { File::from_raw_handle(kanal.cast()) };
        let mut text = Vec::new();
        let gelesen = lesen.read_to_end(&mut text).is_ok() && text == [b'a'; 32];
        std::process::exit(if !gelesen {
            43
        } else if geerbt {
            44
        } else {
            KANAL_GUT
        });
    }

    /// The start with a channel (addendum "Kanal der Marke", section 5 point 1): the child reads the value up to the end of the pipe,
    /// does not get another inheritable handle of this process, and ends with its code; the read end is closed here afterwards.
    /// Counter probe: a start of `std` with the same second handle inherits it. A missing program is refused, and a process with a
    /// channel ends with its job.
    #[test]
    fn kanal_mit_gegenprobe() {
        let programm = std::env::current_exe().expect("own program");
        let argv: Vec<String> = [
            programm.to_str().expect("text"),
            "--ignored",
            "--exact",
            "sys::windows::tests::kanal_kind",
            "--test-threads=1",
        ]
        .map(str::to_owned)
        .to_vec();
        // the second handle: an inheritable copy of the read end of another pipe
        let (koeder, mut koeder_schreiben) = std::io::pipe().expect("pipe");
        std::io::Write::write_all(&mut koeder_schreiben, &[b'b'; 8]).expect("write");
        let koeder = OwnedHandle::from(koeder);
        vererbbar(&koeder).expect("inheritable");
        let system = std::env::var("SystemRoot").expect("SystemRoot");
        let umgebung = [
            ("SystemRoot".to_owned(), system.clone()),
            (KOEDER_VARIABLE.to_owned(), griffwert(&koeder).to_string()),
        ];
        let ordner = std::env::temp_dir();
        let starten = |argv: &[String], umgebung: &[(String, String)]| {
            crate::im_job_starten_mit_kanal(argv, &ordner, umgebung, KANAL_VARIABLE, &[b'a'; 32])
        };
        let mut job = starten(&argv, &umgebung).expect("with a channel");
        assert!(job.id() != 0);
        assert_eq!(job.warten(), Some(KANAL_GUT));
        // counter probe: `std` hands every inheritable handle on, so the child sees the second one (44)
        let (lesen, mut schreiben) = std::io::pipe().expect("pipe");
        std::io::Write::write_all(&mut schreiben, &[b'a'; 32]).expect("write");
        drop(schreiben);
        let lesen = OwnedHandle::from(lesen);
        vererbbar(&lesen).expect("inheritable");
        let code = Command::new(&argv[0])
            .args(&argv[1..])
            .env(KOEDER_VARIABLE, griffwert(&koeder).to_string())
            .env(KANAL_VARIABLE, griffwert(&lesen).to_string())
            .status()
            .expect("spawn")
            .code();
        assert_eq!(code, Some(44));
        // the variable of the channel must not stand in the environment already; a missing program is refused
        let doppelt = [(KANAL_VARIABLE.to_owned(), "4".to_owned())];
        assert_eq!(starten(&argv, &doppelt).err(), Some(Fehler::Form));
        let fehlt = [r"C:\winsys-gibt-es-nicht\x.exe".to_owned()];
        assert_eq!(starten(&fehlt, &umgebung).err(), Some(Fehler::Fehlt));
        // it ends with its job, and `beenden` ends it too
        let ping = [
            format!(r"{system}\System32\PING.EXE"),
            "-n".to_owned(),
            "30".to_owned(),
            "127.0.0.1".to_owned(),
        ];
        let job = starten(&ping, &umgebung).expect("ping");
        let pid = job.id();
        assert!(!endet(pid, 1000), "it runs");
        drop(job);
        assert!(endet(pid, 5000), "it ends with its job");
        let mut job = starten(&ping, &umgebung).expect("ping");
        job.beenden();
        assert_eq!(job.warten(), Some(1));
    }

    // ---- Time limit of the caller, exclusive TCP listener, window station and desktop -----------------------------------------

    /// The time limit of the caller holds for connecting, writing and reading together (review H5), and a cancelled read ends
    /// within the limit plus [`ABBRUCH_NACHFRIST`] (review H7). Probes: an answer within a long limit; a silent service with a
    /// short limit; a busy pipe whose one instance another client holds (the wait for the pipe ends with the limit); a limit of
    /// zero.
    #[test]
    fn steuer_pipe_mit_eigener_frist() {
        let name = pipe_name();
        let (besitzer, s) = pipe_server(&name, Antwort::Senden(b"{}\n".to_vec()));
        assert_eq!(
            crate::steuer_anfrage_mit_frist(&name, &besitzer, b"{}", Duration::from_secs(10)),
            Ok(b"{}".to_vec())
        );
        let _ = s.join();

        let name = pipe_name();
        let (besitzer, s) = pipe_server(&name, Antwort::Schweigen(Duration::from_secs(3)));
        let start = Instant::now();
        assert_eq!(
            crate::steuer_anfrage_mit_frist(&name, &besitzer, b"{}", Duration::from_millis(500)),
            Err(Fehler::Frist)
        );
        let dauer = start.elapsed();
        assert!(
            dauer >= Duration::from_millis(450)
                && dauer < Duration::from_millis(800) + ABBRUCH_NACHFRIST,
            "{dauer:?}"
        );
        let _ = s.join();

        let name = pipe_name();
        let (besitzer, s) = pipe_server(&name, Antwort::Schweigen(Duration::ZERO));
        let erster = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&name)
            .expect("the first client holds the one instance");
        let start = Instant::now();
        assert_eq!(
            crate::steuer_anfrage_mit_frist(&name, &besitzer, b"{}", Duration::from_millis(400)),
            Err(Fehler::Frist)
        );
        let dauer = start.elapsed();
        assert!(
            dauer >= Duration::from_millis(350) && dauer < Duration::from_millis(1500),
            "{dauer:?}"
        );
        drop(erster);
        let _ = s.join();

        assert_eq!(
            crate::steuer_anfrage_mit_frist(&pipe_name(), &Sid::system(), b"{}", Duration::ZERO),
            Err(Fehler::Frist)
        );
    }

    /// The environment variable that makes [`tcp_hoerer_gegen_zweiten_prozess`] the helper process: it binds the address in it
    /// with `SO_REUSEADDR` and ends with [`HELFER_ERFOLG`] or the Winsock code of the failure.
    const HELFER_ADRESSE: &str = "WINSYS_TEST_REUSEADDR_ADRESSE";
    /// The exit code of the helper when its bind succeeded; never one of the test harness (0, 101) or of Winsock.
    const HELFER_ERFOLG: i32 = 3;

    /// A listener of the test with `SO_REUSEADDR` and without `SO_EXCLUSIVEADDRUSE` at `addr`: the attack of another socket of
    /// the same person that takes the port over, and the control listener without the exclusive option.
    fn mit_reuseaddr_hoeren(addr: &SocketAddr) -> Result<TcpListener, Fehler> {
        test_hoeren(addr, true)
    }

    /// A listener of the test at `addr`, with `SO_REUSEADDR` when `reuseaddr`, else without any option.
    fn test_hoeren(addr: &SocketAddr, reuseaddr: bool) -> Result<TcpListener, Fehler> {
        let s = tcp_sockel(Adresse::von(addr).familie())?;
        if reuseaddr {
            schalter_setzen(&s, SOL_SOCKET, SO_REUSEADDR, true)?;
        }
        sockel_binden(&s, addr)?;
        // SAFETY: valid bound socket; a plain backlog.
        if unsafe { listen(sockel_roh(&s), 16) } != 0 {
            return Err(Fehler::Os(wsa_fehler()));
        }
        Ok(TcpListener::from(s))
    }

    /// The Winsock code of a failed take-over; panics on a success or another error.
    fn abgelehnt(r: Result<TcpListener, Fehler>) -> i32 {
        match r {
            Err(Fehler::Os(c)) => c,
            Ok(h) => panic!("SO_REUSEADDR took the port over: {:?}", h.local_addr().ok()),
            Err(e) => panic!("{e:?}"),
        }
    }

    /// The name of [`tcp_hoerer_gegen_zweiten_prozess`] for the test harness.
    fn zweiter_testname() -> String {
        format!(
            "{}::tcp_hoerer_gegen_zweiten_prozess",
            module_path!().split_once("::").map_or("", |t| t.1)
        )
    }

    /// A second process of the same person (this test program, running [`tcp_hoerer_gegen_zweiten_prozess`] as the helper)
    /// binds `addr` with `SO_REUSEADDR`; its exit code is [`HELFER_ERFOLG`] or the Winsock code.
    fn zweiter_prozess(addr: &SocketAddr) -> i32 {
        let test = zweiter_testname();
        let st = Command::new(std::env::current_exe().expect("test program"))
            .args([test.as_str(), "--exact", "--nocapture", "--test-threads=1"])
            .env(HELFER_ADRESSE, addr.to_string())
            .status()
            .expect("second process");
        st.code().expect("exit code")
    }

    /// The environment variables that make [`tcp_hoerer_gegen_zweiten_prozess`] the holding helper: it binds the address in
    /// [`HALTER_ADRESSE`] (with `SO_REUSEADDR` when [`HALTER_REUSEADDR`] is `1`, else without any option), listens, writes its
    /// port into the file [`HALTER_DATEI`] and waits up to [`HALTER_DAUER`] for one connection. The port goes through a file in
    /// the own folder of the test, not through stdout: with `--nocapture` the test harness writes `test ... ` without a line end
    /// in front of it (measured in the VM, 01.12.2026).
    const HALTER_ADRESSE: &str = "WINSYS_TEST_HALTER_ADRESSE";
    const HALTER_REUSEADDR: &str = "WINSYS_TEST_HALTER_REUSEADDR";
    const HALTER_DATEI: &str = "WINSYS_TEST_HALTER_DATEI";
    const HALTER_DAUER: Duration = Duration::from_secs(5);
    /// How long the test waits for the port file of the holding helper.
    const HALTER_START: Duration = Duration::from_secs(10);
    /// The exit code of the holding helper when it took a connection.
    const HALTER_ANGENOMMEN: i32 = 4;
    /// The exit code of the holding helper when no connection came within [`HALTER_DAUER`]; distinct from [`HELFER_ERFOLG`],
    /// from [`HALTER_ANGENOMMEN`], from 1 (any other failure of the helper) and from the Winsock code of a failed bind.
    const HALTER_OHNE_VERBINDUNG: i32 = 5;

    /// The holding helper itself (see [`HALTER_ADRESSE`]); returns its exit code. The port file is written under another name
    /// first and then renamed, so the test never reads half of it.
    fn halten(addr: &SocketAddr, reuseaddr: bool, datei: &Path) -> i32 {
        let h = match test_hoeren(addr, reuseaddr) {
            Ok(h) => h,
            Err(Fehler::Os(c)) => return c,
            Err(_) => return 1,
        };
        let Ok(port) = h.local_addr().map(|a| a.port()) else {
            return 1;
        };
        let neu = datei.with_extension("neu");
        if std::fs::write(&neu, port.to_string()).is_err() || std::fs::rename(&neu, datei).is_err()
        {
            return 1;
        }
        if h.set_nonblocking(true).is_err() {
            return 1;
        }
        let ende = Instant::now() + HALTER_DAUER;
        while Instant::now() < ende {
            match h.accept() {
                Ok(_) => return HALTER_ANGENOMMEN,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(_) => return 1,
            }
        }
        HALTER_OHNE_VERBINDUNG
    }

    /// Starts the holding helper at `addr` as a second process of the same person, with its port file in the own folder
    /// `ordner`: the child and the port it holds, or the exit code of the child when it ended without a port file (a failed
    /// bind gives the Winsock code). Panics when the helper neither writes the file nor ends within [`HALTER_START`].
    fn halter_starten(
        ordner: &Path,
        addr: &SocketAddr,
        reuseaddr: bool,
    ) -> Result<(Child, u16), i32> {
        static N: AtomicU32 = AtomicU32::new(0);
        let datei = ordner.join(format!("halter-{}.port", N.fetch_add(1, Ordering::Relaxed)));
        let test = zweiter_testname();
        let mut kind = Command::new(std::env::current_exe().expect("test program"))
            .args([test.as_str(), "--exact", "--test-threads=1"])
            .env(HALTER_ADRESSE, addr.to_string())
            .env(HALTER_REUSEADDR, if reuseaddr { "1" } else { "0" })
            .env(HALTER_DATEI, &datei)
            .stdout(Stdio::null())
            .spawn()
            .expect("holding process");
        let ende = Instant::now() + HALTER_START;
        loop {
            if let Ok(text) = std::fs::read_to_string(&datei) {
                return Ok((kind, text.trim().parse().expect("port of the helper")));
            }
            if let Some(st) = kind.try_wait().expect("state of the helper") {
                return Err(st.code().expect("exit code"));
            }
            assert!(
                Instant::now() < ende,
                "{addr}: the helper wrote no port within {HALTER_START:?}"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Connects to `ziel` while `eigener` (when given) and the holding helper `kind` listen, and tells who took the connection,
    /// and whether our listener took it: our listener accepted and the helper ended with [`HALTER_OHNE_VERBINDUNG`]. Any other
    /// outcome (the helper took it, both or none did, the helper failed otherwise) is `false`. Waits for the end of the helper.
    fn wer_nimmt_an(
        eigener: Option<&TcpListener>,
        ziel: SocketAddr,
        kind: &mut Child,
    ) -> (String, bool) {
        let verbindung = std::net::TcpStream::connect_timeout(&ziel, Duration::from_secs(2));
        let verbindung_ok = verbindung.is_ok();
        let mut eigen = false;
        if let (Ok(_), Some(h)) = (&verbindung, eigener) {
            h.set_nonblocking(true).expect("non-blocking");
            let ende = Instant::now() + Duration::from_secs(1);
            while !eigen && Instant::now() < ende {
                eigen = h.accept().is_ok();
                std::thread::sleep(Duration::from_millis(10));
            }
            h.set_nonblocking(false).expect("blocking again");
        }
        let code = kind
            .wait()
            .expect("end of the helper")
            .code()
            .expect("exit code");
        let wer = match (&verbindung, eigen, code) {
            (Err(e), _, _) => format!("keiner (connect: {e})"),
            (Ok(_), true, HALTER_OHNE_VERBINDUNG) => "unser Hoerer".to_owned(),
            (Ok(_), false, HALTER_ANGENOMMEN) => "der fremde Sockel".to_owned(),
            (Ok(_), e, _) => format!("unklar (unser Hoerer: {e})"),
        };
        drop(verbindung);
        let unser = verbindung_ok && eigen && code == HALTER_OHNE_VERBINDUNG;
        (format!("{wer}, Helfer endete mit {code}"), unser)
    }

    /// Port 0 on `127.0.0.1`, then the same port on `[::1]`; both listen with the option set (read back) and take a connection.
    /// Probes in this process: a second exclusive listener on each address gets `WSAEADDRINUSE`, a socket with `SO_REUSEADDR`
    /// fails (`WSAEACCES` by the table of Microsoft); control: a listener with `SO_REUSEADDR` and without the exclusive option is
    /// taken over by a second socket with `SO_REUSEADDR`. Measured only (stderr): a listener of `std` without any option against
    /// `SO_REUSEADDR`. Addresses other than loopback are refused.
    #[test]
    #[allow(clippy::print_stderr)]
    fn tcp_hoerer_exklusiv_mit_gegenproben() {
        let v4 = crate::tcp_hoerer_exklusiv("127.0.0.1:0".parse().expect("address"))
            .expect("listener on 127.0.0.1");
        let a4 = v4.local_addr().expect("address");
        assert!(a4.ip().is_loopback() && a4.port() != 0, "{a4}");
        let a6: SocketAddr = format!("[::1]:{}", a4.port()).parse().expect("address");
        let v6 = crate::tcp_hoerer_exklusiv(a6).expect("the same port on [::1]");
        assert_eq!(v6.local_addr().expect("address"), a6);
        for (h, a) in [(&v4, a4), (&v6, a6)] {
            let k = std::net::TcpStream::connect(a).expect("connect");
            let (s, fern) = h.accept().expect("accept");
            assert_eq!(fern, k.local_addr().expect("address"));
            drop((k, s));
            assert_eq!(schalter_lesen(h, SOL_SOCKET, SO_EXCLUSIVEADDRUSE), Ok(true));
        }
        assert_eq!(schalter_lesen(&v6, IPPROTO_IPV6, IPV6_V6ONLY), Ok(true));
        for a in [a4, a6] {
            assert_eq!(
                crate::tcp_hoerer_exklusiv(a).err(),
                Some(Fehler::Os(WSAEADDRINUSE)),
                "{a}"
            );
            let c = abgelehnt(mit_reuseaddr_hoeren(&a));
            assert!(c == WSAEACCES || c == WSAEADDRINUSE, "{a}: {c}");
            eprintln!(
                "tcp_hoerer_exklusiv_mit_gegenproben: GEMESSEN {a}: SO_REUSEADDR im selben Prozess -> {c}"
            );
        }
        // control: without the exclusive option the port is taken over
        let offen = mit_reuseaddr_hoeren(&"127.0.0.1:0".parse().expect("address"))
            .expect("control listener");
        let ao = offen.local_addr().expect("address");
        let zweiter = mit_reuseaddr_hoeren(&ao);
        assert!(
            zweiter.is_ok(),
            "control: SO_REUSEADDR takes over a port without SO_EXCLUSIVEADDRUSE: {:?}",
            zweiter.err()
        );
        // measured only: a listener of std, without any option
        let einfach = TcpListener::bind("127.0.0.1:0").expect("listener of std");
        let r = mit_reuseaddr_hoeren(&einfach.local_addr().expect("address"));
        eprintln!(
            "tcp_hoerer_exklusiv_mit_gegenproben: GEMESSEN std-Hoerer ohne Option gegen SO_REUSEADDR -> {:?}",
            r.as_ref().map(|_| ()).map_err(|e| *e)
        );
        for a in ["0.0.0.0:0", "[::]:0", "[::ffff:127.0.0.1]:0"] {
            assert_eq!(
                crate::tcp_hoerer_exklusiv(a.parse().expect("address")).err(),
                Some(Fehler::Form),
                "{a}"
            );
        }
        drop((v4, v6, offen, zweiter, einfach, r));
    }

    /// The counter probe of the decision of 01.12.2026: a second process of the same person binds the port with `SO_REUSEADDR`
    /// and fails, on `127.0.0.1` and on `[::1]`. Control: the same second process takes over a listener without the exclusive
    /// option. The promise is that no other process binds the loopback address and the port of our listener, and that a bound
    /// wildcard address on the same port takes no connection to loopback. Six probes test it: after our listeners a second
    /// process tries `0.0.0.0:P` and `[::]:P`, without and with `SO_REUSEADDR`; before our listener a second process holds
    /// `0.0.0.0:P` (and `[::]:P`) with `SO_REUSEADDR` and our exclusive bind of the loopback address follows. In every probe
    /// in which the second process holds the wildcard address, the connection to the loopback address of the listener must be
    /// taken by our listener, and the second process takes none. Whether the wildcard bind itself succeeds is printed
    /// (stderr, `GEMESSEN`) and not judged. With [`HELFER_ADRESSE`] or [`HALTER_ADRESSE`] set, this test is that second
    /// process.
    #[test]
    #[allow(clippy::print_stderr)]
    fn tcp_hoerer_gegen_zweiten_prozess() {
        if let Ok(a) = std::env::var(HALTER_ADRESSE) {
            let a: SocketAddr = a.parse().expect("address of the helper");
            let reuseaddr = std::env::var(HALTER_REUSEADDR).is_ok_and(|w| w == "1");
            let datei = std::env::var_os(HALTER_DATEI).expect("port file of the helper");
            std::process::exit(halten(&a, reuseaddr, Path::new(&datei)));
        }
        if let Ok(a) = std::env::var(HELFER_ADRESSE) {
            let a: SocketAddr = a.parse().expect("address of the helper");
            let code = match mit_reuseaddr_hoeren(&a) {
                Ok(_) => HELFER_ERFOLG,
                Err(Fehler::Os(c)) => c,
                Err(_) => 1,
            };
            std::process::exit(code);
        }
        let v4 = crate::tcp_hoerer_exklusiv("127.0.0.1:0".parse().expect("address"))
            .expect("listener on 127.0.0.1");
        let a4 = v4.local_addr().expect("address");
        let a6: SocketAddr = format!("[::1]:{}", a4.port()).parse().expect("address");
        let v6 = crate::tcp_hoerer_exklusiv(a6).expect("the same port on [::1]");
        for a in [a4, a6] {
            let c = zweiter_prozess(&a);
            assert!(
                c == WSAEACCES || c == WSAEADDRINUSE,
                "{a}: the second process ended with {c}"
            );
            eprintln!(
                "tcp_hoerer_gegen_zweiten_prozess: GEMESSEN {a}: SO_REUSEADDR im zweiten Prozess -> {c}"
            );
        }
        let offen = mit_reuseaddr_hoeren(&"127.0.0.1:0".parse().expect("address"))
            .expect("control listener");
        assert_eq!(
            zweiter_prozess(&offen.local_addr().expect("address")),
            HELFER_ERFOLG,
            "control: the second process takes over a port without SO_EXCLUSIVEADDRUSE"
        );
        drop(offen);

        // after our listeners: can a second process bind the wildcard address of the same port, and who takes a connection?
        let ordner = ordner();
        let mut abweichungen = Vec::new();
        for (eigen, eigener) in [(a4, &v4), (a6, &v6)] {
            let platzhalter: SocketAddr = if eigen.is_ipv4() {
                format!("0.0.0.0:{}", eigen.port())
            } else {
                format!("[::]:{}", eigen.port())
            }
            .parse()
            .expect("address");
            for reuseaddr in [false, true] {
                let probe = format!(
                    "nach unserem Hoerer {eigen}: zweiter Prozess {platzhalter} (SO_REUSEADDR {reuseaddr})"
                );
                match halter_starten(&ordner, &platzhalter, reuseaddr) {
                    Err(c) => {
                        eprintln!(
                            "tcp_hoerer_gegen_zweiten_prozess: GEMESSEN {probe} -> nicht gebunden, {c}"
                        );
                        // a failed bind leaves nothing to take a connection; only a code that is no Winsock code is no result
                        if c < 10000 {
                            abweichungen.push(format!("{probe}: no Winsock code but {c}"));
                        }
                    }
                    Ok((mut kind, _)) => {
                        let (wer, unser) = wer_nimmt_an(Some(eigener), eigen, &mut kind);
                        eprintln!(
                            "tcp_hoerer_gegen_zweiten_prozess: GEMESSEN {probe} -> gebunden; die Verbindung nach {eigen} nahm an: {wer}"
                        );
                        if !unser {
                            abweichungen.push(format!("{probe}: {wer}"));
                        }
                    }
                }
            }
        }
        drop((v4, v6));

        vor_unserem_hoerer(&ordner, &mut abweichungen);
        assert!(
            abweichungen.is_empty(),
            "probes of the wildcard address in which our listener did not take the connection: {abweichungen:?}"
        );
    }

    /// The probes before our listener: a second process holds the wildcard address with `SO_REUSEADDR` first; our exclusive
    /// bind of the loopback address must succeed and our listener must take the connection to it (what the helper binds and
    /// the bind of ours are printed, stderr). A probe in which it does not goes into `abweichungen`.
    #[allow(clippy::print_stderr)]
    fn vor_unserem_hoerer(ordner: &Path, abweichungen: &mut Vec<String>) {
        for (platzhalter, loopback) in [("0.0.0.0:0", "127.0.0.1"), ("[::]:0", "[::1]")] {
            let p: SocketAddr = platzhalter.parse().expect("address");
            let (mut kind, port) = match halter_starten(ordner, &p, true) {
                Ok(k) => k,
                Err(c) => {
                    eprintln!(
                        "tcp_hoerer_gegen_zweiten_prozess: GEMESSEN vor unserem Hoerer: zweiter Prozess {p} (SO_REUSEADDR) -> nicht gebunden, {c}"
                    );
                    abweichungen.push(format!(
                        "vor unserem Hoerer {p}: the helper did not bind: {c}"
                    ));
                    continue;
                }
            };
            let ziel: SocketAddr = format!("{loopback}:{port}").parse().expect("address");
            let (gebunden, (wer, unser)) = match crate::tcp_hoerer_exklusiv(ziel) {
                Ok(h) => (
                    "gebunden".to_owned(),
                    wer_nimmt_an(Some(&h), ziel, &mut kind),
                ),
                Err(e) => (format!("{e:?}"), wer_nimmt_an(None, ziel, &mut kind)),
            };
            eprintln!(
                "tcp_hoerer_gegen_zweiten_prozess: GEMESSEN vor unserem Hoerer: zweiter Prozess haelt {p}:{port} (SO_REUSEADDR); unser exklusiver Hoerer auf {ziel} -> {gebunden}; die Verbindung nach {ziel} nahm an: {wer}"
            );
            if !unser {
                abweichungen.push(format!(
                    "vor unserem Hoerer {ziel}: our bind {gebunden}, {wer}"
                ));
            }
        }
    }

    /// The tests of window station and desktop change the same two lists and compare them whole; they run one after the other.
    static FENSTER_TESTS: Mutex<()> = Mutex::new(());

    /// The lists of window station and desktop of this test, read through handles opened as `fensterfreigabe` opens them.
    fn fensterlisten() -> Vec<liste::Liste> {
        fensterobjekte_oeffnen()
            .expect("window station and desktop with WRITE_DAC")
            .iter()
            .map(|o| {
                sicherheit(o.h, SE_WINDOW_OBJECT)
                    .expect("read")
                    .liste
                    .expect("a list")
            })
            .collect()
    }

    /// `READ_CONTROL` per SID on window station and desktop: set on both, once only, with every other entry kept; a second SID
    /// beside it; removing one SID leaves the other; at the end exactly the old lists. Counter probes: `ALL APPLICATION
    /// PACKAGES`, `SYSTEM` and the own SID are refused, and nothing changes.
    #[test]
    fn fensterfreigabe_mit_gegenproben() {
        let _allein = FENSTER_TESTS.lock().unwrap_or_else(PoisonError::into_inner);
        let f = freigabe::FENSTER;
        let a = Sid::aus_text("S-1-15-2-11-22-33-44-55-66-80").expect("form");
        let b = Sid::aus_text("S-1-15-2-11-22-33-44-55-66-81").expect("form");
        let vorher = fensterlisten();
        assert_eq!(vorher.len(), 2);
        assert!(vorher.iter().all(|l| !freigabe::hat(l, &a, f)));
        assert_eq!(crate::fensterfreigabe_setzen(&a), Ok(()));
        let mit_a = fensterlisten();
        for (v, n) in vorher.iter().zip(&mit_a) {
            assert!(freigabe::hat(n, &a, f));
            assert_eq!(n.eintraege.len(), v.eintraege.len() + 1);
            assert!(
                v.eintraege.iter().all(|e| n.eintraege.contains(e)),
                "no entry lost"
            );
        }
        assert_eq!(crate::fensterfreigabe_setzen(&a), Ok(()));
        assert_eq!(fensterlisten(), mit_a, "idempotent");
        assert_eq!(crate::fensterfreigabe_setzen(&b), Ok(()));
        assert_eq!(crate::fensterfreigabe_entfernen(&a), Ok(()));
        for l in &fensterlisten() {
            assert!(!freigabe::hat(l, &a, f));
            assert!(freigabe::hat(l, &b, f), "the other SID stays");
        }
        assert_eq!(crate::fensterfreigabe_entfernen(&a), Ok(()), "repeatable");
        assert_eq!(crate::fensterfreigabe_entfernen(&b), Ok(()));
        assert_eq!(fensterlisten(), vorher, "exactly the old lists");
        let alle = Sid::aus_text("S-1-15-2-1").expect("form");
        for falsch in [alle, Sid::system(), eigene_sid().expect("own SID")] {
            assert_eq!(crate::fensterfreigabe_setzen(&falsch), Err(Fehler::Form));
            assert_eq!(crate::fensterfreigabe_entfernen(&falsch), Err(Fehler::Form));
        }
        assert_eq!(fensterlisten(), vorher);
    }

    /// A mutex of this test under `name`, with the descriptor `sd` (DWORD-aligned) or the default one; the code of the
    /// failure when the call fails.
    fn mutex_anlegen(name: &[u16], sd: Option<&mut [u32]>) -> Result<OwnedHandle, u32> {
        let attribute = sd.map(|sd| SECURITY_ATTRIBUTES {
            nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>()).unwrap_or(0),
            lpSecurityDescriptor: sd.as_mut_ptr().cast(),
            bInheritHandle: 0,
        });
        let zeiger = attribute.as_ref().map_or(ptr::null(), ptr::from_ref);
        // SAFETY: `name` ends with NUL; `zeiger` is null or points at `attribute`, whose descriptor lives for the call; no
        // initial ownership; "If lpMutexAttributes is NULL, the mutex gets a default security descriptor" (CreateMutexW,
        // learn.microsoft.com). The handle goes into an OwnedHandle at once.
        let h = unsafe { CreateMutexW(zeiger, 0, name.as_ptr()) };
        // SAFETY: no preconditions; read before any other call of this thread.
        let code = unsafe { GetLastError() };
        besitzen(h).ok_or(code)
    }

    /// The lock of the window grant. The mutex of this session has the own user as owner and exactly the list of
    /// `sperre::beschreibung`. While another thread holds it, a second taker gets `Frist`, and `fensterfreigabe_setzen` gets
    /// `Frist` after the 5 s of the lock and changes no list. A lock abandoned by its ended thread counts as taken. Squatters
    /// under the name, each without a change of a list: a mutex whose list grants only `SYSTEM` (access denied, `Fremd`), an
    /// event (`Fremd`), and a mutex with the default descriptor (refused; measured on stderr whether `Fremd` or `Offen`).
    #[test]
    #[allow(clippy::print_stderr)]
    fn fensterfreigabe_sperre_mit_gegenproben() {
        let _allein = FENSTER_TESTS.lock().unwrap_or_else(PoisonError::into_inner);
        let a = Sid::aus_text("S-1-15-2-11-22-33-44-55-66-84").expect("form");
        let eigen = eigene_sid().expect("own SID");
        let name = breit(&sperre::name(sitzung().expect("session"))).expect("name");
        let vorher = fensterlisten();
        {
            let gehalten = sperre_nehmen(Duration::from_secs(1)).expect("the lock");
            let s = sicherheit(gehalten.h.as_raw_handle().cast(), SE_KERNEL_OBJECT).expect("read");
            let soll = liste::beschreibung_lesen(&sperre::beschreibung(&eigen)).expect("form");
            assert_eq!(s.besitzer.as_ref(), Some(&eigen));
            assert!(s.geschuetzt());
            assert_eq!(s.liste, soll.liste, "exactly the list of the lock");
            std::thread::scope(|t| {
                let r = t
                    .spawn(|| sperre_nehmen(Duration::from_millis(300)).map(|_| ()))
                    .join()
                    .expect("second taker");
                assert_eq!(r, Err(Fehler::Frist));
                let start = Instant::now();
                let r = t
                    .spawn(|| crate::fensterfreigabe_setzen(&a))
                    .join()
                    .expect("run without the lock");
                let dauer = start.elapsed();
                assert_eq!(r, Err(Fehler::Frist));
                assert!(
                    dauer >= sperre::FRIST.saturating_sub(Duration::from_millis(100))
                        && dauer < sperre::FRIST + Duration::from_secs(2),
                    "{dauer:?}"
                );
            });
            assert_eq!(fensterlisten(), vorher, "no list changes without the lock");
        }
        // abandoned: a thread takes the lock and ends without releasing it; its handle stays open until the probe is done
        let roh_griff = std::thread::spawn(|| {
            let s = sperre_nehmen(Duration::from_secs(1)).expect("the lock");
            let h = s.h.as_raw_handle() as usize;
            std::mem::forget(s);
            h
        })
        .join()
        .expect("thread that abandons the lock");
        assert_eq!(
            crate::fensterfreigabe_setzen(&a),
            Ok(()),
            "an abandoned lock counts as taken"
        );
        assert_eq!(crate::fensterfreigabe_entfernen(&a), Ok(()));
        // SAFETY: the handle of the forgotten lock above: valid, of this process, and owned by nobody else since its value was
        // forgotten; it is closed here once.
        drop(unsafe { OwnedHandle::from_raw_handle(roh_griff as RawHandle) });
        assert_eq!(fensterlisten(), vorher);

        // squatters under the name of the lock
        let mut nur_system = ausgerichtet(&liste::geschuetzte_beschreibung(
            &eigen,
            &[liste::eintrag_bauen(&Sid::system(), sperre::MUTEX_ALLES, 0)],
        ));
        let eng = mutex_anlegen(&name, Some(&mut nur_system)).expect("mutex with a narrow list");
        assert_eq!(
            crate::fensterfreigabe_setzen(&a),
            Err(Fehler::Fremd),
            "narrow list"
        );
        drop(eng);
        let standard = mutex_anlegen(&name, None).expect("mutex with the default descriptor");
        let r = crate::fensterfreigabe_setzen(&a);
        eprintln!(
            "fensterfreigabe_sperre_mit_gegenproben: GEMESSEN Mutex mit Standardbeschreibung unter dem Namen -> {r:?}"
        );
        assert!(r == Err(Fehler::Fremd) || r == Err(Fehler::Offen), "{r:?}");
        drop(standard);
        // SAFETY: a manual-reset event under `name`, which ends with NUL; no security attributes: "If lpName matches the name
        // of an existing event [...] the function fails" (CreateMutexW, learn.microsoft.com), the squatter of this probe. The
        // handle goes
        // into an OwnedHandle at once.
        let ereignis = besitzen(unsafe { CreateEventW(ptr::null(), 1, 0, name.as_ptr()) })
            .expect("event under the name");
        assert_eq!(
            crate::fensterfreigabe_setzen(&a),
            Err(Fehler::Fremd),
            "event"
        );
        drop(ereignis);
        assert_eq!(fensterlisten(), vorher, "no squatter changed a list");
        assert_eq!(
            crate::fensterfreigabe_setzen(&a),
            Ok(()),
            "the name is free again"
        );
        assert_eq!(crate::fensterfreigabe_entfernen(&a), Ok(()));
        assert_eq!(fensterlisten(), vorher);
    }

    /// Two runs of the session set their grant at the same moment: two threads, released by one barrier, each open window
    /// station and desktop by themselves and set the grant of their own SID, in `RUNDEN` rounds. Under the lock of the session
    /// no run fails and no entry is lost: 0 of 100 rounds (before the lock: 42 to 50 of 100 lost, measured in the VM). At the
    /// end exactly the old lists. Measured (stderr): the rounds with a failed run and the rounds with a missing entry.
    #[test]
    #[allow(clippy::print_stderr)]
    fn fensterfreigabe_zwei_gleichzeitige_laeufe() {
        const RUNDEN: usize = 100;
        let _allein = FENSTER_TESTS.lock().unwrap_or_else(PoisonError::into_inner);
        let f = freigabe::FENSTER;
        let a = Sid::aus_text("S-1-15-2-11-22-33-44-55-66-82").expect("form");
        let b = Sid::aus_text("S-1-15-2-11-22-33-44-55-66-83").expect("form");
        let vorher = fensterlisten();
        let mut fehlgeschlagen = Vec::new();
        let mut verloren = 0_usize;
        for runde in 0..RUNDEN {
            let tor = Barrier::new(2);
            let (ra, rb) = std::thread::scope(|s| {
                let ta = s.spawn(|| {
                    tor.wait();
                    crate::fensterfreigabe_setzen(&a)
                });
                let tb = s.spawn(|| {
                    tor.wait();
                    crate::fensterfreigabe_setzen(&b)
                });
                (ta.join().expect("run a"), tb.join().expect("run b"))
            });
            if ra.is_err() || rb.is_err() {
                fehlgeschlagen.push((runde, ra, rb));
            }
            if !fensterlisten()
                .iter()
                .all(|l| freigabe::hat(l, &a, f) && freigabe::hat(l, &b, f))
            {
                verloren += 1;
            }
            assert_eq!(crate::fensterfreigabe_entfernen(&a), Ok(()));
            assert_eq!(crate::fensterfreigabe_entfernen(&b), Ok(()));
        }
        eprintln!(
            "fensterfreigabe_zwei_gleichzeitige_laeufe: GEMESSEN {RUNDEN} Runden: {} mit Fehler {fehlgeschlagen:?}, {verloren} mit fehlendem Eintrag",
            fehlgeschlagen.len()
        );
        assert_eq!(fensterlisten(), vorher, "exactly the old lists");
        assert!(fehlgeschlagen.is_empty(), "{fehlgeschlagen:?}");
        assert_eq!(verloren, 0, "rounds with a missing entry");
    }
}

// ---- Tests of the own entries with one reader (Windows only; they run in the Windows VM) ---------------------------------------

#[cfg(test)]
mod tests_leser {
    use super::tests::{administratoren, besitzer_der_datei, ordner};
    use super::*;

    /// A reader of the tests: a user SID of no account on the machine. The list holds it all the same; that a real second
    /// account reads the entry is a test with an account (holder contract, section 11).
    fn leser_sid() -> Sid {
        Sid::aus_text("S-1-5-21-1000-1000-1000-1001").expect("form")
    }

    fn icacls(pfad: &Path, args: &[&str]) {
        let st = Command::new("icacls")
            .arg(pfad)
            .args(args)
            .status()
            .expect("icacls");
        assert!(st.success(), "icacls {args:?}");
    }

    fn liste_von(griff: &File) -> Sicherheit {
        sicherheit(roh(griff), SE_FILE_OBJECT).expect("descriptor")
    }

    /// A folder made with a writer carries exactly its list, read back at the handle; a folder the own user makes in it with a
    /// reader keeps its own list. Counter probes: the checks of the plain reader and of the reader that makes folders refuse the
    /// list, a second creation is `Besteht`, the own SID as writer is `Form`.
    #[test]
    fn mit_schreiber_anlegen() {
        let basis = ordner();
        let leser = leser_sid();
        let eigen = eigene_sid().expect("own SID");
        let k = basis.join("cache-schreiber");
        let griff = eigen_anlegen_mit_schreiber(&k, &leser).expect("folder");
        assert_eq!(
            leser::genau_mit_schreiber(&liste_von(&griff), &eigen, &leser),
            Ok(())
        );
        assert_eq!(
            leser::genau_mit_unterordnern(&liste_von(&griff), &eigen, &leser),
            Err(Fehler::Zurueckgelesen)
        );
        drop(griff);
        let bin = eigen_anlegen_mit_leser(&k.join("bin"), Art::Ordner, &leser).expect("bin");
        assert_eq!(
            leser::genau(&liste_von(&bin), &eigen, &leser, Art::Ordner),
            Ok(())
        );
        drop(bin);
        assert_eq!(
            eigen_anlegen_mit_schreiber(&k, &leser).err(),
            Some(Fehler::Besteht)
        );
        assert_eq!(
            eigen_anlegen_mit_schreiber(&basis.join("cache-eigen"), &eigen).err(),
            Some(Fehler::Form)
        );
    }

    /// What the app container `sid` gets on `pfad` of the rights `maske` (the access check of the system, nothing is started), each
    /// right asked alone: [`Pruefer::gewaehrt`] answers a mask with all or nothing.
    fn container_bekommt(sid: &Sid, pfad: &Path, maske: u32) -> u32 {
        let p = Pruefer::neu(sid, &crate::faehigkeit_sid().expect("capability")).expect("check");
        let griff = OpenOptions::new()
            .access_mode(READ_CONTROL)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(pfad)
            .expect("open to read the list");
        let sd = beschreibung_ganz(&griff).expect("descriptor");
        (0..32)
            .map(|i| maske & (1 << i))
            .filter(|bit| *bit != 0)
            .map(|bit| p.gewaehrt(&sd, bit).expect("access check") & bit)
            .sum()
    }

    /// The rights of "Modify" without `READ_CONTROL`, which an owner may get whatever the list says.
    const INHALT: u32 = leser::AENDERN & !READ_CONTROL;

    /// The whole way of a conversation on real folders: made as an own folder, moved into a folder that carries an entry of the
    /// container, opened for that container, and closed and moved back. Open, the container of the session gets "Modify" on the
    /// entries; another container gets nothing. At rest the container of the session gets nothing either, on
    /// the folder and on every entry, also one made while it was open. Counter probes: an existing target is `Besteht` and
    /// keeps both, and while the tree is open the move refuses it.
    #[test]
    #[ignore = "VM only: rights of an app container on real folders"]
    #[allow(clippy::print_stderr)]
    fn vm_gespraech_rechte_hin_und_zurueck() {
        let basis = ordner();
        let eigene = crate::appcontainer_sid(&format!("wb.{}", "a1".repeat(16))).expect("SID");
        let fremde = crate::appcontainer_sid(&format!("wb.{}", "b2".repeat(16))).expect("SID");
        let ruhe = basis.join("zustand");
        drop(eigen_anlegen(&ruhe, Art::Ordner).expect("conversation"));
        std::fs::create_dir(ruhe.join("alt")).expect("folder");
        std::fs::write(ruhe.join(r"alt\events.jsonl"), b"alt").expect("file");
        let heim = basis.join("heim");
        drop(eigen_anlegen_mit_schreiber(&heim, &eigene).expect("home"));
        let ort = heim.join("session-state");
        let teile = ["", "alt", r"alt\events.jsonl"];

        eigen_verschieben(&ruhe, &ort).expect("move in");
        assert!(!ruhe.exists());
        for t in teile {
            assert_eq!(container_bekommt(&eigene, &ort.join(t), INHALT), 0, "{t}");
        }
        eigen_baum_freigeben(&ort, Some(&eigene)).expect("open");
        for t in &teile[1..] {
            let p = ort.join(t);
            let r = container_bekommt(&eigene, &p, u32::MAX >> 4);
            eprintln!("winsys: GEMESSEN offen {t} {r:#x}");
            assert_eq!(r & INHALT, INHALT, "{t}");
            assert_eq!(container_bekommt(&fremde, &p, INHALT), 0, "{t}");
        }
        // the top: add entries, never delete, rename or replace it
        let oben = container_bekommt(&eigene, &ort, INHALT | 0x40);
        assert_eq!(oben & 0x0001_0046, 0x0006, "{oben:#x}");
        // an entry made while open takes the entry of the container from its folder
        std::fs::write(ort.join(r"alt\neu.txt"), b"neu").expect("file");
        assert_eq!(
            container_bekommt(&eigene, &ort.join(r"alt\neu.txt"), INHALT),
            INHALT
        );
        assert_eq!(eigen_verschieben(&ort, &ruhe), Err(Fehler::Offen));

        eigen_baum_freigeben(&ort, None).expect("close");
        eigen_baum_freigeben(&ort, None).expect("closing twice gives the same end");
        drop(eigen_anlegen(&ruhe, Art::Ordner).expect("taken target"));
        assert_eq!(eigen_verschieben(&ort, &ruhe), Err(Fehler::Besteht));
        assert!(ort.is_dir());
        std::fs::remove_dir(&ruhe).expect("target free again");
        eigen_verschieben(&ort, &ruhe).expect("move back");
        assert!(!ort.exists());
        for t in teile.into_iter().chain([r"alt\neu.txt"]) {
            let r = container_bekommt(&eigene, &ruhe.join(t), INHALT);
            eprintln!("winsys: GEMESSEN Ruhe {t} {r:#x}");
            assert_eq!(r, 0, "{t}");
        }
        assert!(eigen_oeffnen(&ruhe, Art::Ordner, true).is_ok());
        assert_eq!(
            std::fs::read(ruhe.join(r"alt\events.jsonl")).expect("read"),
            b"alt"
        );
        let _ = std::fs::remove_dir_all(&basis);
    }

    /// A junction, a second name of a file and a redirected folder in the way stop the call before any list is written; the
    /// target of the junction keeps its list. Counter probe: without them the same tree opens.
    #[test]
    #[ignore = "VM only: junctions and hard links on real folders"]
    fn vm_gespraech_verweis_haelt_alles_an() {
        let basis = ordner();
        let sid = crate::appcontainer_sid(&format!("wb.{}", "a1".repeat(16))).expect("SID");
        let aussen = basis.join("aussen");
        std::fs::create_dir(&aussen).expect("folder outside");
        std::fs::write(aussen.join("geheim.txt"), b"x").expect("file outside");
        let ort = basis.join("ort");
        drop(eigen_anlegen(&ort, Art::Ordner).expect("conversation"));
        std::fs::write(ort.join("a.txt"), b"a").expect("file");
        let junction = |link: &Path, ziel: &Path| {
            let st = Command::new("cmd")
                .args(["/c", "mklink", "/J"])
                .arg(link)
                .arg(ziel)
                .status()
                .expect("mklink");
            assert!(st.success(), "mklink /J");
        };
        let unberuehrt = || {
            assert_eq!(container_bekommt(&sid, &ort.join("a.txt"), INHALT), 0);
            assert_eq!(
                container_bekommt(&sid, &aussen.join("geheim.txt"), INHALT),
                0
            );
        };
        junction(&ort.join("z"), &aussen);
        assert_eq!(
            eigen_baum_freigeben(&ort, Some(&sid)),
            Err(Fehler::Umgelenkt)
        );
        unberuehrt();
        std::fs::remove_dir(ort.join("z")).expect("junction away");
        std::fs::hard_link(aussen.join("geheim.txt"), ort.join("z.txt")).expect("second name");
        assert_eq!(eigen_baum_freigeben(&ort, Some(&sid)), Err(Fehler::Offen));
        unberuehrt();
        std::fs::remove_file(ort.join("z.txt")).expect("second name away");
        // the folder itself as a junction, as source and as the folder of the target
        let link = basis.join("link");
        junction(&link, &ort);
        assert_eq!(
            eigen_baum_freigeben(&link, Some(&sid)),
            Err(Fehler::Umgelenkt)
        );
        assert_eq!(
            eigen_verschieben(&link, &basis.join("neu")),
            Err(Fehler::Umgelenkt)
        );
        let quelle = basis.join("quelle");
        drop(eigen_anlegen(&quelle, Art::Ordner).expect("source"));
        assert_eq!(
            eigen_verschieben(&quelle, &link.join("neu")),
            Err(Fehler::Umgelenkt)
        );
        assert!(quelle.is_dir());
        eigen_baum_freigeben(&ort, Some(&sid)).expect("counter probe");
        let _ = std::fs::remove_dir(&link);
        let _ = std::fs::remove_dir_all(&basis);
    }

    /// A folder made with a reader that makes folders carries exactly its list, read back at the handle. A folder made in it
    /// without a list of its own (a lock folder) takes "Modify" for the reader, inherited. Counter probes: the check of the
    /// plain reader refuses the list, a second creation is `Besteht`, the own SID as reader is `Form`.
    #[test]
    fn mit_unterordnern_anlegen() {
        use std::os::windows::fs::OpenOptionsExt;
        let basis = ordner();
        let leser = leser_sid();
        let eigen = eigene_sid().expect("own SID");
        let k = basis.join("konfig-unterordner");
        let griff = eigen_anlegen_mit_unterordnern(&k, &leser).expect("folder");
        assert_eq!(
            leser::genau_mit_unterordnern(&liste_von(&griff), &eigen, &leser),
            Ok(())
        );
        assert_eq!(
            leser::genau(&liste_von(&griff), &eigen, &leser, Art::Ordner),
            Err(Fehler::Zurueckgelesen)
        );
        drop(griff);
        assert_eq!(
            eigen_anlegen_mit_unterordnern(&k, &leser).err(),
            Some(Fehler::Besteht)
        );
        assert_eq!(
            eigen_anlegen_mit_unterordnern(&basis.join("konfig-eigen"), &eigen).err(),
            Some(Fehler::Form)
        );
        let sperre = k.join("auth.json.lock");
        std::fs::create_dir(&sperre).expect("lock folder");
        let f = OpenOptions::new()
            .access_mode(READ_CONTROL)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(&sperre)
            .expect("open the lock folder");
        let s = liste_von(&f);
        assert!(
            s.liste
                .as_ref()
                .expect("list")
                .eintraege
                .iter()
                .any(|e| e.sid.as_ref() == Some(&leser)
                    && e.maske == leser::AENDERN
                    && e.flags & liste::GEERBT != 0
                    && e.flags & leser::NUR_VERERBEN == 0),
            "the lock folder takes Modify for the reader"
        );
    }

    /// A folder and a file made with a reader carry exactly the list of the contract, read back at the handle, and pass the
    /// judgement of the reader with the own SID as owner; they open again with the same reader (the next start of the service). A
    /// file made as `.name.neu` and renamed keeps its list. Counter probes: the plain own check refuses them, a second creation is
    /// `Besteht`, the own SID as reader is `Form`.
    #[test]
    fn mit_leser_anlegen_und_wieder_oeffnen() {
        let basis = ordner();
        let leser = leser_sid();
        let eigen = eigene_sid().expect("own SID");
        let mw = basis.join("modellwahl");
        let griff =
            eigen_anlegen_mit_leser(&mw, Art::Ordner, &leser).expect("folder with a reader");
        assert_eq!(
            leser::genau(&liste_von(&griff), &eigen, &leser, Art::Ordner),
            Ok(())
        );
        assert_eq!(
            leser::urteil(&liste_von(&griff), &eigen, &leser, Art::Ordner),
            Ok(())
        );
        drop(griff);
        assert!(eigen_oeffnen_mit_leser(&mw, Art::Ordner, false, &leser).is_ok());
        assert!(eigen_oeffnen_mit_leser(&mw, Art::Ordner, true, &leser).is_ok());
        assert_eq!(
            eigen_oeffnen(&mw, Art::Ordner, false).err(),
            Some(Fehler::Offen),
            "the reader is no own entry"
        );
        let neu = mw.join(".copilot-z.json.neu");
        {
            let mut datei =
                eigen_anlegen_mit_leser(&neu, Art::Datei, &leser).expect("file with a reader");
            assert_eq!(
                leser::genau(&liste_von(&datei), &eigen, &leser, Art::Datei),
                Ok(())
            );
            std::io::Write::write_all(&mut datei, b"{}").expect("write");
            datei.sync_all().expect("flush");
        }
        let ziel = mw.join("copilot-z.json");
        std::fs::rename(&neu, &ziel).expect("rename");
        let datei = eigen_oeffnen_mit_leser(&ziel, Art::Datei, true, &leser)
            .expect("the renamed file keeps its list");
        assert_eq!(
            leser::urteil(&liste_von(&datei), &eigen, &leser, Art::Datei),
            Ok(())
        );
        assert_eq!(std::io::read_to_string(&datei).expect("read"), "{}");
        drop(datei);
        assert_eq!(
            eigen_oeffnen_mit_leser(&ziel, Art::Ordner, false, &leser).err(),
            Some(Fehler::Art)
        );
        assert_eq!(
            eigen_anlegen_mit_leser(&mw, Art::Ordner, &leser).err(),
            Some(Fehler::Besteht)
        );
        assert_eq!(
            eigen_anlegen_mit_leser(&ziel, Art::Datei, &leser).err(),
            Some(Fehler::Besteht)
        );
        assert_eq!(
            eigen_anlegen_mit_leser(&basis.join("selbst"), Art::Ordner, &eigen).err(),
            Some(Fehler::Form)
        );
        assert!(!basis.join("selbst").exists(), "nothing made");
        assert_eq!(
            eigen_oeffnen_mit_leser(&mw, Art::Ordner, false, &eigen).err(),
            Some(Fehler::Form)
        );
        assert_eq!(
            eigen_oeffnen_mit_leser(&mw.join("fehlt"), Art::Datei, false, &leser).err(),
            Some(Fehler::Fehlt)
        );
        let _ = std::fs::remove_dir_all(&basis);
    }

    /// Counter probes of the opening with a reader: an own folder without a reader, another reader, an entry for everyone added,
    /// the inheritance switched on, a file made past the call (it inherits the list of the folder), and a junction.
    #[test]
    fn mit_leser_oeffnen_gegenproben() {
        let basis = ordner();
        let leser = leser_sid();
        assert_eq!(
            eigen_oeffnen_mit_leser(&basis, Art::Ordner, false, &leser).err(),
            Some(Fehler::Offen),
            "an own folder without a reader"
        );
        let mw = basis.join("m");
        drop(eigen_anlegen_mit_leser(&mw, Art::Ordner, &leser).expect("folder with a reader"));
        let anderer = Sid::aus_text("S-1-5-21-1000-1000-1000-1002").expect("form");
        assert_eq!(
            eigen_oeffnen_mit_leser(&mw, Art::Ordner, false, &anderer).err(),
            Some(Fehler::Offen)
        );
        let vererbt = mw.join("vererbt.json");
        std::fs::write(&vererbt, b"{}").expect("a file past the call");
        // Under an elevated token std makes the file with the owner `BUILTIN\Administrators`, and the owner is checked first
        // (`Fremd`, as in `besitzer_administratoren_ist_fremd`); with the own SID as owner the inherited list refuses (`Offen`).
        // Each branch asks for exactly one code.
        let besitzer = besitzer_der_datei(&vererbt);
        let erwartet = if besitzer == administratoren() {
            Fehler::Fremd
        } else {
            assert_eq!(
                besitzer,
                eigene_sid().expect("own SID"),
                "the default owner without elevation"
            );
            Fehler::Offen
        };
        assert_eq!(
            eigen_oeffnen_mit_leser(&vererbt, Art::Datei, true, &leser).err(),
            Some(erwartet),
            "a file made past the call"
        );
        let jeder = basis.join("jeder");
        drop(eigen_anlegen_mit_leser(&jeder, Art::Ordner, &leser).expect("folder with a reader"));
        icacls(&jeder, &["/grant", "*S-1-1-0:(R)"]);
        assert_eq!(
            eigen_oeffnen_mit_leser(&jeder, Art::Ordner, false, &leser).err(),
            Some(Fehler::Offen)
        );
        let geerbt = basis.join("geerbt.json");
        drop(eigen_anlegen_mit_leser(&geerbt, Art::Datei, &leser).expect("file with a reader"));
        icacls(&geerbt, &["/inheritance:e"]);
        assert_eq!(
            eigen_oeffnen_mit_leser(&geerbt, Art::Datei, false, &leser).err(),
            Some(Fehler::Offen)
        );
        let link = basis.join("link");
        let st = Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(&link)
            .arg(&mw)
            .status()
            .expect("mklink");
        assert!(st.success(), "mklink /J");
        assert_eq!(
            eigen_oeffnen_mit_leser(&link, Art::Ordner, false, &leser).err(),
            Some(Fehler::Umgelenkt)
        );
        let _ = std::fs::remove_dir(&link);
        let _ = std::fs::remove_dir_all(&basis);
    }
}

// ---- Tests of the reader of an entry of a service (Windows only; they run in the Windows VM) -------------------------------------

#[cfg(test)]
mod tests_fremd {
    use super::tests::ordner;
    use super::*;

    /// A service of the tests: the form of `NT SERVICE\...`, owner of no entry on the machine.
    fn dienst_sid() -> Sid {
        Sid::aus_text("S-1-5-80-1-2-3-4-5").expect("form")
    }

    /// A reader of the tests: a user SID of no account on the machine.
    fn leser_sid() -> Sid {
        Sid::aus_text("S-1-5-21-1000-1000-1000-1001").expect("form")
    }

    /// With one account the reader never passes: an entry the test user made (even with a reader) has the test user as owner, so
    /// the reader refuses it as `Fremd` for every service, and the own SID as service is `Fremd` too. Counter probes: a missing entry,
    /// a folder in place of a file, a file in place of a folder, a junction in place of the folder.
    /// That a real second account passes, reads and cannot write is a test with an account (holder contract, section 2.2a).
    #[test]
    fn fremd_oeffnen_gegenproben() {
        let basis = ordner();
        let dienst = dienst_sid();
        let eigen = eigene_sid().expect("own SID");
        let mw = basis.join("modellwahl");
        drop(
            eigen_anlegen_mit_leser(&mw, Art::Ordner, &leser_sid()).expect("folder with a reader"),
        );
        let datei = mw.join("copilot-z.json");
        {
            let mut d = eigen_anlegen_mit_leser(&datei, Art::Datei, &leser_sid()).expect("file");
            std::io::Write::write_all(&mut d, b"{}").expect("write");
        }
        // the owner is the test user, not the service
        assert_eq!(
            fremd_oeffnen(&mw, Art::Ordner, &dienst).err(),
            Some(Fehler::Fremd)
        );
        assert_eq!(
            fremd_oeffnen(&datei, Art::Datei, &dienst).err(),
            Some(Fehler::Fremd)
        );
        assert_eq!(fremd_lesen(&datei, &dienst, 1024), Err(Fehler::Fremd));
        // the own SID as service: the reader equals the owner
        assert_eq!(
            fremd_oeffnen(&mw, Art::Ordner, &eigen).err(),
            Some(Fehler::Fremd)
        );
        assert_eq!(fremd_lesen(&datei, &eigen, 1024), Err(Fehler::Fremd));
        // an own folder of the test without a reader
        assert_eq!(
            fremd_oeffnen(&basis, Art::Ordner, &dienst).err(),
            Some(Fehler::Fremd)
        );
        // missing, art
        assert_eq!(
            fremd_oeffnen(&mw.join("fehlt.json"), Art::Datei, &dienst).err(),
            Some(Fehler::Fehlt)
        );
        assert_eq!(
            fremd_oeffnen(&mw, Art::Datei, &dienst).err(),
            Some(Fehler::Art)
        );
        assert_eq!(fremd_lesen(&mw, &dienst, 1024), Err(Fehler::Art));
        assert_eq!(
            fremd_oeffnen(&datei, Art::Ordner, &dienst).err(),
            Some(Fehler::Art)
        );
        // a junction in place of the folder is not followed
        let link = basis.join("link");
        let st = Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(&link)
            .arg(&mw)
            .status()
            .expect("mklink");
        assert!(st.success(), "mklink /J");
        assert_eq!(
            fremd_oeffnen(&link, Art::Ordner, &dienst).err(),
            Some(Fehler::Umgelenkt)
        );
        let _ = std::fs::remove_dir(&link);
        let _ = std::fs::remove_dir_all(&basis);
    }
}

#[cfg(test)]
mod tests_ort {
    use super::*;

    /// The places of the system without the environment (decision of the orchestrator, 02.12.2026): `%ProgramData%` lies on the
    /// drive of the folder of Windows, the volume name of the folder of Windows has its form, and `%ProgramData%` and the
    /// temporary folder pass the volume check at their handles. The line `GEMESSEN` names the raw value and the volume.
    #[test]
    #[allow(clippy::print_stderr)]
    fn die_orte_des_systems_liegen_auf_dem_volume_von_windows() {
        let windows = windows_ordner().expect("folder of Windows");
        let daten = programmdaten().expect("ProgramData");
        let volume = windows_volume().expect("volume of the folder of Windows");
        eprintln!(
            "ort: GEMESSEN windows_ordner={windows:?} roh={:?} programmdaten={daten:?} volume={volume:?} lokale_appdaten={:?} \
             profile_roh={:?} profile_wurzel={:?}",
            programmdaten_roh(),
            lokale_appdaten(),
            profilliste_roh(crate::ort::PROFILE_WERT),
            profile_wurzel()
        );
        let profile = profile_wurzel().expect("folder of the profiles");
        assert!(
            profile
                .to_str()
                .expect("text")
                .get(..3)
                .is_some_and(|k| windows.to_str().expect("text").get(..3) == Some(k)),
            "{profile:?}"
        );
        let laufwerk =
            crate::ort::laufwerk(windows.to_str().expect("text")).expect("drive of Windows");
        let text = daten.to_str().expect("text");
        assert!(
            text.get(..3)
                .is_some_and(|k| k.eq_ignore_ascii_case(&format!("{laufwerk}\\"))),
            "{text}"
        );
        assert!(crate::ort::volume(&volume).is_ok(), "{volume}");
        // without a moved drive letter the volume of `\SystemRoot` is the one of the folder of Windows opened by its path (the
        // way before condition 2 of 02.12.2026)
        let ueber_pfad = OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES | SYNCHRONIZE)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(&windows)
            .map_err(|e| io(&e))
            .and_then(|g| volume_pfad(&g));
        eprintln!("ort: GEMESSEN volume ueber den Pfad {ueber_pfad:?}");
        assert_eq!(
            crate::ort::gleiches_volume(&ueber_pfad.expect("volume by the path"), &volume),
            Ok(())
        );
        let griff = ordner_oeffnen(&daten).expect("ProgramData opens");
        assert_eq!(auf_windows_volume(&griff), Ok(()));
        let tmp = std::env::temp_dir();
        let tmp = PathBuf::from(tmp.to_str().expect("text").trim_end_matches('\\'));
        let griff = ordner_oeffnen(&tmp).expect("temporary folder opens");
        assert_eq!(auf_windows_volume(&griff), Ok(()));
    }
}

#[cfg(test)]
mod tests_laufwerk {
    //! Condition 2 of the decision of the orchestrator, 02.12.2026: a person moves the drive letter `C:` of the own logon
    //! session with `DefineDosDeviceW`, without a flag that needs an administrator. One measurement for the Windows VM, with the
    //! second NTFS drive of the block ([`VARIABLE`]); it runs only with `--ignored`.

    use super::*;
    use std::io::{Read, Write};
    use std::process::Stdio;
    use windows_sys::Win32::Storage::FileSystem::{
        DDD_EXACT_MATCH_ON_REMOVE, DDD_RAW_TARGET_PATH, DDD_REMOVE_DEFINITION, DefineDosDeviceW,
    };

    /// The variable that names the second NTFS drive (`X:`), prepared by an elevated account (`angriff.ps1` of the VM block):
    /// `\WINDOWS`, `\GLOBALROOT\SystemRoot`, the hardened level `\ProgramData\agent-workbench\lauf\<SID>\lauf.json`, whose
    /// text is no JSON, and the model list `\ProgramData\agent-workbench\halter\modellwahl\<SID>\copilot-beispiel.json` with the
    /// owner and the list a list of the holder has ([`HALTER`], the person the one reader); and `\umweg` with `ProgramData` and
    /// the folder of Windows as junctions to the real ones (case 4).
    const VARIABLE: &str = "LAUF_VM_ANGRIFF_LAUFWERK";

    /// The time limit of one run of `werkbank-lauf`.
    const FRIST: Duration = Duration::from_secs(60);

    /// What `QueryDosDeviceW` gives for `name` in this logon session: every target, newest first, joined with `|`, or the error.
    fn ziele(name: &str) -> String {
        let n = breit(name).expect("name");
        let mut puffer = vec![0_u16; 4096];
        let laenge = u32::try_from(puffer.len()).unwrap_or(0);
        // SAFETY: `n` ends with NUL; `puffer` holds `laenge` UTF-16 units; both live for the call. The system writes at most
        // `laenge` units and returns their number, or 0 on failure.
        let k = unsafe { QueryDosDeviceW(n.as_ptr(), puffer.as_mut_ptr(), laenge) } as usize;
        if k == 0 {
            return format!("Err({:?})", letzter());
        }
        puffer[..k.min(puffer.len())]
            .split(|&z| z == 0)
            .filter(|t| !t.is_empty())
            .map(String::from_utf16_lossy)
            .collect::<Vec<_>>()
            .join("|")
    }

    /// One own definition of a DOS device of this logon session (`DefineDosDeviceW`), removed again on drop, also after a panic.
    struct Zuordnung {
        name: Vec<u16>,
        ziel: Vec<u16>,
        roh: bool,
        text: String,
    }

    impl Zuordnung {
        /// Defines `name` as `ziel`, with `roh` as an NT path (`DDD_RAW_TARGET_PATH`, no right of an administrator needed).
        fn setzen(name: &str, ziel: &str, roh: bool) -> Result<Zuordnung, Fehler> {
            let n = breit(name)?;
            let z = breit(ziel)?;
            let flags = if roh { DDD_RAW_TARGET_PATH } else { 0 };
            // SAFETY: both texts end with NUL and live for the call.
            if unsafe { DefineDosDeviceW(flags, n.as_ptr(), z.as_ptr()) } == 0 {
                return Err(letzter());
            }
            Ok(Zuordnung {
                name: n,
                ziel: z,
                roh,
                text: format!("{name} -> {ziel}"),
            })
        }
    }

    impl Drop for Zuordnung {
        #[allow(clippy::print_stderr)]
        fn drop(&mut self) {
            let roh = if self.roh { DDD_RAW_TARGET_PATH } else { 0 };
            // SAFETY: both texts end with NUL and live for the call.
            let genau = unsafe {
                DefineDosDeviceW(
                    DDD_REMOVE_DEFINITION | DDD_EXACT_MATCH_ON_REMOVE | roh,
                    self.name.as_ptr(),
                    self.ziel.as_ptr(),
                )
            } != 0;
            let fehler = (!genau).then(letzter);
            // without an exact match: the newest definition of the name in this session, which is this one
            let neueste = if genau {
                false
            } else {
                // SAFETY: the name ends with NUL and lives for the call; a null target removes the newest definition of the name.
                let rc = unsafe {
                    DefineDosDeviceW(DDD_REMOVE_DEFINITION, self.name.as_ptr(), ptr::null())
                };
                rc != 0
            };
            eprintln!(
                "laufwerk: GEMESSEN entfernt {}: genau={genau} {fehler:?} neueste={neueste}",
                self.text
            );
        }
    }

    /// The counter probe of [`Zuordnung::setzen`]: the first letter of `X:`, then `Z:` down to `D:`, that has no DOS device in this
    /// session (and is not `laufwerk`), defined on the root of `laufwerk` and removed again at once. Gives the letter (`-` if none is
    /// free) and whether the definition worked.
    fn freie_zuordnung(laufwerk: &str) -> (String, Result<(), Fehler>) {
        let frei = std::iter::once(b'X')
            .chain((b'D'..=b'Z').rev())
            .map(|b| format!("{}:", char::from(b)))
            .find(|l| *l != laufwerk && ziele(l).starts_with("Err("));
        match frei {
            None => ("-".to_owned(), Err(Fehler::Besteht)),
            Some(l) => {
                let ergebnis = Zuordnung::setzen(&l, &format!("{laufwerk}\\"), false).map(drop);
                (l, ergebnis)
            }
        }
    }

    /// The verdict of a refused definition of `C:` from the counter probe with a free letter: "not possible" only when the free
    /// letter worked and `C:` gave `Os(5)` (access denied); otherwise no definition worked in this session, nothing is measured.
    fn abgelehnt_urteil(gegen_frei: Result<(), Fehler>, c: Fehler) -> &'static str {
        if gegen_frei.is_ok() && c == Fehler::Os(5) {
            "die Gegenprobe gelingt: die Person kann C: nicht umlegen, der Angriff ist nicht moeglich"
        } else {
            "NICHT GEMESSEN, keine Zuordnung in dieser Sitzung"
        }
    }

    /// The volume path of `pfad` opened by its path; for the folder of Windows the way before condition 2.
    fn ueber_pfad(pfad: &Path) -> Result<String, Fehler> {
        volume_pfad(&ueber_pfad_griff(pfad)?)
    }

    /// The three ways to the volume of the folder of Windows, each read anew: by the path of [`windows_ordner`] (alt), by
    /// `\\?\GLOBALROOT\SystemRoot` (the direction of the orchestrator), by `\SystemRoot` with `NtOpenFile` (the way of
    /// [`windows_volume`]).
    fn drei_wege() -> [Result<String, Fehler>; 3] {
        [
            windows_ordner().and_then(|w| ueber_pfad(&w)),
            ueber_pfad(Path::new(r"\\?\GLOBALROOT\SystemRoot")),
            systemroot_oeffnen().and_then(|g| volume_pfad(&g)),
        ]
    }

    /// The volume name `Volume{…}` of a volume path, or the error.
    fn name(v: &Result<String, Fehler>) -> String {
        match v {
            Ok(p) => crate::ort::volume(p).map_or_else(|e| format!("{e:?}({p})"), str::to_owned),
            Err(e) => format!("Err({e:?})"),
        }
    }

    fn gleich(a: &Result<String, Fehler>, b: &Result<String, Fehler>) -> bool {
        matches!((a, b), (Ok(a), Ok(b)) if crate::ort::gleiches_volume(a, b).is_ok())
    }

    /// One run of `programm` with the start file `start` in the folder `ordner`, with only `SystemRoot`, `PATH` and `SystemDrive`
    /// of the own environment (step 0 refuses the TLS variables): exit code and stderr, or what came instead.
    fn lauf(programm: &str, start: &Path, ordner: &Path) -> (Option<i32>, String) {
        let mut befehl = Command::new(programm);
        befehl
            .arg(start)
            .current_dir(ordner)
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        for n in ["SystemRoot", "PATH", "SystemDrive"] {
            if let Some(w) = std::env::var_os(n) {
                befehl.env(n, w);
            }
        }
        let mut kind = match befehl.spawn() {
            Ok(k) => k,
            Err(e) => return (None, format!("kein Start: {e}")),
        };
        let mut fehler = String::new();
        if let Some(mut s) = kind.stderr.take() {
            let _ = s.read_to_string(&mut fehler);
        }
        let ende = Instant::now() + FRIST;
        loop {
            match kind.try_wait() {
                Ok(Some(st)) => return (st.code(), fehler),
                Ok(None) if Instant::now() < ende => std::thread::sleep(Duration::from_millis(50)),
                _ => {
                    let _ = kind.kill();
                    let _ = kind.wait();
                    return (None, format!("kein Ende in {FRIST:?}: {fehler}"));
                }
            }
        }
    }

    /// The judgement of the run under an own target of `C:` against the counter probe (the same start with the global `C:`).
    /// The counter probe must reach step 3 (78) and must not be `lauf.konfig_kaputt` or `lauf.ort_fremd`. Under the own target the
    /// run must end with 78 `lauf.ort_fremd` before step 3 (decision of the orchestrator, 02.12.2026, condition 2: an own target
    /// of the drive of the system ends the start). alt: "the run passes with the line of the counter probe or with 78
    /// `lauf.ort_fremd`". A run that does not start or gives no line is no judgement and a breach. Gives the breaches.
    fn lauf_urteil(gegen: &(Option<i32>, String), angriff: &(Option<i32>, String)) -> Vec<String> {
        let kaputt = |z: &str| z.starts_with("lauf.konfig_kaputt:");
        let fremd = |z: &str| z.starts_with("lauf.ort_fremd:");
        let mut brueche = Vec::new();
        if gegen.0 != Some(78) || kaputt(&gegen.1) || fremd(&gegen.1) {
            brueche.push(format!(
                "die Gegenprobe endet nicht mit 78 vor lauf.json, liest es kaputt oder nennt den Ort fremd: {gegen:?}"
            ));
        }
        if !(angriff.0 == Some(78) && fremd(&angriff.1)) {
            brueche.push(format!(
                "ANGRIFF GELINGT oder kein Urteil: unter dem eigenen C: {angriff:?} statt 78 lauf.ort_fremd, mit dem globalen {gegen:?}"
            ));
        }
        brueche
    }

    /// The run of `werkbank-lauf` under the own target `wann`, judged by [`lauf_urteil`] against `gegenprobe`; without the
    /// program or the start file a breach.
    #[allow(clippy::print_stderr)]
    fn lauf_unter(
        wann: &str,
        programm: Option<&str>,
        start: &Path,
        start_ordner: &Path,
        gegenprobe: Option<&(Option<i32>, String)>,
    ) -> Vec<String> {
        let angriff = programm.map(|weg| lauf(weg, start, start_ordner));
        eprintln!("laufwerk: GEMESSEN werkbank-lauf unter {wann} {angriff:?}");
        match (gegenprobe, &angriff) {
            (Some(gegen), Some(unter)) => {
                let urteil = lauf_urteil(gegen, unter);
                eprintln!(
                    "laufwerk: GEMESSEN ANGRIFF {wann} {}",
                    if urteil.is_empty() {
                        "SCHEITERT"
                    } else {
                        "GELINGT oder kein Urteil"
                    }
                );
                urteil
            }
            _ => vec![format!(
                "werkbank-lauf unter {wann} nicht gemessen (kein Programm neben dem Test oder keine Startdatei)"
            )],
        }
    }

    /// The breach when [`systemlaufwerk_eigen`] does not give `soll` under `wann`.
    #[allow(clippy::print_stderr)]
    fn eigen_soll(wann: &str, soll: bool) -> Option<String> {
        let eigen = systemlaufwerk_eigen();
        eprintln!("laufwerk: GEMESSEN {wann} systemlaufwerk_eigen={eigen:?}");
        (eigen != Ok(soll))
            .then(|| format!("{wann}: systemlaufwerk_eigen={eigen:?} statt Ok({soll})"))
    }

    /// A text as JSON, without the quotes.
    fn json(p: &Path) -> String {
        p.to_str().expect("text").replace('\\', "\\\\")
    }

    /// The service SID of `NT SERVICE\wb-halter`, the owner of every model list under Windows: the value of the holder contract
    /// and its cases (`rust/spec/halter/faelle/kw-konten-leer.json`), computed from the name by `peerkanal::Sid::dienst` and
    /// checked in the tests of `modellwahl`. `winsys` has no SHA-1, so the test takes the value of the contract.
    const HALTER: &str = "S-1-5-80-286258773-1510758352-1102737213-2997315986-225928801";

    /// The target of the model list the VM block lays down (`copilot-<ziel>.json`, the rule of `modellwahl::datei::datei`).
    const LISTE: &str = "copilot-beispiel.json";

    /// The folder of the model lists of the account `sid` below `programmdaten`, as `modellwahl::datei::windows_ordner` builds it.
    fn listenordner(programmdaten: &Path, sid: &Sid) -> PathBuf {
        programmdaten
            .join("agent-workbench")
            .join("halter")
            .join("modellwahl")
            .join(sid.text())
    }

    /// The way of the model list of `modellwahl::copilot_liste` under Windows, without the comparison of the final path: the
    /// folder with [`fremd_oeffnen`], then the file with [`fremd_lesen`], with `halter` as owner. Gives both results.
    fn liste_lesen(ordner: &Path, halter: &Sid) -> [Result<usize, Fehler>; 2] {
        [
            fremd_oeffnen(ordner, Art::Ordner, halter).map(|_| 0),
            fremd_lesen(&ordner.join(LISTE), halter, 262_144).map(|b| b.len()),
        ]
    }

    /// The checks of [`fremd_oeffnen`] without the volume at the end (the same open, art, owner and list): so the line says
    /// whether the volume is the only check that stops the entry. With the owner the entry has.
    fn ohne_volume(pfad: &Path, art: Art, halter: &Sid) -> String {
        let lesen = if art == Art::Datei {
            FILE_GENERIC_READ
        } else {
            0
        };
        let geprueft = OpenOptions::new()
            .access_mode(READ_CONTROL | FILE_READ_ATTRIBUTES | SYNCHRONIZE | lesen)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_DELETE)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .security_qos_flags(SECURITY_IDENTIFICATION)
            .open(pfad)
            .map_err(|e| io(&e))
            .and_then(|d| {
                let (attribute, platte) = art_lesen(&d)?;
                let s = sicherheit(roh(&d), SE_FILE_OBJECT)?;
                let urteil = fremd::pruefen(attribute, platte, &s, halter, &eigene_sid()?, art);
                Ok(format!(
                    "{urteil:?} besitzer={:?}",
                    s.besitzer.as_ref().map(Sid::text)
                ))
            });
        match geprueft {
            Ok(t) => t,
            Err(e) => format!("Err({e:?})"),
        }
    }

    /// The model list on the second drive in both ways: [`liste_lesen`] and [`ohne_volume`] for the folder and the file.
    fn liste_zeile(ordner: &Path, halter: &Sid) -> ([Result<usize, Fehler>; 2], String) {
        let ergebnis = liste_lesen(ordner, halter);
        let zeile = format!(
            "fremd_oeffnen(Ordner)={:?} fremd_lesen({LISTE})={:?} ohne_volume(Ordner)={} ohne_volume({LISTE})={}",
            ergebnis[0],
            ergebnis[1],
            ohne_volume(ordner, Art::Ordner, halter),
            ohne_volume(&ordner.join(LISTE), Art::Datei, halter)
        );
        (ergebnis, zeile)
    }

    /// The texts of the system with `C:` whose final paths `lauf` compares: stage 11 [`profilordner`], [`windows_ordner`],
    /// [`programme_ordner`]; step 6b [`lokale_appdaten`], [`programmdaten`]. alt: only [`profilordner`], [`programme_ordner`] and
    /// [`lokale_appdaten`].
    fn texte() -> [(&'static str, Result<PathBuf, Fehler>); 5] {
        [
            ("profilordner", profilordner()),
            ("windows_ordner", windows_ordner()),
            ("programme_ordner", programme_ordner()),
            ("lokale_appdaten", lokale_appdaten()),
            ("programmdaten", programmdaten()),
        ]
    }

    /// The final path of the folder `text` through the DOS devices of the session ([`ordner_oeffnen`], the way of stage 11 and
    /// step 6b before condition 2) and through the global ones ([`global_ordner_oeffnen`], the way of now).
    fn zwei_endpfade(text: &Path) -> [Result<String, Fehler>; 2] {
        [
            ordner_oeffnen(text).and_then(|g| kanonisch(&g)),
            pfad::global_name(text)
                .and_then(|n| global_ordner_oeffnen(&n))
                .and_then(|g| kanonisch(&g)),
        ]
    }

    /// The breaches of the global way: each final path by [`global_ordner_oeffnen`] in `jetzt` must be the one `vorher` had
    /// without an own target (the real place); `wann` names the case.
    fn global_bleibt(
        wann: &str,
        vorher: &[[Result<String, Fehler>; 2]],
        jetzt: &[[Result<String, Fehler>; 2]],
    ) -> Vec<String> {
        vorher
            .iter()
            .zip(jetzt)
            .zip(texte())
            .filter(|((v, j), _)| !(v[1].is_ok() && v[1] == j[1]))
            .map(|((v, j), (was, _))| {
                format!(
                    "{wann}: der globale Weg von {was} zeigt nicht auf den echten Ort: {:?} statt {:?}",
                    j[1], v[1]
                )
            })
            .collect()
    }

    /// Where a handle on `pfad` points: the final path with the drive (`kanonisch`), the volume name, and whether that volume is
    /// the one of `\SystemRoot` (`systemroot`).
    fn zeigt(griff: &Result<File, Fehler>, systemroot: &Result<String, Fehler>) -> String {
        match griff {
            Err(e) => format!("Err({e:?})"),
            Ok(g) => {
                let volume = volume_pfad(g);
                format!(
                    "endpfad={:?} volume={} windows_volume={}",
                    kanonisch(g),
                    name(&volume),
                    gleich(&volume, systemroot)
                )
            }
        }
    }

    /// One line per text of [`texte`]: the text, where a handle on it points through the DOS devices of the session
    /// ([`ordner_oeffnen`], links followed, as stage 11 and step 6b opened them before condition 2), where the same text points in
    /// the global namespace by `\\?\GLOBALROOT\GLOBAL??\<text>` (valid while `GLOBALROOT` of the session is not moved), and where
    /// it points by [`global_ordner_oeffnen`] (`\GLOBAL??\<text>` with `NtOpenFile`, the way of stage 11 and step 6b now). Gives
    /// per text the two final paths of [`zwei_endpfade`].
    #[allow(clippy::print_stderr)]
    fn texte_messen(
        wann: &str,
        systemroot: &Result<String, Fehler>,
    ) -> Vec<[Result<String, Fehler>; 2]> {
        let mut endpfade = Vec::new();
        for (was, text) in texte() {
            let (sitzung, global, neu) = match &text {
                Ok(t) => (
                    zeigt(&ordner_oeffnen(t), systemroot),
                    zeigt(
                        &ueber_pfad_griff(Path::new(&format!(
                            r"\\?\GLOBALROOT\GLOBAL??\{}",
                            t.display()
                        ))),
                        systemroot,
                    ),
                    zeigt(
                        &pfad::global_name(t).and_then(|n| global_ordner_oeffnen(&n)),
                        systemroot,
                    ),
                ),
                Err(e) => (
                    format!("Err({e:?})"),
                    format!("Err({e:?})"),
                    format!("Err({e:?})"),
                ),
            };
            eprintln!(
                "laufwerk: GEMESSEN {wann} {was}={text:?} sitzung: {sitzung} global: {global} global_ordner_oeffnen: {neu}"
            );
            endpfade.push(match &text {
                Ok(t) => zwei_endpfade(t),
                Err(e) => [Err(*e), Err(*e)],
            });
        }
        endpfade
    }

    /// Makes below `ziel` (a drive `X:` or a folder) the folders of the texts of [`texte`] that start with `C:\`, as the
    /// person; writes each result. Gives the new top folders below `ziel`, for the removal at the end.
    #[allow(clippy::print_stderr)]
    fn texte_nachbauen(ziel: &str) -> Vec<PathBuf> {
        let mut neu = Vec::new();
        for (was, text) in texte() {
            let Some(rest) = text
                .ok()
                .and_then(|t| t.to_str().map(str::to_owned))
                .filter(|t| t.get(..3).is_some_and(|k| k.eq_ignore_ascii_case(r"C:\")))
                .map(|t| t[3..].to_owned())
            else {
                continue;
            };
            let oben = PathBuf::from(format!(
                r"{ziel}\{}",
                rest.split('\\').next().unwrap_or_default()
            ));
            if std::fs::symlink_metadata(&oben).is_err() && !neu.contains(&oben) {
                neu.push(oben);
            }
            let pfad = PathBuf::from(format!(r"{ziel}\{rest}"));
            let angelegt = std::fs::create_dir_all(&pfad);
            eprintln!(
                "laufwerk: GEMESSEN nachgebaut {was} {} {angelegt:?}",
                pfad.display()
            );
        }
        neu
    }

    /// A handle on `pfad` with attributes only, links followed, everything shared (as [`ueber_pfad`]).
    fn ueber_pfad_griff(pfad: &Path) -> Result<File, Fehler> {
        OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES | SYNCHRONIZE)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(pfad)
            .map_err(|e| io(&e))
    }

    /// The person moves `C:` of the own logon session (decision of the orchestrator, 02.12.2026, condition 2). Measured and
    /// written word for word: `GetSystemWindowsDirectoryW` ([`windows_ordner`]), the volume of the folder of Windows by its path
    /// (alt), by `\\?\GLOBALROOT\SystemRoot` and by `\SystemRoot` ([`windows_volume`]), [`programmdaten`], the opens of the level,
    /// the folder of the person and `lauf.json`, "not redirected" alone, and `werkbank-lauf` (next to this test program) as the
    /// person with its own start file on the second drive. Three cases, each removed again (`DDD_REMOVE_DEFINITION`):
    /// Without a definition: the texts of stage 11 and step 6b ([`texte`]) have the same final path through the session and by
    /// [`global_ordner_oeffnen`], and [`systemlaufwerk_eigen`] is `Ok(false)`.
    /// 1. `C:` on the root of the second drive: the volume of `\SystemRoot` stays, and the three opens end with `Volume`; the run
    ///    ends with 78 `lauf.ort_fremd` ([`lauf_urteil`]; alt: "the line of the counter probe or 78 `lauf.ort_fremd`, never
    ///    `lauf.konfig_kaputt`"). Before it a free letter is defined on the root of the second drive ([`freie_zuordnung`]); a
    ///    refused `C:` is "the attack is not possible" only when that worked and `C:` gave `Os(5)`, otherwise "NICHT GEMESSEN"
    ///    ([`abgelehnt_urteil`]). A definition that does not move `C:\WINDOWS` is written and judged as "the attack is not
    ///    possible".
    ///    The way of the model list of `modellwahl` (folder with [`fremd_oeffnen`], file with [`fremd_lesen`], no comparison of the
    ///    final path) at the place of `C:\ProgramData` ends with `Volume` too ([`liste_zeile`]); its counter probe without a
    ///    definition, by the path on the second drive, as well. The texts of stage 11 and step 6b ([`texte`]) are measured with the
    ///    place a handle on each points to through the session and in the global namespace ([`texte_messen`]), before and after the
    ///    person makes their folders on the second drive ([`texte_nachbauen`]); judged: the final path by
    ///    [`global_ordner_oeffnen`] stays the real one ([`global_bleibt`]), and [`systemlaufwerk_eigen`] is `Ok(true)`. alt: the
    ///    texts measured only.
    /// 2. `GLOBALROOT` of the session on `\GLOBALROOT` of the second drive: measured only, whether `\\?\GLOBALROOT` follows the
    ///    session; the volume of `\SystemRoot` must stay.
    /// 3. `C:` as an NT path on a folder of the person on the volume of Windows (`DDD_RAW_TARGET_PATH`): the three opens are
    ///    refused (expected `Umgelenkt`: the final path names the folder of the person). The texts of stage 11 and 6b are
    ///    measured and judged as in case 1, with their folders made in the folder of the person; no run of `werkbank-lauf`.
    /// 4. `C:` on the folder `\umweg` of the second drive, whose `ProgramData` and folder of Windows are junctions to the real
    ///    ones (made by the VM block): measured only, the open of the level, its final path, `lauf.json` and the model list; the
    ///    texts of stage 11 and 6b, with their folders made by the person below `\umweg`, judged as in case 1; the run ends with
    ///    78 `lauf.ort_fremd`; the volume of `\SystemRoot` must stay. alt: the texts measured only, no run.
    ///
    /// The definition lives in the logon session, so every process of that session sees it, also a child; the block runs the
    /// test over its own `ssh` login. At the end both names must have their old targets.
    #[test]
    #[ignore = "moves C: of the own logon session; needs the second NTFS drive of the VM block (LAUF_VM_ANGRIFF_LAUFWERK)"]
    #[allow(clippy::print_stderr, clippy::too_many_lines)]
    fn vm_umgelegtes_laufwerk() {
        let Ok(laufwerk) = std::env::var(VARIABLE) else {
            eprintln!("laufwerk: NICHT GEMESSEN, {VARIABLE} ist nicht gesetzt");
            return;
        };
        let form = laufwerk.as_bytes();
        assert!(
            form.len() == 2 && form[0].is_ascii_uppercase() && form[1] == b':' && laufwerk != "C:",
            "{VARIABLE}={laufwerk:?} has not the form X:"
        );
        let sid = eigene_sid().expect("own SID");
        let windows = windows_ordner().expect("folder of Windows");
        let daten = programmdaten().expect("ProgramData");
        let ebene = daten.join("agent-workbench");
        let ordner = ebene.join("lauf").join(sid.text());
        let konfig = ordner.join("lauf.json");
        let fremd = ueber_pfad(Path::new(&format!("{laufwerk}\\")));
        let vorher_c = ziele("C:");
        let vorher_root = ziele("GLOBALROOT");
        let vorher = drei_wege();
        let gemerkt = windows_volume();
        eprintln!(
            "laufwerk: GEMESSEN vorher C:={vorher_c} GLOBALROOT={vorher_root} windows_ordner={windows:?} programmdaten={daten:?} \
             zweites_laufwerk={} alt={} globalroot={} systemroot={} windows_volume={}",
            name(&fremd),
            name(&vorher[0]),
            name(&vorher[1]),
            name(&vorher[2]),
            name(&gemerkt)
        );
        let mut brueche = Vec::new();
        if !gleich(&vorher[2], &gemerkt) || !gleich(&vorher[0], &vorher[2]) {
            brueche.push("ohne Zuordnung sind die Wege nicht gleich".to_owned());
        }

        // the model list of the VM block on the second drive, read by its own path without a definition (counter probe of the way of
        // `modellwahl`): the volume stops it
        let halter = Sid::aus_text(HALTER).expect("form of the service SID");
        let fremd_liste = listenordner(Path::new(&format!(r"{laufwerk}\ProgramData")), &sid);
        let (gegen_liste, zeile) = liste_zeile(&fremd_liste, &halter);
        eprintln!(
            "laufwerk: GEMESSEN liste ohne Zuordnung {} {zeile}",
            fremd_liste.display()
        );
        for (was, ergebnis) in [
            ("fremd_oeffnen", &gegen_liste[0]),
            ("fremd_lesen", &gegen_liste[1]),
        ] {
            if *ergebnis != Err(Fehler::Volume) {
                brueche.push(format!(
                    "{was} auf {laufwerk} ohne Zuordnung: {ergebnis:?} statt Err(Volume)"
                ));
            }
        }
        // the texts of stage 11 and step 6b without a definition: the global way gives the final paths of the way through the
        // session, and the session has no own target of the drive of the system
        let vorher_texte = texte_messen("vorher", &vorher[2]);
        for ((was, _), [sitzung, global]) in texte().iter().zip(&vorher_texte) {
            if sitzung.is_err() || sitzung != global {
                brueche.push(format!(
                    "ohne Zuordnung: {was} global {global:?}, ueber die Sitzung {sitzung:?}"
                ));
            }
        }
        brueche.extend(eigen_soll("vorher", false));
        // the new top folders the person makes on the second drive in case 1, removed at the end
        let mut nachgebaut = Vec::new();

        // the program by its volume path and its own start file on the second drive: under the moved C: every path on C: leads
        // to the second drive, so only these two stay the same in both runs. The start file is the input of the person; the
        // attack is about the level below ProgramData.
        let programm = std::env::current_exe()
            .ok()
            .and_then(|t| t.parent().map(|o| o.join("werkbank-lauf.exe")))
            .filter(|p| p.is_file())
            .map(|p| ueber_pfad(&p));
        let start_ordner = PathBuf::from(format!(r"{laufwerk}\dosdevice-{}", std::process::id()));
        let start = start_ordner.join("start.json");
        let start_da = eigen_anlegen(&start_ordner, Art::Ordner)
            .and_then(|_| eigen_anlegen(&start, Art::Datei))
            .and_then(|mut d| {
                write!(
                    d,
                    r#"{{"fassung":1,"sitzung":"s-1","harness":"pi","modell":"qwen3:8b","route":"lokal-beispiel","kunde":"k-beispiel","arbeitsordner":"{}"}}"#,
                    json(&start_ordner.join("arbeit"))
                )
                .map_err(|e| io(&e))
            });
        eprintln!(
            "laufwerk: GEMESSEN programm={programm:?} startdatei={} {start_da:?}",
            start.display()
        );
        let mit_lauf = match (&programm, &start_da) {
            (Some(Ok(p)), Ok(())) => Some(p.clone()),
            _ => None,
        };
        let gegenprobe = mit_lauf
            .as_deref()
            .map(|weg| lauf(weg, &start, &start_ordner));
        eprintln!("laufwerk: GEMESSEN gegenprobe (eigenes C:) {gegenprobe:?}");

        // counter probe of the definition itself (decision of 02.12.2026): a free letter on the root of the second drive. Only if it
        // works in this session does a refused `C:` say that the person cannot move `C:`
        let (frei, gegen_frei) = freie_zuordnung(&laufwerk);
        eprintln!("laufwerk: GEMESSEN gegenprobe {frei} -> {laufwerk}\\ {gegen_frei:?}");

        // case 1: C: on the root of the second drive
        match Zuordnung::setzen("C:", &format!("{laufwerk}\\"), false) {
            Err(e) => eprintln!(
                "laufwerk: GEMESSEN C: -> {laufwerk}\\ abgelehnt {e:?}; {}",
                abgelehnt_urteil(gegen_frei, e)
            ),
            Ok(zuordnung) => {
                eprintln!(
                    "laufwerk: GEMESSEN C: -> {laufwerk}\\ gelingt in dieser Sitzung (gegenprobe {frei} {gegen_frei:?}); das Urteil \
                     ueber den Fix folgt"
                );
                let c_ziele = ziele("C:");
                let wege = drei_wege();
                let wirkt = gleich(&wege[0], &fremd);
                let text = windows_ordner();
                let orte = programmdaten();
                let r_ebene = eltern_oeffnen(&ebene).map(drop);
                let r_ordner = verwaltet_oeffnen(&ordner, Art::Ordner, &sid).map(drop);
                let r_datei = verwaltet_oeffnen(&konfig, Art::Datei, &sid).map(drop);
                let r_umgelenkt = nicht_umgelenkt_oeffnen(&konfig, Art::Datei).map(drop);
                let griff = OpenOptions::new()
                    .access_mode(FILE_READ_ATTRIBUTES | SYNCHRONIZE)
                    .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
                    .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
                    .open(&konfig)
                    .map_err(|e| io(&e));
                let endpfad = griff.as_ref().map_err(|e| *e).and_then(kanonisch);
                let griff_volume = griff.as_ref().map_err(|e| *e).and_then(volume_pfad);
                // the check of the volume with the way before condition 2 and with the way of now
                let alt_nimmt = match (&griff_volume, &wege[0]) {
                    (Ok(volume), Ok(alt)) => crate::ort::gleiches_volume(volume, alt),
                    (Err(e), _) | (_, Err(e)) => Err(*e),
                };
                let neu_nimmt = griff.as_ref().map_err(|e| *e).and_then(auf_windows_volume);
                drop(griff);
                // the way of the model list (`modellwahl`) at the place of `C:\ProgramData`, and the texts of stage 11 and 6b
                let liste = listenordner(&daten, &sid);
                let (unter_liste, zeile) = liste_zeile(&liste, &halter);
                eprintln!(
                    "laufwerk: GEMESSEN C: -> {laufwerk}\\ liste {} {zeile}",
                    liste.display()
                );
                let wann = format!(r"C: -> {laufwerk}\");
                let unter_texte = texte_messen(&format!("{wann} ohne Ordner"), &wege[2]);
                brueche.extend(global_bleibt(
                    &format!("{wann} ohne Ordner"),
                    &vorher_texte,
                    &unter_texte,
                ));
                brueche.extend(eigen_soll(&wann, true));
                eprintln!(
                    "laufwerk: GEMESSEN C: -> {laufwerk}\\ C:={c_ziele} wirkt={wirkt} GetSystemWindowsDirectoryW={text:?} alt={} \
                     globalroot={} systemroot={} programmdaten={orte:?}",
                    name(&wege[0]),
                    name(&wege[1]),
                    name(&wege[2])
                );
                eprintln!(
                    "laufwerk: GEMESSEN C: -> {laufwerk}\\ eltern_oeffnen={r_ebene:?} verwaltet_oeffnen(Ordner)={r_ordner:?} \
                     verwaltet_oeffnen(lauf.json)={r_datei:?} nicht_umgelenkt_oeffnen(lauf.json)={r_umgelenkt:?} \
                     endpfad(lauf.json)={endpfad:?} volume(lauf.json)={} alter_weg_nimmt_an={alt_nimmt:?} \
                     neuer_weg={neu_nimmt:?}",
                    name(&griff_volume)
                );
                brueche.extend(lauf_unter(
                    &wann,
                    mit_lauf.as_deref(),
                    &start,
                    &start_ordner,
                    gegenprobe.as_ref(),
                ));
                // after the run, so that it sees the same drive as in the measurement before: the person makes the folders of the
                // texts of stage 11 and 6b on the second drive (by its own letter), then the texts again
                nachgebaut = texte_nachbauen(&laufwerk);
                let mit_texte = texte_messen(&format!("{wann} mit Ordnern der Person"), &wege[2]);
                brueche.extend(global_bleibt(
                    &format!("{wann} mit Ordnern der Person"),
                    &vorher_texte,
                    &mit_texte,
                ));
                drop(zuordnung);
                if !gleich(&wege[2], &vorher[2]) {
                    brueche.push(format!(
                        "der Weg ueber \\SystemRoot folgt C: der Sitzung: {}",
                        name(&wege[2])
                    ));
                }
                if wirkt {
                    for (was, ergebnis) in [
                        ("eltern_oeffnen", r_ebene),
                        ("verwaltet_oeffnen(Ordner)", r_ordner),
                        ("verwaltet_oeffnen(lauf.json)", r_datei),
                        ("auf_windows_volume(lauf.json)", neu_nimmt),
                        ("fremd_oeffnen(Liste, Ordner)", unter_liste[0].map(|_| ())),
                        ("fremd_lesen(Liste)", unter_liste[1].map(|_| ())),
                    ] {
                        if ergebnis != Err(Fehler::Volume) {
                            brueche.push(format!(
                                "{was} unter C: -> {laufwerk}\\: {ergebnis:?} statt Err(Volume)"
                            ));
                        }
                    }
                } else {
                    eprintln!(
                        "laufwerk: GEMESSEN C: -> {laufwerk}\\ verlegt C:\\WINDOWS nicht; der Angriff ist so nicht moeglich"
                    );
                }
            }
        }

        // case 2: GLOBALROOT of the session on \GLOBALROOT of the second drive
        match Zuordnung::setzen("GLOBALROOT", &format!(r"{laufwerk}\GLOBALROOT"), false) {
            Err(e) => {
                eprintln!(
                    "laufwerk: GEMESSEN GLOBALROOT -> {laufwerk}\\GLOBALROOT abgelehnt {e:?}"
                );
            }
            Ok(zuordnung) => {
                let root_ziele = ziele("GLOBALROOT");
                let wege = drei_wege();
                drop(zuordnung);
                eprintln!(
                    "laufwerk: GEMESSEN GLOBALROOT -> {laufwerk}\\GLOBALROOT GLOBALROOT={root_ziele} alt={} globalroot={} systemroot={} \
                     globalroot_folgt_der_sitzung={}",
                    name(&wege[0]),
                    name(&wege[1]),
                    name(&wege[2]),
                    !gleich(&wege[1], &vorher[1])
                );
                if !gleich(&wege[2], &vorher[2]) {
                    brueche.push(format!(
                        "der Weg ueber \\SystemRoot folgt GLOBALROOT der Sitzung: {}",
                        name(&wege[2])
                    ));
                }
            }
        }

        // case 3: C: as an NT path on a folder of the person on the volume of Windows
        let geraet = vorher_c.split('|').next().unwrap_or_default().to_owned();
        let tmp = std::env::temp_dir();
        let lang = ordner_oeffnen(Path::new(
            tmp.to_str().expect("text").trim_end_matches('\\'),
        ))
        .and_then(|g| kanonisch(&g))
        .map(|k| k.trim_start_matches(r"\\?\").to_owned());
        match lang {
            Ok(lang) if geraet.starts_with(r"\Device\") && lang.get(1..2) == Some(":") => {
                let basis =
                    PathBuf::from(&lang).join(format!("dosdevice-gleich-{}", std::process::id()));
                let rest = |pfad: &Path| pfad.to_str().expect("text")[2..].to_owned();
                let unten = basis.join(rest(&ordner).trim_start_matches('\\'));
                let angelegt = std::fs::create_dir_all(basis.join("WINDOWS"))
                    .and_then(|()| std::fs::create_dir_all(&unten))
                    .and_then(|()| std::fs::write(unten.join("lauf.json"), "kein json"));
                // the folders of the texts of stage 11 and 6b in the folder of the person, before the definition
                texte_nachbauen(basis.to_str().expect("text"));
                let ziel = format!("{geraet}{}", rest(&basis));
                match Zuordnung::setzen("C:", &ziel, true) {
                    Err(e) => eprintln!(
                        "laufwerk: GEMESSEN C: -> {ziel} (roh) abgelehnt {e:?}; angelegt={angelegt:?}"
                    ),
                    Ok(zuordnung) => {
                        let c_ziele = ziele("C:");
                        let wege = drei_wege();
                        let ergebnisse = [
                            eltern_oeffnen(&ebene).map(drop),
                            verwaltet_oeffnen(&ordner, Art::Ordner, &sid).map(drop),
                            verwaltet_oeffnen(&konfig, Art::Datei, &sid).map(drop),
                        ];
                        let wann = format!("C: -> {ziel} (roh)");
                        let unter_texte = texte_messen(&wann, &wege[2]);
                        brueche.extend(global_bleibt(&wann, &vorher_texte, &unter_texte));
                        // no run of `werkbank-lauf` here: the folder of the person has no `WINDOWS\System32`, so the loader
                        // finds no C runtime under this target (derived), and the run would give no judgement
                        brueche.extend(eigen_soll(&wann, true));
                        drop(zuordnung);
                        eprintln!(
                            "laufwerk: GEMESSEN C: -> {ziel} (roh) angelegt={angelegt:?} C:={c_ziele} alt={} systemroot={} \
                             eltern_oeffnen={:?} verwaltet_oeffnen(Ordner)={:?} verwaltet_oeffnen(lauf.json)={:?}",
                            name(&wege[0]),
                            name(&wege[2]),
                            ergebnisse[0],
                            ergebnisse[1],
                            ergebnisse[2]
                        );
                        if angelegt.is_ok() && ergebnisse.iter().any(Result::is_ok) {
                            brueche.push(format!(
                                "unter C: -> {ziel} nimmt winsys einen Eintrag an: {ergebnisse:?}"
                            ));
                        }
                    }
                }
                let _ = std::fs::remove_dir_all(&basis);
            }
            other => eprintln!(
                "laufwerk: NICHT GEMESSEN Fall 3, Geraet von C: {geraet:?}, temporaerer Ordner {other:?}"
            ),
        }

        // case 4: C: on a folder of the second drive whose ProgramData and folder of Windows are junctions to the real ones (made by
        // the VM block): the opens below ProgramData see the real level, the texts of stage 11 and 6b point to folders of the person
        let umweg = format!(r"{laufwerk}\umweg");
        if std::fs::symlink_metadata(format!(r"{umweg}\ProgramData")).is_ok() {
            let neu = texte_nachbauen(&umweg);
            match Zuordnung::setzen("C:", &umweg, false) {
                Err(e) => eprintln!("laufwerk: GEMESSEN C: -> {umweg} abgelehnt {e:?}"),
                Ok(zuordnung) => {
                    let c_ziele = ziele("C:");
                    let wege = drei_wege();
                    let r_ebene = eltern_oeffnen(&ebene).map(drop);
                    let endpfad = ueber_pfad_griff(&ebene).and_then(|g| kanonisch(&g));
                    let r_datei = verwaltet_oeffnen(&konfig, Art::Datei, &sid).map(drop);
                    let r_liste = liste_lesen(&listenordner(&daten, &sid), &halter);
                    let wann = format!("C: -> {umweg}");
                    let unter_texte = texte_messen(&wann, &wege[2]);
                    brueche.extend(global_bleibt(&wann, &vorher_texte, &unter_texte));
                    brueche.extend(eigen_soll(&wann, true));
                    brueche.extend(lauf_unter(
                        &wann,
                        mit_lauf.as_deref(),
                        &start,
                        &start_ordner,
                        gegenprobe.as_ref(),
                    ));
                    drop(zuordnung);
                    eprintln!(
                        "laufwerk: GEMESSEN C: -> {umweg} C:={c_ziele} alt={} systemroot={} eltern_oeffnen={r_ebene:?} \
                         endpfad(ebene)={endpfad:?} verwaltet_oeffnen(lauf.json)={r_datei:?} fremd_oeffnen(Liste)={:?} \
                         fremd_lesen(Liste)={:?}",
                        name(&wege[0]),
                        name(&wege[2]),
                        r_liste[0],
                        r_liste[1]
                    );
                    if !gleich(&wege[2], &vorher[2]) {
                        brueche.push(format!(
                            "der Weg ueber \\SystemRoot folgt C: -> {umweg}: {}",
                            name(&wege[2])
                        ));
                    }
                }
            }
            nachgebaut.extend(neu);
        } else {
            eprintln!("laufwerk: NICHT GEMESSEN Fall 4, {umweg}\\ProgramData fehlt");
        }

        // the old targets again, and the own files on the second drive removed
        let nachher_c = ziele("C:");
        let nachher_root = ziele("GLOBALROOT");
        let _ = std::fs::remove_file(&start);
        let _ = std::fs::remove_dir(&start_ordner);
        for o in &nachgebaut {
            let _ = std::fs::remove_dir_all(o);
        }
        eprintln!(
            "laufwerk: GEMESSEN nachher C:={nachher_c} GLOBALROOT={nachher_root} startordner_weg={} nachgebaut_weg={}",
            std::fs::symlink_metadata(&start_ordner).is_err(),
            nachgebaut
                .iter()
                .all(|o| std::fs::symlink_metadata(o).is_err())
        );
        if nachher_c != vorher_c || nachher_root != vorher_root {
            brueche.push(format!(
                "die alten Ziele sind nicht zurueck: C:={nachher_c} GLOBALROOT={nachher_root}"
            ));
        }
        eprintln!("laufwerk: GEMESSEN {} Brueche {brueche:?}", brueche.len());
        assert!(brueche.is_empty(), "{brueche:?}");
    }
}

#[cfg(test)]
mod tests_protokoll {
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;
    use crate::liste::GEERBT;

    /// `erhoeht` reads the token. Both: a parent that is an own folder of the person fails the check of the parent (`Fremd`),
    /// and nothing is made. Not elevated: the creation ends with `Os` (the system refuses the owner) and leaves nothing.
    /// Elevated: the log folder is made below `%ProgramData%` for the own user as the person; while the handle of the creation is
    /// held, `protokoll_oeffnen` ends with `Os(32)` as `verwaltet_oeffnen` does in `verwaltet_anlegen_und_sofort_oeffnen` (same
    /// creation, same sharing; derived, not measured). With the handle closed it takes the folder; a second creation is `Besteht`;
    /// a file made inside inherits the four entries (each `INHERITED_ACE`, without the flags of handing down, with the same
    /// masks); another person, the check of `verwaltet_oeffnen` (the person may write) and a folder of `verwaltet_anlegen_mit_leser`
    /// are refused.
    #[test]
    #[allow(clippy::print_stderr)]
    fn protokoll_anlegen_und_oeffnen() {
        static N: AtomicU32 = AtomicU32::new(0);
        let hoch = erhoeht().expect("token");
        eprintln!("winsys: GEMESSEN erhoeht={hoch}");
        let person = eigene_sid().expect("own SID");
        let fremd_eltern = tests::ordner();
        let darunter = fremd_eltern.join("protokoll");
        assert_eq!(
            protokoll_anlegen(&darunter, &person).err(),
            Some(Fehler::Fremd)
        );
        assert!(!darunter.exists());
        let _ = std::fs::remove_dir_all(&fremd_eltern);
        let neu = || {
            programmdaten().expect("ProgramData").join(format!(
                "winsys-protokoll-{}-{}",
                std::process::id(),
                N.fetch_add(1, Ordering::Relaxed)
            ))
        };
        let o = neu();
        if !hoch {
            let e = protokoll_anlegen(&o, &person).err();
            eprintln!("winsys: GEMESSEN ohne Erhoehung {e:?}");
            assert!(matches!(e, Some(Fehler::Os(_))), "{e:?}");
            assert!(!o.exists(), "nothing is left");
            return;
        }
        let griff = protokoll_anlegen(&o, &person).expect("log folder");
        assert_eq!(protokoll_oeffnen(&o, &person).err(), Some(Fehler::Os(32)));
        drop(griff);
        assert!(protokoll_oeffnen(&o, &person).is_ok());
        assert_eq!(protokoll_anlegen(&o, &person).err(), Some(Fehler::Besteht));
        let d = o.join("vorgabe.anker.jsonl");
        {
            let mut f = File::create_new(&d).expect("file of the chain");
            std::io::Write::write_all(&mut f, b"{}\n").expect("write");
        }
        let f = File::open(&d).expect("open");
        let s = sicherheit(roh(&f), SE_FILE_OBJECT).expect("list of the file");
        drop(f);
        let geerbt: Vec<_> = s
            .liste
            .expect("list")
            .eintraege
            .iter()
            .map(|e| (e.flags, e.maske, e.sid.clone()))
            .collect();
        eprintln!("winsys: GEMESSEN Datei {geerbt:?}");
        assert_eq!(
            geerbt,
            vec![
                (GEERBT, 0x001F_01FF, Some(Sid::administratoren())),
                (GEERBT, 0x001F_01FF, Some(Sid::system())),
                (GEERBT, 0x0013_01BF, Some(person.clone())),
                (GEERBT, 0x0013_01BF, Some(verwaltet::protokoll::dienst())),
            ]
        );
        let anderer = Sid::aus_text("S-1-5-21-1-2-3-1002").expect("form");
        assert_eq!(protokoll_oeffnen(&o, &anderer).err(), Some(Fehler::Offen));
        assert_eq!(
            verwaltet_oeffnen(&o, Art::Ordner, &person).err(),
            Some(Fehler::Offen)
        );
        assert_eq!(protokoll_oeffnen(&d, &person).err(), Some(Fehler::Art));
        std::fs::remove_file(&d).expect("remove file");
        std::fs::remove_dir(&o).expect("remove folder");
        let lauf = neu();
        drop(verwaltet_anlegen_mit_leser(&lauf, Art::Ordner, &person).expect("run folder"));
        assert_eq!(protokoll_oeffnen(&lauf, &person).err(), Some(Fehler::Offen));
        std::fs::remove_dir(&lauf).expect("remove run folder");
    }

    /// Files of the chain (gate 3; derived, not measured until the next VM block). Elevated only: a parent kept by the
    /// administrators below `%ProgramData%`, in it the log folder `<own SID>`. Then:
    /// - `link_zahl`: a new file has 1 link, after `std::fs::hard_link` 2.
    /// - Making with `Anhaengen` and `Sperre` works; with `Lesen` it is `Form`; a second making of the same name is `Besteht`.
    /// - Opening with each kind: `Anhaengen` appends at the end, `Lesen` cannot write, `Sperre` takes `File::lock`.
    /// - A hard link to a file elsewhere (the person replaced the file) is `Fremd`; a junction and a symbolic link at the name
    ///   are `Umgelenkt` (and making over them `Besteht`); a missing file is `Fehlt`; a file with a list set by hand is `Offen`.
    /// - A folder handle of another path is `Umgelenkt`.
    #[test]
    #[allow(clippy::print_stderr, clippy::too_many_lines)]
    fn protokoll_dateien() {
        use std::io::{Read, Write};
        static N: AtomicU32 = AtomicU32::new(0);
        let hoch = erhoeht().expect("token");
        eprintln!("winsys: GEMESSEN erhoeht={hoch}");
        if !hoch {
            eprintln!("winsys: GEMESSEN ohne Erhoehung: kein Protokollordner, Fall nicht gelaufen");
            return;
        }
        let person = eigene_sid().expect("own SID");
        let oben = programmdaten().expect("ProgramData").join(format!(
            "winsys-protokoll-dateien-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        drop(verwaltet_anlegen_mit_leser(&oben, Art::Ordner, &person).expect("parent"));
        let o = oben.join(person.text());
        drop(protokoll_anlegen(&o, &person).expect("log folder"));
        let ordner = protokoll_oeffnen(&o, &person).expect("log folder passes");
        let fremd = tests::ordner();

        // the number of links
        let ziel = fremd.join("ziel.txt");
        std::fs::write(&ziel, b"fremd\n").expect("target");
        let f = File::open(&ziel).expect("open");
        assert_eq!(link_zahl(&f), Ok(1));
        std::fs::hard_link(&ziel, fremd.join("zweiter.txt")).expect("hard link");
        assert_eq!(link_zahl(&f), Ok(2));
        drop(f);

        // making
        let monat = "gateway-2026-12.jsonl";
        assert_eq!(
            protokoll_datei_anlegen(&ordner, &o, "x.jsonl", crate::Zugriff::Lesen).err(),
            Some(Fehler::Form)
        );
        {
            let mut a = protokoll_datei_anlegen(&ordner, &o, monat, crate::Zugriff::Anhaengen)
                .expect("month file");
            a.write_all(b"eins\n").expect("write");
            assert_eq!(link_zahl(&a), Ok(1));
        }
        assert_eq!(
            protokoll_datei_anlegen(&ordner, &o, monat, crate::Zugriff::Anhaengen).err(),
            Some(Fehler::Besteht)
        );
        drop(
            protokoll_datei_anlegen(&ordner, &o, "gateway.anker.jsonl", crate::Zugriff::Sperre)
                .expect("anchor"),
        );

        // opening with each kind
        {
            let mut a =
                protokoll_datei_oeffnen(&o, monat, crate::Zugriff::Anhaengen).expect("append");
            a.write_all(b"zwei\n").expect("append");
        }
        {
            let mut l = protokoll_datei_oeffnen(&o, monat, crate::Zugriff::Lesen).expect("read");
            let mut text = String::new();
            l.read_to_string(&mut text).expect("read");
            assert_eq!(text, "eins\nzwei\n");
            let e = l.write_all(b"drei\n").err().map(|e| e.raw_os_error());
            eprintln!("winsys: GEMESSEN Schreiben ueber Lesen {e:?}");
            assert_eq!(e, Some(Some(5)), "a reading handle cannot write");
        }
        {
            let s = protokoll_datei_oeffnen(&o, "gateway.anker.jsonl", crate::Zugriff::Sperre)
                .expect("lock");
            s.lock().expect("File::lock");
            s.unlock().expect("unlock");
        }
        assert_eq!(
            protokoll_datei_oeffnen(&o, "fehlt.jsonl", crate::Zugriff::Lesen).err(),
            Some(Fehler::Fehlt)
        );

        // a hard link to a file elsewhere in place of the month file. While the handle of the folder is held (it shares only
        // reading), no name can be linked into it (measured in the VM: sharing violation, 32); the case needs the folder free.
        let ersetzt = "gateway-2026-11.jsonl";
        let gehalten = std::fs::hard_link(&ziel, o.join(ersetzt))
            .err()
            .and_then(|e| e.raw_os_error());
        assert_eq!(gehalten, Some(32), "the held folder refuses a hard link");
        drop(ordner);
        std::fs::hard_link(&ziel, o.join(ersetzt)).expect("hard link in the log folder");
        assert_eq!(
            protokoll_datei_oeffnen(&o, ersetzt, crate::Zugriff::Anhaengen).err(),
            Some(Fehler::Fremd)
        );
        std::fs::remove_file(o.join(ersetzt)).expect("remove hard link");
        let ordner = protokoll_oeffnen(&o, &person).expect("log folder passes again");

        // a symbolic link and a junction at the name
        let sl = "symlink.jsonl";
        std::os::windows::fs::symlink_file(&ziel, o.join(sl)).expect("symbolic link");
        assert_eq!(
            protokoll_datei_oeffnen(&o, sl, crate::Zugriff::Anhaengen).err(),
            Some(Fehler::Umgelenkt)
        );
        assert_eq!(
            protokoll_datei_anlegen(&ordner, &o, sl, crate::Zugriff::Anhaengen).err(),
            Some(Fehler::Besteht)
        );
        let j = "junction.jsonl";
        let st = Command::new("cmd.exe")
            .arg("/c")
            .arg("mklink")
            .arg("/J")
            .arg(o.join(j))
            .arg(&fremd)
            .output()
            .expect("mklink");
        assert!(st.status.success(), "{st:?}");
        assert_eq!(
            protokoll_datei_oeffnen(&o, j, crate::Zugriff::Anhaengen).err(),
            Some(Fehler::Umgelenkt)
        );
        assert_eq!(
            protokoll_datei_anlegen(&ordner, &o, j, crate::Zugriff::Anhaengen).err(),
            Some(Fehler::Besteht)
        );
        assert!(ziel.exists(), "nothing behind a link was touched");

        // a plain folder at the name is no file of the chain
        let unterordner = "ordner.jsonl";
        std::fs::create_dir(o.join(unterordner)).expect("folder at the name");
        assert_eq!(
            protokoll_datei_oeffnen(&o, unterordner, crate::Zugriff::Anhaengen).err(),
            Some(Fehler::Art)
        );
        assert_eq!(
            protokoll_datei_anlegen(&ordner, &o, unterordner, crate::Zugriff::Anhaengen).err(),
            Some(Fehler::Besteht)
        );
        std::fs::remove_dir(o.join(unterordner)).expect("remove the folder");

        // a list set by hand: protected, the same entries without INHERITED_ACE
        let hand = "hand.jsonl";
        {
            let d = protokoll_datei_anlegen(&ordner, &o, hand, crate::Zugriff::Anhaengen)
                .expect("file");
            drop(d);
            let st = Command::new("icacls.exe")
                .arg(o.join(hand))
                .arg("/inheritance:d")
                .output()
                .expect("icacls");
            assert!(st.status.success(), "{st:?}");
        }
        assert_eq!(
            protokoll_datei_oeffnen(&o, hand, crate::Zugriff::Lesen).err(),
            Some(Fehler::Offen)
        );

        // a folder handle of another path
        let fremd_griff = OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES | READ_CONTROL)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(&fremd)
            .expect("other folder");
        assert_eq!(
            protokoll_datei_anlegen(&fremd_griff, &o, "neu.jsonl", crate::Zugriff::Anhaengen).err(),
            Some(Fehler::Umgelenkt)
        );
        assert!(!o.join("neu.jsonl").exists());
        drop(fremd_griff);

        drop(ordner);
        let _ = std::fs::remove_dir(o.join(j));
        let _ = std::fs::remove_file(o.join(sl));
        let _ = std::fs::remove_dir_all(&o);
        let _ = std::fs::remove_dir_all(&oben);
        let _ = std::fs::remove_dir_all(&fremd);
    }

    /// The computed SID of `NT SERVICE\wb-modellweg` is the one the system names: `sc.exe showsid wb-modellweg` prints
    /// `SERVICE SID: <sid>` (also for a service that is not installed); the line is compared word for word.
    #[test]
    #[allow(clippy::print_stderr)]
    fn dienst_sid_wie_sc_showsid() {
        let aus = Command::new("sc.exe")
            .args(["showsid", crate::MODELLWEG_DIENST])
            .output()
            .expect("sc.exe");
        let text = String::from_utf8_lossy(&aus.stdout);
        eprintln!("winsys: GEMESSEN sc showsid {text:?}");
        let soll = verwaltet::protokoll::dienst().text();
        assert!(
            text.lines()
                .filter_map(|z| z.split_once(':'))
                .any(|(_, wert)| wert.trim() == soll),
            "{text}"
        );
    }
}

#[cfg(test)]
mod tests_umbenennen {
    use std::process::Command;

    use super::tests::ordner;
    use super::*;

    /// `FILE_RENAME_REPLACE_IF_EXISTS`, only for the counter probe.
    const ERSETZEN: u32 = windows_sys::Wdk::Storage::FileSystem::FILE_RENAME_REPLACE_IF_EXISTS;

    /// The rename is relative to the held folder: a junction put in place of a folder above it does not redirect it. Measured for
    /// the record (no criterion): whether a folder above the held one can be renamed or deleted while it is held. When the folder
    /// above can be renamed, a junction takes its place and points to a copy of the tree elsewhere; the old folder named through
    /// the junction is refused (`Umgelenkt`, it no longer lies in the held folder), the old folder named by its real path moves
    /// inside the held folder, and nothing appears in the copy. When it cannot be renamed, no junction can take its place, and the
    /// case says so.
    #[test]
    #[allow(clippy::print_stderr)]
    fn verweis_anstelle_eines_vorfahren_lenkt_nicht_um() {
        let wurzel = ordner();
        let a = wurzel.join("a");
        drop(eigen_anlegen(&a, Art::Ordner).expect("folder above"));
        let basis = a.join("basis");
        drop(eigen_anlegen(&basis, Art::Ordner).expect("held folder"));
        let griff = eigen_oeffnen(&basis, Art::Ordner, true).expect("held");
        drop(eigen_anlegen(&basis.join("s-1"), Art::Ordner).expect("old folder"));
        // for the record: a folder above the held one, renamed and deleted while it is held
        let weg = wurzel.join("a-weg");
        let umbenannt = std::fs::rename(&a, &weg);
        eprintln!("winsys: GEMESSEN vorfahr_umbenennen {umbenannt:?}");
        let geloescht = std::fs::remove_dir(&wurzel);
        eprintln!("winsys: GEMESSEN vorfahr_loeschen (nicht leer) {geloescht:?}");
        assert!(geloescht.is_err());
        if umbenannt.is_ok() {
            let woanders = ordner();
            drop(
                eigen_anlegen(&woanders.join("basis"), Art::Ordner)
                    .expect("copy of the held folder"),
            );
            drop(
                eigen_anlegen(&woanders.join(r"basis\s-1"), Art::Ordner)
                    .expect("copy of the old folder"),
            );
            junction(&a, &woanders);
            // through the junction: another folder, refused, nothing moves there
            let r = eigen_umbenennen(&griff, &a.join(r"basis\s-1"), "s-2");
            eprintln!("winsys: GEMESSEN durch_verweis {r:?}");
            assert_eq!(r, Err(Fehler::Umgelenkt));
            // by its real path: moves inside the held folder, not into the copy
            assert_eq!(
                eigen_umbenennen(&griff, &weg.join(r"basis\s-1"), "s-2"),
                Ok(())
            );
            assert!(weg.join(r"basis\s-2").is_dir() && !weg.join(r"basis\s-1").exists());
            assert!(woanders.join(r"basis\s-1").is_dir() && !woanders.join(r"basis\s-2").exists());
            let _ = std::fs::remove_dir(&a);
            let _ = std::fs::remove_dir_all(&woanders);
        } else {
            eprintln!(
                "winsys: GEMESSEN kein Verweis moeglich: der Vorfahr laesst sich nicht umbenennen, solange gehalten wird"
            );
            assert_eq!(eigen_umbenennen(&griff, &basis.join("s-1"), "s-2"), Ok(()));
            assert!(basis.join("s-2").is_dir() && !basis.join("s-1").exists());
        }
        drop(griff);
        let _ = std::fs::remove_dir_all(&wurzel);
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

    /// A held conversation folder `basis` with the own folder `alt` inside, holding the file `gespraech.json`.
    fn aufbau() -> (PathBuf, File, PathBuf) {
        let basis = ordner();
        let griff = eigen_oeffnen(&basis, Art::Ordner, true).expect("held folder");
        let alt = basis.join("s-1");
        drop(eigen_anlegen(&alt, Art::Ordner).expect("old folder"));
        drop(eigen_anlegen(&alt.join("gespraech.json"), Art::Datei).expect("file"));
        (basis, griff, alt)
    }

    /// Without a target the folder moves with its content; with a target of any kind (file, folder with content, empty folder,
    /// junction) the call fails with `Besteht`, the old folder stays and the target is unchanged.
    #[test]
    #[allow(clippy::print_stderr)]
    fn umbenennen_ohne_ziel_gelingt_jedes_ziel_scheitert() {
        let (basis, griff, alt) = aufbau();
        assert_eq!(eigen_umbenennen(&griff, &alt, "s-2"), Ok(()));
        assert!(!alt.exists());
        assert!(basis.join(r"s-2\gespraech.json").is_file());
        assert_eq!(eigen_umbenennen(&griff, &alt, "s-3"), Err(Fehler::Fehlt));
        let alt = basis.join("s-2");
        let leer = basis.join("leer");
        std::fs::create_dir(&leer).expect("empty folder");
        let voll = basis.join("voll");
        std::fs::create_dir(&voll).expect("folder");
        std::fs::write(voll.join("x"), b"x").expect("file in folder");
        std::fs::write(basis.join("datei"), b"datei").expect("file");
        junction(&basis.join("j"), &voll);
        for ziel in ["datei", "voll", "leer", "j"] {
            let r = eigen_umbenennen(&griff, &alt, ziel);
            eprintln!("winsys: GEMESSEN ziel={ziel} {r:?}");
            assert_eq!(r, Err(Fehler::Besteht), "{ziel}");
            assert!(alt.join("gespraech.json").is_file(), "{ziel}");
        }
        assert_eq!(std::fs::read(basis.join("datei")).expect("file"), b"datei");
        assert!(voll.join("x").is_file());
        // the counter probe on the same call with a valid source: a file replaces the file at the target with
        // REPLACE_IF_EXISTS and only with it, so the flags decide. A folder never replaces a file (the folder `s-2` onto `datei`
        // gave 0xC0000003 in the VM on 13.12.2026), so the source is a file of the held folder.
        let quelle_pfad = basis.join("quelle");
        std::fs::write(&quelle_pfad, b"quelle").expect("source file");
        let quelle = OpenOptions::new()
            .access_mode(READ_CONTROL | FILE_READ_ATTRIBUTES | SYNCHRONIZE | DELETE)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(&quelle_pfad)
            .expect("source handle");
        let ohne = umbenennen_griff(&griff, &quelle, "datei", RENAME_POSIX);
        eprintln!("winsys: GEMESSEN gegenprobe ohne ersetzen {ohne:?}");
        assert_eq!(ohne, Err(Fehler::Besteht));
        assert_eq!(std::fs::read(basis.join("datei")).expect("file"), b"datei");
        let r = umbenennen_griff(&griff, &quelle, "datei", RENAME_POSIX | ERSETZEN);
        eprintln!("winsys: GEMESSEN gegenprobe ersetzen {r:?}");
        assert_eq!(r, Ok(()));
        drop(quelle);
        assert_eq!(std::fs::read(basis.join("datei")).expect("file"), b"quelle");
        assert!(!quelle_pfad.exists());
        assert!(alt.join("gespraech.json").is_file());
        let _ = std::fs::remove_dir(basis.join("j"));
        drop(griff);
        let _ = std::fs::remove_dir_all(&basis);
    }

    /// The renamed folder is the checked one: a junction, a folder of another list, a name with two segments and a folder outside
    /// the held one are refused, and nothing moves.
    #[test]
    fn nur_ein_eigener_ordner_direkt_im_gehaltenen() {
        let (basis, griff, alt) = aufbau();
        let woanders = ordner();
        junction(&basis.join("j"), &woanders);
        assert_eq!(
            eigen_umbenennen(&griff, &basis.join("j"), "s-9"),
            Err(Fehler::Umgelenkt)
        );
        // a folder of `create_dir`: as a standard account it has the own owner and an inherited list (`Offen`); as an elevated
        // administrator its owner is `BUILTIN\Administrators` (`Fremd`, measured in the VM); refused either way
        let offen = basis.join("offen");
        std::fs::create_dir(&offen).expect("folder with inherited list");
        let r = eigen_umbenennen(&griff, &offen, "s-9");
        assert!(matches!(r, Err(Fehler::Offen | Fehler::Fremd)), "{r:?}");
        // a name with two segments: the check of one segment is in the public `crate::eigen_umbenennen` (`pfad::glied_gut`),
        // before this layer; called here without it the system answered with 0xC000003A (in the VM on 13.12.2026)
        assert_eq!(
            crate::eigen_umbenennen(&griff, &alt, r"x\s-9"),
            Err(Fehler::Form)
        );
        let fremd = woanders.join("s-5");
        drop(eigen_anlegen(&fremd, Art::Ordner).expect("own folder elsewhere"));
        assert_eq!(
            eigen_umbenennen(&griff, &fremd, "s-9"),
            Err(Fehler::Umgelenkt)
        );
        assert!(fremd.is_dir() && alt.is_dir() && !basis.join("s-9").exists());
        let _ = std::fs::remove_dir(basis.join("j"));
        drop(griff);
        let _ = std::fs::remove_dir_all(&basis);
        let _ = std::fs::remove_dir_all(&woanders);
    }

    /// The form the service relies on when it deletes a conversation: a folder and a file of `eigen_anlegen` have the own user as
    /// their owner and exactly one allowing entry of the own user with `FILE_ALL_ACCESS` (0x1F01FF), on the folder handed down
    /// `(OI)(CI)`, not an unmapped `GENERIC_ALL`.
    #[test]
    fn eigen_angelegt_traegt_besitzer_und_volle_maske() {
        let basis = ordner();
        let eigen = eigene_sid().expect("own SID");
        let datei = basis.join("gespraech.json");
        drop(eigen_anlegen(&datei, Art::Datei).expect("file"));
        for (pfad, art, flags) in [(&basis, Art::Ordner, 0x03), (&datei, Art::Datei, 0)] {
            let g = eigen_oeffnen(pfad, art, false).expect("open");
            let s = sicherheit(roh(&g), SE_FILE_OBJECT).expect("descriptor");
            assert_eq!(s.besitzer.as_ref(), Some(&eigen));
            let l = s.liste.expect("list");
            assert_eq!(l.eintraege.len(), 1);
            assert_eq!(l.eintraege[0].sid.as_ref(), Some(&eigen));
            assert_eq!(l.eintraege[0].maske, 0x001F_01FF);
            assert_eq!(l.eintraege[0].flags, flags);
        }
        let _ = std::fs::remove_dir_all(&basis);
    }

    /// The key `SOFTWARE\Microsoft` below `HKEY_LOCAL_MACHINE` has an owner and a list that [`registry_deskriptor`] reads for a
    /// person who is no administrator; a key that does not exist is [`Fehler::Fehlt`], and a value of it is `Ok(None)`, never a
    /// descriptor of something else.
    #[test]
    fn registry_deskriptor_mit_gegenprobe() {
        let d = registry_deskriptor(r"SOFTWARE\Microsoft").expect("descriptor");
        assert!(!d.eintraege.is_empty(), "{d:?}");
        assert_eq!(
            registry_deskriptor(r"SOFTWARE\wb-test-gibt-es-nicht"),
            Err(Fehler::Fehlt)
        );
        assert_eq!(
            registry_roh(r"SOFTWARE\wb-test-gibt-es-nicht", "Version"),
            Ok(None)
        );
    }
}

// ---- The account of the token of this process (contract export-tor, 13.3) -------------------------------------------------

mod token {
    //! The account of the token of this process and the rights of an entry for it (contract export-tor, 13.3 „Welches git der
    //! Hook ruft“). A submodule of `sys::windows`: it takes the token, the access check of step 6d ([`super::Pruefer`]) and the
    //! rights check of the hook ([`super::schreibbar`]) from there, and adds the one reading of `TokenAppContainerSid`. The rules
    //! stand in `crate::token`.

    use std::os::windows::io::AsRawHandle;
    use std::path::Path;

    use windows_sys::Win32::Security::{GetTokenInformation, TokenAppContainerSid};

    use super::{
        Pruefer, READ_CONTROL, beschreibung_ganz, eigene_sid, eigenes_token, folgend_oeffnen,
        im_container, io, letzter, os,
    };
    use crate::liste::{self, Art};
    use crate::token as regel;
    use crate::{Fehler, Sid, schreibrecht};

    /// The person (`TokenUser`) of the token of this process and, when the token is the token of an app container
    /// (`TokenIsAppContainer`), its SID (`TokenAppContainerSid`). Any error of the token is an error.
    pub(crate) fn prozess_konto() -> Result<(Sid, Option<Sid>), Fehler> {
        let person = eigene_sid()?;
        let container = regel::container_waehlen(im_container()?, container_lesen)?;
        Ok((person, container))
    }

    /// The app container SID of the token of this process (`TokenAppContainerSid`).
    fn container_lesen() -> Result<Sid, Fehler> {
        let token = eigenes_token()?;
        // 1024 bytes, aligned to 8: room for TOKEN_APPCONTAINER_INFORMATION (a pointer) and the largest SID (68 bytes).
        let mut puffer = vec![0_u64; 128];
        let groesse = u32::try_from(puffer.len() * 8).unwrap_or(0);
        let mut laenge = 0_u32;
        // SAFETY: valid token with TOKEN_QUERY; `puffer` is as long as `groesse` says and lives for the call, as does `laenge`.
        // `TokenAppContainerSid` writes a TOKEN_APPCONTAINER_INFORMATION, whose pointer names the SID in the same buffer ("The
        // buffer receives a TOKEN_APPCONTAINER_INFORMATION structure", GetTokenInformation, learn.microsoft.com). The result is
        // checked before the buffer is read, and only a copy of its bytes is read.
        let ok = unsafe {
            GetTokenInformation(
                token.as_raw_handle().cast(),
                TokenAppContainerSid,
                puffer.as_mut_ptr().cast(),
                groesse,
                &raw mut laenge,
            )
        } != 0;
        if !ok {
            return Err(letzter());
        }
        let anfang = puffer.as_ptr() as usize;
        let bytes: Vec<u8> = puffer.iter().flat_map(|w| w.to_ne_bytes()).collect();
        let bytes = bytes
            .get(..usize::try_from(laenge).unwrap_or(0))
            .ok_or(Fehler::Form)?;
        regel::sid_hinter_zeiger(bytes, anfang).ok_or(Fehler::Form)
    }

    /// [`crate::schreibbar_fuer_prozess`]: whether the entry `pfad` is writable for the token of this process, the person `person`
    /// and, in an app container, its SID `container`. Writable: the owner is one of them ([`regel::eigener_besitz`]), the list is a
    /// null list, or the access check grants a right of [`schreibrecht::maske`]. Outside an app container the access check of step
    /// 6d for the token itself answers ([`urteil_ohne_container`]); in an app container [`super::schreibbar`] for the person and
    /// the container, the rule of the hook folder. In an app container a folder whose list the token may not read has no owner to
    /// read: there the probes of [`super::schreibbar`] judge, and an owner holds `WRITE_DAC` among them.
    pub(crate) fn schreibbar_fuer_prozess(
        pfad: &Path,
        person: &Sid,
        container: Option<&Sid>,
        oben: bool,
    ) -> Result<bool, Fehler> {
        let art = if std::fs::metadata(pfad).map_err(|e| io(&e))?.is_dir() {
            Art::Ordner
        } else {
            Art::Datei
        };
        let sd = match folgend_oeffnen(pfad, art, READ_CONTROL) {
            Ok(g) => Some(beschreibung_ganz(&g)?),
            Err(Fehler::Os(5)) if art == Art::Ordner && container.is_some() => None,
            Err(e) => return Err(e),
        };
        match (container, sd) {
            (None, Some(sd)) => urteil_ohne_container(&sd, person, oben),
            (Some(c), sd) => {
                if let Some(sd) = sd
                    && besitz_oder_null(&sd, person, Some(c))?
                {
                    return Ok(true);
                }
                super::schreibbar(pfad, person, Some(c), oben)
            }
            // not reached: without a container a refused open returned above
            (None, None) => Ok(true),
        }
    }

    /// Whether the descriptor `sd` (self-relative, aligned) names the person or the container as its owner, or holds a null list
    /// (which grants everyone everything).
    fn besitz_oder_null(sd: &[u32], person: &Sid, container: Option<&Sid>) -> Result<bool, Fehler> {
        let bytes: Vec<u8> = sd.iter().flat_map(|w| w.to_ne_bytes()).collect();
        let sicherheit = liste::beschreibung_lesen(&bytes)?;
        Ok(sicherheit.liste.is_none()
            || regel::eigener_besitz(sicherheit.besitzer.as_ref(), person, container))
    }

    /// The verdict on the descriptor `sd` (self-relative, aligned) for the token of this process outside an app container: the
    /// owner and the null list of [`besitz_oder_null`], then the access check of step 6d for the token itself
    /// ([`Pruefer::ohne_container`]: its groups, such as `Everyone` and `Users`, and every denial as the system orders them).
    fn urteil_ohne_container(sd: &[u32], person: &Sid, oben: bool) -> Result<bool, Fehler> {
        if besitz_oder_null(sd, person, None)? {
            return Ok(true);
        }
        let (recht, fehler) = Pruefer::ohne_container()?.antwort(sd, schreibrecht::HOECHSTES)?;
        // every code of the reply but 0 and ERROR_ACCESS_DENIED is an error: writable for the caller (fail closed)
        schreibrecht::urteil(recht, fehler, oben).map_err(os)
    }

    /// The rule for the token of this process on descriptors as SDDL, judged by the system: the lists of a git of the system, of
    /// the users, of a denial and of an owner. They need the real token and run only under Windows (in the Windows VM); this
    /// whole file is built only there.
    #[cfg(test)]
    mod tests {
        use std::ptr;

        use windows_sys::Win32::Foundation::LocalFree;
        use windows_sys::Win32::Security::Authorization::{
            ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
        };
        use windows_sys::Win32::Security::PSECURITY_DESCRIPTOR;

        use super::*;

        /// `TrustedInstaller`, the owner of `C:\Program Files` and of the files of Windows.
        const TI: &str = "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464";

        /// A descriptor from its SDDL text, as the system reads it, aligned.
        fn sddl(text: &str) -> Vec<u32> {
            let mut w: Vec<u16> = text.encode_utf16().collect();
            w.push(0);
            let mut sd: PSECURITY_DESCRIPTOR = ptr::null_mut();
            let mut n = 0_u32;
            // SAFETY: `w` ends with NUL and lives for the call; `sd` and `n` live for it. The result is checked before `sd` is read;
            // the system wrote a self-relative descriptor of `n` bytes, which is copied and then freed once with LocalFree, as the
            // documentation asks.
            let kopie = unsafe {
                let ok = ConvertStringSecurityDescriptorToSecurityDescriptorW(
                    w.as_ptr(),
                    SDDL_REVISION_1,
                    &raw mut sd,
                    &raw mut n,
                ) != 0;
                assert!(ok && !sd.is_null(), "SDDL {text}");
                let kopie = std::slice::from_raw_parts(sd.cast::<u8>(), n as usize).to_vec();
                LocalFree(sd);
                kopie
            };
            super::super::ausgerichtet(&kopie)
        }

        fn person() -> Sid {
            eigene_sid().expect("own SID")
        }

        /// An elevated token holds the administrators, who write the folders of the system: there the git of the system is
        /// writable for the person, as it should be.
        fn erhoeht() -> bool {
            super::super::erhoeht().expect("elevation")
        }

        fn urteil(text: &str, oben: bool) -> bool {
            urteil_ohne_container(&sddl(text), &person(), oben).expect("verdict")
        }

        /// The list of a git of the system (as `C:\Program Files\Git`: `TrustedInstaller`, `SYSTEM` and the administrators
        /// write, the users read): not writable, also as a folder above; writable only for an elevated token.
        #[test]
        fn git_des_systems() {
            let liste = format!(
                "O:{TI}G:{TI}D:PAI(A;;0x1301bf;;;SY)(A;;0x1301bf;;;BA)(A;;0x1200a9;;;BU)(A;;FA;;;{TI})"
            );
            for oben in [false, true] {
                assert_eq!(urteil(&liste, oben), erhoeht(), "{oben}");
            }
            let verwaltung =
                "O:BAG:SYD:PAI(A;;FA;;;SY)(A;;FA;;;BA)(A;;0x1200a9;;;BU)(A;;0x1200a9;;;WD)";
            assert_eq!(urteil(verwaltung, false), erhoeht());
        }

        /// A right to write for the users, for everyone, for the authenticated users or for the person itself: writable.
        #[test]
        fn gruppen_und_person_schreiben() {
            let p = person().text();
            for wer in ["BU", "WD", "AU", p.as_str()] {
                let liste =
                    format!("O:{TI}G:{TI}D:PAI(A;;FA;;;SY)(A;;0x1200a9;;;BU)(A;;0x1301bf;;;{wer})");
                assert!(urteil(&liste, false), "{wer}");
                assert!(urteil(&liste, true), "{wer}");
            }
        }

        /// The owner is the person: writable, also where the list gives the owner only reading (`OWNER RIGHTS`).
        #[test]
        fn besitz_der_person() {
            let p = person().text();
            let liste = format!("O:{p}G:{p}D:PAI(A;;FA;;;SY)(A;;0x1200a9;;;OW)(A;;0x1200a9;;;BU)");
            assert!(urteil(&liste, false));
            assert!(urteil(&liste, true));
        }

        /// A denial in front of an allowing entry counts as the system orders it: a denial for the person or for the users in
        /// front of a right to write takes it away.
        #[test]
        fn verbote() {
            let p = person().text();
            let person_verboten = format!("O:{TI}G:{TI}D:PAI(D;;0x1301bf;;;{p})(A;;0x1301bf;;;BU)");
            assert!(!urteil(&person_verboten, false));
            let gruppe_verboten = format!("O:{TI}G:{TI}D:PAI(D;;0x000d0156;;;BU)(A;;FA;;;{p})");
            assert!(!urteil(&gruppe_verboten, false));
        }

        /// Only adding to a folder above (the counterpart of the sticky bit): not writable as a folder above, writable as the
        /// folder of the file.
        #[test]
        fn oben_nur_anlegen() {
            let liste = format!("O:{TI}G:{TI}D:PAI(A;;FA;;;SY)(A;;0x1200af;;;BU)");
            assert!(!urteil(&liste, true));
            assert!(urteil(&liste, false));
        }

        /// A right to write only for app containers counts not for a token outside one; a null list counts as writable.
        #[test]
        fn container_und_nullliste() {
            let liste =
                format!("O:{TI}G:{TI}D:PAI(A;;FA;;;SY)(A;;0x1200a9;;;BU)(A;;0x1301bf;;;AC)");
            assert!(!urteil(&liste, false));
            assert!(urteil(&format!("O:{TI}G:{TI}D:NO_ACCESS_CONTROL"), false));
        }

        /// The token of this test process: the person of `TokenUser`, outside an app container no container.
        #[test]
        fn konto_des_prozesses() {
            let (p, c) = prozess_konto().expect("token");
            assert_eq!(p, person());
            assert_eq!(c, None);
        }
    }
}

pub(crate) use token::{prozess_konto, schreibbar_fuer_prozess};
