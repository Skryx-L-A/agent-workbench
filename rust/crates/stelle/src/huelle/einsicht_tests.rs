//! The look in the shell (version 2, section 13): the lines of the month go with the answer `einsicht_erlaubt` only after the line
//! `protokoll.einsicht` is written (E2); a failed write gives no line of the month. Platform-free, on every system.

use std::sync::Arc;

use serde_json::Value;

use super::*;
use crate::{EinsichtRegeln, Einsichtregel, Personenspeicher, PrueferH1, Rollen, laden};

const LADEN: i64 = 1_795_179_540_000;
const ANNA: &str = "ps_00000000000000000000000000000e01";

struct Speicher;

impl Personenspeicher for Speicher {
    fn pseudonym(&self, kennung: &str, _jetzt_ms: i64) -> Option<String> {
        (kennung == "bm-anna").then(|| ANNA.to_owned())
    }
}

fn einstellungen() -> Vec<u8> {
    json!({
        "fassung": 1, "klassen": ["intern"], "routen": [{"schluessel": "lokal", "art": "lokal", "klasse": "intern"}],
        "kunden": [], "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []}
    })
    .to_string()
    .into_bytes()
}

/// A folder of the chain for one test, removed at the end.
struct Ordner(PathBuf);

impl Ordner {
    fn neu(name: &str) -> Self {
        let p = testordner::basis().join(format!("sein{}{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).expect("dir");
        Self(p)
    }

    fn stelle(&self, regel: Einsichtregel) -> Stelle {
        let rollen = Rollen::aus_wert(&json!({ANNA: ["einsicht"]})).expect("roles");
        let z = laden(&einstellungen(), LADEN, Box::new(PrueferH1::neu([1; 32])))
            .expect("load")
            .mit_personen(Arc::new(Speicher))
            .mit_rollen(rollen)
            .mit_einsicht(EinsichtRegeln {
                regel,
                ..EinsichtRegeln::default()
            });
        Stelle::neu(z, &self.0).expect("point")
    }
}

impl Drop for Ordner {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn anfrage(quelle: &str, nonce: u8, zweck: Option<&str>) -> Vorgang {
    let eingabe = json!({"monat": "2026-11", "nonce": format!("{nonce:032x}"), "quelle": quelle, "zweck": zweck});
    Vorgang::aus_name("einsicht.anfragen", eingabe).expect("op")
}

fn antwort(b: &[u8]) -> Value {
    serde_json::from_slice(b).expect("answer")
}

#[test]
fn die_zeilen_kommen_nach_der_zeile_der_einsicht() {
    let o = Ordner::neu("nach");
    let mut s = o.stelle(Einsichtregel::Rolle);
    // a line of the gateway in the same folder of the chain (contract 5: one file per source and month)
    std::fs::write(o.0.join("gateway-2026-11.jsonl"), "{\"a\":1}\n{\"b\":2}\n").expect("file");
    let a = antwort(&s.ereignis_als(
        Aufrufer::Konsole,
        anfrage("gateway", 1, None),
        Some("anna"),
        LADEN + 1,
    ));
    assert_eq!(a["ergebnis"], "einsicht_erlaubt");
    assert_eq!(a["zeilen"], json!(["{\"a\":1}", "{\"b\":2}"]));
    // the own source: the line of this look is already in the month it returns
    let a = antwort(&s.ereignis_als(
        Aufrufer::Konsole,
        anfrage("stelle", 2, None),
        Some("anna"),
        LADEN + 2,
    ));
    let zeilen = a["zeilen"].as_array().expect("lines");
    assert_eq!(zeilen.len(), 2);
    let letzte: Value =
        serde_json::from_str(zeilen[1].as_str().expect("text")).expect("line of the chain");
    assert_eq!(letzte["aktionsname"], "protokoll.einsicht");
    assert_eq!(letzte["quelle"], "stelle");
    assert_eq!(letzte["person"], ANNA);
    // the raw text of the file, byte for byte
    let datei = std::fs::read_to_string(o.0.join("stelle-2026-11.jsonl")).expect("file");
    let roh: Vec<&str> = datei.split_terminator('\n').collect();
    assert_eq!(a["zeilen"], json!(roh));
    // the account is in no answer and in no line of the chain
    let alles = format!("{a}{datei}");
    assert!(!alles.contains("anna") && !alles.contains("bm-"), "{alles}");
    // a month without a file gives no line
    let a = antwort(&s.ereignis_als(
        Aufrufer::Konsole,
        anfrage("halter", 3, None),
        Some("anna"),
        LADEN + 3,
    ));
    assert_eq!(a["zeilen"], json!([]));
}

#[test]
fn ein_gescheitertes_schreiben_gibt_keine_zeilen() {
    let o = Ordner::neu("bruch");
    std::fs::write(o.0.join("gateway-2026-11.jsonl"), "{\"geheim\":1}\n").expect("file");
    let mut s = o.stelle(Einsichtregel::Rolle);
    // a second writer appends behind the back of the point: its next append fails
    let mut zweite = o.stelle(Einsichtregel::Rolle);
    assert!(zweite.abweisung("pk.eingeschraenkt", LADEN + 1));
    let b = s.ereignis_als(
        Aufrufer::Konsole,
        anfrage("gateway", 1, None),
        Some("anna"),
        LADEN + 2,
    );
    let a = antwort(&b);
    assert_eq!(a["code"], "stelle.protokoll_fehler");
    assert!(a.get("zeilen").is_none());
    assert!(!String::from_utf8_lossy(&b).contains("geheim"));
}

#[test]
fn bestaetigt_und_antrag_offen_tragen_keine_zeilen() {
    let o = Ordner::neu("vier");
    std::fs::write(o.0.join("gateway-2026-11.jsonl"), "{\"geheim\":1}\n").expect("file");
    let mut s = o.stelle(Einsichtregel::RolleVierAugen);
    let b = s.ereignis_als(
        Aufrufer::Konsole,
        anfrage("gateway", 1, Some("vorfall")),
        Some("anna"),
        LADEN + 1,
    );
    let a = antwort(&b);
    assert_eq!(a["ergebnis"], "antrag_offen");
    assert!(a.get("zeilen").is_none());
    // the pick-up before a confirmation: refused, no line of the month
    let holen = Vorgang::aus_name("antrag.ergebnis", json!({"antrag": a["antrag"]})).expect("op");
    let b = s.ereignis_als(Aufrufer::Konsole, holen, Some("anna"), LADEN + 2);
    assert_eq!(antwort(&b)["code"], "stelle.antrag_nicht_bestaetigt");
    assert!(!String::from_utf8_lossy(&b).contains("geheim"));
}

#[test]
fn ein_monat_ueber_der_grenze_der_antwort_ist_ein_protokollfehler() {
    let o = Ordner::neu("gross");
    let zeile = format!("{{\"a\":\"{}\"}}\n", "x".repeat(65_536));
    std::fs::write(o.0.join("brain-2026-11.jsonl"), zeile.repeat(40)).expect("file");
    let mut s = o.stelle(Einsichtregel::Rolle);
    let b = s.ereignis_als(
        Aufrufer::Konsole,
        anfrage("brain", 1, None),
        Some("anna"),
        LADEN + 1,
    );
    assert_eq!(antwort(&b)["code"], "stelle.protokoll_fehler");
    // the line of the look stands in the chain all the same
    let datei = std::fs::read_to_string(o.0.join("stelle-2026-11.jsonl")).expect("file");
    assert!(datei.contains("\"protokoll.einsicht\""));
}
