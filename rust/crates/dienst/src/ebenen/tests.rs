//! The part `lauf_schreiben` of the cases `faelle-schreiben/` of the contract `regelebenen` (15.12.5) as an outer test of the service
//! (DI-E1 point 8), and the account in `Einstellungen` of an admin (15.13).
//!
//! The steps `schreiben`, `neuladen` and `nachricht` run against [`Ebenen`]. The helper is a stand-in: it answers only when the service
//! reached stage 4, and with the code that the expected result names for the helper (the helper itself is the crate `vorgabe-helfer`,
//! which reads the same cases). The test checks that the service reaches the helper exactly when the code comes from the helper or the
//! change is taken, that the request has the form of DI-E1 point 4, and the code, the line and the message of every step.

use std::collections::BTreeMap;

use regelebenen::vorgabe;
use serde_json::{Map, Value, json};

use super::{Ausgang, Ebenen, Ersetzen, Schritt};

/// One case of `faelle-schreiben/` with its expectation in `erwartet-schreiben/`: (name, case, expectation).
macro_rules! fall {
    ($n:literal) => {
        (
            $n,
            include_str!(concat!(
                "../../../../spec/regelebenen/faelle-schreiben/",
                $n,
                ".json"
            )),
            include_str!(concat!(
                "../../../../spec/regelebenen/erwartet-schreiben/",
                $n,
                ".json"
            )),
        )
    };
}

/// The cases with the prefix `schreiben-` or `konto-`, built into the tests so that they run without the source folder (the test
/// program alone in the VM of Windows). [`faelle_schreiben_teil_des_dienstes`] holds the list equal to the cases of this prefix that
/// the generator `bau-faelle.py` writes (the gate `vertraege` holds the folder equal to the generator).
const FAELLE: [(&str, &str, &str); 32] = [
    fall!("konto-admin-sieht"),
    fall!("konto-nutzer-sieht-keins"),
    fall!("konto-zeile-ohne-konto"),
    fall!("schreiben-admin-erfolgreich"),
    fall!("schreiben-antwort-fehlt"),
    fall!("schreiben-datei-andere-schreibbar"),
    fall!("schreiben-datei-fremder-eigentuemer"),
    fall!("schreiben-datei-gruppe-schreibbar"),
    fall!("schreiben-datei-root-eigen"),
    fall!("schreiben-datei-verweis"),
    fall!("schreiben-eltern-nicht-root"),
    fall!("schreiben-eltern-schreibbar"),
    fall!("schreiben-fsync-scheitert"),
    fall!("schreiben-helfer-nicht-erreichbar"),
    fall!("schreiben-lockerung-ein-admin"),
    fall!("schreiben-lockerung-leseklassen"),
    fall!("schreiben-lockerung-leseklassen-ein-admin"),
    fall!("schreiben-lockerung-ohne-bestaetigung"),
    fall!("schreiben-nach-fehler-erfolgreich"),
    fall!("schreiben-nichtadmin"),
    fall!("schreiben-ordner-fremder-eigentuemer"),
    fall!("schreiben-ordner-fsync-scheitert"),
    fall!("schreiben-ordner-schreibbar"),
    fall!("schreiben-ordner-verweis"),
    fall!("schreiben-rename-scheitert"),
    fall!("schreiben-rueckweg-scheitert"),
    fall!("schreiben-sperre-bis-neuladen"),
    fall!("schreiben-temp-scheitert"),
    fall!("schreiben-veraltet"),
    fall!("schreiben-wert-ungueltig"),
    fall!("schreiben-werte-erfolgreich"),
    fall!("schreiben-werte-ungueltig"),
];

/// The generator of the cases, read for their names.
const GENERATOR: &str = include_str!("../../../../spec/regelebenen/bau-faelle.py");

/// The text of the case `name` and of its expectation.
fn fall_text(name: &str) -> (&'static str, &'static str) {
    FAELLE
        .iter()
        .find(|f| f.0 == name)
        .map_or_else(|| panic!("{name} is no case"), |f| (f.1, f.2))
}

/// The bytes of a content as the helper writes them: sorted keys, indent 1, one line end (15.12.2).
fn bytes_der(inhalt: &Value) -> Vec<u8> {
    fn schreiben(v: &Value, tiefe: usize, aus: &mut String) {
        let einzug = |t: usize| format!("\n{}", " ".repeat(t));
        match v {
            Value::Array(a) if !a.is_empty() => {
                aus.push('[');
                for (i, x) in a.iter().enumerate() {
                    aus.push_str(if i == 0 { "" } else { "," });
                    aus.push_str(&einzug(tiefe + 1));
                    schreiben(x, tiefe + 1, aus);
                }
                aus.push_str(&einzug(tiefe));
                aus.push(']');
            }
            Value::Object(o) if !o.is_empty() => {
                aus.push('{');
                let mut k: Vec<&String> = o.keys().collect();
                k.sort();
                for (i, name) in k.into_iter().enumerate() {
                    aus.push_str(if i == 0 { "" } else { "," });
                    aus.push_str(&einzug(tiefe + 1));
                    aus.push_str(&Value::String(name.clone()).to_string());
                    aus.push_str(": ");
                    schreiben(&o[name], tiefe + 1, aus);
                }
                aus.push_str(&einzug(tiefe));
                aus.push('}');
            }
            x => aus.push_str(&x.to_string()),
        }
    }
    let mut aus = String::new();
    schreiben(inhalt, 0, &mut aus);
    aus.push('\n');
    aus.into_bytes()
}

fn gruppen(v: &Value) -> Vec<(String, Vec<String>)> {
    v.as_object()
        .expect("groups")
        .iter()
        .map(|(g, m)| {
            let m = m
                .as_array()
                .expect("members")
                .iter()
                .map(|x| x.as_str().expect("member").to_owned())
                .collect();
            (g.clone(), m)
        })
        .collect()
}

struct Fall {
    zuordnung: BTreeMap<String, String>,
    konto_von: BTreeMap<u64, String>,
    klassen: Vec<String>,
    gruppen: Vec<(String, Vec<String>)>,
}

impl Fall {
    fn neu(f: &Value) -> Self {
        let zuordnung = f["zuordnung"]
            .as_object()
            .expect("mapping")
            .iter()
            .map(|(k, p)| (k.clone(), p.as_str().expect("pseudonym").to_owned()))
            .collect();
        let konto_von = f["konten"]
            .as_object()
            .expect("accounts")
            .iter()
            .map(|(k, u)| (u.as_u64().expect("uid"), k.clone()))
            .collect();
        let klassen = f["firma"]["klassen"]
            .as_array()
            .expect("classes")
            .iter()
            .map(|x| x.as_str().expect("class").to_owned())
            .collect();
        Self {
            zuordnung,
            konto_von,
            klassen,
            gruppen: gruppen(&f["firma"]["gruppen"]),
        }
    }

    fn ps(&self, konto: &str) -> Option<String> {
        self.zuordnung.get(konto).cloned()
    }

    /// The service at its start with the file `inhalt` (the restart of `neuladen` as well).
    fn ebenen(&self, inhalt: &Value) -> Ebenen {
        let fv = vorgabe::laden(&bytes_der(inhalt)).expect("the cases load a file of the form");
        Ebenen::laden(
            Some(Ok(fv)),
            self.klassen.clone(),
            self.gruppen.clone(),
            true,
            |k| self.ps(k),
        )
    }

    fn wer(&self, partner: &Value) -> Option<String> {
        partner
            .as_u64()
            .and_then(|u| self.konto_von.get(&u))
            .and_then(|k| self.ps(k))
    }
}

/// The answer of the stand-in helper for one request.
fn helfer(erwartet: &Value, fehler: &[&str], e: &Ersetzen, basis: &str) -> Ausgang {
    let anfrage: Value = serde_json::from_slice(&e.anfrage).expect("the request is JSON");
    let o = anfrage.as_object().expect("an object");
    let mut schluessel: Vec<&str> = o.keys().map(String::as_str).collect();
    schluessel.sort_unstable();
    assert_eq!(schluessel, ["art", "basis", "fassung", "inhalt"]);
    assert_eq!(o["art"], json!("Ersetzen"));
    assert_eq!(o["fassung"], json!(1));
    assert_eq!(
        o["basis"],
        json!(basis),
        "basis is the sha256 of the bytes loaded last"
    );
    if fehler.contains(&"helfer_weg") {
        return Ausgang::NichtErreichbar;
    }
    if fehler.contains(&"antwort_fehlt") {
        return Ausgang::Unklar;
    }
    match erwartet["code"].as_str() {
        None => Ausgang::Antwort(json!({"code": null, "sha256": erwartet["datei"]["sha256"]})),
        Some(c) => Ausgang::Antwort(json!({"code": c, "sha256": null})),
    }
}

/// Codes the service decides itself, before any byte goes to the helper.
fn vom_dienst(code: Option<&str>, gesperrt: bool) -> bool {
    match code {
        None => false,
        Some(c) if c.starts_with("ebenen.") => true,
        Some(c) => c == super::ZUSTAND_UNKLAR && gesperrt,
    }
}

fn fall_laufen(name: &str) {
    let (fall_json, erwartet_json) = fall_text(name);
    let f: Value = serde_json::from_str(fall_json).expect("json");
    let erw: Value = serde_json::from_str(erwartet_json).expect("json");
    let fall = Fall::neu(&f);
    let mut datei = f["firmenvorgabe"]["inhalt"].clone();
    let mut eb = fall.ebenen(&datei);
    let mut basis = vorgabe::laden(&bytes_der(&datei))
        .expect("form")
        .sha256
        .expect("sha");
    for (i, (s, e)) in f["schritte"]
        .as_array()
        .expect("steps")
        .iter()
        .zip(erw["schritte"].as_array().expect("results"))
        .enumerate()
    {
        let ort = format!("{name} step {i}");
        if s.get("neuladen").is_some() {
            eb = fall.ebenen(&datei);
            basis = vorgabe::laden(&bytes_der(&datei))
                .expect("form")
                .sha256
                .expect("sha");
            let z = eb.zustand().expect("state");
            assert_eq!(z["sha256"], e["geladen"], "{ort}");
            assert_eq!(z["gesperrt"], e["gesperrt"], "{ort}");
            continue;
        }
        if let Some(n) = s.get("nachricht") {
            let wer = fall.wer(&n["partner"]);
            assert_eq!(eb.nachricht(wer.as_deref()), e["einstellungen"], "{ort}");
            continue;
        }
        let a = &s["schreiben"];
        let fehler: Vec<&str> = a["fehler"]
            .as_array()
            .expect("errors")
            .iter()
            .map(|x| x.as_str().expect("error"))
            .collect();
        let wer = fall.wer(&a["partner"]);
        // without `schluessel` the step writes `leseklassen`, else a key of `werte` (contract `regelebenen` 15.12.6)
        let schluessel = a
            .get("schluessel")
            .and_then(Value::as_str)
            .unwrap_or("leseklassen");
        let mut ereignis = Map::new();
        ereignis.insert("schluessel".into(), json!(schluessel));
        ereignis.insert("bereich".into(), json!("admin"));
        ereignis.insert("ebene".into(), json!("firma"));
        ereignis.insert("wert".into(), a["wert"].clone());
        assert!(Ebenen::schreibweg(&ereignis));
        let wert_ps = Ebenen::wert_zuordnen(&a["wert"], |k| fall.ps(k));
        let gesperrt = eb.vorgabe.as_ref().is_some_and(|v| v.gesperrt);
        let erwartet_code = e["code"].as_str();
        let ergebnis = match eb.setzen(wer.as_deref(), &ereignis, &wert_ps) {
            Schritt::Fertig(r) => {
                assert!(
                    vom_dienst(erwartet_code, gesperrt),
                    "{ort}: the service ended before the helper"
                );
                r
            }
            Schritt::Helfer(x) => {
                assert!(
                    !vom_dienst(erwartet_code, gesperrt),
                    "{ort}: the service asked the helper"
                );
                // with `fremd_geaendert` root changed the file after the load; the service still sends the basis it loaded, and the
                // helper answers veraltet (H9)
                let aus = helfer(e, &fehler, &x, &basis);
                eb.helfer_ausgang(*x, &aus)
            }
        };
        assert_eq!(ergebnis.grund.as_deref(), erwartet_code, "{ort}: code");
        assert_eq!(e["angenommen"], json!(ergebnis.grund.is_none()), "{ort}");
        assert_eq!(ergebnis.zeile.as_ref(), Some(&e["zeile"]), "{ort}: line");
        // the file after the step, as the helper left it; the service takes its sha256 as the basis only after an answer without a code
        datei = e["datei"]["inhalt"].clone();
        if ergebnis.grund.is_none() {
            basis = e["datei"]["sha256"].as_str().expect("sha").to_owned();
            assert_eq!(
                eb.vorgabe.as_ref().and_then(|v| v.geladen.sha256.clone()),
                Some(basis.clone()),
                "{ort}: new basis"
            );
        }
    }
}

#[test]
fn faelle_schreiben_teil_des_dienstes() {
    let mut aus_generator: Vec<&str> = ["fall_w(\"", "unsicher(\""]
        .iter()
        .flat_map(|m| {
            GENERATOR
                .match_indices(m)
                .filter_map(|(i, _)| GENERATOR[i + m.len()..].split('"').next())
        })
        .filter(|n| n.starts_with("schreiben-") || n.starts_with("konto-"))
        .collect();
    aus_generator.sort_unstable();
    let mut namen: Vec<&str> = FAELLE.iter().map(|f| f.0).collect();
    namen.sort_unstable();
    assert_eq!(namen, aus_generator, "the cases are those of bau-faelle.py");
    assert_eq!(
        namen.len(),
        32,
        "the cases of the way through the service and of 15.13"
    );
    for n in &namen {
        fall_laufen(n);
    }
}

/// An `EinstellungSetzen` of the level `firma` for `schluessel` with `wert`.
fn firma_setzen(schluessel: &str, wert: Value) -> Map<String, Value> {
    let mut e = Map::new();
    e.insert("schluessel".into(), json!(schluessel));
    e.insert("bereich".into(), json!("admin"));
    e.insert("ebene".into(), json!("firma"));
    e.insert("wert".into(), wert);
    e
}

/// The file `inhalt` as the thread reads it again after a write, with the mapping of the case.
fn neu_gelesen(fall: &Fall, inhalt: &Value) -> super::Neugeladen {
    let fv = vorgabe::laden(&bytes_der(inhalt)).expect("form");
    let zuordnung = fv
        .konten()
        .into_iter()
        .filter_map(|k| fall.ps(k).map(|p| (k.to_owned(), p)))
        .collect();
    super::Neugeladen {
        geprueft: Ok(fv),
        zuordnung,
        zuordnen: true,
    }
}

/// The answer of the helper without a code for the bytes of `inhalt`.
fn ersetzt(inhalt: &Value) -> Ausgang {
    let sha = vorgabe::laden(&bytes_der(inhalt))
        .expect("form")
        .sha256
        .expect("sha");
    Ausgang::Antwort(json!({"code": null, "sha256": sha}))
}

#[test]
fn der_schreibweg_nimmt_leseklassen_und_jeden_schluessel_von_werte() {
    assert!(Ebenen::schreibweg(&firma_setzen("leseklassen", json!([]))));
    assert!(Ebenen::schreibweg(&firma_setzen(
        "aufsicht.freigabefrist_ms",
        json!(1)
    )));
    assert!(Ebenen::schreibweg(&firma_setzen(
        "gate.sperrliste",
        json!([])
    )));
    // a key of a person, a fixed key and an unknown key stay in the service, as a value of a group
    for k in ["aussehen.thema", "optionen.herstellerzugang", "unbekannt"] {
        assert!(!Ebenen::schreibweg(&firma_setzen(k, json!(1))), "{k}");
    }
    let mut gruppe = firma_setzen("aufsicht.freigabefrist_ms", json!(1));
    gruppe.insert("ebene".into(), json!("gruppe g-eins"));
    assert!(!Ebenen::schreibweg(&gruppe));
}

/// A key of `werte` goes to the helper in the field `werte`; after the answer the service loads the file again and takes what the
/// file says, also a value that the IT wrote in the meantime. Values of a person stay.
#[test]
fn ein_wert_der_firma_geht_ueber_den_helfer_und_das_neuladen_nimmt_die_datei() {
    let roh: Value =
        serde_json::from_str(fall_text("schreiben-admin-erfolgreich").0).expect("json");
    let fall = Fall::neu(&roh);
    let datei = roh["firmenvorgabe"]["inhalt"].clone();
    let mut eb = fall.ebenen(&datei);
    let wer = fall.ps("konto-admin");
    let mut eigen = Map::new();
    eigen.insert("schluessel".into(), json!("aussehen.thema"));
    eigen.insert("bereich".into(), json!("nutzer"));
    eigen.insert("ebene".into(), json!("nutzer"));
    eigen.insert("wert".into(), json!("hell"));
    let Schritt::Fertig(r) = eb.setzen(wer.as_deref(), &eigen, &Value::Null) else {
        panic!("a value of the person stays in the service");
    };
    assert_eq!(r.grund, None);
    let e = firma_setzen("aufsicht.freigabefrist_ms", json!(30000));
    let Schritt::Helfer(x) = eb.setzen(wer.as_deref(), &e, &Value::Null) else {
        panic!("a shorter deadline narrows and goes to the helper");
    };
    let anfrage: Value = serde_json::from_slice(&x.anfrage).expect("json");
    assert_eq!(
        anfrage["inhalt"]["werte"],
        json!({"aufsicht.freigabefrist_ms": 30000})
    );
    assert_eq!(anfrage["inhalt"]["admins"], datei["admins"], "admins stay");
    assert_eq!(anfrage["inhalt"]["leseklassen"], datei["leseklassen"]);
    // the file after the write: the new value, and a value of the IT between the answer and the reload
    let mut gelesen = anfrage["inhalt"].clone();
    gelesen["werte"]["optionen.inventar"] = json!(false);
    let r = eb.nach_dem_helfer(
        *x,
        &ersetzt(&anfrage["inhalt"]),
        Some(neu_gelesen(&fall, &gelesen)),
    );
    assert_eq!(r.grund, None);
    assert_eq!(
        r.zeile.as_ref().map(|z| z["aktionsname"].clone()),
        Some(json!("regel.geaendert"))
    );
    let basis = vorgabe::laden(&bytes_der(&gelesen)).expect("form").sha256;
    assert_eq!(
        eb.vorgabe.as_ref().and_then(|v| v.geladen.sha256.clone()),
        basis,
        "the basis is the file read again"
    );
    for w in [wer.as_deref(), fall.ps("konto-nutzer").as_deref()] {
        let m = eb.nachricht(w);
        assert_eq!(
            m["werte"]["aufsicht.freigabefrist_ms"]["wert"],
            json!(30000)
        );
        assert_eq!(
            m["werte"]["aufsicht.freigabefrist_ms"]["herkunft"],
            json!("firma")
        );
        assert_eq!(
            m["werte"]["optionen.inventar"]["wert"],
            json!(false),
            "from the file"
        );
    }
    assert_eq!(
        eb.nachricht(wer.as_deref())["werte"]["aussehen.thema"]["wert"],
        json!("hell"),
        "the level of the person stays"
    );
    assert!(eb.ist_admin(wer.as_deref()));
}

/// A load error of the reload leaves the state of before the change and refuses with the code; the lock stays off.
#[test]
fn ein_ladefehler_beim_neuladen_laesst_den_alten_stand() {
    let roh: Value =
        serde_json::from_str(fall_text("schreiben-admin-erfolgreich").0).expect("json");
    let fall = Fall::neu(&roh);
    let datei = roh["firmenvorgabe"]["inhalt"].clone();
    let wer = fall.ps("konto-admin");
    // a file that no longer passes the check, and a file with a class the settings file does not know
    let mut fremde_klasse = datei.clone();
    fremde_klasse["werte"] =
        json!({"effort.grenzen": [{"harness": "copilot", "klasse": "geheim", "erlaubt": ["low"]}]});
    for (neu, code) in [
        (
            super::Neugeladen {
                geprueft: Err(vorgabe::Vorgabefehler::DateiUnsicher),
                zuordnung: Vec::new(),
                zuordnen: true,
            },
            "firmenvorgabe.datei_unsicher",
        ),
        (
            neu_gelesen(&fall, &fremde_klasse),
            "firmenvorgabe.ladefehler",
        ),
    ] {
        let mut eb = fall.ebenen(&datei);
        let stand_vorher = eb.stand.clone();
        let vorgabe_vorher = eb.vorgabe.clone();
        let e = firma_setzen("aufsicht.freigabefrist_ms", json!(30000));
        let Schritt::Helfer(x) = eb.setzen(wer.as_deref(), &e, &Value::Null) else {
            panic!("to the helper");
        };
        let anfrage: Value = serde_json::from_slice(&x.anfrage).expect("json");
        let r = eb.nach_dem_helfer(*x, &ersetzt(&anfrage["inhalt"]), Some(neu));
        assert_eq!(r.grund.as_deref(), Some(code));
        let z = r.zeile.expect("line");
        assert_eq!(z["aktionsname"], json!("regel.abgelehnt"));
        assert_eq!(z["code"], json!(code));
        assert_eq!(eb.stand, stand_vorher, "{code}: the old state");
        assert_eq!(eb.vorgabe, vorgabe_vorher, "{code}: the old basis");
        assert_eq!(eb.zustand().expect("state")["gesperrt"], json!(false));
        assert_eq!(
            eb.nachricht(wer.as_deref())["werte"]["aufsicht.freigabefrist_ms"]["wert"],
            json!(60000),
            "{code}: the change does not count"
        );
    }
}

/// G4: a loosening from the view is refused before the helper; with one admin with the way of the IT, with two because the
/// confirmation is not built. A narrowing goes to the helper.
#[test]
fn eine_lockerung_ohne_zweiten_admin_ist_abgelehnt() {
    let roh: Value =
        serde_json::from_str(fall_text("schreiben-admin-erfolgreich").0).expect("json");
    let fall = Fall::neu(&roh);
    let wer = fall.ps("konto-admin");
    let ein_admin = json!({"admins": ["konto-admin"], "leseklassen": []});
    let zwei = json!({"admins": ["konto-admin", "konto-admin-zwei"], "leseklassen": []});
    for (datei, code) in [
        (&ein_admin, super::LOCKERUNG_EIN_ADMIN),
        (&zwei, super::LOCKERUNG_OHNE_BESTAETIGUNG),
    ] {
        let mut eb = fall.ebenen(datei);
        let vorher = eb.stand.clone();
        for (k, w) in [
            ("optionen.lokale_ca", json!(true)),
            ("aufsicht.freigabefrist_ms", json!(120_000)),
            ("gate.mcp", json!(["s1"])),
            (
                "effort.grenzen",
                json!([{"harness": "copilot", "erlaubt": ["low"]}]),
            ),
        ] {
            let Schritt::Fertig(r) = eb.setzen(wer.as_deref(), &firma_setzen(k, w), &Value::Null)
            else {
                panic!("{k}: no request to the helper");
            };
            assert_eq!(r.grund.as_deref(), Some(code), "{k}");
            let z = r.zeile.expect("line");
            assert_eq!(z["aktionsname"], json!("regel.abgelehnt"), "{k}");
            assert_eq!(z["code"], json!(code), "{k}");
            assert_eq!(eb.stand, vorher, "{k}");
        }
        // narrowing and the same value need no second admin
        for (k, w) in [
            ("aufsicht.freigabefrist_ms", json!(30000)),
            ("gate.sperrliste", json!(["rm -rf /"])),
            ("optionen.lokale_ca", json!(false)),
        ] {
            assert!(
                matches!(
                    eb.setzen(wer.as_deref(), &firma_setzen(k, w), &Value::Null),
                    Schritt::Helfer(_)
                ),
                "{k}"
            );
        }
        // an invalid value stays `ebenen.wert_ungueltig` (stage 2 before 2a)
        let Schritt::Fertig(r) = eb.setzen(
            wer.as_deref(),
            &firma_setzen("aufsicht.freigabefrist_ms", json!(0)),
            &Value::Null,
        ) else {
            panic!("refused");
        };
        assert_eq!(r.grund.as_deref(), Some("ebenen.wert_ungueltig"));
    }
}

/// Stage 2a for `leseklassen` (Nachtrag 16.12.2026): a new reader, a higher class and an entry of a person that goes while a group
/// reads are refused before the helper, with one admin and with two; the narrowing of the same list goes to the helper. The rule
/// compares the lists with pseudonyms, the form of the state.
#[test]
fn eine_lockerung_von_leseklassen_ohne_zweiten_admin_ist_abgelehnt() {
    let roh: Value =
        serde_json::from_str(fall_text("schreiben-admin-erfolgreich").0).expect("json");
    let fall = Fall::neu(&roh);
    let wer = fall.ps("konto-admin");
    let le =
        |ebene: &str, w: &str, klasse: &str| json!({"ebene": ebene, "wer": w, "klasse": klasse});
    let liste = json!([
        le("gruppe", "g-eins", "intern"),
        le("nutzer", "konto-nutzer", "oeffentlich")
    ]);
    let ein_admin = json!({"admins": ["konto-admin"], "leseklassen": liste});
    let zwei = json!({"admins": ["konto-admin", "konto-admin-zwei"], "leseklassen": liste});
    for (datei, code) in [
        (&ein_admin, super::LOCKERUNG_EIN_ADMIN),
        (&zwei, super::LOCKERUNG_OHNE_BESTAETIGUNG),
    ] {
        let mut eb = fall.ebenen(datei);
        let vorher = eb.stand.clone();
        for (w, warum) in [
            (
                json!([
                    le("gruppe", "g-eins", "intern"),
                    le("nutzer", "konto-nutzer", "oeffentlich"),
                    le("nutzer", "konto-nutzer-zwei", "oeffentlich")
                ]),
                "a new reader",
            ),
            (
                json!([
                    le("gruppe", "g-eins", "intern"),
                    le("nutzer", "konto-nutzer", "kundendaten")
                ]),
                "a higher class",
            ),
            (
                json!([le("gruppe", "g-eins", "intern")]),
                "the person falls back to the group",
            ),
        ] {
            let ps = Ebenen::wert_zuordnen(&w, |k| fall.ps(k));
            let Schritt::Fertig(r) =
                eb.setzen(wer.as_deref(), &firma_setzen("leseklassen", w), &ps)
            else {
                panic!("{warum}: no request to the helper");
            };
            assert_eq!(r.grund.as_deref(), Some(code), "{warum}");
            let z = r.zeile.expect("line");
            assert_eq!(z["aktionsname"], json!("regel.abgelehnt"), "{warum}");
            assert_eq!(eb.stand, vorher, "{warum}");
        }
        // the counter-check: the group no longer reads, then nobody reads; the same list is no loosening either
        for (w, warum) in [
            (
                json!([le("nutzer", "konto-nutzer", "oeffentlich")]),
                "the group goes",
            ),
            (json!([]), "nobody reads"),
            (liste.clone(), "the same list"),
        ] {
            let ps = Ebenen::wert_zuordnen(&w, |k| fall.ps(k));
            assert!(
                matches!(
                    eb.setzen(wer.as_deref(), &firma_setzen("leseklassen", w), &ps),
                    Schritt::Helfer(_)
                ),
                "{warum}"
            );
        }
    }
}

#[test]
fn sperre_bleibt_und_der_helfer_wird_nicht_gefragt() {
    let fall_json: Value =
        serde_json::from_str(fall_text("schreiben-admin-erfolgreich").0).expect("json");
    let fall = Fall::neu(&fall_json);
    let mut eb = fall.ebenen(&fall_json["firmenvorgabe"]["inhalt"]);
    let wer = fall.ps("konto-admin");
    let mut ereignis = Map::new();
    ereignis.insert("schluessel".into(), json!("leseklassen"));
    ereignis.insert("bereich".into(), json!("admin"));
    ereignis.insert("ebene".into(), json!("firma"));
    ereignis.insert("wert".into(), json!([]));
    let Schritt::Helfer(x) = eb.setzen(wer.as_deref(), &ereignis, &json!([])) else {
        panic!("an admin with a valid value reaches the helper");
    };
    let stand_vorher = eb.stand.clone();
    let r = eb.helfer_ausgang(*x, &Ausgang::Antwort(json!({"code": null})));
    assert_eq!(
        r.grund.as_deref(),
        Some(super::ZUSTAND_UNKLAR),
        "another form of the answer"
    );
    assert_eq!(eb.stand, stand_vorher, "the state stays");
    assert_eq!(eb.zustand().expect("state")["gesperrt"], json!(true));
    for wer in [wer.as_deref(), None] {
        let Schritt::Fertig(r) = eb.setzen(wer, &ereignis, &json!([])) else {
            panic!("locked: no request to the helper");
        };
        assert_eq!(r.grund.as_deref(), Some(super::ZUSTAND_UNKLAR));
    }
    // other keys stay untouched by the lock
    let mut andere = Map::new();
    andere.insert("schluessel".into(), json!("aussehen.thema"));
    andere.insert("bereich".into(), json!("nutzer"));
    andere.insert("ebene".into(), json!("nutzer"));
    andere.insert("wert".into(), json!("hell"));
    let Schritt::Fertig(r) = eb.setzen(wer.as_deref(), &andere, &Value::Null) else {
        panic!("no helper for another key");
    };
    assert_eq!(r.grund, None);
}

#[test]
fn antworten_des_helfers_nur_in_der_einen_form() {
    let sha = "a".repeat(64);
    for (v, gut) in [
        (json!({"code": null, "sha256": sha}), true),
        (
            json!({"code": "firmenvorgabe.veraltet", "sha256": null}),
            true,
        ),
        (json!({"code": null, "sha256": "A".repeat(64)}), false),
        (json!({"code": null, "sha256": "a".repeat(63)}), false),
        (
            json!({"code": "firmenvorgabe.Veraltet", "sha256": null}),
            false,
        ),
        (json!({"code": "firmenvorgabe.", "sha256": null}), false),
        (
            json!({"code": "ebenen.nicht_befugt", "sha256": null}),
            false,
        ),
        (
            json!({"code": "firmenvorgabe.veraltet", "sha256": sha}),
            false,
        ),
        (json!({"code": null, "sha256": sha, "x": 1}), false),
        (json!({"code": null}), false),
        (json!([]), false),
    ] {
        assert_eq!(super::antwort_lesen(&v).is_some(), gut, "{v}");
    }
}

#[test]
fn ohne_pseudonym_aendert_niemand_etwas() {
    let mut eb = Ebenen::laden(None, vec!["intern".into()], Vec::new(), false, |_| None);
    let mut n = Map::new();
    n.insert("schluessel".into(), json!("aussehen.thema"));
    n.insert("bereich".into(), json!("nutzer"));
    n.insert("ebene".into(), json!("nutzer"));
    n.insert("wert".into(), json!("hell"));
    let vorher = eb.stand.clone();
    let Schritt::Fertig(r) = eb.setzen(None, &n, &Value::Null) else {
        panic!("no helper");
    };
    assert_eq!(r.grund.as_deref(), Some(super::NICHT_BEFUGT));
    assert_eq!(r.zeile, None);
    assert_eq!(eb.stand, vorher);
    assert_eq!(
        eb.zustand(),
        None,
        "without lauf.firmenvorgabe the field is missing"
    );
    let m = eb.nachricht(None);
    assert_eq!(m["admin"], json!(false));
    assert_eq!(m["fassung"], json!(2));
}

#[test]
fn der_stand_ohne_firmenvorgabe_traegt_klassen_und_gruppen() {
    let gruppen = vec![(
        "entwicklung".to_owned(),
        vec!["ps_00000000000000000000000000000b01".to_owned()],
    )];
    let eb = Ebenen::laden(None, vec!["intern".into()], gruppen.clone(), false, |_| {
        None
    });
    assert_eq!(eb.stand.klassen, vec!["intern".to_owned()]);
    assert_eq!(eb.stand.gruppen, gruppen);
}

#[test]
fn eine_antwort_mit_einem_feld_mehr_ist_unklar() {
    let sha = "c".repeat(64);
    assert_eq!(
        super::antwort_lesen(&json!({"code": null, "sha256": sha})),
        Some(Ok(sha.clone()))
    );
    for v in [
        json!({"code": null, "sha256": sha, "x": 1}),
        json!({"code": null, "x": sha}),
        json!({"sha256": sha, "x": null}),
    ] {
        assert_eq!(super::antwort_lesen(&v), None, "{v}");
    }
}

#[test]
fn ohne_stelle_ist_niemand_admin_und_niemand_liest() {
    let inhalt = json!({"admins": ["konto-admin"], "leseklassen": [{"ebene": "nutzer", "wer": "konto-nutzer", "klasse": "intern"}]});
    let fv = vorgabe::laden(&bytes_der(&inhalt)).expect("form");
    let sha = fv.sha256.clone();
    let mut gefragt = 0;
    let eb = Ebenen::laden(
        Some(Ok(fv.clone())),
        vec!["intern".into()],
        Vec::new(),
        false,
        |_| {
            gefragt += 1;
            Some("ps_00000000000000000000000000000b01".into())
        },
    );
    assert_eq!(gefragt, 0, "without the decision point nothing is mapped");
    assert_eq!(eb.stand.admins, Vec::<String>::new());
    assert!(!eb.ist_admin(Some("ps_00000000000000000000000000000b01")));
    assert_eq!(eb.zustand().expect("state")["sha256"], json!(sha));
    assert_eq!(eb.zustand().expect("state")["code"], Value::Null);
    let le =
        &eb.nachricht(Some("ps_00000000000000000000000000000c01"))["werte"]["leseklassen"]["wert"];
    assert_eq!(le, &json!([]), "nobody reads");
    // with the decision point an account of leseklassen without a pseudonym is a load error and nobody is admin
    let eb = Ebenen::laden(Some(Ok(fv)), vec!["intern".into()], Vec::new(), true, |k| {
        (k == "konto-admin").then(|| "ps_00000000000000000000000000000b01".to_owned())
    });
    assert_eq!(eb.startcode(), Some("firmenvorgabe.ladefehler"));
    assert_eq!(eb.stand.admins, Vec::<String>::new());
    assert_eq!(eb.zustand().expect("state")["sha256"], Value::Null);
}

#[test]
fn ein_ungueltiger_start_hat_den_code_ohne_pruefsumme() {
    for f in [
        vorgabe::Vorgabefehler::DateiUnsicher,
        vorgabe::Vorgabefehler::Ladefehler,
    ] {
        let eb = Ebenen::laden(Some(Err(f)), Vec::new(), Vec::new(), true, |_| None);
        assert_eq!(
            eb.zustand(),
            Some(json!({"sha256": null, "code": f.text(), "gesperrt": false}))
        );
        assert_eq!(eb.startcode(), Some(f.text()));
    }
}

#[test]
fn ein_konto_mit_unterstrich_ist_kein_admin_und_gibt_einen_hinweis() {
    let fv = vorgabe::laden(&bytes_der(
        &json!({"admins": ["_svc", "anna"], "leseklassen": []}),
    ))
    .expect("the file stays valid");
    let mut gefragt = Vec::new();
    let eb = Ebenen::laden(Some(Ok(fv)), vec!["intern".into()], Vec::new(), true, |k| {
        gefragt.push(k.to_owned());
        Some(format!("ps_{:032x}", gefragt.len()))
    });
    assert_eq!(
        gefragt,
        vec!["anna"],
        "the account with `_` is never mapped"
    );
    assert_eq!(eb.stand.admins, vec![format!("ps_{:032x}", 1)]);
    assert_eq!(eb.startcode(), None);
    assert_eq!(eb.hinweise(), vec!["firmenvorgabe.konto_unterstrich"]);
    let ohne =
        vorgabe::laden(&bytes_der(&json!({"admins": ["anna"], "leseklassen": []}))).expect("form");
    let eb = Ebenen::laden(Some(Ok(ohne)), Vec::new(), Vec::new(), true, |_| None);
    assert_eq!(
        eb.hinweise(),
        Vec::<&str>::new(),
        "no notice without such an account"
    );
    assert_eq!(Ebenen::default().hinweise(), Vec::<&str>::new());
    let eb = Ebenen::laden(
        Some(Err(vorgabe::Vorgabefehler::Ladefehler)),
        Vec::new(),
        Vec::new(),
        true,
        |_| None,
    );
    assert_eq!(
        eb.hinweise(),
        Vec::<&str>::new(),
        "no notice after a load error"
    );
}

/// Contract, Nachtrag 04.12.2026 (Hinweise der Pflichtendatei): an admin gets `pflichtenhinweise` with the index of every customer of
/// `optionen.ki_kennzeichnung` without a counterpart in `kunden` of the settings file, never the name; nobody else gets the field, and it
/// is missing without a notice, without the file and when the duty file fails.
#[test]
fn ein_admin_bekommt_die_hinweise_der_pflichtendatei_ohne_namen() {
    let mit = |kennzeichnung: Value| {
        vorgabe::laden(&bytes_der(&json!({
            "admins": ["anna"], "leseklassen": [],
            "werte": {"optionen.ki_kennzeichnung": kennzeichnung}
        })))
        .expect("the file stays valid")
    };
    let admin = "ps_00000000000000000000000000000b01";
    let laden = |fv| {
        let mut eb = Ebenen::laden(Some(Ok(fv)), vec!["intern".into()], Vec::new(), true, |k| {
            (k == "anna").then(|| admin.to_owned())
        });
        eb.einstellungsdatei = Some(
            serde_json::to_vec(&json!({
                "fassung": 1, "klassen": ["intern"],
                "routen": [{"schluessel": "r", "art": "lokal", "klasse": "intern"}],
                "kunden": [{"schluessel": "k-k"}],
                "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []}
            }))
            .expect("bytes"),
        );
        eb
    };
    let eb = laden(mit(json!({
        "k-k": {"an": true, "text": "T", "orte": ["doku"]},
        "k-x": {"an": false, "text": "T", "orte": []},
        "a-geheim": {"an": true, "text": "T", "orte": ["doku"]}
    })));
    assert_eq!(eb.startcode(), None);
    let m = eb.nachricht(Some(admin));
    assert_eq!(m["admin"], json!(true));
    assert_eq!(
        m["pflichtenhinweise"],
        json!([
            {"code": "ebenen.kunde_unbekannt", "index": 0},
            {"code": "ebenen.kunde_unbekannt", "index": 2}
        ]),
        "sorted byte for byte: a-geheim, k-k, k-x"
    );
    let text = serde_json::to_string(&m["pflichtenhinweise"]).expect("text");
    assert!(
        !text.contains("a-geheim") && !text.contains("k-x"),
        "no name"
    );
    let fremd = eb.nachricht(Some("ps_00000000000000000000000000000c01"));
    assert!(fremd.get("pflichtenhinweise").is_none(), "only an admin");
    assert!(eb.nachricht(None).get("pflichtenhinweise").is_none());
    // every customer known: no field
    let alle = laden(mit(
        json!({"k-k": {"an": true, "text": "T", "orte": ["doku"]}}),
    ));
    assert!(
        alle.nachricht(Some(admin))
            .get("pflichtenhinweise")
            .is_none()
    );
    // without the settings file and with a file that fails contract 2: no field (an error is no notice)
    let mut ohne = laden(mit(
        json!({"k-x": {"an": true, "text": "T", "orte": ["doku"]}}),
    ));
    assert_eq!(ohne.pflichtenhinweise().len(), 1);
    ohne.einstellungsdatei = Some(b"{".to_vec());
    assert!(
        ohne.nachricht(Some(admin))
            .get("pflichtenhinweise")
            .is_none()
    );
    ohne.einstellungsdatei = None;
    assert_eq!(ohne.pflichtenhinweise(), Vec::<Value>::new());
    assert!(
        ohne.nachricht(Some(admin))
            .get("pflichtenhinweise")
            .is_none()
    );
}

/// Stage 3 and 4 on a real socket (DI-E1 points 4 and 5): a stand-in helper reads the request to its end (the service closes its
/// writing side) and answers as told.
#[cfg(unix)]
mod socket {
    use std::io::{Read, Write};
    use std::os::unix::net::UnixListener;
    use std::path::PathBuf;
    use std::time::Duration;

    use serde_json::json;

    use super::super::{Ausgang, helfer_fragen};

    fn pfad(name: &str) -> PathBuf {
        let p =
            std::env::temp_dir().join(format!("dienst-helfer-{name}-{}.sock", std::process::id()));
        let _ = std::fs::remove_file(&p);
        p
    }

    /// A helper that reads the whole request and then writes `antwort` (or nothing and waits when `None`).
    fn helfer(p: &PathBuf, antwort: Option<&'static [u8]>) -> std::thread::JoinHandle<Vec<u8>> {
        let l = UnixListener::bind(p).expect("bind");
        std::thread::spawn(move || {
            let (mut s, _) = l.accept().expect("accept");
            let mut roh = Vec::new();
            s.read_to_end(&mut roh)
                .expect("the request ends with shutdown");
            match antwort {
                Some(a) => s.write_all(a).expect("answer"),
                None => std::thread::sleep(Duration::from_millis(600)),
            }
            roh
        })
    }

    #[test]
    fn antwort_ohne_code_und_mit_code() {
        let p = pfad("gut");
        let sha = "b".repeat(64);
        let text: &'static [u8] = Box::leak(
            format!("{{\"code\": null, \"sha256\": \"{sha}\"}}\n")
                .into_bytes()
                .into_boxed_slice(),
        );
        let h = helfer(&p, Some(text));
        let a = helfer_fragen(
            p.to_str(),
            b"{\"art\": \"Ersetzen\"}",
            Duration::from_secs(5),
        );
        assert_eq!(h.join().expect("helper"), b"{\"art\": \"Ersetzen\"}");
        assert_eq!(a, Ausgang::Antwort(json!({"code": null, "sha256": sha})));
        let _ = std::fs::remove_file(&p);
        let p = pfad("code");
        let h = helfer(
            &p,
            Some(b"{\"code\": \"firmenvorgabe.veraltet\", \"sha256\": null}\n"),
        );
        let a = helfer_fragen(p.to_str(), b"{}", Duration::from_secs(5));
        h.join().expect("helper");
        assert_eq!(
            a,
            Ausgang::Antwort(json!({"code": "firmenvorgabe.veraltet", "sha256": null}))
        );
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn eine_antwort_bis_4096_bytes_und_keine_laengere() {
        let sha = "d".repeat(64);
        let kern = format!("{{\"code\": null, \"sha256\": \"{sha}\"}}");
        for (name, n, gut) in [("grenze", 4096, true), ("drueber", 4097, false)] {
            let p = pfad(name);
            // spaces before the line end keep the object valid JSON
            let text = format!("{kern}{}\n", " ".repeat(n - kern.len() - 1));
            assert_eq!(text.len(), n);
            let text: &'static [u8] = Box::leak(text.into_bytes().into_boxed_slice());
            let h = helfer(&p, Some(text));
            let a = helfer_fragen(p.to_str(), b"{}", Duration::from_secs(5));
            h.join().expect("helper");
            if gut {
                assert_eq!(
                    a,
                    Ausgang::Antwort(json!({"code": null, "sha256": sha})),
                    "{name}"
                );
            } else {
                assert_eq!(a, Ausgang::Unklar, "{name}");
            }
            let _ = std::fs::remove_file(&p);
        }
    }

    #[test]
    fn kein_helfer_ist_nicht_erreichbar() {
        let p = pfad("weg");
        assert_eq!(
            helfer_fragen(p.to_str(), b"{}", Duration::from_secs(1)),
            Ausgang::NichtErreichbar
        );
        assert_eq!(
            helfer_fragen(None, b"{}", Duration::from_secs(1)),
            Ausgang::NichtErreichbar
        );
    }

    #[test]
    fn keine_antwort_in_der_frist_und_kaputte_antwort_sind_unklar() {
        let p = pfad("still");
        let h = helfer(&p, None);
        let a = helfer_fragen(p.to_str(), b"{}", Duration::from_millis(200));
        assert_eq!(a, Ausgang::Unklar);
        h.join().expect("helper");
        let _ = std::fs::remove_file(&p);
        let p = pfad("kaputt");
        let h = helfer(&p, Some(b"kein json"));
        assert_eq!(
            helfer_fragen(p.to_str(), b"{}", Duration::from_secs(5)),
            Ausgang::Unklar
        );
        h.join().expect("helper");
        let _ = std::fs::remove_file(&p);
        let p = pfad("leer");
        let h = helfer(&p, Some(b""));
        assert_eq!(
            helfer_fragen(p.to_str(), b"{}", Duration::from_secs(5)),
            Ausgang::Unklar
        );
        h.join().expect("helper");
        let _ = std::fs::remove_file(&p);
    }
}

/// `protokoll_fehlt` (DI-P3): the classes of the settings file stay; the Firmenvorgabe does not count (code `firmenvorgabe.protokoll`,
/// no admin, no value of the company, no assignment).
#[test]
fn protokoll_fehlt_behaelt_die_klassen() {
    let klassen = vec!["intern".to_string(), "vertraulich".to_string()];
    let eb = Ebenen::protokoll_fehlt(klassen.clone());
    assert_eq!(
        eb.stand.klassen, klassen,
        "the classes of the settings file stay"
    );
    let v = eb
        .vorgabe
        .as_ref()
        .expect("the state names the Firmenvorgabe");
    assert_eq!(v.code, Some(crate::vorgabezeile::PROTOKOLL));
    assert!(!v.gesperrt);
    assert_eq!(eb.zuordnung, Vec::<(String, String)>::new());
    assert!(eb.einstellungsdatei.is_none());
}

const ID_P: &str = "ps_00000000000000000000000000000d01";
const ID_IT: &str = "ps_00000000000000000000000000000d04";
const ID_MIT: &str = r#"{"admins": ["konto-it"], "leseklassen": [], "identitaet": {"datei": true,
    "admins": [{"quelle": "ad-firma", "kennung": "S-1-5-21-7-1104", "name": "wb-admins"}]}}"#;
const ID_ADMIN: &str =
    r#"[{"quelle": "ad-firma", "kennung": "S-1-5-21-7-1104", "name": "wb-administratoren"}]"#;

fn id_start(vorgabe: &str) -> Ebenen {
    let fv = vorgabe::laden(vorgabe.as_bytes()).expect("form");
    Ebenen::laden(
        Some(Ok(fv)),
        Vec::new(),
        Vec::new(),
        true,
        |k: &str| match k {
            "konto-p" => Some(ID_P.to_owned()),
            "konto-it" => Some(ID_IT.to_owned()),
            _ => None,
        },
    )
}

/// The system knows konto-p as uid-1001.
fn id_mit_id(k: &str, id: &str) -> Option<String> {
    (k == "konto-p" && id == "uid-1001").then(|| ID_P.to_owned())
}

fn id_datei(id: &str, gruppen: &str) -> Vec<u8> {
    format!(
        r#"{{"fassung": 1, "anschluss": "q", "erstellt": "2026-12-18T12:00:00Z", "gueltig_bis": "2026-12-18T12:15:00Z",
        "konten": [{{"konto": "konto-p", "konto_id": "{id}", "person": {{"aussteller": "https://anmeldung.example", "subjekt": "s1"}},
        "gruppen": {gruppen}}}]}}"#
    )
    .into_bytes()
}

fn id_bis() -> i64 {
    regelebenen::identitaet::zeit_ms("2026-12-18T12:15:00Z").expect("time")
}

/// `regelebenen` 15.23 in the service, in the run: a new file read again takes a right away (with a line of the pseudonym only) and
/// gives it again; a missing file leaves no earlier right; the code comes once.
#[test]
fn identitaet_im_lauf_neu_gelesen() {
    const P: &str = ID_P;
    const IT: &str = ID_IT;
    let start = id_start;
    let mit_id = id_mit_id;
    let datei_mit = id_datei;
    let (mit, admin) = (ID_MIT, ID_ADMIN);
    let datei = datei_mit("uid-1001", admin);
    let bis = id_bis();
    let jetzt = bis - 60_000;

    let ohne = datei_mit("uid-1001", "[]");
    let mut eb = start(mit);
    assert_eq!(eb.identitaet_laden(Some(&datei), jetzt, mit_id), None);
    assert_eq!(
        eb.stand.admins,
        vec![P.to_owned()],
        "with a valid file only its admins (rule 7)"
    );
    assert!(!eb.aus_abgelaufener_datei(P, bis - 1));
    assert!(
        eb.aus_abgelaufener_datei(P, bis),
        "expired: no right from the file"
    );
    // reading again in the run: not due before the beat, due after it and at the end of the file
    assert!(!eb.identitaet_faellig(jetzt + super::IDENTITAET_TAKT_MS - 1));
    assert!(eb.identitaet_faellig(jetzt + super::IDENTITAET_TAKT_MS));
    let (code, zeilen) = eb.identitaet_auffrischen(Some(&ohne), jetzt + 1, mit_id);
    assert_eq!(code, None);
    assert_eq!(
        zeilen,
        vec![json!({"art": "identitaet.rolle", "wer": P, "alt": ["admin"], "neu": []})]
    );
    assert!(eb.stand.admins.is_empty(), "taken away in the run");
    let (code, _) = eb.identitaet_auffrischen(Some(&datei), jetzt + 2, mit_id);
    assert_eq!(code, None);
    assert_eq!(eb.stand.admins, vec![P.to_owned()], "given again");
    let (code, zeilen) = eb.identitaet_auffrischen(None, jetzt + 3, mit_id);
    assert_eq!(code, Some("identitaet.fehlt"));
    assert_eq!(zeilen.len(), 2, "P loses admin, IT gets it as an emergency");
    assert_eq!(
        eb.stand.admins,
        vec![IT.to_owned()],
        "no earlier right counts on; the list counts as an emergency"
    );
    assert!(
        !eb.ist_admin(Some(IT)),
        "an emergency admin only after the line"
    );
    assert_eq!(
        eb.identitaet_auffrischen(None, jetzt + 4, mit_id).0,
        None,
        "the code once"
    );
}

/// `regelebenen` 15.23 in the service: the file of the identity service gives the admins at the start, a missing or invalid file gives
/// none and the list of accounts counts as an emergency, the right ends at `gueltig_bis`, a colliding platform id gives nothing, and a
/// key of `teams` without a group (the service carries none yet) makes the Firmenvorgabe invalid.
#[test]
fn identitaet_wirkt_im_dienst() {
    const P: &str = ID_P;
    const IT: &str = ID_IT;
    let start = id_start;
    let mit_id = id_mit_id;
    let datei_mit = id_datei;
    let (mit, admin) = (ID_MIT, ID_ADMIN);
    let datei = datei_mit("uid-1001", admin);
    let bis = id_bis();
    let jetzt = bis - 60_000;

    let mut eb = start(mit);
    assert_eq!(eb.identitaet_laden(Some(&datei), jetzt, mit_id), None);
    assert_eq!(eb.stand.admins, vec![P.to_owned()]);
    assert_eq!(eb.identitaet_frist(bis - 1), None);
    assert_eq!(eb.identitaet_frist(bis), Some("identitaet.abgelaufen"));
    assert_eq!(eb.stand.admins, vec![IT.to_owned()]);
    assert_eq!(eb.identitaet_frist(bis), None, "the code once");

    // a colliding account: the file names konto-p with another platform id
    let mut eb = start(mit);
    let fremd = datei_mit("uid-1002", admin);
    assert_eq!(eb.identitaet_laden(Some(&fremd), jetzt, mit_id), None);
    assert_eq!(eb.stand.admins, Vec::<String>::new());

    for (bytes, code) in [
        (None, "identitaet.fehlt"),
        (Some(&b"{"[..]), "identitaet.ungueltig"),
    ] {
        let mut eb = start(mit);
        assert_eq!(eb.identitaet_laden(bytes, jetzt, mit_id), Some(code));
        assert_eq!(eb.stand.admins, vec![IT.to_owned()], "{code}");
    }
    let mut eb = start(mit);
    assert_eq!(
        eb.identitaet_laden(Some(&datei), bis, mit_id),
        Some("identitaet.abgelaufen")
    );
    assert_eq!(eb.stand.admins, vec![IT.to_owned()]);

    // without the field the service reads no file
    let mut eb = start(r#"{"admins": [], "leseklassen": []}"#);
    assert_eq!(eb.identitaet_laden(Some(&datei), jetzt, mit_id), None);
    assert!(eb.identitaet.is_none() && eb.stand.admins.is_empty());
    assert!(!eb.identitaet_faellig(jetzt + super::IDENTITAET_TAKT_MS));

    let mut eb = start(
        r#"{"admins": ["konto-it"], "leseklassen": [], "identitaet": {"datei": true, "teams": [{"quelle": "ad-firma", "kennung": "S-1-5-21-7-1201", "gruppe": "g-team-a"}]}}"#,
    );
    assert_eq!(eb.identitaet_laden(Some(&datei), jetzt, mit_id), None);
    assert_eq!(eb.startcode(), Some("identitaet.team_unbekannt"));
    assert!(eb.stand.admins.is_empty() && eb.zuordnung.is_empty());
}

/// `regelebenen` 15.23.4 rule 7 in the service (Nachtrag 18.12.2026): in an emergency the list of accounts gives a right only after the
/// line `admin.notfall` stands in the chain of the source `admin`, with the pseudonym and the code of the file; without a folder or when
/// the line cannot be written, no right (fail closed). Nobody else writes a line.
#[test]
fn identitaet_notfall_nur_mit_zeile() {
    let ordner = std::env::temp_dir().join(format!("dienst-notfall-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&ordner);
    std::fs::create_dir_all(&ordner).expect("folder");
    let jetzt = id_bis() - 60_000;

    let mut eb = id_start(ID_MIT);
    assert_eq!(
        eb.identitaet_laden(None, jetzt, id_mit_id),
        Some("identitaet.fehlt")
    );
    assert_eq!(eb.stand.admins, vec![ID_IT.to_owned()]);
    // without a folder: no line, no right
    assert!(!eb.notfall_nutzen(Some(ID_IT), jetzt));
    assert!(!eb.ist_admin(Some(ID_IT)));
    // a folder that is no folder: the line cannot be written
    eb.notfall_ordner = Some(ordner.join("fehlt").display().to_string());
    assert!(!eb.notfall_nutzen(Some(ID_IT), jetzt));
    assert!(!eb.ist_admin(Some(ID_IT)));
    // with the chain: the line first, then the right
    eb.notfall_ordner = Some(ordner.display().to_string());
    assert!(!eb.notfall_nutzen(Some(ID_P), jetzt), "no emergency admin");
    assert!(eb.notfall_nutzen(Some(ID_IT), jetzt));
    assert!(eb.ist_admin(Some(ID_IT)));
    let letzte = formate::kette::letzte_zeile_der_art(
        &ordner,
        super::NOTFALL_QUELLE,
        formate::kette::NULL_HASH,
        &[],
    )
    .expect("green")
    .expect("a line");
    for (k, v) in [
        ("aktionsname", json!("admin.notfall")),
        ("ergebnis", json!("erlaubt")),
        ("grund", json!("identitaet.fehlt")),
        ("wer", json!(ID_IT)),
    ] {
        assert_eq!(letzte.zeile[k], v, "{k}");
    }
    let text = serde_json::to_string(&letzte.zeile).expect("text");
    assert!(!text.contains("konto-it"), "no account in the line");
    // the view of the emergency admin is the view of an admin, after its line
    assert_eq!(eb.nachricht(Some(ID_IT))["admin"], json!(true));
    // a valid file again: the list is no right any more
    let datei = id_datei("uid-1001", ID_ADMIN);
    eb.identitaet_auffrischen(Some(&datei), jetzt + 1, id_mit_id);
    assert!(!eb.ist_admin(Some(ID_IT)) && eb.stand.ist_admin(ID_P));
    assert!(!eb.notfall_nutzen(Some(ID_IT), jetzt + 2));
    let _ = std::fs::remove_dir_all(&ordner);
}

/// `regelebenen` 15.23.4 rule 8 in the service (Nachtrag 18.12.2026): with the option `freigaberolle` only an account with the role
/// `freigabe` passes the check before the proof of a release; an admin alone does not; without the option everybody passes as before.
#[test]
fn identitaet_freigabe_nur_mit_rolle() {
    let jetzt = id_bis() - 60_000;
    let gruppen =
        r#"[{"quelle": "ad-firma", "kennung": "S-1-5-21-7-1301", "name": "fachfreigabe"}]"#;
    let mit_rolle = id_datei("uid-1001", gruppen);
    let nur_admin = id_datei("uid-1001", ID_ADMIN);
    let option = r#"{"admins": [], "leseklassen": [], "identitaet": {"datei": true, "freigaberolle": true,
        "admins": [{"quelle": "ad-firma", "kennung": "S-1-5-21-7-1104"}],
        "freigabe": [{"quelle": "ad-firma", "kennung": "S-1-5-21-7-1301"}]}}"#;

    let mut eb = id_start(option);
    eb.identitaet_laden(Some(&mit_rolle), jetzt, id_mit_id);
    assert_eq!(eb.freigabe_pruefen("uid-1001", jetzt), Ok(()));
    assert_eq!(
        eb.freigabe_pruefen("uid-1002", jetzt),
        Err("dienst.freigaberolle_fehlt")
    );

    let mut eb = id_start(option);
    eb.identitaet_laden(Some(&nur_admin), jetzt, id_mit_id);
    assert!(eb.stand.ist_admin(ID_P));
    assert_eq!(
        eb.freigabe_pruefen("uid-1001", jetzt),
        Err("dienst.freigaberolle_fehlt"),
        "admin alone is not enough"
    );

    let mut eb = id_start(option);
    eb.identitaet_laden(None, jetzt, id_mit_id);
    assert_eq!(
        eb.freigabe_pruefen("uid-1001", jetzt),
        Err("dienst.freigaberolle_fehlt"),
        "nobody has the role"
    );

    // a configured Firmenvorgabe that does not load: no release, also without the option (fail closed)
    let mut eb = Ebenen::laden(
        Some(Err(vorgabe::Vorgabefehler::Ladefehler)),
        Vec::new(),
        Vec::new(),
        true,
        |_| None,
    );
    assert_eq!(
        eb.freigabe_pruefen("uid-1001", jetzt),
        Err("dienst.vorgabe_ungueltig")
    );
    // no Firmenvorgabe configured: as before
    let mut eb = Ebenen::laden(None, Vec::new(), Vec::new(), true, |_| None);
    assert_eq!(eb.freigabe_pruefen("uid-1001", jetzt), Ok(()));

    // the option off: as before
    let mut eb = id_start(ID_MIT);
    eb.identitaet_laden(Some(&nur_admin), jetzt, id_mit_id);
    assert_eq!(eb.freigabe_pruefen("uid-1002", jetzt), Ok(()));
}
