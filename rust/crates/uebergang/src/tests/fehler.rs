use serde_json::{Value, json};

use crate::Fehler;
use crate::eingabe::Grund;

#[test]
fn the_exit_codes() {
    assert_eq!(Fehler::Aufruf("x".to_owned()).code(), 2);
    assert_eq!(Fehler::Unlesbar("vorgabe").code(), 3);
    assert_eq!(Fehler::SchreibenFehlgeschlagen.code(), 3);
    assert_eq!(Fehler::KlassendateiUngueltig(Grund::Form).code(), 5);
    assert_eq!(Fehler::GeaendertSeitApply.code(), 5);
    assert_eq!(Fehler::JournalOffen.code(), 6);
}

#[test]
fn the_json_lines_are_those_of_the_schema() {
    assert_eq!(Fehler::Aufruf("x".to_owned()).als_json(), None);
    assert_eq!(
        Fehler::Unlesbar("vorgabe").als_json(),
        Some(json!({"fehler": "unlesbar"}))
    );
    assert_eq!(
        Fehler::SchreibenFehlgeschlagen.als_json(),
        Some(json!({"fehler": "schreiben-fehlgeschlagen"}))
    );
    assert_eq!(
        Fehler::KlassendateiUngueltig(Grund::PfadGesperrt).als_json(),
        Some(json!({"fehler": "klassendatei-ungueltig", "grund": "pfad-gesperrt"}))
    );
    assert_eq!(
        Fehler::GeaendertSeitApply.als_json(),
        Some(json!({"fehler": "geaendert-seit-apply"}))
    );
    assert_eq!(
        Fehler::JournalOffen.als_json(),
        Some(json!({"fehler": "journal-offen"}))
    );
}

#[test]
fn only_the_class_file_error_carries_a_reason_and_the_text_of_an_input_never_appears() {
    let alle = [
        Fehler::Unlesbar("geheimer-name"),
        Fehler::SchreibenFehlgeschlagen,
        Fehler::GeaendertSeitApply,
        Fehler::JournalOffen,
    ];
    for f in alle {
        let Some(Value::Object(zeile)) = f.als_json() else {
            panic!("an object for {f:?}");
        };
        assert_eq!(zeile.keys().collect::<Vec<_>>(), ["fehler"]);
        assert!(!Value::Object(zeile).to_string().contains("geheimer-name"));
    }
}
