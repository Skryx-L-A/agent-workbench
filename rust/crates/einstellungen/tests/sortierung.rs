//! Outside tests of the field `llm_sortierung` (contract 2, version 3, addendum 18.12.2026): the option "LLM-Sortierung" of
//! the brain search (A138). The case files of `rust/spec/einstellungen` fix the codes; these tests pin the defaults, the
//! edges of the ranges and the typed view.

use einstellungen::{FRIST_VORGABE_MS, TIEFE_VORGABE, lesen};
use serde_json::{Value, json};

/// A valid file of version 3 with one cloud route `c` and one local route `l`.
fn basis() -> Value {
    json!({
        "fassung": 3,
        "klassen": ["a", "b"],
        "routen": [
            {"schluessel": "c", "art": "cloud", "klasse": "a", "netzziele": []},
            {"schluessel": "l", "art": "lokal", "klasse": "b",
             "ziel": "http://127.0.0.1:11434/v1", "modell": "m", "netzziele": []}
        ],
        "kunden": [],
        "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []}
    })
}

fn mit(wert: Value) -> Value {
    let mut datei = basis();
    datei["llm_sortierung"] = wert;
    datei
}

fn code(datei: &Value) -> &'static str {
    match lesen(datei.to_string().as_bytes()) {
        Ok(_) => "ok",
        Err(fehler) => fehler.code(),
    }
}

fn gelesen(datei: &Value) -> einstellungen::Einstellungen {
    lesen(datei.to_string().as_bytes()).expect("the file is valid")
}

#[test]
fn without_the_field_the_option_is_off() {
    assert!(gelesen(&basis()).llm_sortierung().is_none());
}

#[test]
fn the_first_start_profile_and_the_demo_file_have_the_option_off() {
    // A fresh installation writes the first start profile; neither file names the option, so the value is off (A138, case 3).
    for name in ["erststart.json", "vorfuehrung.json"] {
        let pfad = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../spec/einstellungen")
            .join(name);
        let bytes = std::fs::read(&pfad).expect("the file of the contract");
        let datei = lesen(&bytes).expect("a valid file");
        assert!(datei.llm_sortierung().is_none(), "{name}");
    }
}

#[test]
fn the_defaults_of_depth_and_deadline() {
    let datei = gelesen(&mit(json!({"an": true, "route": "c"})));
    let s = datei.llm_sortierung().expect("the field");
    assert!(s.an());
    assert_eq!(s.route(), "c");
    assert_eq!(s.tiefe(), TIEFE_VORGABE);
    assert_eq!(s.tiefe(), 30);
    assert_eq!(s.frist_ms(), FRIST_VORGABE_MS);
    assert_eq!(s.frist_ms(), 8000);
}

#[test]
fn the_values_as_written() {
    let datei = gelesen(&mit(
        json!({"an": false, "route": "l", "tiefe": 2, "frist_ms": 60000}),
    ));
    let s = datei.llm_sortierung().expect("the field");
    assert!(!s.an());
    assert_eq!((s.route(), s.tiefe(), s.frist_ms()), ("l", 2, 60000));
    let s2 = gelesen(&mit(
        json!({"an": true, "route": "l", "tiefe": 50, "frist_ms": 500}),
    ));
    let s2 = s2.llm_sortierung().expect("the field");
    assert_eq!((s2.tiefe(), s2.frist_ms()), (50, 500));
}

#[test]
fn the_codes_of_the_field() {
    let faelle = [
        (json!({"an": true, "route": "x"}), "einst.route_unbekannt"),
        (json!({"an": true}), "einst.schluessel_fehlt"),
        (json!({"route": "c"}), "einst.schluessel_fehlt"),
        (
            json!({"an": true, "route": "c", "modell": "m"}),
            "einst.schluessel_unbekannt",
        ),
        (json!({"an": "ja", "route": "c"}), "einst.typ_falsch"),
        (json!({"an": true, "route": 1}), "einst.typ_falsch"),
        (json!(null), "einst.typ_falsch"),
        (json!(true), "einst.typ_falsch"),
        (
            json!({"an": true, "route": "c", "tiefe": "30"}),
            "einst.typ_falsch",
        ),
        (
            json!({"an": true, "route": "c", "tiefe": 30.0}),
            "einst.typ_falsch",
        ),
        (json!({"an": true, "route": "C"}), "einst.kennung_form"),
        (
            json!({"an": true, "route": "c", "tiefe": 1}),
            "einst.anzahl",
        ),
        (
            json!({"an": true, "route": "c", "tiefe": 51}),
            "einst.anzahl",
        ),
        (
            json!({"an": true, "route": "c", "tiefe": -1}),
            "einst.anzahl",
        ),
        (
            json!({"an": true, "route": "c", "frist_ms": 499}),
            "einst.frist_bereich",
        ),
        (
            json!({"an": true, "route": "c", "frist_ms": 60001}),
            "einst.frist_bereich",
        ),
    ];
    for (wert, soll) in faelle {
        assert_eq!(code(&mit(wert.clone())), soll, "{wert}");
    }
}

#[test]
fn the_field_exists_only_in_version_3() {
    for fassung in [1, 2] {
        let mut datei = mit(json!({"an": false, "route": "c"}));
        datei["fassung"] = json!(fassung);
        if fassung == 1 {
            for r in datei["routen"].as_array_mut().expect("routes") {
                let o = r.as_object_mut().expect("route");
                o.remove("netzziele");
                o.remove("ziel");
                o.remove("modell");
            }
        }
        assert_eq!(code(&datei), "einst.schluessel_unbekannt", "{fassung}");
    }
}
