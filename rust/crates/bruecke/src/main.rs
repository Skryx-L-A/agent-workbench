//! The program `wb-bruecke <startdatei.json>`; see `programm.rs` in the library.

#[cfg(any(unix, windows))]
use std::process::ExitCode;
#[cfg(any(unix, windows))]
use std::sync::Arc;

#[cfg(any(unix, windows))]
use bruecke::Halt;

#[cfg(any(unix, windows))]
fn main() -> ExitCode {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    // the first step: the memory of the process is shielded from core images (exit code 5 when it cannot be); Unix: `kernabbild`,
    // Windows: the exclusion from Windows Error Reporting (Nachtrag 01.12.2026, contract, section of the platforms)
    #[cfg(unix)]
    if let Some(code) = bruecke::abschirmen(kernabbild::abschirmen(), &mut std::io::stderr()) {
        return ExitCode::from(code);
    }
    #[cfg(windows)]
    if let Some(code) = bruecke::abschirmen_windows(&mut std::io::stderr()) {
        return ExitCode::from(code);
    }
    let halt = Arc::new(Halt::neu());
    if bruecke::signale_anmelden(&halt).is_err() {
        let _ = std::io::Write::write_all(
            &mut std::io::stderr(),
            b"wb-bruecke: Signale lassen sich nicht anmelden\n",
        );
        return ExitCode::from(1);
    }
    let code = bruecke::lauf(
        &args,
        &mut std::io::stdout(),
        &mut std::io::stderr(),
        &halt,
        bruecke::protokoll_stderr(),
    );
    ExitCode::from(code)
}

/// Not available: the program runs on Unix systems and Windows only (the crate is empty elsewhere).
///
/// Left out of the mutation run: no built target compiles this function, so no test can fail for a change in it, and its
/// mutant was reported as missed in every Linux run. The attribute needs no dependency, as the item is removed by `cfg`
/// before attributes are resolved; cargo-mutants reads it from the source.
#[cfg(not(any(unix, windows)))]
#[mutants::skip]
fn main() -> std::process::ExitCode {
    use std::io::Write;
    let _ = std::io::stderr().write_all(b"wb-bruecke: nicht verfuegbar: only on Unix systems\n");
    std::process::ExitCode::from(2)
}
