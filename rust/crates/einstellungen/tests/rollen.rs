//! Outside tests of version 3 of contract 2, fields `rollen` and `gruppen`. The case files of `rust/spec/einstellungen` fix the codes;
//! these tests pin the typed view (who is admin, which groups a person stands in) and the edges that a single case cannot cover.
//! Every accessor is read both ways: the person who must come out and the person who must not.

use einstellungen::{Einstellungen, Rolle, lesen};
use serde_json::{Value, json};

fn ps(i: u32) -> String {
    format!("ps_{i:032x}")
}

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

fn mit(feld: &str, wert: Value) -> Value {
    let mut datei = basis();
    datei[feld] = wert;
    datei
}

fn mit_beiden(rollen: Value, gruppen: Value) -> Value {
    let mut datei = basis();
    datei["rollen"] = rollen;
    datei["gruppen"] = gruppen;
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

fn gruppe(schluessel: &str, mitglieder: &[String]) -> Value {
    json!({"schluessel": schluessel, "mitglieder": mitglieder})
}

/// An entry of `rollen` under a key as given.
fn k(name: &str, wert: Value) -> (String, Value) {
    (name.to_owned(), wert)
}

/// An entry of `rollen` under the pseudonym number `i`.
fn p(i: u32, wert: Value) -> (String, Value) {
    k(&ps(i), wert)
}

/// The object `rollen` from its entries; the writer of `serde_json` sorts the keys.
fn rl(eintraege: &[(String, Value)]) -> Value {
    Value::Object(eintraege.iter().cloned().collect())
}

#[test]
fn without_the_fields_nobody_is_admin_and_there_is_no_group() {
    let datei = gelesen(&basis());
    assert_eq!(datei.rollen(), []);
    assert_eq!(datei.gruppen(), []);
    assert_eq!(datei.admins(), [] as [&str; 0]);
    assert!(!datei.ist_admin(&ps(1)));
    assert!(!datei.ist_admin(""));
    assert!(!datei.hat_rolle(&ps(1), Rolle::Einsicht));
    assert_eq!(datei.gruppen_von(&ps(1)), [] as [&str; 0]);
}

#[test]
fn the_admins_are_the_persons_with_the_role_admin() {
    let rollen = rl(&[
        p(1, json!(["einsicht"])),
        p(2, json!(["admin"])),
        p(3, json!(["einsicht", "admin"])),
        p(4, json!(["admin", "einsicht"])),
    ]);
    let datei = gelesen(&mit("rollen", rollen));
    let erwartet = [ps(2), ps(3), ps(4)];
    assert_eq!(
        datei.admins(),
        erwartet,
        "exactly the three admins, each once"
    );
    assert!(datei.ist_admin(&ps(2)));
    assert!(datei.ist_admin(&ps(3)), "admin as the second role counts");
    assert!(datei.ist_admin(&ps(4)));
    assert!(!datei.ist_admin(&ps(1)), "einsicht alone is no admin");
    assert!(!datei.ist_admin(&ps(5)), "a person the file does not name");
    assert!(!datei.ist_admin(&ps(2).to_uppercase()), "no case folding");
    assert!(!datei.ist_admin(""));
}

#[test]
fn every_role_is_read_for_its_person_only() {
    let datei = gelesen(&mit(
        "rollen",
        rl(&[
            p(1, json!(["admin"])),
            p(2, json!(["einsicht"])),
            p(3, json!(["admin", "einsicht"])),
        ]),
    ));
    assert!(datei.hat_rolle(&ps(1), Rolle::Admin));
    assert!(!datei.hat_rolle(&ps(1), Rolle::Einsicht));
    assert!(!datei.hat_rolle(&ps(2), Rolle::Admin));
    assert!(datei.hat_rolle(&ps(2), Rolle::Einsicht));
    assert!(datei.hat_rolle(&ps(3), Rolle::Admin));
    assert!(datei.hat_rolle(&ps(3), Rolle::Einsicht));
    assert!(!datei.hat_rolle(&ps(4), Rolle::Admin));
    assert!(!datei.hat_rolle(&ps(4), Rolle::Einsicht));
}

#[test]
fn the_lines_of_the_roles_keep_the_order_of_the_text() {
    // written by hand: the key ps(9) stands before ps(2), which a sorted writer would not do
    let basis = basis().to_string();
    let rumpf = basis.strip_suffix('}').expect("an object");
    let text = format!(
        r#"{rumpf},"rollen":{{"{}":["einsicht","admin"],"{}":["admin"]}}}}"#,
        ps(9),
        ps(2)
    );
    let datei = lesen(text.as_bytes()).expect("the file is valid");
    let zeilen = datei.rollen();
    assert_eq!(zeilen.len(), 2);
    assert_eq!(zeilen[0].pseudonym(), ps(9));
    assert_eq!(zeilen[0].rollen(), [Rolle::Einsicht, Rolle::Admin]);
    assert_eq!(zeilen[1].pseudonym(), ps(2));
    assert_eq!(zeilen[1].rollen(), [Rolle::Admin]);
    assert_eq!(
        datei.admins(),
        [ps(9), ps(2)],
        "the admins in the order of the text"
    );
}

#[test]
fn the_roles_have_their_words() {
    assert_eq!(Rolle::Admin.kennung(), "admin");
    assert_eq!(Rolle::Einsicht.kennung(), "einsicht");
    assert_eq!(Rolle::aus_wert("admin"), Some(Rolle::Admin));
    assert_eq!(Rolle::aus_wert("einsicht"), Some(Rolle::Einsicht));
    assert_eq!(Rolle::aus_wert("Admin"), None);
    assert_eq!(Rolle::aus_wert("admin "), None);
    assert_eq!(Rolle::aus_wert(""), None);
    assert_ne!(Rolle::Admin, Rolle::Einsicht);
}

#[test]
fn the_groups_of_a_person_are_the_groups_that_name_the_person() {
    let gruppen = json!([
        gruppe("g-a", &[ps(1), ps(2)]),
        gruppe("g-b", &[ps(3)]),
        gruppe("g-leer", &[]),
    ]);
    let datei = gelesen(&mit("gruppen", gruppen));
    assert_eq!(datei.gruppen_von(&ps(1)), ["g-a"]);
    assert_eq!(datei.gruppen_von(&ps(2)), ["g-a"]);
    assert_eq!(datei.gruppen_von(&ps(3)), ["g-b"]);
    assert_eq!(datei.gruppen_von(&ps(4)), [] as [&str; 0]);
    assert_eq!(datei.gruppen_von(""), [] as [&str; 0]);
    assert!(
        datei.gruppen_von("g-a").is_empty(),
        "the key of a group is no member"
    );
}

#[test]
fn the_groups_keep_the_order_of_the_file_with_their_members() {
    let gruppen = json!([
        gruppe("g-z", &[ps(7), ps(5)]),
        gruppe("g-a", &[]),
        gruppe("g-m", &[ps(6)])
    ]);
    let datei = gelesen(&mit("gruppen", gruppen));
    let liste = datei.gruppen();
    assert_eq!(liste.len(), 3);
    assert_eq!(liste[0].schluessel(), "g-z");
    assert_eq!(liste[0].mitglieder(), [ps(7), ps(5)]);
    assert_eq!(liste[1].schluessel(), "g-a");
    assert_eq!(liste[1].mitglieder(), [] as [String; 0]);
    assert_eq!(liste[2].schluessel(), "g-m");
    assert_eq!(liste[2].mitglieder(), [ps(6)]);
}

#[test]
fn both_fields_read_independently() {
    let datei = gelesen(&mit_beiden(
        rl(&[p(1, json!(["admin"]))]),
        json!([gruppe("g-a", &[ps(2)])]),
    ));
    assert!(datei.ist_admin(&ps(1)));
    assert!(!datei.ist_admin(&ps(2)), "a member of a group is no admin");
    assert!(
        datei.gruppen_von(&ps(1)).is_empty(),
        "an admin is in no group by that"
    );
    assert_eq!(datei.gruppen_von(&ps(2)), ["g-a"]);
    let nur_gruppen = gelesen(&mit("gruppen", json!([gruppe("g-a", &[ps(2)])])));
    assert_eq!(nur_gruppen.admins(), [] as [&str; 0]);
    let nur_rollen = gelesen(&mit("rollen", rl(&[p(1, json!(["admin"]))])));
    assert_eq!(nur_rollen.gruppen(), []);
}

#[test]
fn version_1_and_2_know_neither_field() {
    for fassung in [1, 2] {
        for (feld, wert) in [
            ("rollen", rl(&[p(1, json!(["admin"]))])),
            ("gruppen", json!([])),
        ] {
            let mut datei = basis();
            datei["fassung"] = json!(fassung);
            if fassung == 1 {
                for route in datei["routen"].as_array_mut().expect("routes") {
                    let route = route.as_object_mut().expect("route");
                    route.remove("ziel");
                    route.remove("modell");
                    route.remove("netzziele");
                }
            }
            assert_eq!(code(&datei), "ok", "the base of version {fassung}");
            datei[feld] = wert;
            assert_eq!(
                code(&datei),
                "einst.schluessel_unbekannt",
                "{feld} in {fassung}"
            );
        }
    }
}

#[test]
fn the_roles_follow_the_stages_of_the_contract() {
    let rollen = |wert: Value| code(&mit("rollen", wert));
    assert_eq!(rollen(rl(&[p(1, json!(["admin"]))])), "ok");
    assert_eq!(rollen(json!(null)), "einst.typ_falsch");
    assert_eq!(rollen(json!([])), "einst.typ_falsch");
    assert_eq!(rollen(json!("admin")), "einst.typ_falsch");
    assert_eq!(rollen(rl(&[p(1, json!("admin"))])), "einst.typ_falsch");
    assert_eq!(rollen(rl(&[p(1, json!(null))])), "einst.typ_falsch");
    assert_eq!(rollen(rl(&[p(1, json!(["admin", 1]))])), "einst.typ_falsch");
    assert_eq!(rollen(json!({})), "einst.anzahl");
    assert_eq!(rollen(rl(&[p(1, json!([]))])), "einst.anzahl");
    assert_eq!(
        rollen(rl(&[p(1, json!(["admin", "einsicht", "admin"]))])),
        "einst.anzahl"
    );
    assert_eq!(
        rollen(rl(&[p(1, json!(["admin", "admin"]))])),
        "einst.kennung_doppelt"
    );
    assert_eq!(
        rollen(rl(&[p(1, json!(["x", "x"]))])),
        "einst.kennung_doppelt",
        "the duplicate counts as text, so it goes before the unknown role"
    );
    assert_eq!(
        rollen(rl(&[k("konto-a", json!(["admin"]))])),
        "einst.pseudonym_form"
    );
    assert_eq!(
        rollen(rl(&[k(&ps(1).to_uppercase(), json!(["admin"]))])),
        "einst.pseudonym_form"
    );
    assert_eq!(
        rollen(rl(&[k("", json!(["admin"]))])),
        "einst.pseudonym_form"
    );
    assert_eq!(
        rollen(rl(&[p(1, json!(["Admin"]))])),
        "einst.rolle_unbekannt"
    );
    assert_eq!(
        rollen(rl(&[p(1, json!(["admin", ""]))])),
        "einst.rolle_unbekannt"
    );
    assert_eq!(
        rollen(rl(&[p(1, json!(["einsicht"]))])),
        "einst.admin_fehlt"
    );
    assert_eq!(
        rollen(rl(&[p(1, json!(["einsicht"])), p(2, json!(["einsicht"]))])),
        "einst.admin_fehlt"
    );
    assert_eq!(
        rollen(rl(&[p(1, json!(["einsicht"])), p(2, json!(["admin"]))])),
        "ok",
        "one admin among the persons is enough"
    );
}

#[test]
fn the_groups_follow_the_stages_of_the_contract() {
    let gruppen = |wert: Value| code(&mit("gruppen", wert));
    assert_eq!(gruppen(json!([])), "ok");
    assert_eq!(gruppen(json!([gruppe("g-a", &[])])), "ok");
    assert_eq!(gruppen(json!(null)), "einst.typ_falsch");
    assert_eq!(gruppen(json!({})), "einst.typ_falsch");
    assert_eq!(gruppen(json!(["g-a"])), "einst.typ_falsch");
    assert_eq!(
        gruppen(json!([{"schluessel": 1, "mitglieder": []}])),
        "einst.typ_falsch"
    );
    assert_eq!(
        gruppen(json!([{"schluessel": "g-a", "mitglieder": null}])),
        "einst.typ_falsch"
    );
    assert_eq!(
        gruppen(json!([{"schluessel": "g-a", "mitglieder": [1]}])),
        "einst.typ_falsch"
    );
    assert_eq!(
        gruppen(json!([{"mitglieder": []}])),
        "einst.schluessel_fehlt"
    );
    assert_eq!(
        gruppen(json!([{"schluessel": "g-a"}])),
        "einst.schluessel_fehlt"
    );
    assert_eq!(
        gruppen(json!([{"schluessel": "g-a", "mitglieder": [], "name": "A"}])),
        "einst.schluessel_unbekannt"
    );
    assert_eq!(gruppen(json!([gruppe("G-A", &[])])), "einst.kennung_form");
    assert_eq!(gruppen(json!([gruppe("", &[])])), "einst.kennung_form");
    assert_eq!(
        gruppen(json!([gruppe("g-a", &[]), gruppe("g-a", &[ps(1)])])),
        "einst.kennung_doppelt"
    );
    assert_eq!(
        gruppen(json!([gruppe("g-a", &["konto-a".to_owned()])])),
        "einst.pseudonym_form"
    );
    assert_eq!(
        gruppen(json!([gruppe("g-a", &[ps(1)]), gruppe("g-b", &[ps(1)])])),
        "einst.mitglied_doppelt"
    );
    assert_eq!(
        gruppen(json!([gruppe("g-a", &[ps(1), ps(1)])])),
        "einst.mitglied_doppelt"
    );
    assert_eq!(
        gruppen(json!([gruppe("g-a", &[ps(1)]), gruppe("g-b", &[ps(2)])])),
        "ok",
        "two groups with different members"
    );
}

#[test]
fn the_new_stages_come_in_the_order_of_the_contract() {
    // 42 before 43, 43 before 44, 44 before 45
    let rollen = |wert: Value| code(&mit("rollen", wert));
    assert_eq!(
        rollen(rl(&[k("konto", json!(["boss"]))])),
        "einst.pseudonym_form"
    );
    assert_eq!(
        rollen(rl(&[p(1, json!(["boss"]))])),
        "einst.rolle_unbekannt"
    );
    assert_eq!(
        code(&mit_beiden(
            rl(&[p(1, json!(["einsicht"]))]),
            json!([gruppe("g-a", &[ps(1)]), gruppe("g-b", &[ps(1)])])
        )),
        "einst.admin_fehlt"
    );
    assert_eq!(
        code(&mit_beiden(
            rl(&[p(1, json!(["admin"]))]),
            json!([gruppe("g-a", &["konto".to_owned()])])
        )),
        "einst.pseudonym_form"
    );
    // the type (6) goes before the form of the pseudonym (42)
    assert_eq!(
        rollen(rl(&[k("konto", json!("admin"))])),
        "einst.typ_falsch"
    );
    // the older stages go before the new ones: 12 and 39 and 40 before 42 to 45
    let mut datei = mit("rollen", rl(&[k("konto", json!(["admin"]))]));
    datei["leseklassen"] = json!([{"ebene": "gruppe", "wer": "g", "klasse": "geheim"}]);
    assert_eq!(code(&datei), "einst.klasse_unbekannt");
    let mut datei = mit("rollen", rl(&[k("konto", json!(["admin"]))]));
    datei["leseklassen"] = json!([{"ebene": "nutzer", "wer": "konto", "klasse": "a"}]);
    assert_eq!(code(&datei), "einst.leseklasse_pseudonym");
    let mut datei = mit("rollen", rl(&[k("konto", json!(["admin"]))]));
    datei["routen"][0]["ziel_oeffentlich"] = json!(true);
    assert_eq!(code(&datei), "einst.oeffentlich_ohne_name");
}

#[test]
fn the_counts_end_at_the_limits_of_the_company_file() {
    let rollen: serde_json::Map<String, Value> =
        (0..1024).map(|i| (ps(i), json!(["admin"]))).collect();
    assert_eq!(code(&mit("rollen", Value::Object(rollen.clone()))), "ok");
    let mut zu_viele = rollen;
    zu_viele.insert(ps(5000), json!(["admin"]));
    assert_eq!(zu_viele.len(), 1025);
    assert_eq!(
        code(&mit("rollen", Value::Object(zu_viele))),
        "einst.anzahl"
    );

    let gruppen: Vec<Value> = (0..256).map(|i| gruppe(&format!("g-{i}"), &[])).collect();
    assert_eq!(code(&mit("gruppen", json!(gruppen))), "ok");
    let mut zu_viele = gruppen;
    zu_viele.push(gruppe("g-256", &[]));
    assert_eq!(code(&mit("gruppen", json!(zu_viele))), "einst.anzahl");
}

#[test]
fn the_size_of_the_file_ends_a_group_before_4096_members() {
    let mitglieder = |n: u32| -> Vec<String> { (0..n).map(ps).collect() };
    let datei = mit("gruppen", json!([gruppe("g-a", &mitglieder(1500))]));
    assert_eq!(code(&datei), "ok");
    assert_eq!(gelesen(&datei).gruppen_von(&ps(1499)), ["g-a"]);
    let datei = mit("gruppen", json!([gruppe("g-a", &mitglieder(1800))]));
    assert_eq!(
        code(&datei),
        "einst.zu_gross",
        "stage 1 comes first: the file is over 65536 bytes"
    );
}

#[test]
fn a_loaded_file_with_the_fields_reads_the_same_twice() {
    let datei = mit_beiden(
        rl(&[p(1, json!(["admin"])), p(2, json!(["einsicht"]))]),
        json!([gruppe("g-a", &[ps(2)])]),
    );
    assert_eq!(gelesen(&datei), gelesen(&datei));
    let andere = mit_beiden(
        rl(&[p(1, json!(["admin"])), p(2, json!(["admin"]))]),
        json!([gruppe("g-a", &[ps(2)])]),
    );
    assert_ne!(
        gelesen(&datei),
        gelesen(&andere),
        "the roles are part of the typed view"
    );
    let ohne_gruppe = mit_beiden(
        rl(&[p(1, json!(["admin"])), p(2, json!(["einsicht"]))]),
        json!([]),
    );
    assert_ne!(
        gelesen(&datei),
        gelesen(&ohne_gruppe),
        "the groups are part of the typed view"
    );
}
