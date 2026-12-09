//! The cases R-1 to R-12 of the contract brain-hooks (`rust/spec/brain-hooks/faelle/`) against the built program, with a
//! stand-in of the search socket that records every request line. The case files are the source; this file holds no second list
//! of expectations.
//!
//! Each probe checks the exit code, stdout and stderr byte for byte, the request lines the stand-in received and the time where
//! the probe names one. For every probe the rule of R-11 holds as well: stderr holds no word of more than three characters of
//! the field `text` of the input. R-13 (the same under Windows) has no file and does not run here.

#![cfg(unix)]

mod gemeinsam;

use std::collections::BTreeSet;
use std::fs;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use gemeinsam::{StandIn, Wegwerf};
use serde_json::Value;

const PROGRAMM: &str = env!("CARGO_BIN_EXE_such-mcp");

/// The guard of a probe: a program that does not end by then fails the probe.
const WACHE: Duration = Duration::from_secs(20);

fn ordner() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/brain-hooks/faelle")
}

fn fall(name: &str) -> Value {
    let text = fs::read_to_string(ordner().join(format!("{name}.json"))).expect("case file");
    serde_json::from_str(&text).expect("case file is JSON")
}

fn eingabe(stdin: &Value) -> Vec<u8> {
    if let Some(t) = stdin.get("text") {
        return t.as_str().expect("text").as_bytes().to_vec();
    }
    if let Some(h) = stdin.get("hex") {
        let h = h.as_str().expect("hex");
        return (0..h.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&h[i..i + 2], 16).expect("hex"))
            .collect();
    }
    let vorne = stdin["vorne"].as_str().expect("vorne").as_bytes();
    let fuell = stdin["fuell"].as_str().expect("fuell").as_bytes();
    let hinten = stdin["hinten"].as_str().expect("hinten").as_bytes();
    let laenge = usize::try_from(stdin["laenge"].as_u64().expect("laenge")).expect("length");
    let mut b = vorne.to_vec();
    while b.len() + hinten.len() < laenge {
        b.extend_from_slice(fuell);
    }
    b.truncate(laenge - hinten.len());
    b.extend_from_slice(hinten);
    assert_eq!(b.len(), laenge);
    b
}

/// The stand-in of a probe: `null` starts none (the socket is missing).
fn attrappe(a: &Value, pfad: &std::path::Path) -> Option<StandIn> {
    if a.is_null() {
        return None;
    }
    if let Some(zeile) = a.get("antwort") {
        let zeile = format!("{}\n", zeile.as_str().expect("answer"));
        return Some(StandIn::start(pfad, move |_, mut strom| {
            let _ = strom.write_all(zeile.as_bytes());
        }));
    }
    Some(match a["art"].as_str().expect("art") {
        "stumm" => StandIn::start(pfad, |_, strom| {
            thread::sleep(Duration::from_secs(5));
            drop(strom);
        }),
        "schliesst" => StandIn::start(pfad, |_, strom| drop(strom)),
        andere => panic!("unknown stand-in {andere}"),
    })
}

struct Lauf {
    rc: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    dauer: Duration,
}

fn starten(aufruf: &[String], stdin: Vec<u8>) -> Lauf {
    let start = Instant::now();
    let mut kind = Command::new(PROGRAMM)
        .args(aufruf)
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("program starts");
    let mut ein = kind.stdin.take().expect("stdin");
    let (mut aus, mut fehler) = (
        kind.stdout.take().expect("stdout"),
        kind.stderr.take().expect("stderr"),
    );
    // The program may end before it read everything (too large, wrong call): a broken pipe is no fault of the probe.
    let schreiber = thread::spawn(move || {
        let _ = ein.write_all(&stdin);
    });
    let leser = thread::spawn(move || {
        let mut v = Vec::new();
        aus.read_to_end(&mut v).expect("stdout");
        v
    });
    let fehler_leser = thread::spawn(move || {
        let mut v = Vec::new();
        fehler.read_to_end(&mut v).expect("stderr");
        v
    });
    let status = loop {
        if let Some(s) = kind.try_wait().expect("wait") {
            break Some(s);
        }
        if start.elapsed() > WACHE {
            let _ = kind.kill();
            let _ = kind.wait();
            break None;
        }
        thread::sleep(Duration::from_millis(2));
    };
    let dauer = start.elapsed();
    schreiber.join().expect("writer");
    Lauf {
        rc: status.and_then(|s| s.code()),
        stdout: leser.join().expect("reader"),
        stderr: fehler_leser.join().expect("reader"),
        dauer,
    }
}

/// The rule of R-11: no word of more than three characters of `text` on stderr.
fn r11(name: &str, stdin: &[u8], stderr: &[u8]) {
    let Ok(Value::Object(o)) = serde_json::from_slice::<Value>(stdin) else {
        return;
    };
    let Some(text) = o.get("text").and_then(Value::as_str) else {
        return;
    };
    let fehler = String::from_utf8_lossy(stderr);
    for wort in text.split_whitespace().filter(|w| w.chars().count() > 3) {
        assert!(
            !fehler.contains(wort),
            "{name}: stderr holds a word of the text"
        );
    }
}

fn laufen(name: &str) -> usize {
    let f = fall(name);
    let mut gelaufen = 0;
    for p in f["proben"].as_array().expect("probes") {
        let pname = format!("{name}/{}", p["name"].as_str().expect("name"));
        let ort = Wegwerf::neu("hook");
        let pfad = ort.pfad("s.sock");
        let stand_in = attrappe(&p["attrappe"], &pfad);
        let aufruf: Vec<String> = p["aufruf"]
            .as_array()
            .expect("call")
            .iter()
            .map(|a| match a.as_str().expect("argument") {
                "{socket}" => pfad.to_string_lossy().into_owned(),
                a => a.to_owned(),
            })
            .collect();
        let stdin = eingabe(&p["stdin"]);
        let lauf = starten(&aufruf, stdin.clone());
        let e = &p["erwartet"];
        assert_eq!(lauf.rc.map(i64::from), e["rc"].as_i64(), "{pname}: rc");
        assert_eq!(
            String::from_utf8_lossy(&lauf.stdout),
            e["stdout"].as_str().expect("stdout"),
            "{pname}: stdout"
        );
        assert_eq!(
            String::from_utf8_lossy(&lauf.stderr),
            e["stderr"].as_str().expect("stderr"),
            "{pname}: stderr"
        );
        let erwartet: Vec<&str> = e["anfragen"]
            .as_array()
            .expect("requests")
            .iter()
            .map(|z| z.as_str().expect("request"))
            .collect();
        let empfangen = stand_in
            .as_ref()
            .map(StandIn::empfangen)
            .unwrap_or_default();
        assert_eq!(empfangen, erwartet, "{pname}: requests");
        if let Some(ms) = p.get("hoechstens_ms") {
            let ms = ms.as_u64().expect("ms");
            assert!(
                lauf.dauer <= Duration::from_millis(ms),
                "{pname}: {:?} > {ms} ms",
                lauf.dauer
            );
        }
        r11(&pname, &stdin, &lauf.stderr);
        gelaufen += 1;
    }
    gelaufen
}

macro_rules! faelle {
    ($($test:ident => $name:literal,)*) => {
        $(
            #[test]
            fn $test() {
                assert!(laufen($name) > 0, "{} ran no probe", $name);
            }
        )*

        /// Every case file is run by a test above: a new case file cannot stay unseen.
        #[test]
        fn jeder_fall_hat_einen_test() {
            let hier: BTreeSet<&str> = [$($name),*].into_iter().collect();
            for e in fs::read_dir(ordner()).expect("case folder") {
                let p = e.expect("entry").path();
                let name = p.file_stem().expect("name").to_string_lossy().into_owned();
                assert!(hier.contains(name.as_str()), "{name} has no test");
            }
        }
    };
}

faelle! {
    r01_zwei_treffer => "r-01",
    r02_schwelle_und_marge => "r-02",
    r03_ohne_cosine => "r-03",
    r04_gesperrt => "r-04",
    r05_socket_frist_antwort => "r-05",
    r06_ungueltige_eingabe => "r-06",
    r07_groesse => "r-07",
    r08_frage_kuerzen => "r-08",
    r09_leere_frage => "r-09",
    r10_steuerzeichen_und_laenge => "r-10",
    r11_kein_freitext => "r-11",
    r12_aufruf => "r-12",
}
