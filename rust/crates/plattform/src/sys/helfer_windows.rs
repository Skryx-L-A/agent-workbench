//! Windows: the measurement of the server of the helper pipe (contract `windows-einschluss`, addendum "Netzgrenze je
//! AppContainer-SID (Schritt N1)", point 19 with its addendum of 10.12.2026). The decision over the measured SID stands in
//! [`crate::helfer_pruefen`]; this module only measures. The values of the declarations below are the values of the Windows
//! SDK (`winbase.h`, `winnt.h`, `accctrl.h`).
//!
//! The way to the helper calls [`server_pruefen`] after `CreateFileW` on `\\.\pipe\wb-helfer` and before it writes a line.
//! The measurement is the owner of the pipe, read with `GetSecurityInfo` on exactly the client handle that the way then uses,
//! never over the name. The helper creates its pipe with the owner `SY` (`plattform-helfer`, `dienst::sddl`); only a process
//! under `SYSTEM` or with the privilege to restore can set that owner. The way over the server process
//! (`GetNamedPipeServerProcessId`, `OpenProcess`, `OpenProcessToken`) failed under the service account: `OpenProcess` with
//! `PROCESS_QUERY_LIMITED_INFORMATION` on the helper under `LocalSystem` answered error 5 (measured 10.12.2026).

use std::ffi::c_void;
use std::os::windows::io::{AsRawHandle, OwnedHandle};

use dienstrahmen::sys::sid_text;

use crate::antwort::Code;
use crate::helfer_pruefen;

type Handle = *mut c_void;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetFileType(datei: Handle) -> u32;
    fn LocalFree(speicher: *mut c_void) -> *mut c_void;
}

#[link(name = "advapi32")]
unsafe extern "system" {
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
}

/// `FILE_TYPE_PIPE`.
const DATEITYP_PIPE: u32 = 3;
/// `SE_KERNEL_OBJECT`.
const SE_KERNEL_OBJECT: i32 = 6;
/// `OWNER_SECURITY_INFORMATION`.
const OWNER_SECURITY_INFORMATION: u32 = 0x0000_0001;

/// The owner SID of the pipe behind the client handle `pipe`, as text; `None` when the handle is no pipe or a step fails.
fn pipe_owner_sid(pipe: &OwnedHandle) -> Option<String> {
    // SAFETY: `pipe` is a valid handle, held by the caller for the call.
    if unsafe { GetFileType(pipe.as_raw_handle()) } != DATEITYP_PIPE {
        return None;
    }
    let mut besitzer: *mut c_void = std::ptr::null_mut();
    let mut beschreibung: *mut c_void = std::ptr::null_mut();
    // SAFETY: a valid pipe handle (opened with read access, which carries `READ_CONTROL`), held for the call; the out pointers
    // live on the stack for the call; `beschreibung` is freed below with `LocalFree`, and `besitzer` points into it.
    let rc = unsafe {
        GetSecurityInfo(
            pipe.as_raw_handle(),
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &raw mut besitzer,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &raw mut beschreibung,
        )
    };
    let text = if rc == 0 && !besitzer.is_null() {
        // SAFETY: `besitzer` points to the owner SID inside `beschreibung`, which stays valid until the `LocalFree` below.
        unsafe { sid_text(besitzer) }.ok()
    } else {
        None
    };
    if !beschreibung.is_null() {
        // SAFETY: `beschreibung` was allocated by `GetSecurityInfo` and is freed once; nothing points into it after this.
        unsafe { LocalFree(beschreibung) };
    }
    text
}

/// Whether the server of the client end `pipe` is the helper: the owner of the pipe is exactly `S-1-5-18`.
///
/// # Errors
///
/// [`Code::HelferFehlt`] for any other owner, the administrators too, and for a failed measurement
/// ([`helfer_pruefen::server_pruefen`]).
pub(crate) fn server_pruefen(pipe: &OwnedHandle) -> Result<(), Code> {
    helfer_pruefen::server_pruefen(pipe_owner_sid(pipe).as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::fs::OpenOptionsExt as _;
    use std::os::windows::io::FromRawHandle as _;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateNamedPipeW(
            name: *const u16,
            offen: u32,
            art: u32,
            instanzen: u32,
            ausgang: u32,
            eingang: u32,
            frist: u32,
            sicherheit: *const c_void,
        ) -> Handle;
        fn PeekNamedPipe(
            pipe: Handle,
            puffer: *mut c_void,
            laenge: u32,
            gelesen: *mut u32,
            verfuegbar: *mut u32,
            rest: *mut u32,
        ) -> i32;
    }

    /// `PIPE_ACCESS_DUPLEX`.
    const PIPE_ACCESS_DUPLEX: u32 = 0x0000_0003;
    /// `FILE_FLAG_FIRST_PIPE_INSTANCE`.
    const FILE_FLAG_FIRST_PIPE_INSTANCE: u32 = 0x0008_0000;
    /// `SecurityIdentification << 16`, the flags of the way to the helper (`std` adds `SECURITY_SQOS_PRESENT`).
    const SECURITY_IDENTIFICATION: u32 = 0x0001_0000;

    /// A pipe server of the test's own account under a name of its own, so that no running helper is touched.
    fn eigene_pipe(name: &str) -> OwnedHandle {
        let breit: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: `breit` ends with NUL and lives for the call; no security descriptor (the default one of the test's account).
        let h = unsafe {
            CreateNamedPipeW(
                breit.as_ptr(),
                PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
                0,
                1,
                512,
                512,
                0,
                std::ptr::null(),
            )
        };
        assert!(
            !h.is_null() && h as isize != -1,
            "CreateNamedPipeW: {}",
            std::io::Error::last_os_error()
        );
        // SAFETY: `h` is a valid handle that this test just got and owns alone.
        unsafe { OwnedHandle::from_raw_handle(h) }
    }

    /// A handle that is no pipe gives no owner, and so no helper (fail closed).
    #[test]
    fn kein_pipe_griff_ist_kein_helfer() {
        let datei = std::fs::File::open(std::env::current_exe().expect("exe")).expect("Datei");
        let griff = OwnedHandle::from(datei);
        assert_eq!(pipe_owner_sid(&griff), None);
        assert_eq!(server_pruefen(&griff), Err(Code::HelferFehlt));
    }

    /// A pipe of another owner, opened as the way to the helper opens it, is no helper, and no byte reaches its server.
    #[test]
    fn eine_fremde_pipe_ist_kein_helfer() {
        let name = format!(r"\\.\pipe\wb-helfer-test-{}", std::process::id());
        let server = eigene_pipe(&name);
        let datei = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .security_qos_flags(SECURITY_IDENTIFICATION)
            .open(&name)
            .expect("Client");
        let griff = OwnedHandle::from(datei);
        let besitzer = pipe_owner_sid(&griff);
        assert!(
            besitzer.as_deref().is_some_and(|s| s.starts_with("S-1-")),
            "{besitzer:?}"
        );
        assert_ne!(besitzer.as_deref(), Some(helfer_pruefen::SYSTEM));
        assert_eq!(server_pruefen(&griff), Err(Code::HelferFehlt));
        let mut verfuegbar = 0_u32;
        // SAFETY: a valid pipe handle of this test; no buffer, only the count of waiting bytes goes to the stack.
        let ok = unsafe {
            PeekNamedPipe(
                server.as_raw_handle(),
                std::ptr::null_mut(),
                0,
                std::ptr::null_mut(),
                &raw mut verfuegbar,
                std::ptr::null_mut(),
            )
        };
        assert_ne!(ok, 0, "PeekNamedPipe: {}", std::io::Error::last_os_error());
        assert_eq!(verfuegbar, 0);
    }
}
