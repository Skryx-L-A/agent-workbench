//! The visible cases of the check in the runner (`rust/spec/runner/faelle/`, contract `runner`, section 10): each file
//! is a situation, the bytes of a message of the assignment point and the expectation.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Map, Value};
use vergabe::empfang::{
    Ausgang, DienstAntwort, Empfang, Lage, abgelehnt, ausgang_nach_dienst, empfangen,
};

/// The number of case files that `bau-faelle.py` writes.
const ANZAHL: usize = 26;

fn ordner() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/runner/faelle")
}

fn text<'a>(v: &'a Value, schluessel: &str) -> &'a str {
    v.get(schluessel)
        .and_then(Value::as_str)
        .unwrap_or_else(|| panic!("text {schluessel}"))
}

fn lage(l: &Value) -> Lage {
    let k = l.get("kopplung").expect("kopplung");
    let schluessel = STANDARD
        .decode(text(k, "server_schluessel"))
        .ok()
        .and_then(|b| <[u8; 32]>::try_from(b).ok())
        .expect("server_schluessel");
    Lage {
        uhr_ms: l.get("uhr_ms").and_then(Value::as_i64).expect("uhr_ms"),
        person: text(k, "person").to_owned(),
        geraet: text(k, "geraet").to_owned(),
        server_schluessel: schluessel,
        gesehen: l
            .get("gesehen")
            .and_then(Value::as_array)
            .expect("gesehen")
            .iter()
            .map(|g| g.as_str().expect("gesehen als Text").to_owned())
            .collect::<BTreeSet<_>>(),
        dienst_verbunden: text(l, "dienst") == "verbunden",
    }
}

fn dienst_antwort(l: &Value) -> Option<DienstAntwort> {
    let a = l.get("dienst_antwort")?.as_object()?;
    if let Some(s) = a.get("gestartet").and_then(Value::as_str) {
        return Some(DienstAntwort::Gestartet(s.to_owned()));
    }
    a.get("ablehnung")
        .and_then(Value::as_str)
        .map(|c| DienstAntwort::Ablehnung(c.to_owned()))
}

fn ausgang_erwartet(e: &Value) -> Option<Ausgang> {
    let a = e.get("ausgang")?.as_object()?;
    let ergebnis = match a.get("ergebnis").and_then(Value::as_str) {
        Some("gestartet") => "gestartet",
        Some("abgelehnt") => "abgelehnt",
        Some("beendet") => "beendet",
        Some("abgebrochen") => "abgebrochen",
        other => panic!("ergebnis {other:?}"),
    };
    Some(Ausgang {
        ergebnis,
        code: a.get("code").and_then(Value::as_str).map(str::to_owned),
        sitzung: a.get("sitzung").and_then(Value::as_str).map(str::to_owned),
    })
}

fn ein_fall(fall: &Value) -> Result<(), String> {
    let name = text(fall, "fall");
    let l = fall.get("lage").expect("lage");
    let e = fall.get("erwartet").expect("erwartet");
    let erg = empfangen(&lage(l), text(fall, "nachricht").as_bytes());
    let code_erwartet = e.get("code").and_then(Value::as_str);
    let ausgang = ausgang_erwartet(e);
    match (e.get("starten").and_then(Value::as_object), erg) {
        (Some(start), Empfang::Starten { start: ist, .. }) => {
            if &ist != start {
                return Err(format!("{name}: Start-Struktur weicht ab"));
            }
            let antwort = dienst_antwort(l).ok_or(format!("{name}: keine Antwort des Dienstes"))?;
            let a = ausgang_nach_dienst(&antwort);
            if a.code.as_deref() != code_erwartet || Some(&a) != ausgang.as_ref() {
                return Err(format!("{name}: Ausgang {a:?}, erwartet {ausgang:?}"));
            }
            Ok(())
        }
        (
            None,
            Empfang::Abgelehnt {
                code, ausgang: mit, ..
            },
        ) => {
            if Some(code.code()) != code_erwartet {
                return Err(format!("{name}: {} statt {code_erwartet:?}", code.code()));
            }
            let ist = mit.then(|| abgelehnt(code.code()));
            if ist != ausgang {
                return Err(format!("{name}: Ausgang {ist:?}, erwartet {ausgang:?}"));
            }
            Ok(())
        }
        (_, anders) => Err(format!("{name}: {anders:?}")),
    }
}

#[test]
fn every_visible_case_of_the_runner_check() {
    let mut namen: Vec<PathBuf> = fs::read_dir(ordner())
        .expect("faelle lesbar")
        .map(|d| d.expect("Eintrag").path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    namen.sort();
    assert_eq!(namen.len(), ANZAHL, "Zahl der Falldateien");
    let mut fehler = Vec::new();
    for p in &namen {
        let bytes = fs::read(p).expect("Fall lesbar");
        let fall: Value = serde_json::from_slice(&bytes).expect("Fall ist JSON");
        if let Err(f) = ein_fall(&fall) {
            fehler.push(f);
        }
    }
    assert!(fehler.is_empty(), "{fehler:#?}");
}

#[test]
fn a_seen_assignment_is_aborted_and_an_abort_never_starts() {
    // RU-35 with the assignment seen: the same bytes now give an abort.
    let p = ordner().join("ru-35.json");
    let fall: Value = serde_json::from_slice(&fs::read(p).expect("ru-35")).expect("JSON");
    let mut l = lage(fall.get("lage").expect("lage"));
    l.gesehen.insert("vg-1765843200000-8".to_owned());
    let erg = empfangen(&l, text(&fall, "nachricht").as_bytes());
    assert_eq!(
        erg,
        Empfang::Abbrechen {
            vergabe: "vg-1765843200000-8".to_owned()
        }
    );
}

#[test]
fn the_start_structure_goes_on_unchanged() {
    let p = ordner().join("ru-01.json");
    let fall: Value = serde_json::from_slice(&fs::read(p).expect("ru-01")).expect("JSON");
    let erg = empfangen(
        &lage(fall.get("lage").expect("lage")),
        text(&fall, "nachricht").as_bytes(),
    );
    let Empfang::Starten { vergabe, start } = erg else {
        panic!("kein Start: {erg:?}");
    };
    assert_eq!(vergabe, "vg-1765843200000-7");
    let erwartet: &Map<String, Value> = fall
        .get("erwartet")
        .and_then(|e| e.get("starten"))
        .and_then(Value::as_object)
        .expect("starten");
    assert_eq!(&start, erwartet);
}
