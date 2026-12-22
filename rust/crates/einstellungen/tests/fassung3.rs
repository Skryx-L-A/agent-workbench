//! Outside tests of version 3 of contract 2: the field `leseklassen`, the switches `ziel_oeffentlich` and `protokoll_pfad_voll`
//! of a route and the field `herabstufen`. The case files of `rust/spec/einstellungen` fix the codes; these tests pin the edges and the typed view
//! that a single case cannot cover.

use einstellungen::{Leseebene, Routenart, lesen};
use serde_json::{Value, json};

const PS_A: &str = "ps_0123456789abcdef0123456789abcdef";
const NAME: &str = "https://gateway.firma.example:8443/v1";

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

fn code_text(text: &str) -> &'static str {
    match lesen(text.as_bytes()) {
        Ok(_) => "ok",
        Err(fehler) => fehler.code(),
    }
}

fn code(wert: &Value) -> &'static str {
    code_text(&wert.to_string())
}

fn mit(feld: &str, wert: Value) -> Value {
    let mut datei = basis();
    datei[feld] = wert;
    datei
}

fn mit_eintrag(ebene: &str, wer: &str, klasse: &str) -> Value {
    mit(
        "leseklassen",
        json!([{"ebene": ebene, "wer": wer, "klasse": klasse}]),
    )
}

fn mit_oeffentlich(route: usize, wert: Value, ziel: &str) -> Value {
    let mut datei = basis();
    datei["routen"][1]["ziel"] = json!(ziel);
    datei["routen"][route]["ziel_oeffentlich"] = wert;
    datei
}

fn gelesen(datei: &Value) -> einstellungen::Einstellungen {
    lesen(datei.to_string().as_bytes()).expect("the file is valid")
}

/// The file as compact text with `fassung` replaced by the number as written.
fn mit_fassung_text(datei: &Value, zahl: &str) -> String {
    let text = datei.to_string();
    assert!(text.contains("\"fassung\":3"));
    text.replacen("\"fassung\":3", &format!("\"fassung\":{zahl}"), 1)
}

#[test]
fn the_version_of_the_form_follows_the_number_of_fassung() {
    assert_eq!(gelesen(&basis()).fassung(), 3);
    // `3.0` and its spellings are no integers (stage 6), but they have the form of version 3: `leseklassen` is no unknown key
    let mit_feld = mit("leseklassen", json!([]));
    for zahl in ["3.0", "3e0", "30e-1", "3.00"] {
        assert_eq!(
            code_text(&mit_fassung_text(&mit_feld, zahl)),
            "einst.typ_falsch",
            "{zahl}"
        );
    }
    // `2.0` has the form of version 2 and so does not know `leseklassen`; stage 3 comes before stage 6
    assert_eq!(
        code_text(&mit_fassung_text(&mit_feld, "2.0")),
        "einst.schluessel_unbekannt"
    );
    // no number with the value 2 or 3: the form of version 1 does not know `netzziele`, and stage 3 comes first
    for zahl in ["4", "4.0", "2.5", "3.5", "0"] {
        assert_eq!(
            code_text(&mit_fassung_text(&basis(), zahl)),
            "einst.schluessel_unbekannt",
            "{zahl}"
        );
    }
    assert_eq!(
        code(&mit("fassung", json!(4))),
        "einst.schluessel_unbekannt"
    );
}

#[test]
fn a_number_beside_the_known_versions_is_an_unknown_version() {
    // a file in the form of version 1 shows stage 7 when nothing is below stage 7
    let datei = |fassung: Value| {
        let mut datei = basis_1();
        datei["fassung"] = fassung;
        datei
    };
    assert_eq!(code(&datei(json!(1))), "ok");
    assert_eq!(code(&datei(json!(4))), "einst.fassung_unbekannt");
    assert_eq!(code(&datei(json!(0))), "einst.fassung_unbekannt");
    assert_eq!(code(&datei(json!(-3))), "einst.fassung_unbekannt");
    assert_eq!(code(&datei(json!(30))), "einst.fassung_unbekannt");
    assert_eq!(code(&datei(json!("3"))), "einst.typ_falsch");
    assert_eq!(code(&datei(json!(null))), "einst.typ_falsch");
}

/// A valid file of version 1: no `ziel`, `modell` and `netzziele`.
fn basis_1() -> Value {
    json!({
        "fassung": 1,
        "klassen": ["a", "b"],
        "routen": [
            {"schluessel": "c", "art": "cloud", "klasse": "a"},
            {"schluessel": "l", "art": "lokal", "klasse": "b"}
        ],
        "kunden": [],
        "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []}
    })
}

#[test]
fn version_1_and_2_know_none_of_the_new_fields() {
    let eins = basis_1();
    let mut zwei = basis();
    zwei["fassung"] = json!(2);
    assert_eq!(code(&eins), "ok");
    assert_eq!(code(&zwei), "ok");
    assert_eq!(gelesen(&eins).fassung(), 1);
    assert_eq!(gelesen(&zwei).fassung(), 2);
    for datei in [&eins, &zwei] {
        for (feld, wert) in [
            ("leseklassen", json!([])),
            ("herabstufen", json!({"an": true})),
            ("geteilte_raeume", json!({"an": true})),
        ] {
            let mut mit_feld = datei.clone();
            mit_feld[feld] = wert;
            assert_eq!(code(&mit_feld), "einst.schluessel_unbekannt", "{feld}");
        }
        for schalter in ["ziel_oeffentlich", "protokoll_pfad_voll"] {
            for route in [0, 1] {
                let mut mit_schalter = datei.clone();
                mit_schalter["routen"][route][schalter] = json!(false);
                assert_eq!(
                    code(&mit_schalter),
                    "einst.schluessel_unbekannt",
                    "{schalter}"
                );
            }
        }
    }
    // a file of version 2 has no reading class and no switch
    let datei = gelesen(&zwei);
    assert_eq!(datei.leseklassen(), []);
    assert!(!datei.herabstufen_an());
    assert!(!datei.geteilte_raeume_an());
    assert!(datei.routen().iter().all(|r| !r.ziel_oeffentlich()));
    assert!(datei.routen().iter().all(|r| !r.protokoll_pfad_voll()));
    assert!(
        gelesen(&eins)
            .routen()
            .iter()
            .all(|r| !r.protokoll_pfad_voll())
    );
}

#[test]
fn the_reading_classes_come_out_in_the_order_of_the_file() {
    let datei = mit(
        "leseklassen",
        json!([
            {"ebene": "gruppe", "wer": "g-b", "klasse": "b"},
            {"ebene": "nutzer", "wer": PS_A, "klasse": "a"},
            {"ebene": "gruppe", "wer": PS_A, "klasse": "a"}
        ]),
    );
    let eingelesen = gelesen(&datei);
    let liste = eingelesen.leseklassen();
    assert_eq!(liste.len(), 3);
    assert_eq!(
        (liste[0].ebene(), liste[0].wer(), liste[0].klasse()),
        (Leseebene::Gruppe, "g-b", "b")
    );
    assert_eq!(
        (liste[1].ebene(), liste[1].wer(), liste[1].klasse()),
        (Leseebene::Nutzer, PS_A, "a")
    );
    assert_eq!(
        (liste[2].ebene(), liste[2].wer(), liste[2].klasse()),
        (Leseebene::Gruppe, PS_A, "a")
    );
    // absent and empty: nobody reads
    assert_eq!(gelesen(&basis()).leseklassen(), []);
    let leer = mit("leseklassen", json!([]));
    assert_eq!(gelesen(&leer).leseklassen(), []);
}

#[test]
fn the_level_has_its_words() {
    assert_eq!(Leseebene::Nutzer.kennung(), "nutzer");
    assert_eq!(Leseebene::Gruppe.kennung(), "gruppe");
    assert_eq!(Leseebene::aus_wert("nutzer"), Some(Leseebene::Nutzer));
    assert_eq!(Leseebene::aus_wert("gruppe"), Some(Leseebene::Gruppe));
    assert_eq!(Leseebene::aus_wert("Nutzer"), None);
    assert_eq!(Leseebene::aus_wert("firma"), None);
    assert_eq!(Leseebene::aus_wert(""), None);
}

#[test]
fn the_entries_of_the_reading_classes_are_checked_stage_by_stage() {
    assert_eq!(code(&mit_eintrag("nutzer", PS_A, "a")), "ok");
    assert_eq!(code(&mit_eintrag("gruppe", "g-a", "b")), "ok");
    // stage 3, 5, 6 inside an entry
    let eintrag = |wert: Value| code(&mit("leseklassen", json!([wert])));
    assert_eq!(
        eintrag(json!({"ebene": "gruppe", "wer": "g", "klasse": "a", "x": 1})),
        "einst.schluessel_unbekannt"
    );
    assert_eq!(
        eintrag(json!({"wer": "g", "klasse": "a"})),
        "einst.schluessel_fehlt"
    );
    assert_eq!(
        eintrag(json!({"ebene": "gruppe", "klasse": "a"})),
        "einst.schluessel_fehlt"
    );
    assert_eq!(
        eintrag(json!({"ebene": "gruppe", "wer": "g"})),
        "einst.schluessel_fehlt"
    );
    assert_eq!(
        eintrag(json!({"ebene": 1, "wer": "g", "klasse": "a"})),
        "einst.typ_falsch"
    );
    assert_eq!(
        eintrag(json!({"ebene": "gruppe", "wer": 1, "klasse": "a"})),
        "einst.typ_falsch"
    );
    assert_eq!(
        eintrag(json!({"ebene": "gruppe", "wer": "g", "klasse": 1})),
        "einst.typ_falsch"
    );
    assert_eq!(eintrag(json!(null)), "einst.typ_falsch");
    assert_eq!(eintrag(json!([])), "einst.typ_falsch");
    // stage 9: the form of `wer` and `klasse`, also the length
    assert_eq!(code(&mit_eintrag("gruppe", &"g".repeat(64), "a")), "ok");
    assert_eq!(
        code(&mit_eintrag("gruppe", &"g".repeat(65), "a")),
        "einst.kennung_form"
    );
    assert_eq!(code(&mit_eintrag("gruppe", "", "a")), "einst.kennung_form");
    assert_eq!(code(&mit_eintrag("gruppe", "g", "")), "einst.kennung_form");
    // stage 12: the class stands in `klassen`
    assert_eq!(
        code(&mit_eintrag("gruppe", "g", "c")),
        "einst.klasse_unbekannt"
    );
    // stage 38 and 39
    assert_eq!(
        code(&mit_eintrag("firma", "g", "a")),
        "einst.leseklasse_ebene"
    );
    assert_eq!(code(&mit_eintrag("", "g", "a")), "einst.leseklasse_ebene");
    assert_eq!(
        code(&mit_eintrag("nutzer", "konto-a", "a")),
        "einst.leseklasse_pseudonym"
    );
    assert_eq!(
        code(&mit_eintrag("nutzer", &format!("{PS_A}0"), "a")),
        "einst.leseklasse_pseudonym"
    );
    // a pseudonym as the key of a group is only a key
    assert_eq!(code(&mit_eintrag("gruppe", "konto-a", "a")), "ok");
}

#[test]
fn a_duplicate_pair_needs_the_same_level_and_the_same_key() {
    let liste = |a: (&str, &str), b: (&str, &str)| {
        code(&mit(
            "leseklassen",
            json!([
                {"ebene": a.0, "wer": a.1, "klasse": "a"},
                {"ebene": b.0, "wer": b.1, "klasse": "b"}
            ]),
        ))
    };
    assert_eq!(
        liste(("gruppe", "g"), ("gruppe", "g")),
        "einst.kennung_doppelt"
    );
    assert_eq!(liste(("gruppe", "g"), ("nutzer", PS_A)), "ok");
    assert_eq!(liste(("gruppe", "g"), ("gruppe", "h")), "ok");
    assert_eq!(liste(("gruppe", PS_A), ("nutzer", PS_A)), "ok");
    // two unknown levels with the same key are a duplicate of text, an unknown level beside `gruppe` is none
    assert_eq!(
        liste(("firma", "g"), ("firma", "g")),
        "einst.kennung_doppelt"
    );
    assert_eq!(
        liste(("firma", "g"), ("gruppe", "g")),
        "einst.leseklasse_ebene"
    );
}

#[test]
fn the_list_of_the_reading_classes_ends_at_1024() {
    let liste = |zahl: usize| {
        let eintraege: Vec<Value> = (0..zahl)
            .map(|i| json!({"ebene": "gruppe", "wer": format!("g-{i}"), "klasse": "a"}))
            .collect();
        mit("leseklassen", Value::Array(eintraege))
    };
    assert_eq!(code(&liste(0)), "ok");
    assert_eq!(code(&liste(1)), "ok");
    // the compact text of 1024 entries stays below the limit of the file (stage 1)
    assert_eq!(code(&liste(1024)), "ok");
    assert_eq!(code(&liste(1025)), "einst.anzahl");
}

#[test]
fn the_switch_at_a_route_follows_the_rules_of_stage_40() {
    // on, at a local route with a name
    let an = gelesen(&mit_oeffentlich(1, json!(true), NAME));
    assert!(an.routen()[1].ziel_oeffentlich());
    assert!(!an.routen()[0].ziel_oeffentlich());
    assert_eq!(an.routen()[1].art(), Routenart::Lokal);
    // off everywhere
    for (route, ziel) in [(0, NAME), (1, NAME), (1, "http://127.0.0.1:11434/v1")] {
        let aus = gelesen(&mit_oeffentlich(route, json!(false), ziel));
        assert!(aus.routen().iter().all(|r| !r.ziel_oeffentlich()));
    }
    // on at a cloud route, at an IPv4 target (also private and loopback)
    assert_eq!(
        code(&mit_oeffentlich(0, json!(true), NAME)),
        "einst.oeffentlich_ohne_name"
    );
    for ziel in [
        "http://127.0.0.1:11434/v1",
        "https://10.1.2.3:8443/v1",
        "https://192.168.0.1:443/v1",
        "https://172.16.0.9:443/v1",
    ] {
        assert_eq!(
            code(&mit_oeffentlich(1, json!(true), ziel)),
            "einst.oeffentlich_ohne_name",
            "{ziel}"
        );
    }
    // a name that starts with digits is still a name
    assert_eq!(
        code(&mit_oeffentlich(
            1,
            json!(true),
            "https://10.firma.example:443/v1"
        )),
        "ok"
    );
    // the type: only a boolean
    for wert in [json!("ja"), json!(null), json!(1), json!([]), json!({})] {
        assert_eq!(
            code(&mit_oeffentlich(1, wert.clone(), NAME)),
            "einst.typ_falsch",
            "{wert}"
        );
    }
}

fn mit_pfad_voll(route: usize, wert: Value) -> Value {
    let mut datei = basis();
    datei["routen"][route]["protokoll_pfad_voll"] = wert;
    datei
}

#[test]
fn the_switch_protokoll_pfad_voll_holds_at_every_route_without_a_stage_of_its_own() {
    // on at the local route only, then at the cloud route only: the view follows the route
    let lokal = gelesen(&mit_pfad_voll(1, json!(true)));
    assert!(lokal.routen()[1].protokoll_pfad_voll());
    assert!(!lokal.routen()[0].protokoll_pfad_voll());
    let cloud = gelesen(&mit_pfad_voll(0, json!(true)));
    assert!(cloud.routen()[0].protokoll_pfad_voll());
    assert!(!cloud.routen()[1].protokoll_pfad_voll());
    assert_eq!(cloud.routen()[0].art(), Routenart::Cloud);
    // off and absent are the same
    for route in [0, 1] {
        let aus = gelesen(&mit_pfad_voll(route, json!(false)));
        assert!(aus.routen().iter().all(|r| !r.protokoll_pfad_voll()));
    }
    assert!(
        gelesen(&basis())
            .routen()
            .iter()
            .all(|r| !r.protokoll_pfad_voll())
    );
    // the switch changes no other switch of the route
    let mut beide = mit_oeffentlich(1, json!(true), NAME);
    beide["routen"][1]["protokoll_pfad_voll"] = json!(true);
    let beide = gelesen(&beide);
    assert!(beide.routen()[1].ziel_oeffentlich());
    assert!(beide.routen()[1].protokoll_pfad_voll());
    assert!(!lokal.routen()[1].ziel_oeffentlich());
    assert!(!lokal.routen()[1].eingeschraenktes_token());
    // the type: only a boolean, at either route
    for route in [0, 1] {
        for wert in [
            json!("ja"),
            json!("true"),
            json!(null),
            json!(1),
            json!(0),
            json!([]),
            json!({}),
        ] {
            assert_eq!(
                code(&mit_pfad_voll(route, wert.clone())),
                "einst.typ_falsch",
                "{route} {wert}"
            );
        }
    }
    // stage 3 before the type, stage 6 before stage 40
    let mut datei = mit_pfad_voll(1, json!("ja"));
    datei["routen"][1]["protokoll_pfad"] = json!(true);
    assert_eq!(code(&datei), "einst.schluessel_unbekannt");
    let mut datei = mit_pfad_voll(0, json!("ja"));
    datei["routen"][0]["ziel_oeffentlich"] = json!(true);
    assert_eq!(code(&datei), "einst.typ_falsch");
    let mut datei = mit_pfad_voll(0, json!(true));
    datei["routen"][0]["ziel_oeffentlich"] = json!(true);
    assert_eq!(code(&datei), "einst.oeffentlich_ohne_name");
}

#[test]
fn the_switch_herabstufen_is_on_only_when_the_file_says_so() {
    assert!(gelesen(&mit("herabstufen", json!({"an": true}))).herabstufen_an());
    assert!(!gelesen(&mit("herabstufen", json!({"an": false}))).herabstufen_an());
    assert!(!gelesen(&basis()).herabstufen_an());
    let fehler = |wert: Value| code(&mit("herabstufen", wert));
    assert_eq!(fehler(json!(null)), "einst.typ_falsch");
    assert_eq!(fehler(json!(true)), "einst.typ_falsch");
    assert_eq!(fehler(json!("an")), "einst.typ_falsch");
    assert_eq!(fehler(json!([])), "einst.typ_falsch");
    assert_eq!(fehler(json!({})), "einst.schluessel_fehlt");
    assert_eq!(fehler(json!({"an": null})), "einst.typ_falsch");
    assert_eq!(fehler(json!({"an": 1})), "einst.typ_falsch");
    assert_eq!(fehler(json!({"an": "true"})), "einst.typ_falsch");
    assert_eq!(
        fehler(json!({"an": true, "arten": []})),
        "einst.schluessel_unbekannt"
    );
    assert_eq!(fehler(json!({"arten": []})), "einst.schluessel_unbekannt");
}

#[test]
fn the_switch_geteilte_raeume_is_on_only_when_the_file_says_so() {
    assert!(gelesen(&mit("geteilte_raeume", json!({"an": true}))).geteilte_raeume_an());
    assert!(!gelesen(&mit("geteilte_raeume", json!({"an": false}))).geteilte_raeume_an());
    assert!(!gelesen(&basis()).geteilte_raeume_an());
    assert!(!gelesen(&mit("herabstufen", json!({"an": true}))).geteilte_raeume_an());
    let fehler = |wert: Value| code(&mit("geteilte_raeume", wert));
    assert_eq!(fehler(json!(null)), "einst.typ_falsch");
    assert_eq!(fehler(json!(true)), "einst.typ_falsch");
    assert_eq!(fehler(json!("an")), "einst.typ_falsch");
    assert_eq!(fehler(json!([])), "einst.typ_falsch");
    assert_eq!(fehler(json!({})), "einst.schluessel_fehlt");
    assert_eq!(fehler(json!({"an": null})), "einst.typ_falsch");
    assert_eq!(fehler(json!({"an": 1})), "einst.typ_falsch");
    assert_eq!(fehler(json!({"an": "true"})), "einst.typ_falsch");
    assert_eq!(
        fehler(json!({"an": true, "zielraeume": []})),
        "einst.schluessel_unbekannt"
    );
}

#[test]
fn the_new_stages_come_in_the_order_of_the_contract() {
    // stage 12 before 38, 38 before 39, 39 before 40
    let datei = mit_eintrag("firma", "g", "geheim");
    assert_eq!(code(&datei), "einst.klasse_unbekannt");
    let datei = mit(
        "leseklassen",
        json!([
            {"ebene": "nutzer", "wer": "konto", "klasse": "a"},
            {"ebene": "firma", "wer": "g", "klasse": "a"}
        ]),
    );
    assert_eq!(code(&datei), "einst.leseklasse_ebene");
    let mut datei = mit_eintrag("nutzer", "konto", "a");
    datei["routen"][0]["ziel_oeffentlich"] = json!(true);
    assert_eq!(code(&datei), "einst.leseklasse_pseudonym");
    // stage 3 before everything, the switch of a route in the form of version 3
    let mut datei = mit_oeffentlich(1, json!(true), NAME);
    datei["routen"][1]["ziel_oeffentlich_x"] = json!(true);
    assert_eq!(code(&datei), "einst.schluessel_unbekannt");
    // the other rules of version 3 stay: a block of version 2 is read in a file of version 3
    let datei = mit(
        "effort",
        json!({"grenzen": [{"harness": "pi", "erlaubt": ["off"]}]}),
    );
    assert_eq!(code(&datei), "ok");
    let datei = mit(
        "effort",
        json!({"grenzen": [{"harness": "pi", "erlaubt": ["none"]}]}),
    );
    assert_eq!(code(&datei), "einst.effort_wert");
}
