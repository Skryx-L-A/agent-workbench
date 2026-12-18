//! Outside tests of version 3 of contract 2, the block `schreiben` and the list `orte` (addendum 17.12.2026). The case files of
//! `rust/spec/einstellungen` fix the codes; these tests pin the typed view and the defaults of a missing block.

use einstellungen::{Einstellungen, Vorbelegung, lesen};
use serde_json::{Value, json};

/// A valid file of version 3 with the classes `a` < `b` < `c`.
fn basis() -> Value {
    json!({
        "fassung": 3,
        "klassen": ["a", "b", "c"],
        "routen": [
            {"schluessel": "l", "art": "lokal", "klasse": "c",
             "ziel": "http://127.0.0.1:11434/v1", "modell": "m", "netzziele": []}
        ],
        "kunden": [],
        "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []}
    })
}

fn mit(feld: &str, wert: Value) -> Value {
    let mut datei = basis();
    datei[feld] = wert;
    datei
}

fn code(wert: &Value) -> &'static str {
    match lesen(wert.to_string().as_bytes()) {
        Ok(_) => "ok",
        Err(fehler) => fehler.code(),
    }
}

fn gelesen(wert: &Value) -> Einstellungen {
    lesen(wert.to_string().as_bytes()).expect("the file is valid")
}

#[test]
fn a_missing_block_is_the_default_of_the_gate() {
    let e = gelesen(&basis());
    assert_eq!(e.vorbelegung_mensch(), Vorbelegung::Auto);
    assert_eq!(e.schreibregeln(), []);
    assert_eq!(e.orte(), []);
    assert_eq!(e.ortsklasse("r", "x.md"), None);
    let e = gelesen(&mit("schreiben", json!({})));
    assert_eq!(e.vorbelegung_mensch(), Vorbelegung::Auto);
    assert_eq!(e.schreibregeln(), []);
}

#[test]
fn the_block_and_the_places_come_out_as_written() {
    let mut datei = mit(
        "schreiben",
        json!({"vorbelegung_mensch": "keine", "regeln": [
            {"schluessel": "r-1", "ordner": "kunden/o", "kennzeichen": "k-markt", "klasse": "c"},
            {"schluessel": "r-2", "ordner": "intern", "klasse": "b"}
        ]}),
    );
    datei["orte"] = json!([
        {"schluessel": "o-1", "raum": "r-eins", "klasse": "b"},
        {"schluessel": "o-2", "raum": "r-eins", "ordner": "kunden", "klasse": "c"}
    ]);
    let e = gelesen(&datei);
    assert_eq!(e.vorbelegung_mensch(), Vorbelegung::Keine);
    let r = e.schreibregeln();
    assert_eq!(r.len(), 2);
    assert_eq!(
        (
            r[0].schluessel(),
            r[0].ordner(),
            r[0].kennzeichen(),
            r[0].klasse()
        ),
        ("r-1", "kunden/o", Some("k-markt"), "c")
    );
    assert_eq!(r[1].kennzeichen(), None);
    assert_eq!(e.orte()[0].ordner(), None);
    assert_eq!(e.orte()[1].rang(), 2);
    assert_eq!(e.ortsklasse("r-eins", "x.md"), Some("b"));
    assert_eq!(e.ortsklasse("r-eins", "kunden/x.md"), Some("c"));
    assert_eq!(e.ortsklasse("r-eins", "kundenx/x.md"), Some("b"));
    assert_eq!(e.ortsklasse("r-zwei", "kunden/x.md"), None);
}

#[test]
fn a_broken_form_is_an_error_of_the_file_never_a_part_left_out() {
    let regel = |r: Value| mit("schreiben", json!({"regeln": [r]}));
    let ort = |o: Value| mit("orte", json!([o]));
    let faelle = [
        (
            regel(json!({"schluessel": "r", "ordner": "a", "klasse": "a", "x": 1})),
            "einst.schluessel_unbekannt",
        ),
        (
            mit("schreiben", json!({"freigabe_modell": true})),
            "einst.schluessel_unbekannt",
        ),
        (
            mit("schreiben", json!({"senken_zweite_person": false})),
            "einst.schluessel_unbekannt",
        ),
        (
            regel(json!({"schluessel": "r", "klasse": "a"})),
            "einst.schluessel_fehlt",
        ),
        (
            ort(json!({"schluessel": "o", "klasse": "a"})),
            "einst.schluessel_fehlt",
        ),
        (mit("schreiben", json!(null)), "einst.typ_falsch"),
        (
            mit("schreiben", json!({"vorbelegung_mensch": null})),
            "einst.typ_falsch",
        ),
        (
            mit("schreiben", json!({"regeln": null})),
            "einst.typ_falsch",
        ),
        (
            regel(json!({"schluessel": "r", "ordner": "a", "kennzeichen": null, "klasse": "a"})),
            "einst.typ_falsch",
        ),
        (
            regel(json!({"schluessel": "r", "ordner": 1, "klasse": "a"})),
            "einst.typ_falsch",
        ),
        (mit("orte", json!({})), "einst.typ_falsch"),
        (
            ort(json!({"schluessel": "o", "raum": "r", "ordner": null, "klasse": "a"})),
            "einst.typ_falsch",
        ),
        (
            ort(json!({"schluessel": "o", "raum": "R", "klasse": "a"})),
            "einst.kennung_form",
        ),
        (
            regel(json!({"schluessel": "r", "ordner": "a", "kennzeichen": "K", "klasse": "a"})),
            "einst.kennung_form",
        ),
        (
            mit(
                "schreiben",
                json!({"regeln": [
                    {"schluessel": "r", "ordner": "a", "klasse": "a"},
                    {"schluessel": "r", "ordner": "b", "klasse": "a"}
                ]}),
            ),
            "einst.kennung_doppelt",
        ),
        (
            mit(
                "orte",
                json!([
                    {"schluessel": "o-1", "raum": "r", "ordner": "a", "klasse": "a"},
                    {"schluessel": "o-2", "raum": "r", "ordner": "a", "klasse": "b"}
                ]),
            ),
            "einst.kennung_doppelt",
        ),
        (
            regel(json!({"schluessel": "r", "ordner": "a", "klasse": "d"})),
            "einst.klasse_unbekannt",
        ),
        (
            ort(json!({"schluessel": "o", "raum": "r", "klasse": "d"})),
            "einst.klasse_unbekannt",
        ),
        (
            mit("schreiben", json!({"vorbelegung_mensch": "Auto"})),
            "einst.vorbelegung_unbekannt",
        ),
        (
            regel(json!({"schluessel": "r", "ordner": "a/../b", "klasse": "a"})),
            "einst.ordner_form",
        ),
        (
            ort(json!({"schluessel": "o", "raum": "r", "ordner": "/a", "klasse": "a"})),
            "einst.ordner_form",
        ),
    ];
    for (datei, soll) in &faelle {
        assert_eq!(code(datei), *soll, "{datei}");
    }
}

#[test]
fn version_2_knows_neither_field() {
    let mut zwei = mit("orte", json!([]));
    zwei["fassung"] = json!(2);
    assert_eq!(code(&zwei), "einst.schluessel_unbekannt");
    let mut zwei = mit("schreiben", json!({}));
    zwei["fassung"] = json!(2);
    assert_eq!(code(&zwei), "einst.schluessel_unbekannt");
}

#[test]
fn the_limits_are_1024_rules_and_1024_places() {
    let regeln = |n: usize| {
        let liste: Vec<Value> = (0..n)
            .map(|i| json!({"schluessel": format!("r{i}"), "ordner": "a", "klasse": "a"}))
            .collect();
        mit("schreiben", json!({ "regeln": liste }))
    };
    let orte = |n: usize| {
        let liste: Vec<Value> = (0..n)
            .map(|i| json!({"schluessel": format!("o{i}"), "raum": format!("r{i}"), "klasse": "a"}))
            .collect();
        mit("orte", json!(liste))
    };
    assert_eq!(code(&regeln(1024)), "ok");
    assert_eq!(code(&regeln(1025)), "einst.anzahl");
    assert_eq!(code(&orte(1024)), "ok");
    assert_eq!(code(&orte(1025)), "einst.anzahl");
}
