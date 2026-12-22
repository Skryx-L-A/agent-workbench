//! macOS: whether a process runs under the sandbox (Seatbelt), for the hook of the local way (contract `dienst`, DI-L11 point 5,
//! `aufrufer:sandbox`). `peerkanal` leaves `sandbox` of the peer `null` under macOS in its first Unix stage, so the service asks the
//! system itself; the hook itself stands here too, since only macOS compiles it. This file holds the only `unsafe` of the crate under Unix: the calls of `sandbox_check`, `proc_listpids` and `proc_pidinfo` of `libSystem`, which every
//! program under macOS links already (no new package). The last two and the second form of `sandbox_check` serve the watch of the
//! runs (`waechter.rs`, contract `macos-einschluss`, "Prozessende" and the Nachtrag "Bau des Wächters").
#![warn(clippy::undocumented_unsafe_blocks)]

use std::ffi::{CStr, c_char, c_int, c_void};

unsafe extern "C" {
    /// `libsystem_sandbox` (part of `libSystem`): with no operation and the filter type 0 (`SANDBOX_FILTER_NONE`) it answers whether
    /// the process `pid` runs under a sandbox: 1 yes, 0 no, another value an error. For a pid without a process it answers 1
    /// (measured on 27.11.2026 under macOS 26.5.1), which the hook refuses like a sandbox. With an operation and the filter type 1
    /// (`SANDBOX_FILTER_PATH`) it reads one more argument, a path, and answers whether the profile of `pid` allows the operation on it:
    /// 0 allowed, 1 denied (also for a process without a profile: 0; for a pid without a process: 1; measured on 21.12.2026 under
    /// macOS 27.2.1).
    fn sandbox_check(pid: c_int, operation: *const c_char, filter: c_int, ...) -> c_int;
    /// The flag of `libsystem_sandbox` that keeps a denied answer of `sandbox_check` out of the log of the system; a constant the
    /// library exports (measured: `0x40000000` under macOS 27.2.1).
    static SANDBOX_CHECK_NO_REPORT: c_int;
    /// `libproc` (part of `libSystem`): the pids of the system into `buffer`; the return value is the number of bytes written, 0 or less
    /// an error. With a null buffer it returns the size the list needs now.
    fn proc_listpids(typ: u32, typeinfo: u32, buffer: *mut c_void, buffersize: c_int) -> c_int;
    /// `libproc`: the information of the kind `flavor` of the process `pid` into `buffer`; the return value is the number of bytes
    /// written, 0 or less an error.
    fn proc_pidinfo(pid: c_int, flavor: c_int, arg: u64, buffer: *mut c_void, size: c_int)
    -> c_int;
}

/// `PROC_ALL_PIDS` of `<libproc.h>`.
const PROC_ALL_PIDS: u32 = 1;
/// `PROC_PIDTBSDINFO` of `<sys/proc_info.h>`.
const PROC_PIDTBSDINFO: c_int = 3;
/// `SANDBOX_FILTER_PATH` of the sandbox library.
const SANDBOX_FILTER_PATH: c_int = 1;
/// `SZOMB` of `<sys/proc.h>`: the process has ended and waits for its parent.
const SZOMB: u32 = 5;

/// `struct proc_bsdinfo` of `<sys/proc_info.h>` (136 bytes on `arm64` and `x86_64`).
#[repr(C)]
#[derive(Default)]
struct ProcBsdInfo {
    pbi_flags: u32,
    pbi_status: u32,
    pbi_xstatus: u32,
    pbi_pid: u32,
    pbi_ppid: u32,
    pbi_uid: u32,
    pbi_gid: u32,
    pbi_ruid: u32,
    pbi_rgid: u32,
    pbi_svuid: u32,
    pbi_svgid: u32,
    rfu_1: u32,
    pbi_comm: [u8; 16],
    pbi_name: [u8; 32],
    pbi_nfiles: u32,
    pbi_pgid: u32,
    pbi_pjobc: u32,
    e_tdev: u32,
    e_tpgid: u32,
    pbi_nice: i32,
    pbi_start_tvsec: u64,
    pbi_start_tvusec: u64,
}

const _: () = assert!(size_of::<ProcBsdInfo>() == 136);

/// What the watch reads of one process: its pid, its effective user, its start (microseconds since 1970) and whether it has ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Prozessblick {
    pub(crate) pid: u32,
    pub(crate) uid: u32,
    pub(crate) start: u64,
    pub(crate) beendet: bool,
}

/// The process `pid` as the system shows it now; `None` when there is no such process or the system gives no answer.
pub(crate) fn prozess(pid: u32) -> Option<Prozessblick> {
    let p = c_int::try_from(pid).ok()?;
    let mut info = ProcBsdInfo::default();
    let groesse = c_int::try_from(size_of::<ProcBsdInfo>()).ok()?;
    // SAFETY: `info` is a buffer of exactly `groesse` bytes with the layout of `struct proc_bsdinfo`; the call writes at most `groesse`
    // bytes into it and reads nothing else of this process.
    let n = unsafe { proc_pidinfo(p, PROC_PIDTBSDINFO, 0, (&raw mut info).cast(), groesse) };
    (n == groesse && info.pbi_pid == pid).then(|| Prozessblick {
        pid,
        uid: info.pbi_uid,
        start: info
            .pbi_start_tvsec
            .saturating_mul(1_000_000)
            .saturating_add(info.pbi_start_tvusec),
        beendet: info.pbi_status == SZOMB,
    })
}

/// The pids of every process of the system; empty when the system gives no list.
pub(crate) fn alle_pids() -> Vec<u32> {
    // SAFETY: with a null buffer and the size 0 the call writes nothing; it returns the size the list needs now.
    let bedarf = unsafe { proc_listpids(PROC_ALL_PIDS, 0, std::ptr::null_mut(), 0) };
    let Ok(bedarf) = usize::try_from(bedarf) else {
        return Vec::new();
    };
    // room for the processes that start between the two calls
    let mut puffer = vec![0_i32; bedarf / 4 + 256];
    let Ok(bytes) = c_int::try_from(puffer.len() * 4) else {
        return Vec::new();
    };
    // SAFETY: `puffer` holds exactly `bytes` bytes; the call writes at most that many and returns how many it wrote.
    let n = unsafe { proc_listpids(PROC_ALL_PIDS, 0, puffer.as_mut_ptr().cast(), bytes) };
    let Ok(n) = usize::try_from(n) else {
        return Vec::new();
    };
    puffer
        .iter()
        .take(n / 4)
        .filter_map(|&p| u32::try_from(p).ok())
        .filter(|&p| p > 0)
        .collect()
}

/// Whether the profile of the process `pid` allows `file-write-data` on `pfad`: `Some(true)` allowed, `Some(false)` denied, `None` no
/// answer. A process without a profile is allowed everything; a pid without a process is denied (measured, see above).
pub(crate) fn schreiben_erlaubt(pid: u32, pfad: &CStr) -> Option<bool> {
    let pid = c_int::try_from(pid).ok()?;
    // SAFETY: the variadic call reads exactly one more argument for the filter type `SANDBOX_FILTER_PATH`: a pointer to a string that
    // ends with NUL (`pfad`, alive for the call). The operation is a constant string with NUL; the flag is a constant of the library.
    // The call writes no memory of this process.
    let antwort = unsafe {
        sandbox_check(
            pid,
            c"file-write-data".as_ptr(),
            SANDBOX_FILTER_PATH | SANDBOX_CHECK_NO_REPORT,
            pfad.as_ptr(),
        )
    };
    match antwort {
        0 => Some(true),
        1 => Some(false),
        _ => None,
    }
}

/// `Some(true)` when the process `pid` runs under the sandbox, `Some(false)` when it does not, `None` when the system gives no answer
/// (the caller refuses then).
pub(crate) fn sandkasten(pid: u32) -> Option<bool> {
    let pid = c_int::try_from(pid).ok()?;
    // SAFETY: `sandbox_check` reads only its arguments: a pid, a null pointer for "no operation" (allowed with filter type 0, which
    // reads no further argument) and the filter type. It writes no memory of this process.
    let antwort = unsafe { sandbox_check(pid, std::ptr::null(), 0) };
    match antwort {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}

/// The name of the reason of the hook (`aufrufer:sandbox`, DI-L11 point 5).
const SANDBOX: &str = "sandbox";

/// The hook under macOS: the bound process runs under the sandbox, or the system gives no answer (for example because the process is
/// gone): the name of the reason. `None` only when the system says "no sandbox". `dienst` (the pid of the service) is for Linux.
pub(crate) fn einschluss(
    prozess: Option<&peerkanal::Prozessbindung>,
    _dienst: u32,
) -> Option<&'static str> {
    let Some(p) = prozess else {
        return Some(SANDBOX);
    };
    (sandkasten(p.pid) != Some(false)).then_some(SANDBOX)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The test process runs without a sandbox; a pid no process has is never "without a sandbox", a pid beyond `pid_t` gives no
    /// answer.
    #[test]
    fn eigener_prozess_ohne_sandbox_und_keiner_nie_frei() {
        assert_eq!(sandkasten(std::process::id()), Some(false));
        assert_ne!(sandkasten(99_999_999), Some(false));
        assert_eq!(sandkasten(u32::MAX), None);
    }

    /// Without a process, and for a process the system gives no answer for, the hook refuses; the own process passes.
    #[test]
    fn haken_ohne_prozess_und_ohne_antwort() {
        let binde = |pid| peerkanal::Prozessbindung {
            pid,
            startzeit: None,
        };
        assert_eq!(einschluss(None, 0), Some("sandbox"));
        assert_eq!(einschluss(Some(&binde(u32::MAX)), 0), Some("sandbox"));
        assert_eq!(einschluss(Some(&binde(99_999_999)), 0), Some("sandbox"));
        assert_eq!(einschluss(Some(&binde(std::process::id())), 0), None);
    }

    /// The own process: in the list of all pids, with the own uid, a start in the past and not ended; a pid without a process has no
    /// answer.
    #[test]
    fn eigener_prozess_im_blick() {
        let ich = std::process::id();
        assert!(alle_pids().contains(&ich));
        let blick = prozess(ich).expect("own process");
        assert_eq!(blick.pid, ich);
        assert_eq!(blick.uid, crate::sys::euid());
        assert!(!blick.beendet);
        let jetzt = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_micros();
        assert!(blick.start > 0 && u128::from(blick.start) <= jetzt);
        assert_eq!(prozess(99_999_999), None);
        assert_eq!(prozess(u32::MAX), None);
    }

    /// The own process may write in its temporary folder; a pid without a process may not; a pid beyond `pid_t` gives no answer. The
    /// path is below the temporary folder: a policy around the test (an agent harness with Seatbelt, or the platform for
    /// `/private/var/db`) counts into the answer (measured on 21.12.2026: `/private/var/db/x` and the home folder denied there).
    #[test]
    fn schreiben_ohne_profil_und_ohne_prozess() {
        let ort = std::fs::canonicalize(std::env::temp_dir())
            .expect("tmp")
            .join(format!("kennung-{}", std::process::id()));
        // the file exists, like `kennung` of a mark (a policy around the test may answer otherwise for a path without a file)
        std::fs::write(&ort, "").expect("file");
        let pfad = std::ffi::CString::new(ort.to_string_lossy().into_owned()).expect("path");
        let pfad = pfad.as_c_str();
        assert_eq!(schreiben_erlaubt(std::process::id(), pfad), Some(true));
        assert_eq!(schreiben_erlaubt(99_999_999, pfad), Some(false));
        assert_eq!(schreiben_erlaubt(u32::MAX, pfad), None);
        let _ = std::fs::remove_file(&ort);
    }
}
