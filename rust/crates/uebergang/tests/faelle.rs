//! Runs the visible cases of the contract `rust/spec/uebergang` of the four pure forms through the library and compares every
//! result with the file in `erwartet/`: `klassendatei`, `ist-stand`, `rechnen` and `pruefen`. The cases come from the Python
//! reference; no expectation is written by hand here.
#![allow(
    clippy::unnecessary_wraps,
    reason = "test helpers favour short, explicit code"
)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use datentor::{Kunde, Vorgabe};
use formate::kette::{kanonisch, sha256_hex};
use serde_json::{Value, json};
use uebergang::Fehler;
use uebergang::eingabe::{ist_lesen, klassendatei_lesen};
use uebergang::klassen::Klassen;
use uebergang::pruefung::pruefen;
use uebergang::rechnung::{Einheit, Klassenstand, Kopf, Regeldatei, Roh, rechnen};

fn spec() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/uebergang")
}

fn lesen(pfad: &Path) -> Value {
    let text = fs::read_to_string(pfad).unwrap_or_else(|e| panic!("{}: {e}", pfad.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", pfad.display()))
}

/// The canonical form of a value with `\n`, the bytes of a file of the contract.
fn bytes(wert: &Value) -> Vec<u8> {
    let mut text = kanonisch(wert).expect("a canonical form");
    text.push('\n');
    text.into_bytes()
}

fn texte(wert: &Value) -> Vec<String> {
    wert.as_array()
        .expect("a list")
        .iter()
        .map(|x| x.as_str().expect("a text").to_owned())
        .collect()
}

fn klassen_von(vorgabe: &Value) -> Klassen {
    let kunden = vorgabe["kunden"]
        .as_array()
        .expect("customers")
        .iter()
        .map(|k| Kunde {
            schluessel: k["schluessel"].as_str().expect("a key").to_owned(),
            erlaubt: Vec::new(),
            verboten: Vec::new(),
        })
        .collect();
    let stufe = vorgabe
        .get("vorgabestufe")
        .map(|s| s.as_str().expect("a text").to_owned());
    let v = Vorgabe::neu(
        texte(&vorgabe["klassen"]),
        stufe,
        Vec::new(),
        kunden,
        Vec::new(),
    )
    .expect("valid settings");
    Klassen::aus_vorgabe(&v)
}

fn roh(wert: &Value) -> Option<Roh> {
    match wert {
        Value::String(s) => Some(Roh::Text(s.clone())),
        Value::Array(_) => Some(Roh::Liste(texte(wert))),
        other => panic!("unexpected head value {other}"),
    }
}

fn kopf(wert: &Value) -> Kopf {
    match wert {
        Value::Null => Kopf::Fehlt,
        Value::String(s) if s == "unlesbar" => Kopf::Unlesbar,
        Value::Object(o) => Kopf::Felder {
            datenklasse: o.get("datenklasse").and_then(roh),
            kunde: o.get("kunde").and_then(roh),
        },
        other => panic!("unexpected head {other}"),
    }
}

fn einheiten(liste: &Value) -> Vec<Einheit> {
    liste
        .as_array()
        .expect("units")
        .iter()
        .map(|e| Einheit {
            rel: e["rel"].as_str().expect("rel").to_owned(),
            sha256: e["sha256"].as_str().expect("sha256").to_owned(),
            kopf: kopf(&e["kopf"]),
        })
        .collect()
}

/// The result of a read of the class file, as the case file `erwartet` writes it.
fn klassendatei_ergebnis(fall: &Value, klassen: &Klassen) -> Value {
    let roh_bytes = match fall.get("text") {
        Some(t) => t.as_str().expect("a text").as_bytes().to_vec(),
        None => bytes(&fall["klassendatei"]),
    };
    match klassendatei_lesen(&roh_bytes, klassen) {
        Ok(_) => json!({"exit": 0, "gueltig": true, "grund": null}),
        Err(Fehler::KlassendateiUngueltig(g)) => {
            json!({"exit": 5, "gueltig": false, "grund": g.code()})
        }
        Err(Fehler::Unlesbar(_)) => json!({"exit": 3, "gueltig": false, "grund": "unlesbar"}),
        Err(andere) => panic!("unexpected error {andere:?}"),
    }
}

fn ist_ergebnis(fall: &Value, klassen: &Klassen) -> Value {
    let kd =
        klassendatei_lesen(&bytes(&fall["klassendatei"]), klassen).expect("a valid class file");
    let zeile = |k: &str, kunden: &[String]| json!({"klasse": k, "kunden": kunden});
    match ist_lesen(&bytes(&fall["ist"]), klassen, &kd) {
        Ok(ist) => {
            let ordner: BTreeMap<&String, Value> = ist
                .ordner
                .iter()
                .map(|(p, e)| (p, zeile(&e.klasse, &e.kunden)))
                .collect();
            json!({"exit": 0, "gelesen": {"ordner": ordner, "vorgabe": zeile(&ist.vorgabe.klasse, &ist.vorgabe.kunden)}})
        }
        Err(Fehler::Unlesbar(_)) => json!({"exit": 3, "gelesen": null}),
        Err(andere) => panic!("unexpected error {andere:?}"),
    }
}

fn rechnen_ergebnis(
    fall: &Value,
    klassen: &Klassen,
    soll: &Value,
    fehler: &mut Vec<String>,
    name: &str,
) -> Value {
    let kd =
        klassendatei_lesen(&bytes(&fall["klassendatei"]), klassen).expect("a valid class file");
    let ist = if fall["ist"].is_null() {
        None
    } else {
        Some(ist_lesen(&bytes(&fall["ist"]), klassen, &kd).expect("a valid old state"))
    };
    let r = rechnen(klassen, &kd, ist.as_ref(), &einheiten(&fall["einheiten"]));
    let regeln = r.regeldatei.bytes();
    let stand = r.klassenstand.bytes();
    // The bytes are the canonical form of the expectation, and both files read back what they wrote.
    if regeln != bytes(&soll["regeldatei"]) {
        fehler.push(format!("{name}: bytes of the rule file differ"));
    }
    if stand != bytes(&soll["klassenstand"]) {
        fehler.push(format!("{name}: bytes of the stamps differ"));
    }
    if Regeldatei::lesen(&regeln, klassen).as_ref() != Ok(&r.regeldatei) {
        fehler.push(format!("{name}: the rule file does not read back"));
    }
    if Klassenstand::lesen(&stand, klassen).as_ref() != Ok(&r.klassenstand) {
        fehler.push(format!("{name}: the stamps do not read back"));
    }
    let befunde: Vec<Value> = r
        .befunde
        .iter()
        .map(|b| json!({"art": b.art.code(), "rel": b.rel}))
        .collect();
    let ordner: Vec<Value> = r
        .ordner
        .iter()
        .map(|z| json!({"rel": z.rel, "klasse": z.klasse, "kunden": z.kunden, "herkunft": z.herkunft.code(), "ist": z.ist}))
        .collect();
    json!({
        "exit": if r.blockiert() { 5 } else { 0 },
        "blockiert": r.blockiert(),
        "befunde": befunde,
        "ordner": ordner,
        "regeldatei": serde_json::from_slice::<Value>(&regeln).expect("JSON"),
        "regeln_sha256": sha256_hex(&regeln),
        "klassenstand": serde_json::from_slice::<Value>(&stand).expect("JSON"),
        "stand_sha256": sha256_hex(&stand),
    })
}

fn pruefen_ergebnis(fall: &Value, klassen: &Klassen) -> Value {
    let regeln = Regeldatei::lesen(&bytes(&fall["regeldatei"]), klassen).expect("a rule file");
    let stand = Klassenstand::lesen(&bytes(&fall["klassenstand"]), klassen).expect("stamps");
    let alt: BTreeMap<String, String> = fall["alt"]
        .as_object()
        .expect("the old units")
        .iter()
        .map(|(k, v)| (k.clone(), v.as_str().expect("a sha256").to_owned()))
        .collect();
    let ist = fall.get("ist").filter(|w| !w.is_null()).map(|w| {
        ist_lesen(&bytes(w), klassen, &regeln.als_klassendatei()).expect("a valid old state")
    });
    let p = pruefen(
        klassen,
        &alt,
        &einheiten(&fall["jetzt"]),
        &regeln,
        &stand,
        ist.as_ref(),
    );
    json!({
        "exit": if p.gruen() { 0 } else { 7 },
        "ok": p.gruen(),
        "stand_passt": p.stand_passt,
        "fehlend": p.fehlend,
        "zusaetzlich": p.zusaetzlich,
        "geaendert": p.geaendert,
        "klasse_abweichend": p.klasse_abweichend,
        "unter_ist": p.unter_ist,
    })
}

/// Runs every case of the four pure forms in `ordner` (it holds `faelle/` and `erwartet/`); returns the failures and the
/// number of cases per form.
fn lauf(ordner: &Path) -> (Vec<String>, BTreeMap<String, usize>) {
    let mut namen: Vec<PathBuf> = fs::read_dir(ordner.join("faelle"))
        .expect("the cases")
        .map(|e| e.expect("an entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    namen.sort();
    let mut fehler = Vec::new();
    let mut zahl: BTreeMap<String, usize> = BTreeMap::new();
    for pfad in &namen {
        let name = pfad
            .file_name()
            .expect("a name")
            .to_string_lossy()
            .into_owned();
        let fall = lesen(pfad);
        let soll = lesen(&ordner.join("erwartet").join(&name));
        let form = fall["form"].as_str().expect("a form").to_owned();
        let klassen = klassen_von(&fall["vorgabe"]);
        let ist = match form.as_str() {
            "klassendatei" => klassendatei_ergebnis(&fall, &klassen),
            "ist-stand" => ist_ergebnis(&fall, &klassen),
            "rechnen" => rechnen_ergebnis(&fall, &klassen, &soll, &mut fehler, &name),
            "pruefen" => pruefen_ergebnis(&fall, &klassen),
            _ => continue,
        };
        *zahl.entry(form).or_default() += 1;
        if ist != soll {
            fehler.push(format!(
                "{name}: differs\n  got      {ist}\n  expected {soll}"
            ));
        }
    }
    (fehler, zahl)
}

#[test]
fn the_visible_cases_of_the_four_pure_forms() {
    let (fehler, zahl) = lauf(&spec());
    assert!(
        fehler.is_empty(),
        "{} failures:\n{}",
        fehler.len(),
        fehler.join("\n")
    );
    let erwartet: BTreeMap<String, usize> = [
        ("klassendatei", 27),
        ("ist-stand", 4),
        ("rechnen", 14),
        ("pruefen", 9),
    ]
    .into_iter()
    .map(|(k, n)| (k.to_owned(), n))
    .collect();
    assert_eq!(zahl, erwartet, "the number of cases per form");
}

/// The hidden set: a folder with the same layout, named by the variable `UEBERGANG_VERDECKT`; without it the test checks
/// nothing (the set is not part of the repository).
#[test]
fn the_hidden_cases_when_given() {
    let Some(ordner) = std::env::var_os("UEBERGANG_VERDECKT") else {
        return;
    };
    let (fehler, zahl) = lauf(Path::new(&ordner));
    assert!(
        fehler.is_empty(),
        "{} failures:\n{}",
        fehler.len(),
        fehler.join("\n")
    );
    assert!(zahl.values().sum::<usize>() > 0, "no case found");
}
