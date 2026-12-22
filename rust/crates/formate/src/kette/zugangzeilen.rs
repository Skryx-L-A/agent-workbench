//! The closed forms of the lines `hersteller.zugang`, `hersteller.zugriff` and `pflicht.aenderung` (contract 5, section 6.18):
//! the access of the maker and the change of a duty at the decision point (contract 6, version 2, sections 4.1 and 4.5). The
//! writer is the crate `stelle` (`src/zeile.rs`); this check only asks what the chain needs, so a foreign or changed line of
//! these kinds turns the check red.

use serde_json::{Map, Value};

use super::pruefen::{ist_pseudonym, ladekennung_ok};
use super::{ist_sha256, schluessel_ok, zeit_muster};

/// The kinds of this module.
pub(super) const ARTEN: [&str; 3] = [
    "hersteller.zugang",
    "hersteller.zugriff",
    "pflicht.aenderung",
];

/// The nine fields of a line `hersteller.zugang`.
const ZUGANG_FELDER: [&str; 9] = [
    "aktionsname",
    "bis",
    "ergebnis",
    "fall",
    "fassung",
    "person",
    "vorher",
    "zeit",
    "zugang",
];

/// The six fields of a line `hersteller.zugriff`.
const ZUGRIFF_FELDER: [&str; 6] = [
    "aktionsname",
    "ergebnis",
    "fassung",
    "vorher",
    "zeit",
    "zugang",
];

/// The ten fields of a line `pflicht.aenderung`.
const AENDERUNG_FELDER: [&str; 10] = [
    "aktionsname",
    "antrag",
    "ergebnis",
    "fassung",
    "person",
    "pflicht",
    "vorher",
    "wert",
    "zeit",
    "zweiter",
];

/// An access of the maker (contract 6, version 2, section 4.1): `^hz-[0-9]{1,15}-[1-9][0-9]{0,9}$`.
pub(super) fn zugang_ok(wert: &str) -> bool {
    ladekennung_ok(wert, "hz-")
}

fn genau(map: &Map<String, Value>, felder: &[&str]) -> bool {
    map.len() == felder.len() && felder.iter().all(|f| map.contains_key(*f))
}

/// Whether the line is a closed line of one of the three kinds of version 2.
///
/// - `hersteller.zugang`: `ergebnis` `gewaehrt`, `beendet` or `abgelaufen`; `fall` `befristet` exactly when `bis` is a time,
///   `dauerhaft` exactly when `bis` is `null`; `person` a pseudonym, `null` exactly at `abgelaufen` (the clock ends it, no
///   person), and only a limited access runs out.
/// - `hersteller.zugriff`: `ergebnis` only `erlaubt` (a refused request is `vorgang.abgelehnt`).
/// - `pflicht.aenderung`: `antrag` a request `an-…`, `ergebnis` `antrag` or `abgelaufen`, `person` the requester as a pseudonym,
///   `pflicht` a key, `wert` a truth value, `zweiter` `null` or a pseudonym other than `person`.
pub(super) fn form(map: &Map<String, Value>) -> bool {
    let text = |schluessel: &str| map.get(schluessel).and_then(Value::as_str);
    let kopf = map.get("fassung").and_then(Value::as_u64) == Some(2)
        && text("vorher").is_some_and(ist_sha256)
        && text("zeit").is_some_and(zeit_muster);
    let rumpf = match text("aktionsname") {
        Some("hersteller.zugang") => {
            let ergebnis = text("ergebnis");
            let befristet = match map.get("bis") {
                Some(Value::Null) => false,
                Some(Value::String(bis)) if zeit_muster(bis) => true,
                _ => return false,
            };
            let person_ok = match map.get("person") {
                Some(Value::Null) => ergebnis == Some("abgelaufen"),
                Some(Value::String(p)) => ist_pseudonym(p) && ergebnis != Some("abgelaufen"),
                _ => false,
            };
            genau(map, &ZUGANG_FELDER)
                && matches!(ergebnis, Some("gewaehrt" | "beendet" | "abgelaufen"))
                && (ergebnis != Some("abgelaufen") || befristet)
                && text("fall") == Some(if befristet { "befristet" } else { "dauerhaft" })
                && person_ok
                && text("zugang").is_some_and(zugang_ok)
        }
        Some("hersteller.zugriff") => {
            genau(map, &ZUGRIFF_FELDER)
                && text("ergebnis") == Some("erlaubt")
                && text("zugang").is_some_and(zugang_ok)
        }
        Some("pflicht.aenderung") => {
            let person = text("person");
            let zweiter_ok = match map.get("zweiter") {
                Some(Value::Null) => true,
                Some(Value::String(z)) => ist_pseudonym(z) && Some(z.as_str()) != person,
                _ => false,
            };
            genau(map, &AENDERUNG_FELDER)
                && text("antrag").is_some_and(|a| ladekennung_ok(a, "an-"))
                && matches!(text("ergebnis"), Some("antrag" | "abgelaufen"))
                && person.is_some_and(ist_pseudonym)
                && text("pflicht").is_some_and(schluessel_ok)
                && map.get("wert").is_some_and(Value::is_boolean)
                && zweiter_ok
        }
        _ => false,
    };
    kopf && rumpf
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, Value, json};

    use super::form;

    const PS_A: &str = "ps_00000000000000000000000000000b01";
    const PS_B: &str = "ps_00000000000000000000000000000b02";

    fn karte(w: &Value) -> Map<String, Value> {
        w.as_object().expect("object").clone()
    }

    fn mit(w: &Value, feld: &str, wert: Value) -> Map<String, Value> {
        let mut m = karte(w);
        m.insert(feld.to_owned(), wert);
        m
    }

    fn ohne(w: &Value, feld: &str) -> Map<String, Value> {
        let mut m = karte(w);
        m.remove(feld);
        m
    }

    fn kopf(mut w: Value) -> Value {
        let o = w.as_object_mut().expect("object");
        o.insert("fassung".to_owned(), json!(2));
        o.insert("vorher".to_owned(), json!("0".repeat(64)));
        o.insert("zeit".to_owned(), json!("2026-11-20T13:00:00.000Z"));
        w
    }

    fn zugang() -> Value {
        kopf(
            json!({"aktionsname": "hersteller.zugang", "bis": "2026-11-20T14:00:00.000Z", "ergebnis": "gewaehrt",
                    "fall": "befristet", "person": PS_A, "zugang": "hz-1795179540000-1"}),
        )
    }

    fn zugriff() -> Value {
        kopf(
            json!({"aktionsname": "hersteller.zugriff", "ergebnis": "erlaubt", "zugang": "hz-1795179540000-1"}),
        )
    }

    fn aenderung() -> Value {
        kopf(
            json!({"aktionsname": "pflicht.aenderung", "antrag": "an-1795179540000-1", "ergebnis": "antrag",
                    "person": PS_A, "pflicht": "mcp.brain.freigabe", "wert": false, "zweiter": null}),
        )
    }

    #[test]
    fn jede_art_gueltig_mit_zusatzfeld_und_mit_fehlendem_feld() {
        for (w, pflichtfeld) in [
            (zugang(), "bis"),
            (zugriff(), "zugang"),
            (aenderung(), "zweiter"),
        ] {
            assert!(form(&karte(&w)), "{w}");
            for zusatz in ["vorschau", "argumente", "name", "pfad"] {
                assert!(!form(&mit(&w, zusatz, json!("x"))), "{w} {zusatz}");
            }
            assert!(!form(&ohne(&w, pflichtfeld)), "{w} without {pflichtfeld}");
            assert!(!form(&ohne(&w, "fassung")), "{w} without fassung");
            assert!(!form(&mit(&w, "fassung", json!(1))), "{w} fassung 1");
        }
    }

    #[test]
    fn der_zugang_koppelt_fall_frist_und_person() {
        let z = zugang();
        // the end of an access, by a person, and without a deadline
        assert!(form(&mit(&z, "ergebnis", json!("beendet"))));
        let dauerhaft = karte(&json!({"bis": null, "fall": "dauerhaft"}));
        let mut d = karte(&z);
        d.extend(dauerhaft);
        assert!(form(&d));
        // run out: no person, only a limited access
        let mut ab = mit(&z, "ergebnis", json!("abgelaufen"));
        ab.insert("person".to_owned(), Value::Null);
        assert!(form(&ab));
        assert!(
            !form(&mit(&z, "ergebnis", json!("abgelaufen"))),
            "run out with a person"
        );
        assert!(
            !form(&mit(&z, "person", Value::Null)),
            "granted without a person"
        );
        let mut ab_dauerhaft = d.clone();
        ab_dauerhaft.insert("ergebnis".to_owned(), json!("abgelaufen"));
        ab_dauerhaft.insert("person".to_owned(), Value::Null);
        assert!(
            !form(&ab_dauerhaft),
            "an access without a deadline never runs out"
        );
        assert!(
            !form(&mit(&z, "fall", json!("dauerhaft"))),
            "case and deadline differ"
        );
        assert!(!form(&mit(&z, "fall", json!("kein"))));
        assert!(!form(&mit(&z, "ergebnis", json!("erlaubt"))));
        assert!(!form(&mit(&z, "bis", json!("morgen"))));
        assert!(!form(&mit(&z, "person", json!("anna"))));
        for falsch in [
            "hz-1795179540000-0",
            "hz-x-1",
            "mf-1795179540000-1",
            "an-1795179540000-1",
        ] {
            assert!(!form(&mit(&z, "zugang", json!(falsch))), "{falsch}");
        }
    }

    #[test]
    fn der_zugriff_ist_nur_erlaubt() {
        let z = zugriff();
        assert!(!form(&mit(&z, "ergebnis", json!("abgelehnt"))));
        assert!(!form(&mit(&z, "zugang", json!("mf-1795179540000-1"))));
    }

    #[test]
    fn die_aenderung_nennt_antrag_und_zwei_personen() {
        let a = aenderung();
        assert!(form(&mit(&a, "ergebnis", json!("abgelaufen"))));
        assert!(form(&mit(&a, "zweiter", json!(PS_B))));
        assert!(form(&mit(&a, "wert", json!(true))));
        assert!(
            !form(&mit(&a, "zweiter", json!(PS_A))),
            "the second person is another"
        );
        assert!(!form(&mit(&a, "antrag", Value::Null)));
        assert!(!form(&mit(&a, "antrag", json!("hz-1795179540000-1"))));
        assert!(!form(&mit(&a, "ergebnis", json!("geaendert"))));
        assert!(!form(&mit(&a, "wert", json!("false"))));
        assert!(!form(&mit(&a, "pflicht", json!("Vier Augen"))));
        assert!(!form(&mit(&a, "person", Value::Null)));
    }
}
