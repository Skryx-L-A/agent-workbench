//! The cases of the push stage in the contract `rust/spec/export-tor` (section 13.2, cases `g-…` and every step of another case
//! that names a command): `gate::push::pruefe_befehl` over the command of each step against the expected code. The cases are
//! the source; this file holds no second list of expectations.
//!
//! `EXPORTTOR_FAELLE` may name the folder of the contract, for a run of the built test on another machine.

use std::fs;
use std::path::PathBuf;

use gate::push::pruefe_befehl;
use serde_json::Value;

fn spec() -> PathBuf {
    std::env::var_os("EXPORTTOR_FAELLE").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/export-tor"),
        PathBuf::from,
    )
}

fn lesen(pfad: &PathBuf) -> Value {
    let text = fs::read_to_string(pfad).unwrap_or_else(|x| panic!("{}: {x}", pfad.display()));
    serde_json::from_str(&text).unwrap_or_else(|x| panic!("{}: {x}", pfad.display()))
}

/// Every case of both folder pairs as `(name, case, expectation)`.
fn alle() -> Vec<(String, Value, Value)> {
    let mut aus = Vec::new();
    for (f, e) in [
        ("faelle", "erwartet"),
        ("faelle-ausstehend", "erwartet-ausstehend"),
    ] {
        let Ok(verz) = fs::read_dir(spec().join(f)) else {
            continue;
        };
        for d in verz.filter_map(Result::ok) {
            let name = d.file_name().to_string_lossy().into_owned();
            let Some(n) = name.strip_suffix(".json") else {
                continue;
            };
            aus.push((
                n.to_owned(),
                lesen(&spec().join(f).join(&name)),
                lesen(&spec().join(e).join(&name)),
            ));
        }
    }
    aus.sort_by(|a, b| a.0.cmp(&b.0));
    aus
}

#[test]
fn befehle_der_faelle() {
    let mut befehlsfaelle = Vec::new();
    let mut schritte = 0usize;
    let mut fehler = Vec::new();
    for (name, fall, erw) in alle() {
        let befehlsseite = fall["seite"] == "befehl";
        if befehlsseite {
            befehlsfaelle.push(name.clone());
        }
        let erwartet = erw["schritte"]
            .as_array()
            .expect("steps of the expectation");
        for schritt in fall["schritte"].as_array().expect("steps of the case") {
            let Some(befehl) = schritt["befehl"].as_str() else {
                continue;
            };
            let e = erwartet
                .iter()
                .find(|e| e["name"] == schritt["name"])
                .unwrap_or_else(|| panic!("{name}: no expectation for {}", schritt["name"]));
            let soll = if befehlsseite {
                &e["code"]
            } else {
                &e["gate_code"]
            };
            let ist = pruefe_befehl(befehl).map(gate::push::Code::name);
            schritte += 1;
            if soll.as_str() != ist {
                fehler.push(format!(
                    "{name}/{}: expected {soll}, got {ist:?}",
                    schritt["name"]
                ));
            }
        }
    }
    assert!(fehler.is_empty(), "{}", fehler.join("\n"));
    assert_eq!(
        befehlsfaelle,
        [
            "g-commit-no-verify",
            "g-erlaubt",
            "g-git-config-env",
            "g-hookpfad",
            "g-no-verify",
            "g-unklar"
        ]
    );
    assert!(schritte >= 39, "{schritte} steps");
}
