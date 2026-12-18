//! The program `wb` of the Windows package (`bin\wb.exe`; contract `rust/spec/paket`, section "Das Programm wb unter
//! Windows"). The call and its subcommands are in `werkbank_pruefen::wb`; this file only reads the arguments and writes the
//! lines. On another system only `wb vorgabe …` (`werkbank_pruefen::wb::vorgabe`) and the commands of the backup
//! (`werkbank_pruefen::wb::sicherung`) run; every other call says that it is not available and ends with 2.

use werkbank_pruefen::bewerte::{Ergebnis, Strom};
use werkbank_pruefen::wb::{Echt, Ende};

/// Writes the lines of `ergebnis` and gives its exit code. Only a green result turns into the internal error 70 when its output
/// cannot be written.
fn schreiben(ergebnis: &Ergebnis) -> std::process::ExitCode {
    use std::io::Write;
    let mut text = String::new();
    for z in &ergebnis.zeilen {
        text.push_str(z);
        text.push('\n');
    }
    let geschrieben = match ergebnis.strom {
        Strom::Stdout => std::io::stdout().write_all(text.as_bytes()),
        Strom::Stderr => std::io::stderr().write_all(text.as_bytes()),
    };
    if geschrieben.is_err() && ergebnis.rc == 0 {
        std::process::ExitCode::from(70)
    } else {
        std::process::ExitCode::from(ergebnis.rc)
    }
}

// One `main` with the platform choice inside: cargo-mutants reads the source as text and does not evaluate `cfg`, so a
// second `main` for another platform would be a function no test on this machine can reach.
fn main() -> std::process::ExitCode {
    // Windows: libraries named without a path come from System32 only (exit code 5 when that cannot be set)
    #[cfg(windows)]
    if let Some(code) = dllsuche::haerten("wb") {
        return std::process::ExitCode::from(code);
    }
    // An argument that is not Unicode is no call of the program.
    let Ok(argumente) = std::env::args_os()
        .skip(1)
        .map(std::ffi::OsString::into_string)
        .collect::<Result<Vec<String>, _>>()
    else {
        return schreiben(&if cfg!(windows) {
            Ende::Aufruf.ergebnis()
        } else {
            nicht_verfuegbar()
        });
    };
    let a: Vec<&str> = argumente.iter().map(String::as_str).collect();
    // `wb vorgabe …` reads the files of the administrators on every system (contract paket, part "wb vorgabe").
    if let ["vorgabe", rest @ ..] = a.as_slice() {
        return schreiben(&werkbank_pruefen::wb::vorgabe::ausfuehren(rest, &Echt));
    }
    // `wb sichern`, `wb wiederherstellen` and `wb sicherung …` on every system (contract sicherung, section 3).
    if werkbank_pruefen::wb::sicherung::ist_befehl(&argumente) {
        return sicherung_schreiben(&werkbank_pruefen::wb::sicherung::ausfuehren(&argumente));
    }
    if cfg!(windows) {
        schreiben(&werkbank_pruefen::wb::ausfuehren(&argumente, &Echt))
    } else {
        schreiben(&nicht_verfuegbar())
    }
}

/// Writes stdout, then stderr of a command of the backup and gives its exit code; a green result turns into 70 when a line
/// cannot be written.
fn sicherung_schreiben(a: &sicherung::befehl::Ausgabe) -> std::process::ExitCode {
    use std::io::Write;
    let zeilen = |z: &[String]| {
        z.iter().fold(String::new(), |mut s, x| {
            s.push_str(x);
            s.push('\n');
            s
        })
    };
    let aus = std::io::stdout().write_all(zeilen(&a.stdout).as_bytes());
    let err = std::io::stderr().write_all(zeilen(&a.stderr).as_bytes());
    if (aus.is_err() || err.is_err()) && a.rc == 0 {
        std::process::ExitCode::from(70)
    } else {
        std::process::ExitCode::from(a.rc)
    }
}

/// Not available outside Windows: the subcommands other than `vorgabe` serve the Windows package (exit 2).
fn nicht_verfuegbar() -> Ergebnis {
    Ergebnis {
        rc: 2,
        strom: Strom::Stderr,
        zeilen: vec!["wb: nicht verfuegbar: only on Windows".to_owned()],
    }
}
