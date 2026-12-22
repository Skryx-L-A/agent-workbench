//! macOS: the three calls of the system that the start under Seatbelt needs and `std` does not have (contract
//! `macos-einschluss`, version 2, section 7, canary 6, and step 8e). This file holds the only `unsafe` of the crate, and only
//! macOS compiles it (decision of the orchestrator, 21.12.2026, after the pattern of `dienst` and `peerkanal`):
//!
//! - `sandbox_check` of `libsystem_sandbox` (part of `libSystem`, no new package): whether the profile of a process allows an
//!   operation on a path. Not in a header of the SDK (contract version 2, OPEN F2-6); the form follows
//!   `rust/crates/dienst/src/sys/macos.rs`.
//! - `proc_pidpath` of `libproc` (part of `libSystem`): the program a process runs now.
//! - `kevent` through rustix: the call is `unsafe` there, since an event may name a descriptor; this file only uses
//!   `EVFILT_PROC`, which names a process and no descriptor.
#![allow(unsafe_code)]
#![warn(clippy::undocumented_unsafe_blocks)]

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::os::fd::OwnedFd;
use std::time::{Duration, Instant};

use rustix::buffer::spare_capacity;
use rustix::event::kqueue::{Event, EventFilter, EventFlags, ProcessEvents, kevent, kqueue};
use rustix::process::Pid;

unsafe extern "C" {
    /// `int sandbox_check(pid_t pid, const char *operation, int type, ...)`: 0 allowed, 1 denied, another value an error. With
    /// the operation `NULL` and the type 0 it answers whether the process runs under a sandbox at all.
    fn sandbox_check(pid: c_int, operation: *const c_char, filter: c_int, ...) -> c_int;
    /// `int proc_pidpath(int pid, void *buffer, uint32_t buffersize)`: the length of the path, 0 or less on an error.
    fn proc_pidpath(pid: c_int, buffer: *mut c_void, buffersize: u32) -> c_int;
}

/// `SANDBOX_FILTER_PATH`: the variadic argument is a path.
const FILTER_PFAD: c_int = 1;
/// `PROC_PIDPATHINFO_MAXSIZE`.
const PFAD_MAX: usize = 4096;

/// The one call of `sandbox_check`. `operation` `None` asks whether `pid` runs under a sandbox; otherwise it asks for the
/// operation on `pfad`. `Some(true)` denied (or under a sandbox), `Some(false)` allowed (or not under a sandbox), `None` when
/// the system gives no clear answer.
fn pruefen(pid: u32, operation: Option<&CStr>, pfad: Option<&CStr>) -> Option<bool> {
    let pid = c_int::try_from(pid).ok()?;
    let (op, filter, wert) = match (operation, pfad) {
        (Some(o), Some(p)) => (o.as_ptr(), FILTER_PFAD, p.as_ptr()),
        (None, None) => (std::ptr::null(), 0, std::ptr::null()),
        _ => return None,
    };
    // SAFETY: `sandbox_check` only reads its arguments: a pid, the operation (a NUL-terminated string that lives until the
    // end of this function, or null with the type 0, which reads no further argument) and for the type 1 one more pointer to
    // a NUL-terminated path that lives as long. It writes no memory of this process.
    let antwort = unsafe { sandbox_check(pid, op, filter, wert) };
    match antwort {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}

/// Whether the profile of `pid` denies `file-write-data` on `pfad` (the question of the mark, contract version 2, section
/// 4.1).
pub(crate) fn schreiben_gesperrt(pid: u32, pfad: &str) -> Option<bool> {
    let pfad = CString::new(pfad).ok()?;
    pruefen(pid, Some(c"file-write-data"), Some(&pfad))
}

/// Whether `pid` runs under a sandbox.
pub(crate) fn im_sandkasten(pid: u32) -> Option<bool> {
    pruefen(pid, None, None)
}

/// The program `pid` runs now; `None` when the process is gone or the path is not UTF-8.
pub(crate) fn programmpfad(pid: u32) -> Option<String> {
    let pid = c_int::try_from(pid).ok()?;
    let mut puffer = vec![0u8; PFAD_MAX];
    let groesse = u32::try_from(puffer.len()).ok()?;
    // SAFETY: the buffer is `groesse` bytes long and lives until the end of this function; `proc_pidpath` writes at most
    // `groesse` bytes into it and returns how many.
    let laenge = unsafe { proc_pidpath(pid, puffer.as_mut_ptr().cast(), groesse) };
    let laenge = usize::try_from(laenge)
        .ok()
        .filter(|l| *l > 0 && *l <= puffer.len())?;
    puffer.truncate(laenge);
    String::from_utf8(puffer).ok()
}

/// What the child of `sandbox-exec` did first (step 8e).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Uebergang {
    /// It replaced itself by the harness (`NOTE_EXEC`, or the path is no longer that of `sandbox-exec`).
    Exec,
    /// It ended without the exec (`NOTE_EXIT` first), or it is gone before the registration.
    Ende,
    /// No answer within the time limit, or `kqueue` failed.
    Unklar,
}

/// The one call of `kevent`.
fn rufen(kq: &OwnedFd, aenderung: &[Event], aus: &mut Vec<Event>, frist: Duration) -> bool {
    aus.clear();
    // SAFETY: the only event of this file is `EVFILT_PROC`, which names a process and no descriptor, so no descriptor named
    // by an event can be closed while `kq` lives. rustix fills the spare capacity of `aus` (a plain `&mut Vec` would offer only
    // its length, 0, and `kevent` would return no event: measured on 21.12.2026).
    unsafe { kevent(kq, aenderung, spare_capacity(aus), Some(frist)) }.is_ok()
}

/// Waits at most `frist` for the first step of `pid`: exec or end. The registration comes after the start, so the path of the
/// process is read once after it: when it is no longer `programm`, the exec counts as seen (contract version 2, section 6.2).
pub(crate) fn uebergang(pid: u32, programm: &str, frist: Duration) -> Uebergang {
    let Ok(kq) = kqueue() else {
        return Uebergang::Unklar;
    };
    let Some(p) = i32::try_from(pid).ok().and_then(Pid::from_raw) else {
        return Uebergang::Unklar;
    };
    let ereignis = Event::new(
        EventFilter::Proc {
            pid: p,
            flags: ProcessEvents::EXEC | ProcessEvents::EXIT,
        },
        EventFlags::ADD,
        std::ptr::null_mut(),
    );
    let mut aus: Vec<Event> = Vec::with_capacity(4);
    if !rufen(&kq, &[ereignis], &mut aus, Duration::ZERO) {
        // the process is gone already (ESRCH): no exec was seen
        return Uebergang::Ende;
    }
    if let Some(u) = deuten(&aus) {
        return u;
    }
    if programmpfad(pid).is_some_and(|p| p != programm) {
        return Uebergang::Exec;
    }
    let ende = Instant::now() + frist;
    loop {
        let rest = ende.saturating_duration_since(Instant::now());
        if rest.is_zero() {
            return Uebergang::Unklar;
        }
        if !rufen(&kq, &[], &mut aus, rest) {
            return Uebergang::Unklar;
        }
        if let Some(u) = deuten(&aus) {
            return u;
        }
    }
}

/// The first answer of the events: an error of the registration is the end, `NOTE_EXEC` the exec, `NOTE_EXIT` the end.
fn deuten(aus: &[Event]) -> Option<Uebergang> {
    for e in aus {
        if e.flags().contains(EventFlags::ERROR) {
            return Some(Uebergang::Ende);
        }
        if let EventFilter::Proc { flags, .. } = e.filter() {
            if flags.contains(ProcessEvents::EXEC) {
                return Some(Uebergang::Exec);
            }
            if flags.contains(ProcessEvents::EXIT) {
                return Some(Uebergang::Ende);
            }
        }
    }
    None
}
