//! The look into the chain (version 2, section 4.6): the core replays every visible case `einsicht-*` of version 2 and compares
//! answer and lines byte for byte; then the kind `konsole` (addendum 18.12.2026).
//!
//! The settings of a case lose the block `stelle` and the lists `zweite_person`, which the settings file of this build does not
//! read: the rule, the purposes and the deadline of the block go to the core as the settings of the company (regelebenen
//! 15.1.4), the roles of `einstellungen.rollen` as the roles of the company file. The whole settings text is the rule file of
//! the duties (version 2, section 4.5), so a step `pflicht.aendern` plays as in the model; every line stays byte for byte.
#![allow(
    clippy::many_single_char_names,
    reason = "case, state, step and time are short names in the replay helpers"
)]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use serde_json::{Map, Value, json};

use crate::einsicht::{EinsichtRegeln, Einsichtregel, Rollen};
use crate::{
    Aufrufer, Ereignis, Personenspeicher, PrueferH1, Regeldatei, Vorgang, Zustand, entscheide,
    entscheide_als, entscheide_mit_als, laden, nachweis_h1,
};

const FAELLE: [&str; 7] = [
    "einsicht-abholen",
    "einsicht-antrag-verfaellt",
    "einsicht-mit-rolle",
    "einsicht-niemand",
    "einsicht-vier-augen-nur-schreiben",
    "einsicht-vier-augen",
    "einsicht-vorgabe-rolle-vier-augen",
];

fn fall(name: &str) -> Value {
    let pfad = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../spec/stelle/fassung2/faelle")
        .join(format!("{name}.json"));
    serde_json::from_str(&std::fs::read_to_string(pfad).expect("case")).expect("JSON")
}

fn schluessel(hex: &str) -> [u8; 32] {
    let mut k = [0u8; 32];
    for (i, b) in k.iter_mut().enumerate() {
        *b = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).expect("hex");
    }
    k
}

/// The settings of a look from the block `stelle` of a case, with the defaults of the contract for a missing field.
fn regeln(stelle: Option<&Value>) -> EinsichtRegeln {
    let mut r = EinsichtRegeln::default();
    let Some(s) = stelle else {
        return r;
    };
    if let Some(regel) = s["einsicht"]["regel"].as_str() {
        r.regel = Einsichtregel::aus_text(regel).expect("rule");
    }
    if let Some(zwecke) = s["einsicht"]["zwecke"].as_array() {
        r.zwecke = zwecke
            .iter()
            .map(|z| z.as_str().expect("purpose").to_owned())
            .collect();
    }
    if let Some(frist) = s["antrag_frist_ms"].as_i64() {
        r.antrag_frist_ms = frist;
    }
    r
}

/// The state of the case: its settings without what this build does not read, its roles, its rules of a look, its rule file.
fn geladen(f: &Value) -> Zustand {
    let text = f["einstellungen"]["text"].as_str().expect("text");
    let mut e: Map<String, Value> = serde_json::from_str(text).expect("JSON");
    let stelle = e.remove("stelle");
    for server in e["mcp"].as_object_mut().expect("mcp").values_mut() {
        server
            .as_object_mut()
            .expect("server")
            .remove("zweite_person");
    }
    let k = schluessel(f["pruefer"]["schluessel_hex"].as_str().expect("key"));
    laden(
        Value::Object(e).to_string().as_bytes(),
        f["laden_ms"].as_i64().expect("laden_ms"),
        Box::new(PrueferH1::neu(k)),
    )
    .expect("load")
    .mit_rollen(Rollen::aus_wert(&f["einstellungen"]["rollen"]).expect("roles"))
    .mit_einsicht(regeln(stelle.as_ref()))
    .mit_regeldatei(Regeldatei::lesen(text.as_bytes(), None).expect("rule file"))
}

fn aufrufer(text: &str) -> Aufrufer {
    match text {
        "kern" => Aufrufer::Kern,
        "hub" => Aufrufer::Hub,
        "mensch" => Aufrufer::Mensch,
        "brain" => Aufrufer::Brain,
        "brain_mensch" => Aufrufer::BrainMensch,
        "hersteller" => Aufrufer::Hersteller,
        "agent" => Aufrufer::Agent,
        "takt" => Aufrufer::Takt,
        andere => panic!("kind {andere}"),
    }
}

/// Replays a case and returns the number of steps played.
fn nachspielen(name: &str) -> usize {
    let f = fall(name);
    let mut z = geladen(&f);
    let mut gespielt = 0;
    for (i, s) in f["schritte"].as_array().expect("steps").iter().enumerate() {
        let vorgang = s["vorgang"].as_str().expect("op");
        let erwartet = &s["erwartet"];
        let ereignis = Ereignis {
            aufrufer: aufrufer(s["aufrufer"].as_str().expect("kind")),
            vorgang: Vorgang::aus_name(vorgang, s["eingabe"].clone()).expect("op"),
        };
        let r = entscheide(&z, &ereignis, s["jetzt_ms"].as_i64().expect("time"));
        assert_eq!(r.antwort.json(), erwartet["antwort"], "{name} step {i}");
        let soll: Vec<&str> = erwartet["zeilen"]
            .as_array()
            .expect("lines")
            .iter()
            .map(|z| z["text"].as_str().expect("text"))
            .collect();
        if soll.is_empty() {
            assert!(r.zeilen.is_empty(), "{name} step {i}: no line expected");
        } else {
            let erste: Value = serde_json::from_str(soll[0]).expect("JSON");
            let texte = r
                .zeilen_texte(erste["vorher"].as_str().expect("vorher"))
                .expect("lines");
            assert_eq!(texte, soll, "{name} step {i}");
        }
        z = r.zustand;
        gespielt += 1;
    }
    // the end state: every request of a look and of a duty with its state
    let ende: BTreeMap<String, String> = z
        .antraege()
        .into_iter()
        .map(|(k, v)| (k, v.text().to_owned()))
        .collect();
    let soll: BTreeMap<String, String> = f["ende"]["antraege"]
        .as_object()
        .expect("requests")
        .iter()
        .map(|(k, v)| (k.clone(), v.as_str().expect("state").to_owned()))
        .collect();
    assert_eq!(ende, soll, "{name} end");
    assert_eq!(z.sitzungen(), ["s-1"], "{name} end");
    gespielt
}

#[test]
fn alle_faelle_der_einsicht_wie_fassung_2() {
    let mut zahl = BTreeMap::new();
    for name in FAELLE {
        zahl.insert(name, nachspielen(name));
    }
    assert_eq!(zahl["einsicht-abholen"], 17);
    assert_eq!(zahl["einsicht-antrag-verfaellt"], 3);
    assert_eq!(zahl["einsicht-mit-rolle"], 14);
    assert_eq!(zahl["einsicht-niemand"], 4);
    assert_eq!(zahl["einsicht-vier-augen-nur-schreiben"], 2);
    assert_eq!(zahl["einsicht-vier-augen"], 11);
    assert_eq!(zahl["einsicht-vorgabe-rolle-vier-augen"], 5);
}

/// Every visible case `einsicht-*` of the folder is in [`FAELLE`]: a new case cannot stay unplayed.
#[test]
fn kein_fall_der_einsicht_fehlt() {
    let ordner =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/stelle/fassung2/faelle");
    let mut namen: Vec<String> = std::fs::read_dir(ordner)
        .expect("folder")
        .filter_map(|e| {
            let n = e.ok()?.file_name().into_string().ok()?;
            n.strip_suffix(".json")
                .filter(|s| s.starts_with("einsicht-"))
                .map(str::to_owned)
        })
        .collect();
    namen.sort();
    let mut bekannt: Vec<&str> = FAELLE.to_vec();
    bekannt.sort_unstable();
    assert_eq!(namen, bekannt);
}

// ---- the kind `konsole` (addendum 18.12.2026) --------------------------------------------------------------------------------

const K: [u8; 32] = [7; 32];
const LADEN: i64 = 1_795_179_540_000;
const ANNA: &str = "ps_00000000000000000000000000000e01";
const BERT: &str = "ps_00000000000000000000000000000e02";
const CARL: &str = "ps_00000000000000000000000000000c01";

/// The store of contract 9 as the core sees it: the accounts `anna`, `bert` and `carl` under the prefix `bm-`.
struct Speicher;

impl Personenspeicher for Speicher {
    fn pseudonym(&self, kennung: &str, _jetzt_ms: i64) -> Option<String> {
        match kennung {
            "bm-anna" => Some(ANNA.to_owned()),
            "bm-bert" => Some(BERT.to_owned()),
            "bm-carl" => Some(CARL.to_owned()),
            "bm-kaputt" => Some("kein-pseudonym".to_owned()),
            _ => None,
        }
    }
}

const EINSTELLUNGEN: &str = r#"{"fassung":1,"klassen":["intern"],"routen":[{"schluessel":"lokal","art":"lokal","klasse":"intern"}],"kunden":[],"kundendaten_an_cloud":{"vorgabe":"nie","freigaben":[]}}"#;

fn zustand(regel: Einsichtregel) -> Zustand {
    let rollen =
        Rollen::aus_wert(&json!({ANNA: ["einsicht"], BERT: ["einsicht"], CARL: ["admin"]}))
            .expect("roles");
    laden(EINSTELLUNGEN.as_bytes(), LADEN, Box::new(PrueferH1::neu(K)))
        .expect("load")
        .mit_personen(Arc::new(Speicher))
        .mit_rollen(rollen)
        .mit_einsicht(EinsichtRegeln {
            regel,
            ..EinsichtRegeln::default()
        })
}

fn ereignis(aufrufer: Aufrufer, vorgang: &str, eingabe: Value) -> Ereignis {
    Ereignis {
        aufrufer,
        vorgang: Vorgang::aus_name(vorgang, eingabe).expect("op"),
    }
}

fn anfrage(nonce: u8, zweck: Option<&str>) -> Value {
    json!({"monat": "2026-11", "nonce": format!("{nonce:032x}"), "quelle": "gateway", "zweck": zweck})
}

/// The answer and every line of a result as one text, to search for an account name.
fn alles(r: &crate::Ergebnis) -> String {
    let mut t = r.antwort.json().to_string();
    for z in r.zeilen_texte(&"0".repeat(64)).expect("lines") {
        t.push_str(&z);
    }
    t
}

#[test]
fn konsole_mit_rolle_sieht_ein_und_die_kette_nennt_nur_das_pseudonym() {
    let z = zustand(Einsichtregel::Rolle);
    let e = ereignis(Aufrufer::Konsole, "einsicht.anfragen", anfrage(1, None));
    let r = entscheide_als(&z, &e, Some("anna"), LADEN + 1000);
    assert_eq!(
        r.antwort.json(),
        json!({"ok": true, "ergebnis": "einsicht_erlaubt", "antrag": null, "monat": "2026-11", "quelle": "gateway"})
    );
    let texte = r.zeilen_texte(&"0".repeat(64)).expect("lines");
    assert_eq!(texte.len(), 1);
    let zeile: Value = serde_json::from_str(&texte[0]).expect("JSON");
    assert_eq!(zeile["aktionsname"], "protokoll.einsicht");
    assert_eq!(zeile["person"], ANNA);
    assert_eq!(zeile["ergebnis"], "erlaubt");
    // the account name keys the store only: it is in no line and no answer (condition of the orchestrator, 18.12.2026)
    let t = alles(&r);
    assert!(!t.contains("anna"), "{t}");
    assert!(!t.contains("bm-"), "{t}");
}

#[test]
fn konsole_ohne_rolle_wird_abgelehnt_auch_als_admin() {
    let z = zustand(Einsichtregel::Rolle);
    let e = ereignis(Aufrufer::Konsole, "einsicht.anfragen", anfrage(1, None));
    let r = entscheide_als(&z, &e, Some("carl"), LADEN + 1000);
    assert_eq!(r.antwort.json()["code"], "stelle.rolle_fehlt");
    let zeile: Value =
        serde_json::from_str(&r.zeilen_texte(&"0".repeat(64)).expect("lines")[0]).expect("JSON");
    assert_eq!(zeile["aktionsname"], "vorgang.abgelehnt");
    assert_eq!(zeile["aufrufer"], "konsole");
    assert!(!alles(&r).contains("carl"));
    // an account the store does not know, no account, a value of the store without the form of a pseudonym, no store
    for konto in [
        Some("dora"),
        None,
        Some("kaputt"),
        Some("Gross"),
        Some(&"a".repeat(62)[..]),
    ] {
        let r = entscheide_als(&z, &e, konto, LADEN + 1000);
        assert_eq!(
            r.antwort.json()["code"],
            "stelle.person_fehler",
            "{konto:?}"
        );
    }
    let ohne = laden(EINSTELLUNGEN.as_bytes(), LADEN, Box::new(PrueferH1::neu(K)))
        .expect("load")
        .mit_einsicht(EinsichtRegeln {
            regel: Einsichtregel::Rolle,
            ..EinsichtRegeln::default()
        });
    let r = entscheide_als(&ohne, &e, Some("anna"), LADEN + 1000);
    assert_eq!(r.antwort.json()["code"], "stelle.person_fehler");
}

#[test]
fn konsole_mit_vier_augen_stellt_einen_antrag_und_holt_ihn_ab() {
    let z = zustand(Einsichtregel::RolleVierAugen);
    // without a purpose: refused; with one of the list: a request, no line
    let ohne = ereignis(Aufrufer::Konsole, "einsicht.anfragen", anfrage(1, None));
    let r = entscheide_als(&z, &ohne, Some("anna"), LADEN + 1000);
    assert_eq!(r.antwort.json()["code"], "stelle.zweck_ungueltig");
    let z = r.zustand;
    let e = ereignis(
        Aufrufer::Konsole,
        "einsicht.anfragen",
        anfrage(2, Some("vorfall")),
    );
    let r = entscheide_als(&z, &e, Some("anna"), LADEN + 2000);
    let antrag = format!("an-{LADEN}-1");
    assert_eq!(
        r.antwort.json(),
        json!({"ok": true, "ergebnis": "antrag_offen", "antrag": antrag, "frist_bis_ms": LADEN + 602_000})
    );
    assert_eq!(r.zeilen, vec![]);
    let z = r.zustand;
    // the console neither sees the list nor confirms: that is the bridge of a second person
    for (vorgang, eingabe) in [
        ("antrag.offene", json!({})),
        (
            "antrag.bestaetigen",
            json!({"antrag": antrag, "nachweis": "h1:x"}),
        ),
        ("mcp.offene", json!({})),
        (
            "entwurf.abnehmen",
            json!({"inhalt": "0".repeat(64), "nachweis": "h1:x"}),
        ),
    ] {
        let r = entscheide_als(
            &z,
            &ereignis(Aufrufer::Konsole, vorgang, eingabe),
            Some("anna"),
            LADEN + 2500,
        );
        assert_eq!(
            r.antwort.json()["code"],
            "stelle.aufrufer_nicht_erlaubt",
            "{vorgang}"
        );
    }
    // the pick-up before the confirmation, then the confirmation by the second person through the bridge
    let holen = ereignis(
        Aufrufer::Konsole,
        "antrag.ergebnis",
        json!({"antrag": antrag}),
    );
    let r = entscheide_als(&z, &holen, Some("anna"), LADEN + 3000);
    assert_eq!(r.antwort.json()["code"], "stelle.antrag_nicht_bestaetigt");
    let z = r.zustand;
    let offen = entscheide(
        &z,
        &ereignis(Aufrufer::Mensch, "antrag.offene", json!({})),
        LADEN + 3500,
    );
    let eintrag = offen.antwort.json()["antraege"][0].clone();
    assert_eq!(eintrag["antragsteller"], ANNA);
    let inhalt_sha = eintrag["inhalt_sha256"].as_str().expect("sha").to_owned();
    let h = format!(
        r#"{{"antrag":"{antrag}","art":"antrag.bestaetigen","inhalt_sha256":"{inhalt_sha}"}}"#
    );
    let b = ereignis(
        Aufrufer::Mensch,
        "antrag.bestaetigen",
        json!({"antrag": antrag, "nachweis": nachweis_h1(&K, BERT, h.as_bytes())}),
    );
    let r = entscheide(&z, &b, LADEN + 4000);
    assert_eq!(r.antwort.json()["ergebnis"], "bestaetigt");
    let z = r.zustand;
    // only the requester picks up: another account is refused
    let r = entscheide_als(&z, &holen, Some("bert"), LADEN + 5000);
    assert_eq!(r.antwort.json()["code"], "stelle.nicht_antragsteller");
    let z = r.zustand;
    let r = entscheide_als(&z, &holen, Some("anna"), LADEN + 6000);
    assert_eq!(
        r.antwort.json(),
        json!({"ok": true, "ergebnis": "einsicht_erlaubt", "antrag": antrag, "monat": "2026-11", "quelle": "gateway"})
    );
    let zeile: Value =
        serde_json::from_str(&r.zeilen_texte(&"0".repeat(64)).expect("lines")[0]).expect("JSON");
    assert_eq!(zeile["ergebnis"], "abgeholt");
    assert_eq!(zeile["person"], ANNA);
    assert_eq!(zeile["zweiter"], BERT);
    assert_eq!(zeile["zweck"], "vorfall");
    let t = alles(&r);
    assert!(!t.contains("anna") && !t.contains("bm-"), "{t}");
    let z = r.zustand;
    let r = entscheide_als(&z, &holen, Some("anna"), LADEN + 7000);
    assert_eq!(r.antwort.json()["code"], "stelle.bereits_abgeholt");
}

#[test]
fn konsole_ohne_nachweis_und_mit_nonce_einmal() {
    let z = zustand(Einsichtregel::Rolle);
    // a proof in the input of the console, or no nonce: the input is invalid
    let mut mit = anfrage(1, None);
    mit["nachweis"] = json!("h1:x");
    let mut ohne_nonce = anfrage(1, None);
    ohne_nonce.as_object_mut().expect("map").remove("nonce");
    for eingabe in [
        mit,
        ohne_nonce,
        json!({"antrag": "an-1-1", "nachweis": "h1:x"}),
    ] {
        let vorgang = if eingabe.get("antrag").is_some() {
            "antrag.ergebnis"
        } else {
            "einsicht.anfragen"
        };
        let r = entscheide_als(
            &z,
            &ereignis(Aufrufer::Konsole, vorgang, eingabe),
            Some("anna"),
            LADEN + 1000,
        );
        assert_eq!(
            r.antwort.json()["code"],
            "stelle.eingabe_ungueltig",
            "{vorgang}"
        );
    }
    let e = ereignis(Aufrufer::Konsole, "einsicht.anfragen", anfrage(9, None));
    let r = entscheide_als(&z, &e, Some("anna"), LADEN + 1000);
    assert!(r.antwort.ok());
    let r = entscheide_als(&r.zustand, &e, Some("anna"), LADEN + 1001);
    assert_eq!(r.antwort.json()["code"], "stelle.nonce_benutzt");
    // a bridge without a proof of the console's kind is still refused: the kind `mensch` needs its proof
    let mensch = ereignis(Aufrufer::Mensch, "einsicht.anfragen", anfrage(3, None));
    let r = entscheide_als(&z, &mensch, Some("anna"), LADEN + 1000);
    assert_eq!(r.antwort.json()["code"], "stelle.eingabe_ungueltig");
}

#[test]
fn niemand_sperrt_auch_die_konsole() {
    let z = zustand(Einsichtregel::Niemand);
    let e = ereignis(
        Aufrufer::Konsole,
        "einsicht.anfragen",
        anfrage(1, Some("vorfall")),
    );
    let r = entscheide_als(&z, &e, Some("anna"), LADEN + 1000);
    assert_eq!(r.antwort.json()["code"], "stelle.einsicht_aus");
}

/// Everything of the state a look can change: the image, the requests, their counter and the nonces.
type Stand = (
    Value,
    BTreeMap<u64, crate::einsicht::Antrag>,
    u64,
    BTreeMap<String, i64>,
);

fn stand(z: &Zustand) -> Stand {
    (
        z.abbild(),
        z.antraege.clone(),
        z.antrag_zaehler,
        z.nonces.clone(),
    )
}

/// Decides one event in place, takes the way back as the shell does after a failed write (section 13.1, addendum 17.12.2026,
/// M3), and checks that the state is the one from before; then decides it again and returns the new state.
fn zurueck_und_weiter(
    z: &mut Zustand,
    e: &Ereignis,
    konto: Option<&str>,
    jetzt: i64,
) -> crate::Antwort {
    let vorher = stand(z);
    let s = entscheide_mit_als(z, e, konto, jetzt);
    s.rueckweg.zuruecknehmen(z);
    assert_eq!(stand(z), vorher, "{}", e.vorgang.name());
    entscheide_mit_als(z, e, konto, jetzt).antwort
}

/// An event of a look whose lines are not written leaves the requests, their counter and the nonces as they were: the request,
/// the confirmation, the pick-up and the expiry each take the way back.
#[test]
fn jede_aenderung_der_einsicht_nimmt_den_rueckweg() {
    let mut z = zustand(Einsichtregel::RolleVierAugen);
    let e = ereignis(
        Aufrufer::Konsole,
        "einsicht.anfragen",
        anfrage(2, Some("vorfall")),
    );
    let a = zurueck_und_weiter(&mut z, &e, Some("anna"), LADEN + 2000);
    let antrag = format!("an-{LADEN}-1");
    assert_eq!(a.json()["antrag"], antrag.as_str());
    assert_eq!(z.antrag_zaehler, 1);
    let offen = entscheide(
        &z,
        &ereignis(Aufrufer::Mensch, "antrag.offene", json!({})),
        LADEN + 2500,
    );
    let inhalt_sha = offen.antwort.json()["antraege"][0]["inhalt_sha256"]
        .as_str()
        .expect("sha")
        .to_owned();
    let h = format!(
        r#"{{"antrag":"{antrag}","art":"antrag.bestaetigen","inhalt_sha256":"{inhalt_sha}"}}"#
    );
    let b = ereignis(
        Aufrufer::Mensch,
        "antrag.bestaetigen",
        json!({"antrag": antrag, "nachweis": nachweis_h1(&K, BERT, h.as_bytes())}),
    );
    let a = zurueck_und_weiter(&mut z, &b, None, LADEN + 3000);
    assert_eq!(a.json()["ergebnis"], "bestaetigt");
    let holen = ereignis(
        Aufrufer::Konsole,
        "antrag.ergebnis",
        json!({"antrag": antrag}),
    );
    let a = zurueck_und_weiter(&mut z, &holen, Some("anna"), LADEN + 4000);
    assert_eq!(a.json()["ergebnis"], "einsicht_erlaubt");
    // a second request runs out at the clock: its line `abgelaufen` takes the way back as well
    let e = ereignis(
        Aufrufer::Konsole,
        "einsicht.anfragen",
        anfrage(3, Some("vorfall")),
    );
    zurueck_und_weiter(&mut z, &e, Some("anna"), LADEN + 5000);
    assert_eq!(z.antrag_zaehler, 2);
    let takt = ereignis(Aufrufer::Takt, "ablauf.pruefen", json!({}));
    let a = zurueck_und_weiter(&mut z, &takt, None, LADEN + 5000 + 600_000);
    assert_eq!(a.json()["abgelaufen"], 1);
}
