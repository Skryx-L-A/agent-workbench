//! The program `wb-export-tor` (contract `rust/spec/export-tor`). The work is in `exporttor::programm`, which also puts the panic
//! hook in place; this file only collects the arguments; the name git starts the program with under Windows
//! names the hook (`exporttor::aufruf::mit_hookname`).

// One `main` with the platform choice inside: cargo-mutants reads the source as text and does not evaluate `cfg`.
fn main() -> std::process::ExitCode {
    // Windows: libraries named without a path come from System32 only (exit code 5 when that cannot be set)
    #[cfg(windows)]
    if let Some(code) = dllsuche::haerten("wb-export-tor") {
        return std::process::ExitCode::from(code);
    }
    let mut argumente = std::env::args_os();
    let programm = argumente.next();
    let argumente = exporttor::aufruf::mit_hookname(programm.as_deref(), argumente.collect());
    std::process::ExitCode::from(exporttor::programm::ausfuehren(
        &argumente,
        &exporttor::hook::Gebaut,
    ))
}
