//! Outside tests of the chain behind two of the four finishing conditions of the settings issue: a stage with its model is only a
//! setting of the company (A29, contract `rust/spec/regelebenen/README.md`, 15.22), and each accepted or refused change gives one
//! audit line with the actor, the level and a checksum of the old and the new value (A27, 15.6).
//!
//! The tests use the public functions `setzen` and `sicht` only. They name no stage and no model of the product: the names below
//! are test data, and the catalogue accepts any name of the form.

use regelebenen::{Code, Grund, Stand, setzen, sicht};
use serde_json::{Value, json};

const ADMIN: &str = "ps_00000000000000000000000000000b01";
const NUTZER: &str = "ps_00000000000000000000000000000c01";
const STUFEN: &str = "modellwahl.stufen";

fn frisch() -> Stand {
    Stand::aus_wert(&json!({
        "klassen": ["oeffentlich", "intern", "kundendaten"],
        "admins": [ADMIN],
        "gruppen": {"g-eins": [NUTZER]},
        "werte": {"firma": {}, "gruppen": {"g-eins": {}}, "nutzer": {NUTZER: {}}}
    }))
    .expect("a state")
}

/// One stage with its pairs of a route and a model, in the form of the catalogue line.
fn stufe(name: &str, paare: &[(&str, &str)]) -> Value {
    let eintraege: Vec<Value> = paare
        .iter()
        .map(|(r, m)| json!({"route": r, "modell": m}))
        .collect();
    json!({"name": name, "eintraege": eintraege})
}

fn admin_setzt(s: &mut Stand, wert: &Value) -> regelebenen::Pruefung {
    setzen(
        s,
        ADMIN,
        &json!("admin"),
        &json!("firma"),
        &json!(STUFEN),
        wert,
    )
}

/// The checksum of 15.6: sha256 over RFC 8785 of `{"schluessel", "wert"}`, computed here without the code under test.
fn summe(schluessel: &str, wert: &Value) -> String {
    let text = formate::kette::kanonisch(&json!({"schluessel": schluessel, "wert": wert}))
        .expect("RFC 8785");
    formate::kette::sha256_hex(text.as_bytes())
}

/// A fresh installation holds no stage. An admin creates a stage with a model and then another model for it; the person sees each
/// state at once, from the level `firma`, and cannot change it. Nothing in the library names a stage or a model.
#[test]
fn eine_stufe_und_ihr_modell_sind_nur_einstellung_der_firma() {
    let mut s = frisch();
    let vorher = sicht(&s, NUTZER);
    let leer = vorher.eintrag(STUFEN).expect("the key of the catalogue");
    assert_eq!(leer.wert, json!([]), "a fresh installation holds no stage");
    assert_eq!(leer.herkunft, "firma");
    assert!(!leer.aenderbar, "the person does not change it");
    assert_eq!(leer.grund, Some(Grund::NurAdmin));

    let eins = json!([stufe("alpha", &[("r-eins", "m1")])]);
    let p = admin_setzt(&mut s, &eins);
    assert!(p.angenommen(), "{:?}", p.code);
    let danach = sicht(&s, NUTZER);
    let e = danach.eintrag(STUFEN).expect("key");
    assert_eq!((&e.wert, e.herkunft.as_str()), (&eins, "firma"));
    assert!(!e.aenderbar);

    // the next model for the same stage and a second stage with a name that no code knows: both stand at once, no rebuild
    let zwei = json!([
        stufe("alpha", &[("r-eins", "m2")]),
        stufe("zz-9", &[("r-zwei", "m3")])
    ]);
    let p = admin_setzt(&mut s, &zwei);
    assert!(p.angenommen(), "{:?}", p.code);
    let spaeter = sicht(&s, NUTZER);
    assert_eq!(spaeter.eintrag(STUFEN).expect("key").wert, zwei);
    // the admin sees it as a key he may change
    let admin = sicht(&s, ADMIN);
    let a = admin.eintrag(STUFEN).expect("key");
    assert!(a.aenderbar && a.grund.is_none());

    // a name outside the form is refused; the state stays
    let bevor = s.clone();
    let p = admin_setzt(&mut s, &json!([stufe("Alpha", &[("r-eins", "m1")])]));
    assert_eq!(p.code, Some(Code::WertUngueltig));
    assert_eq!(s, bevor, "a refusal changes nothing");

    // taking the stages back restores the default
    let p = admin_setzt(&mut s, &Value::Null);
    assert!(p.angenommen());
    assert_eq!(
        sicht(&s, NUTZER).eintrag(STUFEN).expect("key").wert,
        json!([])
    );
}

/// A person and a group cannot set the stages: the key may stand on the level `firma` only (stage 5 comes before the question
/// of the right). The state stays.
#[test]
fn niemand_ausser_der_firma_legt_eine_stufe_an() {
    let mut s = frisch();
    let wert = json!([stufe("alpha", &[("r-eins", "m1")])]);
    let bevor = s.clone();
    for (wer, ebene) in [
        (NUTZER, "nutzer"),
        (ADMIN, "nutzer"),
        (NUTZER, "gruppe g-eins"),
        (ADMIN, "gruppe g-eins"),
    ] {
        let p = setzen(
            &mut s,
            wer,
            &json!("admin"),
            &json!(ebene),
            &json!(STUFEN),
            &wert,
        );
        assert_eq!(p.code, Some(Code::EbeneGesperrt), "{wer} on {ebene}");
        assert_eq!(s, bevor, "{wer} on {ebene}");
    }
    // on the level `firma` a person who is no admin is refused with the code of the right
    let p = setzen(
        &mut s,
        NUTZER,
        &json!("admin"),
        &json!("firma"),
        &json!(STUFEN),
        &wert,
    );
    assert_eq!(p.code, Some(Code::NichtBefugt));
    assert_eq!(s, bevor);
}

/// Each change of an admin gives a line with the pseudonym of the admin, the level and the checksums of the old and the new value.
/// The `neu` of one line is the `alt` of the next change of the same place, so the history of the values can be checked against
/// the values that the console keeps (A27). A refusal gives a line as well, with its code, and leaves the state as it was.
#[test]
fn die_zeile_nennt_admin_ebene_und_beide_werte_als_pruefsumme() {
    let mut s = frisch();
    let v1 = json!([stufe("alpha", &[("r-eins", "m1")])]);
    let v2 = json!([stufe("alpha", &[("r-eins", "m2")])]);

    let p1 = admin_setzt(&mut s, &v1);
    assert!(p1.angenommen());
    assert_eq!(p1.zeile.handelnd, ADMIN);
    assert_eq!(p1.zeile.ebene, Some("firma"));
    assert_eq!(p1.zeile.ziel, None);
    assert_eq!(p1.zeile.alt, None, "no value stood at the place before");
    assert_eq!(p1.zeile.neu, summe(STUFEN, &v1));
    assert_eq!(p1.zeile.code, None);

    let p2 = admin_setzt(&mut s, &v2);
    assert!(p2.angenommen());
    assert_eq!(p2.zeile.alt, Some(summe(STUFEN, &v1)));
    assert_eq!(
        p2.zeile.alt,
        Some(p1.zeile.neu.clone()),
        "the chain of values"
    );
    assert_eq!(p2.zeile.neu, summe(STUFEN, &v2));
    assert_ne!(p2.zeile.alt.as_deref(), Some(p2.zeile.neu.as_str()));

    // the line as the writer takes it: the fixed names, the fields as in 15.6
    let z = p2.zeile.als_wert();
    assert_eq!(z["aktionsname"], json!("regel.geaendert"));
    assert_eq!(z["ergebnis"], json!("geaendert"));
    assert_eq!(z["handelnd"], json!(ADMIN));
    assert_eq!(z["ebene"], json!("firma"));
    assert_eq!(z["alt"], json!(summe(STUFEN, &v1)));
    assert_eq!(z["neu"], json!(summe(STUFEN, &v2)));
    assert_eq!(z["code"], Value::Null);

    // a refusal: the line carries the code and the checksum of the value that was refused, the state stays
    let bevor = s.clone();
    let p3 = setzen(
        &mut s,
        NUTZER,
        &json!("admin"),
        &json!("firma"),
        &json!(STUFEN),
        &v1,
    );
    assert_eq!(p3.code, Some(Code::NichtBefugt));
    assert_eq!(s, bevor);
    assert_eq!(p3.zeile.handelnd, NUTZER);
    assert_eq!(p3.zeile.code, Some(Code::NichtBefugt.text()));
    assert_eq!(p3.zeile.alt, Some(summe(STUFEN, &v2)));
    assert_eq!(p3.zeile.neu, summe(STUFEN, &v1));
    let z = p3.zeile.als_wert();
    assert_eq!(z["aktionsname"], json!("regel.abgelehnt"));
    assert_eq!(z["ergebnis"], json!("abgelehnt"));

    // taking the value back is a change with the checksum of `null` as the new value
    let p4 = admin_setzt(&mut s, &Value::Null);
    assert!(p4.angenommen());
    assert_eq!(p4.zeile.alt, Some(summe(STUFEN, &v2)));
    assert_eq!(p4.zeile.neu, summe(STUFEN, &Value::Null));
}
