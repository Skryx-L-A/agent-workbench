//! The closed form of the line `sitzung.gefaltet` (contract 5, section 6.19): one line when the service of the surfaces folds a
//! resting session into the session that woke it (contract `dienst`, DI-R5 point 5). The line names the two identifiers, the reason
//! of the waking, the place of the successor in the list and the number of waiting messages that went over. It names no message
//! and no path (A104).

use serde_json::{Map, Value};

use super::{ist_sha256, schluessel_ok, zeit_muster};

/// The kind of this module.
pub(super) const ART: &str = "sitzung.gefaltet";

/// The ten fields of the line.
const FELDER: [&str; 10] = [
    "aktionsname",
    "alt",
    "eingang",
    "ergebnis",
    "fassung",
    "grund",
    "neu",
    "platz",
    "vorher",
    "zeit",
];

/// The reasons of a waking: the event `Wecken`, a direct message, `Fortsetzen`; and `unbekannt` when the service no longer knows why
/// (a waking from before a restart of the service).
const GRUENDE: [&str; 4] = ["wecken", "nachricht", "fortsetzen", "unbekannt"];

/// The most messages that wait for one session (contract `dienst`, DI-R7 point 3).
const EINGANG_MAX: u64 = 999;

/// The line is a closed `sitzung.gefaltet` line of version 2 (contract 5, section 6.19): ten fields, `alt` and `neu` identifiers that
/// differ, `grund` one of the four reasons, `platz` an integer from 0 to 4294967295, `eingang` an integer from 0 to 999 and `ergebnis`
/// exactly `gefaltet`.
pub(super) fn gefaltet_form(map: &Map<String, Value>) -> bool {
    let text = |schluessel: &str| map.get(schluessel).and_then(Value::as_str);
    let zahl = |schluessel: &str| map.get(schluessel).and_then(Value::as_u64);
    let alt = text("alt");
    let neu = text("neu");
    map.len() == FELDER.len()
        && FELDER.iter().all(|f| map.contains_key(*f))
        && text("aktionsname") == Some(ART)
        && text("ergebnis") == Some("gefaltet")
        && zahl("fassung") == Some(2)
        && alt.is_some_and(schluessel_ok)
        && neu.is_some_and(schluessel_ok)
        && alt != neu
        && text("grund").is_some_and(|g| GRUENDE.contains(&g))
        && zahl("platz").is_some_and(|n| u32::try_from(n).is_ok())
        && zahl("eingang").is_some_and(|n| n <= EINGANG_MAX)
        && text("vorher").is_some_and(ist_sha256)
        && text("zeit").is_some_and(zeit_muster)
}

#[cfg(test)]
mod tests {
    use super::gefaltet_form;
    use crate::kette::kanonisch;
    use crate::kette::pruefen::{zeile_pruefen, zeilenart_ok};
    use serde_json::{Map, Value, json};

    fn zeile() -> Map<String, Value> {
        json!({"aktionsname": "sitzung.gefaltet", "alt": "s-1", "eingang": 2, "ergebnis": "gefaltet", "fassung": 2,
            "grund": "wecken", "neu": "s-3", "platz": 0, "vorher": "0".repeat(64), "zeit": "2026-12-21T00:00:00.000Z"})
        .as_object()
        .expect("object")
        .clone()
    }

    fn mit(feld: &str, wert: Value) -> Map<String, Value> {
        let mut m = zeile();
        m.insert(feld.to_owned(), wert);
        m
    }

    #[test]
    fn die_gueltige_zeile_besteht_nur_in_fassung_2() {
        assert!(gefaltet_form(&zeile()));
        assert!(zeilenart_ok(&zeile(), true));
        assert!(!zeilenart_ok(&zeile(), false), "only version 2");
    }

    #[test]
    fn jeder_grund_und_die_grenzen_der_zahlen_sind_gueltig() {
        for grund in ["wecken", "nachricht", "fortsetzen", "unbekannt"] {
            assert!(gefaltet_form(&mit("grund", json!(grund))), "{grund}");
        }
        assert!(gefaltet_form(&mit("platz", json!(4_294_967_295_u64))));
        assert!(gefaltet_form(&mit("eingang", json!(999))));
        assert!(gefaltet_form(&mit("eingang", json!(0))));
    }

    #[test]
    fn ein_zusatzfeld_und_ein_fehlendes_feld_machen_die_zeile_falsch() {
        for extra in ["vorschau", "text", "pfad", "name", "nachricht"] {
            assert!(
                !zeilenart_ok(&mit(extra, json!("beispiel")), true),
                "{extra}"
            );
        }
        for feld in [
            "alt", "eingang", "ergebnis", "fassung", "grund", "neu", "platz", "vorher", "zeit",
        ] {
            let mut m = zeile();
            m.remove(feld);
            assert!(!zeilenart_ok(&m, true), "without {feld}");
        }
    }

    #[test]
    fn die_kopplungen_der_felder() {
        // the two identifiers differ, and each is an identifier
        assert!(!gefaltet_form(&mit("neu", json!("s-1"))), "alt equals neu");
        for falsch in [
            json!(null),
            json!(""),
            json!("S-1"),
            json!("-s"),
            json!(1),
            json!("/srv/beispiel"),
        ] {
            assert!(!gefaltet_form(&mit("alt", falsch.clone())), "alt {falsch}");
            assert!(!gefaltet_form(&mit("neu", falsch.clone())), "neu {falsch}");
        }
        // the reason is a word of the list
        for falsch in [
            json!(null),
            json!("Wecken"),
            json!("weckt"),
            json!("direkt"),
            json!(""),
            json!(1),
        ] {
            assert!(
                !gefaltet_form(&mit("grund", falsch.clone())),
                "grund {falsch}"
            );
        }
        // counts: whole numbers in range
        for falsch in [
            json!(-1),
            json!(1.5),
            json!("1"),
            json!(null),
            json!(4_294_967_296_u64),
        ] {
            assert!(
                !gefaltet_form(&mit("platz", falsch.clone())),
                "platz {falsch}"
            );
        }
        for falsch in [json!(1000), json!(-1), json!(1.5), json!("2"), json!(null)] {
            assert!(
                !gefaltet_form(&mit("eingang", falsch.clone())),
                "eingang {falsch}"
            );
        }
        assert!(!gefaltet_form(&mit("ergebnis", json!("ok"))));
        assert!(!gefaltet_form(&mit("ergebnis", json!("abgelehnt"))));
        assert!(!gefaltet_form(&mit("fassung", json!(1))));
        assert!(!gefaltet_form(&mit("fassung", json!(3))));
        assert!(!gefaltet_form(&mit("vorher", json!("abc"))));
        assert!(!gefaltet_form(&mit("zeit", json!("heute"))));
        assert!(!gefaltet_form(&mit(
            "aktionsname",
            json!("sitzung.gefaltet.x")
        )));
    }

    #[test]
    fn die_nachbarform_ausserhalb_des_registers_ist_falsch() {
        for nachbar in ["sitzung.falten", "sitzung.gefalten", "gefaltet"] {
            let m = mit("aktionsname", json!(nachbar));
            assert!(!zeilenart_ok(&m, true), "{nachbar}");
        }
    }

    #[test]
    fn die_pruefung_der_kette_nimmt_die_zeile_und_lehnt_eine_geaenderte_ab() {
        let text = kanonisch(&Value::Object(zeile())).expect("canonical");
        assert!(zeile_pruefen(text.as_bytes(), "sitzung-2026-12.jsonl", &"0".repeat(64)).is_ok());
        let geaendert = text.replace("\"eingang\":2", "\"eingang\":1000");
        assert!(
            zeile_pruefen(
                geaendert.as_bytes(),
                "sitzung-2026-12.jsonl",
                &"0".repeat(64)
            )
            .is_err()
        );
    }
}
