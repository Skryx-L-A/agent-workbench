//! Limits and orders that the cases of the contract do not reach: each exact boundary of section 5.3, 7.4, 8.1 and
//! 8.3 from both sides, the closed forms, and the parts of the client and the rollout behind the cases. Each test starts
//! from a case of the contract and changes one thing.
#![allow(
    clippy::many_single_char_names,
    reason = "short names for case, state, platform and request, the same in every test of this file"
)]

mod gemeinsam;

use std::ffi::OsString;

use anker::ausroller::{self, Schritt};
use anker::client;
use anker::codes::Code;
use anker::dienst::{self, Peer, Umgebung, ZEILE_GRENZE, bauschein_form, begruendung_ok};
use anker::json::kanon;
use anker::nachweis::{self, Geraetepruefung, WebAuthnEd25519, herausforderung};
use anker::signatur::{Ed25519, signiert};
use anker::stamm::{self, Ablage};
use anker::start;
use anker::zustand::{Ausroller, Dienst};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use gemeinsam::{Attrappe, Krypto, echt_nachweis, rechne, schluessel, vertrag};
use serde_json::{Value, json};

fn fall(name: &str) -> Value {
    let p = vertrag().join("faelle").join(format!("{name}.json"));
    serde_json::from_str(&std::fs::read_to_string(p).expect("case")).expect("json")
}

fn antwort(f: &Value) -> Value {
    rechne(f, Krypto::Symbolisch).0["antwort"].clone()
}

fn code(f: &Value) -> Value {
    rechne(f, Krypto::Symbolisch).0["antwort"]["code"].clone()
}

/// One request line through the service of the case `f`, with the state of the case.
fn zeile(f: &Value, roh: &[u8]) -> (Value, Dienst) {
    let mut p = Attrappe::neu(f);
    let s = stamm::laden(&p).expect("root");
    let mut z: Dienst = serde_json::from_value(f["lage"]["zustand"].clone()).expect("state");
    let signierer = schluessel("anker-1");
    let mut u = Umgebung {
        stamm: &s,
        jetzt_ms: f["lage"]["jetzt_ms"].as_u64().expect("jetzt"),
        laden_ms: 7,
        signaturen: Krypto::Symbolisch.signaturen(),
        geraete: Krypto::Symbolisch.geraete(),
        signierer: &signierer,
        eingang: &mut p,
        stand_belegt: true,
    };
    let peer = Peer {
        konto: Some("orchestrator".into()),
        eingeschlossen: false,
    };
    let e = dienst::bearbeite(&mut u, &mut z, &peer, roh);
    (e.antwort, z)
}

#[test]
fn line_limit_and_canonical_form() {
    let f = fall("stand");
    // `{"op":"` + x… + `"}` with exactly 65536 bytes: passes stage 1, unknown operation
    let mut roh = br#"{"op":""#.to_vec();
    roh.resize(ZEILE_GRENZE - 2, b'x');
    roh.extend(br#""}"#);
    assert_eq!(roh.len(), ZEILE_GRENZE);
    assert_eq!(zeile(&f, &roh).0["code"], "anker.op_unbekannt");
    roh.insert(8, b'x');
    assert_eq!(zeile(&f, &roh).0["code"], "anker.zu_gross");
    assert_eq!(zeile(&f, b"[]").0["code"], "anker.op_unbekannt");
    assert_eq!(zeile(&f, b"{}").0["code"], "anker.op_unbekannt");
    assert_eq!(zeile(&f, br#"{"op":1}"#).0["code"], "anker.op_unbekannt");
    assert_eq!(
        zeile(&f, br#"{"op":"kern.stand","op":"kern.stand"}"#).0["code"],
        "anker.nicht_kanonisch"
    );
    assert_eq!(zeile(&f, br#"{"op":"kern.stand"}"#).0["ok"], true);
    assert_eq!(
        zeile(&f, b"{\"op\":\"kern.stand\"}\n").0["code"],
        "anker.nicht_kanonisch"
    );
    let a = zeile(&f, br#"{"op":"kern.stand","x":1}"#).0;
    assert_eq!(
        a,
        json!({"ok": false, "code": "anker.eingabe_ungueltig", "grund": "Eingabe ungueltig"})
    );
}

#[test]
fn reason_limits() {
    assert!(begruendung_ok("a"));
    assert!(begruendung_ok(&"ä".repeat(500)));
    assert!(!begruendung_ok(&"a".repeat(501)));
    assert!(!begruendung_ok(""));
    for c in ['\u{0}', '\u{1f}', '\u{7f}', '\u{9f}'] {
        assert!(!begruendung_ok(&format!("a{c}")), "{c:?}");
    }
    for c in [' ', '\u{7e}', '\u{a0}'] {
        assert!(begruendung_ok(&format!("a{c}")), "{c:?}");
    }
    let mut f = fall("bestaetigen-orchestrator");
    f["handlung"]["anfrage"]["begruendung"] = json!("a\nb");
    assert_eq!(code(&f), "anker.begruendung");
}

#[test]
fn challenge_request_limits() {
    let mut f = fall("anfordern");
    for (bezug, ok) in [
        ("x".repeat(128), true),
        ("ä".repeat(128), true),
        ("x".repeat(129), false),
        (String::new(), false),
    ] {
        f["handlung"]["anfrage"]["bezug"] = json!(bezug);
        assert_eq!(antwort(&f)["ok"], json!(ok), "{}", bezug.len());
    }
    f["handlung"]["anfrage"]["bezug"] = json!(1);
    assert_eq!(code(&f), "anker.eingabe_ungueltig");
    // the issued challenge is remembered for this operation and reference
    f["handlung"]["anfrage"]["bezug"] = json!("b");
    let roh = kanon(&f["handlung"]["anfrage"]).expect("canonical");
    let (a, z) = zeile(&f, roh.as_bytes());
    assert_eq!(a["nonce"], format!("{:032x}", 1));
    let o = z.offene_nonces.last().expect("open");
    assert_eq!(
        (o.art.as_str(), o.bezug.as_str(), o.ausgestellt_ms),
        ("kern.bestaetigen", "b", 1_800_000_000_000)
    );
    assert_eq!(z.nonce_zaehler, 1);
}

#[test]
fn approval_time_limits() {
    let mut f = fall("erteilen-orchestrator");
    for (frist, ok) in [
        (1000, true),
        (999, false),
        (600_000, true),
        (600_001, false),
    ] {
        f["handlung"]["anfrage"]["frist_ms"] = json!(frist);
        assert_eq!(antwort(&f)["ok"], json!(ok), "{frist}");
    }
    f["handlung"]["anfrage"]["frist_ms"] = json!(1000);
    assert_eq!(antwort(&f)["bis_ms"], 1_800_000_001_000_u64);
    f["handlung"]["anfrage"]["frist_ms"] = json!("1000");
    assert_eq!(code(&f), "anker.eingabe_ungueltig");
    let mut f = fall("erteilen-orchestrator");
    f["handlung"]["anfrage"]["digest"] = json!("A".repeat(64));
    assert_eq!(code(&f), "anker.eingabe_ungueltig");
    let mut f = fall("erteilen-orchestrator");
    f["handlung"]["anfrage"]["art"] = json!(1);
    assert_eq!(code(&f), "anker.eingabe_ungueltig");
    // an approval granted is stored for this kind, digest and time
    let f = fall("erteilen-orchestrator");
    let (_, z) = zeile(
        &f,
        kanon(&f["handlung"]["anfrage"])
            .expect("canonical")
            .as_bytes(),
    );
    let g = z.freigaben.last().expect("approval");
    assert_eq!(
        (g.art.as_str(), g.bis_ms, g.verbraucht),
        ("werkzeug.befehl", 1_800_000_060_000, false)
    );
}

#[test]
fn approval_check_limits() {
    let mut f = fall("pruefen-gilt");
    f["lage"]["zustand"]["freigaben"][0]["bis_ms"] = json!(1_800_000_000_001_u64);
    assert_eq!(antwort(&f)["ok"], true);
    f["lage"]["zustand"]["freigaben"][0]["bis_ms"] = json!(1_800_000_000_000_u64);
    assert_eq!(code(&f), "anker.freigabe_abgelaufen");
    // a used approval and an open one for the same digest: the open one counts, and it is used then
    let mut f = fall("pruefen-gilt");
    let mut alt = f["lage"]["zustand"]["freigaben"][0].clone();
    alt["verbraucht"] = json!(true);
    f["lage"]["zustand"]["freigaben"] = json!([f["lage"]["zustand"]["freigaben"][0].clone(), alt]);
    let (a, z) = zeile(
        &f,
        kanon(&f["handlung"]["anfrage"])
            .expect("canonical")
            .as_bytes(),
    );
    assert_eq!(a["ok"], true);
    assert!(z.freigaben.iter().all(|g| g.verbraucht));
    // an approval of another kind with the same digest does not count
    let mut f = fall("pruefen-gilt");
    f["lage"]["zustand"]["freigaben"][0]["art"] = json!("export.kunde");
    assert_eq!(code(&f), "anker.keine_freigabe");
}

#[test]
fn abort_limits() {
    let mut f = fall("abbrechen-orchestrator");
    f["lage"]["zustand"]["scheine"][0]["ab_ms"] = json!(1_800_000_000_000_u64);
    assert_eq!(code(&f), "anker.schein_unbekannt");
    f["lage"]["zustand"]["scheine"][0]["ab_ms"] = json!(1_800_000_000_001_u64);
    assert_eq!(antwort(&f)["ok"], true);
    f["lage"]["zustand"]["abbrueche"] = json!(["as-1799999000000-1"]);
    assert_eq!(code(&f), "anker.schein_unbekannt");
    let f = fall("abbrechen-orchestrator");
    let (_, z) = zeile(
        &f,
        kanon(&f["handlung"]["anfrage"])
            .expect("canonical")
            .as_bytes(),
    );
    assert_eq!(z.abbrueche, ["as-1799999000000-1"]);
}

#[test]
fn confirm_raises_the_highest_version_and_signs_the_slip() {
    let f = fall("bestaetigen-orchestrator");
    let roh = kanon(&f["handlung"]["anfrage"]).expect("canonical");
    let mut p = Attrappe::neu(&f);
    let s = stamm::laden(&p).expect("root");
    let mut z: Dienst = serde_json::from_value(f["lage"]["zustand"].clone()).expect("state");
    let signierer = schluessel("anker-1");
    let mut u = Umgebung {
        stamm: &s,
        jetzt_ms: 1000,
        laden_ms: 5,
        signaturen: Krypto::Symbolisch.signaturen(),
        geraete: Krypto::Symbolisch.geraete(),
        signierer: &signierer,
        eingang: &mut p,
        stand_belegt: true,
    };
    let peer = Peer {
        konto: Some("orchestrator".into()),
        eingeschlossen: false,
    };
    let e = dienst::bearbeite(&mut u, &mut z, &peer, roh.as_bytes());
    assert_eq!(e.antwort["kennung"], "as-5-1");
    assert_eq!(z.hoechste_fassung, 42);
    let schein = e.ausrollschein.expect("slip");
    let d = &schein["daten"];
    assert_eq!(
        (
            d["art"].clone(),
            d["fassung"].clone(),
            d["kid"].clone(),
            d["aktion"].clone(),
            d["kern_fassung"].clone()
        ),
        (
            json!("ausrollschein"),
            json!(1),
            json!("anker-1"),
            json!("ausrollen"),
            json!(42)
        )
    );
    assert_eq!(
        (d["ab_ms"].clone(), d["bis_ms"].clone()),
        (json!(1000), json!(901_000))
    );
    assert_eq!(d["bauschein"], f["handlung"]["anfrage"]["bauschein"]);
    assert!(signiert(
        &schein,
        &gemeinsam::schluesselkarte(&["anker-1"]),
        &Ed25519
    ));
    let sch = z.scheine.last().expect("slip in the state");
    assert_eq!(
        (sch.ab_ms, sch.bis_ms, sch.kern_fassung),
        (1000, 901_000, 42)
    );
    assert_eq!(sch.paket_sha256, d["paket_sha256"].as_str().expect("sha"));
    // the same version a second time is a step back
    let e = dienst::bearbeite(&mut u, &mut z, &peer, roh.as_bytes());
    assert_eq!(e.antwort["code"], "anker.rueckschritt");
    assert!(e.ausrollschein.is_none());
}

#[test]
fn wait_time_is_added() {
    let mut f = fall("bestaetigen-orchestrator");
    f["lage"]["stamm"]["wartefrist_ms"] = json!(900_000);
    f["lage"]["stamm"]["schein_frist_ms"] = json!(1000);
    let a = antwort(&f);
    assert_eq!(
        (a["ab_ms"].clone(), a["bis_ms"].clone()),
        (json!(1_800_000_900_000_u64), json!(1_800_000_901_000_u64))
    );
}

#[test]
fn build_slip_form() {
    let gut = fall("bestaetigen-orchestrator")["handlung"]["anfrage"]["bauschein"].clone();
    assert!(bauschein_form(&gut).is_some());
    let brueche: [(&str, Value); 9] = [
        ("art", json!("schein")),
        ("fassung", json!(2)),
        ("kern_fassung", json!(0)),
        ("paket_sha256", json!("x")),
        ("anker_teile_sha256", json!("x")),
        ("quelle", json!(1)),
        ("zweig", json!(1)),
        ("plattform", json!(1)),
        ("kid", json!(1)),
    ];
    for (feld, wert) in brueche {
        let mut b = gut.clone();
        b["daten"][feld] = wert;
        assert!(bauschein_form(&b).is_none(), "{feld}");
    }
    let mut b = gut.clone();
    b["daten"]["extra"] = json!(1);
    assert!(bauschein_form(&b).is_none());
    let mut b = gut.clone();
    b["daten"].as_object_mut().expect("obj").remove("quelle");
    b["daten"]["x"] = json!("y");
    assert!(bauschein_form(&b).is_none());
    let mut b = gut;
    b["daten"]["kern_fassung"] = json!(1);
    assert_eq!(bauschein_form(&b).map(|b| b.kern_fassung), Some(1));
}

#[test]
fn proof_form_in_the_request() {
    let mut f = fall("bestaetigen-mensch-geraet");
    f["handlung"]["anfrage"]["nonce"] = json!("0123456789ABCDEF0123456789abcdef");
    assert_eq!(code(&f), "anker.eingabe_ungueltig");
    f["handlung"]["anfrage"]["nonce"] = json!(1);
    assert_eq!(code(&f), "anker.eingabe_ungueltig");
    f["handlung"]["anfrage"]
        .as_object_mut()
        .expect("obj")
        .remove("nonce");
    assert_eq!(code(&f), "anker.eingabe_ungueltig");
    let mut f = fall("bestaetigen-mensch-geraet");
    f["handlung"]["anfrage"]["nachweis"] = json!(1);
    assert_eq!(code(&f), "anker.nachweis_ungueltig");
    f["handlung"]["anfrage"]["nachweis"] = json!({"klasse": "geraet", "geraet": 1});
    assert_eq!(code(&f), "anker.nachweis_ungueltig");
}

/// Section 5.3, steps 5 and 8 to 10, from both sides.
#[test]
fn proof_time_and_counter_limits() {
    let basis = fall("bestaetigen-mensch-geraet");
    let ausgestellt = 1_799_999_995_000_u64;
    for (jetzt, erwartet) in [
        (ausgestellt - 1, json!("anker.nachweis_ungueltig")),
        (ausgestellt, json!("anker.nachweis_zu_schnell")),
        (ausgestellt + 999, json!("anker.nachweis_zu_schnell")),
        (ausgestellt + 1000, Value::Null),
        (ausgestellt + 60_000, Value::Null),
        (ausgestellt + 60_001, json!("anker.nachweis_abgelaufen")),
    ] {
        let mut f = basis.clone();
        f["lage"]["jetzt_ms"] = json!(jetzt);
        assert_eq!(code(&f), erwartet, "{jetzt}");
    }
    for (gespeichert, ok) in [(7, true), (8, false), (9, false)] {
        let mut f = basis.clone();
        f["lage"]["zustand"]["geraete_zaehler"]["g-1"] = json!(gespeichert);
        assert_eq!(antwort(&f)["ok"], json!(ok), "{gespeichert}");
    }
    // a device without a stored counter starts at 0
    let mut f = basis.clone();
    f["lage"]["zustand"]["geraete_zaehler"] = json!({});
    assert_eq!(antwort(&f)["ok"], true);
    // UP without UV, UV without UP, neither
    for (up, uv) in [(true, false), (false, true), (false, false)] {
        let mut f = basis.clone();
        f["handlung"]["anfrage"]["nachweis"]["up"] = json!(up);
        f["handlung"]["anfrage"]["nachweis"]["uv"] = json!(uv);
        assert_eq!(code(&f), "anker.nachweis_ungueltig", "{up} {uv}");
    }
}

#[test]
fn a_valid_proof_uses_the_nonce_and_stores_the_counter() {
    let f = fall("bestaetigen-mensch-geraet");
    let mut p = Attrappe::neu(&f);
    let s = stamm::laden(&p).expect("root");
    let mut z: Dienst = serde_json::from_value(f["lage"]["zustand"].clone()).expect("state");
    let e = &f["handlung"]["anfrage"];
    let paket = dienst::Eingang::paket_kopieren(&mut p, "kern-42").expect("package");
    let person = nachweis::pruefe(
        &s,
        &mut z,
        &e["nachweis"],
        e["nonce"].as_str().expect("nonce"),
        "kern.bestaetigen",
        &paket,
        1_800_000_000_000,
        Krypto::Symbolisch.geraete(),
    )
    .expect("valid");
    assert_eq!(person, "ps_000000000000000000000000000000a1");
    assert_eq!(z.geraete_zaehler["g-1"], 8);
    assert!(
        z.nonces
            .iter()
            .any(|n| n == "0123456789abcdef0123456789abcdef")
    );
    assert!(
        !z.offene_nonces
            .iter()
            .any(|o| o.nonce == "0123456789abcdef0123456789abcdef")
    );
    assert_eq!(z.offene_nonces.len(), 2);
    // the same proof again is a used nonce (the counter is checked before: a new counter, same nonce)
    let mut n2 = e["nachweis"].clone();
    n2["zaehler"] = json!(9);
    let r = nachweis::pruefe(
        &s,
        &mut z,
        &n2,
        "0123456789abcdef0123456789abcdef",
        "kern.bestaetigen",
        &paket,
        1_800_000_000_000,
        Krypto::Symbolisch.geraete(),
    );
    assert_eq!(r, Err(Code::NachweisVerbraucht));
}

#[test]
fn webauthn_assertion_form() {
    let g = stamm::Geraet {
        person: "ps_x".into(),
        schluessel: schluessel("g-1").oeffentlich(),
    };
    let h = herausforderung("kern.zurueck", "b", "0123456789abcdef0123456789abcdef")
        .expect("challenge");
    let sym = json!({"klasse": "geraet", "geraet": "g-1", "von": "g-1", "up": true, "uv": false,
                     "zaehler": 0x0102_0304, "herausforderung_sha256": h,
                     "rp_id": "werkbank.localhost", "origin": "https://werkbank.localhost"});
    let echt = echt_nachweis(&sym);
    let pruefe = |n: &Value| WebAuthnEd25519.pruefe("g-1", &g, n.as_object().expect("obj"));
    let b = pruefe(&echt).expect("valid");
    assert_eq!((b.up, b.uv, b.zaehler), (true, false, 0x0102_0304));
    assert_eq!(b.herausforderung_sha256, h);
    let mut sym2 = sym.clone();
    sym2["up"] = json!(false);
    sym2["uv"] = json!(true);
    let b = pruefe(&echt_nachweis(&sym2)).expect("valid");
    assert_eq!((b.up, b.uv), (false, true));
    // another key, a missing or extra field, a field of the wrong type
    let mut fremd = sym.clone();
    fremd["von"] = json!("g-2");
    assert!(pruefe(&echt_nachweis(&fremd)).is_none());
    let mut extra = echt.clone();
    extra["x"] = json!(1);
    assert!(pruefe(&extra).is_none());
    let mut weniger = echt.clone();
    weniger.as_object_mut().expect("obj").remove("signatur");
    weniger["x"] = json!(1);
    assert!(pruefe(&weniger).is_none());
    let mut typ = echt.clone();
    typ["client_data_json"] = json!(1);
    assert!(pruefe(&typ).is_none());
    // authenticatorData shorter than 37 bytes, clientDataJSON of another type or with a short challenge, signed right
    let signiert_mit = |ad: Vec<u8>, cdj: Value| {
        let cdj = serde_json::to_vec(&cdj).expect("json");
        let mut m = ad.clone();
        m.extend(nachweis::aus_hex(&formate::kette::sha256_hex(&cdj)).expect("hex"));
        json!({"klasse": "geraet", "geraet": "g-1", "authenticator_data": STANDARD.encode(&ad),
               "client_data_json": STANDARD.encode(&cdj), "signatur": anker::signatur::Signierer::signiere(&schluessel("g-1"), &m)})
    };
    let c = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .encode(nachweis::aus_hex(&h).expect("hex"));
    assert!(
        pruefe(&signiert_mit(
            vec![5; 37],
            json!({"origin": "https://werkbank.localhost", "type": "webauthn.get", "challenge": c})
        ))
        .is_some()
    );
    assert!(
        pruefe(&signiert_mit(
            vec![5; 36],
            json!({"origin": "https://werkbank.localhost", "type": "webauthn.get", "challenge": c})
        ))
        .is_none()
    );
    assert!(
        pruefe(&signiert_mit(
            vec![5; 37],
            json!({"origin": "https://werkbank.localhost", "type": "webauthn.create", "challenge": c})
        ))
        .is_none()
    );
    assert!(
        pruefe(&signiert_mit(
            vec![5; 37],
            json!({"origin": "https://werkbank.localhost", "type": "webauthn.get", "challenge": "AAAA"})
        ))
        .is_none()
    );
    assert!(
        pruefe(&signiert_mit(
            vec![5; 37],
            json!({"origin": "https://werkbank.localhost", "type": "webauthn.get"})
        ))
        .is_none()
    );
    // clientDataJSON without an origin, or with a crossOrigin that is not a boolean
    assert!(
        pruefe(&signiert_mit(
            vec![5; 37],
            json!({"type": "webauthn.get", "challenge": c})
        ))
        .is_none()
    );
    assert!(
        pruefe(&signiert_mit(
            vec![5; 37],
            json!({"origin": "https://werkbank.localhost", "type": "webauthn.get", "challenge": c, "crossOrigin": "nein"})
        ))
        .is_none()
    );
}

fn ausroller_lauf(f: &Value) -> (ausroller::Ergebnis, Attrappe) {
    let mut p = Attrappe::neu(f);
    let z: Ausroller =
        serde_json::from_value(f["lage"]["zustand_ausroller"].clone()).expect("state");
    let e = ausroller::ausrollen(&mut p, Krypto::Symbolisch.signaturen(), &[], Some(&z));
    (e, p)
}

#[test]
fn rollout_limits_and_state() {
    let basis = fall("ausroller-ausrollen");
    let mut f = basis.clone();
    f["lage"]["schein"]["groesse"] = json!(65_536);
    assert_eq!(ausroller_lauf(&f).0.code, None);
    f["lage"]["schein"]["groesse"] = json!(65_537);
    assert_eq!(ausroller_lauf(&f).0.code, Some(Code::ScheinForm));
    let mut f = basis.clone();
    f["lage"].as_object_mut().expect("obj").remove("schein");
    let (e, _) = ausroller_lauf(&f);
    assert_eq!((e.code, e.schritt), (Some(Code::ScheinForm), Schritt::A3));
    let mut f = basis.clone();
    f["lage"]["schein"]["rechte"]["regulaer"] = json!(false);
    assert_eq!(ausroller_lauf(&f).0.code, Some(Code::ScheinForm));
    // the run ends ready at exactly ab_ms
    let mut f = basis.clone();
    let ab = f["lage"]["schein"]["inhalt"]["daten"]["ab_ms"].clone();
    f["lage"]["jetzt_ms"] = ab;
    assert_eq!(ausroller_lauf(&f).0.code, None);
    // the state after a rollout: running, predecessor, archive, used slip, one line with the fields of section 13
    let (e, p) = ausroller_lauf(&basis);
    assert_eq!(e.exit, 0);
    assert_eq!(
        e.zustand
            .as_ref()
            .expect("state")
            .archiv
            .iter()
            .map(|a| a.kern_fassung)
            .collect::<Vec<_>>(),
        [39, 40]
    );
    assert_eq!(
        e.zustand.as_ref().expect("state").verbraucht,
        ["as-1799999000000-1"]
    );
    assert_eq!(
        e.zustand.as_ref().expect("state").laufend.paket_sha256,
        basis["lage"]["schein"]["inhalt"]["daten"]["paket_sha256"]
            .as_str()
            .expect("sha")
    );
    let felder = e.zeilen[0].felder();
    assert_eq!(felder["aktion"], "ausrollen");
    assert_eq!(felder["kennung"], "as-1799999000000-1");
    assert_eq!(felder["kern_fassung"], 42);
    assert_eq!(
        felder["alt_paket_sha256"],
        basis["lage"]["zustand_ausroller"]["laufend"]["paket_sha256"]
    );
    assert_eq!(
        felder["paket_sha256"],
        basis["lage"]["schein"]["inhalt"]["daten"]["paket_sha256"]
    );
    let kopie = format!(
        "/var/lib/werkbank-ausrollen/pakete/{}",
        felder["paket_sha256"].as_str().expect("sha")
    );
    assert_eq!(p.aufrufe[0].argumente, ["--install".to_owned(), kopie]);
    assert_eq!(p.aufrufe[1].argumente, Vec::<String>::new());
    // a rejection names the slip once its data are read
    let mut f = basis.clone();
    f["lage"]["zustand_ausroller"]["verbraucht"] = json!(["as-1799999000000-1"]);
    let (e, _) = ausroller_lauf(&f);
    assert_eq!(e.zeilen[0].felder()["kennung"], "as-1799999000000-1");
    assert_eq!(
        e.zustand,
        Some(
            serde_json::from_value::<Ausroller>(f["lage"]["zustand_ausroller"].clone())
                .expect("state")
        )
    );
}

#[test]
fn red_check_installs_the_running_version_again() {
    let (e, p) = ausroller_lauf(&fall("ausroller-nachpruefung-rot"));
    assert_eq!(e.code, Some(Code::Nachpruefung));
    let alt = format!(
        "/var/lib/werkbank-ausrollen/pakete/{}",
        fall("ausroller-nachpruefung-rot")["lage"]["zustand_ausroller"]["laufend"]["paket_sha256"]
            .as_str()
            .expect("sha")
    );
    assert_eq!(p.aufrufe[2].argumente, ["--install".to_owned(), alt]);
}

#[test]
fn slip_form_in_the_rollout() {
    let basis = fall("ausroller-ausrollen");
    let brueche: [(&str, Value); 6] = [
        ("art", json!("bauschein")),
        ("fassung", json!(2)),
        ("aktion", json!("loeschen")),
        ("paket_sha256", json!("x")),
        ("kennung", json!(1)),
        ("ab_ms", json!(-1)),
    ];
    for (feld, wert) in brueche {
        let mut f = basis.clone();
        f["lage"]["schein"]["inhalt"]["daten"][feld] = wert;
        // keep the symbolic signature over the changed data valid: the form must refuse it
        let d = f["lage"]["schein"]["inhalt"]["daten"].clone();
        f["lage"]["schein"]["inhalt"]["signatur"]["ueber"] =
            json!(anker::json::sha_wert(&d).expect("sha"));
        assert_eq!(ausroller_lauf(&f).0.code, Some(Code::ScheinForm), "{feld}");
    }
    let mut f = basis.clone();
    f["lage"]["schein"]["inhalt"]["daten"]["extra"] = json!(1);
    let d = f["lage"]["schein"]["inhalt"]["daten"].clone();
    f["lage"]["schein"]["inhalt"]["signatur"]["ueber"] =
        json!(anker::json::sha_wert(&d).expect("sha"));
    assert_eq!(ausroller_lauf(&f).0.code, Some(Code::ScheinForm));
    // a build slip of another version than the slip
    let mut f = basis.clone();
    f["lage"]["schein"]["inhalt"]["daten"]["kern_fassung"] = json!(43);
    let d = f["lage"]["schein"]["inhalt"]["daten"].clone();
    f["lage"]["schein"]["inhalt"]["signatur"]["ueber"] =
        json!(anker::json::sha_wert(&d).expect("sha"));
    assert_eq!(ausroller_lauf(&f).0.code, Some(Code::PaketAbweichend));
}

#[test]
fn rollout_without_a_package_copy() {
    let mut f = fall("ausroller-ausrollen");
    f["lage"].as_object_mut().expect("obj").remove("paketkopie");
    assert_eq!(ausroller_lauf(&f).0.code, Some(Code::PaketAbweichend));
}

/// Root file fine, no rights measured for the key store.
struct NurStamm(Attrappe);
impl anker::rechte::Konten for NurStamm {
    fn art(&self, n: &str) -> anker::rechte::KontoArt {
        self.0.art(n)
    }
}
impl Ablage for NurStamm {
    fn system(&self) -> anker::orte::System {
        self.0.system
    }
    fn rechte(&self, pfad: &str) -> Option<anker::rechte::Rechte> {
        self.0
            .rechte(pfad)
            .filter(|_| pfad == anker::orte::stamm(self.0.system))
    }
    fn lies(&self, pfad: &str, g: usize) -> Option<Vec<u8>> {
        self.0.lies(pfad, g)
    }
}
impl start::Plattform for NurStamm {
    fn kernabbild_abschirmen(&mut self) -> bool {
        true
    }
    fn eigenes_konto(&self) -> String {
        "anker".into()
    }
    fn endpunkt_anlegen(&mut self) -> bool {
        true
    }
    fn modus(&self, pfad: &str) -> Option<u32> {
        start::Plattform::modus(&self.0, pfad)
    }
    fn eintraege(&self, ordner: &str) -> Option<Vec<start::Eintrag>> {
        start::Plattform::eintraege(&self.0, ordner)
    }
}

#[test]
fn start_and_root_file_without_measurement() {
    struct Ohne(Attrappe, bool);
    impl anker::rechte::Konten for Ohne {
        fn art(&self, n: &str) -> anker::rechte::KontoArt {
            self.0.art(n)
        }
    }
    impl Ablage for Ohne {
        fn system(&self) -> anker::orte::System {
            self.0.system
        }
        fn rechte(&self, pfad: &str) -> Option<anker::rechte::Rechte> {
            if self.1 {
                self.0
                    .rechte(pfad)
                    .filter(|_| pfad == anker::orte::stamm(self.0.system))
            } else {
                None
            }
        }
        fn lies(&self, pfad: &str, g: usize) -> Option<Vec<u8>> {
            if self.1 { None } else { self.0.lies(pfad, g) }
        }
    }
    impl start::Plattform for Ohne {
        fn kernabbild_abschirmen(&mut self) -> bool {
            true
        }
        fn eigenes_konto(&self) -> String {
            "anker".into()
        }
        fn endpunkt_anlegen(&mut self) -> bool {
            true
        }
        fn modus(&self, pfad: &str) -> Option<u32> {
            start::Plattform::modus(&self.0, pfad)
        }
        fn eintraege(&self, ordner: &str) -> Option<Vec<start::Eintrag>> {
            start::Plattform::eintraege(&self.0, ordner)
        }
    }
    let f = fall("start-bereit");
    assert_eq!(
        stamm::laden(&Ohne(Attrappe::neu(&f), false)),
        Err(Code::StammRechte)
    );
    assert_eq!(
        stamm::laden(&Ohne(Attrappe::neu(&f), true)),
        Err(Code::StammUngueltig)
    );
    assert_eq!(
        start::start(&mut NurStamm(Attrappe::neu(&f)), &[]).err(),
        Some(Code::SchluesselRechte)
    );
    assert!(start::start(&mut Attrappe::neu(&f), &[]).is_ok());
}

#[test]
fn chain_modes_and_entries_below_a_store() {
    let f = fall("start-bereit");
    let mit = |pfad: &[&str], wert: Value| {
        let mut g = f.clone();
        let mut ziel = &mut g["lage"]["rechte"];
        for teil in pfad {
            ziel = match teil.parse::<usize>() {
                Ok(i) => &mut ziel[i],
                Err(_) => &mut ziel[*teil],
            };
        }
        *ziel = wert;
        start::start(&mut Attrappe::neu(&g), &[]).err()
    };
    // the chain: folders 0700 or 0755, files 0600 or 0644, nothing else
    for (modus, code) in [
        ("0700", None),
        ("0755", None),
        ("0750", Some(Code::AblageRechte)),
        ("0777", Some(Code::AblageRechte)),
    ] {
        assert_eq!(mit(&["kette", "modus"], json!(modus)), code, "{modus}");
    }
    for (modus, code) in [
        ("0600", None),
        ("0644", None),
        ("0640", Some(Code::AblageRechte)),
        ("0666", Some(Code::AblageRechte)),
    ] {
        assert_eq!(
            mit(&["kette", "dateien", "0", "modus"], json!(modus)),
            code,
            "{modus}"
        );
    }
    // the ancestors of an entry are the store, checked before: an entry is judged by its own rights
    assert_eq!(
        mit(&["kette", "dateien", "0", "vorfahren"], json!("schreibbar")),
        None
    );
    assert_eq!(
        mit(
            &["zustand", "dateien", "0", "vorfahren"],
            json!("schreibbar")
        ),
        None
    );
    assert_eq!(
        mit(&["zustand", "vorfahren"], json!("schreibbar")),
        Some(Code::AblageRechte)
    );
}

#[test]
fn client_call_and_answers() {
    let one = |s: &str| vec![OsString::from(s)];
    assert_eq!(
        client::anfrage(&one(r#"{ "op" : "kern.stand" }"#)).as_deref(),
        Some(r#"{"op":"kern.stand"}"#)
    );
    assert_eq!(client::anfrage(&[]), None);
    assert_eq!(
        client::anfrage(&[OsString::from("{}"), OsString::from("{}")]),
        None
    );
    assert_eq!(client::anfrage(&one("[]")), None);
    assert_eq!(client::anfrage(&one("kein json")), None);
    let gross = format!(r#"{{"x":"{}"}}"#, "y".repeat(ZEILE_GRENZE - 8));
    assert_eq!(gross.len(), ZEILE_GRENZE);
    assert!(client::anfrage(&one(&gross)).is_some());
    let zu_gross = format!(r#"{{"x":"{}"}}"#, "y".repeat(ZEILE_GRENZE - 7));
    assert_eq!(client::anfrage(&one(&zu_gross)), None);

    let mut f = fall("client-ok");
    let erg = client::client(&mut Attrappe::neu(&f), &one(r#"{"op":"kern.stand"}"#));
    assert_eq!(
        erg.antwort.as_deref(),
        Some(r#"{"ergebnis":"bestaetigt","ok":true}"#)
    );
    let mut p = Attrappe::neu(&f);
    client::client(&mut p, &one(r#"{ "op":"kern.stand"}"#));
    assert_eq!(p.gelesen, [r#"{"op":"kern.stand"}"#]);
    f["handlung"]["antwort"] = json!({"ok": false});
    let erg = client::client(&mut Attrappe::neu(&f), &one("{}"));
    assert_eq!((erg.exit, erg.code.as_deref()), (1, Some("anker.intern")));
    f["handlung"]["antwort"] = json!("nein");
    let erg = client::client(&mut Attrappe::neu(&f), &one("{}"));
    assert_eq!((erg.exit, erg.code.as_deref()), (1, Some("anker.intern")));
    // a broken root file: the owner cannot be checked
    let mut f = fall("client-ok");
    f["lage"]["stamm"]["fassung"] = json!(2);
    let erg = client::client(&mut Attrappe::neu(&f), &one("{}"));
    assert_eq!(
        (erg.exit, erg.code.as_deref()),
        (69, Some("anker.dienst_unecht"))
    );
}

#[test]
fn client_without_answer() {
    struct Stumm(Attrappe, Option<Vec<u8>>);
    impl anker::rechte::Konten for Stumm {
        fn art(&self, n: &str) -> anker::rechte::KontoArt {
            self.0.art(n)
        }
    }
    impl Ablage for Stumm {
        fn system(&self) -> anker::orte::System {
            self.0.system
        }
        fn rechte(&self, pfad: &str) -> Option<anker::rechte::Rechte> {
            self.0.rechte(pfad)
        }
        fn lies(&self, pfad: &str, g: usize) -> Option<Vec<u8>> {
            self.0.lies(pfad, g)
        }
    }
    impl client::Plattform for Stumm {
        fn verbinden(&mut self) -> Option<String> {
            Some("anker".into())
        }
        fn senden(&mut self, _zeile: &str) -> Option<Vec<u8>> {
            self.1.clone()
        }
    }
    let f = fall("client-ok");
    for antwort in [None, Some(b"kein json".to_vec())] {
        let erg = client::client(
            &mut Stumm(Attrappe::neu(&f), antwort),
            &[OsString::from("{}")],
        );
        assert_eq!(
            (erg.exit, erg.code.as_deref()),
            (69, Some("anker.nicht_erreichbar"))
        );
    }
}

#[test]
fn check_command_call() {
    let f = fall("pruefbefehl-gebunden");
    let e = &f["lage"]["einrichtung"];
    let ein = anker::pruefbefehl::Einrichtung {
        hook_programm: gemeinsam::rechte(&e["hook_programm"]),
        regeldatei: gemeinsam::rechte(&e["regeldatei"]),
        hook_eintrag: gemeinsam::rechte(&e["hook_eintrag"]),
        harness_programm: gemeinsam::rechte(&e["harness_programm"]),
        hook_befehl: "/usr/lib/werkbank/werkbank-gate".into(),
        system: anker::orte::System::Linux,
        installationsordner: String::new(),
        konto: gemeinsam::kontolage(None, &f["lage"]["stamm"]),
    };
    for a in [
        vec![],
        vec![OsString::from("pruefe")],
        vec![OsString::from("pruefen"), OsString::from("x")],
    ] {
        let erg = anker::pruefbefehl::pruefen(&a, &ein, &gemeinsam::ModellKonten);
        assert_eq!((erg.exit, erg.codes), (64, vec![Code::Aufruf]));
    }
    // both findings at once, sorted by name
    let mut beide = ein.clone();
    beide.hook_befehl = "gate".into();
    beide.harness_programm.besitzer = "person".into();
    let erg = anker::pruefbefehl::pruefen(
        &[OsString::from("pruefen")],
        &beide,
        &gemeinsam::ModellKonten,
    );
    assert_eq!(
        (erg.exit, erg.codes),
        (1, vec![Code::HarnessUngebunden, Code::HookUngebunden])
    );
}

/// Stage 5 of the operations with a closed form of their own: a field of the wrong type is `anker.eingabe_ungueltig`,
/// before any later step (reason, package, permission) could name another code.
#[test]
fn field_types_of_confirm_way_back_and_abort() {
    let faelle: [(&str, &str, Value); 6] = [
        ("bestaetigen-orchestrator", "paket", json!(1)),
        ("bestaetigen-orchestrator", "begruendung", json!(1)),
        ("zurueck-orchestrator", "ziel_paket_sha256", json!("x")),
        ("zurueck-orchestrator", "ziel_paket_sha256", json!(1)),
        ("zurueck-orchestrator", "begruendung", json!(1)),
        ("abbrechen-orchestrator", "kennung", json!(1)),
    ];
    for (name, feld, wert) in faelle {
        let mut f = fall(name);
        f["handlung"]["anfrage"][feld] = wert;
        assert_eq!(code(&f), "anker.eingabe_ungueltig", "{name} {feld}");
    }
}
