use std::collections::BTreeMap;

use formate::kette::sha256_hex;

use super::{KD, kd, klassen};
use crate::Fehler;
use crate::eingabe::{Grund, ist_lesen, klassendatei_lesen, pfad_form, pfad_gesperrt};

fn grund(text: &str) -> Grund {
    match klassendatei_lesen(text.as_bytes(), &klassen()) {
        Err(Fehler::KlassendateiUngueltig(g)) => g,
        andere => panic!("expected a reason, got {andere:?}"),
    }
}

#[test]
fn a_valid_class_file_is_read() {
    let k = kd();
    assert_eq!(k.sha256, sha256_hex(KD.as_bytes()));
    assert_eq!(k.vorgabe, "intern");
    assert_eq!(k.ordner["f2"].kunden, ["k-rad"]);
    assert!(!k.ordner["f1"].senken);
    assert_eq!(k.altklassen.len(), 4);
}

#[test]
fn without_vorgabe_the_default_class_of_the_settings_counts() {
    let text = KD.replace(r#","vorgabe":"intern""#, "");
    let k = klassendatei_lesen(text.as_bytes(), &klassen()).expect("valid");
    assert_eq!(k.vorgabe, "kundendaten");
}

#[test]
fn the_first_reason_wins() {
    let zwei = KD
        .replace(r#""fassung":1"#, r#""fassung":2"#)
        .replace(r#""klasse":"intern""#, r#""klasse":"gibtesnicht""#);
    assert_eq!(grund(&zwei), Grund::Fassung);
    assert_eq!(grund(r#"{"fassung":1}"#), Grund::Form);
    assert_eq!(
        grund(&KD.replace(r#""fassung":1"#, r#""fassung":true"#)),
        Grund::Fassung
    );
    assert_eq!(
        grund(&KD.replace(r#""fassung":1"#, r#""fassung":1.0"#)),
        Grund::Fassung
    );
    assert_eq!(
        grund(&KD.replace(r#""PUBLIC""#, r#""public""#)),
        Grund::AltklassenUnvollstaendig
    );
    assert_eq!(
        grund(&KD.replace(r#""f1":{"klasse":"intern"}"#, r#""f1":{"klasse":"x"}"#)),
        Grund::KlasseUnbekannt
    );
    assert_eq!(
        grund(&KD.replace(r#""CUSTOMER":"kundendaten""#, r#""CUSTOMER":"vertraulich""#)),
        Grund::AltklassenKunde
    );
    assert_eq!(
        grund(&KD.replace(r#""PUBLIC":"oeffentlich""#, r#""PUBLIC":"vertraulich""#)),
        Grund::AltklassenReihenfolge
    );
    assert_eq!(grund(&KD.replace(r#""f1""#, r#""f1/""#)), Grund::PfadForm);
    assert_eq!(
        grund(&KD.replace(r#""f1""#, r#""a/.git""#)),
        Grund::PfadGesperrt
    );
    assert_eq!(grund(&KD.replace("k-rad", "k-xyz")), Grund::KundeUnbekannt);
}

#[test]
fn equal_ranks_of_old_names_are_allowed() {
    let text = KD.replace(r#""PUBLIC":"oeffentlich""#, r#""PUBLIC":"intern""#);
    assert!(klassendatei_lesen(text.as_bytes(), &klassen()).is_ok());
}

#[test]
fn no_json_or_a_duplicate_key_is_unreadable_not_invalid() {
    for text in [
        "{\"fassung\": 1,",
        "[]",
        "null",
        r#"{"fassung":1,"fassung":1}"#,
    ] {
        assert_eq!(
            klassendatei_lesen(text.as_bytes(), &klassen()),
            Err(Fehler::Unlesbar("klassendatei")),
            "{text}"
        );
    }
}

#[test]
fn the_form_of_a_path() {
    for gut in ["a", "a/b", "ä/ö", "a b"] {
        assert!(pfad_form(gut), "{gut}");
    }
    for schlecht in [
        "", "/a", "a/", "a//b", ".", "..", "a/./b", "a/../b", "a\\b", "a\u{7}b", "a\u{85}b",
    ] {
        assert!(!pfad_form(schlecht), "{schlecht:?}");
    }
}

#[test]
fn a_locked_part_is_found_after_folding() {
    for gesperrt in [
        "90-secrets",
        "a/90-SECRETS/b",
        "_Meta",
        "x/.git",
        ".obsidian",
        "a/.hidden",
        "90-\u{17f}ecrets",
    ] {
        assert!(pfad_gesperrt(gesperrt), "{gesperrt}");
    }
    for frei in ["secrets", "90-secrets2", "a/meta", "a/b.c", "_meta2"] {
        assert!(!pfad_gesperrt(frei), "{frei}");
    }
}

#[test]
fn the_codes_of_the_reasons() {
    let alle = [
        Grund::Form,
        Grund::Fassung,
        Grund::AltklassenUnvollstaendig,
        Grund::KlasseUnbekannt,
        Grund::AltklassenReihenfolge,
        Grund::AltklassenKunde,
        Grund::PfadForm,
        Grund::PfadGesperrt,
        Grund::KundeUnbekannt,
    ];
    let codes: Vec<&str> = alle.iter().map(|g| g.code()).collect();
    assert_eq!(
        codes,
        [
            "form",
            "fassung",
            "altklassen-unvollstaendig",
            "klasse-unbekannt",
            "altklassen-reihenfolge",
            "altklassen-kunde",
            "pfad-form",
            "pfad-gesperrt",
            "kunde-unbekannt"
        ]
    );
}

#[test]
fn the_old_state_is_translated() {
    let text = r#"{"folders":{"a":{"class":" internal "},"b":{"class":"SECRET"},"c":{"class":"CUSTOMER","customers":["BROT","k-rad","BROT"]}},"folder_default":{"class":"PUBLIC"}}"#;
    let mut kd = kd();
    kd.altkunden = BTreeMap::from([("BROT".to_owned(), "k-brot".to_owned())]);
    let ist = ist_lesen(text.as_bytes(), &klassen(), &kd).expect("valid");
    assert_eq!(ist.ordner["a"].klasse, "intern");
    assert_eq!(ist.ordner["b"].klasse, "kundendaten");
    assert_eq!(ist.ordner["c"].kunden, ["k-brot", "k-rad"]);
    assert_eq!(ist.vorgabe.klasse, "oeffentlich");
    assert_eq!(ist.sha256, sha256_hex(text.as_bytes()));
}

#[test]
fn a_wrong_form_of_the_old_state_is_unreadable() {
    let kd = kd();
    for text in [
        r#"{"folders":{}}"#,
        r#"{"folder_default":{"class":"PUBLIC"}}"#,
        r#"{"folders":[],"folder_default":{"class":"PUBLIC"}}"#,
        r#"{"folders":{},"folder_default":{"class":1}}"#,
        r#"{"folders":{"a":{}},"folder_default":{"class":"PUBLIC"}}"#,
        r#"{"folders":{},"folder_default":{"class":"PUBLIC","x":1}}"#,
        r#"{"folders":{},"folder_default":{"class":"PUBLIC","customers":"a"}}"#,
        r#"{"folders":{},"folder_default":{"class":"PUBLIC"},"x":1}"#,
        "nope",
    ] {
        assert_eq!(
            ist_lesen(text.as_bytes(), &klassen(), &kd),
            Err(Fehler::Unlesbar("ist-stand")),
            "{text}"
        );
    }
}

#[test]
fn a_placeholder_class_file_reads_an_old_state() {
    // Part B hands over such a value when the class file is invalid: all four old names to the highest class, no folders.
    let mut platzhalter = kd();
    platzhalter.altklassen = ["PUBLIC", "INTERNAL", "CONFIDENTIAL", "CUSTOMER"]
        .iter()
        .map(|n| ((*n).to_owned(), "kundendaten".to_owned()))
        .collect();
    platzhalter.altkunden = BTreeMap::new();
    platzhalter.ordner = BTreeMap::new();
    let text = r#"{"folders":{"a":{"class":"PUBLIC","customers":["x"]}},"folder_default":{"class":"nope"}}"#;
    let ist = ist_lesen(text.as_bytes(), &klassen(), &platzhalter).expect("valid form");
    assert_eq!(ist.ordner["a"].klasse, "kundendaten");
    assert_eq!(ist.ordner["a"].kunden, ["x"]);
    assert_eq!(ist.vorgabe.klasse, "kundendaten");
    assert_eq!(
        ist_lesen(b"{}", &klassen(), &platzhalter),
        Err(Fehler::Unlesbar("ist-stand"))
    );
}
