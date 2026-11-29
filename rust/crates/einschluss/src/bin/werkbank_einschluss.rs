//! The program `werkbank-einschluss`: the fixed starter of the Linux enclosure. Exactly `selbsttest` or
//! `start --beschreibung-fd 3`; see `einschluss::starter`.

fn main() -> std::process::ExitCode {
    // Windows: libraries named without a path come from System32 only (exit code 5 when that cannot be set)
    #[cfg(windows)]
    if let Some(code) = dllsuche::haerten("werkbank-einschluss") {
        return std::process::ExitCode::from(code);
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    einschluss::starter::starten(&args)
}
