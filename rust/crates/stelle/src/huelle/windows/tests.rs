use std::path::PathBuf;

use serde_json::{Value, json};

use super::*;

/// A file of the cases of section 16.9 (`rust/spec/stelle/faelle-windows/`), read when the test runs.
fn faelle(name: &str) -> Value {
    let pfad = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../spec/stelle/faelle-windows")
        .join(name);
    let text = std::fs::read(&pfad).expect("cases");
    serde_json::from_slice(&text).expect("json")
}

/// What a case of `konfig.json` expects for the result of reading.
fn ergebnis(k: &KonfigWindows) -> Value {
    let namen: Vec<&str> = k.kanaele().iter().map(|(_, n)| *n).collect();
    json!({
        "startform": k.startform(),
        "kern": k.erlaubt[0],
        "hub": k.erlaubt[1],
        "mensch": k.erlaubt[2],
        "kanaele": namen,
    })
}

#[test]
fn jeder_fall_der_konfiguration_stimmt() {
    let f = faelle("konfig.json");
    // the own SID of the cases is the SID of this service
    let eigen = peerkanal::Sid::dienst(DIENST).expect("sid");
    assert_eq!(f["eigen_dienst"], DIENST);
    assert_eq!(f["eigen_sid"], eigen.als_str());
    let liste = f["faelle"].as_array().expect("cases");
    assert_eq!(liste.len(), 42);
    for fall in liste {
        let name = fall["name"].as_str().expect("name");
        let text = fall["text"].as_str().expect("text");
        let ist = match konfig_lesen_windows(text.as_bytes()) {
            Ok(k) => ergebnis(&k),
            Err(g) => json!({"fehler": g}),
        };
        assert_eq!(ist, fall["erwartet"], "{name}");
    }
}

/// A valid configuration with one person and no hub, as a value to change.
fn gut() -> Value {
    json!({"fassung": 1,
           "erlaubt": {"kern": [{"sid": "S-1-5-21-1-2-3-1001", "appcontainer_sid": null}], "hub": [],
                       "mensch": [{"sid": "S-1-5-21-1-2-3-1001", "appcontainer_sid": null}]},
           "einstellungen": "C:\\P\\stelle\\einstellungen.json", "schluessel_h1": "C:\\P\\stelle\\geheim\\h1",
           "protokoll": "C:\\P\\stelle\\protokoll", "personenbezug": "C:\\P\\stelle\\personen",
           "vorgabe": "C:\\P\\stelle\\vorgabe.json"})
}

fn lies(v: &Value) -> Result<KonfigWindows, &'static str> {
    konfig_lesen_windows(v.to_string().as_bytes())
}

#[test]
fn die_grenzen_der_form() {
    let k = lies(&gut()).expect("good");
    assert!(!k.startform());
    assert_eq!(
        k.einstellungen,
        PathBuf::from("C:\\P\\stelle\\einstellungen.json")
    );
    assert_eq!(k.schluessel_h1, PathBuf::from("C:\\P\\stelle\\geheim\\h1"));
    assert_eq!(k.protokoll, PathBuf::from("C:\\P\\stelle\\protokoll"));
    assert_eq!(k.personenbezug, PathBuf::from("C:\\P\\stelle\\personen"));
    assert_eq!(k.vorgabe, PathBuf::from("C:\\P\\stelle\\vorgabe.json"));
    // the size: exactly the limit is read, one byte more is not
    let text = gut().to_string();
    let mut genau = text.clone().into_bytes();
    genau.resize(KONFIG_MAX, b' ');
    assert!(konfig_lesen_windows(&genau).is_ok());
    genau.push(b' ');
    assert_eq!(konfig_lesen_windows(&genau).err(), Some(UNGUELTIG));
    // 64 services in hub are read, 65 are not
    let dienst = |i: u32| json!({"sid": format!("S-1-5-80-1-2-3-4-{i}"), "appcontainer_sid": null});
    let mut v = gut();
    v["erlaubt"]["hub"] = Value::Array((0..64).map(dienst).collect());
    assert_eq!(lies(&v).expect("64").erlaubt[1].len(), 64);
    v["erlaubt"]["hub"] = Value::Array((0..65).map(dienst).collect());
    assert_eq!(lies(&v).err(), Some(UNGUELTIG));
    // a permission with a third key, or without one of the two
    let mut v = gut();
    v["erlaubt"]["kern"][0]["gid"] = json!(1);
    assert_eq!(lies(&v).err(), Some(UNGUELTIG));
    let mut v = gut();
    v["erlaubt"]["kern"][0] = json!({"sid": "S-1-5-21-1-2-3-1001"});
    assert_eq!(lies(&v).err(), Some(UNGUELTIG));
    // two kinds missing a key of the configuration, one more key
    let mut v = gut();
    v["ordner"] = json!("C:\\P\\stelle\\k");
    assert_eq!(lies(&v).err(), Some(UNGUELTIG));
    let mut v = gut();
    v.as_object_mut().expect("object").remove("vorgabe");
    assert_eq!(lies(&v).err(), Some(UNGUELTIG));
}

#[test]
fn die_kanaele_und_die_erlaubnisse() {
    let mut v = gut();
    v["erlaubt"]["hub"] = json!([{"sid": "S-1-5-80-1-2-3-4-5", "appcontainer_sid": null}]);
    let k = lies(&v).expect("good");
    assert_eq!(
        k.kanaele(),
        vec![
            (Aufrufer::Kern, "stelle-kern"),
            (Aufrufer::Hub, "stelle-hub"),
            (Aufrufer::Mensch, "stelle-mensch")
        ]
    );
    let hub = k.erlaubnisse(1).expect("hub");
    assert_eq!(
        hub,
        vec![Erlaubnis::Windows {
            sid: peerkanal::Sid::neu("S-1-5-80-1-2-3-4-5").expect("sid"),
            appcontainer_sid: None
        }]
    );
    assert_eq!(k.erlaubnisse(0).expect("kern").len(), 1);
    assert_eq!(k.erlaubnisse(3).err(), Some(UNGUELTIG));
    // the start form: no pipe
    let mut v = gut();
    v["erlaubt"] = json!({"kern": [], "hub": [], "mensch": []});
    let k = lies(&v).expect("start form");
    assert!(k.startform());
    assert_eq!(k.kanaele(), Vec::new());
}

#[test]
fn die_formen_der_sid() {
    for gut in [
        "S-1-5-21-0-1-2-3",
        "S-1-5-21-4294967295-1-2-3",
        "S-1-12-1-1-2-3-4",
    ] {
        assert!(sid_person(gut), "{gut}");
        assert!(!sid_dienst(gut), "{gut}");
    }
    for schlecht in [
        "S-1-5-21-1-2-3",
        "S-1-5-21-1-2-3-4-5",
        "S-1-5-21-01-2-3-4",
        "S-1-5-21-4294967296-2-3-4",
        "S-1-5-21-12345678901-2-3-4",
        "S-1-5-21--2-3-4",
        "S-1-5-21-+1-2-3-4",
        "S-1-5-18",
        "S-1-5-80-1-2-3-4-5",
        "s-1-5-21-1-2-3-4",
    ] {
        assert!(!sid_person(schlecht), "{schlecht}");
    }
    assert!(sid_dienst("S-1-5-80-0-1-2-3-4294967295"));
    for schlecht in [
        "S-1-5-80-1-2-3-4",
        "S-1-5-80-1-2-3-4-5-6",
        "S-1-5-21-1-2-3-4",
    ] {
        assert!(!sid_dienst(schlecht), "{schlecht}");
    }
}

/// The SID of a text of the cases in its bytes.
fn sid_bytes(text: &str) -> Vec<u8> {
    winsys::Sid::aus_text(text).expect("sid").bytes().to_vec()
}

/// The self-relative descriptor of a case of `rechte.json`: owner, control word with `SE_SELF_RELATIVE`, `SE_DACL_PRESENT` for a
/// list and `SE_DACL_PROTECTED`, no group, no SACL; the list in revision 2 with allowing (0) and denying (1) entries.
fn beschreibung(sd: &Value) -> Vec<u8> {
    let liste = sd["liste"].as_array();
    let mut steuerung: u16 = 0x8000;
    if liste.is_some() {
        steuerung |= 0x0004;
    }
    if sd["geschuetzt"] == json!(true) {
        steuerung |= 0x1000;
    }
    let besitzer = sid_bytes(sd["besitzer"].as_str().expect("owner"));
    let mut b = vec![1, 0];
    b.extend_from_slice(&steuerung.to_le_bytes());
    let dacl = 20 + besitzer.len();
    let dacl = if liste.is_some() { dacl } else { 0 };
    for v in [20, 0, 0, dacl] {
        b.extend_from_slice(&u32::try_from(v).expect("small").to_le_bytes());
    }
    b.extend_from_slice(&besitzer);
    if let Some(liste) = liste {
        let mut eintraege = Vec::new();
        for e in liste {
            let typ = u8::from(e["typ"] != "erlaubt");
            let mut flags = 0_u8;
            for f in e["flags"].as_array().expect("flags") {
                flags |= match f.as_str().expect("flag") {
                    "oi" => 0x01,
                    "ci" => 0x02,
                    "nur_vererben" => 0x08,
                    "geerbt" => 0x10,
                    anders => panic!("flag {anders}"),
                };
            }
            let maske = e["maske"].as_str().expect("mask");
            let maske = u32::from_str_radix(maske.trim_start_matches("0x"), 16).expect("hex");
            let sid = sid_bytes(e["sid"].as_str().expect("sid"));
            let laenge = u16::try_from(8 + sid.len()).expect("small");
            eintraege.extend_from_slice(&[typ, flags]);
            eintraege.extend_from_slice(&laenge.to_le_bytes());
            eintraege.extend_from_slice(&maske.to_le_bytes());
            eintraege.extend_from_slice(&sid);
        }
        let groesse = u16::try_from(8 + eintraege.len()).expect("small");
        let anzahl = u16::try_from(liste.len()).expect("small");
        b.extend_from_slice(&[2, 0]);
        b.extend_from_slice(&groesse.to_le_bytes());
        b.extend_from_slice(&anzahl.to_le_bytes());
        b.extend_from_slice(&[0, 0]);
        b.extend_from_slice(&eintraege);
    }
    b
}

#[test]
fn jeder_fall_der_rechte_stimmt_fuer_alle_sechs_regeln() {
    let f = faelle("rechte.json");
    assert_eq!(f["eigen_dienst"], DIENST);
    let eigen = winsys::Sid::aus_text(f["eigen_sid"].as_str().expect("sid")).expect("sid");
    assert_eq!(
        eigen.text(),
        peerkanal::Sid::dienst(DIENST).expect("sid").als_str()
    );
    let liste = f["faelle"].as_array().expect("cases");
    assert_eq!(liste.len(), 44);
    let mut regeln = std::collections::BTreeSet::new();
    for fall in liste {
        let name = fall["name"].as_str().expect("name");
        let regel = fall["regel"].as_str().expect("rule");
        regeln.insert(regel);
        let r = winsys::regel::Regel::aus_name(regel).expect("known rule");
        let ist = match winsys::regel::urteil(r, &beschreibung(&fall["sd"]), &eigen) {
            Ok(()) => "ok",
            Err(winsys::Fehler::Fremd) => "fremd",
            Err(winsys::Fehler::Offen) => "offen",
            Err(e) => panic!("{name}: {e:?}"),
        };
        assert_eq!(ist, fall["erwartet"], "{name}");
    }
    assert_eq!(
        regeln.into_iter().collect::<Vec<_>>(),
        [
            "eigen_datei",
            "eigen_ordner",
            "eltern",
            "kette_datei",
            "verwaltet_datei",
            "verwaltet_ordner"
        ]
    );
}
