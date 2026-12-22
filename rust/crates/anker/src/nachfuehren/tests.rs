//! The running version from the chain of the rollout (section 8.6): the chain is right, missing, changed (hash,
//! signature, order) or differs from the slips and the report.

#![allow(
    clippy::many_single_char_names,
    reason = "short names for the state, the chain, the report and the lines of one test"
)]

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use super::{Befund, Kettenlage, nachfuehren};
use crate::codes::Code;
use crate::dienst::{Liegend, aufraeumen};
use crate::orte::System;
use crate::signatur::{Ed25519, Ed25519Signierer, unterschreiben};
use crate::stamm::Stamm;
use crate::zeilen::{Stelle, Zeile};
use crate::zustand::{Dienst, Kurzstand, Rueckmeldung, Schein, Stand};

fn sha(n: u64) -> String {
    format!("{n:064x}")
}

fn bau() -> Ed25519Signierer {
    Ed25519Signierer::aus_seed("bau-1", [7; 32])
}

fn bauschein_von(n: u64, paket: u64, signierer: &Ed25519Signierer) -> Value {
    let mut d = Map::new();
    for (k, v) in [
        ("art", json!("bauschein")),
        ("fassung", json!(1)),
        ("quelle", json!("12563345c1b77295454eb52fdd89282c215cf4fc")),
        ("zweig", json!("main")),
        ("plattform", json!("linux")),
        ("kern_fassung", json!(n)),
        ("paket_sha256", json!(sha(paket))),
        ("anker_teile_sha256", json!(sha(999))),
    ] {
        d.insert(k.to_owned(), v);
    }
    unterschreiben(d, signierer).expect("signed")
}

fn bauschein(n: u64) -> Value {
    bauschein_von(n, n, &bau())
}

fn stand(n: u64) -> Stand {
    Stand {
        paket_sha256: sha(n),
        kern_fassung: n,
        anker_teile_sha256: sha(999),
        bauschein: bauschein(n),
    }
}

fn kurz(n: u64) -> Kurzstand {
    Kurzstand {
        paket_sha256: sha(n),
        kern_fassung: n,
    }
}

fn rueck(laufend: u64, vorgaenger: Option<u64>) -> Rueckmeldung {
    Rueckmeldung {
        hoechste_fassung: 43,
        laufend: kurz(laufend),
        vorgaenger: vorgaenger.map(kurz),
    }
}

fn schein(kennung: &str, aktion: &str, n: u64) -> Schein {
    Schein {
        kennung: kennung.to_owned(),
        aktion: aktion.to_owned(),
        paket_sha256: sha(n),
        kern_fassung: n,
        ab_ms: 0,
        bis_ms: 1,
        bauschein: Some(bauschein(n)),
        setzt_teile: false,
        teile_vorher: None,
        uebernommen: false,
    }
}

/// Running 41, predecessor 40; slips: 42 out, 43 out, back to 42.
fn dienst() -> Dienst {
    Dienst {
        hoechste_fassung: 43,
        laufend: stand(41),
        vorgaenger: Some(stand(40)),
        archiv: Vec::new(),
        nonces: Vec::new(),
        geraete_zaehler: BTreeMap::new(),
        freigaben: Vec::new(),
        schein_zaehler: 3,
        scheine: vec![
            schein("as-1-1", "ausrollen", 42),
            schein("as-1-2", "ausrollen", 43),
            schein("as-1-3", "zurueck", 42),
        ],
        abbrueche: Vec::new(),
        nonce_zaehler: 0,
        offene_nonces: Vec::new(),
        bestaetigt_teile: None,
        ausrollen_letzte: None,
    }
}

fn stamm() -> Stamm {
    let mut bau_liste = BTreeMap::new();
    bau_liste.insert("bau-1".to_owned(), bau().oeffentlich());
    Stamm {
        plattform: System::Linux,
        hauptzweig: "main".into(),
        anker_konto: "anker".into(),
        orchestrator_konto: "orchestrator".into(),
        orchestrator_bestaetigt: true,
        orchestrator_arten: Vec::new(),
        freigabe_arten: Vec::new(),
        schluessel_bau: bau_liste,
        schluessel_anker: BTreeMap::new(),
        geraete: BTreeMap::new(),
        gesperrt: Vec::new(),
        wartefrist_ms: 0,
        schein_frist_ms: 900_000,
        rp_id: "werkbank.localhost".into(),
        origin: "https://werkbank.localhost".into(),
    }
}

fn aus(kennung: &str, aktion: &str, alt: u64, neu: u64) -> Zeile {
    Zeile::Ausgerollt {
        aktion: aktion.into(),
        alt_paket_sha256: sha(alt),
        kennung: kennung.into(),
        kern_fassung: neu,
        paket_sha256: sha(neu),
    }
}

fn abgelehnt() -> Zeile {
    Zeile::Abgelehnt {
        code: Code::ScheinForm,
        kennung: None,
        stelle: Stelle::Ausroller,
        vorgang: "ausrollen".into(),
    }
}

/// The objects as lines of a chain from 64 zeros on, as the writer of contract 5 links them.
fn verketten(felder: &[Value]) -> Vec<String> {
    let mut vorher = formate::kette::NULL_HASH.to_owned();
    let mut aus = Vec::new();
    for f in felder {
        let mut w = f.clone();
        w["fassung"] = json!(2);
        w["vorher"] = json!(vorher);
        w["zeit"] = json!("2026-12-21T10:00:00.000Z");
        let roh = formate::kette::kanonisch(&w).expect("canonical");
        vorher = formate::kette::sha256_hex(roh.as_bytes());
        aus.push(roh);
    }
    aus
}

fn kette(zeilen: &[Zeile]) -> Kettenlage {
    Kettenlage::Zeilen(verketten(
        &zeilen.iter().map(Zeile::felder).collect::<Vec<_>>(),
    ))
}

fn zeilen_von(lage: &Kettenlage) -> Vec<String> {
    match lage {
        Kettenlage::Zeilen(z) => z.clone(),
        _ => Vec::new(),
    }
}

/// `nachfuehren` with the root file of the test; on an error the state must be as before.
fn nach(z: &mut Dienst, lage: &Kettenlage, r: Option<&Rueckmeldung>) -> Result<bool, Befund> {
    let vorher = z.clone();
    let e = nachfuehren(z, lage, r, &stamm(), &Ed25519);
    if e.is_err() {
        assert_eq!(*z, vorher, "an error leaves the state");
    }
    e
}

#[test]
fn the_chain_is_right() {
    let mut z = dienst();
    // a refusal of the rollout changes no version, but the service takes the line over
    let k = kette(&[abgelehnt()]);
    assert_eq!(nach(&mut z, &k, None), Ok(true));
    assert_eq!(
        (z.laufend.clone(), z.vorgaenger.clone()),
        (stand(41), Some(stand(40)))
    );
    let letzte = zeilen_von(&k)
        .last()
        .map(|l| formate::kette::sha256_hex(l.as_bytes()));
    assert_eq!(z.ausrollen_letzte, letzte);
    assert_eq!(nach(&mut z, &k, None), Ok(false));
    // 42 rolled out: running 42, predecessor 41, 40 to the archive
    let mut zeilen = vec![abgelehnt(), aus("as-1-1", "ausrollen", 41, 42)];
    let k = kette(&zeilen);
    assert_eq!(nach(&mut z, &k, Some(&rueck(42, Some(41)))), Ok(true));
    assert_eq!(
        (z.laufend.clone(), z.vorgaenger.clone()),
        (stand(42), Some(stand(41)))
    );
    assert_eq!(z.archiv, [stand(40)]);
    assert_eq!(z.hoechste_fassung, 43);
    // the same chain again: nothing new
    let vorher = z.clone();
    assert_eq!(nach(&mut z, &k, Some(&rueck(42, Some(41)))), Ok(false));
    assert_eq!(z, vorher);
    // 43 out and back to 42 in one go: running 42 without a predecessor
    zeilen.push(aus("as-1-2", "ausrollen", 42, 43));
    zeilen.push(aus("as-1-3", "zurueck", 43, 42));
    assert_eq!(
        nach(&mut z, &kette(&zeilen), Some(&rueck(42, None))),
        Ok(true)
    );
    assert_eq!((z.laufend.clone(), z.vorgaenger.clone()), (stand(42), None));
    assert_eq!(z.archiv, [stand(40), stand(41)]);
}

#[test]
fn the_chain_is_missing() {
    let mut z = dienst();
    // nothing rolled out yet: no chain, no report, or a report of the running version
    assert_eq!(nach(&mut z, &Kettenlage::Fehlt, None), Ok(false));
    assert_eq!(
        nach(&mut z, &Kettenlage::Fehlt, Some(&rueck(41, Some(40)))),
        Ok(false)
    );
    assert_eq!(z, dienst());
    // a report of another version without a chain
    assert_eq!(
        nach(&mut z, &Kettenlage::Fehlt, Some(&rueck(42, Some(41)))),
        Err(Befund::Rueckmeldung)
    );
    // a line taken over, then the chain is gone or empty
    let k = kette(&[aus("as-1-1", "ausrollen", 41, 42)]);
    assert_eq!(nach(&mut z, &k, Some(&rueck(42, Some(41)))), Ok(true));
    assert_eq!(
        nach(&mut z, &Kettenlage::Fehlt, None),
        Err(Befund::KetteFehlt)
    );
    assert_eq!(
        nach(
            &mut z,
            &Kettenlage::Zeilen(Vec::new()),
            Some(&rueck(42, Some(41)))
        ),
        Err(Befund::Umgeschrieben)
    );
    // broken or with wrong rights
    assert_eq!(
        nach(&mut z, &Kettenlage::Gebrochen("ordner_rechte".into()), None),
        Err(Befund::KetteGebrochen)
    );
    assert_eq!(
        nach(&mut dienst(), &Kettenlage::Gebrochen(String::new()), None),
        Err(Befund::KetteGebrochen)
    );
}

#[test]
fn a_changed_line_breaks_the_hash() {
    let r = rueck(42, Some(41));
    let gut = zeilen_von(&kette(&[
        abgelehnt(),
        aus("as-1-1", "ausrollen", 41, 42),
        abgelehnt(),
    ]));
    // the counter-check: the chain as written
    assert_eq!(
        nach(&mut dienst(), &Kettenlage::Zeilen(gut.clone()), Some(&r)),
        Ok(true)
    );
    // a field changed without linking anew: the next line no longer follows
    for (i, von, zu) in [
        (
            0,
            "anker.schein_form".to_owned(),
            "anker.schein_xorm".to_owned(),
        ),
        (1, sha(42), sha(43)),
    ] {
        let mut zeilen = gut.clone();
        assert!(zeilen[i].contains(&von));
        zeilen[i] = zeilen[i].replace(&von, &zu);
        assert_eq!(
            nach(&mut dienst(), &Kettenlage::Zeilen(zeilen), Some(&r)),
            Err(Befund::Hash),
            "{i}"
        );
    }
    // the first line must start at 64 zeros
    let mut zeilen = gut.clone();
    zeilen.remove(0);
    assert_eq!(
        nach(&mut dienst(), &Kettenlage::Zeilen(zeilen), Some(&r)),
        Err(Befund::Hash)
    );
    // no JSON, no object, an object without `vorher`
    for schlecht in ["kein json", "[]", "{}"] {
        assert_eq!(
            nach(
                &mut dienst(),
                &Kettenlage::Zeilen(vec![schlecht.into()]),
                None
            ),
            Err(Befund::Hash),
            "{schlecht}"
        );
    }
}

#[test]
fn the_order_is_checked() {
    let mut z = dienst();
    let a1 = aus("as-1-1", "ausrollen", 41, 42);
    let a2 = aus("as-1-2", "ausrollen", 42, 43);
    // two lines swapped without linking anew: the hash
    let mut zeilen = zeilen_von(&kette(&[a1.clone(), a2.clone()]));
    zeilen.swap(0, 1);
    assert_eq!(
        nach(
            &mut z,
            &Kettenlage::Zeilen(zeilen),
            Some(&rueck(43, Some(42)))
        ),
        Err(Befund::Hash)
    );
    // swapped and linked anew: 43 does not start from the running 41
    assert_eq!(
        nach(
            &mut z,
            &kette(&[a2.clone(), a1.clone()]),
            Some(&rueck(42, Some(41)))
        ),
        Err(Befund::Reihenfolge)
    );
    // the same id twice
    assert_eq!(
        nach(
            &mut z,
            &kette(&[a1.clone(), a1.clone()]),
            Some(&rueck(42, Some(41)))
        ),
        Err(Befund::Reihenfolge)
    );
    // the way back to 42 while 40 is the predecessor
    assert_eq!(
        nach(
            &mut z,
            &kette(&[aus("as-1-3", "zurueck", 41, 42)]),
            Some(&rueck(42, None))
        ),
        Err(Befund::Reihenfolge)
    );
    // the line taken over last is no longer in the chain: cut or rewritten
    assert_eq!(
        nach(
            &mut z,
            &kette(std::slice::from_ref(&a1)),
            Some(&rueck(42, Some(41)))
        ),
        Ok(true)
    );
    assert_eq!(
        nach(
            &mut z,
            &kette(&[abgelehnt(), a1.clone(), a2.clone()]),
            Some(&rueck(43, Some(42)))
        ),
        Err(Befund::Umgeschrieben)
    );
    // lines after the one taken over count from it on: the earlier line is not played again
    assert_eq!(
        nach(&mut z, &kette(&[a1, a2]), Some(&rueck(43, Some(42)))),
        Ok(true)
    );
    assert_eq!(
        (z.laufend.clone(), z.vorgaenger.clone()),
        (stand(43), Some(stand(42)))
    );
}

#[test]
fn only_slips_of_the_service_with_a_signed_build_slip() {
    let r = rueck(42, Some(41));
    let k = kette(&[aus("as-1-1", "ausrollen", 41, 42)]);
    // an id this service never issued
    let fremd = kette(&[aus("as-9-9", "ausrollen", 41, 42)]);
    assert_eq!(nach(&mut dienst(), &fremd, Some(&r)), Err(Befund::Fremd));
    // an aborted slip never rolls out
    let mut z = dienst();
    z.abbrueche.push("as-1-1".into());
    assert_eq!(nach(&mut z, &k, Some(&r)), Err(Befund::Fremd));
    // the build slip: missing, signed by another key, not in form, for another package or version
    let anderer = Ed25519Signierer::aus_seed("bau-1", [8; 32]);
    for (i, b) in [
        None,
        Some(bauschein_von(42, 42, &anderer)),
        Some(json!({"daten": {}, "signatur": "x"})),
        Some(bauschein_von(42, 43, &bau())),
        Some(bauschein_von(43, 42, &bau())),
    ]
    .into_iter()
    .enumerate()
    {
        let mut z = dienst();
        z.scheine[0].bauschein = b;
        assert_eq!(nach(&mut z, &k, Some(&r)), Err(Befund::Signatur), "{i}");
    }
    // the counter-check: the slip as issued
    assert_eq!(nach(&mut dienst(), &k, Some(&r)), Ok(true));
}

#[test]
fn the_version_differs_from_the_slip() {
    let r = rueck(42, Some(41));
    let k = kette(&[aus("as-1-1", "ausrollen", 41, 42)]);
    // action, package or version of the slip differ from the line
    for i in 0..3 {
        let mut z = dienst();
        match i {
            0 => z.scheine[0].aktion = "zurueck".into(),
            1 => z.scheine[0].paket_sha256 = sha(43),
            _ => z.scheine[0].kern_fassung = 43,
        }
        assert_eq!(nach(&mut z, &k, Some(&r)), Err(Befund::Abweichung), "{i}");
    }
    // an action neither out nor back, even if the slip says so
    let mut z = dienst();
    z.scheine[0].aktion = "x".into();
    assert_eq!(
        nach(&mut z, &kette(&[aus("as-1-1", "x", 41, 42)]), Some(&r)),
        Err(Befund::Form)
    );
    // a line without its closed fields
    let mut f = aus("as-1-1", "ausrollen", 41, 42).felder();
    for feld in [
        "aktion",
        "alt_paket_sha256",
        "kennung",
        "kern_fassung",
        "paket_sha256",
    ] {
        let mut g = f.clone();
        g.as_object_mut().expect("object").remove(feld);
        let lage = Kettenlage::Zeilen(verketten(&[g]));
        assert_eq!(
            nach(&mut dienst(), &lage, Some(&r)),
            Err(Befund::Form),
            "{feld}"
        );
    }
    f["alt_paket_sha256"] = json!("41");
    assert_eq!(
        nach(
            &mut dienst(),
            &Kettenlage::Zeilen(verketten(&[f])),
            Some(&r)
        ),
        Err(Befund::Form)
    );
}

#[test]
fn the_report_must_name_the_same() {
    let k = kette(&[aus("as-1-1", "ausrollen", 41, 42)]);
    // missing after a rollout, other running version, other predecessor
    for r in [
        None,
        Some(rueck(41, Some(40))),
        Some(rueck(42, None)),
        Some(rueck(42, Some(40))),
    ] {
        assert_eq!(
            nach(&mut dienst(), &k, r.as_ref()),
            Err(Befund::Rueckmeldung),
            "{r:?}"
        );
    }
    // a report without a predecessor while the chain has one: also after the way back
    let mut z = dienst();
    let zeilen = [
        aus("as-1-1", "ausrollen", 41, 42),
        aus("as-1-2", "ausrollen", 42, 43),
        aus("as-1-3", "zurueck", 43, 42),
    ];
    assert_eq!(
        nach(&mut z, &kette(&zeilen), Some(&rueck(42, Some(43)))),
        Err(Befund::Rueckmeldung)
    );
    // a state whose archive names the new package with another version: the version taken over is not the one of the
    // chain, so it is not proven
    let mut z = dienst();
    let mut falsch = stand(42);
    falsch.kern_fassung = 7;
    z.archiv = vec![falsch];
    assert_eq!(
        nach(&mut z, &k, Some(&rueck(42, Some(41)))),
        Err(Befund::Abweichung)
    );
}

/// The ids of the slips the state holds.
fn gehalten(z: &Dienst) -> Vec<String> {
    z.scheine.iter().map(|s| s.kennung.clone()).collect()
}

/// The ids of the slips whose line the service took over.
fn uebernommen(z: &Dienst) -> Vec<String> {
    z.scheine
        .iter()
        .filter(|s| s.uebernommen)
        .map(|s| s.kennung.clone())
        .collect()
}

/// A restart: the state as the platform writes it and reads it back.
fn neustart(z: &Dienst) -> Dienst {
    serde_json::from_str(&serde_json::to_string(z).expect("write")).expect("read")
}

/// Decision of the orchestrator, 21.12.2026 (section 8.4): the service never drops a slip before it took over its line
/// `kern.ausgerollt`. All three slips are past `bis_ms`. The rollout writes the line of `as-1-1` late, and the report
/// comes after the line (the window of section 19): a request in between leaves every slip, a restart at any point
/// changes nothing, and after the takeover the slip goes with the next cleanup.
#[test]
fn a_slip_stays_until_its_line_is_taken_over() {
    let alle = ["as-1-1", "as-1-2", "as-1-3"];
    let k = kette(&[aus("as-1-1", "ausrollen", 41, 42)]);
    let r = rueck(42, Some(41));
    let mut ende = Vec::new();
    for mit_neustart in [false, true] {
        let weiter = |z: Dienst| if mit_neustart { neustart(&z) } else { z };
        let mut z = dienst();
        // no line yet: nothing is taken over, so every slip stays past its bis_ms
        assert_eq!(nach(&mut z, &Kettenlage::Fehlt, None), Ok(false));
        aufraeumen(&mut z, 100, &Liegend::Keiner);
        assert_eq!(gehalten(&z), alle);
        let mut z = weiter(z);
        // the line without the report: not proven, the state stays, the slip stays
        assert_eq!(nach(&mut z, &k, None), Err(Befund::Rueckmeldung));
        aufraeumen(&mut z, 100, &Liegend::Keiner);
        assert_eq!(gehalten(&z), alle);
        assert_eq!(uebernommen(&z), Vec::<String>::new());
        let mut z = weiter(z);
        // the report: the line is taken over and marks its slip; a restart keeps the mark
        assert_eq!(nach(&mut z, &k, Some(&r)), Ok(true));
        assert_eq!(
            (z.laufend.clone(), z.vorgaenger.clone()),
            (stand(42), Some(stand(41)))
        );
        assert_eq!(uebernommen(&z), ["as-1-1"]);
        let mut z = weiter(z);
        assert_eq!(uebernommen(&z), ["as-1-1"]);
        aufraeumen(&mut z, 100, &Liegend::Keiner);
        assert_eq!(gehalten(&z), ["as-1-2", "as-1-3"]);
        // the same chain again changes nothing and drops nothing more
        assert_eq!(nach(&mut z, &k, Some(&r)), Ok(false));
        aufraeumen(&mut z, 100, &Liegend::Keiner);
        assert_eq!(gehalten(&z), ["as-1-2", "as-1-3"]);
        ende.push(z);
    }
    assert_eq!(ende[0], ende[1], "a restart changes nothing");
}

/// The other side of the rule: a slip taken over stays until its `bis_ms`; an aborted slip goes after its `bis_ms`
/// without a line, and its abort with it once no slip lies in `ausrollen/`; a slip neither taken over nor aborted stays.
#[test]
fn only_slips_taken_over_or_aborted_go_after_their_time() {
    let mut z = dienst();
    for s in &mut z.scheine {
        s.bis_ms = 1000;
    }
    let k = kette(&[aus("as-1-1", "ausrollen", 41, 42)]);
    assert_eq!(nach(&mut z, &k, Some(&rueck(42, Some(41)))), Ok(true));
    z.abbrueche.push("as-1-2".into());
    aufraeumen(&mut z, 999, &Liegend::Keiner);
    assert_eq!(gehalten(&z), ["as-1-1", "as-1-2", "as-1-3"]);
    assert_eq!(z.abbrueche, ["as-1-2"]);
    aufraeumen(&mut z, 1000, &Liegend::Keiner);
    assert_eq!(gehalten(&z), ["as-1-3"]);
    assert_eq!(z.abbrueche, Vec::<String>::new());
    // an older state without the field reads as not taken over
    let alt = serde_json::to_value(&z).expect("value");
    assert!(alt["scheine"][0].get("uebernommen").is_none());
    let gelesen: Dienst = serde_json::from_value(alt).expect("read");
    assert!(!gelesen.scheine[0].uebernommen);
}

#[test]
fn every_finding_has_its_own_text() {
    let alle = [
        Befund::KetteFehlt,
        Befund::KetteGebrochen,
        Befund::Hash,
        Befund::Umgeschrieben,
        Befund::Form,
        Befund::Fremd,
        Befund::Signatur,
        Befund::Reihenfolge,
        Befund::Abweichung,
        Befund::Rueckmeldung,
    ];
    let texte: std::collections::BTreeSet<&str> = alle.iter().map(|b| b.text()).collect();
    assert_eq!(texte.len(), alle.len());
    assert_eq!(Befund::KetteFehlt.text(), "kette_fehlt");
    assert_eq!(Befund::Rueckmeldung.text(), "rueckmeldung");
}
