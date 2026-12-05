//! Outside tests: reads every visible case of contract 1 (`rust/spec/start/faelle`) and compares the
//! result with `erwartet`.
//!
//! A case has `form` (`anfrage` or `datei`), the start as `text` (UTF-8) or `b64` (raw bytes), and the
//! settings file as the JSON value `einstellungen`. A case of stage 16a may have `modellklassen`: the effective list of
//! contract `regelebenen` (section 15.20), or `{"code": "ebenen.wert_ungueltig"}` when it cannot be read; without the
//! field there is no entry. A case of stage 15b may have `modellpaare`: the effective pairs of the admin (contract
//! `modellwahl`, section 10.2), or `{"code": "ebenen.wert_ungueltig"}`; without the field there is no pair. The cases of form `aufruf` describe the program
//! `Lauf starten` as a whole; that program is a later step, so this runner counts them as skipped.

use std::fs;
use std::path::{Path, PathBuf};

use einstellungen::lesen as lesen_einstellungen;
use serde_json::Value;
use start::{Modelleintrag, Modellpaar, pruefen_voll, schreiben};

/// The cases of this file use POSIX paths: the rule is named, so the tests do not depend on the system they run on.
fn posix_anfrage(bytes: &[u8]) -> Result<start::Startanfrage, start::Fehler> {
    start::lesen_anfrage_nach(bytes, start::Pfadform::Posix)
}

/// The cases of this file use POSIX paths: the rule is named, so the tests do not depend on the system they run on.
fn posix_datei(bytes: &[u8]) -> Result<start::Startdatei, start::Fehler> {
    start::lesen_datei_nach(bytes, start::Pfadform::Posix)
}

/// Decodes standard base 64; padding ends the input.
fn base64_decode(text: &str) -> Vec<u8> {
    let digit = |c: u8| -> Option<u32> {
        match c {
            b'A'..=b'Z' => Some(u32::from(c - b'A')),
            b'a'..=b'z' => Some(u32::from(c - b'a') + 26),
            b'0'..=b'9' => Some(u32::from(c - b'0') + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let mut out = Vec::new();
    let mut bits = 0_u32;
    let mut count = 0;
    for value in text.bytes().map_while(digit) {
        bits = (bits << 6) | value;
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push(u8::try_from((bits >> count) & 0xff).expect("masked to one byte"));
        }
    }
    out
}

fn read_json(path: &Path) -> Value {
    let text = fs::read_to_string(path).expect("case file is readable");
    serde_json::from_str(&text).expect("case file is JSON")
}

fn case_bytes(case: &Value) -> Vec<u8> {
    match case.get("text").and_then(Value::as_str) {
        Some(text) => text.as_bytes().to_vec(),
        None => base64_decode(case["b64"].as_str().expect("case has text or b64")),
    }
}

fn case_files() -> Vec<PathBuf> {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/start/faelle");
    let mut names: Vec<PathBuf> = fs::read_dir(base)
        .expect("case directory exists")
        .map(|entry| entry.expect("entry is readable").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    names.sort();
    names
}

/// The entries of `modellklassen` of a case: `Err` for the form with `code`.
fn modellklassen(case: &Value) -> Result<Vec<Modelleintrag>, ()> {
    let Some(liste) = case.get("modellklassen") else {
        return Ok(Vec::new());
    };
    let Some(liste) = liste.as_array() else {
        assert_eq!(liste["code"], "ebenen.wert_ungueltig", "modellklassen");
        return Err(());
    };
    Ok(liste
        .iter()
        .map(|e| Modelleintrag {
            anbieter: e["anbieter"].as_str().expect("anbieter").to_owned(),
            modell: e
                .get("modell")
                .map(|m| m.as_str().expect("modell").to_owned()),
            klassen: e["klassen"]
                .as_array()
                .expect("klassen")
                .iter()
                .map(|k| k.as_str().expect("klasse").to_owned())
                .collect(),
            sichere_vorgabe: e["sichere_vorgabe"].as_bool().expect("sichere_vorgabe"),
        })
        .collect())
}

/// The pairs of `modellpaare` of a case: `Err` for the form with `code`.
fn modellpaare(case: &Value) -> Result<Vec<Modellpaar>, ()> {
    let Some(liste) = case.get("modellpaare") else {
        return Ok(Vec::new());
    };
    let Some(liste) = liste.as_array() else {
        assert_eq!(liste["code"], "ebenen.wert_ungueltig", "modellpaare");
        return Err(());
    };
    Ok(liste
        .iter()
        .map(|p| Modellpaar {
            anbieter: p["anbieter"].as_str().expect("anbieter").to_owned(),
            arbeitet: p["arbeitet"].as_str().expect("arbeitet").to_owned(),
            beraet: p["beraet"].as_str().expect("beraet").to_owned(),
        })
        .collect())
}

/// Returns a description of the mismatch, or `None` when the case passes.
fn check_case(case_path: &Path, expected_path: &Path) -> Option<String> {
    let case = read_json(case_path);
    let expected = read_json(expected_path);
    let einstellungen = match lesen_einstellungen(
        serde_json::to_vec(&case["einstellungen"])
            .expect("settings serialize")
            .as_slice(),
    ) {
        Ok(einstellungen) => einstellungen,
        Err(fehler) => return Some(format!("settings file rejected: {fehler}")),
    };
    let bytes = case_bytes(&case);
    let mk = modellklassen(&case);
    let mk = mk.as_deref().map_err(|&()| ());
    let mp = modellpaare(&case);
    let mp = mp.as_deref().map_err(|&()| ());
    let ergebnis = match case["form"].as_str() {
        Some("anfrage") => {
            posix_anfrage(&bytes).and_then(|anfrage| pruefen_voll(&anfrage, &einstellungen, mk, mp))
        }
        Some("datei") => {
            posix_datei(&bytes).and_then(|datei| pruefen_voll(&datei, &einstellungen, mk, mp))
        }
        other => return Some(format!("unknown form {other:?}")),
    };
    match (expected["gueltig"].as_bool(), ergebnis) {
        (Some(true), Ok(art)) => {
            (expected["route_art"].as_str() != Some(art.kennung())).then(|| {
                format!(
                    "route kind {}, expected {}",
                    art.kennung(),
                    expected["route_art"]
                )
            })
        }
        (Some(true), Err(fehler)) => Some(format!("rejected with {fehler}, expected valid")),
        (Some(false), Ok(art)) => Some(format!(
            "accepted as {}, expected {}",
            art.kennung(),
            expected["code"]
        )),
        (Some(false), Err(fehler)) => (expected["code"].as_str() != Some(fehler.code()))
            .then(|| format!("code {}, expected {}", fehler.code(), expected["code"])),
        (None, _) => Some("expectation has no field gueltig".to_owned()),
    }
}

#[test]
#[allow(clippy::print_stderr)]
fn visible_cases_of_contract_one_pass_except_the_program_cases() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/start");
    let names = case_files();
    assert!(!names.is_empty(), "no visible cases");
    let mut failures = Vec::new();
    let mut uebersprungen = 0;
    let mut geprueft = 0;
    for case_path in &names {
        let case = read_json(case_path);
        if case["form"].as_str() == Some("aufruf") {
            uebersprungen += 1;
            continue;
        }
        geprueft += 1;
        let expected_path = base
            .join("erwartet")
            .join(case_path.file_name().expect("case file name"));
        if let Some(problem) = check_case(case_path, &expected_path) {
            failures.push(format!("{}: {problem}", case_path.display()));
        }
    }
    eprintln!(
        "contract 1: {geprueft} visible cases checked, {uebersprungen} skipped (form aufruf, program Lauf starten: later step)"
    );
    assert!(
        failures.is_empty(),
        "{} of {geprueft} cases failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn a_written_start_file_reads_back_unchanged() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/start");
    let mut geprueft = 0;
    for case_path in case_files() {
        let case = read_json(&case_path);
        if case["form"].as_str() != Some("datei") {
            continue;
        }
        let Ok(datei) = posix_datei(&case_bytes(&case)) else {
            continue;
        };
        let geschrieben = schreiben(&datei);
        let wieder = posix_datei(&geschrieben)
            .unwrap_or_else(|fehler| panic!("written file rejected: {fehler}"));
        assert_eq!(wieder, datei, "{}", case_path.display());
        assert_eq!(wieder.sitzung(), datei.sitzung());
        geprueft += 1;
    }
    assert!(
        geprueft > 0,
        "no start file to round-trip in {}",
        base.display()
    );
}
