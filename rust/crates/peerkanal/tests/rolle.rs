//! The cases `rolle-*` of the contract of containment under macOS, version 2 (`rust/spec/macos-einschluss/fassung-2/faelle`
//! and `erwartet`, section 5.3): the pure check of a role program against the cdhash list, on any machine.

use std::fs;
use std::path::{Path, PathBuf};

use peerkanal::rolle::{Rollengrund, Rollenliste, Rollenmessung, pruefen};
use serde_json::Value;

fn spec() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/macos-einschluss/fassung-2")
}

fn lesen(pfad: &Path) -> Value {
    let text = fs::read_to_string(pfad).unwrap_or_else(|e| panic!("{}: {e}", pfad.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", pfad.display()))
}

fn text(v: &Value, feld: &str) -> String {
    v[feld]
        .as_str()
        .unwrap_or_else(|| panic!("{feld}: kein Text"))
        .to_owned()
}

/// The measurement of the case. `messbar: false` means: neither status nor cdhash could be read.
fn messung(m: &Value) -> Rollenmessung {
    let messbar = m["messbar"].as_bool().expect("messbar");
    let status = m["status"]
        .as_u64()
        .and_then(|s| u32::try_from(s).ok())
        .expect("status");
    Rollenmessung {
        status: messbar.then_some(status),
        cdhash: messbar.then(|| text(m, "cdhash")),
        sandbox: m["sandbox"].as_bool(),
        programm: m["programm"].as_str().map(str::to_owned),
        ordner_root: m["ordner_root"].as_bool(),
    }
}

fn liste(l: &Value) -> Rollenliste {
    l.as_object()
        .expect("liste")
        .iter()
        .map(|(rolle, c)| {
            let c = c
                .as_array()
                .expect("cdhashes")
                .iter()
                .map(|x| x.as_str().expect("cdhash").to_owned())
                .collect();
            (rolle.clone(), c)
        })
        .collect()
}

#[test]
fn jeder_rollenfall_hat_sein_ergebnis() {
    let mut namen: Vec<String> = fs::read_dir(spec().join("faelle"))
        .expect("faelle")
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| {
            n.starts_with("rolle-")
                && Path::new(n)
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("json"))
        })
        .collect();
    namen.sort();
    // 13 cases at the state of section 5.3 (decision of the orchestrator, 16.12.2026)
    assert!(namen.len() >= 13, "nur {} Rollenfälle", namen.len());
    for name in &namen {
        let fall = lesen(&spec().join("faelle").join(name));
        let erwartet = lesen(&spec().join("erwartet").join(name));
        assert_eq!(text(&fall, "form"), "rolle", "{name}");
        let ist = pruefen(
            &text(&fall, "rolle"),
            &messung(&fall["messung"]),
            &text(&fall, "programmordner"),
            &liste(&fall["liste"]),
        )
        .map_or_else(Rollengrund::als_str, |()| "erlaubt");
        assert_eq!(ist, text(&erwartet, "ergebnis"), "{name}");
    }
}
