//! Mode 1 over the holder (contract 8, section 5.2, addendum of 18.12.2026): the request goes as `modell.aufruf` to a
//! stand-in of the holder, the model path holds no key, sends no key header and never opens a connection of its own; the
//! codes of the holder become the own codes of mode 1. Only the loopback socket of the stand-in, no network.
#![cfg(target_os = "linux")]

mod gemeinsam;

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use gemeinsam::{
    Antwort, Halterattrappe, MODELL, Skript, Wegwerf, ZEIT, anfrage, koerper, post, zeilen,
};
use modellweg::betriebsart::openai_lokal::Optionen;
use modellweg::dienst::{Dienst, Halterziel, Lage};
use modellweg::ziel::Ziel;
use serde_json::Value;

const GATEWAY: &str = "gateway.firma.beispiel.invalid";

/// `{"id":"a","usage":{"completion_tokens":4,"prompt_tokens":3}}` in base64.
const KOERPER_B64: &str =
    "eyJpZCI6ImEiLCJ1c2FnZSI6eyJjb21wbGV0aW9uX3Rva2VucyI6NCwicHJvbXB0X3Rva2VucyI6M319";

struct Aufbau {
    dienst: Arc<Dienst>,
    halter: Halterattrappe,
    skript: Skript,
    w: Wegwerf,
}

/// A service of mode 1 over the stand-in, which answers every request with `zeilen`. The way to the target of the model
/// path itself is a script that counts its connections; over the holder it must stay unused.
fn aufbau(name: &str, zeilen_des_halters: Vec<String>) -> Aufbau {
    let w = Wegwerf::neu(name);
    let halter = Halterattrappe::neu(&w, zeilen_des_halters);
    let skript = Skript::ok();
    let lage = Lage {
        art: Optionen {
            ziel: Ziel::lies(&format!("https://{GATEWAY}/v1")).expect("target"),
            modell: MODELL.to_owned(),
            schluessel_datei: None,
            halter_ziel: Some(GATEWAY.to_owned()),
        },
        sitzung: "s-1".to_owned(),
        route: "lokal-beispiel".to_owned(),
        protokoll: w.protokoll(),
        schluessel: None,
        halter: Some(Halterziel {
            pfad: halter.pfad(),
            eigene_uid: rustix::process::getuid().as_raw(),
            ziel: GATEWAY.to_owned(),
        }),
        probelauf: None,
        pfad_voll: false,
        schein: None,
    };
    let dienst = Arc::new(Dienst::neu(
        lage,
        Box::new(skript.clone()),
        Box::new(|| ZEIT),
    ));
    Aufbau {
        dienst,
        halter,
        skript,
        w,
    }
}

fn ende_mit(code: &str) -> Vec<String> {
    vec![format!(
        r#"{{"art":"ende","code":"{code}","fassung":1,"id":<ID>,"ok":false}}"#
    )]
}

fn eine_zeile(protokoll: &Path) -> Value {
    let z = zeilen(protokoll);
    assert_eq!(z.len(), 1, "{z:?}");
    z[0].clone()
}

/// The allowed request: one line `modell.aufruf` for the target of the holder, only `content-type` and `accept` as
/// headers, no key; the answer of the holder reaches the harness, and the line counts its tokens.
#[test]
fn the_request_goes_to_the_holder_without_a_key() {
    let a = aufbau(
        "halterweg-gut",
        vec![
            r#"{"art":"beginn","fassung":1,"id":<ID>,"kopf":{"content-type":"application/json"},"status":200}"#.to_owned(),
            format!(r#"{{"art":"teil","daten_b64":"{KOERPER_B64}","fassung":1,"id":<ID>}}"#),
            r#"{"art":"ende","fassung":1,"id":<ID>,"ok":true}"#.to_owned(),
        ],
    );
    let roh = anfrage(
        &a.dienst,
        &post(
            &koerper("hallo"),
            "Accept: application/json\r\nAuthorization: Bearer fremd\r\n",
        ),
    );
    let antwort = Antwort::lies(&roh);
    assert_eq!(antwort.status, 200);
    assert!(antwort.abgeschlossen);
    assert_eq!(
        antwort.koerper,
        br#"{"id":"a","usage":{"completion_tokens":4,"prompt_tokens":3}}"#
    );
    let empfangen = a.halter.empfangen();
    assert_eq!(empfangen.len(), 1, "{empfangen:?}");
    let v: Value = serde_json::from_str(&empfangen[0]).expect("line");
    assert_eq!(v["op"], "modell.aufruf");
    assert_eq!(v["ziel"], GATEWAY);
    assert_eq!(v["methode"], "POST");
    assert_eq!(v["pfad"], "/v1/chat/completions");
    assert_eq!(v["abfrage"], Value::Null);
    assert_eq!(
        v["kopf"],
        serde_json::json!({"accept": "application/json", "content-type": "application/json"})
    );
    // Counter-check: the header of the harness with a value never goes on, and no key leaves the model path.
    assert!(!empfangen[0].contains("fremd"));
    assert!(!empfangen[0].to_lowercase().contains("authorization"));
    assert_eq!(a.skript.verbunden.load(Ordering::SeqCst), 0);
    let z = eine_zeile(&a.w.protokoll());
    assert_eq!(z["ergebnis"], "weitergereicht");
    assert_eq!(z["status"], 200);
    assert_eq!(
        (z["token_ein"].as_u64(), z["token_aus"].as_u64()),
        (Some(3), Some(4))
    );
}

/// The codes of the holder before `beginn` become the own answers of mode 1 (section 5.2, "Codes im Betrieb"), each with
/// the result `ziel_fehler`; the compressed answer of mode 2 is no own code here.
#[test]
fn the_codes_of_the_holder_become_the_own_answers() {
    for (i, (halter_code, code, status, text)) in [
        (
            "halter.ziel_fehler",
            "mw.ziel_nicht_erreichbar",
            502,
            "Ziel nicht erreichbar",
        ),
        (
            "halter.ziel_tls_kette",
            "mw.ziel_tls",
            502,
            "TLS zum Ziel: Kette unbekannt",
        ),
        (
            "halter.ziel_tls_name",
            "mw.ziel_tls",
            502,
            "TLS zum Ziel: Hostname passt nicht",
        ),
        (
            "halter.kein_schluessel",
            "mw.halter_kein_schluessel",
            503,
            "kein Schluessel beim Halter",
        ),
        (
            "halter.ziel_komprimiert",
            "mw.halter_fehler",
            502,
            "Halter lehnte ab",
        ),
        (
            "halter.leck_gesperrt",
            "mw.halter_fehler",
            502,
            "Halter lehnte ab",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let a = aufbau(&format!("halterweg-code-{i}"), ende_mit(halter_code));
        let antwort = Antwort::lies(&anfrage(&a.dienst, &post(&koerper("x"), "")));
        assert_eq!(antwort.status, status, "{halter_code}");
        let k: Value = serde_json::from_slice(&antwort.koerper).expect("body");
        assert_eq!(k["error"]["code"], code, "{halter_code}");
        assert_eq!(k["error"]["message"], text, "{halter_code}");
        assert!(!String::from_utf8_lossy(&antwort.koerper).contains("halter."));
        let z = eine_zeile(&a.w.protokoll());
        assert_eq!(z["ergebnis"], "ziel_fehler", "{halter_code}");
        assert_eq!(z["grund"], code, "{halter_code}");
        assert_eq!(a.skript.verbunden.load(Ordering::SeqCst), 0);
    }
}

/// A refusal of a stage of mode 1 never reaches the holder (the stages run before the way out).
#[test]
fn a_refused_request_never_reaches_the_holder() {
    let a = aufbau("halterweg-stufe", ende_mit("halter.ziel_fehler"));
    let antwort = Antwort::lies(&anfrage(
        &a.dienst,
        &post(r#"{"model":"anderes","messages":[]}"#, ""),
    ));
    assert_eq!(antwort.status, 403);
    assert_eq!(a.halter.empfangen(), Vec::<String>::new());
    assert_eq!(
        eine_zeile(&a.w.protokoll())["grund"],
        "mw.modell_nicht_erlaubt"
    );
}

/// No holder at the endpoint: the request ends with `mw.halter_fehler`, never with a way of its own to the target.
#[test]
fn without_the_holder_no_way_of_its_own() {
    let a = aufbau("halterweg-weg", Vec::new());
    std::fs::remove_file(a.halter.pfad()).expect("remove the socket of the stand-in");
    let antwort = Antwort::lies(&anfrage(&a.dienst, &post(&koerper("x"), "")));
    assert_eq!(antwort.status, 502);
    assert_eq!(eine_zeile(&a.w.protokoll())["grund"], "mw.halter_fehler");
    assert_eq!(a.skript.verbunden.load(Ordering::SeqCst), 0);
}
