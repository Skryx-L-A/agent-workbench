//! The closed forms of the three lines of the approval anchor (contract 5, section 6.11): `kern.bestaetigt` (anchor
//! service, source `anker`), `kern.ausgerollt` (rollout, source `ausrollen`) and `kern.abgelehnt` (both). Contract of the
//! anchor `rust/spec/freigabe-anker/README.md`, section 13.

use serde_json::{Map, Value};

use super::{ist_sha256, zeit_muster};

/// The kinds of this module.
pub(super) const ARTEN: [&str; 3] = ["kern.bestaetigt", "kern.ausgerollt", "kern.abgelehnt"];

const BESTAETIGT_FELDER: [&str; 13] = [
    "aktion",
    "aktionsname",
    "begruendung_sha256",
    "ergebnis",
    "fassung",
    "handelnd",
    "kennung",
    "kern_fassung",
    "paket_sha256",
    "person",
    "quelle",
    "vorher",
    "zeit",
];

const AUSGEROLLT_FELDER: [&str; 10] = [
    "aktion",
    "aktionsname",
    "alt_paket_sha256",
    "ergebnis",
    "fassung",
    "kennung",
    "kern_fassung",
    "paket_sha256",
    "vorher",
    "zeit",
];

const ABGELEHNT_FELDER: [&str; 9] = [
    "aktionsname",
    "code",
    "ergebnis",
    "fassung",
    "kennung",
    "stelle",
    "vorgang",
    "vorher",
    "zeit",
];

/// The operations a line `kern.abgelehnt` names: the three of the service and the run of the rollout.
const VORGAENGE: [&str; 4] = [
    "kern.bestaetigen",
    "kern.zurueck",
    "kern.abbrechen",
    "ausrollen",
];

/// The id of a rollout slip: `as-<digits>-<digits>`, each 1 to 20 digits.
fn kennung_ok(text: &str) -> bool {
    let zahl = |t: &str| (1..=20).contains(&t.len()) && t.bytes().all(|c| c.is_ascii_digit());
    text.strip_prefix("as-")
        .and_then(|rest| rest.split_once('-'))
        .is_some_and(|(a, b)| zahl(a) && zahl(b))
}

/// A code of the anchor: `anker.` and 1 to 40 of `[a-z_]`.
fn code_ok(text: &str) -> bool {
    text.strip_prefix("anker.").is_some_and(|rest| {
        (1..=40).contains(&rest.len()) && rest.bytes().all(|c| c.is_ascii_lowercase() || c == b'_')
    })
}

/// A commit id: 40 or 64 lower-case hex digits.
fn quelle_ok(text: &str) -> bool {
    matches!(text.len(), 40 | 64) && text.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
}

/// A pseudonym of a person: `ps_` and 32 lower-case hex digits.
fn pseudonym_ok(text: &str) -> bool {
    text.strip_prefix("ps_").is_some_and(|hex| {
        hex.len() == 32 && hex.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
    })
}

fn genau(map: &Map<String, Value>, felder: &[&str]) -> bool {
    map.len() == felder.len() && felder.iter().all(|f| map.contains_key(*f))
}

/// The line is a closed line of one of the three kinds of the anchor, version 2.
pub(super) fn anker_form(map: &Map<String, Value>) -> bool {
    let text = |k: &str| map.get(k).and_then(Value::as_str);
    let gemeinsam = map.get("fassung").and_then(Value::as_u64) == Some(2)
        && text("vorher").is_some_and(ist_sha256)
        && text("zeit").is_some_and(zeit_muster);
    let aktion_ok = || matches!(text("aktion"), Some("ausrollen" | "zurueck"));
    let fassung_ok = || {
        map.get("kern_fassung")
            .and_then(Value::as_u64)
            .is_some_and(|f| f >= 1)
    };
    let art = match text("aktionsname") {
        Some("kern.bestaetigt") => {
            let person_ok = match (text("handelnd"), map.get("person")) {
                (Some("orchestrator"), Some(Value::Null)) => true,
                (Some("mensch"), Some(Value::String(p))) => pseudonym_ok(p),
                _ => false,
            };
            genau(map, &BESTAETIGT_FELDER)
                && text("ergebnis") == Some("bestaetigt")
                && aktion_ok()
                && fassung_ok()
                && person_ok
                && text("kennung").is_some_and(kennung_ok)
                && text("quelle").is_some_and(quelle_ok)
                && ["begruendung_sha256", "paket_sha256"]
                    .iter()
                    .all(|k| text(k).is_some_and(ist_sha256))
        }
        Some("kern.ausgerollt") => {
            genau(map, &AUSGEROLLT_FELDER)
                && text("ergebnis") == Some("ausgerollt")
                && aktion_ok()
                && fassung_ok()
                && text("kennung").is_some_and(kennung_ok)
                && ["alt_paket_sha256", "paket_sha256"]
                    .iter()
                    .all(|k| text(k).is_some_and(ist_sha256))
        }
        Some("kern.abgelehnt") => {
            let kennung = match map.get("kennung") {
                Some(Value::Null) => true,
                Some(Value::String(k)) => kennung_ok(k),
                _ => false,
            };
            genau(map, &ABGELEHNT_FELDER)
                && text("ergebnis") == Some("abgelehnt")
                && text("code").is_some_and(code_ok)
                && kennung
                && matches!(text("stelle"), Some("dienst" | "ausroller"))
                && text("vorgang").is_some_and(|v| VORGAENGE.contains(&v))
        }
        _ => false,
    };
    art && gemeinsam
}

#[cfg(test)]
mod tests {
    use super::{anker_form, code_ok, kennung_ok, pseudonym_ok, quelle_ok};
    use serde_json::{Map, Value, json};

    const H: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    fn obj(v: Value) -> Map<String, Value> {
        match v {
            Value::Object(m) => m,
            _ => panic!("object"),
        }
    }

    fn bestaetigt() -> Map<String, Value> {
        obj(json!({
            "aktion": "ausrollen", "aktionsname": "kern.bestaetigt", "begruendung_sha256": H,
            "ergebnis": "bestaetigt", "fassung": 2, "handelnd": "orchestrator", "kennung": "as-1799999000000-1",
            "kern_fassung": 42, "paket_sha256": H, "person": null,
            "quelle": "12563345c1b77295454eb52fdd89282c215cf4fc", "vorher": H, "zeit": "2026-12-08T10:00:00.000Z"
        }))
    }

    fn ausgerollt() -> Map<String, Value> {
        obj(json!({
            "aktion": "zurueck", "aktionsname": "kern.ausgerollt", "alt_paket_sha256": H, "ergebnis": "ausgerollt",
            "fassung": 2, "kennung": "as-1-2", "kern_fassung": 40, "paket_sha256": H, "vorher": H,
            "zeit": "2026-12-08T10:00:00.000Z"
        }))
    }

    fn abgelehnt() -> Map<String, Value> {
        obj(json!({
            "aktionsname": "kern.abgelehnt", "code": "anker.rueckschritt", "ergebnis": "abgelehnt", "fassung": 2,
            "kennung": null, "stelle": "dienst", "vorgang": "kern.bestaetigen", "vorher": H,
            "zeit": "2026-12-08T10:00:00.000Z"
        }))
    }

    fn mit(mut m: Map<String, Value>, k: &str, v: Value) -> Map<String, Value> {
        m.insert(k.to_owned(), v);
        m
    }

    fn ohne(mut m: Map<String, Value>, k: &str) -> Map<String, Value> {
        m.remove(k);
        m
    }

    #[test]
    fn the_three_kinds_pass() {
        assert!(anker_form(&bestaetigt()));
        assert!(anker_form(&ausgerollt()));
        assert!(anker_form(&abgelehnt()));
        let mensch = mit(
            mit(bestaetigt(), "handelnd", json!("mensch")),
            "person",
            json!(format!("ps_{}", "a".repeat(32))),
        );
        assert!(anker_form(&mensch));
        assert!(anker_form(&mit(
            mit(abgelehnt(), "kennung", json!("as-5-6")),
            "stelle",
            json!("ausroller")
        )));
        assert!(anker_form(&mit(abgelehnt(), "vorgang", json!("ausrollen"))));
        assert!(anker_form(&mit(bestaetigt(), "quelle", json!(H))));
        assert!(anker_form(&mit(ausgerollt(), "aktion", json!("ausrollen"))));
    }

    /// The three kinds exist only in version 2 of a line: the check of a line kind refuses them in any other version.
    #[test]
    fn only_in_version_2() {
        use crate::kette::pruefen::zeilenart_ok;
        for m in [bestaetigt(), ausgerollt(), abgelehnt()] {
            assert!(zeilenart_ok(&m, true));
            assert!(!zeilenart_ok(&m, false));
        }
    }

    #[test]
    fn every_field_of_every_kind_is_needed() {
        for m in [bestaetigt(), ausgerollt(), abgelehnt()] {
            for k in m.keys() {
                assert!(!anker_form(&ohne(m.clone(), k)), "without {k}");
            }
            assert!(!anker_form(&mit(m.clone(), "pfad", json!("/x"))));
            assert!(!anker_form(&mit(m.clone(), "fassung", json!(1))));
            assert!(!anker_form(&mit(m.clone(), "vorher", json!("0"))));
            assert!(!anker_form(&mit(m.clone(), "zeit", json!("2026-12-08"))));
        }
    }

    #[test]
    fn values_out_of_form_fail() {
        let b = bestaetigt;
        let schlecht = [
            mit(b(), "aktionsname", json!("kern.bestaetigung")),
            mit(b(), "ergebnis", json!("ok")),
            mit(b(), "aktion", json!("x")),
            mit(b(), "kern_fassung", json!(0)),
            mit(b(), "kern_fassung", json!("1")),
            mit(b(), "handelnd", json!("mensch")),
            mit(b(), "person", json!(format!("ps_{}", "a".repeat(32)))),
            mit(b(), "handelnd", json!("person")),
            mit(b(), "kennung", json!("as-1")),
            mit(b(), "quelle", json!("main")),
            mit(b(), "begruendung_sha256", json!("text")),
            mit(b(), "paket_sha256", json!(1)),
            mit(ausgerollt(), "ergebnis", json!("bestaetigt")),
            mit(ausgerollt(), "aktion", json!(null)),
            mit(ausgerollt(), "kern_fassung", json!(0)),
            mit(ausgerollt(), "kennung", json!("x")),
            mit(ausgerollt(), "alt_paket_sha256", json!("")),
            mit(ausgerollt(), "paket_sha256", json!("")),
            mit(abgelehnt(), "ergebnis", json!("ausgerollt")),
            mit(abgelehnt(), "code", json!("pk.io")),
            mit(abgelehnt(), "kennung", json!("as-")),
            mit(abgelehnt(), "kennung", json!(1)),
            mit(abgelehnt(), "stelle", json!("client")),
            mit(abgelehnt(), "vorgang", json!("freigabe.pruefen")),
        ];
        for m in schlecht {
            assert!(!anker_form(&m), "{m:?}");
        }
    }

    #[test]
    fn helpers() {
        assert!(kennung_ok("as-1799999000000-1"));
        assert!(kennung_ok(&format!(
            "as-{}-{}",
            "9".repeat(20),
            "1".repeat(20)
        )));
        for k in [
            "as--1",
            "as-1-",
            "as-a-1",
            "xs-1-1",
            "as-1-2-3",
            &format!("as-{}-1", "1".repeat(21)),
        ] {
            assert!(!kennung_ok(k), "{k}");
        }
        assert!(code_ok("anker.nachweis_zu_schnell"));
        assert!(code_ok(&format!("anker.{}", "a".repeat(40))));
        for c in [
            "anker.",
            "anker.A",
            "anker.a-b",
            "x.a",
            &format!("anker.{}", "a".repeat(41)),
        ] {
            assert!(!code_ok(c), "{c}");
        }
        assert!(quelle_ok(&"a".repeat(40)) && quelle_ok(&"0".repeat(64)));
        assert!(
            !quelle_ok(&"a".repeat(41))
                && !quelle_ok(&"A".repeat(40))
                && !quelle_ok(&"g".repeat(40))
        );
        assert!(pseudonym_ok(&format!("ps_{}", "f".repeat(32))));
        assert!(!pseudonym_ok(&format!("ps_{}", "f".repeat(31))));
        assert!(!pseudonym_ok(&format!("px_{}", "f".repeat(32))));
        assert!(!pseudonym_ok(&format!("ps_{}", "F".repeat(32))));
    }

    /// The two sources take the three kinds through the writer, and the check of a source finds them whole; another
    /// kind stays `form_falsch`, another source `feld_ungueltig:quelle`.
    #[test]
    fn written_and_checked_in_both_sources() {
        use crate::kette::{Fehler, NULL_HASH, abschnitt, anhaengen_zeile, pruefe_quelle};
        let ordner = std::env::temp_dir().join(format!("formate-anker-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        std::fs::create_dir(&ordner).expect("folder");
        let zeit = 1_797_000_000_000;
        let ohne_kette = |mut m: Map<String, Value>| {
            for k in ["fassung", "vorher", "zeit"] {
                m.remove(k);
            }
            Value::Object(m)
        };
        for quelle in ["anker", "ausrollen"] {
            assert_eq!(
                abschnitt(quelle, zeit),
                Ok(format!("{quelle}-2026-12.jsonl"))
            );
        }
        for z in [bestaetigt(), abgelehnt()] {
            anhaengen_zeile(&ordner, "anker", zeit, &ohne_kette(z)).expect("line");
        }
        for z in [ausgerollt(), abgelehnt()] {
            anhaengen_zeile(&ordner, "ausrollen", zeit, &ohne_kette(z)).expect("line");
        }
        for quelle in ["anker", "ausrollen"] {
            let p = pruefe_quelle(&ordner, quelle, NULL_HASH, None).expect("source");
            assert!(p.ok(), "{}", p.ausgabe());
        }
        let fremd = ohne_kette(mit(abgelehnt(), "aktionsname", json!("kern.anders")));
        assert_eq!(
            anhaengen_zeile(&ordner, "anker", zeit, &fremd),
            Err(Fehler::FeldUngueltig("zeile"))
        );
        assert_eq!(
            anhaengen_zeile(&ordner, "ankerx", zeit, &ohne_kette(abgelehnt())),
            Err(Fehler::FeldUngueltig("quelle"))
        );
        std::fs::remove_dir_all(&ordner).expect("cleanup");
    }
}
