//! The program `werkbank-kosten`: `werkbank-kosten auswertung --protokoll <ordner> --von <JJJJ-MM> --bis <JJJJ-MM>
//! [--export <datei>]` and `werkbank-kosten aufrufe --protokoll <ordner> --von <JJJJ-MM> --bis <JJJJ-MM>`.
//!
//! Output and exit codes: contract `kosten-auswertung`, sections 6 and 9. When stdout cannot be written the program
//! ends with exit 74.

use std::io::{self, Write};
use std::process::ExitCode;

use kosten::datei::DateiUmgebung;

fn main() -> ExitCode {
    // Windows: libraries named without a path come from System32 only (exit code 5 when that cannot be set)
    #[cfg(windows)]
    if let Some(code) = dllsuche::haerten("werkbank-kosten") {
        return ExitCode::from(code);
    }
    let Ok(args) = std::env::args_os()
        .skip(1)
        .map(std::ffi::OsString::into_string)
        .collect::<Result<Vec<String>, _>>()
    else {
        let _ = io::stderr().write_all(b"ka.aufruf\n");
        return ExitCode::from(64);
    };
    let mut umgebung = DateiUmgebung::neu(kosten::anschluss::einstellung());
    let ausgang = kosten::kern::lauf(&args, &mut umgebung);
    if !ausgang.stderr.is_empty() {
        let _ = io::stderr().write_all(ausgang.stderr.as_bytes());
    }
    let mut stdout = io::stdout().lock();
    if stdout
        .write_all(ausgang.stdout.as_bytes())
        .and_then(|()| stdout.flush())
        .is_err()
    {
        let _ = io::stderr().write_all(b"werkbank-kosten: Ausgabe nicht geschrieben\n");
        return ExitCode::from(74);
    }
    ExitCode::from(ausgang.exit)
}
