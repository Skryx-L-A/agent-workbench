//! The program `wb-gate` (contract `rust/spec/gate`). The work is in `gate::programm`; this file only takes the start time,
//! silences the panic message (a panic must never print a value of the input) and collects the arguments.

// One `main` with the platform choice inside: cargo-mutants reads the source as text and does not evaluate `cfg`.
fn main() -> std::process::ExitCode {
    // Windows: libraries named without a path come from System32 only (exit code 5 when that cannot be set)
    #[cfg(windows)]
    if let Some(code) = dllsuche::haerten("wb-gate") {
        return std::process::ExitCode::from(code);
    }
    let start = std::time::Instant::now();
    std::panic::set_hook(Box::new(|_| {}));
    let argumente: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    std::process::ExitCode::from(gate::programm::ausfuehren(&argumente, start))
}
