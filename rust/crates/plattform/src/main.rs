//! `wb-plattform`: the platform service under Windows (contract `rust/spec/windows-einschluss/README.md`). It runs as the
//! Windows service `wb-plattform` under the account `NT SERVICE\wb-plattform` and serves the control pipe
//! `\\.\pipe\wb-plattform`. Outside Windows it ends with exit code 69.

use std::process::ExitCode;

/// The first step under Windows, before the call is read and before the service or the setup loads anything: libraries named
/// without a path come from System32 only (`dllsuche`, exit code 5 when that cannot be set; contract `windows-einschluss`,
/// addendum "DLL-Suche im Dienstweg").
fn main() -> ExitCode {
    #[cfg(windows)]
    if let Some(code) = dllsuche::haerten("wb-plattform") {
        return ExitCode::from(code);
    }
    plattform::programm(std::env::args_os().skip(1))
}
