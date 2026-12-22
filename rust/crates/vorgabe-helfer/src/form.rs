//! The form of the company default as far as the helper checks it (contract 15.12.3, stages H4, H8 and H10), the form of
//! the request (H8) and the comparison of H10: `admins` stays, nothing changes outside `leseklassen` and `werte`, and every
//! value of `werte` has type, values and limits of its line of the catalogue. Whether a class or a group is one of the company
//! the helper does not check; that is the work of `setzen` in the service and of the loader.

use serde_json::{Map, Value};

use crate::code::Code;
pub use regelebenen::katalog::{LESEKLASSEN, LESEKLASSEN_MAX};
pub use regelebenen::vorgabe::{ADMINS, WERTE, ist_konto};

/// `true` for 64 lower-case hex digits.
#[must_use]
pub fn ist_hex64(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The admin accounts of `inhalt` if it has the form of the company default (H4): an object with at least `admins`
/// (distinct accounts) and `leseklassen` (at most 4096 objects with exactly `ebene` `nutzer` or `gruppe`, `wer` and
/// `klasse` as strings, each pair of `ebene` and `wer` once). `None` otherwise. The rule is the one of the library
/// (`regelebenen::vorgabe::admins_der_form`), the same for the helper and the service.
#[must_use]
pub fn admins_der_vorgabe(inhalt: &Value) -> Option<Vec<&str>> {
    regelebenen::vorgabe::admins_der_form(inhalt)
}

/// A request in the form of H8.
#[derive(Debug, Clone, PartialEq)]
pub struct Anfrage {
    /// sha256 (hex, lower case) of the bytes the client read last.
    pub basis: String,
    /// The whole new company default.
    pub inhalt: Value,
}

/// The confirmation of an open request by a second admin (`Bestaetigen`, contract 15.12.7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bestaetigung {
    /// The id of the request, as the answer to `Beantragen` named it.
    pub antrag: String,
    /// sha256 (hex, lower case) of the file the request was made against.
    pub basis: String,
    /// sha256 (hex, lower case) of the bytes the helper writes for the content of the request.
    pub neu: String,
}

/// One request to the helper by its `art` (H8; contract 15.12.2 and 15.12.7).
#[derive(Debug, Clone, PartialEq)]
pub enum Auftrag {
    /// `Ersetzen`: replace the file now (H9 to H12).
    Ersetzen(Anfrage),
    /// `Beantragen`: hold a loosening as a request until a second admin confirms it (H9, H10, H10b).
    Beantragen(Anfrage),
    /// `Bestaetigen`: confirm the open request of another admin and replace the file with its content (H10c, H10 to H12).
    Bestaetigen(Bestaetigung),
    /// `Offene`: the open requests against the valid file, read only.
    Offene,
}

/// Most characters of the id of a request in `Bestaetigen`.
pub const KENNUNG_MAX: usize = 64;

fn hex_feld(o: &Map<String, Value>, k: &str) -> Option<String> {
    o.get(k)
        .and_then(Value::as_str)
        .filter(|s| ist_hex64(s))
        .map(str::to_owned)
}

fn ist_kennung(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= KENNUNG_MAX
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// The request if `wert` is an object with `fassung` `1` (an integer) and exactly the fields of its `art` (H8), `None`
/// otherwise:
/// - `Ersetzen` and `Beantragen`: `art`, `fassung`, `basis` (64 hex digits, lower case) and `inhalt` in the form of H4;
/// - `Bestaetigen`: `art`, `fassung`, `antrag` (1 to [`KENNUNG_MAX`] characters of `a-z`, `A-Z`, `0-9` and `-`), `basis` and
///   `neu` (64 hex digits, lower case each);
/// - `Offene`: `art` and `fassung`.
#[must_use]
pub fn auftrag(wert: Value) -> Option<Auftrag> {
    let Value::Object(mut o) = wert else {
        return None;
    };
    if o.get("fassung").and_then(Value::as_u64) != Some(1) {
        return None;
    }
    let art = o.get("art").and_then(Value::as_str)?.to_owned();
    match art.as_str() {
        "Ersetzen" | "Beantragen" => {
            if o.len() != 4 {
                return None;
            }
            let basis = hex_feld(&o, "basis")?;
            let inhalt = o.remove("inhalt")?;
            admins_der_vorgabe(&inhalt)?;
            let a = Anfrage { basis, inhalt };
            Some(if art == "Ersetzen" {
                Auftrag::Ersetzen(a)
            } else {
                Auftrag::Beantragen(a)
            })
        }
        "Bestaetigen" => {
            if o.len() != 5 {
                return None;
            }
            let antrag = o
                .get("antrag")
                .and_then(Value::as_str)
                .filter(|s| ist_kennung(s))?;
            Some(Auftrag::Bestaetigen(Bestaetigung {
                antrag: antrag.to_owned(),
                basis: hex_feld(&o, "basis")?,
                neu: hex_feld(&o, "neu")?,
            }))
        }
        "Offene" => (o.len() == 2).then_some(Auftrag::Offene),
        _ => None,
    }
}

/// The request if `wert` is an object with exactly `art` `Ersetzen`, `fassung` `1` (an integer), `basis` (64 hex digits,
/// lower case) and `inhalt` in the form of H4 (H8). `None` otherwise, also for the other kinds of [`auftrag`].
#[must_use]
pub fn anfrage(wert: Value) -> Option<Anfrage> {
    if let Auftrag::Ersetzen(a) = auftrag(wert)? {
        Some(a)
    } else {
        None
    }
}

fn ohne_leseklassen(o: &Map<String, Value>) -> Map<String, Value> {
    o.iter()
        .filter(|(k, _)| k.as_str() != LESEKLASSEN)
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// `true` if `neu` and `alt` are objects that are equal outside `leseklassen`: the list of the admins, every other key and
/// the set of keys. The rule of H10 up to 16.12.2026; H10 is now [`aenderung_pruefen`].
#[must_use]
pub fn nur_leseklassen_anders(alt: &Value, neu: &Value) -> bool {
    match (alt.as_object(), neu.as_object()) {
        (Some(a), Some(n)) => ohne_leseklassen(a) == ohne_leseklassen(n),
        _ => false,
    }
}

fn ohne_leseklassen_und_werte(o: &Map<String, Value>) -> Map<String, Value> {
    o.iter()
        .filter(|(k, _)| k.as_str() != LESEKLASSEN && k.as_str() != WERTE)
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// H10 (contract 15.12.3): `neu` against the valid file `alt`, in this order.
///
/// # Errors
/// - [`Code::AdminsGeaendert`]: the list `admins` differs (or one of the two is no object).
/// - [`Code::AusserLeseklassen`]: anything outside `leseklassen` and `werte` differs, also the set of keys.
/// - [`Code::WertUngueltig`]: a value of `werte` in `neu` fails [`regelebenen::katalog::wert_der_form`] for its line.
pub fn aenderung_pruefen(alt: &Value, neu: &Value) -> Result<(), Code> {
    let (Some(a), Some(n)) = (alt.as_object(), neu.as_object()) else {
        return Err(Code::AdminsGeaendert);
    };
    if a.get(ADMINS) != n.get(ADMINS) {
        return Err(Code::AdminsGeaendert);
    }
    if ohne_leseklassen_und_werte(a) != ohne_leseklassen_und_werte(n) {
        return Err(Code::AusserLeseklassen);
    }
    let gut = n.get(WERTE).and_then(Value::as_object).is_none_or(|w| {
        w.iter().all(|(k, v)| {
            regelebenen::katalog::eintrag(k)
                .is_some_and(|e| regelebenen::katalog::wert_der_form(e, v))
        })
    });
    if gut {
        Ok(())
    } else {
        Err(Code::WertUngueltig)
    }
}

/// H10a (contract 15.12.3, G4): `true` if `neu` loosens the level `firma` against the valid file `alt`. The rule is the one of the
/// library, the same for the helper and the service (`regelebenen::katalog::lockert_firma`): every key of `werte` in one of the two,
/// and `leseklassen`. A key without a line of the catalogue counts as a loosening (fail closed); [`aenderung_pruefen`] has refused
/// such a key in `neu` before.
#[must_use]
pub fn lockert(alt: &Value, neu: &Value) -> bool {
    let werte = |v: &Value| {
        v.get(WERTE)
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default()
    };
    let (vorher, nachher) = (werte(alt), werte(neu));
    let wert_lockert = vorher.keys().chain(nachher.keys()).any(|k| {
        regelebenen::katalog::eintrag(k)
            .is_none_or(|e| regelebenen::katalog::lockert_firma(e, vorher.get(k), nachher.get(k)))
    });
    wert_lockert
        || regelebenen::katalog::eintrag(LESEKLASSEN).is_none_or(|e| {
            regelebenen::katalog::lockert_firma(e, alt.get(LESEKLASSEN), neu.get(LESEKLASSEN))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn le(ebene: &str, wer: &str) -> Value {
        json!({"ebene": ebene, "wer": wer, "klasse": "intern"})
    }

    #[test]
    fn konto_und_hex() {
        for gut in [
            "a",
            "_",
            "konto-admin",
            "k0_9-x",
            "_a",
            "max.muster",
            "max.muster@firma.example",
            "a.",
            "a..b",
        ] {
            assert!(ist_konto(gut), "{gut}");
        }
        for schlecht in [
            "",
            "-a",
            "0a",
            "A",
            "Max.Muster",
            "konto admin",
            "konto\n",
            "kö",
            "a/b",
            ".a",
            ".",
            "..",
            "a@",
            "@a",
            "a@b@c",
            "a@b_c",
            "a@B.example",
        ] {
            assert!(!ist_konto(schlecht), "{schlecht:?}");
        }
        assert!(ist_konto(&format!("a{}", "b".repeat(63))));
        assert!(!ist_konto(&format!("a{}", "b".repeat(64))));
        assert!(ist_konto(&format!("a@{}", "d".repeat(190))));
        assert!(!ist_konto(&format!("a@{}", "d".repeat(191))));
        assert!(ist_hex64(&"0123456789abcdef".repeat(4)));
        assert!(!ist_hex64(&"0123456789abcdef".repeat(4).to_uppercase()));
        assert!(!ist_hex64(&"0".repeat(63)));
        assert!(!ist_hex64(&"0".repeat(65)));
        assert!(!ist_hex64(&format!("{}g", "0".repeat(63))));
        assert!(!ist_hex64(&format!("{}/", "0".repeat(63))));
        assert!(!ist_hex64(&format!("{}`", "0".repeat(63))));
    }

    #[test]
    fn form_der_vorgabe() {
        let gut = json!({"admins": ["konto-a", "konto-b"], "leseklassen": [le("nutzer", "x"), le("gruppe", "x")]});
        assert_eq!(admins_der_vorgabe(&gut), Some(vec!["konto-a", "konto-b"]));
        let mehr = json!({"admins": [], "leseklassen": [], "weiteres": 1});
        assert_eq!(
            admins_der_vorgabe(&mehr),
            Some(vec![]),
            "a further key is no load error"
        );
        for schlecht in [
            json!([]),
            json!({"admins": []}),
            json!({"leseklassen": []}),
            json!({"admins": "konto-a", "leseklassen": []}),
            json!({"admins": ["konto-a", "konto-a"], "leseklassen": []}),
            json!({"admins": ["Konto"], "leseklassen": []}),
            json!({"admins": [1], "leseklassen": []}),
            json!({"admins": [], "leseklassen": {}}),
            json!({"admins": [], "leseklassen": [1]}),
            json!({"admins": [], "leseklassen": [le("nutzer", "x"), le("nutzer", "x")]}),
            json!({"admins": [], "leseklassen": [le("firma", "x")]}),
            json!({"admins": [], "leseklassen": [{"ebene": "nutzer", "wer": "x"}]}),
            json!({"admins": [], "leseklassen": [{"ebene": "nutzer", "wer": "x", "klasse": 1}]}),
            json!({"admins": [], "leseklassen": [{"ebene": "nutzer", "wer": 1, "klasse": "a"}]}),
            json!({"admins": [], "leseklassen": [{"ebene": 1, "wer": "x", "klasse": "a"}]}),
            json!({"admins": [], "leseklassen": [{"ebene": "nutzer", "wer": "x", "klasse": "a", "k": []}]}),
            json!({"admins": [], "leseklassen": [{"ebene": "nutzer", "wer": "x", "kl": "a", "k": []}]}),
        ] {
            assert_eq!(admins_der_vorgabe(&schlecht), None, "{schlecht}");
        }
    }

    #[test]
    fn grenze_der_leseklassen() {
        let liste: Vec<Value> = (0..LESEKLASSEN_MAX)
            .map(|i| le("nutzer", &format!("k{i}")))
            .collect();
        let mut v = json!({"admins": [], "leseklassen": liste});
        assert!(admins_der_vorgabe(&v).is_some(), "4096 entries");
        v["leseklassen"]
            .as_array_mut()
            .expect("list")
            .push(le("nutzer", "eins-mehr"));
        assert!(admins_der_vorgabe(&v).is_none(), "4097 entries");
    }

    #[test]
    fn form_der_anfrage() {
        let inhalt = json!({"admins": ["konto-a"], "leseklassen": []});
        let basis = "a".repeat(64);
        let gut = json!({"art": "Ersetzen", "fassung": 1, "basis": basis, "inhalt": inhalt});
        assert_eq!(
            anfrage(gut.clone()),
            Some(Anfrage {
                basis: basis.clone(),
                inhalt: inhalt.clone()
            })
        );
        let mut falsch = Vec::new();
        for (k, v) in [
            ("art", json!("Lesen")),
            ("art", json!(1)),
            ("fassung", json!(2)),
            ("fassung", json!(1.0)),
            ("fassung", json!(true)),
            ("fassung", json!("1")),
            ("basis", json!("alt")),
            ("basis", json!(1)),
            ("inhalt", json!(["kein", "objekt"])),
            ("inhalt", json!({"admins": ["konto-a"]})),
        ] {
            let mut x = gut.clone();
            x[k] = v;
            falsch.push(x);
        }
        let mut weiter = gut.clone();
        weiter["noch"] = json!(1);
        falsch.push(weiter);
        for k in ["art", "fassung", "basis", "inhalt"] {
            let mut x = gut.clone();
            x.as_object_mut().expect("object").remove(k);
            falsch.push(x);
        }
        falsch.push(json!([gut.clone()]));
        for x in falsch {
            assert_eq!(anfrage(x.clone()), None, "{x}");
        }
    }

    #[test]
    fn form_der_arten() {
        let inhalt = json!({"admins": ["konto-a"], "leseklassen": []});
        let basis = "a".repeat(64);
        let neu = "b".repeat(64);
        let soll = Anfrage {
            basis: basis.clone(),
            inhalt: inhalt.clone(),
        };
        let ersetzen = json!({"art": "Ersetzen", "fassung": 1, "basis": basis, "inhalt": inhalt});
        let mut beantragen = ersetzen.clone();
        beantragen["art"] = json!("Beantragen");
        let bestaetigen = json!({"art": "Bestaetigen", "fassung": 1, "antrag": "an-1-2", "basis": basis, "neu": neu});
        assert_eq!(
            auftrag(ersetzen.clone()),
            Some(Auftrag::Ersetzen(soll.clone()))
        );
        assert_eq!(auftrag(beantragen.clone()), Some(Auftrag::Beantragen(soll)));
        assert_eq!(
            auftrag(bestaetigen.clone()),
            Some(Auftrag::Bestaetigen(Bestaetigung {
                antrag: "an-1-2".into(),
                basis: basis.clone(),
                neu: neu.clone()
            }))
        );
        assert_eq!(
            auftrag(json!({"art": "Offene", "fassung": 1})),
            Some(Auftrag::Offene)
        );
        assert_eq!(
            anfrage(beantragen.clone()),
            None,
            "anfrage takes Ersetzen only"
        );
        let mut falsch = vec![
            json!({"art": "Offene", "fassung": 1, "basis": basis}),
            json!({"art": "Bestaetigen", "fassung": 1, "antrag": "an-1-2", "basis": basis}),
            json!({"art": "Ersetzen", "fassung": 1, "basis": basis, "inhalt": {"admins": []}, "neu": neu}),
            json!({"art": "Beantragen", "fassung": 1, "basis": basis}),
            json!({"art": "Offen", "fassung": 1}),
        ];
        let mut x = bestaetigen.clone();
        x["neu"] = json!(1);
        falsch.push(x);
        let mut x = bestaetigen;
        x["antrag"] = json!("an_1");
        falsch.push(x);
        let mut x = beantragen;
        x["inhalt"] = json!({"admins": ["konto-a"]});
        falsch.push(x);
        let mut x = ersetzen;
        x["fassung"] = json!(1.0);
        falsch.push(x);
        for x in falsch {
            assert_eq!(auftrag(x.clone()), None, "{x}");
        }
        assert!(ist_kennung(&"a".repeat(KENNUNG_MAX)));
        assert!(!ist_kennung(&"a".repeat(KENNUNG_MAX + 1)));
        assert!(!ist_kennung(""));
    }

    #[test]
    fn nur_leseklassen() {
        let alt = json!({"admins": ["a"], "leseklassen": [], "x": 1});
        assert!(nur_leseklassen_anders(&alt, &alt));
        assert!(nur_leseklassen_anders(
            &alt,
            &json!({"admins": ["a"], "leseklassen": [le("nutzer", "n")], "x": 1})
        ));
        for neu in [
            json!({"admins": ["a", "b"], "leseklassen": [], "x": 1}),
            json!({"admins": [], "leseklassen": [], "x": 1}),
            json!({"admins": ["a"], "leseklassen": []}),
            json!({"admins": ["a"], "leseklassen": [], "x": 2}),
            json!({"admins": ["a"], "leseklassen": [], "x": 1, "y": 1}),
            json!(["a"]),
        ] {
            assert!(!nur_leseklassen_anders(&alt, &neu), "{neu}");
        }
        assert!(!nur_leseklassen_anders(&json!([]), &json!([])));
    }

    #[test]
    fn h10a_lockerung_in_werte_und_leseklassen() {
        let alt = json!({"admins": ["a"], "leseklassen": [le("gruppe", "g")], "werte": {"aufsicht.freigabefrist_ms": 30000}});
        assert!(!lockert(&alt, &alt), "the same file");
        let mit = |k: &str, v: Value| {
            let mut x = alt.clone();
            x[k] = v;
            x
        };
        for neu in [
            mit("werte", json!({"aufsicht.freigabefrist_ms": 120_000})),
            mit(
                "werte",
                json!({"aufsicht.freigabefrist_ms": 30000, "optionen.lokale_ca": true}),
            ),
            mit("werte", json!({})),
            mit(
                "werte",
                json!({"aufsicht.freigabefrist_ms": 30000, "kein-schluessel": 1}),
            ),
            mit("leseklassen", json!([le("gruppe", "g"), le("nutzer", "n")])),
            mit(
                "leseklassen",
                json!([{"ebene": "gruppe", "wer": "g", "klasse": "kundendaten"}]),
            ),
        ] {
            assert!(lockert(&alt, &neu), "{neu}");
        }
        // the counter-check: the same keys as a narrowing
        for neu in [
            mit("werte", json!({"aufsicht.freigabefrist_ms": 20000})),
            mit(
                "werte",
                json!({"aufsicht.freigabefrist_ms": 30000, "optionen.lokale_ca": false}),
            ),
            mit("leseklassen", json!([])),
        ] {
            assert!(!lockert(&alt, &neu), "{neu}");
        }
        // a file without `werte` against one with a narrowing value
        let ohne = json!({"admins": ["a"], "leseklassen": []});
        assert!(!lockert(
            &ohne,
            &json!({"admins": ["a"], "leseklassen": [], "werte": {"gate.sperrliste": ["x"]}})
        ));
        assert!(lockert(
            &ohne,
            &json!({"admins": ["a"], "leseklassen": [], "werte": {"gate.mcp": ["s1"]}})
        ));
    }

    #[test]
    fn h10_admins_rest_und_werte() {
        let alt = json!({"admins": ["a"], "leseklassen": [], "x": 1});
        assert_eq!(aenderung_pruefen(&alt, &alt), Ok(()));
        assert_eq!(
            aenderung_pruefen(
                &alt,
                &json!({"admins": ["a"], "leseklassen": [le("nutzer", "n")], "x": 1, "werte": {"optionen.lokale_ca": true}})
            ),
            Ok(()),
            "leseklassen and a new field werte"
        );
        for neu in [
            json!({"admins": ["a", "b"], "leseklassen": [], "x": 1}),
            json!({"admins": [], "leseklassen": [], "x": 1}),
            json!({"admins": ["b"], "leseklassen": [], "x": 2}),
            json!({"leseklassen": [], "x": 1}),
            json!(["a"]),
        ] {
            assert_eq!(
                aenderung_pruefen(&alt, &neu),
                Err(Code::AdminsGeaendert),
                "{neu}"
            );
        }
        for neu in [
            json!({"admins": ["a"], "leseklassen": []}),
            json!({"admins": ["a"], "leseklassen": [], "x": 2}),
            json!({"admins": ["a"], "leseklassen": [], "x": 1, "y": 1}),
        ] {
            assert_eq!(
                aenderung_pruefen(&alt, &neu),
                Err(Code::AusserLeseklassen),
                "{neu}"
            );
        }
        for werte in [
            json!({"aufsicht.freigabefrist_ms": 0}),
            json!({"optionen.lokale_ca": "an"}),
            json!({"harnesses": {"intern": ["kein-harness"]}}),
            json!({"optionen.lokale_ca": true, "effort.grenzen": [{"harness": "copilot", "erlaubt": []}]}),
        ] {
            let neu = json!({"admins": ["a"], "leseklassen": [], "x": 1, "werte": werte});
            assert_eq!(
                aenderung_pruefen(&alt, &neu),
                Err(Code::WertUngueltig),
                "{neu}"
            );
        }
        let gut = json!({"admins": ["a"], "leseklassen": [], "x": 1, "werte": {
            "aufsicht.freigabefrist_ms": 30000,
            "effort.grenzen": [{"harness": "copilot", "klasse": "kundendaten", "erlaubt": ["low"]}],
            "harnesses": {"intern": ["claude"]}
        }});
        assert_eq!(
            aenderung_pruefen(&alt, &gut),
            Ok(()),
            "classes the value names itself"
        );
    }
}
