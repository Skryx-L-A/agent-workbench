//! The end of a child under `ConPTY` (A64, Nachtrag 02.12.2026), Windows only. This crate has no `unsafe`: the one wait on the process
//! object is `winsys::prozess_signalisiert`.
//!
//! `GetExitCodeProcess` (`Child::try_wait` of `portable-pty` 0.9.0) gives the exit code already while `ExitProcess` still runs (measured
//! by the service on 29.11.2026, contract `dienst` section 21a, "Nachtrag 29.11.2026: Starter gebaut", point 5). Closing the pseudo console in that window sends
//! `CTRL_CLOSE_EVENT` to the child, which is still attached ("Closing a pseudoconsole will send `CTRL_CLOSE_EVENT` to each client
//! application that is still connected", Microsoft Learn, `ClosePseudoConsole`), and its end code becomes `0xC000013A`. Final is the end
//! only when the process object is signaled ("When a process terminates, the state of the process object becomes signaled", Microsoft
//! Learn, "Terminating a Process").

use std::os::windows::io::{AsRawHandle, RawHandle};
use std::time::Duration;

use portable_pty::Child;

/// How long [`endcode`] waits for the final end of a process whose output has ended. The pseudo console closes only after that end, so
/// the wait is normally over at once; 5 s is the time the system gives a process for `CTRL_CLOSE_EVENT` (`SPI_GETHUNGAPPTIMEOUT`,
/// Microsoft Learn, `HandlerRoutine`, Timeouts).
const ENDE_FRIST: Duration = Duration::from_secs(5);

/// The process handle of a child as a value for `winsys`. `portable-pty` keeps it open in its `WinChild` until that value is dropped
/// (`win/mod.rs`, `proc: Mutex<OwnedHandle>`), and this borrow lives shorter. A child without a handle gives the null handle, which
/// `winsys` answers with `None` (no answer, counted as not ended).
struct Prozessgriff<'a>(&'a (dyn Child + Send + Sync));

impl AsRawHandle for Prozessgriff<'_> {
    fn as_raw_handle(&self) -> RawHandle {
        self.0.as_raw_handle().unwrap_or(std::ptr::null_mut())
    }
}

/// Whether the process of the child has ended for good: its process object is signaled within `frist` (zero: asked without waiting).
/// Fail closed: no handle, a failed wait or the end of `frist` all give `false`.
fn endgueltig_beendet(prozess: &(dyn Child + Send + Sync), frist: Duration) -> bool {
    winsys::prozess_signalisiert(&Prozessgriff(prozess), frist) == Some(true)
}

/// The end logic asks this before it closes the pseudo console: the process object is signaled, asked without waiting. While it is not
/// (also while `ExitProcess` still runs and the exit code is set already), the pseudo console stays open.
pub(crate) fn ende_endgueltig(prozess: &(dyn Child + Send + Sync)) -> bool {
    endgueltig_beendet(prozess, Duration::ZERO)
}

/// The exit code once the process has set it, asked without waiting (`Child::try_wait`, `GetExitCodeProcess`); also while `ExitProcess`
/// still runs, so it says nothing about the final end.
pub(crate) fn code_gesetzt(prozess: &mut (dyn Child + Send + Sync)) -> Option<u32> {
    prozess
        .try_wait()
        .ok()
        .flatten()
        .map(|status| status.exit_code())
}

/// The exit code of the child for `Kindende`, read only once the process has ended for good (at most [`ENDE_FRIST`]). Fail closed: a
/// process that has not ended for good by then gives 255, as a failed wait, never a code it might still replace.
pub(crate) fn endcode(prozess: &mut (dyn Child + Send + Sync)) -> u32 {
    if !endgueltig_beendet(prozess, ENDE_FRIST) {
        return 255;
    }
    prozess.wait().map_or(255, |status| status.exit_code())
}
