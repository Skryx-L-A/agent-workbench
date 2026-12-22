//! The operations of the access of the maker and of the duties (contract 6, version 2, sections 4.1 and 4.5): every visible
//! case `hersteller-*`, `pflicht-*`, `laden-mcp-*`, `verschaerfen-wirkt-sofort`, `laden-regel-absturz-nach-zeile` and
//! `laden-stelle-typ-falsch` of `rust/spec/stelle/fassung2/faelle/`, step by step, through the public interface of the crate
//! only. [`kein_fall_bleibt_ungespielt`] accounts for every case of the folder.
//!
//! Each step checks the whole answer, the lines byte for byte with their sha256, the new rule file, that `entscheide` leaves
//! the given state as it was, and that the way back of `entscheide_mit` gives the state before the event again. Each case
//! checks its end: sessions, requests, requests of a look and of a duty, accesses, duties, the number of lines and the last
//! hash.
//!
//! What the settings file of this build does not read is handed to the core as the shell would: the block `stelle` and the
//! lists `zweite_person` go only into the rule file ([`Regeldatei`]), the rules of the maker from `stelle.hersteller`, the
//! deadline of a request from `stelle.antrag_frist_ms`, and every server gets `inventar_freigegeben` (section 21 of version 1,
//! which the cases of version 2 predate). The answers of `mcp.anfragen` of the hub lack the four fields that version 2 adds
//! (section 1.1, "Gleichlauf"); they are compared without them. Four eyes for write calls (section 4.2) are not built: the one
//! step that needs them is listed in [`NICHT_GEBAUT`] and checked to be that step.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use serde_json::{Map, Value};
use stelle::{
    Aufrufer, EinsichtRegeln, Ereignis, HerstellerRegeln, Herstellerfall, PrueferH1, Regeldatei,
    Rolle, Rollen, Vorgang, Zustand, entscheide, entscheide_mit, laden,
};

/// The cases of this file.
const FAELLE: [&str; 16] = [
    "hersteller-befristet-endet-zur-frist",
    "hersteller-dauerhaft-und-beenden",
    "hersteller-frist-grenzen",
    "hersteller-gruende",
    "hersteller-kein-zugang",
    "pflicht-freigabe-je-server",
    "pflicht-gruende",
    "pflicht-lockern-braucht-zwei",
    "pflicht-schwach-braucht-zwei",
    "pflicht-ueberlebt-neustart",
    "verschaerfen-wirkt-sofort",
    "laden-regel-absturz-nach-zeile",
    "laden-mcp-zweite-person-lesend",
    "laden-mcp-zweite-person-kein-array",
    "laden-mcp-zweite-person-eintrag-typ",
    "laden-stelle-typ-falsch",
];

/// The source of a test file inside the crate and the cases it plays.
type Anderswo = (&'static str, &'static [&'static str]);

/// The cases that other tests of the crate play. Each name must stand as a text in the source of its test.
const ANDERSWO: [Anderswo; 3] = [
    (
        include_str!("../src/kern/einsicht_tests.rs"),
        &[
            "einsicht-abholen",
            "einsicht-antrag-verfaellt",
            "einsicht-mit-rolle",
            "einsicht-niemand",
            "einsicht-vier-augen",
            "einsicht-vier-augen-nur-schreiben",
            "einsicht-vorgabe-rolle-vier-augen",
        ],
    ),
    (
        include_str!("../src/kern/mensch_tests.rs"),
        &[
            "mensch-nachweis-bindet-zeit-und-rahmen",
            "mensch-nachweis-nach-neustart",
            "mensch-senkt-pflicht-an",
            "mensch-senkt-pflicht-aus",
            "mensch-und-modell-gruende",
        ],
    ),
    (
        include_str!("../src/kern/m3_tests.rs"),
        &[
            "mensch-anfrage-faellt-nach-haltezeit",
            "mensch-handeln-grenze",
        ],
    ),
];

/// The cases that no test plays against their expected answers, because this build lacks what they need. This is a list of
/// gaps, not of exceptions: a case leaves it when its part is built, and a new case of the folder never enters it unseen.
const NICHT_GESPIELT: [(&str, &[&str]); 5] = [
    (
        "the kind `brain` (version 2, section 4.4)",
        &[
            "brain-nur-server-brain",
            "brain-sonst-nichts",
            "modell-senkt-feste-regel",
            "modell-senkt-immer-offen",
            "zweite-person-ablehnen-selbst",
            "zweite-person-aus-einstellungen",
            "zweite-person-feld-bei-option-aus",
            "zweite-person-senken",
        ],
    ),
    (
        "four eyes for write calls (version 2, section 4.2)",
        &["vier-augen-ablehnen-und-ablauf", "vier-augen-schreibaufruf"],
    ),
    (
        "the limits of the block `stelle.flut` (version 2, section 6)",
        &["flut-ablehnungen-zusammengefasst", "flut-offene-je-sitzung"],
    ),
    (
        "the fields of version 2 in `mcp.offene` (version 2, section 1.1)",
        &["keine-sammelfreigabe"],
    ),
    (
        "the reader of the block `stelle` beyond the duties, and `stelle.rollen_ungueltig` (version 2, section 2)",
        &[
            "laden-stelle-einsicht-regel-typ",
            "laden-stelle-einsicht-regel-unbekannt",
            "laden-stelle-fall-unbekannt",
            "laden-stelle-flut-bereich",
            "laden-stelle-hoechstfrist",
            "laden-stelle-pseudonym-form",
            "laden-stelle-rolle-unbekannt",
            "laden-stelle-rollen-drei",
            "laden-stelle-rollen-im-block",
            "laden-stelle-unbekannter-schluessel",
            "laden-stelle-zwecke-leer",
        ],
    ),
];

/// Steps that need four eyes for write calls (version 2, section 4.2), which this build does not have: case, index of the
/// step, and the result the model expects there.
const NICHT_GEBAUT: [(&str, usize, &str); 1] =
    [("pflicht-lockern-braucht-zwei", 9, "erste_freigabe")];

/// The fields that version 2 adds to the answers of `mcp.anfragen`, `mcp.stand` and `mcp.einloesen` for every kind.
const ZUSATZ: [&str; 4] = [
    "entscheidend",
    "mitentscheidend",
    "werkzeug",
    "zweite_person",
];

fn ordner() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/stelle/fassung2/faelle")
}

fn fall(name: &str) -> Value {
    let text = fs::read_to_string(ordner().join(format!("{name}.json"))).expect("case");
    serde_json::from_str(&text).expect("JSON")
}

fn schluessel(hex: &str) -> [u8; 32] {
    let mut k = [0u8; 32];
    for (i, b) in k.iter_mut().enumerate() {
        *b = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).expect("hex");
    }
    k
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
        "unbekannt" => Aufrufer::Unbekannt,
        andere => panic!("kind {andere}"),
    }
}

/// The rules of the maker of the block `stelle`, with the defaults of the contract for a missing field.
fn hersteller(stelle: Option<&Value>) -> HerstellerRegeln {
    let mut r = HerstellerRegeln::default();
    let Some(h) = stelle.and_then(|s| s.get("hersteller")) else {
        return r;
    };
    if let Some(fall) = h["fall"].as_str() {
        r.fall = Herstellerfall::aus_text(fall).expect("case");
    }
    if let Some(frist) = h["hoechstfrist_ms"].as_i64() {
        r.hoechstfrist_ms = frist;
    }
    if let Some(rollen) = h["rollen"].as_array() {
        r.rollen = rollen
            .iter()
            .map(|x| match x.as_str() {
                Some("admin") => Rolle::Admin,
                Some("einsicht") => Rolle::Einsicht,
                _ => panic!("role"),
            })
            .collect();
    }
    r
}

/// The state of a case: the settings without what this build does not read, the roles, the deadline of a request, the rules
/// of the maker and the rule file with the duties. `Err` with code and reason when the rule file does not load.
fn geladen(
    f: &Value,
    text: &str,
    rollen: &Value,
    laden_ms: i64,
    regel_neu: Option<&str>,
) -> Result<Zustand, (String, String)> {
    let mut e: Map<String, Value> = serde_json::from_str(text).expect("JSON");
    let stelle = e.remove("stelle");
    if let Some(mcp) = e.get_mut("mcp").and_then(Value::as_object_mut) {
        for server in mcp.values_mut() {
            let s = server.as_object_mut().expect("server");
            s.remove("zweite_person");
            s.insert("inventar_freigegeben".to_owned(), Value::Bool(true));
        }
    }
    let mut einsicht = EinsichtRegeln::default();
    if let Some(frist) = stelle.as_ref().and_then(|s| s["antrag_frist_ms"].as_i64()) {
        einsicht.antrag_frist_ms = frist;
    }
    let datei = Regeldatei::lesen(text.as_bytes(), regel_neu)
        .map_err(|c| (c.code().to_owned(), c.grund().to_owned()))?;
    let k = schluessel(f["pruefer"]["schluessel_hex"].as_str().expect("key"));
    let bm = schluessel(f["pruefer"]["schluessel_bm_hex"].as_str().expect("key bm"));
    Ok(laden(
        Value::Object(e).to_string().as_bytes(),
        laden_ms,
        Box::new(PrueferH1::neu(k)),
    )
    .expect("load")
    .mit_pruefer_bm(Box::new(PrueferH1::neu(bm)))
    .mit_rollen(Rollen::aus_wert(rollen).expect("roles"))
    .mit_einsicht(einsicht)
    .mit_hersteller(hersteller(stelle.as_ref()))
    .mit_regeldatei(datei))
}

/// The expected answer without the fields of version 2 that the answer of this build does not carry.
fn erwartet_ohne_zusatz(erwartet: &Value, ist: &Value) -> Value {
    let mut w = erwartet.clone();
    if let (Some(o), Some(i)) = (w.as_object_mut(), ist.as_object()) {
        for k in ZUSATZ {
            if !i.contains_key(k) {
                o.remove(k);
            }
        }
    }
    w
}

/// The end of a case as the model writes it, from a state.
fn ende(z: &Zustand) -> Value {
    let texte = |m: BTreeMap<String, &'static str>| -> Value {
        Value::Object(m.into_iter().map(|(k, v)| (k, Value::from(v))).collect())
    };
    serde_json::json!({
        "sitzungen": z.sitzungen(),
        "anfragen": texte(z.anfragen().into_iter().map(|(k, v)| (k, v.text())).collect()),
        "zaehler": z.zaehler(),
        "antraege": texte(z.antraege().into_iter().map(|(k, v)| (k, v.text())).collect()),
        "zugaenge": texte(z.zugaenge().into_iter().map(|(k, v)| (k, v.text())).collect()),
        "pflichten": z.regeldatei().map(Regeldatei::pflichten),
    })
}

/// Replays a case and returns the number of steps played.
#[allow(clippy::too_many_lines, reason = "one replay with all its checks")]
fn nachspielen(name: &str) -> usize {
    let f = fall(name);
    let text = f["einstellungen"]["text"].as_str().expect("text");
    let rollen = &f["einstellungen"]["rollen"];
    let laden_ms = f["laden_ms"].as_i64().expect("laden_ms");
    let regel_neu = f["regel_neu"].as_str();
    if let Some(soll) = f.get("erwartet_laden") {
        let fehler = geladen(&f, text, rollen, laden_ms, regel_neu).expect_err("no load");
        assert_eq!(fehler.0, soll["fehler"], "{name}");
        assert_eq!(fehler.1, soll["grund"], "{name}");
        return 0;
    }
    let mut z = geladen(&f, text, rollen, laden_ms, regel_neu).expect("load");
    let mut letzte = formate::kette::NULL_HASH.to_owned();
    let mut zeilen = 0;
    let mut gespielt = 0;
    let mut ausgelassen: Option<String> = None;
    for (i, s) in f["schritte"].as_array().expect("steps").iter().enumerate() {
        if let Some(n) = s.get("neustart") {
            let neu_text = n["einstellungen"]["text"].as_str().unwrap_or(text);
            let neu_rollen = n["einstellungen"].get("rollen").unwrap_or(rollen);
            z = geladen(
                &f,
                neu_text,
                neu_rollen,
                n["laden_ms"].as_i64().expect("laden_ms"),
                n["regel_neu"].as_str(),
            )
            .expect("load after restart");
            continue;
        }
        let erwartet = &s["erwartet"];
        let ereignis = Ereignis {
            aufrufer: aufrufer(s["aufrufer"].as_str().expect("kind")),
            vorgang: Vorgang::aus_name(s["vorgang"].as_str().expect("op"), s["eingabe"].clone())
                .expect("op"),
        };
        let jetzt = s["jetzt_ms"].as_i64().expect("time");
        let vorher = format!("{z:?}");
        let r = entscheide(&z, &ereignis, jetzt);
        assert_eq!(
            format!("{z:?}"),
            vorher,
            "{name} step {i}: the given state stays"
        );
        let antwort = r.antwort.json();
        if let Some((_, _, ergebnis)) = NICHT_GEBAUT.iter().find(|(c, n, _)| *c == name && *n == i)
        {
            assert_eq!(
                erwartet["antwort"]["ergebnis"], *ergebnis,
                "{name} step {i}"
            );
            assert!(
                erwartet["zeilen"].as_array().expect("lines").is_empty(),
                "{name} step {i}: the skipped step writes no line"
            );
            ausgelassen = s["eingabe"]["anfrage"].as_str().map(str::to_owned);
            continue;
        }
        assert_eq!(
            antwort,
            erwartet_ohne_zusatz(&erwartet["antwort"], &antwort),
            "{name} step {i}"
        );
        let soll: Vec<&Value> = erwartet["zeilen"]
            .as_array()
            .expect("lines")
            .iter()
            .collect();
        let texte = r.zeilen_texte(&letzte).expect("lines");
        let soll_texte: Vec<&str> = soll
            .iter()
            .map(|z| z["text"].as_str().expect("text"))
            .collect();
        assert_eq!(texte, soll_texte, "{name} step {i}");
        for (t, z) in texte.iter().zip(&soll) {
            let hash = formate::kette::sha256_hex(t.as_bytes());
            assert_eq!(
                hash,
                z["sha256"].as_str().expect("sha256"),
                "{name} step {i}"
            );
            letzte = hash;
        }
        zeilen += texte.len();
        assert_eq!(
            r.datei.as_deref(),
            erwartet["datei"]["text"].as_str(),
            "{name} step {i}: the rule file"
        );
        if let Some(d) = erwartet.get("datei") {
            assert_eq!(d["ebene"], "firma", "{name} step {i}");
        }
        // the same event in place: the same answer and lines, and the way back gives the old state again
        let mut ort = z.clone();
        let schritt = entscheide_mit(&mut ort, &ereignis, jetzt);
        assert_eq!(schritt.antwort, r.antwort, "{name} step {i}: in place");
        assert_eq!(schritt.zeilen, r.zeilen, "{name} step {i}: in place");
        assert_eq!(schritt.datei, r.datei, "{name} step {i}: in place");
        assert_eq!(
            format!("{ort:?}"),
            format!("{:?}", r.zustand),
            "{name} step {i}"
        );
        schritt.rueckweg.zuruecknehmen(&mut ort);
        assert_eq!(format!("{ort:?}"), vorher, "{name} step {i}: the way back");
        z = r.zustand;
        gespielt += 1;
    }
    let mut soll = f["ende"].clone();
    let mut ist = ende(&z);
    if let Some(anfrage) = ausgelassen {
        // only the request of the step that needs four eyes ends otherwise here; every other request is compared
        for w in [&mut soll, &mut ist] {
            let anfragen = w["anfragen"].as_object_mut().expect("requests");
            assert!(anfragen.remove(&anfrage).is_some(), "{name}: {anfrage}");
        }
    }
    for k in ["zeilen", "letzte"] {
        soll.as_object_mut().expect("end").remove(k);
    }
    assert_eq!(ist, soll, "{name} end");
    assert_eq!(
        zeilen,
        usize::try_from(f["ende"]["zeilen"].as_u64().expect("lines")).expect("count"),
        "{name} end"
    );
    let letzte_soll = f["ende"]["letzte"]
        .as_str()
        .unwrap_or(formate::kette::NULL_HASH);
    assert_eq!(letzte, letzte_soll, "{name} end");
    gespielt
}

#[test]
fn alle_faelle_von_herstellerzugang_und_pflichten_wie_fassung_2() {
    let zahl: BTreeMap<&str, usize> = FAELLE.iter().map(|n| (*n, nachspielen(n))).collect();
    assert_eq!(zahl["hersteller-kein-zugang"], 3);
    assert_eq!(zahl["hersteller-frist-grenzen"], 5);
    assert_eq!(zahl["hersteller-befristet-endet-zur-frist"], 7);
    assert_eq!(zahl["hersteller-dauerhaft-und-beenden"], 7);
    assert_eq!(zahl["hersteller-gruende"], 15);
    assert_eq!(zahl["pflicht-freigabe-je-server"], 7);
    assert_eq!(zahl["pflicht-gruende"], 16);
    assert_eq!(zahl["pflicht-lockern-braucht-zwei"], 9);
    assert_eq!(zahl["pflicht-schwach-braucht-zwei"], 5);
    assert_eq!(zahl["pflicht-ueberlebt-neustart"], 6);
    assert_eq!(zahl["verschaerfen-wirkt-sofort"], 4);
    assert_eq!(zahl["laden-regel-absturz-nach-zeile"], 0);
    assert_eq!(zahl["laden-mcp-zweite-person-lesend"], 0);
    assert_eq!(zahl["laden-mcp-zweite-person-kein-array"], 0);
    assert_eq!(zahl["laden-mcp-zweite-person-eintrag-typ"], 0);
    assert_eq!(zahl["laden-stelle-typ-falsch"], 0);
}

/// Every case of the folder stands exactly once in [`FAELLE`], [`ANDERSWO`] or [`NICHT_GESPIELT`], and no list names a case
/// that the folder does not have: a new case cannot stay unplayed unseen.
#[test]
fn kein_fall_bleibt_ungespielt() {
    let mut ordner: Vec<String> = fs::read_dir(ordner())
        .expect("folder")
        .map(|e| {
            let pfad = e.expect("entry").path();
            assert_eq!(pfad.extension().and_then(|x| x.to_str()), Some("json"));
            pfad.file_stem()
                .and_then(|n| n.to_str())
                .expect("name")
                .to_owned()
        })
        .collect();
    ordner.sort();
    for (quelle, namen) in ANDERSWO {
        for name in namen {
            assert!(
                quelle.contains(&format!("\"{name}\"")),
                "{name} is not played where the list says"
            );
        }
    }
    let mut bekannt: Vec<&str> = FAELLE.to_vec();
    bekannt.extend(ANDERSWO.iter().flat_map(|(_, namen)| namen.iter().copied()));
    bekannt.extend(
        NICHT_GESPIELT
            .iter()
            .flat_map(|(_, namen)| namen.iter().copied()),
    );
    bekannt.sort_unstable();
    assert_eq!(ordner, bekannt);
}

/// The first step of a case with the given operation.
fn erster_schritt(name: &str, vorgang: &str) -> Value {
    fall(name)["schritte"]
        .as_array()
        .expect("steps")
        .iter()
        .find(|s| s["vorgang"] == vorgang)
        .expect("step")
        .clone()
}

/// The default of the product (version 2, section 4.1; contract 6, section 23.2): without rules of the maker no access, and
/// without a rule file no duty changes. Both refusals stand in the chain, and the state keeps no access and no request.
#[test]
#[allow(
    clippy::many_single_char_names,
    reason = "case, settings, key, state, step and result are short names as in the replay"
)]
fn ohne_regeln_kein_zugang_und_keine_pflicht() {
    let f = fall("hersteller-dauerhaft-und-beenden");
    let mut e: Map<String, Value> =
        serde_json::from_str(f["einstellungen"]["text"].as_str().expect("text")).expect("JSON");
    e.remove("stelle");
    for server in e["mcp"].as_object_mut().expect("mcp").values_mut() {
        server
            .as_object_mut()
            .expect("server")
            .remove("zweite_person");
    }
    let k = schluessel(f["pruefer"]["schluessel_hex"].as_str().expect("key"));
    let z = laden(
        Value::Object(e).to_string().as_bytes(),
        f["laden_ms"].as_i64().expect("laden_ms"),
        Box::new(PrueferH1::neu(k)),
    )
    .expect("load")
    .mit_rollen(Rollen::aus_wert(&f["einstellungen"]["rollen"]).expect("roles"));
    assert!(z.regeldatei().is_none());
    for (name, vorgang, code) in [
        (
            "hersteller-dauerhaft-und-beenden",
            "hersteller.gewaehren",
            "stelle.hersteller_aus",
        ),
        (
            "pflicht-lockern-braucht-zwei",
            "pflicht.aendern",
            "stelle.pflicht_unbekannt",
        ),
    ] {
        let s = erster_schritt(name, vorgang);
        let ereignis = Ereignis {
            aufrufer: Aufrufer::Mensch,
            vorgang: Vorgang::aus_name(vorgang, s["eingabe"].clone()).expect("op"),
        };
        let r = entscheide(&z, &ereignis, s["jetzt_ms"].as_i64().expect("time"));
        assert_eq!(r.antwort.json()["code"], code, "{vorgang}");
        let texte = r.zeilen_texte(formate::kette::NULL_HASH).expect("lines");
        assert_eq!(texte.len(), 1, "{vorgang}: one line");
        let zeile: Value = serde_json::from_str(&texte[0]).expect("JSON");
        assert_eq!(zeile["aktionsname"], "vorgang.abgelehnt", "{vorgang}");
        assert_eq!(zeile["grund"], code, "{vorgang}");
        assert!(r.zustand.zugaenge().is_empty(), "{vorgang}");
        assert!(r.zustand.antraege().is_empty(), "{vorgang}");
        assert!(r.datei.is_none(), "{vorgang}");
    }
}
