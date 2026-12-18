//! The system part of the platform service. Windows: the submodule `windows`, the only place of the crate with `unsafe`; it
//! declares the few Win32 calls itself (`advapi32`, `kernel32`, which every Windows build of `std` links already), so the crate
//! needs no new package. Other systems: the program ends with a clear line and exit code [`NICHT_WINDOWS`].

#[cfg(not(windows))]
use std::process::ExitCode;

/// The exit code of the program outside Windows, and under Windows when the service control manager did not start it
/// (`EX_UNAVAILABLE`).
pub const NICHT_WINDOWS: u8 = 69;

/// The code of a red load check of the C runtime ([`crate::ladepfad`]): the service-specific exit code of the service (with the
/// Win32 code `ERROR_SERVICE_SPECIFIC_ERROR`, 1066) and the exit code of the program (`EX_CONFIG`: the installation is wrong).
pub const LAUFZEIT_FREMD: u8 = 78;

#[cfg(windows)]
#[allow(unsafe_code)]
mod windows;

#[cfg(windows)]
#[allow(unsafe_code)]
pub(crate) mod einrichten_windows;

#[cfg(windows)]
#[allow(unsafe_code)]
pub(crate) mod wfp_windows;

// The check of the server of the helper pipe (contract, addendum "Netzgrenze je AppContainer-SID (Schritt N1)", point 19).
#[cfg(windows)]
#[allow(unsafe_code)]
pub(crate) mod helfer_windows;

/// Runs the service: under Windows through the service control manager (`StartServiceCtrlDispatcherW`). The function stands in
/// `windows.rs`, so that this file holds no code that the Linux build does not compile.
#[cfg(windows)]
pub use windows::starten;

/// Outside Windows there is no service: one line on stderr, exit code [`NICHT_WINDOWS`].
#[cfg(not(windows))]
#[must_use]
pub fn starten() -> ExitCode {
    use std::io::Write as _;
    let _ = writeln!(
        std::io::stderr(),
        "wb-plattform: der Plattformdienst läuft nur unter Windows (als Dienst wb-plattform)"
    );
    ExitCode::from(NICHT_WINDOWS)
}

/// The load check of the C runtime for the calling process (contract `windows-einschluss`, section "Ladeprüfung der C-Laufzeit",
/// point 8): under Windows the function of the service, also used by `wb pruefen` (decision of the orchestrator, 03.12.2026).
#[cfg(windows)]
pub use windows::laufzeit_pruefen;

/// Outside Windows there is no C runtime of the package to check: the check is not possible (fail closed, never green).
///
/// # Errors
///
/// Always [`crate::ladepfad::Befund::Abfrage`] with the step `windows` and the code 0.
#[cfg(not(windows))]
pub fn laufzeit_pruefen() -> Result<(), crate::ladepfad::Befund> {
    Err(crate::ladepfad::Befund::Abfrage {
        schritt: "windows",
        code: 0,
    })
}

/// Reads the filter engine for `wb pruefen`: the provider, the sublayer and the filters of the own sublayer
/// ([`crate::wfp::lesen_mit`]). It opens a session without a flag and starts no transaction, so it changes no filter. The
/// engine gives the list to an administrator only; another caller gets a code (never "missing").
///
/// # Errors
/// The code of `FwpmEngineOpen0` or of a read call.
#[cfg(windows)]
pub fn wfp_lesen() -> Result<crate::wfp::Gelesen, u32> {
    let mut engine = wfp_windows::Filterengine::oeffnen(crate::wfp::Lebensdauer::Dauerhaft)?;
    crate::wfp::lesen_mit(&mut engine)
}

/// Outside Windows there is no engine: the read is not possible (fail closed, never green).
///
/// # Errors
/// Always the code 0.
#[cfg(not(windows))]
pub fn wfp_lesen() -> Result<crate::wfp::Gelesen, u32> {
    Err(0)
}
