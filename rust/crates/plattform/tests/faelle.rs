//! The cases of the form `steuer` of the contract `rust/spec/windows-einschluss/` as tests.
//!
//! Stages 1 to 8 need only the line and are checked here against the expected code. The other cases need the service
//! (stages 9 to 18, or a valid request whose answer depends on the state); they rest, each named in [`RUHEND`] with its
//! stage, and of them only this holds here: the line passes the stages 1 to 8.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use plattform::{Code, anfrage};
use serde_json::Value;

/// The resting cases: name and the stage they wait for (`0`: valid, the answer needs the service).
const RUHEND: &[(&str, u8)] = &[
    ("steuer-aufrufer-peer-fremd", 15),
    ("steuer-ausnahme-bleibt", 17),
    ("steuer-helfer-fehlt-neu", 16),
    ("steuer-lauf-ende-anderer-lebt", 0),
    ("steuer-lauf-ende", 0),
    ("steuer-lauf-lebt", 14),
    ("steuer-lauf-start-ein-port", 0),
    ("steuer-lauf-start-geerbt", 0),
    ("steuer-lauf-start", 0),
    ("steuer-peer-ohne-job", 15),
    ("steuer-peer-pid", 0),
    ("steuer-peer-tcp", 0),
    ("steuer-peer-unbekannt", 15),
    ("steuer-port-fremd-anderer-lauf", 13),
    ("steuer-port-fremd-aufrufer-ausser-job", 13),
    ("steuer-port-fremd-bruecke", 13),
    ("steuer-port-fremd-dienst", 13),
    ("steuer-port-fremd-hoerer-vor-eltern", 13),
    ("steuer-port-fremd-kein-hoerer", 13),
    ("steuer-port-fremd-nur-v4", 13),
    ("steuer-projekt-loeschen-wiederholt", 0),
    ("steuer-projekt-loeschen", 0),
    ("steuer-projekt-neu-wiederholt", 0),
    ("steuer-projekt-neu", 0),
    ("steuer-projekt-unbekannt", 9),
    ("steuer-prozess-anderer-eltern", 12),
    ("steuer-prozess-anderes-projekt", 12),
    ("steuer-prozess-laeuft", 12),
    // decision of the orchestrator, 01.12.2026: `PEB.Ldr` instead of the user time
    ("steuer-prozess-lader-gelaufen", 12),
    ("steuer-prozess-ohne-vm-read", 12),
    ("steuer-prozess-ohne-container", 12),
    ("steuer-sitzung-besteht", 10),
    ("steuer-sitzung-unbekannt", 11),
    ("steuer-lauf-zustand-offen", 0),
    ("steuer-lauf-zustand-leer", 0),
    ("steuer-lauf-zustand-leer-nachricht-spaet", 0),
    ("steuer-lauf-zustand-geschlossen", 0),
    ("steuer-lauf-zustand-unbekannt", 11),
    ("steuer-lauf-zustand-nach-haltefrist", 11),
    ("steuer-lauf-zustand-fremde-person", 11),
    ("steuer-lauf-ende-fremde-person", 11),
    ("steuer-sitzung-besteht-leer", 10),
    ("steuer-sitzung-besteht-geschlossen", 10),
    ("steuer-lauf-start-nach-haltefrist", 0),
    // finding W6 (Nachtrag 01.12.2026)
    ("steuer-lauf-zustand-leer-ohne-frist", 0),
    ("steuer-lauf-zustand-nach-aufrufer-ende", 11),
    ("steuer-lauf-start-nach-aufrufer-ende", 0),
    // `peer` (Nachtrag 01.12.2026)
    ("steuer-peer-tcp-v6", 0),
    ("steuer-peer-zweiter-lauf", 0),
    ("steuer-peer-seiten-vertauscht", 15),
    ("steuer-peer-kein-eintrag", 15),
    ("steuer-peer-zweite-abfrage-anders", 15),
    ("steuer-peer-ohne-lauf", 15),
    ("steuer-peer-fremde-person-pid", 15),
    ("steuer-peer-beendet", 15),
    // `peer` for children, way (C) (Nachtrag 01.12.2026)
    ("steuer-peer-kind", 0),
    ("steuer-peer-kind-vor-dem-lauf", 15),
    ("steuer-peer-zwei-laeufe", 15),
    ("steuer-peer-agent-fremdes-token", 15),
    ("steuer-projekt-unbekannt-fremde-person", 9),
    ("steuer-stufe-10-vor-12", 10),
    ("steuer-stufe-12-vor-13", 12),
    ("steuer-port-fremd-aufrufer-ohne-job", 13),
    // Nachtrag 04.12.2026 "Netzgrenze je AppContainer-SID (Schritt N1)"
    ("steuer-projekt-neu-filter-halb", 18),
    ("steuer-projekt-neu-sperre-besteht", 0),
    ("steuer-projekt-neu-transaktion-belegt", 18),
    // Nachtrag 11.12.2026 "EP3 aufgehoben, fail closed"
    ("steuer-projekt-neu-engine-fehlt", 18),
    ("steuer-projekt-neu-rueckgelesen-falsch", 18),
    ("steuer-lauf-start-erlaubnis-halb", 18),
    ("steuer-lauf-ende-erlaubnis-bleibt-fremde", 0),
    ("steuer-projekt-loeschen-sublayer-bleibt", 0),
    ("steuer-dienststart-ausnahme-ohne-sperre-gesetzt", 0),
    ("steuer-dienststart-ausnahme-ohne-sperre-scheitert", 18),
    // the same addendum, point 19: the server of the helper pipe is not `S-1-5-18`
    ("steuer-helfer-server-fremd", 16),
    // the same addendum, point 22: the delete of a permit fails at the end of a run (event 130)
    ("steuer-lauf-ende-erlaubnis-loeschen-scheitert", 0),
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

/// Every case of the form `steuer`: name, bytes, expected code (`None`: valid).
fn faelle() -> Vec<(String, Vec<u8>, Option<Code>)> {
    let mut aus = Vec::new();
    let mut namen: Vec<_> = std::fs::read_dir(ordner().join("faelle"))
        .expect("faelle/")
        .map(|e| e.expect("Eintrag").file_name().into_string().expect("Name"))
        .filter(|n| {
            n.starts_with("steuer-") && Path::new(n).extension().is_some_and(|e| e == "json")
        })
        .collect();
    namen.sort();
    for datei in namen {
        let fall = json(&ordner().join("faelle").join(&datei));
        let erw = json(&ordner().join("erwartet").join(&datei));
        assert_eq!(fall["form"], "steuer", "{datei}");
        let roh = match (fall["text"].as_str(), fall["b64"].as_str()) {
            (Some(t), None) => t.as_bytes().to_vec(),
            (None, Some(b)) => b64(b),
            _ => panic!("{datei}: text oder b64"),
        };
        let code = match erw["gueltig"].as_bool() {
            Some(true) => None,
            Some(false) => {
                let text = erw["code"].as_str().expect("code");
                Some(
                    *Code::ALLE
                        .iter()
                        .find(|c| c.text() == text)
                        .unwrap_or_else(|| panic!("{datei}: Code {text}")),
                )
            }
            None => panic!("{datei}: gueltig"),
        };
        aus.push((datei.trim_end_matches(".json").to_owned(), roh, code));
    }
    aus
}

#[test]
fn die_faelle_steuer_stufen_1_bis_8() {
    let faelle = faelle();
    // 56 cases of the contract, the 3 of the addendum of 30.11.2026 to rule 4, the 2 at the limit of stage 1 (exactly 4096
    // and 4097 bytes before the LF), the 15 of the addendum of 30.11.2026 on `lauf_zustand`, the hold time and the person, and
    // the 3 of finding W6, the 11 of `peer` and the 4 of `peer` for children (way (C)) (Nachtrag 01.12.2026), and the 2 of
    // `PEB.Ldr` (decision of the orchestrator, 01.12.2026), and the 8 of the addendum of 04.12.2026 "Netzgrenze je
    // AppContainer-SID (Schritt N1)", the 1 of its point 19 (the server of the helper pipe), the 1 of its point 22 (event
    // 130), and the 2 of the addendum of 11.12.2026 "EP3 aufgehoben, fail closed"
    assert_eq!(faelle.len(), 108);
    let mut ruhend = BTreeMap::new();
    let mut stufen = BTreeMap::new();
    for (name, roh, code) in &faelle {
        let ist = anfrage(roh);
        match code {
            Some(c) if c.stufe() <= 8 => {
                assert_eq!(ist.map(|r| r.map(|_| ())), Some(Err(*c)), "{name}");
                *stufen.entry(c.stufe()).or_insert(0) += 1;
            }
            _ => {
                assert!(
                    matches!(ist, Some(Ok(_))),
                    "{name}: die Zeile muss die Stufen 1 bis 8 bestehen, ist {ist:?}"
                );
                ruhend.insert(name.as_str(), code.map_or(0, Code::stufe));
            }
        }
    }
    let soll: BTreeMap<&str, u8> = RUHEND.iter().copied().collect();
    assert_eq!(ruhend, soll, "die ruhenden Fälle");
    // every stage from 1 to 8 has at least one case
    assert_eq!(
        stufen.keys().copied().collect::<Vec<_>>(),
        (1..=8).collect::<Vec<u8>>(),
        "{stufen:?}"
    );
    assert_eq!(stufen.values().sum::<usize>() + ruhend.len(), faelle.len());
}

#[test]
fn der_base64_leser_der_faelle() {
    assert_eq!(
        b64("eyJvcCI6ICJwcm9qZWt0X25ldSIsCg=="),
        b"{\"op\": \"projekt_neu\",\n"
    );
    assert_eq!(b64(""), b"");
}
