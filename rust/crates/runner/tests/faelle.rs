//! The visible cases of the runner (`rust/spec/runner/faelle/`, contract `runner`, section 10) against the whole core: the
//! check, the start at the service, the line of the chain and the outcome that goes to the assignment point.

mod hilfe;

use std::fs;
use std::path::PathBuf;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::Value;
use vergabe::empfang::DienstAntwort;

use hilfe::{Umwelt, seed};
use runner::ablage::Geraeteschluessel;
use runner::ablauf::Runner;
use runner::zustand::{Bestand, Eintrag, Kopplung};

/// The number of case files that `bau-faelle.py` writes.
const ANZAHL: usize = 26;

fn ordner() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/runner/faelle")
}

fn text<'a>(v: &'a Value, s: &str) -> &'a str {
    v.get(s)
        .and_then(Value::as_str)
        .unwrap_or_else(|| panic!("text {s}"))
}

/// The runner and its fakes in the situation of the case.
fn aufbauen(lage: &Value) -> (Runner, Umwelt) {
    let k = lage.get("kopplung").expect("kopplung");
    let schluessel: [u8; 32] = STANDARD
        .decode(text(k, "server_schluessel"))
        .ok()
        .and_then(|b| b.try_into().ok())
        .expect("server_schluessel");
    let uhr = lage.get("uhr_ms").and_then(Value::as_i64).expect("uhr_ms");
    let mut bestand = Bestand::neu(Kopplung {
        person: text(k, "person").to_owned(),
        geraet: text(k, "geraet").to_owned(),
        server_schluessel: schluessel,
        folge: 0,
    });
    for g in lage
        .get("gesehen")
        .and_then(Value::as_array)
        .expect("gesehen")
    {
        bestand.vergaben.insert(
            g.as_str().expect("Kennung").to_owned(),
            Eintrag {
                ablauf_ms: uhr,
                start: Some("gestartet"),
                ende: Some("beendet"),
                sitzung: Some("s-9".into()),
                ..Eintrag::default()
            },
        );
    }
    let mut u = Umwelt::default();
    u.uhr.0.set(uhr);
    u.dienst.weg = text(lage, "dienst") != "verbunden";
    u.dienst.antwort = lage
        .get("dienst_antwort")
        .and_then(Value::as_object)
        .and_then(|a| {
            a.get("gestartet")
                .and_then(Value::as_str)
                .map(|s| DienstAntwort::Gestartet(s.to_owned()))
                .or_else(|| {
                    a.get("ablehnung")
                        .and_then(Value::as_str)
                        .map(|c| DienstAntwort::Ablehnung(c.to_owned()))
                })
        });
    let geraet = Geraeteschluessel::aus_seed(seed("geraet"));
    let mut r = Runner::neu(bestand, Box::new(geraet));
    if !u.dienst.weg {
        // The service answered with a list before the message came (section 3.2, step 4).
        r.liste(&mut u.welt(), &[]).expect("Liste");
    }
    (r, u)
}

fn ein_fall(fall: &Value) -> Result<(), String> {
    let name = text(fall, "fall");
    let (mut r, mut u) = aufbauen(fall.get("lage").expect("lage"));
    let e = fall.get("erwartet").expect("erwartet");
    r.nachricht(&mut u.welt(), text(fall, "nachricht").as_bytes())
        .map_err(|x| format!("{name}: Ende {x:?}"))?;
    r.ausgaenge_senden(&mut u.welt())
        .map_err(|x| format!("{name}: Ende beim Senden {x:?}"))?;

    // The start at the service: exactly the start structure of the assignment, or nothing.
    let starts: Vec<Value> = u
        .dienst
        .gestartet
        .iter()
        .cloned()
        .map(Value::Object)
        .collect();
    let soll_start: Vec<Value> = e
        .get("starten")
        .filter(|s| !s.is_null())
        .cloned()
        .into_iter()
        .collect();
    if starts != soll_start {
        return Err(format!("{name}: Start {starts:?}, erwartet {soll_start:?}"));
    }

    // The outcome at the assignment point.
    let ausgaenge = u.server.arten("ausgang");
    let ist: Vec<Value> = ausgaenge
        .iter()
        .map(|a| serde_json::json!({"ergebnis": a["ergebnis"], "code": a["code"], "sitzung": a["sitzung"]}))
        .collect();
    let soll: Vec<Value> = e
        .get("ausgang")
        .filter(|a| !a.is_null())
        .cloned()
        .into_iter()
        .collect();
    if ist != soll {
        return Err(format!("{name}: Ausgang {ist:?}, erwartet {soll:?}"));
    }
    if let Some(a) = ausgaenge.first()
        && a.get("geraet") != fall["lage"]["kopplung"].get("geraet")
    {
        return Err(format!("{name}: Ausgang mit fremdem Geraet"));
    }

    // The line of the chain carries the code of the case (null for a start).
    let zeile = u
        .kette
        .zeilen
        .last()
        .ok_or(format!("{name}: keine Zeile"))?;
    if zeile.get("code") != e.get("code")
        || zeile.get("aktionsname").and_then(Value::as_str) != Some("runner.vergabe")
    {
        return Err(format!("{name}: Zeile {zeile}"));
    }
    Ok(())
}

#[test]
fn every_visible_case_against_the_whole_core() {
    let mut namen: Vec<PathBuf> = fs::read_dir(ordner())
        .expect("faelle lesbar")
        .map(|d| d.expect("Eintrag").path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    namen.sort();
    assert_eq!(namen.len(), ANZAHL, "Zahl der Falldateien");
    let mut fehler = Vec::new();
    for p in &namen {
        let fall: Value =
            serde_json::from_slice(&fs::read(p).expect("Fall lesbar")).expect("Fall ist JSON");
        if let Err(f) = ein_fall(&fall) {
            fehler.push(f);
        }
    }
    assert!(fehler.is_empty(), "{fehler:#?}");
}

#[test]
fn the_device_of_the_cases_is_the_key_from_its_seed() {
    let fall: Value =
        serde_json::from_slice(&fs::read(ordner().join("ru-01.json")).expect("ru-01"))
            .expect("JSON");
    let geraet = Geraeteschluessel::aus_seed(seed("geraet"));
    assert_eq!(geraet.geraet(), text(&fall["lage"]["kopplung"], "geraet"));
}
