//! The panic cases of section 5.1 against the built program (feature `pruefbau`, which the package never sets): a panic of
//! the main thread, of the watch, or of both at once, answered by the panic hook. `GATE_PROGRAMM` may name another build of
//! the same program, for example one with `panic = "abort"`.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Held while a test of this file starts a child, and in a run without a reader until its read end of stdout is closed. A
/// child started by another test in between may hold a copy of that read end (on macOS for its whole run, on Linux until
/// its exec), and then the answer meets a reader after all. The same lock as in `programm.rs`.
static START: Mutex<()> = Mutex::new(());

const COPILOT: &str = r#"{"sessionId":"s-1","timestamp":1795179600000,"cwd":"/p","toolName":"view","toolArgs":{"path":"/p/a"}}"#;
const WB: &str = r#"{"fassung":1,"harness":"pi","werkzeug":"read","eingabe":{},"cwd":"/p"}"#;
const HAUPT: &str = "WB_GATE_TESTPANIK_HAUPT";
const WAECHTER: &str = "WB_GATE_TESTPANIK_WAECHTER";
const DENY: &str = "{\"permissionDecision\":\"deny\",\"permissionDecisionReason\":\"gate.intern: Interner Fehler\"}\n";
const WB_INTERN: &str =
    "{\"entscheidung\":\"abgelehnt\",\"code\":\"gate.intern\",\"grund\":\"Interner Fehler\"}\n";
const FEHLER: &str = "{\"aktionsname\":\"gate.vor\",\"ergebnis\":\"fehler\",\"fassung\":1,\"grund\":\"gate.intern\",\"harness\":\"copilot\",\"werkzeug\":null,\"werkzeugklasse\":null}\n";
const FEHLER_WB: &str = "{\"aktionsname\":\"gate.vor\",\"ergebnis\":\"fehler\",\"fassung\":1,\"grund\":\"gate.intern\",\"harness\":null,\"werkzeug\":null,\"werkzeugklasse\":null}\n";
const VIEW: &str = "{\"aktionsname\":\"gate.vor\",\"ergebnis\":\"erlaubt\",\"fassung\":1,\"grund\":null,\"harness\":\"copilot\",\"werkzeug\":\"view\",\"werkzeugklasse\":\"lesen\"}\n";

fn programm() -> PathBuf {
    std::env::var_os("GATE_PROGRAMM").map_or_else(
        || PathBuf::from(env!("CARGO_BIN_EXE_wb-gate")),
        PathBuf::from,
    )
}

fn befehl(format: &str, art: &str, stellen: &[&str]) -> Command {
    let mut c = Command::new(programm());
    c.args(["pruefe", "--format", format, "--ereignis", art])
        .env_remove(HAUPT)
        .env_remove(WAECHTER)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for s in stellen {
        c.env(s, "1");
    }
    c
}

/// Runs the command; with `ohne_leser` the read end of stdout is closed before stdin is written, so the answer meets a pipe
/// without a reader (EPIPE).
fn lauf(c: Command, stdin: &str, ohne_leser: bool) -> (Option<i32>, String, String) {
    lauf_mit(c, Some(stdin), ohne_leser)
}

/// Runs the command with stdin held open and empty, so the main thread waits in its read and only the watch can end the
/// process. A program still running after 10 s is killed (the case is then red).
fn lauf_offen(c: Command) -> (Option<i32>, String, String) {
    lauf_mit(c, None, false)
}

fn lauf_mit(
    mut c: Command,
    stdin: Option<&str>,
    ohne_leser: bool,
) -> (Option<i32>, String, String) {
    let mut kind = {
        let _start = START.lock().unwrap_or_else(PoisonError::into_inner);
        let mut kind = c.spawn().expect("program starts");
        if ohne_leser {
            drop(kind.stdout.take());
        }
        kind
    };
    let mut ein = kind.stdin.take().expect("stdin");
    if let Some(text) = stdin {
        let _ = ein.write_all(text.as_bytes());
        drop(ein);
    } else {
        let start = Instant::now();
        while kind.try_wait().expect("wait").is_none() && start.elapsed() < Duration::from_secs(10)
        {
            std::thread::sleep(Duration::from_millis(5));
        }
        if start.elapsed() >= Duration::from_secs(10) {
            let _ = kind.kill();
        }
        drop(ein);
    }
    let a = kind.wait_with_output().expect("output");
    (
        a.status.code(),
        String::from_utf8_lossy(&a.stdout).into_owned(),
        String::from_utf8_lossy(&a.stderr).into_owned(),
    )
}

fn erwartet(rc: i32, stdout: &str, stderr: &str) -> (Option<i32>, String, String) {
    (Some(rc), stdout.to_owned(), stderr.to_owned())
}

#[test]
fn hauptfaden() {
    assert_eq!(
        lauf(befehl("copilot", "vor", &[HAUPT]), COPILOT, false),
        erwartet(2, DENY, FEHLER)
    );
    assert_eq!(
        lauf(befehl("wb", "vor", &[HAUPT]), WB, false),
        erwartet(70, WB_INTERN, FEHLER_WB)
    );
}

#[test]
fn waechter() {
    assert_eq!(
        lauf_offen(befehl("copilot", "vor", &[WAECHTER])),
        erwartet(2, DENY, FEHLER)
    );
    assert_eq!(
        lauf_offen(befehl("wb", "vor", &[WAECHTER])),
        erwartet(70, WB_INTERN, FEHLER_WB)
    );
    for art in ["nach", "start"] {
        assert_eq!(
            lauf_offen(befehl("copilot", art, &[WAECHTER])),
            erwartet(0, "", ""),
            "{art}"
        );
    }
}

/// Both threads at once: exactly one answer and its exit code, on every run.
#[test]
fn beide_faeden() {
    for n in 0..20 {
        assert_eq!(
            lauf(befehl("copilot", "vor", &[HAUPT, WAECHTER]), COPILOT, false),
            erwartet(2, DENY, FEHLER),
            "copilot, run {n}"
        );
        assert_eq!(
            lauf(befehl("wb", "vor", &[HAUPT, WAECHTER]), WB, false),
            erwartet(70, WB_INTERN, FEHLER_WB),
            "wb, run {n}"
        );
    }
}

/// The write of the hook fails (a pipe without a reader): the hook still ends, with the exit code of the error.
#[test]
fn schreiben_im_hook_scheitert() {
    let r = lauf(befehl("copilot", "vor", &[HAUPT]), COPILOT, true);
    assert_eq!((r.0, r.2.as_str()), (Some(2), FEHLER));
    let r = lauf(befehl("wb", "vor", &[HAUPT]), WB, true);
    assert_eq!((r.0, r.2.as_str()), (Some(70), FEHLER_WB));
}

/// Without a named place the feature build decides as the delivered program.
#[test]
fn ohne_stelle() {
    assert_eq!(
        lauf(befehl("copilot", "vor", &[]), COPILOT, false),
        erwartet(0, "", VIEW)
    );
}
