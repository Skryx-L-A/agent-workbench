//! The cases of the watch in operation (contract `kosten-auswertung`, section 15.8): `faelle/betrieb-*.json`, run step by
//! step against the pure core [`kosten::kern::betrieb::Wachkern`].

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use kosten::kern::aufruf::Monat;
use kosten::kern::betrieb::Wachkern;
use kosten::kern::{Budget, Einstellung, Ziel};
use serde_json::Value;

/// Every case of the watch; a new file `betrieb-*.json` must be named here, so none is skipped.
const DATEIEN: [&str; 15] = [
    "betrieb-aus",
    "betrieb-bruch",
    "betrieb-doppelt-gelesen",
    "betrieb-einheit",
    "betrieb-fenster",
    "betrieb-genau-grenze",
    "betrieb-kunde",
    "betrieb-lesefehler",
    "betrieb-monatswechsel",
    "betrieb-neustart",
    "betrieb-ohne-preise",
    "betrieb-stand-unvollstaendig",
    "betrieb-waehrung",
    "betrieb-warnung-einmal",
    "betrieb-zeile-form",
];

fn ordner() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/kosten-auswertung/faelle")
}

fn lade(name: &str) -> Value {
    let text = fs::read_to_string(ordner().join(format!("{name}.json"))).expect("Falldatei lesbar");
    serde_json::from_str(&text).expect("Falldatei ist JSON")
}

fn text(v: &Value) -> String {
    v.as_str().expect("Text").to_owned()
}

fn monat(v: &Value) -> Monat {
    Monat::lesen(v.as_str().expect("Monat als Text")).expect("Monat")
}

/// The setting of a case (contract section 12), or the code of the loader in `vorgabe_fehler`.
fn einstellung(e: &Value) -> Result<Einstellung, String> {
    if let Some(code) = e.get("vorgabe_fehler") {
        return Err(text(code));
    }
    let budgets = e["budgets"]
        .as_array()
        .expect("budgets")
        .iter()
        .map(|b| Budget {
            ziel: match (b.get("projekt"), b.get("kunde")) {
                (Some(p), None) => Ziel::Projekt(text(p)),
                (None, Some(k)) => Ziel::Kunde(text(k)),
                _ => panic!("Budget mit genau einem Ziel"),
            },
            grenze: b["grenze"].as_u64().expect("grenze"),
        })
        .collect();
    let kunden: BTreeMap<String, String> = e["kunden"]
        .as_object()
        .expect("kunden")
        .iter()
        .map(|(p, k)| (p.clone(), text(k)))
        .collect();
    Ok(Einstellung {
        an: e["an"].as_bool().expect("an"),
        budgets,
        kunden,
        waehrung: e["waehrung"].as_str().map(str::to_owned),
        einheit: e["einheit"]
            .as_u64()
            .map(|x| u32::try_from(x).expect("einheit")),
    })
}

/// Runs one step against the core.
fn schritt(kern: &mut Wachkern, s: &Value) {
    if let Some(zeilen) = s.get("zeilen") {
        for z in zeilen.as_array().expect("zeilen") {
            let kette = z.get("kette").map_or_else(String::new, text);
            kern.zeile(
                &kette,
                &text(&z["datei"]),
                z["zeile"].as_u64().expect("zeile"),
                &z["wert"],
            );
        }
    } else if let Some(f) = s.get("fenster") {
        kern.fenster(monat(&f["von"]), monat(&f["bis"]));
    } else if let Some(fehler) = s.get("lesefehler") {
        kern.gelesen(!fehler.as_bool().expect("lesefehler"));
    } else if let Some(b) = s.get("bruch") {
        kern.bruch(&text(&b["datei"]), &text(&b["grund"]), b["zeile"].as_u64());
    } else {
        panic!("unbekannter Schritt {s}");
    }
}

#[test]
fn ordner_hat_genau_die_genannten_faelle_des_betriebs() {
    let mut namen: Vec<String> = fs::read_dir(ordner())
        .expect("Ordner der Faelle")
        .map(|e| e.expect("Eintrag").file_name().into_string().expect("Name"))
        .filter(|n| n.starts_with("betrieb-"))
        .collect();
    namen.sort();
    let soll: Vec<String> = DATEIEN.iter().map(|n| format!("{n}.json")).collect();
    assert_eq!(namen, soll);
}

#[test]
fn alle_faelle_des_betriebs() {
    let mut schritte_gelaufen = 0;
    for name in DATEIEN {
        let fall = lade(name);
        let f = &fall["fenster"];
        let mut kern = Wachkern::neu(
            einstellung(&fall["einstellung"]),
            monat(&f["von"]),
            monat(&f["bis"]),
        );
        let schritte = fall["schritte"].as_array().expect("schritte");
        let erwartet = fall["erwartet_je_schritt"]
            .as_array()
            .expect("erwartet_je_schritt");
        assert_eq!(schritte.len(), erwartet.len(), "{name}");
        for (i, (s, soll)) in schritte.iter().zip(erwartet).enumerate() {
            schritt(&mut kern, s);
            let ist = kern.meldung().unwrap_or(Value::Null);
            assert_eq!(&ist, soll, "{name}, Schritt {}", i + 1);
            schritte_gelaufen += 1;
        }
    }
    assert_eq!(schritte_gelaufen, 35);
}

/// A restart: the core fed once with every line of a case that has only lines gives the message of its last step
/// (section 15.4).
#[test]
fn nachrechnen_gibt_dieselbe_meldung() {
    for name in DATEIEN {
        let fall = lade(name);
        let schritte = fall["schritte"].as_array().expect("schritte");
        if !schritte.iter().all(|s| s.get("zeilen").is_some()) {
            continue;
        }
        let f = &fall["fenster"];
        let mut kern = Wachkern::neu(
            einstellung(&fall["einstellung"]),
            monat(&f["von"]),
            monat(&f["bis"]),
        );
        let alle: Vec<Value> = schritte
            .iter()
            .flat_map(|s| s["zeilen"].as_array().expect("zeilen").clone())
            .collect();
        schritt(&mut kern, &serde_json::json!({"zeilen": alle}));
        let letzte = fall["erwartet_je_schritt"]
            .as_array()
            .and_then(|e| e.last())
            .expect("eine Erwartung");
        assert_eq!(&kern.meldung().unwrap_or(Value::Null), letzte, "{name}");
    }
}
