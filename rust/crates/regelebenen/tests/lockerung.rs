//! The catalogue functions of the writing way of `werte` (contract `rust/spec/regelebenen/README.md`, 15.12.3 stage H10 and
//! 15.12.7): the check of a value without the settings file and the decision whether a change of the level `firma` loosens.

use regelebenen::katalog::{
    self, Eintrag, LOCKER_AN, LOCKER_HOEHER, STRENGER_AN, klassen_im_wert, lockert_firma,
    wert_der_form,
};
use serde_json::{Value, json};

fn e(schluessel: &str) -> &'static Eintrag {
    katalog::eintrag(schluessel).expect("a key of the catalogue")
}

fn lockert(schluessel: &str, alt: &Value, neu: &Value) -> bool {
    lockert_firma(e(schluessel), Some(alt), Some(neu))
}

#[test]
fn klassen_aus_dem_wert() {
    assert_eq!(
        klassen_im_wert(
            e("harnesses"),
            &json!({"intern": ["claude"], "kundendaten": []})
        ),
        ["intern", "kundendaten"]
    );
    assert_eq!(
        klassen_im_wert(
            e("effort.grenzen"),
            &json!([
                {"harness": "claude", "klasse": "intern", "erlaubt": ["low"]},
                {"harness": "pi", "erlaubt": ["low"]},
                {"harness": "copilot", "klasse": "intern", "erlaubt": ["low"]}
            ])
        ),
        ["intern"]
    );
    assert_eq!(
        klassen_im_wert(
            e("modellklassen"),
            &json!([{"anbieter": "a", "klassen": ["oeffentlich", "intern"]}, {"anbieter": "b", "klassen": ["intern"]}])
        ),
        ["oeffentlich", "intern"]
    );
    assert_eq!(
        klassen_im_wert(e("optionen.lokale_ca"), &json!(true)),
        Vec::<String>::new()
    );
    assert!(
        klassen_im_wert(e("harnesses"), &json!([])).is_empty(),
        "no object"
    );
}

#[test]
fn form_ohne_einstellungsdatei() {
    for (k, gut) in [
        ("optionen.lokale_ca", json!(true)),
        ("aufsicht.freigabefrist_ms", json!(30_000)),
        ("harnesses", json!({"intern": ["claude", "pi"]})),
        (
            "effort.grenzen",
            json!([{"harness": "copilot", "klasse": "kundendaten", "erlaubt": ["low"]}]),
        ),
        ("gate.sperrliste", json!(["rm -rf"])),
        (
            "modellklassen",
            json!([{"anbieter": "a", "klassen": ["intern"]}]),
        ),
        (
            "modellfreigabe",
            json!([{"anbieter": "a", "neue_modelle": "sofort"}, {"anbieter": "a", "modell": "m", "freigegeben": false}]),
        ),
        ("kosten.budgets", json!([{"projekt": "p", "grenze": 5}])),
    ] {
        assert!(wert_der_form(e(k), &gut), "{k}: {gut}");
    }
    for (k, schlecht) in [
        ("optionen.lokale_ca", json!("an")),
        ("optionen.lokale_ca", Value::Null),
        ("aufsicht.freigabefrist_ms", json!(0)),
        ("aufsicht.freigabefrist_ms", json!(86_400_001)),
        ("harnesses", json!({"intern": ["kein-harness"]})),
        (
            "effort.grenzen",
            json!([{"harness": "copilot", "erlaubt": []}]),
        ),
        ("gate.sperrliste", json!(["a", "a"])),
        (
            "modellklassen",
            json!([{"anbieter": "a", "klassen": ["intern", "intern"]}]),
        ),
        (
            "modellfreigabe",
            json!([{"anbieter": "a", "neue_modelle": "sofort", "modell": "m"}]),
        ),
        (
            "kosten.budgets",
            json!([{"projekt": "p", "kunde": "k", "grenze": 5}]),
        ),
    ] {
        assert!(!wert_der_form(e(k), &schlecht), "{k}: {schlecht}");
    }
}

#[test]
fn gleicher_wert_ist_nie_lockerung() {
    for eintrag in &katalog::KATALOG {
        let v = eintrag.vorgabe.wert();
        assert!(
            !lockert_firma(eintrag, Some(&v), Some(&v)),
            "{}",
            eintrag.schluessel
        );
        assert!(
            !lockert_firma(eintrag, None, Some(&v)),
            "{}: default",
            eintrag.schluessel
        );
        assert!(
            !lockert_firma(eintrag, None, None),
            "{}",
            eintrag.schluessel
        );
    }
}

#[test]
fn schalter_je_richtung() {
    for k in STRENGER_AN {
        assert!(lockert(k, &json!(true), &json!(false)), "{k}");
        assert!(!lockert(k, &json!(false), &json!(true)), "{k}");
    }
    for k in LOCKER_AN {
        assert!(lockert(k, &json!(false), &json!(true)), "{k}");
        assert!(!lockert(k, &json!(true), &json!(false)), "{k}");
    }
    // not decided: every change counts as a loosening
    for k in [
        "optionen.copilot_eingeschraenktes_token",
        "kosten.auswertung",
    ] {
        assert!(lockert(k, &json!(false), &json!(true)), "{k}");
        assert!(lockert(k, &json!(true), &json!(false)), "{k}");
    }
    // withdrawal: the default counts (`kosten.mitschreiben` is on by default)
    assert!(!lockert_firma(
        e("kosten.mitschreiben"),
        Some(&json!(false)),
        None
    ));
    assert!(!lockert_firma(
        e("optionen.lokale_ca"),
        Some(&json!(false)),
        Some(&Value::Null)
    ));
    assert!(lockert_firma(
        e("optionen.lokale_ca"),
        None,
        Some(&json!(true))
    ));
}

#[test]
fn fristen_nur_laenger_ist_lockerung() {
    for k in LOCKER_HOEHER {
        assert!(lockert(k, &json!(60_000), &json!(60_001)), "{k}");
        assert!(!lockert(k, &json!(60_000), &json!(1)), "{k}");
    }
    assert!(lockert_firma(
        e("aufsicht.einloesefrist_ms"),
        None,
        Some(&json!(300_001))
    ));
    assert!(!lockert_firma(
        e("aufsicht.einloesefrist_ms"),
        None,
        Some(&json!(299_999))
    ));
}

#[test]
fn listen_je_klasse() {
    let alt = json!({"intern": ["claude", "pi"], "kundendaten": ["pi"]});
    assert!(!lockert(
        "harnesses",
        &alt,
        &json!({"intern": ["claude"], "kundendaten": ["pi"]})
    ));
    assert!(
        !lockert(
            "harnesses",
            &alt,
            &json!({"intern": ["claude", "pi"], "kundendaten": ["pi"], "oeffentlich": []})
        ),
        "a new class with a list narrows"
    );
    assert!(lockert(
        "harnesses",
        &alt,
        &json!({"intern": ["claude", "pi", "copilot"], "kundendaten": ["pi"]})
    ));
    assert!(
        lockert("harnesses", &alt, &json!({"intern": ["claude", "pi"]})),
        "a class without a list is open"
    );
    assert!(
        lockert_firma(e("harnesses"), Some(&alt), None),
        "back to the default {{}}: open"
    );
    assert!(
        !lockert_firma(e("modelle"), None, Some(&json!({"intern": ["m"]}))),
        "from open to a list"
    );
}

#[test]
fn sperrliste_und_server() {
    assert!(!lockert(
        "gate.sperrliste",
        &json!(["a"]),
        &json!(["a", "b"])
    ));
    assert!(lockert(
        "gate.sperrliste",
        &json!(["a", "b"]),
        &json!(["b"])
    ));
    assert!(lockert("gate.mcp", &json!(["s1"]), &json!(["s1", "s2"])));
    assert!(!lockert("gate.mcp", &json!(["s1", "s2"]), &json!(["s2"])));
}

#[test]
fn modellklassen_je_paar() {
    let alt = json!([
        {"anbieter": "a", "klassen": ["oeffentlich"]},
        {"anbieter": "a", "modell": "m1", "klassen": ["oeffentlich", "intern"]}
    ]);
    let mit = |x: Value| {
        let mut l = alt.as_array().expect("list").clone();
        l.push(x);
        Value::Array(l)
    };
    assert!(
        lockert(
            "modellklassen",
            &alt,
            &mit(json!({"anbieter": "b", "klassen": ["intern"]}))
        ),
        "a new pair with a class"
    );
    assert!(
        !lockert(
            "modellklassen",
            &alt,
            &mit(json!({"anbieter": "b", "klassen": []}))
        ),
        "a new pair without a class"
    );
    assert!(
        lockert(
            "modellklassen",
            &alt,
            &json!([{"anbieter": "a", "klassen": ["oeffentlich"]}])
        ),
        "a model entry goes: its model falls back to its provider"
    );
    assert!(
        !lockert(
            "modellklassen",
            &alt,
            &json!([{"anbieter": "a", "modell": "m1", "klassen": ["oeffentlich"]}])
        ),
        "the provider entry goes and the model narrows"
    );
    assert!(lockert(
        "modellklassen",
        &alt,
        &json!([{"anbieter": "a", "klassen": ["oeffentlich", "intern"]}, {"anbieter": "a", "modell": "m1", "klassen": ["intern"]}])
    ));
}

#[test]
fn modellfreigabe_je_paar() {
    let alt = json!([
        {"anbieter": "a", "neue_modelle": "nach_freigabe"},
        {"anbieter": "a", "modell": "m1", "freigegeben": true}
    ]);
    assert!(
        klassen_im_wert(e("modellfreigabe"), &alt).is_empty(),
        "the release names no class"
    );
    assert!(
        lockert(
            "modellfreigabe",
            &alt,
            &json!([{"anbieter": "a", "neue_modelle": "sofort"}, {"anbieter": "a", "modell": "m1", "freigegeben": true}])
        ),
        "the provider releases every new model"
    );
    assert!(
        lockert(
            "modellfreigabe",
            &alt,
            &json!([{"anbieter": "a", "neue_modelle": "nach_freigabe"}, {"anbieter": "a", "modell": "m1", "freigegeben": true},
                    {"anbieter": "b", "modell": "m1", "freigegeben": true}])
        ),
        "the same model at another provider is a release of its own"
    );
    assert!(
        !lockert(
            "modellfreigabe",
            &alt,
            &json!([{"anbieter": "a", "modell": "m1", "freigegeben": false}])
        ),
        "a withdrawal narrows"
    );
    assert!(
        !lockert("modellfreigabe", &alt, &json!([])),
        "without entries nothing is released"
    );
    assert!(lockert("modellfreigabe", &alt, &json!({})));
}

#[test]
fn budgets_und_unentschiedene_arten() {
    let alt = json!([{"projekt": "p", "grenze": 10}, {"kunde": "k", "grenze": 5}]);
    assert!(!lockert(
        "kosten.budgets",
        &alt,
        &json!([{"projekt": "p", "grenze": 9}, {"kunde": "k", "grenze": 5}])
    ));
    assert!(!lockert(
        "kosten.budgets",
        &alt,
        &json!([{"projekt": "p", "grenze": 10}, {"kunde": "k", "grenze": 5}, {"projekt": "q", "grenze": 1}])
    ));
    assert!(lockert(
        "kosten.budgets",
        &alt,
        &json!([{"projekt": "p", "grenze": 11}, {"kunde": "k", "grenze": 5}])
    ));
    assert!(lockert(
        "kosten.budgets",
        &alt,
        &json!([{"projekt": "p", "grenze": 10}])
    ));
    // fail closed: the limits of the effort, prices and customers loosen with every change
    let grenze = json!([{"harness": "copilot", "erlaubt": ["low", "medium"]}]);
    let enger = json!([{"harness": "copilot", "erlaubt": ["low"]}]);
    assert!(lockert("effort.grenzen", &grenze, &enger));
    assert!(lockert("kosten.kunden", &json!({}), &json!({"p": "k"})));
}

fn le(ebene: &str, wer: &str, klasse: &str) -> Value {
    json!({"ebene": ebene, "wer": wer, "klasse": klasse})
}

/// `leseklassen` (G4, Nachtrag 16.12.2026): a new reader and another class loosen, an entry of a group that goes narrows, an entry of
/// a person that goes narrows only while no group reads. Each loosening has its narrowing as the counter-check.
#[test]
fn leseklassen_neuer_leser_und_hoehere_klasse() {
    let alt = json!([
        le("gruppe", "g-eins", "intern"),
        le("nutzer", "a", "oeffentlich")
    ]);
    for (neu, warum) in [
        (
            json!([
                le("gruppe", "g-eins", "intern"),
                le("nutzer", "a", "oeffentlich"),
                le("nutzer", "b", "oeffentlich")
            ]),
            "a new person reads",
        ),
        (
            json!([
                le("gruppe", "g-eins", "intern"),
                le("gruppe", "g-zwei", "oeffentlich"),
                le("nutzer", "a", "oeffentlich")
            ]),
            "a new group reads",
        ),
        (
            json!([
                le("gruppe", "g-eins", "intern"),
                le("nutzer", "a", "kundendaten")
            ]),
            "another class of a person",
        ),
        (
            json!([
                le("gruppe", "g-eins", "kundendaten"),
                le("nutzer", "a", "oeffentlich")
            ]),
            "another class of a group",
        ),
        (
            json!([le("gruppe", "g-eins", "intern")]),
            "the person falls back to the class of the groups",
        ),
        (json!({"a": "intern"}), "no list"),
        (
            json!([{"ebene": "nutzer", "wer": "a"}]),
            "an entry without a class",
        ),
    ] {
        assert!(lockert("leseklassen", &alt, &neu), "{warum}");
        assert!(
            katalog::leseklassen_lockert(&alt, &neu),
            "{warum}: the same rule"
        );
    }
    for (neu, warum) in [
        (
            json!([le("nutzer", "a", "oeffentlich")]),
            "the entry of a group goes",
        ),
        (json!([]), "nobody reads"),
        (
            json!([
                le("nutzer", "a", "oeffentlich"),
                le("gruppe", "g-eins", "intern")
            ]),
            "the same entries in another order",
        ),
        (alt.clone(), "the same value"),
    ] {
        assert!(!lockert("leseklassen", &alt, &neu), "{warum}");
    }
    // without a group the entry of a person that goes narrows; with a group that reads it loosens (counter-check)
    let nur_nutzer = json!([
        le("nutzer", "a", "oeffentlich"),
        le("nutzer", "b", "intern")
    ]);
    assert!(!lockert(
        "leseklassen",
        &nur_nutzer,
        &json!([le("nutzer", "a", "oeffentlich")])
    ));
    assert!(lockert(
        "leseklassen",
        &json!([
            le("nutzer", "a", "oeffentlich"),
            le("nutzer", "b", "intern"),
            le("gruppe", "g", "intern")
        ]),
        &json!([
            le("nutzer", "a", "oeffentlich"),
            le("gruppe", "g", "intern")
        ])
    ));
    // no value stands for the default, the empty list
    assert!(lockert_firma(e("leseklassen"), None, Some(&alt)));
    assert!(!lockert_firma(
        e("leseklassen"),
        Some(&alt),
        Some(&Value::Null)
    ));
    assert!(!lockert_firma(e("leseklassen"), None, Some(&json!([]))));
}
