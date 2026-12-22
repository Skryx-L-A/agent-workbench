//! Writes the files a setup lays before the anchor starts (setup is cut 3), for a throwaway machine: root file, key of the
//! service, first state of service and rollout, and the requests of the cases. The keys come from fixed seeds; the files
//! are for tests only and never for a real machine.
//!
//! Call: `welt <folder> <orchestrator account> <service account> <package 41> <package 42> <package 43>`. The running
//! version is 41; 42 and 43 are the packages to confirm.

use std::path::Path;
use std::process::ExitCode;

use anker::signatur::{Ed25519Signierer, unterschreiben};
use anker::zustand::{Ausroller, Dienst, Kurzstand, Stand};
use base64::Engine;
use serde_json::{Map, Value, json};

const QUELLE: &str = "12563345c1b77295454eb52fdd89282c215cf4fc";
const TEILE: &str = "da69ca9ef0fa6bb0fe560f7b12c99b6675a2e4deb269f79153ce43434abea520";

fn bauschein(signierer: &Ed25519Signierer, fassung: u64, paket: &str) -> Option<Value> {
    let mut d = Map::new();
    for (k, v) in [
        ("art", json!("bauschein")),
        ("fassung", json!(1)),
        ("quelle", json!(QUELLE)),
        ("zweig", json!("main")),
        ("plattform", json!("linux")),
        ("kern_fassung", json!(fassung)),
        ("paket_sha256", json!(paket)),
        ("anker_teile_sha256", json!(TEILE)),
    ] {
        d.insert(k.to_owned(), v);
    }
    unterschreiben(d, signierer)
}

fn schreiben(ordner: &Path, name: &str, wert: &Value) -> Option<()> {
    let text = anker::json::kanon(wert)?;
    std::fs::write(ordner.join(name), text + "\n").ok()
}

fn welt(a: &[String]) -> Option<()> {
    let [ordner, orchestrator, dienst, p41, p42, p43] = a else {
        return None;
    };
    let ordner = Path::new(ordner);
    let sha = |p: &str| {
        std::fs::read(p)
            .ok()
            .map(|b| formate::kette::sha256_hex(&b))
    };
    let (s41, s42, s43) = (sha(p41)?, sha(p42)?, sha(p43)?);
    let bau = Ed25519Signierer::aus_seed("bau-1", [7; 32]);
    let anker = Ed25519Signierer::aus_seed("anker-1", [9; 32]);
    let b64 = |b: &[u8]| base64::engine::general_purpose::STANDARD.encode(b);
    let stamm = json!({
        "fassung": 1, "plattform": "linux", "hauptzweig": "main", "anker_konto": dienst,
        "orchestrator_konto": orchestrator, "orchestrator_bestaetigt": true,
        "orchestrator_arten": ["werkzeug.befehl"], "freigabe_arten": ["werkzeug.befehl"],
        "schluessel": {"bau": {"bau-1": b64(&bau.oeffentlich())}, "anker": {"anker-1": b64(&anker.oeffentlich())}},
        "geraete": {}, "gesperrt": [], "wartefrist_ms": 0, "schein_frist_ms": 900_000,
        "rp_id": "werkbank.localhost", "origin": "https://werkbank.localhost"
    });
    schreiben(ordner, "stamm.json", &stamm)?;
    schreiben(
        ordner,
        "schluessel.json",
        &json!({"kid": "anker-1", "seed": b64(&[9; 32])}),
    )?;
    let laufend = Stand {
        paket_sha256: s41.clone(),
        kern_fassung: 41,
        anker_teile_sha256: TEILE.to_owned(),
        bauschein: bauschein(&bau, 41, &s41)?,
    };
    let d = Dienst {
        hoechste_fassung: 41,
        laufend,
        vorgaenger: None,
        archiv: Vec::new(),
        nonces: Vec::new(),
        geraete_zaehler: std::collections::BTreeMap::new(),
        freigaben: Vec::new(),
        schein_zaehler: 0,
        scheine: Vec::new(),
        abbrueche: Vec::new(),
        nonce_zaehler: 0,
        offene_nonces: Vec::new(),
        bestaetigt_teile: None,
        ausrollen_letzte: None,
    };
    schreiben(ordner, "dienst.json", &serde_json::to_value(&d).ok()?)?;
    let r = Ausroller {
        hoechste_fassung: 41,
        laufend: Kurzstand {
            paket_sha256: s41,
            kern_fassung: 41,
        },
        vorgaenger: None,
        archiv: Vec::new(),
        verbraucht: Vec::new(),
    };
    schreiben(ordner, "ausroller.json", &serde_json::to_value(&r).ok()?)?;
    for (n, s) in [(42, s42), (43, s43)] {
        let anfrage = json!({"op": "kern.bestaetigen", "paket": format!("kern-{n}.deb"),
                             "bauschein": bauschein(&bau, n, &s)?, "begruendung": "Fall der Wegwerf-VM"});
        schreiben(ordner, &format!("bestaetigen-{n}.json"), &anfrage)?;
    }
    Some(())
}

fn main() -> ExitCode {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if welt(&a).is_some() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}
