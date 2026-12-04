//! The shell around the core (section 1, "Programm"): reads the call, the rules file and stdin, holds the limit of 2000 ms
//! and writes the format of the harness. `main` only collects the arguments.
//!
//! The limit is an own watch for every platform (section 6.3 leaves the choice to the build): a thread that sleeps until
//! 2000 ms after the start and then writes `gate.frist` and ends the process, unless the decision was written before.
//! A read that never returns (a FIFO without a writer, stdin held open) is ended that way. No `unsafe`, no signal.

use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{self, Read, Write};
use std::panic::{self, AssertUnwindSafe};
use std::path::Path;
use std::process;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use crate::aufruf::{self, Art, Aufruf};
use crate::ausgabe::Ausgang;
use crate::code::Code;
use crate::eingabe::{self, Format};
use crate::kern;
use crate::pruefen;
use crate::regeln::{self, Regeln};

/// The hard limit of a decision, from the start of the program.
pub const FRIST: Duration = Duration::from_millis(2000);

/// Set by whoever writes the answer first: the decision or the watch.
static ENTSCHIEDEN: AtomicBool = AtomicBool::new(false);

/// Runs the program with the arguments after its name and returns its exit code. `start` is the start of the program.
#[must_use]
pub fn ausfuehren(argumente: &[OsString], start: Instant) -> u8 {
    let Some(aufruf) = aufruf::lesen(argumente) else {
        return schreiben(&Ausgang::aufruf());
    };
    match aufruf {
        Aufruf::Version => schreiben(&Ausgang {
            rc: 0,
            stdout: format!("wb-gate {}\n", env!("CARGO_PKG_VERSION")),
            stderr: String::new(),
        }),
        Aufruf::Pruefen { ordner } => schreiben(&pruefen::pruefen(Path::new(&ordner))),
        Aufruf::Pruefe {
            format,
            art,
            regeln,
        } => {
            let ende = start + FRIST;
            if art == Art::Vor {
                waechter(ende, Ausgang::abgelehnt(format, Code::Frist));
                // A panic of the shell is caught and gives gate.intern (section 5.1).
                let ausgang = panic::catch_unwind(AssertUnwindSafe(|| {
                    entscheiden(format, regeln.as_deref())
                }))
                .unwrap_or_else(|_| Ausgang::abgelehnt(format, Code::Intern));
                abschliessen(&ausgang)
            } else {
                // `nach` and `start`: read stdin up to the limit and the end in time, drop it, rc 0 without output.
                waechter(ende, Ausgang::still());
                let _ = begrenzt(io::stdin().lock(), eingabe::GRENZE);
                abschliessen(&Ausgang::still())
            }
        }
    }
}

/// Stages 2 to 11 of section 5.1.
fn entscheiden(format: Format, regeln: Option<&OsStr>) -> Ausgang {
    let regeln = match regeln {
        None => Regeln::vorgabe(),
        Some(pfad) => match regeln_lesen(Path::new(pfad)) {
            Some(r) => r,
            None => return Ausgang::abgelehnt(format, Code::Regeln),
        },
    };
    let Ok(text) = begrenzt(io::stdin().lock(), eingabe::GRENZE) else {
        return Ausgang::abgelehnt(format, Code::Eingabe);
    };
    if text.len() > eingabe::GRENZE {
        return Ausgang::abgelehnt(format, Code::EingabeGross);
    }
    match eingabe::lesen(format, &text) {
        Some(e) => Ausgang::entschieden(format, kern::entscheide(&regeln, &e)),
        None => Ausgang::abgelehnt(format, Code::Eingabe),
    }
}

/// The rules file: a regular file (a folder is `gate.regeln`), read up to one byte over its limit.
fn regeln_lesen(pfad: &Path) -> Option<Regeln> {
    let datei = File::open(pfad).ok()?;
    if !datei.metadata().ok()?.is_file() {
        return None;
    }
    Regeln::aus_datei(&begrenzt(datei, regeln::DATEI_GRENZE).ok()?)
}

/// Reads at most `grenze + 1` bytes, so a caller sees that the input is too large without reading the rest.
fn begrenzt(quelle: impl Read, grenze: usize) -> io::Result<Vec<u8>> {
    let mut text = Vec::new();
    quelle.take(grenze as u64 + 1).read_to_end(&mut text)?;
    Ok(text)
}

/// The watch: at `ende` it writes `ausgang` and ends the process, unless the decision came first.
fn waechter(ende: Instant, ausgang: Ausgang) {
    thread::spawn(move || {
        if let Some(rest) = frist::rest(ende) {
            thread::sleep(rest);
        }
        if !ENTSCHIEDEN.swap(true, Ordering::SeqCst) {
            process::exit(i32::from(schreiben(&ausgang)));
        }
    });
}

/// Writes the decision, unless the watch wrote first; then this thread waits for the watch to end the process.
fn abschliessen(ausgang: &Ausgang) -> u8 {
    if ENTSCHIEDEN.swap(true, Ordering::SeqCst) {
        loop {
            thread::park();
        }
    }
    schreiben(ausgang)
}

/// Writes stdout and stderr of `ausgang` and returns its exit code. A failing write changes nothing: a harness that gets
/// no line blocks the call.
fn schreiben(ausgang: &Ausgang) -> u8 {
    let mut aus = io::stdout().lock();
    let _ = aus.write_all(ausgang.stdout.as_bytes());
    let _ = aus.flush();
    let mut fehler = io::stderr().lock();
    let _ = fehler.write_all(ausgang.stderr.as_bytes());
    let _ = fehler.flush();
    ausgang.rc
}
