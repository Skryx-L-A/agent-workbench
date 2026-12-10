//! The shell of the program beyond the cases of the contract: the limit of the rules file in bytes, the version line and
//! the limit of 2000 ms for the events `nach` and `start`, and an answer whose line on stdout reaches no reader (section 6.1).

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

const BIN: &str = env!("CARGO_BIN_EXE_wb-gate");
const WB: &str = r#"{"fassung":1,"harness":"pi","werkzeug":"read","eingabe":{},"cwd":"/p"}"#;

/// Held while a test of this file starts a child, and in a run without a reader until its read end of stdout is closed.
/// The tests run in threads of one process, and a child started by another test may hold a copy of that read end: on macOS
/// the standard library creates a pipe first and sets close-on-exec on it only afterwards, so a child started in between
/// keeps the descriptor for its whole run; on Linux the copy lives from the fork until the exec of the other child. While
/// a copy lives, the program writes its refusal without EPIPE and ends with rc 0 instead of rc 2 ([`stdout_ohne_leser`]).
static START: Mutex<()> = Mutex::new(());

/// Starts `befehl` under [`START`]; with `ohne_leser` the read end of its stdout is closed before the lock is free again.
fn starte(befehl: &mut Command, ohne_leser: bool) -> Child {
    let _start = START.lock().unwrap_or_else(PoisonError::into_inner);
    let mut kind = befehl.spawn().expect("program starts");
    if ohne_leser {
        drop(kind.stdout.take());
    }
    kind
}

/// Runs `einmal` and repeats it once when the run wrote `gate.frist` to stderr and took at least the limit of the program
/// ([`gate::programm::FRIST`], 2000 ms from its start): on a loaded machine the process may need longer than the limit
/// before its decision, and then it rightly refuses (fail-closed). The expectation of the test stays as it is: a
/// `gate.frist` faster than the limit is never repeated, and a second `gate.frist` fails the test as well.
fn mit_frist_wiederholung<T>(mut einmal: impl FnMut() -> T, stderr: impl Fn(&T) -> &str) -> T {
    let start = Instant::now();
    let r = einmal();
    let dauer = start.elapsed();
    if stderr(&r).contains("gate.frist") && dauer >= gate::programm::FRIST {
        // The line counts the repeats in a run with `--nocapture`; the harness hides it otherwise.
        #[allow(clippy::print_stderr)]
        {
            eprintln!("gate-test: gate.frist nach {dauer:?}, einmal wiederholt");
        }
        return einmal();
    }
    r
}

fn lauf(args: &[&str], stdin: &[u8]) -> (Option<i32>, String, String) {
    mit_frist_wiederholung(|| lauf_einmal(args, stdin), |r| r.2.as_str())
}

fn lauf_einmal(args: &[&str], stdin: &[u8]) -> (Option<i32>, String, String) {
    let mut kind = starte(
        Command::new(BIN)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped()),
        false,
    );
    let mut ein = kind.stdin.take().expect("stdin");
    let _ = ein.write_all(stdin);
    drop(ein);
    let a = kind.wait_with_output().expect("output");
    (
        a.status.code(),
        String::from_utf8_lossy(&a.stdout).into_owned(),
        String::from_utf8_lossy(&a.stderr).into_owned(),
    )
}

fn datei(name: &str, inhalt: &[u8]) -> PathBuf {
    let p = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("gate-programm-{}-{name}", std::process::id()));
    fs::write(&p, inhalt).expect("file");
    p
}

#[test]
fn regeldatei_bis_genau_ein_mib() {
    let kern = r#"{"fassung":1,"sperrliste":[],"mcp":[]}"#;
    let genau = format!("{kern}{}", " ".repeat((1 << 20) - kern.len()));
    for (name, text, soll) in [
        ("genau", genau.clone(), Some(0)),
        ("mehr", format!("{genau} "), Some(66)),
    ] {
        let p = datei(name, text.as_bytes());
        let r = lauf(
            &[
                "pruefe",
                "--format",
                "wb",
                "--ereignis",
                "vor",
                "--regeln",
                &p.to_string_lossy(),
            ],
            WB.as_bytes(),
        );
        assert_eq!(r.0, soll, "{name}");
        let _ = fs::remove_file(p);
    }
}

#[test]
fn fassung_des_crates() {
    let r = lauf(&["--version"], b"");
    assert_eq!(
        r,
        (
            Some(0),
            format!("wb-gate {}\n", env!("CARGO_PKG_VERSION")),
            String::new()
        )
    );
}

#[test]
fn erlaubt_im_format_wb() {
    let r = lauf(
        &["pruefe", "--format", "wb", "--ereignis", "vor"],
        WB.as_bytes(),
    );
    assert_eq!(
        r,
        (
            Some(0),
            "{\"entscheidung\":\"erlaubt\"}\n".to_owned(),
            "{\"aktionsname\":\"gate.vor\",\"ergebnis\":\"erlaubt\",\"fassung\":1,\"grund\":null,\"harness\":\"pi\",\"werkzeug\":\"read\",\"werkzeugklasse\":\"lesen\"}\n".to_owned()
        )
    );
}

/// `nach` and `start` read stdin until the end or the limit and end with rc 0 without output; also with `--regeln` of a
/// file that does not exist, which these events never read.
#[test]
fn nach_und_start_ohne_wirkung() {
    for art in ["nach", "start"] {
        let r = lauf(
            &[
                "pruefe",
                "--format",
                "copilot",
                "--ereignis",
                art,
                "--regeln",
                "/gibt/es/nicht",
            ],
            b"{",
        );
        assert_eq!(r, (Some(0), String::new(), String::new()), "{art}");
        let gross = vec![b'a'; (8 << 20) + 10];
        let r = lauf(
            &["pruefe", "--format", "copilot", "--ereignis", art],
            &gross,
        );
        assert_eq!(r, (Some(0), String::new(), String::new()), "{art}");
    }
}

/// With stdin held open, `nach` and `start` end at the limit of 2000 ms with rc 0 and no output. A run that ends later than
/// 2500 ms is repeated once (a loaded machine delays the end after the limit); the bounds and the output stay as they are,
/// and an end before 1900 ms is never repeated.
#[test]
fn nach_und_start_mit_offenem_stdin() {
    for art in ["nach", "start"] {
        let mut r = offen_einmal(art);
        if r.1 > Duration::from_millis(2500) {
            #[allow(clippy::print_stderr)]
            {
                eprintln!("gate-test: {art} endete nach {:?}, einmal wiederholt", r.1);
            }
            r = offen_einmal(art);
        }
        let (ausgang, dauer) = r;
        assert_eq!(ausgang, (Some(0), 0, 0), "{art}");
        assert!(
            dauer >= Duration::from_millis(1900) && dauer <= Duration::from_millis(2500),
            "{art}: {dauer:?}"
        );
    }
}

/// One run of `art` with stdin held open: exit code, bytes on stdout and stderr, and the time until its end.
fn offen_einmal(art: &str) -> ((Option<i32>, usize, usize), Duration) {
    let start = Instant::now();
    let mut kind = starte(
        Command::new(BIN)
            .args(["pruefe", "--format", "copilot", "--ereignis", art])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped()),
        false,
    );
    let mut ein = kind.stdin.take().expect("stdin");
    ein.write_all(b"{\"cwd\":").expect("write");
    while kind.try_wait().expect("wait").is_none() && start.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(5));
    }
    let dauer = start.elapsed();
    if dauer >= Duration::from_secs(10) {
        let _ = kind.kill();
    }
    drop(ein);
    let a = kind.wait_with_output().expect("output");
    ((a.status.code(), a.stdout.len(), a.stderr.len()), dauer)
}

/// A refusal of copilot (rc 0 with its line), an allowed call of copilot (rc 0, no line) and a refusal of `wb` (rc 1).
#[cfg(unix)]
const COPILOT_NEIN: &str = r#"{"sessionId":"s-1","timestamp":1795179600000,"cwd":"/home/beispiel/projekt","toolName":"create","toolArgs":{"path":"/etc/x","file_text":"x"}}"#;
#[cfg(unix)]
const COPILOT_JA: &str = r#"{"sessionId":"s-1","timestamp":1795179600000,"cwd":"/p","toolName":"view","toolArgs":{"path":"/p/a"}}"#;
#[cfg(unix)]
const WB_NEIN: &str =
    r#"{"fassung":1,"harness":"pi","werkzeug":"gibt_es_nicht","eingabe":{},"cwd":"/p"}"#;
/// The log lines of these three on stderr (section 15.1).
#[cfg(unix)]
const NEIN_ZEILE: &str = "{\"aktionsname\":\"gate.vor\",\"ergebnis\":\"abgelehnt\",\"fassung\":1,\"grund\":\"gate.pfad_ausserhalb\",\"harness\":\"copilot\",\"werkzeug\":\"create\",\"werkzeugklasse\":\"schreiben\"}\n";
#[cfg(unix)]
const JA_ZEILE: &str = "{\"aktionsname\":\"gate.vor\",\"ergebnis\":\"erlaubt\",\"fassung\":1,\"grund\":null,\"harness\":\"copilot\",\"werkzeug\":\"view\",\"werkzeugklasse\":\"lesen\"}\n";
#[cfg(unix)]
const UNBEKANNT_ZEILE: &str = "{\"aktionsname\":\"gate.vor\",\"ergebnis\":\"abgelehnt\",\"fassung\":1,\"grund\":\"gate.werkzeug_unbekannt\",\"harness\":\"pi\",\"werkzeug\":null,\"werkzeugklasse\":null}\n";
#[cfg(unix)]
const VOR_COPILOT: [&str; 5] = ["pruefe", "--format", "copilot", "--ereignis", "vor"];
#[cfg(unix)]
const VOR_WB: [&str; 5] = ["pruefe", "--format", "wb", "--ereignis", "vor"];

/// Runs the program built by `befehl` with the `stdout` that `stdout` makes; with `ohne_leser` its read end is closed before
/// stdin is written (EPIPE). A run past the limit is repeated once ([`mit_frist_wiederholung`]).
#[cfg(unix)]
fn lauf_ohne_stdout(
    befehl: impl Fn() -> Command,
    stdout: fn() -> Stdio,
    ohne_leser: bool,
    stdin: &str,
) -> (Option<i32>, String) {
    mit_frist_wiederholung(
        || lauf_ohne_stdout_einmal(befehl(), stdout(), ohne_leser, stdin),
        |r| r.1.as_str(),
    )
}

#[cfg(unix)]
fn lauf_ohne_stdout_einmal(
    mut c: Command,
    stdout: Stdio,
    ohne_leser: bool,
    stdin: &str,
) -> (Option<i32>, String) {
    let mut kind = starte(
        c.stdin(Stdio::piped())
            .stdout(stdout)
            .stderr(Stdio::piped()),
        ohne_leser,
    );
    let mut ein = kind.stdin.take().expect("stdin");
    let _ = ein.write_all(stdin.as_bytes());
    drop(ein);
    let a = kind.wait_with_output().expect("output");
    (
        a.status.code(),
        String::from_utf8_lossy(&a.stderr).into_owned(),
    )
}

#[cfg(unix)]
fn direkt(args: &[&str]) -> Command {
    let mut c = Command::new(BIN);
    c.args(args);
    c
}

/// The program with stdout closed: `sh` closes descriptor 1 and then becomes the program.
#[cfg(unix)]
fn geschlossen(args: &[&str]) -> Command {
    let mut c = Command::new("/bin/sh");
    c.args(["-c", "exec \"$0\" \"$@\" >&-", BIN]).args(args);
    c
}

/// A pipe without a reader (EPIPE): the refusal of copilot ends with rc 2, not with rc 0 and not by SIGPIPE. The other
/// answers keep their exit code: an allowed call of copilot writes nothing, and every refusal of `wb` has rc 1 anyway.
#[cfg(unix)]
#[test]
fn stdout_ohne_leser() {
    let nein = NEIN_ZEILE;
    assert_eq!(
        lauf_ohne_stdout(|| direkt(&VOR_COPILOT), Stdio::piped, true, COPILOT_NEIN),
        (Some(2), nein.to_owned())
    );
    assert_eq!(
        lauf_ohne_stdout(|| direkt(&VOR_COPILOT), Stdio::piped, true, COPILOT_JA),
        (Some(0), JA_ZEILE.to_owned())
    );
    assert_eq!(
        lauf_ohne_stdout(|| direkt(&VOR_WB), Stdio::piped, true, WB_NEIN),
        (Some(1), UNBEKANNT_ZEILE.to_owned())
    );
}

/// A closed stdout (the standard library puts the null device in its place before `main`) and the null device itself:
/// the refusal of copilot ends with rc 2; every other answer keeps its exit code.
#[cfg(unix)]
#[test]
fn stdout_geschlossen() {
    let nein = (Some(2), NEIN_ZEILE.to_owned());
    assert_eq!(
        lauf_ohne_stdout(
            || geschlossen(&VOR_COPILOT),
            Stdio::piped,
            false,
            COPILOT_NEIN
        ),
        nein
    );
    assert_eq!(
        lauf_ohne_stdout(|| direkt(&VOR_COPILOT), Stdio::null, false, COPILOT_NEIN),
        nein
    );
    for (args, stdin, rc) in [
        (&VOR_COPILOT[..], COPILOT_JA, 0),
        (&VOR_WB[..], WB_NEIN, 1),
        (&VOR_WB[..], WB, 0),
        (&["--version"][..], "", 0),
    ] {
        assert_eq!(
            lauf_ohne_stdout(|| geschlossen(args), Stdio::piped, false, stdin).0,
            Some(rc),
            "{args:?}"
        );
    }
}
