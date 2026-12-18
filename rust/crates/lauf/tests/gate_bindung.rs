//! The binding of the start to case G-50 of contract `rust/spec/gate` (field `bindung`): the options that "Lauf starten" puts
//! after the program of each harness, with and without the recall shell, and the places of the data files of the gate. The
//! test of `gate` (`crates/gate/tests/einrichtung.rs`) compares the line of `wb-gate einrichtung` with the same field, so a
//! change on one side alone turns one of the two tests red. `lauf` and `gate` stay without a dependency on each other.

use std::fs;
use std::path::PathBuf;

use lauf::gate::{Gate, VORLAUF_OPTIONEN, argv_ergaenzen};
use serde_json::Value;

fn bindung() -> Value {
    let pfad = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/gate/faelle/g-50.json");
    let text = fs::read_to_string(&pfad).expect("case file is readable");
    let fall: Value = serde_json::from_str(&text).expect("case file is JSON");
    assert_eq!(fall["fall"], "G-50");
    assert_eq!(fall["bindung"]["art"], "startoptionen_und_datenziele");
    fall["bindung"].clone()
}

/// The texts of a list of the case.
fn texte(w: &Value) -> Vec<String> {
    w.as_array()
        .expect("list")
        .iter()
        .map(|t| t.as_str().expect("text").to_owned())
        .collect()
}

/// The paths of the installation replaced by the keys of the case.
fn platzhalter(gate: &Gate, argv: &[String]) -> Vec<String> {
    let huelle = gate.pi_huelle.to_string_lossy().into_owned();
    let recall = gate
        .pi_recall
        .as_ref()
        .expect("the installation names a recall shell")
        .to_string_lossy()
        .into_owned();
    argv.iter()
        .map(|a| {
            if *a == huelle {
                "@huelle_pi".to_owned()
            } else if *a == recall {
                "@recall_pi".to_owned()
            } else {
                a.clone()
            }
        })
        .collect()
}

/// The options after the program for `harness`, as the start puts them there.
fn optionen(gate: &Gate, harness: &str, recall: bool) -> Vec<String> {
    let mut argv = vec!["/programm".to_owned(), "--weiter".to_owned()];
    argv_ergaenzen(&mut argv, harness, gate, recall);
    assert_eq!(argv.first().map(String::as_str), Some("/programm"));
    assert_eq!(argv.last().map(String::as_str), Some("--weiter"));
    platzhalter(gate, &argv[1..argv.len() - 1])
}

#[test]
fn startoptionen_wie_g50() {
    let b = bindung();
    let gate = Gate::installation();
    let harnesses = b["harness"].as_object().expect("harnesses");
    assert_eq!(harnesses.len(), 3);
    for (harness, soll) in harnesses {
        assert_eq!(
            optionen(&gate, harness, false),
            texte(&soll["argv"]),
            "{harness}: argv"
        );
        assert_eq!(
            optionen(&gate, harness, true),
            texte(&soll["argv_mit_recall"]),
            "{harness}: argv_mit_recall"
        );
    }
    // The pre-run of pi takes the options without the recall shell.
    let vorlauf = gate.vorlauf_argv("/programm");
    let ende = vorlauf.len() - VORLAUF_OPTIONEN.len();
    assert_eq!(vorlauf[0], "/programm");
    assert_eq!(
        platzhalter(&gate, &vorlauf[1..ende]),
        texte(&b["harness"]["pi"]["argv"])
    );
    // Every key of an option is a placeholder of the case.
    let keys = texte(&b["platzhalter"]);
    for soll in harnesses.values() {
        for feld in ["argv", "argv_mit_recall"] {
            for a in texte(&soll[feld]).iter().filter(|a| a.starts_with('@')) {
                assert!(keys.contains(a), "{a}");
            }
        }
    }
}

#[test]
fn datenziele_wie_g50() {
    let b = bindung();
    let harnesses = b["harness"].as_object().expect("harnesses");
    let mut aus_fall: Vec<(String, String)> = Vec::new();
    for (harness, soll) in harnesses {
        for d in soll["daten"].as_array().expect("daten") {
            let ziel = d["ziel"].as_str().expect("ziel").to_owned();
            assert!(
                d["quelle"]
                    .as_str()
                    .is_some_and(|q| texte(&b["platzhalter"]).iter().any(|k| k == q)),
                "{harness}: {d}"
            );
            aus_fall.push((harness.clone(), ziel));
        }
    }
    // The managed settings of copilot and of claude are data files of the start, not of the gate: "Lauf starten" writes them
    // with the path of the search tool (ablauf, step 8). Every other place of the list is one of the gate.
    let start_eigen = [
        (
            einschluss::HARNESS_COPILOT,
            einschluss::COPILOT_VERWALTET_ZIEL,
        ),
        (
            einschluss::HARNESS_CLAUDE,
            einschluss::CLAUDE_VERWALTET_ZIEL,
        ),
    ];
    assert!(
        start_eigen
            .iter()
            .all(|o| einschluss::DATEN_ZIELE.contains(o))
    );
    let mut aus_einschluss: Vec<(String, String)> = einschluss::DATEN_ZIELE
        .iter()
        .filter(|ort| !start_eigen.contains(ort))
        .map(|(h, z)| ((*h).to_owned(), (*z).to_owned()))
        .collect();
    aus_fall.sort();
    aus_einschluss.sort();
    assert_eq!(aus_fall, aus_einschluss);
    // The places the start binds (ablauf, step 8) are those of the list.
    assert!(aus_fall.contains(&(
        "copilot".to_owned(),
        einschluss::COPILOT_POLICY_ZIEL.to_owned()
    )));
    assert!(aus_fall.contains(&(
        "opencode".to_owned(),
        einschluss::OPENCODE_KONFIG_ZIEL.to_owned()
    )));
}
