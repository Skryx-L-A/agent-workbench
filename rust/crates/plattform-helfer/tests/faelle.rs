//! The cases of the form `helfer` of the contract `rust/spec/windows-einschluss/` as tests.
//!
//! Stages 2 to 5 need only the line and are checked here against the expected answer. The other cases rest, each named in
//! [`RUHEND`]: stage 1 (the caller) and the well-formed lines whose answer depends on the state (stages 6 and 7, `OK …`);
//! of a well-formed line only this holds here: it passes the stages 2 to 5.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use plattform_helfer::zeile::{Ergebnis, pruefen};
use serde_json::Value;

/// The resting cases and what they wait for.
const RUHEND: &[(&str, &str)] = &[
    ("helfer-aufrufer-agent", "Stufe 1"),
    ("helfer-aufrufer-person", "Stufe 1"),
    ("helfer-aufrufer-pruefung", "Stufe 1"),
    ("helfer-entferne-fehlt", "Lage"),
    ("helfer-entferne", "Lage"),
    ("helfer-ohne-sperre", "Stufe 6"),
    ("helfer-setze-wiederholt", "Lage"),
    ("helfer-setze", "Lage"),
];

fn ordner() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/windows-einschluss")
}

fn json(pfad: &PathBuf) -> Value {
    let text = std::fs::read_to_string(pfad).expect("Datei");
    serde_json::from_str(&text).expect("JSON")
}

/// Standard base64 with padding (the field `b64` of a case).
fn b64(s: &str) -> Vec<u8> {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut aus = Vec::new();
    let (mut puffer, mut bits) = (0_u32, 0);
    for c in s.bytes().filter(|c| *c != b'=') {
        let i = A.iter().position(|a| *a == c).expect("base64");
        puffer = (puffer << 6) | u32::try_from(i).expect("6 Bit");
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            aus.push(u8::try_from((puffer >> bits) & 0xff).expect("8 Bit"));
        }
    }
    aus
}

/// The answer of stages 2 to 5 as it stands in `erwartet/`: `None` for no answer, `Some("")` for a well-formed line.
fn antwort(e: &Ergebnis) -> Option<String> {
    match e {
        Ergebnis::KeineAntwort => None,
        Ergebnis::Abgelehnt(a) => Some(
            String::from_utf8_lossy(a.antwort())
                .trim_end_matches('\n')
                .to_owned(),
        ),
        Ergebnis::Anfrage(..) => Some(String::new()),
    }
}

#[test]
fn die_faelle_helfer_stufen_2_bis_5() {
    let mut namen: Vec<_> = std::fs::read_dir(ordner().join("faelle"))
        .expect("faelle/")
        .map(|e| e.expect("Eintrag").file_name().into_string().expect("Name"))
        .filter(|n| {
            n.starts_with("helfer-") && Path::new(n).extension().is_some_and(|e| e == "json")
        })
        .collect();
    namen.sort();
    assert_eq!(namen.len(), 27);
    let (mut ruhend, mut stufen) = (BTreeMap::new(), BTreeMap::new());
    for datei in &namen {
        let name = datei.trim_end_matches(".json");
        let fall = json(&ordner().join("faelle").join(datei));
        let erw = json(&ordner().join("erwartet").join(datei))["antwort"].clone();
        assert_eq!(fall["form"], "helfer", "{datei}");
        let roh = match (fall["text"].as_str(), fall["b64"].as_str()) {
            (Some(t), None) => t.as_bytes().to_vec(),
            (None, Some(b)) => b64(b),
            _ => panic!("{datei}: text oder b64"),
        };
        let ist = pruefen(&roh);
        if fall["lage"].get("aufrufer").is_some() {
            ruhend.insert(name, "Stufe 1");
            continue;
        }
        match erw.as_str() {
            Some(t) if t.starts_with("OK ") || t == "ABGELEHNT ohne_sperre" => {
                assert!(
                    matches!(ist, Ergebnis::Anfrage(..)),
                    "{name}: wohlgeformt erwartet, ist {ist:?}"
                );
                ruhend.insert(
                    name,
                    if t.starts_with("OK ") {
                        "Lage"
                    } else {
                        "Stufe 6"
                    },
                );
            }
            soll => {
                assert_eq!(antwort(&ist).as_deref(), soll, "{name}");
                let stufe = match ist {
                    Ergebnis::Abgelehnt(a) => a.stufe(),
                    _ => 2,
                };
                *stufen.entry(stufe).or_insert(0) += 1;
            }
        }
    }
    let soll: BTreeMap<&str, &str> = RUHEND.iter().copied().collect();
    assert_eq!(ruhend, soll, "die ruhenden Fälle");
    // every stage from 2 to 5 has at least one case
    assert_eq!(
        stufen.keys().copied().collect::<Vec<_>>(),
        [2, 3, 4, 5],
        "{stufen:?}"
    );
    assert_eq!(stufen.values().sum::<usize>() + ruhend.len(), namen.len());
}

#[test]
fn der_base64_leser_der_faelle() {
    assert_eq!(b64("U0VUWkUK"), b"SETZE\n");
    assert_eq!(b64(""), b"");
}
