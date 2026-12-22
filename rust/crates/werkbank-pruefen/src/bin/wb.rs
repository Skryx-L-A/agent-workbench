//! The program `wb` of the Windows package (`bin\wb.exe`; contract `rust/spec/paket`, section "Das Programm wb unter
//! Windows"). The call and its subcommands are in `werkbank_pruefen::wb`; this file only reads the arguments and writes the
//! lines. On another system only `wb vorgabe …`, `wb protokoll …` (`werkbank_pruefen::wb::vorgabe`) and the commands of the
//! backup (`werkbank_pruefen::wb::sicherung`) run; every other call says that it is not available and ends with 2. Under Linux
//! `wb pruefen …` runs the program `werkbank-pruefen` beside this one (contract `rust/spec/paket`, section "Das Programm wb unter
//! Linux").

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
    let roh: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    // Under Linux `wb pruefen …` runs `werkbank-pruefen`; the arguments go on as they are, also one that is not Unicode.
    if cfg!(target_os = "linux") && roh.first().is_some_and(|e| e.as_os_str() == "pruefen") {
        return pruefen_weiterreichen(&roh[1..]);
    }
    // An argument that is not Unicode is no call of the program.
    let Ok(argumente) = roh
        .into_iter()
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
    // `wb protokoll …` is the console of the audit chain (contract paket, part "wb protokoll"); built for Unix, under Windows 2.
    if let ["protokoll", rest @ ..] = a.as_slice() {
        return schreiben(&werkbank_pruefen::wb::protokoll::ausfuehren(rest));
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

/// Not available outside Windows: the subcommands other than `vorgabe`, `protokoll` and the backup serve the Windows package (exit 2).
/// Under Linux the line also names the commands that run there (contract `rust/spec/paket`, section "Das Programm wb unter Linux").
fn nicht_verfuegbar() -> Ergebnis {
    let zeile = if cfg!(target_os = "linux") {
        "wb: nicht verfuegbar: only on Windows (unter Linux: wb pruefen, wb vorgabe, wb protokoll, wb sichern, wb wiederherstellen, wb sicherung)"
    } else {
        "wb: nicht verfuegbar: only on Windows"
    };
    Ergebnis {
        rc: 2,
        strom: Strom::Stderr,
        zeilen: vec![zeile.to_owned()],
    }
}

/// `wb pruefen …` under Linux: runs `werkbank-pruefen` from the folder of this program with the arguments unchanged; its standard
/// input, output and error are inherited. Its exit code goes on; an end by a signal gives 70. A program that is missing or cannot
/// be started gives the fixed line and 127.
fn pruefen_weiterreichen(argumente: &[std::ffi::OsString]) -> std::process::ExitCode {
    let ordner = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(std::path::Path::to_path_buf));
    let Some(ordner) = ordner else {
        return werkbank_pruefen_fehlt();
    };
    match std::process::Command::new(ordner.join("werkbank-pruefen"))
        .args(argumente)
        .status()
    {
        Ok(status) => std::process::ExitCode::from(
            status
                .code()
                .and_then(|c| u8::try_from(c).ok())
                .unwrap_or(70),
        ),
        Err(_) => werkbank_pruefen_fehlt(),
    }
}

/// The fixed line when the program `werkbank-pruefen` is missing or cannot be started (exit 127); no path in it.
fn werkbank_pruefen_fehlt() -> std::process::ExitCode {
    schreiben(&Ergebnis {
        rc: 127,
        strom: Strom::Stderr,
        zeilen: vec!["wb: werkbank-pruefen fehlt".to_owned()],
    })
}
