//! The program `modellweg` (contract 8, section 4). All work is in the library; this file only hands over argv and the two
//! standard streams.

use std::process::ExitCode;

#[cfg(any(unix, windows))]
fn main() -> ExitCode {
    // Windows: libraries named without a path come from System32 only (exit code 5 when that cannot be set)
    #[cfg(windows)]
    if let Some(code) = dllsuche::haerten("modellweg") {
        return ExitCode::from(code);
    }
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    ExitCode::from(modellweg::start::haupt(
        &args,
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    ))
}

/// Not available: the program runs on Unix systems and Windows only.
#[cfg(not(any(unix, windows)))]
fn main() -> ExitCode {
    use std::io::Write;
    let _ = std::io::stderr()
        .write_all(b"modellweg: nicht verfuegbar: only on Unix systems and Windows\n");
    ExitCode::from(2)
}
