//! The findings of the security review of the first cut, each as the case that showed it, now with the refusal:
//! H1, M1 to M6, N1, N2, N5 (N3 stays as decided: fail closed; N4 runs in the cases `start-zustand-*`).
#![allow(
    clippy::many_single_char_names,
    reason = "the short names of the review's evidence: s root file, z state, e inbox, a request, r answer"
)]
use std::collections::BTreeMap;
use std::ffi::OsString;

use anker::ausroller::{self, Aufruf, Plattform as APlattform, ScheinDatei};
use anker::codes::Code;
use anker::dienst::{self, Eingang, Liegend, MAX_OFFENE_NONCES, Peer, Umgebung};
use anker::json::kanon;
use anker::nachfuehren::{Befund, Kettenlage, nachfuehren};
use anker::nachweis::{WebAuthnEd25519, aus_hex, herausforderung};
use anker::orte::System;
use anker::pruefbefehl::absolut;
use anker::rechte::{Konten, KontoArt, Rechte};
use anker::signatur::{Ed25519, Ed25519Signierer, Signierer, signiert, unterschreiben};
use anker::stamm::{self, Ablage, Stamm};
use anker::zeilen::Zeile;
use anker::zustand::{Ausroller, Dienst, Kurzstand, Rueckmeldung, Schein, Stand};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use serde_json::{Map, Value, json};

const RP_ID: &str = "werkbank.localhost";
const ORIGIN: &str = "https://werkbank.localhost";

struct K;
impl Konten for K {
    fn art(&self, n: &str) -> KontoArt {
        match n {
            "root" => KontoArt::Root,
            "person" => KontoArt::Person,
            _ => KontoArt::Andere,
        }
    }
}

fn bau() -> Ed25519Signierer {
    Ed25519Signierer::aus_seed("bau-1", [1; 32])
}
fn ank() -> Ed25519Signierer {
    Ed25519Signierer::aus_seed("anker-1", [2; 32])
}
fn geraet() -> Ed25519Signierer {
    Ed25519Signierer::aus_seed("g-1", [3; 32])
}
fn b64(b: &[u8]) -> String {
    STANDARD.encode(b)
}
fn h(c: char) -> String {
    c.to_string().repeat(64)
}

fn stamm_json() -> Value {
    json!({
        "fassung": 1, "plattform": "linux", "hauptzweig": "main", "anker_konto": "anker",
        "orchestrator_konto": "orchestrator", "orchestrator_bestaetigt": true,
        "orchestrator_arten": ["a"], "freigabe_arten": ["a", "b"],
        "schluessel": {"bau": {"bau-1": b64(&bau().oeffentlich())}, "anker": {"anker-1": b64(&ank().oeffentlich())}},
        "geraete": {"g-1": {"person": format!("ps_{}", "0".repeat(32)), "schluessel": b64(&geraet().oeffentlich())}},
        "gesperrt": [], "wartefrist_ms": 0, "schein_frist_ms": 900_000, "rp_id": RP_ID, "origin": ORIGIN
    })
}
fn stamm_von(v: &Value) -> Stamm {
    stamm::lies(&serde_json::to_vec(v).expect("json"), &K).expect("stamm")
}

fn bauschein(paket: &str, fassung: u64, teile: &str) -> Value {
    let mut d = Map::new();
    for (k, w) in [
        ("art", json!("bauschein")),
        ("fassung", json!(1)),
        ("quelle", json!("c0ffee")),
        ("zweig", json!("main")),
        ("plattform", json!("linux")),
        ("kern_fassung", json!(fassung)),
        ("paket_sha256", json!(paket)),
        ("anker_teile_sha256", json!(teile)),
    ] {
        d.insert(k.into(), w);
    }
    unterschreiben(d, &bau()).expect("signed")
}

fn stand(paket: &str, fassung: u64, teile: &str) -> Stand {
    Stand {
        paket_sha256: paket.into(),
        kern_fassung: fassung,
        anker_teile_sha256: teile.into(),
        bauschein: bauschein(paket, fassung, teile),
    }
}

fn dienst_z(laufend: Stand, vorgaenger: Option<Stand>) -> Dienst {
    Dienst {
        hoechste_fassung: laufend.kern_fassung,
        laufend,
        vorgaenger,
        archiv: vec![],
        nonces: vec![],
        geraete_zaehler: BTreeMap::new(),
        freigaben: vec![],
        schein_zaehler: 0,
        scheine: vec![],
        abbrueche: vec![],
        nonce_zaehler: 0,
        offene_nonces: vec![],
        bestaetigt_teile: None,
        ausrollen_letzte: None,
    }
}

struct Eing(BTreeMap<String, String>, Vec<String>);
impl Eingang for Eing {
    fn paket_kopieren(&mut self, name: &str) -> Option<String> {
        self.1.push(name.to_owned());
        self.0.get(name).cloned()
    }
    fn nonce(&mut self, z: u64) -> String {
        format!("{z:032x}")
    }
    fn liegender_schein(&self) -> Liegend {
        Liegend::Keiner
    }
}

fn eing(pakete: &[(&str, String)]) -> Eing {
    Eing(
        pakete
            .iter()
            .map(|(n, s)| ((*n).to_owned(), s.clone()))
            .collect(),
        vec![],
    )
}

fn peer(k: &str) -> Peer {
    Peer {
        konto: Some(k.into()),
        eingeschlossen: false,
    }
}

fn anfrage(
    s: &Stamm,
    z: &mut Dienst,
    e: &mut Eing,
    wer: &str,
    jetzt: u64,
    a: &Value,
) -> dienst::Ergebnis {
    anfrage_mit(s, z, e, wer, jetzt, a, true)
}

/// Like [`anfrage`]; `stand_belegt` says whether the chain of the rollout proves the running version (section 8.6).
fn anfrage_mit(
    s: &Stamm,
    z: &mut Dienst,
    e: &mut Eing,
    wer: &str,
    jetzt: u64,
    a: &Value,
    stand_belegt: bool,
) -> dienst::Ergebnis {
    let sig = ank();
    let mut u = Umgebung {
        stamm: s,
        jetzt_ms: jetzt,
        laden_ms: 1,
        signaturen: &Ed25519,
        geraete: &WebAuthnEd25519,
        signierer: &sig,
        eingang: e,
        stand_belegt,
    };
    let zeile = kanon(a).expect("canonical");
    dienst::bearbeite(&mut u, z, &peer(wer), zeile.as_bytes())
}

/// A `WebAuthn` assertion of the registered device with any rpIdHash, origin and crossOrigin.
fn assertion(
    art: &str,
    bezug: &str,
    nonce: &str,
    zaehler: u32,
    rp: [u8; 32],
    origin: &str,
    cross: Option<bool>,
) -> Value {
    let ch = aus_hex(&herausforderung(art, bezug, nonce).expect("challenge")).expect("hex");
    let mut c =
        json!({"type": "webauthn.get", "challenge": URL_SAFE_NO_PAD.encode(&ch), "origin": origin});
    if let Some(x) = cross {
        c["crossOrigin"] = json!(x);
    }
    let cdj = serde_json::to_vec(&c).expect("json");
    let mut ad = rp.to_vec();
    ad.push(0x05);
    ad.extend(zaehler.to_be_bytes());
    let mut msg = ad.clone();
    msg.extend(aus_hex(&formate::kette::sha256_hex(&cdj)).expect("hex"));
    json!({"klasse": "geraet", "geraet": "g-1", "authenticator_data": b64(&ad), "client_data_json": b64(&cdj),
           "signatur": geraet().signiere(&msg)})
}

fn rp_hash() -> [u8; 32] {
    aus_hex(&formate::kette::sha256_hex(RP_ID.as_bytes()))
        .expect("hex")
        .try_into()
        .expect("32")
}

/// The human confirms the package `name` of the inbox with a valid assertion; the answer.
fn mensch_bestaetigt(
    s: &Stamm,
    z: &mut Dienst,
    e: &mut Eing,
    t: u64,
    name: &str,
    schein: &Value,
    zaehler: u32,
) -> Value {
    let paket = e.0[name].clone();
    let paket = paket.as_str();
    let a = anfrage(
        s,
        z,
        e,
        "person",
        t,
        &json!({"op": "nachweis.anfordern", "art": "kern.bestaetigen", "bezug": paket}),
    );
    let nonce = a.antwort["nonce"].as_str().expect("nonce").to_owned();
    let n = assertion(
        "kern.bestaetigen",
        paket,
        &nonce,
        zaehler,
        rp_hash(),
        ORIGIN,
        None,
    );
    anfrage(
        s,
        z,
        e,
        "person",
        t + 1500,
        &json!({"op": "kern.bestaetigen", "paket": name, "bauschein": schein,
        "begruendung": "anker neu", "nachweis": n, "nonce": nonce}),
    )
    .antwort
}

/// H1: after a human confirmed new anchor parts Y, the orchestrator alone cannot go back to the old parts X, although
/// the running version (not yet followed up) still carries X.
#[test]
fn h1_orchestrator_cannot_reset_the_anchor_parts_a_human_confirmed() {
    let s = stamm_von(&stamm_json());
    let (x, y) = (h('1'), h('2'));
    let mut z = dienst_z(stand(&h('a'), 1, &x), None);
    let mut e = eing(&[("p2.deb", h('b')), ("p3.deb", h('c')), ("p4.deb", h('d'))]);
    let t0 = 1_800_000_000_000;
    let r = mensch_bestaetigt(
        &s,
        &mut z,
        &mut e,
        t0,
        "p2.deb",
        &bauschein(&h('b'), 2, &y),
        1,
    );
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(z.bestaetigt_teile.as_deref(), Some(y.as_str()));
    assert_eq!(z.laufend.anker_teile_sha256, x);
    let zurueck = json!({"op": "kern.bestaetigen", "paket": "p3.deb", "bauschein": bauschein(&h('c'), 3, &x), "begruendung": "revert"});
    let r = anfrage(&s, &mut z, &mut e, "orchestrator", t0 + 2000, &zurueck);
    // the parts of the running version, but not the ones a human confirmed: only a human ends the wait (R1)
    assert_eq!(r.antwort["code"], "anker.teile_ausstehend", "{}", r.antwort);
    // the new parts Y alone are no way either: the running version still names X
    let neu = json!({"op": "kern.bestaetigen", "paket": "p3.deb", "bauschein": bauschein(&h('c'), 3, &y), "begruendung": "y"});
    let r = anfrage(&s, &mut z, &mut e, "orchestrator", t0 + 2100, &neu);
    assert_eq!(r.antwort["code"], "anker.mensch_noetig", "{}", r.antwort);
    // once the running version carries Y, the orchestrator confirms Y alone
    z.laufend = stand(&h('b'), 2, &y);
    let r = anfrage(&s, &mut z, &mut e, "orchestrator", t0 + 2200, &neu);
    assert_eq!(r.antwort["ok"], true, "{}", r.antwort);
    // and a human slip with X again makes X the confirmed parts: the orchestrator follows only once X runs
    let r = mensch_bestaetigt(
        &s,
        &mut z,
        &mut e,
        t0 + 3000,
        "p4.deb",
        &bauschein(&h('d'), 4, &x),
        2,
    );
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(z.bestaetigt_teile.as_deref(), Some(x.as_str()));
}

/// M1: the orchestrator alone goes back only to a predecessor with the same anchor parts, and only once per target
/// while a slip is open; the slip names the running version it starts from.
/// R1 (section 8.6): while the chain of the rollout does not prove the running version, the orchestrator alone confirms
/// nothing, neither a new version with the same anchor parts nor the way back; a human with a proof still does. With a
/// proven version the same requests of the orchestrator go through (counter-check).
#[test]
fn r1_without_a_proven_version_the_orchestrator_confirms_nothing() {
    let s = stamm_von(&stamm_json());
    let start = dienst_z(
        stand(&h('1'), 41, &h('a')),
        Some(stand(&h('0'), 40, &h('a'))),
    );
    let schein = bauschein(&h('2'), 42, &h('a'));
    let bestaetigen = json!({"op": "kern.bestaetigen", "paket": "k.deb", "bauschein": schein, "begruendung": "neu"});
    let zurueck =
        json!({"op": "kern.zurueck", "ziel_paket_sha256": h('0'), "begruendung": "zurueck"});
    for a in [&bestaetigen, &zurueck] {
        let mut z = start.clone();
        let mut e = eing(&[("k.deb", h('2'))]);
        let r = anfrage_mit(&s, &mut z, &mut e, "orchestrator", 1000, a, false);
        assert_eq!(r.antwort["code"], "anker.mensch_noetig", "{a}");
        assert_eq!(r.ausrollschein, None);
        assert_eq!(z, start);
        // counter-check: proven, the orchestrator confirms
        let r = anfrage_mit(&s, &mut z, &mut e, "orchestrator", 1000, a, true);
        assert_eq!(r.antwort["ergebnis"], "bestaetigt", "{a}");
    }
    // a human with a proof confirms although the version is not proven
    let mut z = start.clone();
    let mut e = eing(&[("k.deb", h('2'))]);
    let a = anfrage_mit(
        &s,
        &mut z,
        &mut e,
        "person",
        1000,
        &json!({"op": "nachweis.anfordern", "art": "kern.bestaetigen", "bezug": h('2')}),
        false,
    );
    let nonce = a.antwort["nonce"].as_str().expect("nonce").to_owned();
    let n = assertion(
        "kern.bestaetigen",
        &h('2'),
        &nonce,
        1,
        rp_hash(),
        ORIGIN,
        None,
    );
    let mut mit = bestaetigen.clone();
    mit["nachweis"] = n;
    mit["nonce"] = json!(nonce);
    let r = anfrage_mit(&s, &mut z, &mut e, "person", 2500, &mit, false);
    assert_eq!(r.antwort["ergebnis"], "bestaetigt", "{}", r.antwort);
}

/// Decision of the orchestrator, 21.12.2026, part 2 (section 8.6): the chain names a new line `kern.ausgerollt` whose
/// slip the service does not hold (gone although part 1 keeps it, for example by a hand-made state). The state stays,
/// the running version is not proven, the orchestrator alone gets `anker.mensch_noetig`, a human with a proof still
/// confirms. Counter-check: with the slip held the same chain proves the version.
#[test]
fn r1_a_missing_slip_needs_a_human() {
    let s = stamm_von(&stamm_json());
    let start = dienst_z(
        stand(&h('1'), 41, &h('a')),
        Some(stand(&h('0'), 40, &h('a'))),
    );
    let mut w = Zeile::Ausgerollt {
        aktion: "ausrollen".into(),
        alt_paket_sha256: h('1'),
        kennung: "as-1-1".into(),
        kern_fassung: 42,
        paket_sha256: h('2'),
    }
    .felder();
    w["fassung"] = json!(2);
    w["vorher"] = json!(formate::kette::NULL_HASH);
    let lage = Kettenlage::Zeilen(vec![formate::kette::kanonisch(&w).expect("canonical")]);
    let kurz = |p: &str, n| Kurzstand {
        paket_sha256: p.into(),
        kern_fassung: n,
    };
    let rueck = Rueckmeldung {
        hoechste_fassung: 42,
        laufend: kurz(&h('2'), 42),
        vorgaenger: Some(kurz(&h('1'), 41)),
    };
    let mut z = start.clone();
    assert_eq!(
        nachfuehren(&mut z, &lage, Some(&rueck), &s, &Ed25519),
        Err(Befund::Fremd)
    );
    assert_eq!(z, start, "the state stays");
    let belegt = false;
    let neu = bauschein(&h('3'), 43, &h('a'));
    let bestaetigen =
        json!({"op": "kern.bestaetigen", "paket": "k.deb", "bauschein": neu, "begruendung": "neu"});
    let mut e = eing(&[("k.deb", h('3'))]);
    let r = anfrage_mit(
        &s,
        &mut z,
        &mut e,
        "orchestrator",
        1000,
        &bestaetigen,
        belegt,
    );
    assert_eq!(r.antwort["code"], "anker.mensch_noetig", "{}", r.antwort);
    assert_eq!(r.ausrollschein, None);
    assert_eq!(z, start);
    // a human with a proof confirms
    let a = anfrage_mit(
        &s,
        &mut z,
        &mut e,
        "person",
        1000,
        &json!({"op": "nachweis.anfordern", "art": "kern.bestaetigen", "bezug": h('3')}),
        belegt,
    );
    let nonce = a.antwort["nonce"].as_str().expect("nonce").to_owned();
    let mut mit = bestaetigen.clone();
    mit["nachweis"] = assertion(
        "kern.bestaetigen",
        &h('3'),
        &nonce,
        1,
        rp_hash(),
        ORIGIN,
        None,
    );
    mit["nonce"] = json!(nonce);
    let r = anfrage_mit(&s, &mut z, &mut e, "person", 2500, &mit, belegt);
    assert_eq!(r.antwort["ergebnis"], "bestaetigt", "{}", r.antwort);
    // counter-check: the slip held, the same chain proves 42
    let mut z = start.clone();
    z.scheine.push(Schein {
        kennung: "as-1-1".into(),
        aktion: "ausrollen".into(),
        paket_sha256: h('2'),
        kern_fassung: 42,
        ab_ms: 0,
        bis_ms: 1,
        bauschein: Some(bauschein(&h('2'), 42, &h('a'))),
        setzt_teile: false,
        teile_vorher: None,
        uebernommen: false,
    });
    assert_eq!(
        nachfuehren(&mut z, &lage, Some(&rueck), &s, &Ed25519),
        Ok(true)
    );
    assert_eq!(z.laufend.kern_fassung, 42);
    assert!(z.scheine[0].uebernommen);
}

#[test]
fn m1_way_back_needs_equal_parts_and_one_open_slip() {
    let s = stamm_von(&stamm_json());
    let a = json!({"op": "kern.zurueck", "ziel_paket_sha256": h('a'), "begruendung": "zurueck"});
    let mut z = dienst_z(stand(&h('b'), 2, &h('2')), Some(stand(&h('a'), 1, &h('1'))));
    let r = anfrage(&s, &mut z, &mut eing(&[]), "orchestrator", 10, &a);
    assert_eq!(r.antwort["code"], "anker.mensch_noetig", "{}", r.antwort);
    assert!(r.ausrollschein.is_none());
    let mut z = dienst_z(stand(&h('b'), 2, &h('1')), Some(stand(&h('a'), 1, &h('1'))));
    let r1 = anfrage(&s, &mut z, &mut eing(&[]), "orchestrator", 10, &a);
    assert_eq!(r1.antwort["ok"], true, "{}", r1.antwort);
    let schein = r1.ausrollschein.expect("slip");
    assert_eq!(schein["daten"]["von_paket_sha256"], json!(h('b')));
    assert_eq!(schein["daten"].as_object().expect("obj").len(), 11);
    let r2 = anfrage(&s, &mut z, &mut eing(&[]), "orchestrator", 11, &a);
    assert_eq!(r2.antwort["code"], "anker.rueckweg", "{}", r2.antwort);
    // after an abort the target is free again
    let k = r1.antwort["kennung"].clone();
    let ab = anfrage(
        &s,
        &mut z,
        &mut eing(&[]),
        "orchestrator",
        12,
        &json!({"op": "kern.abbrechen", "kennung": k}),
    );
    // the slip has no waiting time (wartefrist 0): it can no longer be aborted, so it stays open until bis_ms
    assert_eq!(ab.antwort["code"], "anker.schein_unbekannt");
    let r3 = anfrage(&s, &mut z, &mut eing(&[]), "orchestrator", 10 + 900_000, &a);
    assert_eq!(r3.antwort["ok"], true, "{}", r3.antwort);
}

/// Review 2, NEU-1: the way back of the orchestrator alone needs the parts of the predecessor equal to the parts the
/// service confirmed last; it never resets them. Otherwise a human confirmation of new parts Y could be undone by a way
/// back to a predecessor with X, followed by a confirmation of X.
#[test]
fn neu1_the_way_back_does_not_reset_the_confirmed_parts() {
    let s = stamm_von(&stamm_json());
    let (x, y) = (h('1'), h('2'));
    let mut z = dienst_z(stand(&h('a'), 41, &x), Some(stand(&h('9'), 40, &x)));
    let mut e = eing(&[("p42.deb", h('b')), ("p43.deb", h('c'))]);
    let t0 = 1_800_000_000_000;
    let r = mensch_bestaetigt(
        &s,
        &mut z,
        &mut e,
        t0,
        "p42.deb",
        &bauschein(&h('b'), 42, &y),
        1,
    );
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(z.bestaetigt_teile.as_deref(), Some(y.as_str()));
    let zurueck =
        json!({"op": "kern.zurueck", "ziel_paket_sha256": h('9'), "begruendung": "zurueck"});
    let r = anfrage(&s, &mut z, &mut e, "orchestrator", t0 + 3000, &zurueck);
    assert_eq!(r.antwort["code"], "anker.teile_ausstehend", "{}", r.antwort);
    assert!(r.ausrollschein.is_none());
    assert_eq!(z.bestaetigt_teile.as_deref(), Some(y.as_str()));
    let revert = json!({"op": "kern.bestaetigen", "paket": "p43.deb", "bauschein": bauschein(&h('c'), 43, &x), "begruendung": "revert"});
    let r = anfrage(&s, &mut z, &mut e, "orchestrator", t0 + 4000, &revert);
    assert_eq!(r.antwort["code"], "anker.teile_ausstehend", "{}", r.antwort);
    // a human may go back: the way back then sets the confirmed parts to those of the predecessor
    let a = anfrage(
        &s,
        &mut z,
        &mut e,
        "person",
        t0 + 5000,
        &json!({"op": "nachweis.anfordern", "art": "kern.zurueck", "bezug": h('9')}),
    );
    let nonce = a.antwort["nonce"].as_str().expect("nonce").to_owned();
    let n = assertion("kern.zurueck", &h('9'), &nonce, 2, rp_hash(), ORIGIN, None);
    let mut mit = zurueck.clone();
    mit["nachweis"] = n;
    mit["nonce"] = json!(nonce);
    let r = anfrage(&s, &mut z, &mut e, "person", t0 + 6500, &mit);
    assert_eq!(r.antwort["ok"], true, "{}", r.antwort);
    assert_eq!(z.bestaetigt_teile.as_deref(), Some(x.as_str()));
}

/// Counter-check of NEU-1: with the parts of the predecessor equal to the running and the confirmed parts (or none
/// confirmed yet) the orchestrator goes back alone, and the confirmed parts stay as they were.
#[test]
fn neu1_counter_check_equal_parts_go_back() {
    let s = stamm_von(&stamm_json());
    let (x, y) = (h('1'), h('2'));
    let zurueck =
        json!({"op": "kern.zurueck", "ziel_paket_sha256": h('9'), "begruendung": "zurueck"});
    for bestaetigt in [None, Some(x.clone())] {
        let mut z = dienst_z(stand(&h('a'), 41, &x), Some(stand(&h('9'), 40, &x)));
        z.bestaetigt_teile.clone_from(&bestaetigt);
        let r = anfrage(&s, &mut z, &mut eing(&[]), "orchestrator", 10, &zurueck);
        assert_eq!(r.antwort["ok"], true, "{}", r.antwort);
        assert!(r.ausrollschein.is_some());
        assert_eq!(z.bestaetigt_teile, bestaetigt);
    }
    // one changed part of the predecessor: no way back without a human
    let mut z = dienst_z(stand(&h('a'), 41, &x), Some(stand(&h('9'), 40, &y)));
    z.bestaetigt_teile = Some(x.clone());
    let r = anfrage(&s, &mut z, &mut eing(&[]), "orchestrator", 10, &zurueck);
    assert_eq!(r.antwort["code"], "anker.mensch_noetig", "{}", r.antwort);
    assert_eq!(z.bestaetigt_teile, Some(x));
}

/// M2: at most 16 open challenges per account; old ones fall away and do not count.
#[test]
fn m2_open_challenges_are_limited_and_cleaned() {
    let s = stamm_von(&stamm_json());
    let mut z = dienst_z(stand(&h('a'), 1, &h('1')), None);
    let mut e = eing(&[]);
    let a = json!({"op": "nachweis.anfordern", "art": "kern.zurueck", "bezug": "x".repeat(128)});
    let mut ok = 0;
    for i in 0..5000u64 {
        let r = anfrage(&s, &mut z, &mut e, "person", i, &a);
        if r.antwort["ok"] == true {
            ok += 1;
        } else {
            assert_eq!(r.antwort["code"], "anker.zu_viele");
        }
    }
    assert_eq!(ok, MAX_OFFENE_NONCES);
    assert_eq!(z.offene_nonces.len(), MAX_OFFENE_NONCES);
    assert!(z.offene_nonces.iter().all(|o| o.konto == "person"));
    // another account is not limited by the person
    let r = anfrage(&s, &mut z, &mut e, "orchestrator", 5000, &a);
    assert_eq!(r.antwort["ok"], true);
    // exactly 60000 ms old still counts; one ms later the old ones are gone
    let r = anfrage(&s, &mut z, &mut e, "person", 60_000, &a);
    assert_eq!(r.antwort["code"], "anker.zu_viele");
    let r = anfrage(&s, &mut z, &mut e, "person", 60_001, &a);
    assert_eq!(r.antwort["ok"], true, "{}", r.antwort);
    assert_eq!(z.offene_nonces.len(), MAX_OFFENE_NONCES + 1);
    let r = anfrage(
        &s,
        &mut z,
        &mut e,
        "person",
        200_000,
        &json!({"op": "kern.stand"}),
    );
    assert_eq!(r.antwort["ok"], true);
    assert_eq!(z.offene_nonces, []);
}

/// M2: approvals, slips and aborts past their time leave the state when it is written.
#[test]
fn m2_old_approvals_slips_and_aborts_are_cleaned() {
    let mut z = dienst_z(stand(&h('a'), 1, &h('1')), None);
    z.freigaben = vec![
        anker::zustand::Freigabe {
            art: "a".into(),
            digest: h('d'),
            bis_ms: 100,
            verbraucht: false,
        },
        anker::zustand::Freigabe {
            art: "a".into(),
            digest: h('d'),
            bis_ms: 101,
            verbraucht: true,
        },
    ];
    let schein = |k: &str, bis| Schein {
        kennung: k.into(),
        aktion: "ausrollen".into(),
        paket_sha256: h('b'),
        kern_fassung: 2,
        ab_ms: 0,
        bis_ms: bis,
        bauschein: None,
        setzt_teile: false,
        teile_vorher: None,
        uebernommen: false,
    };
    z.scheine = vec![schein("as-1-1", 100), schein("as-1-2", 101)];
    z.abbrueche = vec!["as-1-1".into(), "as-1-2".into(), "as-1-9".into()];
    let vorher = z.clone();
    dienst::aufraeumen(&mut z, 100, &Liegend::Keiner);
    assert_eq!(z.freigaben.len(), 1);
    assert_eq!(z.scheine.len(), 1);
    assert_eq!(z.abbrueche, ["as-1-2"]);
    // the abort of the slip that lies in `ausrollen/` stays without its slip; a file without a readable id keeps all
    for (liegend, bleiben) in [
        (Liegend::Schein("as-1-1".into()), vec!["as-1-1", "as-1-2"]),
        (Liegend::Schein("as-1-3".into()), vec!["as-1-2"]),
        (Liegend::Unlesbar, vec!["as-1-1", "as-1-2", "as-1-9"]),
    ] {
        let mut z = vorher.clone();
        dienst::aufraeumen(&mut z, 100, &liegend);
        assert_eq!(z.scheine.len(), 1, "{liegend:?}");
        assert_eq!(z.abbrueche, bleiben, "{liegend:?}");
    }
}

/// M3: commands found by `PATH` or through the environment are not bound.
#[test]
fn m3_path_names_and_variables_are_not_absolute() {
    for b in [
        "%gate",
        "/usr/bin/env werkbank-gate",
        "/bin/sh -c werkbank-gate",
        "a:\\gate",
    ] {
        assert!(!absolut(System::Linux, b), "{b}");
        assert!(!absolut(System::Macos, b), "{b}");
    }
    for b in [
        "%USERPROFILE%\\gate.exe",
        "%gate",
        "/usr/bin/env werkbank-gate",
    ] {
        assert!(!absolut(System::Windows, b), "{b}");
    }
}

/// M4: an assertion for another relying party, another origin or across origins does not count.
#[test]
fn m4_assertion_is_bound_to_rp_id_and_origin() {
    let s = stamm_von(&stamm_json());
    let paket = h('b');
    for (rp, origin, cross) in [
        ([0xEE; 32], ORIGIN, None),
        (rp_hash(), "https://evil.example", None),
        (rp_hash(), ORIGIN, Some(true)),
    ] {
        let mut z = dienst_z(stand(&h('a'), 1, &h('1')), None);
        let mut e = eing(&[("p2.deb", paket.clone())]);
        let a = anfrage(
            &s,
            &mut z,
            &mut e,
            "person",
            0,
            &json!({"op": "nachweis.anfordern", "art": "kern.bestaetigen", "bezug": paket}),
        );
        let nonce = a.antwort["nonce"].as_str().expect("nonce").to_owned();
        let n = assertion("kern.bestaetigen", &paket, &nonce, 1, rp, origin, cross);
        let r = anfrage(
            &s,
            &mut z,
            &mut e,
            "person",
            1500,
            &json!({"op": "kern.bestaetigen", "paket": "p2.deb",
            "bauschein": bauschein(&paket, 2, &h('1')), "begruendung": "x", "nachweis": n, "nonce": nonce}),
        );
        assert_eq!(
            r.antwort["code"], "anker.nachweis_ungueltig",
            "{origin} {cross:?}"
        );
    }
    // crossOrigin false counts like a missing one
    let mut z = dienst_z(stand(&h('a'), 1, &h('1')), None);
    let mut e = eing(&[("p2.deb", paket.clone())]);
    let a = anfrage(
        &s,
        &mut z,
        &mut e,
        "person",
        0,
        &json!({"op": "nachweis.anfordern", "art": "kern.bestaetigen", "bezug": paket}),
    );
    let nonce = a.antwort["nonce"].as_str().expect("nonce").to_owned();
    let n = assertion(
        "kern.bestaetigen",
        &paket,
        &nonce,
        1,
        rp_hash(),
        ORIGIN,
        Some(false),
    );
    let r = anfrage(
        &s,
        &mut z,
        &mut e,
        "person",
        1500,
        &json!({"op": "kern.bestaetigen", "paket": "p2.deb",
        "bauschein": bauschein(&paket, 2, &h('1')), "begruendung": "x", "nachweis": n, "nonce": nonce}),
    );
    assert_eq!(r.antwort["ok"], true, "{}", r.antwort);
}

// ---- rollout

struct P {
    stamm: Vec<u8>,
    schein: Vec<u8>,
    groesse: Option<u64>,
    jetzt: u64,
    rc: Vec<i32>,
    aufrufe: Vec<(String, Vec<String>)>,
}
impl Konten for P {
    fn art(&self, n: &str) -> KontoArt {
        K.art(n)
    }
}
impl Ablage for P {
    fn system(&self) -> System {
        System::Linux
    }
    fn rechte(&self, _p: &str) -> Option<Rechte> {
        Some(Rechte {
            besitzer: "root".into(),
            schreibbar: vec!["root".into()],
            lesbar: vec![],
            verweis: false,
            vorfahren_ok: true,
        })
    }
    fn lies(&self, _p: &str, _g: usize) -> Option<Vec<u8>> {
        Some(self.stamm.clone())
    }
}
impl APlattform for P {
    fn jetzt_ms(&self) -> u64 {
        self.jetzt
    }
    fn schein_oeffnen(&mut self) -> Option<ScheinDatei> {
        Some(ScheinDatei {
            besitzer: "anker".into(),
            regulaer: true,
            verweis: false,
            groesse: self.groesse.unwrap_or(self.schein.len() as u64),
            bytes: self.schein.clone(),
        })
    }
    fn abgebrochen(&self, _k: &str) -> bool {
        false
    }
    fn paket_kopieren(&mut self, sha: &str) -> Option<String> {
        Some(sha.into())
    }
    fn kopie_pfad(&self, sha: &str) -> String {
        format!("/k/{sha}")
    }
    fn starte(&mut self, a: &Aufruf) -> i32 {
        self.aufrufe.push((a.programm.into(), a.argumente.clone()));
        let i = self.aufrufe.len() - 1;
        self.rc.get(i).copied().unwrap_or(0)
    }
}

fn p(schein: Vec<u8>, jetzt: u64, rc: Vec<i32>) -> P {
    P {
        stamm: serde_json::to_vec(&stamm_json()).expect("json"),
        schein,
        groesse: None,
        jetzt,
        rc,
        aufrufe: vec![],
    }
}

fn ausrollschein(mehr: &[(&str, Value)]) -> Vec<u8> {
    let mut d = Map::new();
    for (k, w) in [
        ("art", json!("ausrollschein")),
        ("fassung", json!(1)),
        ("kennung", json!("as-1-1")),
        ("aktion", json!("ausrollen")),
        ("paket_sha256", json!(h('b'))),
        ("kern_fassung", json!(2)),
        ("ab_ms", json!(100)),
        ("bis_ms", json!(1_000_000)),
        ("bauschein", bauschein(&h('b'), 2, &h('1'))),
    ] {
        d.insert(k.into(), w);
    }
    for (k, w) in mehr {
        d.insert((*k).into(), w.clone());
    }
    kanon(&unterschreiben(d, &ank()).expect("signed"))
        .expect("canonical")
        .into_bytes()
}

fn za() -> Ausroller {
    Ausroller {
        hoechste_fassung: 1,
        laufend: Kurzstand {
            paket_sha256: h('a'),
            kern_fassung: 1,
        },
        vorgaenger: None,
        archiv: vec![],
        verbraucht: vec![],
    }
}

/// M5: a failed reinstallation in A11 ends with exit 70, and the slip is used: the next run refuses it.
#[test]
fn m5_failed_reinstallation_is_70_and_the_slip_is_used() {
    let schein = ausrollschein(&[]);
    let mut p1 = p(schein.clone(), 500, vec![0, 1, 1]);
    let e = ausroller::ausrollen(&mut p1, &Ed25519, &[] as &[OsString], Some(&za()));
    assert_eq!((e.exit, e.code), (70, Some(Code::Intern)));
    assert_eq!(p1.aufrufe.len(), 3);
    assert_eq!(
        e.zustand.as_ref().expect("state").laufend.paket_sha256,
        h('a')
    );
    assert_eq!(e.zustand.as_ref().expect("state").verbraucht, ["as-1-1"]);
    assert_eq!(e.zeilen.len(), 1);
    let mut p2 = p(schein.clone(), 600, vec![0, 0]);
    let e2 = ausroller::ausrollen(&mut p2, &Ed25519, &[] as &[OsString], e.zustand.as_ref());
    assert_eq!(e2.code, Some(Code::ScheinVerbraucht));
    assert_eq!(p2.aufrufe, []);
    // a red check with a good reinstallation and a failed installer use the slip as well
    for rc in [vec![0, 1, 0], vec![1]] {
        let mut p3 = p(schein.clone(), 500, rc);
        let e3 = ausroller::ausrollen(&mut p3, &Ed25519, &[] as &[OsString], Some(&za()));
        assert_eq!(e3.zustand.as_ref().expect("state").verbraucht, ["as-1-1"]);
    }
    // before A10 nothing is used
    let mut p4 = p(schein, 50, vec![]);
    let e4 = ausroller::ausrollen(&mut p4, &Ed25519, &[] as &[OsString], Some(&za()));
    assert_eq!(e4.code, Some(Code::Wartet));
    assert_eq!(
        e4.zustand.as_ref().expect("state").verbraucht,
        Vec::<String>::new()
    );
}

/// M1 at the rollout: a slip of the way back names the running version it started from.
#[test]
fn m1_rollout_checks_the_start_of_the_way_back() {
    let zurueck = |von: Option<&str>| {
        let mut mehr = vec![
            ("aktion", json!("zurueck")),
            ("paket_sha256", json!(h('a'))),
            ("kern_fassung", json!(1)),
            ("bauschein", bauschein(&h('a'), 1, &h('1'))),
        ];
        if let Some(v) = von {
            mehr.push(("von_paket_sha256", json!(v)));
        }
        ausrollschein(&mehr)
    };
    let z = Ausroller {
        hoechste_fassung: 2,
        laufend: Kurzstand {
            paket_sha256: h('b'),
            kern_fassung: 2,
        },
        vorgaenger: Some(Kurzstand {
            paket_sha256: h('a'),
            kern_fassung: 1,
        }),
        archiv: vec![],
        verbraucht: vec![],
    };
    let lauf = |s: Vec<u8>| {
        ausroller::ausrollen(
            &mut p(s, 500, vec![]),
            &Ed25519,
            &[] as &[OsString],
            Some(&z),
        )
    };
    assert_eq!(lauf(zurueck(Some(&h('b')))).code, None);
    assert_eq!(lauf(zurueck(Some(&h('c')))).code, Some(Code::Rueckweg));
    assert_eq!(lauf(zurueck(None)).code, Some(Code::ScheinForm));
    assert_eq!(lauf(zurueck(Some("B"))).code, Some(Code::ScheinForm));
    // a slip to roll out carries no such field
    assert_eq!(
        lauf(ausrollschein(&[("von_paket_sha256", json!(h('a')))])).code,
        Some(Code::ScheinForm)
    );
}

/// N5: A3 checks the bytes read, not only the reported size.
#[test]
fn n5_the_read_bytes_count() {
    let mut gross = ausrollschein(&[]);
    gross.resize(65_537, b' ');
    let mut p1 = p(gross, 500, vec![]);
    p1.groesse = Some(10);
    let e = ausroller::ausrollen(&mut p1, &Ed25519, &[] as &[OsString], Some(&za()));
    assert_eq!(e.code, Some(Code::ScheinForm));
    // exactly 65 536 bytes read are still allowed: the slip runs as without the padding
    let mut genau = ausrollschein(&[]);
    genau.resize(65_536, b' ');
    let mut p2 = p(genau, 500, vec![]);
    p2.groesse = Some(10);
    let mut p3 = p(ausrollschein(&[]), 500, vec![]);
    p3.groesse = Some(10);
    let e2 = ausroller::ausrollen(&mut p2, &Ed25519, &[] as &[OsString], Some(&za()));
    let e3 = ausroller::ausrollen(&mut p3, &Ed25519, &[] as &[OsString], Some(&za()));
    assert_ne!(e2.code, Some(Code::ScheinForm));
    assert_eq!(e2.code, e3.code);
}

/// M6: `paket` is a name in the inbox; a path never reaches the platform, even before the permission.
#[test]
fn m6_package_name_is_checked_before_the_inbox() {
    let s = stamm_von(&stamm_json());
    for name in [
        "../geheim/anker.key",
        "..",
        ".",
        "/etc/shadow",
        "a/b",
        "",
        &"k".repeat(129),
        "a b",
        "ä",
    ] {
        let mut z = dienst_z(stand(&h('a'), 1, &h('1')), None);
        let mut e = eing(&[]);
        let a =
            json!({"op": "kern.bestaetigen", "paket": name, "bauschein": {}, "begruendung": "x"});
        let r = anfrage(&s, &mut z, &mut e, "person", 1, &a);
        assert_eq!(r.antwort["code"], "anker.eingabe_ungueltig", "{name}");
        assert!(e.1.is_empty(), "{name}");
    }
    let mut z = dienst_z(stand(&h('a'), 1, &h('1')), None);
    let mut e = eing(&[]);
    let a = json!({"op": "kern.bestaetigen", "paket": "kern_42.v1-a.deb", "bauschein": {}, "begruendung": "x"});
    anfrage(&s, &mut z, &mut e, "orchestrator", 1, &a);
    assert_eq!(e.1, ["kern_42.v1-a.deb"]);
    // without a proof another account does not reach the inbox either (finding N1 of the review of the platform)
    let mut e = eing(&[]);
    let r = anfrage(&s, &mut z, &mut e, "person", 1, &a);
    assert_eq!(r.antwort["code"], "anker.nachweis_fehlt");
    assert!(e.1.is_empty(), "no access to the inbox");
}

/// N1: numbers above 2^53 - 1 in a signed field or in the root file are refused.
#[test]
fn n1_unsafe_numbers_are_refused() {
    let gross = 9_007_199_254_740_993_u64;
    let b = bauschein(&h('b'), 2, &h('1'));
    let mut hand = b["daten"].clone();
    hand["kern_fassung"] = json!(gross);
    let sig = bau().signiere(kanon(&hand).expect("canonical").as_bytes());
    let roh = json!({"daten": hand, "signatur": sig});
    let liste = BTreeMap::from([("bau-1".to_owned(), bau().oeffentlich())]);
    assert!(!signiert(&roh, &liste, &Ed25519));
    assert_eq!(dienst::bauschein_form(&roh), None);
    let mut v = stamm_json();
    v["wartefrist_ms"] = json!(u64::MAX);
    assert_eq!(
        stamm::lies(&serde_json::to_vec(&v).expect("json"), &K),
        Err(Code::StammUngueltig)
    );
}

/// N2: one public key in two roles is no valid root file.
#[test]
fn n2_one_key_in_two_roles_is_refused() {
    let mut v = stamm_json();
    v["schluessel"]["bau"]["bau-1"] = json!(b64(&ank().oeffentlich()));
    assert_eq!(
        stamm::lies(&serde_json::to_vec(&v).expect("json"), &K),
        Err(Code::StammUngueltig)
    );
    let mut v = stamm_json();
    v["geraete"]["g-2"] = json!({"person": format!("ps_{}", "1".repeat(32)), "schluessel": b64(&ank().oeffentlich())});
    assert_eq!(
        stamm::lies(&serde_json::to_vec(&v).expect("json"), &K),
        Err(Code::StammUngueltig)
    );
}

/// The two new fields of the state are required: a state without one of them is refused (decision for H1 and M2).
#[test]
fn state_without_the_new_fields_is_refused() {
    let z = dienst_z(stand(&h('a'), 1, &h('1')), None);
    let mut v = serde_json::to_value(&z).expect("json");
    assert_eq!(v["bestaetigt_teile"], Value::Null);
    assert!(serde_json::from_value::<Dienst>(v.clone()).is_ok());
    v.as_object_mut().expect("obj").remove("bestaetigt_teile");
    assert!(serde_json::from_value::<Dienst>(v).is_err());
    let mut v = serde_json::to_value(&z).expect("json");
    v["offene_nonces"] = json!([{"nonce": "0".repeat(32), "art": "kern.zurueck", "bezug": "x", "ausgestellt_ms": 1}]);
    assert!(serde_json::from_value::<Dienst>(v.clone()).is_err());
    v["offene_nonces"][0]["konto"] = json!("person");
    assert!(serde_json::from_value::<Dienst>(v).is_ok());
}
