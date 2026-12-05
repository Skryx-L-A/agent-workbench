//! The admin helper of the platform service under Windows (contract `rust/spec/windows-einschluss/README.md`, section
//! "Admin-Helfer").
//!
//! The helper is a service under `LocalSystem` and changes the loopback exceptions of `AppContainer` SIDs. Its pipe
//! `\\.\pipe\wb-helfer` takes one text line, `SETZE <sid>` or `ENTFERNE <sid>`, and gives one answer line. Only the platform
//! service may ask: the access list of the pipe names it and `SYSTEM`, and the helper measures the caller a second time in
//! its own code (stage 1).
//!
//! The crate holds every part that needs neither Windows nor a process: the check of the line ([`zeile`], stages 2 to 5),
//! the course of one connection with the stages 1, 6 and 7, the access list of the pipe and the one change of the list of
//! exceptions ([`dienst`]), and the fixed keys of the filter objects ([`schluessel`]), which the platform service takes from
//! here as well. Everything the system gives stands in [`sys`], whose submodule `windows` is the only place of the crate
//! with `unsafe`; under other systems the program `wb-helfer` ends with the exit code 69.
//!
//! Outside the workspace the crate has no dependency: the frame of the service comes from `dienstrahmen`, which has none
//! either, and the few Win32 calls are declared in `sys::windows` itself.

pub mod dienst;
pub mod schluessel;
pub mod sys;
pub mod zeile;

use std::ffi::OsString;
use std::io::Write as _;
use std::process::ExitCode;

/// The exit code of an unknown call (`EX_USAGE`).
pub const AUFRUF: u8 = 64;

/// The line on stderr of a call with an argument.
pub const FALSCH_ZEILE: &str = "wb-helfer: kein Argument erwartet";

/// The program `wb-helfer`: without an argument the service ([`sys::starten`]); every other call is a usage error (64). The
/// helper has no setup of its own and no mode: the installer makes the service, and the person never starts the program.
#[must_use]
pub fn programm(argumente: impl Iterator<Item = OsString>) -> ExitCode {
    // the first argument is the path of the program itself
    let mut argumente = argumente;
    if argumente.nth(1).is_some() {
        let _ = writeln!(std::io::stderr(), "{FALSCH_ZEILE}");
        return ExitCode::from(AUFRUF);
    }
    sys::starten()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A call with an argument is a usage error, and its line says so.
    #[test]
    fn ein_argument_ist_ein_aufruffehler() {
        let aus = programm(["wb-helfer", "--einrichten"].iter().map(OsString::from));
        assert_eq!(format!("{aus:?}"), format!("{:?}", ExitCode::from(AUFRUF)));
        assert_eq!(AUFRUF, 64);
        assert_eq!(FALSCH_ZEILE, "wb-helfer: kein Argument erwartet");
    }

    /// A call without an argument is the service. Outside Windows there is none and the program says so (69); under Windows
    /// the dispatcher fails, because a test program is not the service control manager, with the same code. The frame takes
    /// only one start per process, so this is the one test of this binary that calls it.
    #[test]
    fn ein_aufruf_ohne_argument_endet_mit_69() {
        let aus = programm(["wb-helfer"].iter().map(OsString::from));
        assert_eq!(
            format!("{aus:?}"),
            format!("{:?}", ExitCode::from(sys::NICHT_WINDOWS))
        );
        assert_eq!(sys::NICHT_WINDOWS, 69);
        assert_eq!(sys::KONTO_FEHLT, 69);
    }
}
