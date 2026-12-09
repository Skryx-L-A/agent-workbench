//! The program `wb-gate` (contract `rust/spec/gate`). The work is in `gate::programm`, which also puts the panic hook in
//! place (section 5.1: no panic message, never a value of the input); this file only takes the start time and collects the
//! arguments.

// One `main` with the platform choice inside: cargo-mutants reads the source as text and does not evaluate `cfg`.
fn main() -> std::process::ExitCode {
    // Windows: libraries named without a path come from System32 only (exit code 5 when that cannot be set)
    #[cfg(windows)]
    if let Some(code) = dllsuche::haerten("wb-gate") {
        return std::process::ExitCode::from(code);
    }
    let start = std::time::Instant::now();
    let argumente: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    // `einrichtung` (section 13a) reads no stdin and has no limit and no decision: it runs before the program of `pruefe`.
    if let Some(rc) = gate::einrichtung::ausfuehren(&argumente) {
        return std::process::ExitCode::from(rc);
    }
    std::process::ExitCode::from(gate::programm::ausfuehren(&argumente, start))
}
