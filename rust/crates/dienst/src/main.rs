//! The program `wb-dienst`, the core service and the check program (see `lib.rs`): `wb-dienst <start.json>` runs the service until SIGTERM or SIGINT;
//! `wb-dienst --version` prints the version; `wb-dienst --kind <name> ...` runs one fixed child program of the tests.

use std::process::ExitCode;

/// One `main` for every system, so the build of the gate compiles the body that a mutant changes. Outside Unix systems and
/// Windows the program is not available (the crate is empty there).
fn main() -> ExitCode {
    #[cfg(any(unix, windows))]
    {
        let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
        ExitCode::from(u8::try_from(dienst::programm(&args)).unwrap_or(1))
    }
    #[cfg(not(any(unix, windows)))]
    {
        use std::io::Write;
        let _ = std::io::stderr().write_all(b"wb-dienst: nicht verfuegbar: only on Unix systems\n");
        ExitCode::from(2)
    }
}
