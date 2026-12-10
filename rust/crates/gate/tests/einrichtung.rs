//! The derived cases of section 13a.4 against the built program: G-35 (the setup is the same on every stage with a run) and
//! G-40 (fixed targets, keys of the installation, never a writable place). Their case files hold the calls and the field
//! `ableitung`; `tests/faelle.rs` runs the same calls for the exit code and the rule of G-16. This file checks the rule itself,
//! from the output of the program, not against expected lines.
//!
//! G-50 binds the setup to the start: its field `bindung` holds per harness the options and the data targets, and the test of
//! `lauf` reads the same file. Here the output of the program must equal it.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde_json::Value;

fn ordner() -> PathBuf {
    std::env::var_os("GATE_FAELLE").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/gate/faelle"),
        PathBuf::from,
    )
}

fn programm() -> PathBuf {
    std::env::var_os("GATE_PROGRAMM").map_or_else(
        || PathBuf::from(env!("CARGO_BIN_EXE_wb-gate")),
        PathBuf::from,
    )
}

fn fall(name: &str) -> Value {
    let text =
        fs::read_to_string(ordner().join(format!("{name}.json"))).expect("case file is readable");
    serde_json::from_str(&text).expect("case file is JSON")
}

/// Each probe of the case with exit code 0: (harness, stage, the line as JSON).
fn zeilen(f: &Value) -> Vec<(String, String, Value)> {
    let mut aus = Vec::new();
    for p in f["proben"].as_array().expect("probes") {
        let aufruf: Vec<&str> = p["aufruf"]
            .as_array()
            .expect("call")
            .iter()
            .map(|a| a.as_str().expect("argument"))
            .collect();
        let o = Command::new(programm())
            .args(&aufruf)
            .stdin(Stdio::null())
            .output()
            .expect("program starts");
        if o.status.code() != Some(0) {
            assert_eq!(o.status.code(), Some(1), "{aufruf:?}");
            continue;
        }
        assert!(o.stderr.is_empty(), "{aufruf:?}");
        let v: Value = serde_json::from_slice(&o.stdout).expect("the line is JSON");
        let wert = |name: &str| -> String {
            let i = aufruf.iter().position(|a| *a == name).expect("option");
            aufruf[i + 1].to_owned()
        };
        aus.push((wert("--harness"), wert("--stufe"), v));
    }
    aus
}

/// G-35: per harness, the lines of all stages with a run are equal without the field `stufe`, and that field names the stage.
#[test]
fn g35_gleich_ohne_stufe() {
    let f = fall("g-35");
    let a = &f["ableitung"];
    assert_eq!(a["art"], "gleich_ohne_stufe");
    let mindestens =
        usize::try_from(a["mindestens_je_harness"].as_u64().expect("number")).expect("number");
    let mut je_harness: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for (harness, stufe, mut v) in zeilen(&f) {
        assert_eq!(v["harness"], harness.as_str());
        let o = v.as_object_mut().expect("object");
        assert_eq!(o.remove("stufe"), Some(Value::from(stufe)));
        je_harness.entry(harness).or_default().push(v);
    }
    assert_eq!(je_harness.len(), 3, "every harness has a stage with a run");
    for (harness, liste) in je_harness {
        assert!(liste.len() >= mindestens, "{harness}: {}", liste.len());
        assert!(liste.windows(2).all(|w| w[0] == w[1]), "{harness}");
    }
}

/// G-40: every target is a fixed target, no target lies below a writable place, every source and every `@` member of `argv`
/// is a key of the installation.
#[test]
fn g40_feste_ziele() {
    let f = fall("g-40");
    let a = &f["ableitung"];
    assert_eq!(a["art"], "feste_ziele");
    let texte = |feld: &str| -> Vec<String> {
        a[feld]
            .as_array()
            .expect("list")
            .iter()
            .map(|w| w.as_str().expect("text").to_owned())
            .collect()
    };
    let (ziele, schluessel, nie_unter) = (texte("ziele"), texte("schluessel"), texte("nie_unter"));
    let mut gesehen = 0;
    for (harness, stufe, v) in zeilen(&f) {
        let name = format!("{harness}/{stufe}");
        for d in v["daten"].as_array().expect("daten") {
            let ziel = d["ziel"].as_str().expect("ziel");
            assert!(ziele.iter().any(|z| z == ziel), "{name}: {ziel}");
            assert!(ziel.starts_with("/etc/"), "{name}: {ziel}");
            for n in &nie_unter {
                assert!(!ziel.starts_with(n.as_str()), "{name}: {ziel}");
            }
            let quelle = d["quelle"].as_str().expect("quelle");
            assert!(schluessel.iter().any(|s| s == quelle), "{name}: {quelle}");
            gesehen += 1;
        }
        for feld in ["argv", "argv_mit_recall"] {
            for arg in v[feld].as_array().expect(feld) {
                let arg = arg.as_str().expect("argument");
                if arg.starts_with('@') {
                    assert!(schluessel.iter().any(|s| s == arg), "{name}: {arg}");
                    gesehen += 1;
                }
            }
        }
    }
    assert!(gesehen > 0, "the case checked no target and no key");
}

/// G-50: for every harness the options with and without the recall shell and the data files of the line equal the field
/// `bindung` of the case, and every harness of the setup has its entry there.
#[test]
fn g50_bindung() {
    let f = fall("g-50");
    let b = &f["bindung"];
    assert_eq!(b["art"], "startoptionen_und_datenziele");
    let soll = b["harness"].as_object().expect("harnesses");
    let mut gesehen = BTreeMap::new();
    for (harness, stufe, v) in zeilen(&f) {
        let s = &soll[harness.as_str()];
        for feld in ["argv", "argv_mit_recall", "daten"] {
            assert_eq!(v[feld], s[feld], "{harness}/{stufe}: {feld}");
        }
        gesehen.insert(harness, stufe);
    }
    let alle: Vec<&String> = gesehen.keys().collect();
    let mut auch: Vec<&String> = soll.keys().collect();
    auch.sort();
    assert_eq!(alle, auch, "every harness of the case has a probe that ran");
    assert_eq!(gesehen.len(), 3);
}
