//! The shell around the core (section 1, "Programm"): reads the call, the rules file and stdin, holds the limit of 2000 ms
//! and writes the format of the harness. `main` only collects the arguments.
//!
//! The limit is an own watch for every platform (section 6.3 leaves the choice to the build): a thread that sleeps until
//! 2000 ms after the start and then writes `gate.frist` and ends the process, unless the decision was written before.
//! A read that never returns (a FIFO without a writer, stdin held open) is ended that way. No `unsafe`, no signal.
//!
//! A panic is answered by a panic hook, not by `catch_unwind` (section 5.1): the hook runs before the stack unwinds and also
//! before an abort, so the answer is the same with `panic = "unwind"` and with `panic = "abort"`.
//!
//! With `--melden <ort>` the program sends one line to the report channel after it wrote its answer (section 15.3,
//! [`melden`]). The watch and the panic hook never send.

use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{self, Read, Write};
use std::panic;
use std::path::Path;
use std::process;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use crate::aufruf::{self, Art, Aufruf};
use crate::ausgabe::{self, Ausgang};
use crate::code::Code;
use crate::eingabe::{self, Format};
use crate::kern;
use crate::melden;
use crate::pruefen;
use crate::regeln::{self, Regeln};
use crate::sys;

/// The hard limit of a decision, from the start of the program.
pub const FRIST: Duration = Duration::from_millis(2000);

/// Set by whoever writes the answer first: the decision, the watch or the panic hook.
static ENTSCHIEDEN: AtomicBool = AtomicBool::new(false);

/// The exit code of the answer that was written or is being written: set to its exit code without a reader before
/// `ENTSCHIEDEN`, and to its real exit code once stdout has the line. The watch ends the process with it when the program
/// still runs at the end of the limit after the decision, for example because stderr blocks (section 15.2).
static RC: AtomicU8 = AtomicU8::new(70);

/// Set by the first panic; a second one waits for the first to end the process.
static PANIK: AtomicBool = AtomicBool::new(false);

/// The answer to a panic once the call is known; unset, it is [`Ausgang::intern_ohne_format`].
static PANIK_ANTWORT: OnceLock<Ausgang> = OnceLock::new();

/// Runs the program with the arguments after its name and returns its exit code. `start` is the start of the program.
/// Its first act is the panic hook of section 5.1, which ends the process on a panic.
#[must_use]
pub fn ausfuehren(argumente: &[OsString], start: Instant) -> u8 {
    panic::set_hook(Box::new(|_| panik()));
    let Some(aufruf) = aufruf::lesen(argumente) else {
        return schreiben(&Ausgang::aufruf());
    };
    match aufruf {
        Aufruf::Version => schreiben(&Ausgang {
            rc: 0,
            stdout: format!("wb-gate {}\n", env!("CARGO_PKG_VERSION")),
            stderr: String::new(),
            rc_verloren: 0,
        }),
        Aufruf::Pruefen { ordner, melden } => {
            schreiben(&pruefen::pruefen(Path::new(&ordner), melden.as_deref()))
        }
        Aufruf::PruefenPi { huelle } => schreiben(&pruefen::pruefen_pi(Path::new(&huelle))),
        Aufruf::PruefenOpencode { konfig } => {
            schreiben(&pruefen::pruefen_opencode(Path::new(&konfig)))
        }
        Aufruf::Pruefe {
            format,
            art,
            regeln,
            melden,
        } => {
            let ende = start + FRIST;
            let (rc, zeile) = if art == Art::Vor {
                let _ = PANIK_ANTWORT.set(Ausgang::fehler(format, Code::Intern));
                waechter(ende, Ausgang::fehler(format, Code::Frist));
                let ausgang = entscheiden(format, regeln.as_deref());
                (abschliessen(&ausgang), ausgang.stderr)
            } else {
                // `nach` and `start`: read stdin up to the limit and the end in time, drop it, rc 0 without output; a
                // panic too ends that way. The report line says only that the event was seen (section 15.3, point 1).
                let _ = PANIK_ANTWORT.set(Ausgang::still());
                waechter(ende, Ausgang::still());
                let _ = begrenzt(io::stdin().lock(), eingabe::GRENZE);
                let name = if art == Art::Start {
                    "gate.start"
                } else {
                    "gate.nach"
                };
                (abschliessen(&Ausgang::still()), ausgabe::gesehen(name))
            };
            if let Some(ort) = melden {
                melden::senden(&ort, zeile, ende);
            }
            rc
        }
    }
}

/// The panic hook (section 5.1). It writes the answer to a panic unless an answer was written before, and ends the process
/// with its exit code. It writes no part of the panic (no message, no place, no value of the input; G-16).
///
/// - A second panic, in another thread at the same time (the watch and the main thread), waits here: the first ends the
///   process. A panic inside the hook itself makes the runtime abort.
/// - When the decision or the watch wrote first, the hook writes nothing and ends with the exit code of a line without a
///   reader (2 in the format `copilot`, 70 in `wb`, 0 for `nach` and `start`): the answer may be half written.
/// - A failing write ends the same way, through [`schreiben`].
fn panik() -> ! {
    if PANIK.swap(true, Ordering::SeqCst) {
        loop {
            thread::park();
        }
    }
    let ausgang = PANIK_ANTWORT
        .get()
        .cloned()
        .unwrap_or_else(Ausgang::intern_ohne_format);
    RC.store(ausgang.rc_verloren, Ordering::SeqCst);
    let rc = if ENTSCHIEDEN.swap(true, Ordering::SeqCst) {
        ausgang.rc_verloren
    } else {
        schreiben(&ausgang)
    };
    process::exit(i32::from(rc))
}

/// Test build only: a panic at `stelle` when the environment names it. Only the unit tests of this crate and the feature
/// `pruefbau` (cases of section 5.1 against the built program) compile it; the package builds without both, so the delivered
/// program holds neither this function nor the names of its places.
#[cfg(any(test, feature = "pruefbau"))]
fn testpanik(stelle: &str) {
    assert!(std::env::var_os(stelle).is_none(), "testpanik");
}

/// Stages 2 to 11 of section 5.1.
fn entscheiden(format: Format, regeln: Option<&OsStr>) -> Ausgang {
    let regeln = match regeln {
        None => Regeln::vorgabe(),
        Some(pfad) => match regeln_lesen(Path::new(pfad)) {
            Some(r) => r,
            None => return Ausgang::fehler(format, Code::Regeln),
        },
    };
    let Ok(text) = begrenzt(io::stdin().lock(), eingabe::GRENZE) else {
        return Ausgang::fehler(format, Code::Eingabe);
    };
    #[cfg(any(test, feature = "pruefbau"))]
    testpanik("WB_GATE_TESTPANIK_HAUPT");
    if text.len() > eingabe::GRENZE {
        return Ausgang::fehler(format, Code::EingabeGross);
    }
    match eingabe::lesen(format, &text) {
        Some(e) => Ausgang::entschieden(
            format,
            kern::einordnen(&regeln, &e),
            kern::entscheide(&regeln, &e),
        ),
        None => Ausgang::fehler(format, Code::Eingabe),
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

/// The watch: at `ende` it writes `ausgang` and ends the process, unless the decision came first. When the decision came
/// first and the program still runs, it ends the process with the exit code of the decision and writes nothing
/// (section 15.2): a blocked stderr must not move the end towards `timeoutSec`, after which copilot lets the call run.
fn waechter(ende: Instant, ausgang: Ausgang) {
    thread::spawn(move || {
        #[cfg(any(test, feature = "pruefbau"))]
        testpanik("WB_GATE_TESTPANIK_WAECHTER");
        if let Some(rest) = frist::rest(ende) {
            thread::sleep(rest);
        }
        let rc = if ENTSCHIEDEN.swap(true, Ordering::SeqCst) {
            RC.load(Ordering::SeqCst)
        } else {
            schreiben(&ausgang)
        };
        process::exit(i32::from(rc));
    });
}

/// Writes the decision, unless the watch wrote first; then this thread waits for the watch to end the process.
fn abschliessen(ausgang: &Ausgang) -> u8 {
    // The exit code without a reader goes to `RC` before `ENTSCHIEDEN`, so the watch never sees `ENTSCHIEDEN` without an
    // exit code of the answer.
    RC.store(ausgang.rc_verloren, Ordering::SeqCst);
    if ENTSCHIEDEN.swap(true, Ordering::SeqCst) {
        loop {
            thread::park();
        }
    }
    schreiben(ausgang)
}

/// Test build only: the thread stops here for good when the environment names `stelle`, as a write that never returns.
#[cfg(any(test, feature = "pruefbau"))]
pub(crate) fn testhalt(stelle: &str) {
    while std::env::var_os(stelle).is_some() {
        thread::park();
    }
}

/// Writes stdout and stderr of `ausgang`, in this order, and returns its exit code. When the line on stdout reaches no
/// reader (the write fails, for example a pipe without a reader, or stdout is closed or the null device), it returns
/// `rc_verloren` instead: 2 for a refusal in the format `copilot` (section 6.1). The exit code goes to `RC` before stderr
/// is written; a failing or blocked write on stderr changes nothing (section 15.2).
fn schreiben(ausgang: &Ausgang) -> u8 {
    let mut aus = io::stdout().lock();
    let angekommen = aus
        .write_all(ausgang.stdout.as_bytes())
        .and_then(|()| aus.flush())
        .is_ok();
    drop(aus);
    let rc = if angekommen && !sys::stdout_ohne_leser() {
        ausgang.rc
    } else {
        ausgang.rc_verloren
    };
    RC.store(rc, Ordering::SeqCst);
    #[cfg(any(test, feature = "pruefbau"))]
    testhalt("WB_GATE_TESTHALT_STDERR");
    let mut fehler = io::stderr().lock();
    let _ = fehler.write_all(ausgang.stderr.as_bytes());
    let _ = fehler.flush();
    rc
}

#[cfg(test)]
mod tests {
    //! The panic hook in a child process: the unit test binary starts itself with the test `panik_kind`, which runs the
    //! program with a panic at a named place (`testpanik`). The child prints the lines of the test runner up to the name
    //! of the test first; the answer of the hook follows them.

    use std::ffi::OsString;
    use std::io::Write;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    const COPILOT: &str = r#"{"sessionId":"s-1","timestamp":1795179600000,"cwd":"/p","toolName":"view","toolArgs":{"path":"/p/a"}}"#;
    const WB: &str = r#"{"fassung":1,"harness":"pi","werkzeug":"read","eingabe":{},"cwd":"/p"}"#;
    const COPILOT_INTERN: &str = "{\"aktionsname\":\"gate.vor\",\"ergebnis\":\"fehler\",\"fassung\":1,\"grund\":\"gate.intern\",\"harness\":\"copilot\",\"werkzeug\":null,\"werkzeugklasse\":null}\n";
    const WB_INTERN: &str = "{\"aktionsname\":\"gate.vor\",\"ergebnis\":\"fehler\",\"fassung\":1,\"grund\":\"gate.intern\",\"harness\":null,\"werkzeug\":null,\"werkzeugklasse\":null}\n";

    /// The child: runs `pruefe --format <f> --ereignis <e>` when `WB_GATE_TESTPANIK_KIND` is `<f>:<e>`; otherwise nothing.
    /// `WB_GATE_TESTPANIK_MELDEN` adds `--melden` with its value. `WB_GATE_TESTPANIK_SPAETER` moves the start of the limit
    /// that many seconds into the future, so a loaded machine cannot let the watch answer before the case does.
    #[test]
    fn panik_kind() {
        let Some(kind) = std::env::var("WB_GATE_TESTPANIK_KIND").ok() else {
            return;
        };
        let (format, art) = kind.split_once(':').expect("format:ereignis");
        let mut argumente: Vec<OsString> = ["pruefe", "--format", format, "--ereignis", art]
            .into_iter()
            .map(OsString::from)
            .collect();
        if let Some(ort) = std::env::var_os("WB_GATE_TESTPANIK_MELDEN") {
            argumente.extend([OsString::from("--melden"), ort]);
        }
        let spaeter = std::env::var("WB_GATE_TESTPANIK_SPAETER")
            .ok()
            .map_or(0, |s| s.parse::<u64>().expect("seconds"));
        let rc = super::ausfuehren(&argumente, Instant::now() + Duration::from_secs(spaeter));
        // Reached only without a panic: the parent sees this line and rc 0.
        let _ = std::io::stdout().write_all(format!("ohne panik: rc {rc}\n").as_bytes());
    }

    fn kind(art: &str, stellen: &[&str], stdin: &str) -> (Option<i32>, String, String) {
        kind_mit(art, stellen, stdin, None)
    }

    /// The child with the limit of 2000 ms moved 60 s into the future, for a case whose answer must not depend on the load
    /// of the machine. The parent still kills the child after 10 s, so a case that never answers fails instead of hanging.
    fn kind_ohne_frist(art: &str, stellen: &[&str], stdin: &str) -> (Option<i32>, String, String) {
        let mut alle = stellen.to_vec();
        alle.push("WB_GATE_TESTPANIK_SPAETER");
        kind_mit(art, &alle, stdin, None)
    }

    fn kind_mit(
        art: &str,
        stellen: &[&str],
        stdin: &str,
        melden: Option<&str>,
    ) -> (Option<i32>, String, String) {
        let mut c = Command::new(std::env::current_exe().expect("own test binary"));
        c.args([
            "--exact",
            "programm::tests::panik_kind",
            "--test-threads",
            "1",
        ])
        .env("WB_GATE_TESTPANIK_KIND", art)
        .env_remove("WB_GATE_TESTPANIK_HAUPT")
        .env_remove("WB_GATE_TESTPANIK_WAECHTER")
        .env_remove("WB_GATE_TESTHALT_STDERR")
        .env_remove("WB_GATE_TESTHALT_MELDEN")
        .env_remove("WB_GATE_TESTPANIK_MELDEN")
        .env_remove("WB_GATE_TESTPANIK_SPAETER")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
        for s in stellen {
            c.env(
                s,
                if *s == "WB_GATE_TESTPANIK_SPAETER" {
                    "60"
                } else {
                    "1"
                },
            );
        }
        if let Some(ort) = melden {
            c.env("WB_GATE_TESTPANIK_MELDEN", ort);
        }
        let mut k = c.spawn().expect("child starts");
        let mut ein = k.stdin.take().expect("stdin");
        let _ = ein.write_all(stdin.as_bytes());
        drop(ein);
        // A child that still runs after 10 s is killed; its case then fails instead of hanging.
        let start = Instant::now();
        while k.try_wait().expect("wait").is_none() && start.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(5));
        }
        let _ = k.kill();
        let a = k.wait_with_output().expect("output");
        (
            a.status.code(),
            String::from_utf8_lossy(&a.stdout).into_owned(),
            String::from_utf8_lossy(&a.stderr).into_owned(),
        )
    }

    /// The answer of the hook after the line of the test runner: exactly one line on stdout and on stderr, nothing of the
    /// panic itself.
    fn pruefen(r: &(Option<i32>, String, String), rc: i32, zeile: &str, fehler: &str) {
        assert_eq!(r.0, Some(rc), "{r:?}");
        assert_eq!(
            r.1,
            format!("\nrunning 1 test\ntest programm::tests::panik_kind ... {zeile}"),
            "{r:?}"
        );
        assert_eq!(r.2, fehler, "{r:?}");
    }

    /// A panic in the main thread: the hook answers `gate.intern`. The limit is moved out of the way, so the answer cannot
    /// be `gate.frist` when the machine is loaded and the child needs more than 2000 ms to reach the panic.
    #[test]
    fn panik_im_hauptfaden() {
        let c = kind_ohne_frist("copilot:vor", &["WB_GATE_TESTPANIK_HAUPT"], COPILOT);
        pruefen(
            &c,
            2,
            "{\"permissionDecision\":\"deny\",\"permissionDecisionReason\":\"gate.intern: Interner Fehler\"}\n",
            COPILOT_INTERN,
        );
        let w = kind_ohne_frist("wb:vor", &["WB_GATE_TESTPANIK_HAUPT"], WB);
        pruefen(
            &w,
            70,
            "{\"entscheidung\":\"abgelehnt\",\"code\":\"gate.intern\",\"grund\":\"Interner Fehler\"}\n",
            WB_INTERN,
        );
    }

    /// The watch and the main thread at once: one answer, one exit code, on every run.
    #[test]
    fn panik_in_beiden_faeden() {
        for _ in 0..10 {
            let c = kind(
                "copilot:vor",
                &["WB_GATE_TESTPANIK_HAUPT", "WB_GATE_TESTPANIK_WAECHTER"],
                COPILOT,
            );
            pruefen(
                &c,
                2,
                "{\"permissionDecision\":\"deny\",\"permissionDecisionReason\":\"gate.intern: Interner Fehler\"}\n",
                COPILOT_INTERN,
            );
        }
    }

    /// stderr blocks after the decision (section 15.2): the watch ends the process at the end of the limit with the exit code
    /// of the decision, and nothing reaches stderr. A refusal in the format `wb` (rc 1) and one in `copilot` (rc 0).
    #[test]
    fn stderr_haengt_nach_der_entscheidung() {
        let wb = r#"{"fassung":1,"harness":"pi","werkzeug":"write","eingabe":{"path":"/etc/x"},"cwd":"/p"}"#;
        let start = Instant::now();
        let w = kind("wb:vor", &["WB_GATE_TESTHALT_STDERR"], wb);
        let dauer = start.elapsed();
        pruefen(
            &w,
            1,
            "{\"entscheidung\":\"abgelehnt\",\"code\":\"gate.pfad_ausserhalb\",\"grund\":\"Pfad ausserhalb des Arbeitsordners\"}\n",
            "",
        );
        assert!(
            dauer >= super::FRIST && dauer < Duration::from_secs(8),
            "{dauer:?}"
        );
        let copilot = r#"{"cwd":"/p","toolName":"create","toolArgs":{"path":"/etc/x"}}"#;
        let c = kind("copilot:vor", &["WB_GATE_TESTHALT_STDERR"], copilot);
        pruefen(
            &c,
            0,
            "{\"permissionDecision\":\"deny\",\"permissionDecisionReason\":\"gate.pfad_ausserhalb: Pfad ausserhalb des Arbeitsordners\"}\n",
            "",
        );
    }

    /// The report thread hangs (section 15.3, point 5): the program waits for it at most 200 ms and then ends with the exit
    /// code and the output of the decision, long before the watch at 2000 ms. For `vor` and for `start`.
    #[test]
    fn ein_haengender_kanal_haelt_hoechstens_200_ms() {
        let copilot = r#"{"cwd":"/p","toolName":"create","toolArgs":{"path":"/etc/x"}}"#;
        let deny = "{\"permissionDecision\":\"deny\",\"permissionDecisionReason\":\"gate.pfad_ausserhalb: Pfad ausserhalb des Arbeitsordners\"}\n";
        let zeile = "{\"aktionsname\":\"gate.vor\",\"ergebnis\":\"abgelehnt\",\"fassung\":1,\"grund\":\"gate.pfad_ausserhalb\",\"harness\":\"copilot\",\"werkzeug\":\"create\",\"werkzeugklasse\":\"schreiben\"}\n";
        for (art, zeile_aus, fehler) in [("copilot:vor", deny, zeile), ("copilot:start", "", "")] {
            let start = Instant::now();
            let r = kind_mit(
                art,
                &["WB_GATE_TESTHALT_MELDEN"],
                copilot,
                Some("/wb-gate-probe/gate.sock"),
            );
            let dauer = start.elapsed();
            // The program returns normally: the answer, then the line of the child after `ausfuehren`.
            assert_eq!(r.0, Some(0), "{r:?}");
            assert!(
                r.1.contains(&format!(
                    "test programm::tests::panik_kind ... {zeile_aus}ohne panik: rc 0\n"
                )),
                "{r:?}"
            );
            assert_eq!(r.2, fehler, "{r:?}");
            assert!(
                dauer >= super::melden::WARTEN && dauer < Duration::from_millis(1500),
                "{art}: {dauer:?}"
            );
        }
    }

    /// Without a panic the child ends normally, so the cases above see the hook and not the test runner.
    #[test]
    fn ohne_panik_kein_hook() {
        let r = kind_ohne_frist("copilot:vor", &[], COPILOT);
        assert_eq!(r.0, Some(0), "{r:?}");
        assert!(r.1.contains("ohne panik: rc 0"), "{r:?}");
    }
}
