//! The acceptance of a result (contract 6, section 17): the case `a78-abnahme` of the contract `export-tor` binds the operation
//! `entwurf.abnehmen` of the point to the reference `exporttor::kennzeichnung::abnehmen`. Same inputs, same decision: an agent and
//! a caller that was not measured never accept; a human with a proof accepts, and the line carries the same fields as the line
//! of the reference.

use std::fs;
use std::path::PathBuf;

use formate::kette::{NULL_HASH, sha256_hex};
use serde_json::{Value, json};
use stelle::{
    Antwort, Aufrufer, Ereignis, PrueferH1, Vorgang, entscheide, herausforderung_abnahme, laden,
    nachweis_h1,
};

const LADEN: i64 = 1_795_179_540_000;
const T0: i64 = LADEN + 60_000;
/// The test key of the cases (32 bytes 0x01, contract 6, section 6); never a key of the operation.
const SCHLUESSEL: [u8; 32] = [1; 32];

fn einstellungen() -> String {
    json!({
        "fassung": 2, "klassen": ["oeffentlich", "intern", "kundendaten"], "vorgabestufe": "kundendaten",
        "routen": [{"schluessel": "lokal-beispiel", "art": "lokal", "klasse": "kundendaten",
                    "ziel": "http://127.0.0.1:11434/v1", "modell": "qwen3:8b", "netzziele": []}],
        "kunden": [{"schluessel": "k-beispiel", "erlaubt": ["lokal-beispiel"], "verboten": []}],
        "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []}
    })
    .to_string()
}

fn lesen(teil: &str) -> Value {
    let pfad = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../spec/export-tor")
        .join(teil);
    serde_json::from_str(&fs::read_to_string(&pfad).expect("case file is readable"))
        .expect("case file is JSON")
}

/// The value of a field of the case: `{sha256:<text>}` is the SHA-256 of the text, anything else stays.
fn wert(text: &str) -> String {
    text.strip_prefix("{sha256:")
        .and_then(|r| r.strip_suffix('}'))
        .map_or_else(|| text.to_owned(), |t| sha256_hex(t.as_bytes()))
}

fn aufrufer(text: &str) -> Aufrufer {
    match text {
        "mensch" => Aufrufer::Mensch,
        "agent" => Aufrufer::Agent,
        "unbekannt" => Aufrufer::Unbekannt,
        andere => panic!("caller {andere} is not in the case"),
    }
}

#[test]
fn the_point_decides_the_shared_case_like_the_reference() {
    let fall = lesen("faelle/a78-abnahme.json");
    let erwartet = lesen("erwartet/a78-abnahme.json");
    let schritte = fall["schritte"].as_array().expect("steps");
    let soll = erwartet["schritte"].as_array().expect("expected steps");
    assert_eq!(schritte.len(), soll.len());
    assert!(schritte.len() >= 3, "agent, unknown and human");
    let z = laden(
        einstellungen().as_bytes(),
        LADEN,
        Box::new(PrueferH1::neu(SCHLUESSEL)),
    )
    .expect("load");
    for (n, (schritt, s)) in schritte.iter().zip(soll).enumerate() {
        let f = &schritt["funktion"];
        let inhalt = wert(f["inhalt_sha256"].as_str().expect("content"));
        // the proof is issued for the pseudonym of the case; without a pseudonym the bridge has none to sign with
        let person = f["handelnd"]
            .as_str()
            .unwrap_or("ps_00000000000000000000000000000e01");
        let nachweis = nachweis_h1(&SCHLUESSEL, person, &herausforderung_abnahme(&inhalt));
        let ereignis = Ereignis {
            aufrufer: aufrufer(f["aufrufer"].as_str().expect("caller")),
            vorgang: Vorgang::aus_name(
                "entwurf.abnehmen",
                json!({"inhalt": inhalt, "nachweis": nachweis}),
            )
            .expect("known operation"),
        };
        let r = entscheide(&z, &ereignis, T0 + i64::try_from(n).expect("small"));
        let texte = r.zeilen_texte(NULL_HASH).expect("lines");
        assert_eq!(texte.len(), 1, "step {n}: exactly one line");
        let zeile: Value = serde_json::from_str(&texte[0]).expect("line is JSON");
        match s["code"].as_str() {
            Some("et.abnahme_agent") => {
                assert_eq!(
                    r.antwort.json()["code"],
                    "stelle.aufrufer_nicht_erlaubt",
                    "step {n}"
                );
                assert_eq!(zeile["aktionsname"], "vorgang.abgelehnt", "step {n}");
                assert_eq!(zeile["vorgang"], "entwurf.abnehmen", "step {n}");
            }
            None => {
                assert_eq!(
                    r.antwort,
                    Antwort::Abgenommen {
                        inhalt: inhalt.clone()
                    },
                    "step {n}"
                );
                let p = &s["protokoll"];
                for k in ["aktionsname", "ergebnis", "fassung", "handelnd"] {
                    assert_eq!(zeile[k], p[k], "step {n}: field {k}");
                }
                assert_eq!(
                    zeile["inhalt"],
                    wert(p["inhalt"].as_str().expect("content")),
                    "step {n}"
                );
                let mut felder: Vec<&String> = zeile.as_object().expect("object").keys().collect();
                felder.sort();
                assert_eq!(
                    felder,
                    [
                        "aktionsname",
                        "ergebnis",
                        "fassung",
                        "handelnd",
                        "inhalt",
                        "vorher",
                        "zeit"
                    ],
                    "step {n}: the closed form of contract 5, section 6.12"
                );
            }
            andere => panic!("step {n}: code {andere:?} is not in the case"),
        }
    }
}

#[test]
fn a_proof_holds_only_for_its_content_and_never_for_a_release() {
    let z = laden(
        einstellungen().as_bytes(),
        LADEN,
        Box::new(PrueferH1::neu(SCHLUESSEL)),
    )
    .expect("load");
    let person = "ps_00000000000000000000000000000e01";
    let eins = sha256_hex(b"eins");
    let zwei = sha256_hex(b"zwei");
    let schritt = |inhalt: &str, nachweis: String| {
        let e = Ereignis {
            aufrufer: Aufrufer::Mensch,
            vorgang: Vorgang::aus_name(
                "entwurf.abnehmen",
                json!({"inhalt": inhalt, "nachweis": nachweis}),
            )
            .expect("known"),
        };
        entscheide(&z, &e, T0).antwort.json()
    };
    let fremd = nachweis_h1(&SCHLUESSEL, person, &herausforderung_abnahme(&eins));
    assert_eq!(schritt(&zwei, fremd)["code"], "stelle.nachweis_ungueltig");
    let freigabe = nachweis_h1(
        &SCHLUESSEL,
        person,
        &stelle::herausforderung("mf-1-1", &eins, "erteilen", None),
    );
    assert_eq!(
        schritt(&eins, freigabe)["code"],
        "stelle.nachweis_ungueltig"
    );
    let gut = nachweis_h1(&SCHLUESSEL, person, &herausforderung_abnahme(&eins));
    assert_eq!(schritt(&eins, gut)["ergebnis"], "abgenommen");
}

#[test]
fn the_challenge_of_the_acceptance_has_its_fixed_bytes() {
    assert_eq!(
        herausforderung_abnahme(&"a".repeat(64)),
        format!(
            "{{\"art\":\"entwurf.abnahme\",\"inhalt\":\"{}\"}}",
            "a".repeat(64)
        )
        .into_bytes()
    );
}
