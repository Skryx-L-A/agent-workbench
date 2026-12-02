//! The program `wb` of the Windows package (`bin\wb.exe`; contract `rust/spec/paket`, section "Das Programm wb unter
//! Windows"). The call and its subcommands are in `werkbank_pruefen::wb`; this file only reads the arguments and writes the
//! lines. On another system the program says that it is not available and ends with 2.

// One `main` with the platform choice inside: cargo-mutants reads the source as text and does not evaluate `cfg`, so a
// second `main` for another platform would be a function no test on this machine can reach.
fn main() -> std::process::ExitCode {
    // Windows: libraries named without a path come from System32 only (exit code 5 when that cannot be set)
    #[cfg(windows)]
    if let Some(code) = dllsuche::haerten("wb") {
        return std::process::ExitCode::from(code);
    }
    #[cfg(windows)]
    let code = {
        use werkbank_pruefen::bewerte::Strom;
        use werkbank_pruefen::wb::{Echt, Ende, ausfuehren};
        // An argument that is not Unicode is no call of the program.
        let ergebnis = match std::env::args_os()
            .skip(1)
            .map(std::ffi::OsString::into_string)
            .collect::<Result<Vec<String>, _>>()
        {
            Ok(argumente) => ausfuehren(&argumente, &Echt),
            Err(_) => Ende::Aufruf.ergebnis(),
        };
        let mut text = String::new();
        for z in &ergebnis.zeilen {
            text.push_str(z);
            text.push('\n');
        }
        let geschrieben = {
            use std::io::Write;
            match ergebnis.strom {
                Strom::Stdout => std::io::stdout().write_all(text.as_bytes()),
                Strom::Stderr => std::io::stderr().write_all(text.as_bytes()),
            }
        };
        // Only a green result turns into the internal error when its output cannot be written.
        if geschrieben.is_err() && ergebnis.rc == 0 {
            std::process::ExitCode::from(70)
        } else {
            std::process::ExitCode::from(ergebnis.rc)
        }
    };
    // Not available: the program serves the Windows package.
    #[cfg(not(windows))]
    let code = {
        use std::io::Write;
        let _ = std::io::stderr().write_all(b"wb: nicht verfuegbar: only on Windows\n");
        std::process::ExitCode::from(2)
    };
    code
}
