//! The closed form of the line `uebergang` (contract 5, section 6.17): one line per step of the transition of a vault
//! (contract `rust/spec/uebergang`, section 7). The line names the step, its result and the hashes of its files; it names
//! no path, title or text.

use serde_json::{Map, Value};

use super::{ist_sha256, zeit_muster};

/// The kind of this module.
pub(super) const ART: &str = "uebergang";

/// The thirteen fields of the line.
const FELDER: [&str; 13] = [
    "aktionsname",
    "befunde",
    "bericht_sha256",
    "einheiten",
    "ergebnis",
    "fassung",
    "klassen_sha256",
    "lauf",
    "regeln_sha256",
    "schritt",
    "stand_sha256",
    "vorher",
    "zeit",
];

/// A count of units or findings: an integer from 0 to 4294967295.
fn zaehler_ok(wert: Option<&Value>) -> bool {
    wert.and_then(Value::as_u64)
        .is_some_and(|n| u32::try_from(n).is_ok())
}

/// A hash of a file of the transition, or `null` when the step has none (the rule file and the class file of a rollback).
fn hash_oder_null(wert: Option<&Value>) -> bool {
    match wert {
        Some(Value::Null) => true,
        Some(Value::String(text)) => ist_sha256(text),
        _ => false,
    }
}

/// The line is a closed `uebergang` line of version 2 (contract 5, section 6.17): thirteen fields, `ergebnis` `fertig` exactly
/// for `schritt` `apply` and `zurueckgerollt` exactly for `schritt` `rollback`, the run number from 1 to 4294967295, the three
/// class hashes as hashes or `null`, the report hash as a hash, and two counts from 0 to 4294967295.
pub(super) fn uebergang_form(map: &Map<String, Value>) -> bool {
    let text = |schluessel: &str| map.get(schluessel).and_then(Value::as_str);
    let ergebnis_passt = match text("schritt") {
        Some("apply") => text("ergebnis") == Some("fertig"),
        Some("rollback") => text("ergebnis") == Some("zurueckgerollt"),
        _ => false,
    };
    let lauf_ok = map
        .get("lauf")
        .and_then(Value::as_u64)
        .is_some_and(|n| (1..=u64::from(u32::MAX)).contains(&n));
    map.len() == FELDER.len()
        && FELDER.iter().all(|f| map.contains_key(*f))
        && text("aktionsname") == Some(ART)
        && map.get("fassung").and_then(Value::as_u64) == Some(2)
        && ergebnis_passt
        && lauf_ok
        && hash_oder_null(map.get("klassen_sha256"))
        && hash_oder_null(map.get("regeln_sha256"))
        && hash_oder_null(map.get("stand_sha256"))
        && text("bericht_sha256").is_some_and(ist_sha256)
        && zaehler_ok(map.get("einheiten"))
        && zaehler_ok(map.get("befunde"))
        && text("vorher").is_some_and(ist_sha256)
        && text("zeit").is_some_and(zeit_muster)
}

#[cfg(test)]
mod tests {
    use super::uebergang_form;
    use crate::kette::kanonisch;
    use crate::kette::pruefen::{zeile_pruefen, zeilenart_ok};
    use serde_json::{Map, Value, json};

    fn obj(v: Value) -> Map<String, Value> {
        match v {
            Value::Object(m) => m,
            _ => panic!("object"),
        }
    }

    /// A line of the first step: `apply`, all three class hashes set.
    fn zeile() -> Map<String, Value> {
        obj(json!({
            "aktionsname": "uebergang", "befunde": 0, "bericht_sha256": "a".repeat(64), "einheiten": 3,
            "ergebnis": "fertig", "fassung": 2, "klassen_sha256": "b".repeat(64), "lauf": 1,
            "regeln_sha256": "c".repeat(64), "schritt": "apply", "stand_sha256": "d".repeat(64),
            "vorher": "0".repeat(64), "zeit": "2026-12-21T00:00:00.000Z"
        }))
    }

    fn mit(mut m: Map<String, Value>, felder: &[(&str, Value)]) -> Map<String, Value> {
        for (k, v) in felder {
            m.insert((*k).to_owned(), v.clone());
        }
        m
    }

    /// A line of the way back: `rollback`, no class hash (the files were not there before the run).
    fn rueckweg() -> Map<String, Value> {
        mit(
            zeile(),
            &[
                ("ergebnis", json!("zurueckgerollt")),
                ("klassen_sha256", Value::Null),
                ("regeln_sha256", Value::Null),
                ("schritt", json!("rollback")),
                ("stand_sha256", Value::Null),
            ],
        )
    }

    #[test]
    fn the_line_passes_also_through_the_register() {
        assert!(uebergang_form(&zeile()));
        assert!(zeilenart_ok(&zeile(), true));
        assert!(!zeilenart_ok(&zeile(), false), "only version 2");
        assert!(uebergang_form(&rueckweg()));
        assert!(zeilenart_ok(&rueckweg(), true));
    }

    #[test]
    fn every_field_is_needed_and_no_further_one_fits() {
        for k in zeile().keys() {
            let mut m = zeile();
            m.remove(k);
            assert!(!uebergang_form(&m), "without {k}");
            // Without `aktionsname` the register has no kind to look up; the step before it refuses the line
            // (contract 5, section 3), so the whole check is asserted for every field.
            if k != "aktionsname" {
                assert!(!zeilenart_ok(&m, true), "without {k}, register");
            }
            let wert = Value::Object(m);
            let text = kanonisch(&wert).expect("canonical form");
            assert!(
                zeile_pruefen(text.as_bytes(), "uebergang", &"0".repeat(64)).is_err(),
                "without {k}, every step"
            );
        }
        for extra in ["pfad", "titel", "ordner", "notiz", "schritt_name"] {
            let m = mit(zeile(), &[(extra, json!("x"))]);
            assert!(!uebergang_form(&m), "{extra}");
            assert!(!zeilenart_ok(&m, true), "{extra}, register");
        }
    }

    #[test]
    fn the_step_and_the_result_are_coupled() {
        assert!(
            !uebergang_form(&mit(zeile(), &[("ergebnis", json!("zurueckgerollt"))])),
            "apply with the way back"
        );
        assert!(
            !uebergang_form(&mit(rueckweg(), &[("ergebnis", json!("fertig"))])),
            "rollback with a finished run"
        );
        for schritt in [json!("anwenden"), json!("apply2"), json!("ok"), Value::Null] {
            assert!(
                !uebergang_form(&mit(zeile(), &[("schritt", schritt.clone())])),
                "{schritt}"
            );
        }
        for ergebnis in [
            json!("ok"),
            json!("begonnen"),
            json!("fertig "),
            Value::Null,
        ] {
            assert!(
                !uebergang_form(&mit(zeile(), &[("ergebnis", ergebnis.clone())])),
                "{ergebnis}"
            );
        }
    }

    #[test]
    fn the_run_number_and_the_counts_keep_their_range() {
        assert!(uebergang_form(&mit(
            zeile(),
            &[("lauf", json!(u64::from(u32::MAX)))]
        )));
        assert!(uebergang_form(&mit(
            zeile(),
            &[
                ("einheiten", json!(u64::from(u32::MAX))),
                ("befunde", json!(u64::from(u32::MAX)))
            ]
        )));
        for lauf in [
            json!(0),
            json!(u64::from(u32::MAX) + 1),
            json!(1.5),
            json!("1"),
            Value::Null,
        ] {
            assert!(
                !uebergang_form(&mit(zeile(), &[("lauf", lauf.clone())])),
                "lauf {lauf}"
            );
        }
        for zahl in [
            json!(-1),
            json!(u64::from(u32::MAX) + 1),
            json!(1.5),
            json!("3"),
            Value::Null,
        ] {
            assert!(
                !uebergang_form(&mit(zeile(), &[("einheiten", zahl.clone())])),
                "einheiten {zahl}"
            );
            assert!(
                !uebergang_form(&mit(zeile(), &[("befunde", zahl.clone())])),
                "befunde {zahl}"
            );
        }
    }

    #[test]
    fn the_hashes_are_hashes_or_null_where_the_schema_allows_null() {
        for feld in ["klassen_sha256", "regeln_sha256", "stand_sha256"] {
            assert!(
                uebergang_form(&mit(zeile(), &[(feld, Value::Null)])),
                "{feld} null"
            );
            for schlecht in [json!("A".repeat(64)), json!("abc"), json!(1)] {
                assert!(
                    !uebergang_form(&mit(zeile(), &[(feld, schlecht.clone())])),
                    "{feld} {schlecht}"
                );
            }
        }
        assert!(
            !uebergang_form(&mit(zeile(), &[("bericht_sha256", Value::Null)])),
            "report null"
        );
        assert!(
            !uebergang_form(&mit(zeile(), &[("bericht_sha256", json!("g".repeat(64)))])),
            "report not hex"
        );
        assert!(
            !uebergang_form(&mit(zeile(), &[("vorher", json!("a".repeat(63)))])),
            "vorher short"
        );
    }

    #[test]
    fn the_neighbour_kinds_and_the_version_stay_refused() {
        assert!(!uebergang_form(&mit(
            zeile(),
            &[("aktionsname", json!("uebergang.apply"))]
        )));
        assert!(!uebergang_form(&mit(
            zeile(),
            &[("aktionsname", json!("uebergaenge"))]
        )));
        assert!(!uebergang_form(&mit(zeile(), &[("fassung", json!(3))])));
        assert!(!uebergang_form(&mit(zeile(), &[("fassung", json!("2"))])));
    }
}
