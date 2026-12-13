//! The program `wb-helfer`: the admin helper of the platform service under Windows, a service under `LocalSystem` (contract
//! `rust/spec/windows-einschluss/README.md`, section "Admin-Helfer"). The whole course stands in the library, so that it is
//! tested without the program.

use std::process::ExitCode;

/// The first step under Windows, before the call is read and before the service loads anything: libraries named without a path
/// come from System32 only (`dllsuche`, exit code 5 when that cannot be set; contract `windows-einschluss`, addendum "DLL-Suche
/// im Dienstweg").
fn main() -> ExitCode {
    #[cfg(windows)]
    if let Some(code) = dllsuche::haerten("wb-helfer") {
        return ExitCode::from(code);
    }
    plattform_helfer::programm(std::env::args_os())
}
