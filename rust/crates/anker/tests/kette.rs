//! The whole chain with real Ed25519 keys (test values of low entropy): the service confirms a build slip, signs the
//! rollout slip, and the rollout takes exactly that slip; the way back and an abort go the same way. Also the table of
//! operations with one more row (the place of a later verdict operation) and the limit of requests per caller.
#![allow(
    clippy::many_single_char_names,
    reason = "short names for case, state, platform and request, the same in every test of this file"
)]

mod gemeinsam;

use anker::ausroller;
use anker::dienst::{self, Lauf, Peer, Umgebung, VORGAENGE, Vorgang};
use anker::json::kanon;
use anker::mengen::Mengenbegrenzung;
use anker::signatur::Ed25519;
use anker::stamm;
use anker::zustand::{Ausroller, Dienst};
use gemeinsam::{Attrappe, Krypto, schluessel, uebersetzt, vertrag};
use serde_json::{Map, Value, json};

fn fall(name: &str) -> Value {
    let p = vertrag().join("faelle").join(format!("{name}.json"));
    let f: Value = serde_json::from_str(&std::fs::read_to_string(p).expect("case")).expect("json");
    uebersetzt(&f, Krypto::Echt)
}

fn orchestrator() -> Peer {
    Peer {
        konto: Some("orchestrator".into()),
        eingeschlossen: false,
    }
}

/// One request through the service of the case `f` at `jetzt`.
fn anfrage(f: &Value, z: &mut Dienst, jetzt: u64, e: &Value) -> dienst::Ergebnis {
    let mut p = Attrappe::neu(f);
    let s = stamm::laden(&p).expect("root");
    let signierer = schluessel("anker-1");
    let mut u = Umgebung {
        stamm: &s,
        jetzt_ms: jetzt,
        laden_ms: 1,
        signaturen: &Ed25519,
        geraete: Krypto::Echt.geraete(),
        signierer: &signierer,
        eingang: &mut p,
        stand_belegt: true,
    };
    dienst::bearbeite(
        &mut u,
        z,
        &orchestrator(),
        kanon(e).expect("canonical").as_bytes(),
    )
}

/// The rollout of the case `f` with the slip `schein` at `jetzt`.
fn ausrollen(f: &Value, schein: &Value, jetzt: u64, z: &Ausroller) -> ausroller::Ergebnis {
    let mut f = f.clone();
    f["lage"]["schein"]["inhalt"].clone_from(schein);
    f["lage"]["jetzt_ms"] = json!(jetzt);
    let mut p = Attrappe::neu(&f);
    ausroller::ausrollen(&mut p, &Ed25519, &[], Some(z))
}

#[test]
fn confirmed_slip_rolls_out_once() {
    let f = fall("bestaetigen-orchestrator");
    let mut z: Dienst = serde_json::from_value(f["lage"]["zustand"].clone()).expect("state");
    let jetzt = 1_800_000_000_000;
    let e = anfrage(&f, &mut z, jetzt, &f["handlung"]["anfrage"]);
    assert_eq!(e.antwort["ok"], true, "{}", e.antwort);
    let schein = e.ausrollschein.expect("slip");
    let za: Ausroller =
        serde_json::from_value(f["lage"]["zustand_ausroller"].clone()).expect("state");
    let r = ausrollen(&f, &schein, jetzt, &za);
    assert_eq!((r.exit, r.code), (0, None));
    assert_eq!(r.zustand.as_ref().expect("state").laufend.kern_fassung, 42);
    assert_eq!(
        r.zustand
            .as_ref()
            .expect("state")
            .vorgaenger
            .as_ref()
            .map(|v| v.kern_fassung),
        Some(41)
    );
    // the same slip a second time is used
    let r2 = ausrollen(&f, &schein, jetzt, r.zustand.as_ref().expect("state"));
    assert_eq!(r2.code, Some(anker::codes::Code::ScheinVerbraucht));
    // a slip signed by another key of the same id does not count
    let mut fremd = schein.clone();
    let d = fremd["daten"].clone();
    fremd["signatur"] = anker::signatur::Signierer::signiere(
        &anker::signatur::Ed25519Signierer::aus_seed("anker-1", [9; 32]),
        kanon(&d).expect("canonical").as_bytes(),
    );
    assert_eq!(
        ausrollen(&f, &fremd, jetzt, &za).code,
        Some(anker::codes::Code::Signatur)
    );
    // after the slip's time it is expired
    assert_eq!(
        ausrollen(&f, &schein, jetzt + 900_000, &za).code,
        Some(anker::codes::Code::ScheinAbgelaufen)
    );
}

#[test]
fn way_back_goes_to_the_predecessor_once() {
    let f = fall("zurueck-orchestrator");
    let mut z: Dienst = serde_json::from_value(f["lage"]["zustand"].clone()).expect("state");
    let jetzt = 1_800_000_000_000;
    let e = anfrage(&f, &mut z, jetzt, &f["handlung"]["anfrage"]);
    assert_eq!(e.antwort["ok"], true, "{}", e.antwort);
    let schein = e.ausrollschein.expect("slip");
    assert_eq!(schein["daten"]["aktion"], "zurueck");
    let za: Ausroller =
        serde_json::from_value(f["lage"]["zustand_ausroller"].clone()).expect("state");
    let mut p = Attrappe::neu(&f);
    p.lage["schein"]["inhalt"].clone_from(&schein);
    let r = {
        let mut k = Kopie(
            &mut p,
            schein["daten"]["paket_sha256"]
                .as_str()
                .expect("sha")
                .to_owned(),
        );
        ausroller::ausrollen(&mut k, &Ed25519, &[], Some(&za))
    };
    assert_eq!((r.exit, r.code), (0, None), "{:?}", r.zeilen);
    assert_eq!(r.zustand.as_ref().expect("state").laufend.kern_fassung, 40);
    assert_eq!(r.zustand.as_ref().expect("state").vorgaenger, None);
    assert_eq!(r.zustand.as_ref().expect("state").hoechste_fassung, 41);
}

/// The cases hold no content of the predecessor's package: this stand-in copies the package the slip names.
struct Kopie<'a>(&'a mut Attrappe, String);

impl anker::rechte::Konten for Kopie<'_> {
    fn art(&self, n: &str) -> anker::rechte::KontoArt {
        anker::rechte::Konten::art(&*self.0, n)
    }
}
impl stamm::Ablage for Kopie<'_> {
    fn system(&self) -> anker::orte::System {
        self.0.system
    }
    fn rechte(&self, pfad: &str) -> Option<anker::rechte::Rechte> {
        stamm::Ablage::rechte(&*self.0, pfad)
    }
    fn lies(&self, pfad: &str, g: usize) -> Option<Vec<u8>> {
        stamm::Ablage::lies(&*self.0, pfad, g)
    }
}
impl ausroller::Plattform for Kopie<'_> {
    fn jetzt_ms(&self) -> u64 {
        ausroller::Plattform::jetzt_ms(&*self.0)
    }
    fn schein_oeffnen(&mut self) -> Option<ausroller::ScheinDatei> {
        ausroller::Plattform::schein_oeffnen(&mut *self.0)
    }
    fn abgebrochen(&self, k: &str) -> bool {
        ausroller::Plattform::abgebrochen(&*self.0, k)
    }
    fn paket_kopieren(&mut self, _sha: &str) -> Option<String> {
        Some(self.1.clone())
    }
    fn kopie_pfad(&self, sha: &str) -> String {
        ausroller::Plattform::kopie_pfad(&*self.0, sha)
    }
    fn starte(&mut self, a: &ausroller::Aufruf) -> i32 {
        ausroller::Plattform::starte(&mut *self.0, a)
    }
}

#[test]
fn an_aborted_slip_does_not_roll_out() {
    let mut f = fall("bestaetigen-orchestrator");
    f["lage"]["stamm"]["wartefrist_ms"] = json!(900_000);
    let mut z: Dienst = serde_json::from_value(f["lage"]["zustand"].clone()).expect("state");
    let jetzt = 1_800_000_000_000;
    let e = anfrage(&f, &mut z, jetzt, &f["handlung"]["anfrage"]);
    let schein = e.ausrollschein.expect("slip");
    let kennung = e.antwort["kennung"].clone();
    let za: Ausroller =
        serde_json::from_value(f["lage"]["zustand_ausroller"].clone()).expect("state");
    assert_eq!(
        ausrollen(&f, &schein, jetzt + 899_999, &za).code,
        Some(anker::codes::Code::Wartet)
    );
    let a = anfrage(
        &f,
        &mut z,
        jetzt + 1,
        &json!({"op": "kern.abbrechen", "kennung": kennung}),
    );
    assert_eq!(a.antwort["ergebnis"], "abgebrochen");
    let mut f2 = f.clone();
    f2["lage"]["abbrueche"] = json!(z.abbrueche);
    assert_eq!(
        ausrollen(&f2, &schein, jetzt + 900_000, &za).code,
        Some(anker::codes::Code::Abgebrochen)
    );
}

#[allow(
    clippy::unnecessary_wraps,
    reason = "every row of the table of operations has the same signature"
)]
fn urteil(lauf: &mut Lauf<'_, '_>, e: &Map<String, Value>) -> Result<Value, anker::codes::Code> {
    let _ = lauf;
    Ok(json!({"ok": true, "ergebnis": "urteil", "art": e.get("art"), "index": 0}))
}

fn form_urteil(e: &Map<String, Value>) -> bool {
    e.get("text").and_then(Value::as_str).is_some()
}

/// A further operation is one more row; stages 1 to 5 apply to it unchanged.
#[test]
fn one_more_operation_without_rebuilding() {
    let mut tabelle: Vec<Vorgang> = VORGAENGE.into_iter().collect();
    tabelle.push(Vorgang {
        name: "tor.urteil",
        pflicht: &["art", "text"],
        frei: &[],
        form: form_urteil,
        ausfuehren: urteil,
        kette: false,
    });
    let f = fall("stand");
    let mut z: Dienst = serde_json::from_value(f["lage"]["zustand"].clone()).expect("state");
    let mut p = Attrappe::neu(&f);
    let s = stamm::laden(&p).expect("root");
    let signierer = schluessel("anker-1");
    let mut u = Umgebung {
        stamm: &s,
        jetzt_ms: 1,
        laden_ms: 1,
        signaturen: &Ed25519,
        geraete: Krypto::Echt.geraete(),
        signierer: &signierer,
        eingang: &mut p,
        stand_belegt: true,
    };
    let mut grenze = Mengenbegrenzung::neu(2, 60_000);
    let mut frage = |zeile: &str, peer: &Peer, jetzt: u64| -> Value {
        let konto = peer.konto.clone().unwrap_or_default();
        if !grenze.zulassen(&konto, jetzt) {
            return json!({"ok": false, "code": "zu_viele"});
        }
        dienst::bearbeite_mit(&tabelle, &mut u, &mut z, peer, zeile.as_bytes()).antwort
    };
    let ok = frage(
        r#"{"art":"export","op":"tor.urteil","text":"x"}"#,
        &orchestrator(),
        1,
    );
    assert_eq!(ok["ergebnis"], "urteil");
    let ohne_text = frage(r#"{"art":"export","op":"tor.urteil"}"#, &orchestrator(), 2);
    assert_eq!(ohne_text["code"], "anker.eingabe_ungueltig");
    assert_eq!(
        frage(r#"{"op":"kern.stand"}"#, &orchestrator(), 3)["code"],
        "zu_viele"
    );
    let eingeschlossen = Peer {
        konto: Some("person".into()),
        eingeschlossen: true,
    };
    assert_eq!(
        frage(
            r#"{"art":"export","op":"tor.urteil","text":"x"}"#,
            &eingeschlossen,
            3
        )["code"],
        "anker.peer"
    );
}
