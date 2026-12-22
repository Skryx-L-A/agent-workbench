//! Case tests: every file under `rust/spec/schreibtor/sichtbar/faelle/` goes through the library function `json::lauf` and,
//! as a second run, to the program `schreibtor` on stdin. Exit code and parsed JSON are compared with
//! `sichtbar/erwartet/<name>.json`, as the outside runner `aussen_laeufer.py` does. At exit 2 stdout must be empty and
//! stderr must hold exactly one line. The cases and expectations are the contract's; this test does not change them.
//! All data are invented.
#![allow(
    clippy::naive_bytecount,
    reason = "test helpers favour short, explicit code"
)]

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use schreibtor::json::lauf;
use serde_json::Value;

const PROGRAMM: &str = env!("CARGO_BIN_EXE_schreibtor");

fn sichtbar() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/schreibtor/sichtbar")
}

/// The names of all cases, sorted.
fn namen() -> Vec<String> {
    let mut namen: Vec<String> = fs::read_dir(sichtbar().join("faelle"))
        .expect("the case folder exists")
        .map(|e| {
            let name = e.expect("an entry").file_name();
            name.to_string_lossy()
                .strip_suffix(".json")
                .expect("a case file ends with .json")
                .to_owned()
        })
        .collect();
    namen.sort();
    namen
}

fn fall(name: &str) -> Vec<u8> {
    fs::read(sichtbar().join("faelle").join(format!("{name}.json"))).expect("the case exists")
}

fn erwartet(name: &str) -> Value {
    let text = fs::read(sichtbar().join("erwartet").join(format!("{name}.json")))
        .expect("the expectation exists");
    serde_json::from_slice(&text).expect("the expectation is JSON")
}

struct Lauf {
    code: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

fn starten(stdin: &[u8]) -> Lauf {
    let mut kind = Command::new(PROGRAMM)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("program starts");
    let mut eingang = kind.stdin.take().expect("stdin is piped");
    let daten = stdin.to_vec();
    // The input is written from a thread: a program that exits before it has read everything must not block the test.
    let schreiber = std::thread::spawn(move || {
        let _ = eingang.write_all(&daten);
    });
    let aus = kind.wait_with_output().expect("program ends");
    schreiber.join().expect("writer ends");
    Lauf {
        code: aus.status.code(),
        stdout: aus.stdout,
        stderr: aus.stderr,
    }
}

#[test]
fn der_satz_ist_vollstaendig() {
    let namen = namen();
    assert_eq!(namen.len(), 60, "cases: {namen:?}");
    let gueltig: Vec<&String> = namen.iter().filter(|n| !n.starts_with("u-")).collect();
    assert_eq!(gueltig.len(), 37);
    let anfragen: usize = gueltig
        .iter()
        .map(|n| {
            erwartet(n)["ausgabe"]["antworten"]
                .as_array()
                .expect("answers are a list")
                .len()
        })
        .sum();
    assert_eq!(anfragen, 215); // two new answers of `s2-mensch-senkt-bestand` (addendum of 18.12.2026; before: 213)
    for n in &namen {
        let exit = erwartet(n)["exit"].as_i64().expect("exit is a number");
        assert_eq!(exit, if n.starts_with("u-") { 2 } else { 0 }, "{n}");
    }
}

#[test]
fn die_bibliothek_besteht_jeden_fall() {
    for name in namen() {
        let soll = erwartet(&name);
        let ist = lauf(&fall(&name));
        match soll["exit"].as_i64() {
            Some(0) => {
                let ist = ist.unwrap_or_else(|e| panic!("{name}: refused with {e:?}"));
                assert_eq!(ist, soll["ausgabe"], "{name}");
            }
            Some(2) => {
                let Err(text) = ist else {
                    panic!("{name}: must be refused");
                };
                assert!(!text.is_empty() && !text.contains('\n'), "{name}: {text:?}");
            }
            other => panic!("{name}: exit {other:?} in the expectation"),
        }
    }
}

#[test]
fn das_programm_besteht_jeden_fall() {
    for name in namen() {
        let soll = erwartet(&name);
        let l = starten(&fall(&name));
        match soll["exit"].as_i64() {
            Some(0) => {
                assert_eq!(l.code, Some(0), "{name}");
                assert!(l.stderr.is_empty(), "{name}: stderr is not empty");
                let ist: Value = serde_json::from_slice(&l.stdout).expect("stdout is JSON");
                assert_eq!(ist, soll["ausgabe"], "{name}");
            }
            Some(2) => {
                assert_eq!(l.code, Some(2), "{name}");
                assert!(l.stdout.is_empty(), "{name}: stdout is not empty");
                let zeilen = l.stderr.iter().filter(|b| **b == b'\n').count();
                assert!(
                    zeilen == 1 && l.stderr.ends_with(b"\n"),
                    "{name}: stderr is {:?}",
                    String::from_utf8_lossy(&l.stderr)
                );
            }
            other => panic!("{name}: exit {other:?} in the expectation"),
        }
    }
}

#[test]
fn das_programm_nimmt_keine_argumente() {
    let aus = Command::new(PROGRAMM)
        .arg("x")
        .stdin(Stdio::null())
        .output()
        .expect("program runs");
    assert_eq!(aus.status.code(), Some(2));
    assert_eq!(aus.stdout, [] as [u8; 0]);
    assert_eq!(aus.stderr.iter().filter(|b| **b == b'\n').count(), 1);
}

#[test]
fn das_programm_lehnt_zu_grosse_eingabe_ab() {
    let gross = vec![b' '; schreibtor::json::MAX_BYTES + 1];
    let l = starten(&gross);
    assert_eq!(l.code, Some(2));
    assert_eq!(l.stdout, [] as [u8; 0]);
    assert_eq!(l.stderr.iter().filter(|b| **b == b'\n').count(), 1);
}
