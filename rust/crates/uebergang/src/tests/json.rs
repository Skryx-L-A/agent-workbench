use serde_json::{Value, json};

use crate::json::{genau, ist_eins, ist_sha256, lesen, text_karte, text_liste};

#[test]
fn a_duplicate_key_is_an_error_on_every_level() {
    for text in [
        r#"{"a":1,"a":2}"#,
        r#"{"x":{"a":1,"a":2}}"#,
        r#"{"x":[{"a":1,"a":1}]}"#,
    ] {
        assert!(lesen(text.as_bytes()).is_err(), "{text}");
    }
}

#[test]
fn the_same_key_in_different_objects_is_fine() {
    let wert = lesen(br#"{"a":{"a":1},"b":[{"a":2}]}"#).expect("valid");
    assert_eq!(wert, json!({"a": {"a": 1}, "b": [{"a": 2}]}));
}

#[test]
fn a_bom_bad_utf8_and_trailing_text_are_errors() {
    assert!(lesen(b"\xef\xbb\xbf{}").is_err());
    assert!(lesen(b"{\"a\":\"\xff\"}").is_err());
    assert!(lesen(b"{} x").is_err());
    assert!(lesen(b"").is_err());
}

#[test]
fn the_helpers_read_their_forms() {
    assert!(ist_eins(Some(&json!(1))));
    for falsch in [json!(1.0), json!(true), json!("1"), json!(2), Value::Null] {
        assert!(!ist_eins(Some(&falsch)), "{falsch}");
    }
    assert!(!ist_eins(None));
    assert_eq!(
        text_liste(&json!(["a", "b"])),
        Some(vec!["a".to_owned(), "b".to_owned()])
    );
    assert_eq!(text_liste(&json!(["a", 1])), None);
    assert_eq!(text_liste(&json!("a")), None);
    assert_eq!(text_karte(&json!({"a": "b"})).expect("a map").len(), 1);
    assert_eq!(text_karte(&json!({"a": 1})), None);
    let Value::Object(objekt) = json!({"a": 1, "b": 2}) else {
        panic!("an object");
    };
    assert!(genau(&objekt, &["a"], &["b"]));
    assert!(!genau(&objekt, &["a"], &[]));
    assert!(!genau(&objekt, &["a", "c"], &["b"]));
}

#[test]
fn a_sha256_is_64_lower_case_hex_digits() {
    assert!(ist_sha256(&"a".repeat(64)));
    assert!(!ist_sha256(&"A".repeat(64)));
    assert!(!ist_sha256(&"a".repeat(63)));
    assert!(!ist_sha256(&"g".repeat(64)));
}
