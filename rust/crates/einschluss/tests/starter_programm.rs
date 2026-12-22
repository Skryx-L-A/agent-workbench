//! The program `werkbank-einschluss` against a real Linux host with a real `bwrap` and the stand-in harness (feature
//! `attrappe`): the two calls, the refusal of every other call, one case for every refused input and for every check of
//! the crate, the environment, the fixed `bwrap` path, and that descriptor 3 does not reach the harness.
//!
//! Descriptor 3 is put in place by the shell (`3<&0`, `3<file`): safe Rust cannot map a descriptor onto a number.
#![cfg(all(feature = "attrappe", target_os = "linux"))]

mod gemeinsam;

use std::fmt::Write as _;
use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use einschluss::{Cloud, Verteilung, beschreibung_schreiben};
use gemeinsam::{Welt, git_aussen};

const STARTER: &str = env!("CARGO_BIN_EXE_werkbank-einschluss");
const FEST: &str = "lauf.einschluss_fehlt: Einschluss nicht verfuegbar\n";
/// The second line of a refusal with `FEST`: `lauf.einschluss_teil: <exit code> <word>`, the word of lower case letters
/// and hyphens only (the check that refused; never a path).
fn mit_teil(code: i32, wort: &str) -> String {
    format!("{FEST}lauf.einschluss_teil: {code} {wort}\n")
}

/// Whether `fehler` is `FEST` and the second line of the exit `code`, with any fixed word.
fn fest_mit_teil(fehler: &str, code: i32) -> bool {
    let Some(rest) = fehler.strip_prefix(FEST) else {
        return false;
    };
    let Some(wort) = rest
        .strip_prefix(&format!("lauf.einschluss_teil: {code} "))
        .and_then(|w| w.strip_suffix('\n'))
    else {
        return false;
    };
    !wort.is_empty() && wort.bytes().all(|b| b.is_ascii_lowercase() || b == b'-')
}

const FRIST: Duration = Duration::from_secs(60);

/// What stands on descriptor 3.
enum Fd3<'a> {
    /// Nothing: the descriptor is not open.
    Keine,
    /// A pipe that carries this text and ends.
    Text(&'a str),
    /// A pipe that carries these bytes and ends.
    Bytes(&'a [u8]),
    /// A pipe that carries these bytes and stays open for 8 seconds (the starter must give up at its limit).
    Offen(&'a [u8]),
    /// A regular file with this content (refused: the starter takes a pipe only).
    Datei(&'a str),
}

/// Runs the starter with `args`, the environment `env` (nothing else) and descriptor 3 as given. The shell puts the
/// descriptor in place (`3<&0` from a pipe on standard input, or `3<file`): safe Rust cannot map a descriptor onto a
/// number. Descriptor 5 is the lifeline (a named pipe this process holds open as a writer). Every wait has a limit.
fn starter(
    welt: &Welt,
    args: &[&str],
    fd3: &Fd3,
    env: &[(&str, &str)],
) -> (Option<i32>, String, String) {
    // this process is the parent of the starter: it holds the lifeline until the starter has ended
    let leine = gemeinsam::leine(&welt.wurzel);
    let _halter = gemeinsam::fifo_offen(&leine);
    let mut c = match fd3 {
        Fd3::Keine => {
            // descriptor 3 is closed explicitly: the test runner may have handed a descriptor of its own down
            let mut c = Command::new("/bin/sh");
            c.args(["-c", "l=$1; shift; exec \"$@\" 3<&- 5<\"$l\"", "sh"])
                .arg(&leine)
                .arg(STARTER)
                .args(args);
            c
        }
        Fd3::Text(_) | Fd3::Bytes(_) | Fd3::Offen(_) => {
            let mut c = Command::new("/bin/sh");
            c.args(["-c", "l=$1; shift; exec \"$@\" 3<&0 5<\"$l\"", "sh"])
                .arg(&leine)
                .arg(STARTER)
                .args(args);
            c
        }
        Fd3::Datei(text) => {
            let datei = welt.wurzel.join("eingabe.json");
            fs::write(&datei, text).expect("input file");
            let mut c = Command::new("/bin/sh");
            c.args([
                "-c",
                "f=$1; l=$2; shift 2; exec \"$@\" 3<\"$f\" 5<\"$l\"",
                "sh",
            ])
            .arg(&datei)
            .arg(&leine)
            .arg(STARTER)
            .args(args);
            c
        }
    };
    c.env_clear()
        .envs(env.iter().copied())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut kind = c.spawn().expect("starts");
    let mut eingang = kind.stdin.take().expect("stdin");
    let bytes: Vec<u8> = match fd3 {
        Fd3::Text(t) => t.as_bytes().to_vec(),
        Fd3::Bytes(b) | Fd3::Offen(b) => b.to_vec(),
        Fd3::Keine | Fd3::Datei(_) => Vec::new(),
    };
    // the writer ends with the pipe; it may fail when the starter stops reading at the limit
    let offen = matches!(fd3, Fd3::Offen(_));
    let schreiber = std::thread::spawn(move || {
        let _ = eingang.write_all(&bytes);
        if offen {
            std::thread::sleep(Duration::from_secs(8));
        }
    });
    let ende = Instant::now() + FRIST;
    let status = loop {
        if let Some(s) = kind.try_wait().expect("wait") {
            break s.code();
        }
        if Instant::now() > ende {
            let _ = kind.kill();
            let _ = kind.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    if !offen {
        schreiber.join().expect("writer");
    }
    let (mut aus, mut fehler) = (String::new(), String::new());
    if let Some(mut s) = kind.stdout.take() {
        let _ = s.read_to_string(&mut aus);
    }
    if let Some(mut s) = kind.stderr.take() {
        let _ = s.read_to_string(&mut fehler);
    }
    (status, aus, fehler)
}

const START: [&str; 3] = ["start", "--beschreibung-fd", "3"];

/// The description of the world with the probe of the stand-in as the program.
fn text_mit(welt: &Welt, probe: &[&str]) -> String {
    let mut b = welt.beschreibung();
    b.argv = vec![welt.attrappe_gast(), "harness".to_owned()];
    b.argv.extend(probe.iter().map(|p| (*p).to_owned()));
    beschreibung_schreiben(&b)
}

/// A refused start: no output on standard output, exactly the fixed line on standard error, the given exit code, and
/// no path of the throw-away world in the line.
fn abgelehnt(welt: &Welt, text: &str, code: i32, was: &str) {
    let (status, aus, fehler) = starter(welt, &START, &Fd3::Text(text), &[]);
    assert_eq!(status, Some(code), "{was}: stderr {fehler:?}");
    assert_eq!(aus, "", "{was}");
    assert!(
        fest_mit_teil(&fehler, code)
            || fehler == "lauf.ordner_fehlt: Arbeitsordner fehlt oder ist kein Ordner\n",
        "{was}: {fehler:?}"
    );
    assert!(!fehler.contains(&*welt.wurzel.to_string_lossy()), "{was}");
}

#[test]
fn selbsttest_runs_the_fixed_enclosure() {
    gemeinsam::userns_voraussetzung();
    let welt = Welt::neu();
    let (status, aus, fehler) = starter(&welt, &["selbsttest"], &Fd3::Keine, &[]);
    assert_eq!((status, aus.as_str(), fehler.as_str()), (Some(0), "", ""));
}

#[test]
fn every_foreign_call_ends_with_2_and_the_fixed_line() {
    let welt = Welt::neu();
    for args in [
        &[][..],
        &["roh"][..],
        &["roh", "--bind", "/", "/"][..],
        &["start"][..],
        &["start", "--bind", "/", "/"][..],
        &["start", "--beschreibung-fd", "4"][..],
        &["start", "--beschreibung-fd", "3", "extra"][..],
        &["selbsttest", "extra"][..],
        &["--help"][..],
    ] {
        let (status, aus, fehler) = starter(&welt, args, &Fd3::Text("{}"), &[]);
        assert_eq!(status, Some(2), "{args:?}");
        assert_eq!(aus, "", "{args:?}");
        assert_eq!(
            fehler, "werkbank-einschluss: Aufruf ungueltig\n",
            "{args:?}"
        );
    }
}

#[test]
fn start_runs_the_harness_inside_the_enclosure() {
    gemeinsam::userns_voraussetzung();
    let welt = Welt::neu();
    let (status, aus, fehler) = starter(
        &welt,
        &START,
        &Fd3::Text(&text_mit(&welt, &["kennung"])),
        &[],
    );
    assert_eq!(status, Some(0), "stderr {fehler:?}");
    assert!(
        aus.starts_with("kennung: OK einschluss-attrappe-marker-"),
        "{aus}"
    );
    assert_eq!(fehler, "");
}

#[test]
fn the_harness_gets_only_its_variables_whatever_the_caller_sets() {
    gemeinsam::userns_voraussetzung();
    let welt = Welt::neu();
    let (status, aus, _) = starter(
        &welt,
        &START,
        &Fd3::Text(&text_mit(&welt, &["umgebung"])),
        &[
            ("LD_PRELOAD", "/x.so"),
            ("DBUS_SESSION_BUS_ADDRESS", "unix:path=/run/user/1/bus"),
            ("HTTPS_PROXY", "http://127.0.0.1:1"),
            ("BWRAP", "/tmp/x"),
            ("WERKBANK_BESCHREIBUNG", "{}"),
        ],
    );
    assert_eq!(status, Some(0));
    assert_eq!(aus.trim(), "umgebung: OK HOME,LANG,PATH,PWD,TERM,TMPDIR");
}

#[test]
fn descriptor_3_holds_nothing_in_the_harness() {
    gemeinsam::userns_voraussetzung();
    // `bwrap` passes descriptor 3 on (measured): the starter takes a pipe only, and a pipe read to its end holds no text
    let welt = Welt::neu();
    let mut b = welt.beschreibung();
    b.programmordner.clear();
    b.argv = vec!["/usr/bin/cat".to_owned(), "/proc/self/fd/3".to_owned()];
    let (status, aus, fehler) =
        starter(&welt, &START, &Fd3::Text(&beschreibung_schreiben(&b)), &[]);
    assert_eq!((status, aus.as_str(), fehler.as_str()), (Some(0), "", ""));
}

/// What stands on descriptor 8, the channel of the mark ([`einschluss::MARKE_FD`]).
enum Fd8 {
    /// Nothing.
    Keine,
    /// `/dev/null`, no pipe.
    Datei,
    /// A copy of the standard error of the starter (`8>&2`): a pipe, but its write end.
    Fehlerausgabe,
    /// A pipe that carries these 32 bytes and ends.
    Rohr(&'static str),
}

/// Runs the starter with `start` and `text` on descriptor 3, the lifeline on 5 and descriptor 8 as given; the shell
/// puts them in place. The exit code, standard output and standard error.
fn start_mit_marke(welt: &Welt, text: &str, fd8: &Fd8) -> (Option<i32>, String, String) {
    let leine = gemeinsam::leine(&welt.wurzel);
    let _halter = gemeinsam::fifo_offen(&leine);
    let kanal = gemeinsam::fifo(&welt.wurzel.join("marke"));
    let umleitung = match fd8 {
        Fd8::Keine => "8<&-",
        Fd8::Datei => "8</dev/null",
        Fd8::Fehlerausgabe => "8>&2",
        Fd8::Rohr(_) => "8<\"$m\"",
    };
    let schreiber = match fd8 {
        Fd8::Rohr(marke) => {
            let kanal = kanal.clone();
            let bytes = marke.as_bytes().to_vec();
            // opening the named pipe for writing waits for the shell, which opens it for reading
            Some(std::thread::spawn(move || {
                let mut s = fs::OpenOptions::new()
                    .write(true)
                    .open(&kanal)
                    .expect("channel");
                s.write_all(&bytes).expect("value");
            }))
        }
        Fd8::Keine | Fd8::Datei | Fd8::Fehlerausgabe => None,
    };
    let mut kind = Command::new("/bin/sh")
        .args([
            "-c",
            &format!("l=$1; m=$2; shift 2; exec \"$@\" 3<&0 5<\"$l\" {umleitung}"),
            "sh",
        ])
        .arg(&leine)
        .arg(&kanal)
        .arg(STARTER)
        .args(START)
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("starts");
    let mut eingang = kind.stdin.take().expect("stdin");
    eingang.write_all(text.as_bytes()).expect("input");
    drop(eingang);
    let ende = Instant::now() + FRIST;
    let status = loop {
        if let Some(s) = kind.try_wait().expect("wait") {
            break s.code();
        }
        if Instant::now() > ende {
            let _ = kind.kill();
            let _ = kind.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    if let Some(s) = schreiber {
        s.join().expect("writer");
    }
    let (mut aus, mut fehler) = (String::new(), String::new());
    if let Some(mut s) = kind.stdout.take() {
        let _ = s.read_to_string(&mut aus);
    }
    if let Some(mut s) = kind.stderr.take() {
        let _ = s.read_to_string(&mut fehler);
    }
    (status, aus, fehler)
}

/// The channel of the mark (contract 1, addendum "Kanal der Marke", case K4): with `marke_vorlader` in the description
/// the starter takes only the read end of a pipe on descriptor 8 and refuses anything else, also a copy of its own
/// standard error, with 3 `marke-kein-rohr`; with a pipe the
/// harness gets the descriptor, `WB_GATE_KANAL=8` and the preloader in `NODE_OPTIONS`, and reads the 32 bytes. Without
/// the key the harness gets neither variable.
#[test]
fn the_channel_of_the_mark_must_be_a_pipe_on_descriptor_8() {
    gemeinsam::userns_voraussetzung();
    let welt = Welt::neu();
    let mut b = welt.beschreibung();
    b.harness = "pi".to_owned();
    b.programmordner.clear();
    b.argv = vec![
        "/usr/bin/sh".to_owned(),
        "-c".to_owned(),
        // reads the inherited descriptor itself: here the channel is a named pipe, and a new open of /proc/self/fd/8
        // would wait for a writer, but its only writer is closed
        "printf '%s|%s|' \"${WB_GATE_KANAL--}\" \"${NODE_OPTIONS--}\"; { /usr/bin/head -c 64 <&8; } 2>/dev/null; exit 0"
            .to_owned(),
    ];
    let ohne = beschreibung_schreiben(&b);
    b.marke_vorlader = Some("/usr/lib/werkbank/gate/pi/wb-gate-vorlader.cjs".into());
    let mit = beschreibung_schreiben(&b);
    let marke = "0123456789abcdef0123456789abcdef";
    for (fd8, was) in [
        (Fd8::Keine, "no descriptor 8"),
        (Fd8::Datei, "a file"),
        (Fd8::Fehlerausgabe, "the standard error of the starter"),
    ] {
        let (status, aus, fehler) = start_mit_marke(&welt, &mit, &fd8);
        assert_eq!(
            (status, aus.as_str(), fehler.as_str()),
            (Some(3), "", mit_teil(3, "marke-kein-rohr").as_str()),
            "{was}"
        );
    }
    let (status, aus, fehler) = start_mit_marke(&welt, &mit, &Fd8::Rohr(marke));
    assert_eq!(status, Some(0), "stderr {fehler:?}");
    assert_eq!(
        aus,
        format!("8|--require /usr/lib/werkbank/gate/pi/wb-gate-vorlader.cjs|{marke}")
    );
    let (status, aus, fehler) = start_mit_marke(&welt, &ohne, &Fd8::Keine);
    assert_eq!(
        (status, aus.as_str()),
        (Some(0), "-|-|"),
        "stderr {fehler:?}"
    );
}

/// Runs the starter with `start` and `text` on descriptor 3, and with the lifeline set up by the shell text `leine`
/// (its argument `$1` is the named pipe of the lifeline; this process holds no writer of it). Standard output and the
/// exit code.
fn start_mit_leine(welt: &Welt, text: &str, leine: &str) -> (Option<i32>, String) {
    let pfad = gemeinsam::leine(&welt.wurzel);
    let mut kind = Command::new("/bin/sh")
        .args([
            "-c",
            &format!("l=$1; shift; {leine}; exec \"$@\" 3<&0"),
            "sh",
        ])
        .arg(&pfad)
        .arg(STARTER)
        .args(START)
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("starts");
    let mut eingang = kind.stdin.take().expect("stdin");
    eingang.write_all(text.as_bytes()).expect("input");
    drop(eingang);
    let ende = Instant::now() + FRIST;
    let status = loop {
        if let Some(s) = kind.try_wait().expect("wait") {
            break s.code();
        }
        if Instant::now() > ende {
            let _ = kind.kill();
            let _ = kind.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let mut aus = String::new();
    if let Some(mut s) = kind.stdout.take() {
        let _ = s.read_to_string(&mut aus);
    }
    (status, aus)
}

#[test]
fn the_harness_starts_only_while_the_lifeline_lives_and_never_holds_it() {
    gemeinsam::userns_voraussetzung();
    let welt = Welt::neu();
    let mut b = welt.beschreibung();
    b.programmordner.clear();
    b.argv = vec![
        "/usr/bin/sh".to_owned(),
        "-c".to_owned(),
        "if [ -e /proc/self/fd/5 ]; then echo offen; else echo zu; fi".to_owned(),
    ];
    let text = beschreibung_schreiben(&b);
    // a living lifeline: the harness runs, and descriptor 5 is closed in it
    let (status, aus, fehler) = starter(&welt, &START, &Fd3::Text(&text), &[]);
    assert_eq!(
        (status, aus.as_str(), fehler.as_str()),
        (Some(0), "zu\n", "")
    );
    let abbruch = Some(einschluss::ANKER_ABBRUCH);
    // no descriptor 5: the harness never starts
    assert_eq!(
        start_mit_leine(&welt, &text, "exec 5<&-"),
        (abbruch, String::new())
    );
    // descriptor 5 is no pipe
    assert_eq!(
        start_mit_leine(&welt, &text, "exec 5</dev/null"),
        (abbruch, String::new())
    );
    // a lifeline without a writer (the starter is gone): end of file, the harness never starts
    assert_eq!(
        start_mit_leine(&welt, &text, "exec 6<>\"$l\"; exec 5<\"$l\"; exec 6>&-"),
        (abbruch, String::new())
    );
    // the counter probe of the last case: the same lifeline with the writer of the shell, which is the starter itself
    // after its `exec`
    assert_eq!(
        start_mit_leine(&welt, &text, "exec 6<>\"$l\"; exec 5<\"$l\""),
        (Some(0), "zu\n".to_owned())
    );
}

#[test]
fn bwrap_is_taken_from_the_fixed_path_never_from_a_search_path() {
    gemeinsam::userns_voraussetzung();
    let welt = Welt::neu();
    let falsch = welt.wurzel.join("falsch");
    fs::create_dir_all(&falsch).expect("folder");
    let marke = welt.wurzel.join("falsch-gerufen");
    let skript = falsch.join("bwrap");
    gemeinsam::skript_schreiben(
        &skript,
        &format!("#!/bin/sh\necho x > {}\nexit 0\n", marke.display()),
    );
    let pfad = falsch.to_string_lossy().into_owned();
    let env = [
        ("PATH", pfad.as_str()),
        ("BWRAP", skript.to_str().expect("text")),
    ];
    let (status, _, fehler) = starter(&welt, &["selbsttest"], &Fd3::Keine, &env);
    assert_eq!((status, fehler.as_str()), (Some(0), ""));
    let (status, aus, _) = starter(
        &welt,
        &START,
        &Fd3::Text(&text_mit(&welt, &["kennung"])),
        &env,
    );
    assert_eq!(status, Some(0));
    assert!(aus.starts_with("kennung: OK"), "{aus}");
    assert!(!marke.exists(), "the fake bwrap of the search path was run");
}

#[test]
fn the_input_cases_are_each_refused_with_3() {
    let welt = Welt::neu();
    let gut = text_mit(&welt, &["kennung"]);
    // the descriptor is not open
    let (status, aus, fehler) = starter(&welt, &START, &Fd3::Keine, &[]);
    assert_eq!(
        (status, aus.as_str(), fehler.as_str()),
        (Some(3), "", mit_teil(3, "eingabe-nicht-lesbar").as_str())
    );
    for (was, text) in [
        ("empty", String::new()),
        ("no JSON", "kein json".to_owned()),
        ("JSON of another type", "[]".to_owned()),
        ("unknown key", gut.replacen('{', "{\"extra\":1,", 1)),
        ("system as a key", gut.replacen('{', "{\"system\":{},", 1)),
        ("missing field", gut.replacen("\"harness\":", "\"zzz\":", 1)),
        ("wrong type", gut.replacen("\"heim\":\"", "\"heim\":[\"", 1)),
        ("text after the value", format!("{gut} x")),
        ("too big", format!("{gut}{}", " ".repeat(65_536))),
    ] {
        abgelehnt(&welt, &text, 3, was);
    }
}

#[test]
fn the_text_at_the_limit_is_read_and_one_byte_more_is_not() {
    let welt = Welt::neu();
    let gut = text_mit(&welt, &["kennung"]);
    let fuell = |n: usize| format!("{gut}{}", " ".repeat(n - gut.len()));
    let (status, aus, _) = starter(&welt, &START, &Fd3::Text(&fuell(65_536)), &[]);
    assert_eq!(status, Some(0));
    assert!(aus.starts_with("kennung: OK"), "{aus}");
    abgelehnt(&welt, &fuell(65_537), 3, "one byte over");
}

#[test]
fn a_file_or_a_longer_pipe_on_descriptor_3_is_refused() {
    let welt = Welt::neu();
    let gut = text_mit(&welt, &["kennung"]);
    // a regular file would stay open in the harness with its content: refused, though the text is valid
    let (status, aus, fehler) = starter(&welt, &START, &Fd3::Datei(&gut), &[]);
    assert_eq!(
        (status, aus.as_str(), fehler.as_str()),
        (Some(3), "", mit_teil(3, "eingabe-kein-rohr").as_str())
    );
    // a pipe that never ends within the limit: refused at the limit, the starter does not read it all
    let (status, _, fehler) = starter(&welt, &START, &Fd3::Bytes(&vec![b' '; 300_000]), &[]);
    assert_eq!(
        (status, fehler.as_str()),
        (Some(3), mit_teil(3, "eingabe-zu-gross").as_str())
    );
}

#[test]
fn a_pipe_that_never_ends_is_given_up_after_the_time_limit() {
    let welt = Welt::neu();
    let gut = text_mit(&welt, &["kennung"]);
    let start = Instant::now();
    let (status, aus, fehler) = starter(&welt, &START, &Fd3::Offen(gut.as_bytes()), &[]);
    assert_eq!(
        (status, aus.as_str(), fehler.as_str()),
        (Some(3), "", mit_teil(3, "eingabe-nicht-lesbar").as_str())
    );
    assert!(
        start.elapsed() < Duration::from_secs(8),
        "waited for the writer"
    );
}

#[test]
#[allow(clippy::too_many_lines)] // one world, one case per check
fn every_check_of_the_crate_is_run_by_the_starter() {
    gemeinsam::userns_voraussetzung();
    let welt = Welt::neu();
    let b = welt.beschreibung();
    let heim = welt.heim.to_string_lossy().into_owned();
    let mit = |f: &dyn Fn(&mut einschluss::Beschreibung)| {
        let mut c = b.clone();
        f(&mut c);
        beschreibung_schreiben(&c)
    };
    // form: relative program, a path with `..` or `//`, an empty program list
    for programm in ["h", "../h", "/usr/bin/../bin/true", "/usr//bin/true"] {
        abgelehnt(
            &welt,
            &mit(&|c| c.argv = vec![programm.to_owned()]),
            5,
            programm,
        );
    }
    abgelehnt(&welt, &mit(&|c| c.argv.clear()), 5, "no program");
    let w = welt.arbeit.to_string_lossy().into_owned();
    abgelehnt(
        &welt,
        &mit(&|c| c.arbeitsordner = format!("{w}/../arbeit").into()),
        5,
        "..",
    );
    abgelehnt(
        &welt,
        &mit(&|c| c.arbeitsordner = format!("{w}//x").into()),
        5,
        "//",
    );
    abgelehnt(
        &welt,
        &mit(&|c| c.arbeitsordner = "arbeit".into()),
        5,
        "relative folder",
    );
    // deny lists: a system path, the home, a secret segment, a login store
    abgelehnt(
        &welt,
        &mit(&|c| c.arbeitsordner = "/usr/lib".into()),
        5,
        "system path",
    );
    abgelehnt(
        &welt,
        &mit(&|c| c.arbeitsordner = c.heim.clone()),
        5,
        "home itself",
    );
    abgelehnt(
        &welt,
        &mit(&|c| c.arbeitsordner = format!("{heim}/.ssh").into()),
        5,
        "login store",
    );
    abgelehnt(
        &welt,
        &mit(&|c| c.programmordner = vec![format!("{heim}/.gnupg").into()]),
        5,
        "gnupg",
    );
    abgelehnt(
        &welt,
        &mit(&|c| c.arbeitsordner = format!("{w}/90-secrets").into()),
        5,
        "secret segment",
    );
    // overlaps: the working folder in a protected folder, the state folder in the working folder
    let vault = welt.vault.to_string_lossy().into_owned();
    abgelehnt(
        &welt,
        &mit(&|c| c.arbeitsordner = format!("{vault}/p").into()),
        5,
        "protected folder",
    );
    abgelehnt(
        &welt,
        &mit(&|c| c.zustand.host = format!("{w}/z").into()),
        5,
        "state in work",
    );
    // the program and the bundle of the cloud exit lie outside the writable folders
    let cloud = |programm: String, bundle: String| Cloud {
        weiterreicher: welt.such.socket.clone(),
        weiter_programm: programm.into(),
        bundle: bundle.into(),
        verteilung: Verteilung::Ubuntu,
    };
    let aussen = welt
        .programm
        .join("einschluss-attrappe")
        .to_string_lossy()
        .into_owned();
    abgelehnt(
        &welt,
        &mit(&|c| {
            c.harness = "copilot".to_owned();
            c.cloud = Some(cloud(format!("{w}/weiter"), aussen.clone()));
        }),
        5,
        "forwarder program in the working folder",
    );
    abgelehnt(
        &welt,
        &mit(&|c| {
            c.harness = "copilot".to_owned();
            c.cloud = Some(cloud(aussen.clone(), format!("{w}/bundle.pem")));
        }),
        5,
        "bundle in the working folder",
    );
    // the checks of the host: the working folder is missing; the state folder is not empty; a socket is no socket
    let (status, aus, fehler) = starter(
        &welt,
        &START,
        &Fd3::Text(&mit(&|c| {
            c.arbeitsordner = format!("{w}/gibt-es-nicht").into();
        })),
        &[],
    );
    assert_eq!(
        (status, aus.as_str(), fehler.as_str()),
        (
            Some(4),
            "",
            "lauf.ordner_fehlt: Arbeitsordner fehlt oder ist kein Ordner\n"
        )
    );
    fs::write(welt.zustand.join("rest"), "x").expect("file");
    abgelehnt(
        &welt,
        &text_mit(&welt, &["kennung"]),
        5,
        "state folder not empty",
    );
    fs::remove_file(welt.zustand.join("rest")).expect("remove");
    let datei = welt.wurzel.join("keine-buchse");
    fs::write(&datei, "x").expect("file");
    abgelehnt(
        &welt,
        &mit(&|c| c.such_socket = datei.clone()),
        5,
        "socket is a file",
    );
    // control: the unchanged description runs
    let (status, _, _) = starter(
        &welt,
        &START,
        &Fd3::Text(&text_mit(&welt, &["kennung"])),
        &[],
    );
    assert_eq!(status, Some(0));
}

#[test]
fn selbsttest_fails_where_the_enclosure_cannot_be_built() {
    gemeinsam::userns_voraussetzung();
    // inside an enclosure that forbids further user namespaces the inner `bwrap` cannot start: the self test must say so
    let welt = Welt::neu();
    let mut c = Command::new("/usr/bin/bwrap");
    c.args([
        "--unshare-user",
        "--disable-userns",
        "--ro-bind",
        "/usr",
        "/usr",
        "--symlink",
        "usr/lib",
        "/lib",
        "--symlink",
        "usr/lib64",
        "/lib64",
        "--symlink",
        "usr/bin",
        "/bin",
        "--proc",
        "/proc",
        "--dev",
        "/dev",
        "--ro-bind",
        STARTER,
        "/starter",
        "/starter",
        "selbsttest",
    ])
    .env_clear()
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
    let aus = c.output().expect("bwrap runs");
    let _ = &welt;
    let fehler = String::from_utf8_lossy(&aus.stderr).into_owned();
    let code = aus.status.code().unwrap_or(-1);
    assert!(fest_mit_teil(&fehler, code), "{:?}: {fehler:?}", aus.status);
    // 7 where the message names the namespace (Ubuntu), 8 for another failed test run (measured: 8 on Arch)
    assert!(matches!(aus.status.code(), Some(7 | 8)), "{:?}", aus.status);
}

const VORENTPACKEN: [&str; 3] = ["vorentpacken", "--beschreibung-fd", "3"];

/// The small enclosure of the world: the cache folder of the harness in the home, a script as the program that writes
/// into the cache place inside and into the rest of the home, and reports `--version`.
fn vorentpacken_welt(welt: &Welt) -> (einschluss::Vorentpacken, std::path::PathBuf) {
    let cache = welt.heim.join(".cache/werkbank/harness/copilot");
    fs::create_dir_all(&cache).expect("cache");
    fs::set_permissions(&cache, fs::Permissions::from_mode(0o700)).expect("mode");
    let skript = welt.programm.join("copilot-probe");
    gemeinsam::skript_schreiben(
        &skript,
        "#!/bin/sh\n[ \"$*\" = --version ] || exit 9\necho inhalt > \"$HOME/.cache/copilot/geschrieben\" || exit 7\necho rest > \"$HOME/rest\" || exit 8\nexit 0\n",
    );
    let v = einschluss::Vorentpacken {
        heim: welt.heim.clone(),
        cache: cache.clone(),
        programmordner: vec![welt.programm.clone()],
        programm: skript,
        path: "/usr/bin:/bin".to_owned(),
        system: einschluss::System::vom_host().expect("host"),
    };
    (v, cache)
}

#[test]
fn vorentpacken_runs_the_program_with_version_and_writes_only_the_cache_folder() {
    gemeinsam::userns_voraussetzung();
    let welt = Welt::neu();
    let (v, cache) = vorentpacken_welt(&welt);
    let text = einschluss::vorentpacken_schreiben(&v);
    let (status, aus, fehler) = starter(&welt, &VORENTPACKEN, &Fd3::Text(&text), &[]);
    assert_eq!(status, Some(0), "stderr {fehler:?}");
    assert_eq!((aus.as_str(), fehler.as_str()), ("", ""));
    assert_eq!(
        fs::read_to_string(cache.join("geschrieben"))
            .ok()
            .as_deref(),
        Some("inhalt\n")
    );
    assert!(
        !welt.heim.join("rest").exists(),
        "the rest of the home is a tmpfs"
    );
}

#[test]
fn vorentpacken_refuses_a_wrong_input_and_a_wrong_cache_folder() {
    let welt = Welt::neu();
    let (v, cache) = vorentpacken_welt(&welt);
    let text = einschluss::vorentpacken_schreiben(&v);
    // an unknown key: refused as input
    let mehr = text.replacen('{', "{\"argv\":[\"/bin/sh\"],", 1);
    let (status, _, fehler) = starter(&welt, &VORENTPACKEN, &Fd3::Text(&mehr), &[]);
    assert_eq!(
        (status, fehler.as_str()),
        (Some(3), mit_teil(3, "eingabe-ungueltig").as_str())
    );
    // a cache folder outside the home
    let mut aussen = v.clone();
    aussen.cache = welt.wurzel.join("werkbank/harness/copilot");
    let (status, _, fehler) = starter(
        &welt,
        &VORENTPACKEN,
        &Fd3::Text(&einschluss::vorentpacken_schreiben(&aussen)),
        &[],
    );
    assert_eq!(
        (status, fehler.as_str()),
        (Some(5), mit_teil(5, "verboten").as_str())
    );
    // the cache folder is a link
    let echt = welt.heim.join("echt");
    fs::rename(&cache, &echt).expect("move");
    std::os::unix::fs::symlink(&echt, &cache).expect("link");
    let (status, _, fehler) = starter(&welt, &VORENTPACKEN, &Fd3::Text(&text), &[]);
    assert_eq!(
        (status, fehler.as_str()),
        (Some(5), mit_teil(5, "quelle-unbrauchbar").as_str())
    );
    assert!(!echt.join("geschrieben").exists());
    // a file on descriptor 3
    let (status, _, fehler) = starter(&welt, &VORENTPACKEN, &Fd3::Datei(&text), &[]);
    assert_eq!(
        (status, fehler.as_str()),
        (Some(3), mit_teil(3, "eingabe-kein-rohr").as_str())
    );
    for args in [
        &["vorentpacken"][..],
        &["vorentpacken", "--beschreibung-fd", "4"][..],
        &["vorentpacken", "--beschreibung-fd", "3", "extra"][..],
    ] {
        let (status, _, fehler) = starter(&welt, args, &Fd3::Text(&text), &[]);
        assert_eq!(
            (status, fehler.as_str()),
            (Some(2), "werkbank-einschluss: Aufruf ungueltig\n"),
            "{args:?}"
        );
    }
}

/// A continued session of `pi` in a fresh state folder `zustand-<n>`, with the conversation folder `gespraech` and the
/// configuration file of the installation; the probe of the stand-in as the program.
fn fortsetzen_text(welt: &Welt, n: usize, probe: &[&str]) -> String {
    let mut b = welt.beschreibung();
    "pi".clone_into(&mut b.harness);
    ".pi".clone_into(&mut b.zustand.name);
    let zustand = welt.wurzel.join(format!("zustand-{n}"));
    fs::create_dir(&zustand).expect("state folder");
    fs::set_permissions(&zustand, fs::Permissions::from_mode(0o700)).expect("mode");
    b.zustand.host = zustand;
    b.zustand.gespraech = Some(welt.wurzel.join("gespraech"));
    b.zustand.fortsetzen = true;
    b.dateien = vec![einschluss::Datei {
        quelle: welt.wurzel.join("installation/models.json"),
        ziel: welt.heim.join(".pi/agent/models.json"),
    }];
    b.argv = vec![welt.attrappe_gast(), "harness".to_owned()];
    b.argv.extend(probe.iter().map(|p| (*p).to_owned()));
    beschreibung_schreiben(&b)
}

#[test]
fn a_setting_left_by_the_predecessor_has_no_effect_when_the_session_continues() {
    gemeinsam::userns_voraussetzung();
    let welt = Welt::neu();
    let ordner = |p: &std::path::Path| {
        fs::create_dir_all(p).expect("folder");
        fs::set_permissions(p, fs::Permissions::from_mode(0o700)).expect("mode");
    };
    let datei = |p: &std::path::Path, inhalt: &str| {
        fs::write(p, inhalt).expect("file");
        fs::set_permissions(p, fs::Permissions::from_mode(0o600)).expect("mode");
    };
    // the predecessor wrote its conversation and, as the whole state folder of an earlier layout would carry them, a
    // provider file and a settings file of its own
    let g = welt.wurzel.join("gespraech");
    ordner(&g.join("--projekt--"));
    datei(
        &g.join("--projekt--/verlauf.jsonl"),
        "GESPRAECH-DES-VORGAENGERS",
    );
    ordner(&g.join("agent"));
    datei(&g.join("agent/models.json"), "ABGELEGT-VOM-AGENTEN");
    datei(&g.join("settings.json"), "ABGELEGT-VOM-AGENTEN");
    ordner(&welt.wurzel.join("installation"));
    datei(
        &welt.wurzel.join("installation/models.json"),
        "AUS-DER-INSTALLATION",
    );
    let heim = welt.heim_text();
    let lauf = |n: usize, probe: &[&str]| {
        let (status, aus, fehler) = starter(
            &welt,
            &START,
            &Fd3::Text(&fortsetzen_text(&welt, n, probe)),
            &[],
        );
        assert_eq!(status, Some(0), "{probe:?}: stderr {fehler:?}");
        aus.trim().to_owned()
    };
    // the harness reads the file of the installation at the place of its setting
    let models = format!("{heim}/.pi/agent/models.json");
    assert_eq!(
        lauf(1, &["lesen", &models, "AUS-DER-INSTALLATION"]),
        "lesen: OK len=20 marker=1"
    );
    // read-only: the session cannot change it either
    assert!(
        lauf(2, &["schreiben", &models]).starts_with("schreiben: ERR"),
        "the file of the installation is read-only"
    );
    // nothing of the predecessor but the conversation: no settings file at the places the harness reads; `bin` is the
    // read-only mask of the programs of pi
    assert_eq!(
        lauf(3, &["liste", &format!("{heim}/.pi/agent")]),
        "liste: OK bin,models.json,sessions"
    );
    assert_eq!(
        lauf(4, &["liste", &format!("{heim}/.pi")]),
        "liste: OK agent"
    );
    // the conversation is there, at its place, and writable
    assert_eq!(
        lauf(
            5,
            &[
                "lesen",
                &format!("{heim}/.pi/agent/sessions/--projekt--/verlauf.jsonl"),
                "GESPRAECH-DES-VORGAENGERS"
            ]
        ),
        "lesen: OK len=25 marker=1"
    );
    assert_eq!(
        lauf(
            6,
            &[
                "schreiben",
                &format!("{heim}/.pi/agent/sessions/--projekt--/verlauf.jsonl")
            ]
        ),
        "schreiben: OK"
    );
    assert_eq!(
        fs::read_to_string(g.join("--projekt--/verlauf.jsonl")).expect("conversation"),
        "GESPRAECH-DES-VORGAENGERSx"
    );
    // what the predecessor left stays where it was, without effect
    assert_eq!(
        fs::read_to_string(g.join("settings.json")).expect("file"),
        "ABGELEGT-VOM-AGENTEN"
    );
}

/// The folders above the files of `pi` are mount points in the real enclosure: the agent can rename neither `.pi/agent`
/// nor `.pi` nor the file of the installation (`EBUSY`), so no folder of its own takes their place.
#[test]
fn the_agent_cannot_rename_the_folders_above_the_files_of_pi() {
    gemeinsam::userns_voraussetzung();
    let welt = Welt::neu();
    for (p, modus) in [
        (welt.wurzel.join("gespraech"), 0o700),
        (welt.wurzel.join("installation"), 0o700),
    ] {
        fs::create_dir_all(&p).expect("folder");
        fs::set_permissions(&p, fs::Permissions::from_mode(modus)).expect("mode");
    }
    let models = welt.wurzel.join("installation/models.json");
    fs::write(&models, "AUS-DER-INSTALLATION").expect("file");
    fs::set_permissions(&models, fs::Permissions::from_mode(0o600)).expect("mode");
    let heim = welt.heim_text();
    for (n, von) in [(1, ".pi/agent"), (2, ".pi"), (3, ".pi/agent/models.json")] {
        let von = format!("{heim}/{von}");
        let nach = format!("{von}-alt");
        let (status, aus, fehler) = starter(
            &welt,
            &START,
            &Fd3::Text(&fortsetzen_text(&welt, n, &["umbenennen", &von, &nach])),
            &[],
        );
        assert_eq!(status, Some(0), "stderr {fehler:?}");
        assert_eq!(aus.trim(), "umbenennen: ERR EBUSY", "{von}");
    }
}

/// A tool folder of the person below the home (option (b) of the chain): the folder above it is a tmpfs of its own and the
/// folder itself a read-only mount, so the agent can rename neither of them and put its own programs at the place.
#[test]
fn the_agent_cannot_rename_the_folders_above_a_tool_folder_below_the_home() {
    gemeinsam::userns_voraussetzung();
    let welt = Welt::neu();
    let werkzeug = welt.heim.join(".local/bin");
    fs::create_dir_all(&werkzeug).expect("tool folder");
    let heim = welt.heim_text();
    for (n, von) in [(1, ".local"), (2, ".local/bin")] {
        let mut b = welt.beschreibung();
        b.programmordner.push(werkzeug.clone());
        let zustand = welt.wurzel.join(format!("zustand-{n}"));
        fs::create_dir(&zustand).expect("state folder");
        fs::set_permissions(&zustand, fs::Permissions::from_mode(0o700)).expect("mode");
        b.zustand.host = zustand;
        let von = format!("{heim}/{von}");
        let nach = format!("{von}-alt");
        b.argv = vec![
            welt.attrappe_gast(),
            "harness".to_owned(),
            "umbenennen".to_owned(),
            von.clone(),
            nach,
        ];
        let (status, aus, fehler) =
            starter(&welt, &START, &Fd3::Text(&beschreibung_schreiben(&b)), &[]);
        assert_eq!(status, Some(0), "stderr {fehler:?}");
        assert_eq!(aus.trim(), "umbenennen: ERR EBUSY", "{von}");
    }
}

// --- uid 0 for copilot, the data files and the read-only end (decision of the orchestrator, 04.12.2026) ---

const POLICY: &str = "/etc/github-copilot/policy.d/wb-gate.json";

/// A data file of the installation outside every folder of the session: mode 0644, owned by the user of the test.
fn installation(welt: &Welt, name: &str, inhalt: &str) -> std::path::PathBuf {
    let ordner = welt.wurzel.join("installation");
    fs::create_dir_all(&ordner).expect("folder");
    let p = ordner.join(name);
    fs::write(&p, inhalt).expect("file");
    fs::set_permissions(&p, fs::Permissions::from_mode(0o644)).expect("mode");
    p
}

/// A start with `harness`, its state folder, the data files `daten` and the program `/usr/bin/sh -c <skript>`.
fn sh_start(
    welt: &Welt,
    harness: &str,
    daten: Vec<einschluss::Daten>,
    skript: &str,
) -> (Option<i32>, String, String) {
    let mut b = welt.beschreibung();
    harness.clone_into(&mut b.harness);
    match harness {
        "copilot" => ".copilot",
        "opencode" => einschluss::OPENCODE_ZUSTAND,
        _ => ".zustand",
    }
    .clone_into(&mut b.zustand.name);
    // the run of opencode with the shell of the gate has its lock file, as "Lauf starten" writes it (0600, outside)
    if daten
        .iter()
        .any(|d| d.ziel == std::path::Path::new(einschluss::OPENCODE_KONFIG_ZIEL))
    {
        let sperre = welt.wurzel.join("sperre").join("package-lock.json");
        fs::create_dir_all(sperre.parent().expect("folder")).expect("folder");
        fs::write(&sperre, einschluss::OPENCODE_SPERRE_INHALT).expect("write");
        fs::set_permissions(&sperre, fs::Permissions::from_mode(0o600)).expect("mode");
        b.dateien.push(einschluss::Datei {
            quelle: sperre,
            ziel: b.heim.join(einschluss::OPENCODE_SPERRE),
        });
    }
    b.daten = daten;
    b.argv = vec!["/usr/bin/sh".to_owned(), "-c".to_owned(), skript.to_owned()];
    starter(welt, &START, &Fd3::Text(&beschreibung_schreiben(&b)), &[])
}

/// The lines of `aus` that start with `name`.
fn zeile<'a>(aus: &'a str, name: &str) -> Vec<&'a str> {
    aus.lines().filter(|z| z.starts_with(name)).collect()
}

#[test]
fn copilot_runs_as_uid_0_without_any_capability_and_its_policy_comes_from_a_descriptor() {
    gemeinsam::userns_voraussetzung();
    let welt = Welt::neu();
    let quelle = installation(&welt, "copilot.json", "{\"version\": 1}\n");
    let skript = format!(
        "grep -E '^(Uid|Gid|CapInh|CapPrm|CapEff|CapBnd|CapAmb|NoNewPrivs):' /proc/self/status; \
         stat -c 'policy %u:%g %a' {POLICY}; cat {POLICY}; \
         [ -e /proc/self/fd/6 ] && echo 'fd6 ja' || echo 'fd6 nein'; \
         /usr/bin/unshare -U /usr/bin/true 2>/dev/null && echo 'userns ja' || echo 'userns nein'; \
         for z in {POLICY} /etc/github-copilot/policy.d/zweit.json /etc/github-copilot/managed-settings.json; do \
           (: > \"$z\") 2>/dev/null && echo \"schreibt $z\" || echo \"schreibt nicht $z\"; done; \
         chmod 0666 {POLICY} 2>/dev/null && echo 'chmod ja' || echo 'chmod nein'; \
         rm -f {POLICY} 2>/dev/null && echo 'rm ja' || echo 'rm nein'"
    );
    let daten = vec![einschluss::Daten {
        quelle: quelle.clone(),
        ziel: std::path::PathBuf::from(POLICY),
    }];
    let (status, aus, fehler) = sh_start(&welt, "copilot", daten, &skript);
    assert_eq!((status, fehler.as_str()), (Some(0), ""), "{aus}");
    for (name, soll) in [
        ("Uid:", "Uid:\t0\t0\t0\t0"),
        ("Gid:", "Gid:\t0\t0\t0\t0"),
        ("CapInh:", "CapInh:\t0000000000000000"),
        ("CapPrm:", "CapPrm:\t0000000000000000"),
        ("CapEff:", "CapEff:\t0000000000000000"),
        ("CapBnd:", "CapBnd:\t0000000000000000"),
        ("CapAmb:", "CapAmb:\t0000000000000000"),
        ("NoNewPrivs:", "NoNewPrivs:\t1"),
    ] {
        assert_eq!(zeile(&aus, name), [soll], "{aus}");
    }
    // owned by uid 0 inside, mode 0644, the content of the installation, and no descriptor of it left in the harness
    assert_eq!(zeile(&aus, "policy "), ["policy 0:0 644"], "{aus}");
    assert!(aus.contains("{\"version\": 1}\n"), "{aus}");
    assert_eq!(zeile(&aus, "fd6 "), ["fd6 nein"], "{aus}");
    assert_eq!(zeile(&aus, "userns "), ["userns nein"], "{aus}");
    assert_eq!(
        zeile(&aus, "schreibt "),
        [
            format!("schreibt nicht {POLICY}"),
            "schreibt nicht /etc/github-copilot/policy.d/zweit.json".to_owned(),
            "schreibt nicht /etc/github-copilot/managed-settings.json".to_owned(),
        ],
        "{aus}"
    );
    assert_eq!(zeile(&aus, "chmod "), ["chmod nein"], "{aus}");
    assert_eq!(zeile(&aus, "rm "), ["rm nein"], "{aus}");
    // the file of the installation is unchanged
    assert_eq!(
        fs::read_to_string(&quelle).expect("source"),
        "{\"version\": 1}\n"
    );
}

// --- the managed settings of copilot as its second data file (contract 1, "Konfigurationsorte von copilot") ---

#[test]
fn copilot_gets_its_managed_settings_read_only_beside_its_policy() {
    gemeinsam::userns_voraussetzung();
    let welt = Welt::neu();
    let policy = installation(&welt, "copilot.json", "{\"version\": 1}\n");
    let verwaltet = installation(
        &welt,
        "verwaltet.json",
        "{\"allowManagedHooksOnly\": true}\n",
    );
    let ziel = einschluss::COPILOT_VERWALTET_ZIEL;
    let skript = format!(
        "stat -c 'datei %n %u:%g %a' {POLICY} {ziel}; cat {ziel}; \
         [ -e /proc/self/fd/7 ] && echo 'fd7 ja' || echo 'fd7 nein'; \
         (: > {ziel}) 2>/dev/null && echo 'schreibt ja' || echo 'schreibt nein'; \
         chmod 0666 {ziel} 2>/dev/null && echo 'chmod ja' || echo 'chmod nein'; \
         rm -f {ziel} 2>/dev/null && echo 'rm ja' || echo 'rm nein'; \
         mv {ziel} {ziel}.alt 2>/dev/null && echo 'mv ja' || echo 'mv nein'"
    );
    let daten = vec![
        einschluss::Daten {
            quelle: policy,
            ziel: std::path::PathBuf::from(POLICY),
        },
        einschluss::Daten {
            quelle: verwaltet.clone(),
            ziel: std::path::PathBuf::from(ziel),
        },
    ];
    let (status, aus, fehler) = sh_start(&welt, "copilot", daten, &skript);
    assert_eq!((status, fehler.as_str()), (Some(0), ""), "{aus}");
    assert_eq!(
        zeile(&aus, "datei "),
        [
            format!("datei {POLICY} 0:0 644"),
            format!("datei {ziel} 0:0 644")
        ],
        "{aus}"
    );
    assert!(aus.contains("{\"allowManagedHooksOnly\": true}\n"), "{aus}");
    for (name, soll) in [
        ("fd7 ", "fd7 nein"),
        ("schreibt ", "schreibt nein"),
        ("chmod ", "chmod nein"),
        ("rm ", "rm nein"),
        ("mv ", "mv nein"),
    ] {
        assert_eq!(zeile(&aus, name), [soll], "{aus}");
    }
    assert_eq!(
        fs::read_to_string(&verwaltet).expect("source"),
        "{\"allowManagedHooksOnly\": true}\n"
    );
}

#[test]
fn a_file_of_the_host_root_stays_read_only_for_uid_0_inside() {
    gemeinsam::userns_voraussetzung();
    let welt = Welt::neu();
    // `/usr/bin/env` belongs to root on the host: inside it is a file of an unmapped user
    let skript = "f=/usr/bin/env; stat -c 'besitzer %u:%g' \"$f\"; head -c 1 \"$f\" >/dev/null && echo 'liest ja'; \
         (: >> \"$f\") 2>/dev/null && echo 'schreibt ja' || echo 'schreibt nein'; \
         chmod 0777 \"$f\" 2>/dev/null && echo 'chmod ja' || echo 'chmod nein'; \
         chown 0:0 \"$f\" 2>/dev/null && echo 'chown ja' || echo 'chown nein'; \
         cp \"$f\" /tmp/x && (rm -f \"$f\" 2>/dev/null && echo 'rm ja' || echo 'rm nein'); \
         mv \"$f\" /tmp/y 2>/dev/null && echo 'mv ja' || echo 'mv nein'";
    let (status, aus, fehler) = sh_start(&welt, "copilot", Vec::new(), skript);
    assert_eq!((status, fehler.as_str()), (Some(0), ""), "{aus}");
    assert_eq!(
        aus,
        "besitzer 65534:65534\nliest ja\nschreibt nein\nchmod nein\nchown nein\nrm nein\nmv nein\n"
    );
}

#[test]
fn a_setuid_file_raises_nothing_inside() {
    gemeinsam::userns_voraussetzung();
    let welt = Welt::neu();
    // a copy of `grep` of the own user with the setuid bit: inside it belongs to uid 0 in the profile of copilot
    let programm = welt.arbeit.join("grep-s");
    gemeinsam::kopie_ausfuehrbar(std::path::Path::new("/usr/bin/grep"), &programm);
    fs::set_permissions(&programm, fs::Permissions::from_mode(0o4755)).expect("setuid");
    let skript = format!(
        "stat -c 'modus %a %u' {p}; {p} -E '^(Uid|CapPrm|CapEff):' /proc/self/status",
        p = programm.display()
    );
    let eigen = {
        use std::os::unix::fs::MetadataExt;
        fs::metadata("/proc/self").expect("proc").uid().to_string()
    };
    // the working folder is mounted `nosuid` and `no_new_privs` is set: the bit raises nothing, not even to uid 0
    for (harness, uid) in [("copilot", "0".to_owned()), ("attrappe", eigen)] {
        // the run of copilot leaves the mount point of its folder of versions in the state folder; the precheck of the
        // next start wants it empty
        let _ = fs::remove_dir(welt.zustand.join("pkg"));
        let (status, aus, fehler) = sh_start(&welt, harness, Vec::new(), &skript);
        assert_eq!((status, fehler.as_str()), (Some(0), ""), "{harness}: {aus}");
        assert_eq!(
            aus,
            format!(
                "modus 4755 {uid}\nUid:\t{uid}\t{uid}\t{uid}\t{uid}\nCapPrm:\t0000000000000000\n\
                 CapEff:\t0000000000000000\n"
            ),
            "{harness}"
        );
    }
}

#[test]
fn only_the_home_tmp_the_working_and_the_state_folder_are_writable() {
    gemeinsam::userns_voraussetzung();
    let welt = Welt::neu();
    let heim = welt.heim_text();
    let arbeit = welt.arbeit.display().to_string();
    let orte = [
        ("/neu", false),
        ("/etc/neu", false),
        ("/etc/github-copilot/neu", false),
        ("/usr/neu", false),
        ("/run/neu", false),
        ("/run/user/neu", false),
        ("/run/brain/neu", false),
        ("/dev/neu", false),
        ("/dev/shm/neu", false),
        ("/tmp/neu", true),
        (&format!("{heim}/neu"), true),
        (&format!("{arbeit}/neu"), true),
        (&format!("{heim}/.zustand/neu"), true),
    ];
    let mut skript = String::new();
    let mut soll = String::new();
    for (z, ja) in &orte {
        let _ = write!(
            skript,
            "(mkdir -p \"$(dirname {z})\" && : > {z}) 2>/dev/null && echo 'ja {z}' || echo 'nein {z}'; "
        );
        let _ = writeln!(soll, "{} {z}", if *ja { "ja" } else { "nein" });
    }
    let (status, aus, fehler) = sh_start(&welt, "attrappe", Vec::new(), &skript);
    assert_eq!((status, fehler.as_str()), (Some(0), ""), "{aus}");
    assert_eq!(aus, soll);
}

/// The cache of opencode and its folder `opencode` are binds of the same folders of the state folder (contract 1, "Kette über
/// den Programmen von opencode"): the starter makes them in the empty state folder, the agent cannot rename either of them,
/// and what opencode writes there lies on the disk in the state folder.
#[test]
fn the_agent_cannot_rename_the_folders_above_the_programs_of_opencode() {
    gemeinsam::userns_voraussetzung();
    let welt = Welt::neu();
    let skript = "c=\"$HOME/.opencode-sitzung/cache\"; \
         for o in \"$c/opencode\" \"$c\"; do mv \"$o\" \"$o-alt\" 2>&1 | grep -c 'Device or resource busy'; done; \
         echo da > \"$c/opencode/marke\" && echo geschrieben";
    let (status, aus, fehler) = sh_start(&welt, "opencode", Vec::new(), skript);
    assert_eq!((status, fehler.as_str()), (Some(0), ""), "{aus}");
    assert_eq!(aus, "1\n1\ngeschrieben\n");
    assert_eq!(
        fs::read_to_string(welt.zustand.join("cache/opencode/marke"))
            .expect("the mark in the state folder"),
        "da\n"
    );
}

#[test]
fn opencode_with_its_configuration_runs_without_pure_and_with_the_switch_of_the_working_folder() {
    gemeinsam::userns_voraussetzung();
    let welt = Welt::neu();
    let quelle = installation(&welt, "opencode.json", "{\"plugin\": []}\n");
    let daten = vec![einschluss::Daten {
        quelle,
        ziel: std::path::PathBuf::from(einschluss::OPENCODE_KONFIG_ZIEL),
    }];
    let skript = "k=/etc/opencode/opencode.json; stat -c 'konfig %a' \"$k\" 2>/dev/null || echo 'konfig keine'; \
         cat \"$k\" 2>/dev/null; printenv | grep -E '^OPENCODE_(PURE|DISABLE_PROJECT_CONFIG)=' | sort; \
         d=\"$HOME/.opencode-sitzung/config/opencode\"; \
         stat -c 'module %a' \"$d/node_modules\" 2>/dev/null || echo 'module keine'; \
         [ -d \"$d/node_modules\" ] && ls -A \"$d/node_modules\" | wc -l; \
         cat \"$d/package-lock.json\" 2>/dev/null || echo 'sperre keine'; \
         mkdir -p \"$d\" 2>/dev/null; (: > \"$d/package-lock.json\") 2>/dev/null && echo 'sperre schreibbar' || echo 'sperre fest'";
    let (status, aus, fehler) = sh_start(&welt, "opencode", daten, skript);
    assert_eq!((status, fehler.as_str()), (Some(0), ""), "{aus}");
    assert_eq!(
        aus,
        format!(
            "konfig 644\n{{\"plugin\": []}}\nOPENCODE_DISABLE_PROJECT_CONFIG=1\nmodule 700\n0\n{}sperre fest\n",
            einschluss::OPENCODE_SPERRE_INHALT
        )
    );
    // without the shell of the gate: no configuration of the installation and `OPENCODE_PURE` stays, and the folder of the
    // configuration is read-only all the same, so opencode writes no lock file there either. A world of its own:
    // the start above leaves the mount points of node_modules and of the lock file in its state folder, and the starter
    // takes only an empty one for a new session
    let welt = Welt::neu();
    let (status, aus, fehler) = sh_start(&welt, "opencode", Vec::new(), skript);
    assert_eq!((status, fehler.as_str()), (Some(0), ""), "{aus}");
    assert_eq!(
        aus,
        "konfig keine\nOPENCODE_DISABLE_PROJECT_CONFIG=1\nOPENCODE_PURE=1\nmodule keine\nsperre keine\nsperre fest\n"
    );
}

#[test]
fn a_data_file_that_is_a_link_writable_for_others_or_missing_ends_the_start_with_5() {
    let welt = Welt::neu();
    let gut = installation(&welt, "gut.json", "{}");
    let link = welt.wurzel.join("installation").join("link.json");
    std::os::unix::fs::symlink(&gut, &link).expect("link");
    let schreibbar = installation(&welt, "schreibbar.json", "{}");
    fs::set_permissions(&schreibbar, fs::Permissions::from_mode(0o666)).expect("mode");
    for quelle in [
        link,
        schreibbar,
        welt.wurzel.join("installation").join("fehlt.json"),
    ] {
        let mut b = welt.beschreibung();
        b.harness = "copilot".to_owned();
        b.zustand.name = ".copilot".to_owned();
        b.daten = vec![einschluss::Daten {
            quelle: quelle.clone(),
            ziel: std::path::PathBuf::from(POLICY),
        }];
        let (status, aus, fehler) =
            starter(&welt, &START, &Fd3::Text(&beschreibung_schreiben(&b)), &[]);
        assert_eq!(status, Some(5), "{}: {fehler}", quelle.display());
        assert_eq!(aus, "");
        assert_eq!(
            fehler,
            mit_teil(5, "quelle-unbrauchbar"),
            "{}",
            quelle.display()
        );
    }
}

/// Contract 1, "Meldekanal des Gate", point 2 and 6: with the field `gate_socket` the socket stands at
/// `/run/brain/gate.sock` inside, and the agent can neither remove nor rename nor replace it; `meldung.sock` next to it on
/// the host is never visible. Without the field there is no `/run/brain/gate.sock`.
#[test]
fn the_socket_of_the_gate_stands_fixed_at_its_guest_path_and_only_with_the_field() {
    gemeinsam::userns_voraussetzung();
    let welt = Welt::neu();
    let dienst = welt.wurzel.join("dienst");
    fs::create_dir_all(&dienst).expect("folder");
    fs::set_permissions(&dienst, fs::Permissions::from_mode(0o700)).expect("mode");
    let gate = dienst.join("gate.sock");
    let meldung = dienst.join("meldung.sock");
    let _gate_hoerer = std::os::unix::net::UnixListener::bind(&gate).expect("gate.sock");
    let _meldung_hoerer = std::os::unix::net::UnixListener::bind(&meldung).expect("meldung.sock");
    let g = einschluss::GAST_GATE_SOCKET;
    let skript = format!(
        "test -S {g} && echo 'da'; \
         rm {g} 2>/dev/null && echo 'entfernt'; \
         mv {g} /run/brain/anders.sock 2>/dev/null && echo 'umbenannt'; \
         ln -sf /tmp/x {g} 2>/dev/null && echo 'ersetzt verweis'; \
         (: > {g}) 2>/dev/null && echo 'ersetzt datei'; \
         mv /tmp {g} 2>/dev/null && echo 'ersetzt ordner'; \
         test -S {g} && echo 'noch da'; \
         test -e /run/brain/anders.sock && echo 'anders da'; \
         test -e /run/brain/meldung.sock && echo 'meldung gast'; \
         test -e {m} && echo 'meldung host'; \
         test -e {d} && echo 'ordner host'; \
         ls -A /run/brain",
        m = meldung.display(),
        d = dienst.display(),
    );
    let lauf = |mit: bool| {
        let mut b = welt.beschreibung();
        b.zustand.name = ".zustand".to_owned();
        b.gate_socket = mit.then(|| gate.clone());
        b.argv = vec!["/usr/bin/sh".to_owned(), "-c".to_owned(), skript.clone()];
        starter(&welt, &START, &Fd3::Text(&beschreibung_schreiben(&b)), &[])
    };
    let (status, aus, fehler) = lauf(true);
    assert_eq!((status, fehler.as_str()), (Some(0), ""), "{aus}");
    assert_eq!(aus, "da\nnoch da\ngate.sock\nsuch.sock\n");
    let (status, aus, fehler) = lauf(false);
    assert_eq!((status, fehler.as_str()), (Some(0), ""), "{aus}");
    assert_eq!(aus, "such.sock\n");
    // the source is checked like that of the worker request: a file that is no socket ends the start with 5
    let keine = dienst.join("kein.sock");
    fs::write(&keine, "").expect("file");
    let mut b = welt.beschreibung();
    b.gate_socket = Some(keine);
    let (status, aus, fehler) =
        starter(&welt, &START, &Fd3::Text(&beschreibung_schreiben(&b)), &[]);
    assert_eq!((status, aus.as_str()), (Some(5), ""), "{fehler}");
    assert_eq!(fehler, mit_teil(5, "quelle-unbrauchbar"));
}

/// The starter with the repository of an agent made by real git (contract 1, "Eigener Git-Ordner des Agenten", point 5): it
/// starts the harness. `g-start2-git-verweis`: a git folder of the agent that is a link or a file ends with 5 before any
/// `bwrap`, and so do missing objects of the person; the starter never makes them.
#[test]
fn a_real_repository_of_the_agent_starts_and_a_broken_one_ends_with_5() {
    gemeinsam::userns_voraussetzung();
    let welt = Welt::neu();
    let g = welt.git_anlegen();
    let mut b = welt.beschreibung_git(&g);
    b.argv = vec![
        welt.attrappe_gast(),
        "harness".to_owned(),
        "kennung".to_owned(),
    ];
    let text = beschreibung_schreiben(&b);
    let laeuft = |was: &str| {
        let (status, aus, fehler) = starter(&welt, &START, &Fd3::Text(&text), &[]);
        assert_eq!(status, Some(0), "{was}: stderr {fehler:?}");
        assert!(
            aus.starts_with("kennung: OK einschluss-attrappe-marker-"),
            "{was}: {aus}"
        );
    };
    let abgewiesen = |was: &str| {
        let (status, aus, fehler) = starter(&welt, &START, &Fd3::Text(&text), &[]);
        assert_eq!(status, Some(5), "{was}: stderr {fehler:?}");
        assert_eq!(aus, "", "{was}");
        assert_eq!(fehler, mit_teil(5, "quelle-unbrauchbar"), "{was}");
    };
    laeuft("as laid out");
    let beiseite = welt.wurzel.join("beiseite");
    let agent = welt.arbeit.join(".git");
    fs::rename(&agent, &beiseite).expect("rename");
    std::os::unix::fs::symlink(&beiseite, &agent).expect("link");
    abgewiesen("git folder of the agent a link");
    fs::remove_file(&agent).expect("remove");
    fs::write(&agent, format!("gitdir: {}\n", beiseite.display())).expect("file");
    abgewiesen("git folder of the agent a file");
    fs::remove_file(&agent).expect("remove");
    fs::rename(&beiseite, &agent).expect("rename");
    let objekte = g.git.join("objects");
    fs::rename(&objekte, &beiseite).expect("rename");
    abgewiesen("objects of the person missing");
    assert!(!objekte.exists(), "the starter made the folder");
    fs::rename(&beiseite, &objekte).expect("rename");
    laeuft("restored");
    // the repository of the person below the home starts, the same one below a secret segment does not
    let mut mit = |ort: &str| {
        let person = b.heim.join(ort).join("person");
        fs::create_dir_all(b.heim.join(ort)).expect("folder");
        git_aussen(&welt.wurzel, &["init", "-q", &person.to_string_lossy()]);
        b.git.as_mut().expect("git").objekte = Some(person.join(".git/objects"));
        starter(&welt, &START, &Fd3::Text(&beschreibung_schreiben(&b)), &[])
    };
    let (status, aus, fehler) = mit("AI");
    assert_eq!(status, Some(0), "{fehler}");
    assert!(
        aus.starts_with("kennung: OK einschluss-attrappe-marker-"),
        "{aus}"
    );
    assert_eq!(
        mit("AI/.ssh"),
        (Some(5), String::new(), mit_teil(5, "verboten"))
    );
}
