//! Unit tests of the helpers of `kette.rs`; the cases of the contract run in `tests/`.

use super::{
    Fehler, Gesperrt, NULL_HASH, abschnitt, ist_sha256, schluessel_ok, zeile_gesperrt, zeit_muster,
};

type Aenderung = Box<dyn Fn(&mut Gesperrt)>;

fn muster() -> Gesperrt {
    Gesperrt {
        zeit_ms: 1_795_179_600_000,
        route: "cloud-beispiel".to_owned(),
        sitzung: "s-0001".to_owned(),
        grund: "kundendaten-an-cloud".to_owned(),
        klasse: Some("kundendaten".to_owned()),
        kunde: Some("k-beispiel".to_owned()),
        anzahl: 1,
    }
}

#[test]
fn keys_follow_the_pattern() {
    let lang_ok = format!("a{}", "b".repeat(63));
    let lang_falsch = format!("a{}", "b".repeat(64));
    for ok in ["a", "0", "a.b-c_d", "s-0001", lang_ok.as_str(), "9z"] {
        assert!(schluessel_ok(ok), "{ok}");
    }
    for falsch in [
        "",
        "A",
        "-a",
        ".a",
        "_a",
        "a b",
        "a/b",
        "ä",
        "a\n",
        "a:b",
        "a@b",
        "`",
        "{",
        lang_falsch.as_str(),
    ] {
        assert!(!schluessel_ok(falsch), "{falsch}");
    }
}

#[test]
fn sha256_text_is_64_lower_case_hex() {
    assert!(ist_sha256(NULL_HASH));
    assert!(ist_sha256(&"0123456789abcdef".repeat(4)));
    assert!(!ist_sha256(&"A".repeat(64)));
    assert!(!ist_sha256(&"g".repeat(64)));
    assert!(!ist_sha256(&"a".repeat(63)));
    assert!(!ist_sha256(&"a".repeat(65)));
    assert!(!ist_sha256(""));
    assert!(!ist_sha256(&format!("{}`", "a".repeat(63))));
    assert!(!ist_sha256(&format!("{}{{", "a".repeat(63))));
}

#[test]
fn time_pattern() {
    for ok in [
        "2026-11-20T13:00:00.000Z",
        "0000-01-01T00:00:00.000Z",
        "9999-12-31T23:59:59.999Z",
        "2026-02-31T13:00:00.000Z",
    ] {
        assert!(zeit_muster(ok), "{ok}");
    }
    for falsch in [
        "",
        "2026-11-20T13:00:00Z",
        "2026-11-20T13:00:00.000",
        "2026-11-20 13:00:00.000Z",
        "2026-13-20T13:00:00.000Z",
        "2026-00-20T13:00:00.000Z",
        "2026-11-00T13:00:00.000Z",
        "2026-11-32T13:00:00.000Z",
        "2026-11-20T24:00:00.000Z",
        "2026-11-20T13:60:00.000Z",
        "2026-11-20T13:00:60.000Z",
        "2026-11-20T13:00:00.00Z",
        "2026-11-20T13:00:00.0000Z",
        "2026-11-20T13:00:00,000Z",
        "2026/11/20T13:00:00.000Z",
        "2026-11-20T13-00:00.000Z",
        "2026-11-20T13:00-00.000Z",
        "2026-1-20T13:00:00.000Z",
        "202a-11-20T13:00:00.000Z",
        "2026-1a-20T13:00:00.000Z",
        "2026-11-2aT13:00:00.000Z",
        "2026-11-20T1a:00:00.000Z",
        "2026-11-20T13:0a:00.000Z",
        "2026-11-20T13:00:0a.000Z",
        "2026-11-20T13:00:00.00aZ",
        "2026-11-20T13:00:00.000z",
        "+026-11-20T13:00:00.000Z",
        "2026-11-20T13:00:00.000Zx",
        "２０２６-11-20T13:00:00.000Z",
    ] {
        assert!(!zeit_muster(falsch), "{falsch}");
    }
}

#[test]
fn the_first_wrong_field_wins_in_the_order_of_the_contract() {
    let falsch = "X";
    let faelle: [(&str, Aenderung); 6] = [
        ("route", Box::new(|g| g.route = falsch.to_owned())),
        ("klasse", Box::new(|g| g.klasse = Some(String::new()))),
        ("kunde", Box::new(|g| g.kunde = Some(falsch.to_owned()))),
        ("sitzung", Box::new(|g| g.sitzung = falsch.to_owned())),
        ("grund", Box::new(|g| g.grund = String::new())),
        ("anzahl", Box::new(|g| g.anzahl = 0)),
    ];
    // Breaking field i and every later one must report field i.
    for (i, (name, _)) in faelle.iter().enumerate() {
        let mut g = muster();
        for (_, aendern) in &faelle[i..] {
            aendern(&mut g);
        }
        g.zeit_ms = -1;
        assert_eq!(
            zeile_gesperrt(&g, "zzz"),
            Err(Fehler::FeldUngueltig(name)),
            "field {name}"
        );
    }
    let mut g = muster();
    g.zeit_ms = -1;
    assert_eq!(
        zeile_gesperrt(&g, "zzz"),
        Err(Fehler::FeldUngueltig("vorher"))
    );
    assert_eq!(zeile_gesperrt(&g, NULL_HASH), Err(Fehler::ZeitUngueltig));
}

#[test]
fn null_class_and_customer_are_allowed_and_written_as_null() {
    let mut g = muster();
    g.klasse = None;
    g.kunde = None;
    let zeile = zeile_gesperrt(&g, NULL_HASH).expect("valid line");
    assert!(zeile.contains("\"klasse\":null,\"kunde\":null,"), "{zeile}");
}

#[test]
fn abschnitt_checks_the_source_before_the_time() {
    assert_eq!(abschnitt("audit", -1), Err(Fehler::FeldUngueltig("quelle")));
    assert_eq!(abschnitt("brain", -1), Err(Fehler::ZeitUngueltig));
    for quelle in [
        "gateway",
        "stelle",
        "brain",
        "halter",
        "ordnermarke",
        "vorgabe",
    ] {
        assert_eq!(
            abschnitt(quelle, 1_795_179_600_000),
            Ok(format!("{quelle}-2026-11.jsonl"))
        );
    }
}

/// The kinds `vorgabe.geladen` and `vorgabe.abgelehnt` of section 6.10 stand in the register (registered, form not yet checked;
/// decision of the project, 04.12.2026): the writer takes them and the chain stays green; a kind outside the register stays
/// `feld_ungueltig:zeile`.
#[test]
fn the_kinds_of_section_6_10_are_registered() {
    let ordner =
        std::env::temp_dir().join(format!("formate-register-vorgabe-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&ordner);
    std::fs::create_dir_all(&ordner).expect("folder");
    let geladen = serde_json::json!({"aktionsname": "vorgabe.geladen", "alt": null, "code": null, "ergebnis": "geladen", "neu": "a".repeat(64)});
    let abgelehnt = serde_json::json!({"aktionsname": "vorgabe.abgelehnt", "alt": "a".repeat(64), "code": "firmenvorgabe.ladefehler", "ergebnis": "abgelehnt", "neu": null});
    assert!(super::anhaengen_zeile(&ordner, "vorgabe", 1_795_179_600_000, &geladen).is_ok());
    assert!(super::anhaengen_zeile(&ordner, "vorgabe", 1_795_179_600_001, &abgelehnt).is_ok());
    let letzte = super::letzte_zeile_der_art(&ordner, "vorgabe", NULL_HASH, &[]).expect("green");
    assert_eq!(
        letzte.map(|g| g.zeile["aktionsname"].clone()),
        Some(serde_json::json!("vorgabe.abgelehnt"))
    );
    let fremd = serde_json::json!({"aktionsname": "vorgabe.unbekannt", "ergebnis": "geladen"});
    assert_eq!(
        super::anhaengen_zeile(&ordner, "vorgabe", 1_795_179_600_002, &fremd),
        Err(Fehler::FeldUngueltig("zeile"))
    );
    let _ = std::fs::remove_dir_all(&ordner);
}

/// The kind `admin.notfall` of section 6.16 stands in the register and its source `admin` is taken (Nachtrag 18.12.2026); another kind
/// in the source stays `feld_ungueltig:zeile`.
#[test]
fn the_kind_of_section_6_16_is_registered() {
    let ordner =
        std::env::temp_dir().join(format!("formate-register-admin-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&ordner);
    std::fs::create_dir_all(&ordner).expect("folder");
    let zeile = serde_json::json!({"aktionsname": "admin.notfall", "ergebnis": "erlaubt",
        "grund": "identitaet.fehlt", "wer": format!("ps_{}", "0".repeat(32))});
    assert!(super::anhaengen_zeile(&ordner, "admin", 1_795_179_600_000, &zeile).is_ok());
    let letzte = super::letzte_zeile_der_art(&ordner, "admin", NULL_HASH, &[]).expect("green");
    assert_eq!(
        letzte.map(|g| g.zeile["aktionsname"].clone()),
        Some(serde_json::json!("admin.notfall"))
    );
    let fremd = serde_json::json!({"aktionsname": "admin.unbekannt", "ergebnis": "erlaubt"});
    assert_eq!(
        super::anhaengen_zeile(&ordner, "admin", 1_795_179_600_001, &fremd),
        Err(Fehler::FeldUngueltig("zeile"))
    );
    let _ = std::fs::remove_dir_all(&ordner);
}

/// The kind `sitzung.gefaltet` of section 6.19 stands in the register with its closed form and its source `sitzung` is taken; a line that
/// leaves the form, and a source outside the list, are refused. The writer and the checker of the folder agree on the line.
#[test]
fn the_fold_line_of_section_6_19_is_written_and_checked_in_the_source_sitzung() {
    let ordner =
        std::env::temp_dir().join(format!("formate-quelle-sitzung-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&ordner);
    std::fs::create_dir_all(&ordner).expect("folder");
    let zeile = |alt: &str, neu: &str| {
        serde_json::json!({"aktionsname": "sitzung.gefaltet", "alt": alt, "eingang": 0, "ergebnis": "gefaltet",
            "grund": "wecken", "neu": neu, "platz": 1})
    };
    assert!(
        super::anhaengen_zeile(&ordner, "sitzung", 1_795_179_600_000, &zeile("s-1", "s-3")).is_ok()
    );
    assert!(
        super::anhaengen_zeile(&ordner, "sitzung", 1_795_179_600_001, &zeile("s-4", "s-5")).is_ok()
    );
    let letzte = super::letzte_zeile_der_art(&ordner, "sitzung", NULL_HASH, &[]).expect("green");
    assert_eq!(
        letzte.map(|g| g.zeile["neu"].clone()),
        Some(serde_json::json!("s-5"))
    );
    let pruefung = super::pruefe_quelle(&ordner, "sitzung", NULL_HASH, None).expect("source");
    assert!(pruefung.ok(), "{pruefung:?}");
    assert_eq!(pruefung.zeilen, 2);
    // the same identifier twice, a count above the limit and a field of its own leave the form
    for falsch in [
        zeile("s-1", "s-1"),
        serde_json::json!({"aktionsname": "sitzung.gefaltet", "alt": "s-1", "eingang": 1000, "ergebnis": "gefaltet",
            "grund": "wecken", "neu": "s-3", "platz": 1}),
        serde_json::json!({"aktionsname": "sitzung.gefaltet", "alt": "s-1", "eingang": 0, "ergebnis": "gefaltet",
            "grund": "wecken", "neu": "s-3", "platz": 1, "name": "x"}),
    ] {
        assert_eq!(
            super::anhaengen_zeile(&ordner, "sitzung", 1_795_179_600_002, &falsch),
            Err(Fehler::FeldUngueltig("zeile")),
            "{falsch}"
        );
    }
    assert_eq!(
        abschnitt("sitzung", 1_795_179_600_000).as_deref(),
        Ok("sitzung-2026-11.jsonl")
    );
    assert_eq!(
        abschnitt("sitzungen", 1_795_179_600_000),
        Err(Fehler::FeldUngueltig("quelle"))
    );
    let _ = std::fs::remove_dir_all(&ordner);
}

/// The source `vorgabe` (decision of the project, 04.12.2026): the writer and the reader of section 5.7 take it, a source outside the
/// list stays `feld_ungueltig:quelle`.
#[test]
fn the_source_vorgabe_is_taken_and_an_unknown_one_is_refused() {
    let ordner =
        std::env::temp_dir().join(format!("formate-quelle-vorgabe-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&ordner);
    std::fs::create_dir_all(&ordner).expect("folder");
    let zeile = serde_json::json!({"aktionsname": "vorgabe.geladen", "alt": null, "code": null, "ergebnis": "geladen", "neu": "a".repeat(64)});
    assert!(super::anhaengen_zeile(&ordner, "vorgabe", 1_795_179_600_000, &zeile).is_ok());
    let gefunden = super::letzte_zeile_der_art(&ordner, "vorgabe", NULL_HASH, &[]).expect("green");
    assert_eq!(
        gefunden.map(|g| g.zeile["aktionsname"].clone()),
        Some(serde_json::json!("vorgabe.geladen"))
    );
    assert_eq!(
        super::anhaengen_zeile(&ordner, "vorgabe-x", 1_795_179_600_000, &zeile),
        Err(Fehler::FeldUngueltig("quelle"))
    );
    assert_eq!(
        super::letzte_zeile_der_art(&ordner, "audit", NULL_HASH, &[]).map(|g| g.is_some()),
        Err(Fehler::FeldUngueltig("quelle"))
    );
    let _ = std::fs::remove_dir_all(&ordner);
}

/// The source `kosten` and the kind `kosten.budget_ueberschritten` of section 6.13 (registered, form not yet checked; decision
/// of the orchestrator, 16.12.2026): the writer takes the line, the reader of section 5.7 finds it, the whole source checks
/// green, and a kind outside the register in that source stays `feld_ungueltig:zeile`.
#[test]
fn the_source_kosten_and_the_budget_line_of_section_6_13_are_taken() {
    let ordner = std::env::temp_dir().join(format!("formate-quelle-kosten-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&ordner);
    std::fs::create_dir_all(&ordner).expect("folder");
    assert_eq!(
        abschnitt("kosten", 1_795_179_600_000),
        Ok("kosten-2026-11.jsonl".to_owned())
    );
    let zeile = serde_json::json!({"aktionsname": "kosten.budget_ueberschritten", "einheit": 9, "ergebnis": "gewarnt",
        "grenze": "10", "kostenzeile": {"datei": "gateway-2026-11.jsonl", "zeile": 4, "zeit": "2026-11-14T10:00:04.000Z"},
        "kunde": null, "monat": "2026-11", "projekt": "p-eins", "summe": "11", "waehrung": "EUR"});
    assert!(super::anhaengen_zeile(&ordner, "kosten", 1_795_179_600_000, &zeile).is_ok());
    let gefunden = super::letzte_zeile_der_art(&ordner, "kosten", NULL_HASH, &[]).expect("green");
    assert_eq!(
        gefunden.map(|g| g.zeile["aktionsname"].clone()),
        Some(serde_json::json!("kosten.budget_ueberschritten"))
    );
    let pruefung = super::pruefe_quelle(&ordner, "kosten", NULL_HASH, None).expect("source");
    assert!(pruefung.bruch.is_none());
    assert_eq!(pruefung.zeilen, 1);
    let fremd = serde_json::json!({"aktionsname": "kosten.unbekannt", "ergebnis": "gewarnt"});
    assert_eq!(
        super::anhaengen_zeile(&ordner, "kosten", 1_795_179_600_001, &fremd),
        Err(Fehler::FeldUngueltig("zeile"))
    );
    let _ = std::fs::remove_dir_all(&ordner);
}

#[test]
fn error_codes_and_texts() {
    assert_eq!(Fehler::NichtEndlich.code(), "nicht_endlich");
    assert_eq!(Fehler::ZeitUngueltig.code(), "zeit_ungueltig");
    assert_eq!(
        Fehler::FeldUngueltig("route").code(),
        "feld_ungueltig:route"
    );
    assert_eq!(
        Fehler::LetzteZeileUnvollstaendig.code(),
        "letzte_zeile_unvollstaendig"
    );
    assert_eq!(Fehler::EinAusgabe("x".to_owned()).code(), "ein_ausgabe");
    assert_eq!(Fehler::ZeitUngueltig.to_string(), "zeit_ungueltig");
    assert_eq!(
        Fehler::EinAusgabe("kaputt".to_owned()).to_string(),
        "ein_ausgabe: kaputt"
    );
}
