//! Windows: the measurement of the server of the helper pipe (contract `windows-einschluss`, addendum "Netzgrenze je
//! AppContainer-SID (Schritt N1)", point 19). The decision over the measured SID stands in [`crate::helfer_pruefen`]; this
//! module only measures. The values of the declarations below are the values of the Windows SDK (`winbase.h`, `winnt.h`).
//!
//! The way to the helper calls [`server_pruefen`] after `CreateFileW` on `\\.\pipe\wb-helfer` and before it writes a line.
//! If the server ends after the measurement and its number goes to another process, the handle still points to the closed
//! instance; a write or read on it fails, and the answer is again stage 16 or 17.

use std::ffi::c_void;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use dienstrahmen::sys::token_nutzer;

use crate::antwort::Code;
use crate::helfer_pruefen;

type Handle = *mut c_void;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetNamedPipeServerProcessId(pipe: Handle, pid: *mut u32) -> i32;
    fn OpenProcess(zugriff: u32, erben: i32, pid: u32) -> Handle;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn OpenProcessToken(prozess: Handle, zugriff: u32, token: *mut Handle) -> i32;
}

/// `PROCESS_QUERY_LIMITED_INFORMATION`.
const PROZESS_ABFRAGE: u32 = 0x1000;
/// `TOKEN_QUERY`.
const TOKEN_QUERY: u32 = 0x0008;

/// Takes a handle into an [`OwnedHandle`]; `None` for the null handle and `INVALID_HANDLE_VALUE`.
fn besitzen(h: Handle) -> Option<OwnedHandle> {
    // INVALID_HANDLE_VALUE is -1
    if h.is_null() || h as isize == -1 {
        return None;
    }
    // SAFETY: `h` is a valid handle that the caller just got from the system and owns alone; nothing else closes it.
    Some(unsafe { OwnedHandle::from_raw_handle(h) })
}

/// The user SID of the process that serves the client end `pipe`; `None` when a step fails.
fn server_sid(pipe: &OwnedHandle) -> Option<String> {
    let mut pid = 0_u32;
    // SAFETY: `pipe` is a valid client handle of a named pipe, held by the caller for the call; `pid` is a field of the stack.
    if unsafe { GetNamedPipeServerProcessId(pipe.as_raw_handle(), &raw mut pid) } == 0 || pid == 0 {
        return None;
    }
    // SAFETY: no handle is passed in; the result goes into an `OwnedHandle` at once (null on failure).
    let prozess = besitzen(unsafe { OpenProcess(PROZESS_ABFRAGE, 0, pid) })?;
    let mut t: Handle = std::ptr::null_mut();
    // SAFETY: a process handle with `PROCESS_QUERY_LIMITED_INFORMATION`, held for the call; `t` receives a new handle, which
    // goes into an `OwnedHandle` at once.
    if unsafe { OpenProcessToken(prozess.as_raw_handle(), TOKEN_QUERY, &raw mut t) } == 0 {
        return None;
    }
    let t = besitzen(t)?;
    token_nutzer(&t).ok()
}

/// Whether the server of the client end `pipe` is the helper (`S-1-5-18`).
///
/// # Errors
///
/// [`Code::HelferFehlt`] for any other server and for a failed measurement ([`helfer_pruefen::server_pruefen`]).
pub(crate) fn server_pruefen(pipe: &OwnedHandle) -> Result<(), Code> {
    helfer_pruefen::server_pruefen(server_sid(pipe).as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A handle that is no pipe gives no server, and so no helper (fail closed).
    #[test]
    fn kein_pipe_griff_ist_kein_helfer() {
        let datei = std::fs::File::open(std::env::current_exe().expect("exe")).expect("Datei");
        let griff = OwnedHandle::from(datei);
        assert_eq!(server_sid(&griff), None);
        assert_eq!(server_pruefen(&griff), Err(Code::HelferFehlt));
    }
}
