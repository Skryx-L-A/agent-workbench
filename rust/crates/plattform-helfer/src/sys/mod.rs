//! The system part of the admin helper. Windows: the submodule `windows`, the only place of the crate with `unsafe`; it
//! declares the few Win32 calls itself (`advapi32`, `kernel32`, `kernelbase`, `fwpuclnt`), the pattern of the crate
//! `plattform`, so the crate needs no package; `firewallapi` it loads at run time from System32 (alt: a static import of
//! `firewallapi`). Other systems have no admin helper: the program ends with a clear line
//! and the exit code [`NICHT_WINDOWS`].

#[cfg(not(windows))]
use std::process::ExitCode;

/// The exit code of the program outside Windows, and under Windows when the service control manager did not start it
/// (`EX_UNAVAILABLE`).
pub const NICHT_WINDOWS: u8 = 69;

/// The service-specific code and the exit code when the account of the platform service has no SID on this machine: the pipe
/// would then have no allowed caller, so the helper never opens it (fail closed). `EX_UNAVAILABLE`.
pub const KONTO_FEHLT: u8 = 69;

#[cfg(windows)]
#[allow(unsafe_code)]
mod windows;

/// Runs the helper: under Windows through the service control manager (`StartServiceCtrlDispatcherW`). The function stands in
/// `windows.rs`, so that this file holds no code that the Linux build does not compile.
#[cfg(windows)]
pub use windows::starten;

/// Outside Windows there is no admin helper: one line on stderr, exit code [`NICHT_WINDOWS`].
#[cfg(not(windows))]
#[must_use]
pub fn starten() -> ExitCode {
    use std::io::Write as _;
    let _ = writeln!(
        std::io::stderr(),
        "wb-helfer: der Admin-Helfer läuft nur unter Windows (als Dienst wb-helfer)"
    );
    ExitCode::from(NICHT_WINDOWS)
}
