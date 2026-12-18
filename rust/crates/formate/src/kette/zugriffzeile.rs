//! The closed form of the line `braind.zugriff` (contract 5, section 6.15): one line per request to a route of the
//! brain service, source `brain`. Contract of the service `rust/spec/braind/README.md`, section 5.2.

use serde_json::{Map, Value};

use super::pruefen::ist_pseudonym;
use super::{ist_sha256, zeit_muster};

/// The kind of this module.
pub(super) const ART: &str = "braind.zugriff";

/// The ten fields of the line.
const FELDER: [&str; 10] = [
    "aktionsname",
    "anzahl",
    "ergebnis",
    "fassung",
    "gesperrt",
    "handelnd",
    "status",
    "vorher",
    "weg",
    "zeit",
];

/// The keys of the routes of the service (contract `braind`, section 6, column „Weg“), and `unbekannt` for a path that
/// no route knows. A closed list: no free text, so no path, room or name fits into `weg`.
pub(super) const WEGE: [&str; 20] = [
    "anmelden",
    "abmelden",
    "ereignis",
    "ich",
    "raeume",
    "suche",
    "notiz.lesen",
    "datei.lesen",
    "notiz.anlegen",
    "notiz.aendern",
    "klasse.setzen",
    "hochladen",
    "freigabe.stand",
    "freigabe.einloesen",
    "chat.routen",
    "chat",
    "vorschlag.bestaetigen",
    "vorschlag.verwerfen",
    "diagnose",
    "unbekannt",
];

/// A count of units: an integer from 0 to 4294967295.
fn zaehler_ok(wert: Option<&Value>) -> bool {
    wert.and_then(Value::as_u64)
        .is_some_and(|n| u32::try_from(n).is_ok())
}

/// The line is a closed `braind.zugriff` line of version 2 (contract 5, section 6.15): ten fields, the person only as a
/// pseudonym or `null`, the route only as a key of the closed list. `ergebnis` is `geliefert` exactly when `status` is
/// 200 to 299; a refused answer delivers no unit, so `anzahl` is then 0.
pub(super) fn zugriff_form(map: &Map<String, Value>) -> bool {
    let text = |schluessel: &str| map.get(schluessel).and_then(Value::as_str);
    let Some(status) = map
        .get("status")
        .and_then(Value::as_u64)
        .filter(|s| (100..=599).contains(s))
    else {
        return false;
    };
    let geliefert = (200..=299).contains(&status);
    let handelnd_ok = match map.get("handelnd") {
        Some(Value::Null) => true,
        Some(Value::String(wert)) => ist_pseudonym(wert),
        _ => false,
    };
    let anzahl_ok = zaehler_ok(map.get("anzahl"))
        && (geliefert || map.get("anzahl").and_then(Value::as_u64) == Some(0));
    map.len() == FELDER.len()
        && FELDER.iter().all(|f| map.contains_key(*f))
        && text("aktionsname") == Some(ART)
        && text("ergebnis") == Some(if geliefert { "geliefert" } else { "abgelehnt" })
        && map.get("fassung").and_then(Value::as_u64) == Some(2)
        && anzahl_ok
        && zaehler_ok(map.get("gesperrt"))
        && handelnd_ok
        && text("weg").is_some_and(|w| WEGE.contains(&w))
        && text("vorher").is_some_and(ist_sha256)
        && text("zeit").is_some_and(zeit_muster)
}

#[cfg(test)]
mod tests {
    use super::{WEGE, zugriff_form};
    use crate::kette::kanonisch;
    use crate::kette::pruefen::{zeile_pruefen, zeilenart_ok};
    use serde_json::{Map, Value, json};

    fn obj(v: Value) -> Map<String, Value> {
        match v {
            Value::Object(m) => m,
            _ => panic!("object"),
        }
    }

    /// The example line of contract 5, section 6.15.
    fn zeile() -> Map<String, Value> {
        obj(json!({
            "aktionsname": "braind.zugriff", "anzahl": 3, "ergebnis": "geliefert", "fassung": 2, "gesperrt": 1,
            "handelnd": "ps_0123456789abcdef0123456789abcdef", "status": 200, "vorher": "0".repeat(64),
            "weg": "suche", "zeit": "2026-12-16T00:00:00.000Z"
        }))
    }

    fn mit(mut m: Map<String, Value>, felder: &[(&str, Value)]) -> Map<String, Value> {
        for (k, v) in felder {
            m.insert((*k).to_owned(), v.clone());
        }
        m
    }

    /// A refused answer: status outside 200 to 299, nothing delivered.
    fn abgelehnt(status: u64) -> Map<String, Value> {
        mit(
            zeile(),
            &[
                ("ergebnis", json!("abgelehnt")),
                ("status", json!(status)),
                ("anzahl", json!(0)),
            ],
        )
    }

    #[test]
    fn the_line_passes_also_through_the_register() {
        assert!(zugriff_form(&zeile()));
        assert!(zeilenart_ok(&zeile(), true));
        assert!(!zeilenart_ok(&zeile(), false), "only version 2");
        assert!(zugriff_form(&mit(zeile(), &[("handelnd", Value::Null)])));
        assert!(zugriff_form(&abgelehnt(404)));
        assert!(zugriff_form(&mit(
            abgelehnt(404),
            &[("handelnd", Value::Null), ("weg", json!("unbekannt"))]
        )));
        for weg in WEGE {
            assert!(zugriff_form(&mit(zeile(), &[("weg", json!(weg))])), "{weg}");
        }
    }

    #[test]
    fn every_field_is_needed_and_no_further_one_fits() {
        for k in zeile().keys() {
            let mut m = zeile();
            m.remove(k);
            assert!(!zugriff_form(&m), "without {k}");
            // Without `aktionsname` the register has no kind to look up; the step before it refuses the line
            // (contract 5, section 3), so the whole check is asserted for every field.
            if k != "aktionsname" {
                assert!(!zeilenart_ok(&m, true), "without {k}, register");
            }
            let wert = Value::Object(m);
            let text = kanonisch(&wert).expect("canonical form");
            assert!(
                zeile_pruefen(text.as_bytes(), "zugriff", &"0".repeat(64)).is_err(),
                "without {k}, every step"
            );
        }
        for extra in ["raum", "pfad", "titel", "kunde", "kennung", "anfrage"] {
            let m = mit(zeile(), &[(extra, json!("x"))]);
            assert!(!zugriff_form(&m), "{extra}");
            assert!(!zeilenart_ok(&m, true), "{extra}, register");
        }
    }

    #[test]
    fn the_status_and_the_result_are_coupled() {
        for status in [200, 201, 202, 204, 299] {
            assert!(
                zugriff_form(&mit(zeile(), &[("status", json!(status))])),
                "{status}"
            );
            assert!(!zugriff_form(&abgelehnt(status)), "{status} refused");
        }
        for status in [100, 199, 300, 302, 400, 404, 503, 599] {
            assert!(zugriff_form(&abgelehnt(status)), "{status}");
            assert!(
                !zugriff_form(&mit(abgelehnt(status), &[("ergebnis", json!("geliefert"))])),
                "{status} delivered"
            );
        }
        for status in [
            json!(99),
            json!(600),
            json!(-1),
            json!(200.5),
            json!("200"),
            Value::Null,
        ] {
            assert!(
                !zugriff_form(&mit(zeile(), &[("status", status.clone())])),
                "{status}"
            );
            assert!(
                !zugriff_form(&mit(abgelehnt(404), &[("status", status.clone())])),
                "{status} refused"
            );
        }
        for ergebnis in [json!("ok"), json!("gesperrt"), Value::Null, json!(1)] {
            assert!(
                !zugriff_form(&mit(zeile(), &[("ergebnis", ergebnis.clone())])),
                "{ergebnis}"
            );
        }
    }

    #[test]
    fn a_refused_answer_delivers_no_unit() {
        assert!(!zugriff_form(&mit(abgelehnt(404), &[("anzahl", json!(1))])));
        assert!(zugriff_form(&mit(
            abgelehnt(404),
            &[("gesperrt", json!(2))]
        )));
        assert!(zugriff_form(&mit(zeile(), &[("anzahl", json!(0))])));
    }

    #[test]
    fn the_counts_have_their_range() {
        for feld in ["anzahl", "gesperrt"] {
            assert!(zugriff_form(&mit(zeile(), &[(feld, json!(0))])), "{feld} 0");
            assert!(
                zugriff_form(&mit(zeile(), &[(feld, json!(4_294_967_295_u64))])),
                "{feld} max"
            );
            for falsch in [
                json!(4_294_967_296_u64),
                json!(-1),
                json!(1.5),
                json!("1"),
                Value::Null,
            ] {
                assert!(
                    !zugriff_form(&mit(zeile(), &[(feld, falsch.clone())])),
                    "{feld} {falsch}"
                );
            }
        }
    }

    #[test]
    fn every_other_value_is_refused() {
        for (feld, wert) in [
            ("aktionsname", json!("braind.zugriffe")),
            ("aktionsname", json!("ausgabe.gesperrt")),
            ("fassung", json!(1)),
            ("fassung", json!(3)),
            ("fassung", json!("2")),
            ("handelnd", json!("anna")),
            ("handelnd", json!("ps_0123456789ABCDEF0123456789abcdef")),
            ("handelnd", json!("ps_0123456789abcdef0123456789abcde")),
            ("handelnd", json!(1)),
            ("weg", json!("notiz/raum-a/x.md")),
            ("weg", json!("Suche")),
            ("weg", json!("gesund")),
            ("weg", json!("")),
            ("weg", Value::Null),
            ("vorher", json!("x")),
            ("vorher", json!("A".repeat(64))),
            ("zeit", json!("2026-12-16T00:00:00Z")),
            ("zeit", Value::Null),
        ] {
            assert!(
                !zugriff_form(&mit(zeile(), &[(feld, wert.clone())])),
                "{feld} {wert}"
            );
        }
        // a neighbouring kind outside the register stays `form_falsch` in version 2
        let nachbar = mit(zeile(), &[("aktionsname", json!("braind.zugriffe"))]);
        assert!(!zeilenart_ok(&nachbar, true));
    }
}
