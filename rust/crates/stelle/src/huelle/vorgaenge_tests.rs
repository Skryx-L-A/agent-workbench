//! The access of the maker and the change of a duty in the shell (version 2, sections 4.1 and 4.5): every line of these
//! operations, the refusals included, passes the check of the chain (contract 5, sections 6.8 and 6.18) and is written. So a
//! refusal answers with its own code, never with `stelle.protokoll_fehler`. Platform-free, on every system.

use formate::kette::{NULL_HASH, pruefe, sha256_hex};
use serde_json::Value;

use super::*;
use crate::{HerstellerRegeln, Herstellerfall, PrueferH1, Regeldatei, Rollen, laden, nachweis_h1};

const LADEN: i64 = 1_795_179_540_000;
const K: [u8; 32] = [1; 32];
const ANNA: &str = "ps_00000000000000000000000000000b01";
const BERT: &str = "ps_00000000000000000000000000000b02";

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
        let p = testordner::basis().join(format!("svor{}{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).expect("dir");
        Self(p)
    }

    /// The point as the product starts it: no rules of the maker, no rule file.
    fn vorgabe(&self) -> Stelle {
        Stelle::neu(Self::zustand(), &self.0).expect("point")
    }

    /// The point with a limited access of the maker for admins and a rule file.
    fn mit_regeln(&self) -> Stelle {
        let regeln = HerstellerRegeln {
            fall: Herstellerfall::Befristet,
            ..HerstellerRegeln::default()
        };
        let datei = json!({"mcp": {"brain": {"freigabe": true}}, "stelle": {"vier_augen": false}});
        let datei = Regeldatei::lesen(datei.to_string().as_bytes(), None).expect("rule file");
        let z = Self::zustand().mit_hersteller(regeln).mit_regeldatei(datei);
        Stelle::neu(z, &self.0).expect("point")
    }

    fn zustand() -> Zustand {
        let rollen = Rollen::aus_wert(&json!({ANNA: ["admin"], BERT: ["admin"]})).expect("roles");
        laden(&einstellungen(), LADEN, Box::new(PrueferH1::neu(K)))
            .expect("load")
            .mit_rollen(rollen)
    }

    /// Checks the whole chain of the folder and returns its lines.
    fn kette(&self) -> Vec<Value> {
        let mut dateien: Vec<PathBuf> = std::fs::read_dir(&self.0)
            .expect("folder")
            .map(|e| e.expect("entry").path())
            .filter(|p| p.extension().is_some_and(|x| x == "jsonl"))
            .collect();
        dateien.sort();
        let p = pruefe(&dateien, NULL_HASH, None);
        assert!(p.ok(), "{:?}", p.bruch);
        dateien
            .iter()
            .flat_map(|d| {
                std::fs::read_to_string(d)
                    .expect("file")
                    .lines()
                    .map(|z| serde_json::from_str(z).expect("JSON"))
                    .collect::<Vec<Value>>()
            })
            .collect()
    }
}

impl Drop for Ordner {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn nachweis(person: &str, herausforderung: &Value) -> String {
    nachweis_h1(
        &K,
        person,
        kanonisch(herausforderung).expect("jcs").as_bytes(),
    )
}

fn gewaehren(person: &str, frist_ms: &Value, nonce: u8) -> Vorgang {
    let nonce = format!("{nonce:032x}");
    let h = json!({"art": "hersteller.gewaehren", "frist_ms": frist_ms, "nonce": nonce});
    let eingabe = json!({"frist_ms": frist_ms, "nachweis": nachweis(person, &h), "nonce": nonce});
    Vorgang::aus_name("hersteller.gewaehren", eingabe).expect("op")
}

fn beenden(person: &str, zugang: &str) -> Vorgang {
    let h = json!({"art": "hersteller.beenden", "zugang": zugang});
    let eingabe = json!({"nachweis": nachweis(person, &h), "zugang": zugang});
    Vorgang::aus_name("hersteller.beenden", eingabe).expect("op")
}

fn zugriff(zugang: &str) -> Vorgang {
    Vorgang::aus_name("hersteller.zugriff", json!({"zugang": zugang})).expect("op")
}

fn aendern(person: &str, pflicht: &str, wert: bool, nonce: u8) -> Vorgang {
    let nonce = format!("{nonce:032x}");
    let h = json!({"art": "pflicht.aendern", "nonce": nonce, "pflicht": pflicht, "wert": wert});
    let eingabe =
        json!({"nachweis": nachweis(person, &h), "nonce": nonce, "pflicht": pflicht, "wert": wert});
    Vorgang::aus_name("pflicht.aendern", eingabe).expect("op")
}

fn bestaetigen(person: &str, antrag: &str, inhalt: &Value) -> Vorgang {
    let inhalt_sha = sha256_hex(kanonisch(inhalt).expect("jcs").as_bytes());
    let h = json!({"antrag": antrag, "art": "antrag.bestaetigen", "inhalt_sha256": inhalt_sha});
    let eingabe = json!({"antrag": antrag, "nachweis": nachweis(person, &h)});
    Vorgang::aus_name("antrag.bestaetigen", eingabe).expect("op")
}

fn antwort(b: &[u8]) -> Value {
    serde_json::from_slice(b).expect("answer")
}

fn arten(zeilen: &[Value]) -> Vec<String> {
    zeilen
        .iter()
        .map(|z| z["aktionsname"].as_str().expect("kind").to_owned())
        .collect()
}

/// The default of the product: every refusal of the four operations is written with its own code.
#[test]
fn ohne_regeln_steht_jede_ablehnung_mit_ihrem_code_in_der_kette() {
    let o = Ordner::neu("vorgabe");
    let mut s = o.vorgabe();
    let zugang = format!("hz-{LADEN}-1");
    let faelle = [
        (
            Aufrufer::Mensch,
            gewaehren(ANNA, &json!(60_000), 1),
            "stelle.hersteller_aus",
        ),
        (
            Aufrufer::Mensch,
            aendern(ANNA, "vier_augen", false, 2),
            "stelle.pflicht_unbekannt",
        ),
        (
            Aufrufer::Hersteller,
            zugriff(&zugang),
            "stelle.zugang_unbekannt",
        ),
        (
            Aufrufer::Mensch,
            beenden(ANNA, &zugang),
            "stelle.zugang_unbekannt",
        ),
    ];
    for (n, (aufrufer, vorgang, code)) in faelle.into_iter().enumerate() {
        let a = antwort(&s.ereignis(
            aufrufer,
            vorgang,
            LADEN + 1000 * i64::try_from(n).expect("n"),
        ));
        assert_eq!(a["code"], code, "{n}");
    }
    let zeilen = o.kette();
    assert_eq!(zeilen.len(), 4);
    for (z, (vorgang, anfrage)) in zeilen.iter().zip([
        ("hersteller.gewaehren", Value::Null),
        ("pflicht.aendern", Value::Null),
        ("hersteller.zugriff", json!(zugang)),
        ("hersteller.beenden", json!(zugang)),
    ]) {
        assert_eq!(z["aktionsname"], "vorgang.abgelehnt");
        assert_eq!(z["vorgang"], vorgang);
        assert_eq!(z["anfrage"], anfrage);
    }
}

/// With rules: grant, request, run-out, the duties tightened and loosened by two persons, and the refusals in between. Every
/// line stands in the chain, and the chain checks whole.
#[test]
fn mit_regeln_steht_jeder_schritt_in_der_kette() {
    let o = Ordner::neu("regeln");
    let mut s = o.mit_regeln();
    let zugang = format!("hz-{LADEN}-1");
    let antrag = format!("an-{LADEN}-1");
    let inhalt =
        json!({"antragsteller": ANNA, "art": "pflicht", "pflicht": "vier_augen", "wert": false});
    let schritte = [
        (
            Aufrufer::Mensch,
            gewaehren(ANNA, &json!(0), 1),
            "stelle.frist_ungueltig",
        ),
        (
            Aufrufer::Mensch,
            gewaehren(ANNA, &json!(60_000), 2),
            "gewaehrt",
        ),
        (Aufrufer::Hersteller, zugriff(&zugang), "erlaubt"),
        (
            Aufrufer::Mensch,
            aendern(ANNA, "vier_augen", true, 3),
            "geaendert",
        ),
        (
            Aufrufer::Mensch,
            aendern(ANNA, "vier_augen", false, 4),
            "antrag_offen",
        ),
        (
            Aufrufer::Mensch,
            bestaetigen(ANNA, &antrag, &inhalt),
            "stelle.selbe_person",
        ),
        (
            Aufrufer::Mensch,
            bestaetigen(BERT, &antrag, &inhalt),
            "geaendert",
        ),
        (
            Aufrufer::Mensch,
            aendern(ANNA, "fehlt", true, 5),
            "stelle.pflicht_unbekannt",
        ),
    ];
    for (n, (aufrufer, vorgang, soll)) in schritte.into_iter().enumerate() {
        let a = antwort(&s.ereignis(
            aufrufer,
            vorgang,
            LADEN + 1000 + i64::try_from(n).expect("n"),
        ));
        let ist = a["code"].as_str().or_else(|| a["ergebnis"].as_str());
        assert_eq!(ist, Some(soll), "{n}: {a}");
    }
    // after the deadline: the run-out comes first, then the refused request
    let a = antwort(&s.ereignis(Aufrufer::Hersteller, zugriff(&zugang), LADEN + 70_000));
    assert_eq!(a["code"], "stelle.zugang_abgelaufen");
    // a second access, then its end by a person
    let a = antwort(&s.ereignis(
        Aufrufer::Mensch,
        gewaehren(BERT, &json!(60_000), 6),
        LADEN + 71_000,
    ));
    assert_eq!(a["ergebnis"], "gewaehrt");
    let zweiter = format!("hz-{LADEN}-2");
    let a = antwort(&s.ereignis(Aufrufer::Mensch, beenden(ANNA, &zweiter), LADEN + 72_000));
    assert_eq!(a["ergebnis"], "beendet");
    let a = antwort(&s.ereignis(Aufrufer::Hersteller, zugriff(&zweiter), LADEN + 73_000));
    assert_eq!(a["code"], "stelle.zugang_beendet");
    let zeilen = o.kette();
    assert_eq!(
        arten(&zeilen),
        [
            "vorgang.abgelehnt",
            "hersteller.zugang",
            "hersteller.zugriff",
            "regel.geaendert",
            "pflicht.aenderung",
            "vorgang.abgelehnt",
            "regel.geaendert",
            "vorgang.abgelehnt",
            "hersteller.zugang",
            "vorgang.abgelehnt",
            "hersteller.zugang",
            "hersteller.zugang",
            "vorgang.abgelehnt",
        ]
    );
    assert_eq!(zeilen[6]["handelnd"], ANNA);
    assert_eq!(zeilen[6]["zweiter"], BERT);
    assert_eq!(zeilen[8]["ergebnis"], "abgelaufen");
    assert_eq!(zeilen[8]["person"], Value::Null);
    assert_eq!(zeilen[11]["ergebnis"], "beendet");
    assert_eq!(zeilen[11]["person"], ANNA);
}
