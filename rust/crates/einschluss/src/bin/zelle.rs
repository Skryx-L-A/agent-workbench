//! `werkbank-zelle`: the tool cell of the enclosure (contract 1, "Werkzeug-Zelle"). The profile binds it read-only over
//! the shells; it lays the Landlock domain that forbids the packages of the harnesses, then becomes the real shell. See
//! [`einschluss::zelle`].

fn main() -> std::process::ExitCode {
    // Windows: libraries named without a path come from System32 only (exit code 5 when that cannot be set)
    #[cfg(windows)]
    if let Some(code) = dllsuche::haerten("werkbank-zelle") {
        return std::process::ExitCode::from(code);
    }
    std::process::ExitCode::from(einschluss::zelle::hauptprogramm())
}
