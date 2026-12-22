//! `mcp.anfragen`, `mcp.stand` and `mcp.einloesen` of `brain_mensch` (version 2, sections 3 to 5; addendum 17.12.2026 of
//! section 14.1). The core replays the steps of the visible cases of version 2 that this build covers and compares answer
//! and line byte for byte; the settings of the cases lose the block `stelle` and the list `zweite_person`, which this build
//! does not read (the field `zweite_person` of the input stands in for the duty of a second person).
#![allow(
    clippy::many_single_char_names,
    reason = "case, state, step and time are short names in the replay helpers"
)]

use std::path::PathBuf;

use serde_json::{Map, Value, json};

use crate::{Aufrufer, Ereignis, PrueferH1, Vorgang, Zustand, entscheide, laden};

pub(crate) fn fall(name: &str) -> Value {
    let pfad = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../spec/stelle/fassung2/faelle")
        .join(format!("{name}.json"));
    serde_json::from_str(&std::fs::read_to_string(pfad).expect("case")).expect("JSON")
}

pub(crate) fn schluessel(hex: &str) -> [u8; 32] {
    let mut k = [0u8; 32];
    for (i, b) in k.iter_mut().enumerate() {
        *b = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).expect("hex");
    }
    k
}

/// The state of the case: its settings without what this build does not read, its checker `h1`, its load time.
pub(crate) fn geladen(f: &Value) -> Zustand {
    geladen_um(f, f["laden_ms"].as_i64().expect("laden_ms"))
}

/// The state of the case loaded at `laden_ms` (a restart keeps settings and keys): `schluessel_hex` for `mensch`,
/// `schluessel_bm_hex` for `brain_mensch`.
pub(crate) fn geladen_um(f: &Value, laden_ms: i64) -> Zustand {
    let k = schluessel(f["pruefer"]["schluessel_hex"].as_str().expect("key"));
    let bm = schluessel(f["pruefer"]["schluessel_bm_hex"].as_str().expect("key bm"));
    mit_schluesseln_um(f, laden_ms, k, Some(bm))
}

/// The state of the case with the key `mensch` for every operation of `mensch` and the key `bm` (or none) for `mcp.handeln`
/// of `brain_mensch`.
fn mit_schluesseln(f: &Value, mensch: [u8; 32], bm: Option<[u8; 32]>) -> Zustand {
    mit_schluesseln_um(f, f["laden_ms"].as_i64().expect("laden_ms"), mensch, bm)
}

fn mit_schluesseln_um(f: &Value, laden_ms: i64, mensch: [u8; 32], bm: Option<[u8; 32]>) -> Zustand {
    let mut e: Map<String, Value> =
        serde_json::from_str(f["einstellungen"]["text"].as_str().expect("text")).expect("JSON");
    e.remove("stelle");
    for server in e["mcp"].as_object_mut().expect("mcp").values_mut() {
        let server = server.as_object_mut().expect("server");
        server.remove("zweite_person");
        // the cases of version 2 predate the release of the inventory (section 21); their servers count as released
        server.insert("inventar_freigegeben".to_owned(), Value::Bool(true));
    }
    let z = laden(
        Value::Object(e).to_string().as_bytes(),
        laden_ms,
        Box::new(PrueferH1::neu(mensch)),
    )
    .expect("load");
    match bm {
        Some(k) => z.mit_pruefer_bm(Box::new(PrueferH1::neu(k))),
        None => z,
    }
}

fn aufrufer(text: &str) -> Aufrufer {
    match text {
        "kern" => Aufrufer::Kern,
        "hub" => Aufrufer::Hub,
        "mensch" => Aufrufer::Mensch,
        "brain_mensch" => Aufrufer::BrainMensch,
        andere => panic!("kind {andere}"),
    }
}

/// Replays the steps of the case, except the steps of the kind `brain` (not built), with `aendern` on each input. Each answer
/// must equal the expected one; with `zeilen` also each line, byte for byte.
pub(crate) fn nachspielen(name: &str, zeilen: bool, aendern: &dyn Fn(usize, &mut Value)) -> usize {
    let f = fall(name);
    let mut z = geladen(&f);
    let mut gespielt = 0;
    for (i, s) in f["schritte"].as_array().expect("steps").iter().enumerate() {
        // a restart: a new core with the same settings and keys, loaded at the time of the step (nonces and sessions gone)
        if let Some(laden_ms) = s["neustart"]["laden_ms"].as_i64() {
            z = geladen_um(&f, laden_ms);
            continue;
        }
        if s["aufrufer"] == "brain" {
            continue;
        }
        let mut eingabe = s["eingabe"].clone();
        aendern(i, &mut eingabe);
        let ereignis = Ereignis {
            aufrufer: aufrufer(s["aufrufer"].as_str().expect("kind")),
            vorgang: Vorgang::aus_name(s["vorgang"].as_str().expect("op"), eingabe).expect("op"),
        };
        let r = entscheide(&z, &ereignis, s["jetzt_ms"].as_i64().expect("time"));
        assert_eq!(
            r.antwort.json(),
            s["erwartet"]["antwort"],
            "{name} step {i}"
        );
        let erwartet = s["erwartet"]["zeilen"].as_array().expect("lines");
        if zeilen && !erwartet.is_empty() {
            let erste: Value =
                serde_json::from_str(erwartet[0]["text"].as_str().expect("text")).expect("JSON");
            let texte = r
                .zeilen_texte(erste["vorher"].as_str().expect("vorher"))
                .expect("lines");
            let soll: Vec<&str> = erwartet
                .iter()
                .map(|z| z["text"].as_str().expect("text"))
                .collect();
            assert_eq!(texte, soll, "{name} step {i}");
        }
        z = r.zustand;
        gespielt += 1;
    }
    gespielt
}

/// The human lowers with her own proof, without a release and also without a session: answer and line of version 2.
#[test]
fn brain_mensch_senkt_ohne_freigabe_wie_fassung_2() {
    assert_eq!(nachspielen("mensch-senkt-pflicht-aus", true, &|_, _| {}), 3);
}

/// The reasons of version 2: no proof, a wrong proof, a foreign pseudonym, a nonce without a proof, a used nonce, another
/// server, a proof from the hub, a decision by `brain_mensch`.
#[test]
fn brain_mensch_gruende_wie_fassung_2() {
    assert_eq!(
        nachspielen("mensch-und-modell-gruende", false, &|_, _| {}),
        10
    );
}

/// With the duty of a second person (here through the field of the input): the request is open, the same person does not
/// release, another one does; `stand` and `einloesen` name both persons, and only `brain_mensch` sees the request.
#[test]
fn brain_mensch_mit_zweiter_person_wie_fassung_2() {
    let f = fall("mensch-senkt-pflicht-an");
    let bm = schluessel(f["pruefer"]["schluessel_bm_hex"].as_str().expect("key bm"));
    // the field is part of the challenge (addendum 17.12.2026): set it, then sign the frame again with the key of the case
    let gespielt = nachspielen("mensch-senkt-pflicht-an", false, &|i, e| {
        if i == 1 {
            e["zweite_person"] = json!(true);
            signieren(&bm, e);
        }
    });
    assert_eq!(gespielt, 6);
}

/// A request of the hub stays the hub's: `brain_mensch` does not see it, and the answers of the hub keep the form of
/// version 1 (no field of version 2).
#[test]
fn eine_anfrage_gehoert_zur_art_die_sie_stellte() {
    let f = fall("mensch-senkt-pflicht-aus");
    let z = geladen(&f);
    let start = &f["schritte"][0];
    let schritt = |z: &Zustand, art: Aufrufer, op: &str, eingabe: Value, t: i64| {
        let e = Ereignis {
            aufrufer: art,
            vorgang: Vorgang::aus_name(op, eingabe).expect("op"),
        };
        entscheide(z, &e, t)
    };
    let t = start["jetzt_ms"].as_i64().expect("time");
    let z = schritt(
        &z,
        Aufrufer::Kern,
        "sitzung.starten",
        start["eingabe"].clone(),
        t,
    )
    .zustand;
    let r = schritt(
        &z,
        Aufrufer::Hub,
        "mcp.anfragen",
        json!({"argumente": {"id": 1}, "frist_ms": 60000, "person": format!("ps_{}1", "0".repeat(31)),
               "server": "tickets", "sitzung": "s-1", "vorschau": null, "werkzeug": "update"}),
        t + 1,
    );
    let a = r.antwort.json();
    assert_eq!(a["ergebnis"], "offen");
    assert!(a.get("entscheidend").is_none(), "{a}");
    let kennung = json!({"anfrage": a["anfrage"]});
    let fremd = schritt(
        &r.zustand,
        Aufrufer::BrainMensch,
        "mcp.stand",
        kennung.clone(),
        t + 2,
    );
    assert_eq!(fremd.antwort.json()["code"], "stelle.anfrage_unbekannt");
    let eigen = schritt(&r.zustand, Aufrufer::Hub, "mcp.stand", kennung, t + 2);
    assert_eq!(
        eigen.antwort.json(),
        json!({"ok": true, "ergebnis": "stand", "anfrage": a["anfrage"], "zustand": "offen",
               "frist_bis_ms": a["frist_bis_ms"]})
    );
    // `sitzung: null` and a proof stay invalid for the hub (version 2, section 4, stage 3)
    let ohne = schritt(
        &r.zustand,
        Aufrufer::Hub,
        "mcp.anfragen",
        json!({"argumente": {"id": 1}, "frist_ms": 60000, "person": format!("ps_{}1", "0".repeat(31)),
               "server": "tickets", "sitzung": null, "vorschau": null, "werkzeug": "update"}),
        t + 3,
    );
    assert_eq!(ohne.antwort.json()["code"], "stelle.eingabe_ungueltig");
}

/// Stage 2: `brain_mensch` may call `person.pseudonym` and the three operations of a request, nothing else.
#[test]
fn brain_mensch_darf_genau_vier_vorgaenge() {
    for (name, erlaubt) in [
        ("person.pseudonym", true),
        ("mcp.anfragen", true),
        ("mcp.stand", true),
        ("mcp.einloesen", true),
        ("mcp.entscheiden", false),
        ("mcp.offene", false),
        ("sitzung.starten", false),
        ("ablauf.pruefen", false),
        ("worker.anfordern", false),
        ("entwurf.abnehmen", false),
    ] {
        let v = Vorgang::aus_name(name, json!({})).expect("op");
        assert_eq!(v.zugelassen(Aufrufer::BrainMensch), erlaubt, "{name}");
    }
    // the hub keeps its three operations, `brain` gets none in this build
    for name in ["mcp.anfragen", "mcp.stand", "mcp.einloesen"] {
        let v = Vorgang::aus_name(name, json!({})).expect("op");
        assert!(v.zugelassen(Aufrufer::Hub), "{name}");
        assert!(!v.zugelassen(Aufrufer::Brain), "{name}");
    }
}

// ---- addendum 17.12.2026 after the security review ----

pub(crate) const BRUECKE: [u8; 32] = [0x11; 32];
pub(crate) const BM: [u8; 32] = [0x22; 32];

/// One event on a state.
pub(crate) fn ein(z: &Zustand, art: Aufrufer, op: &str, eingabe: Value, t: i64) -> crate::Ergebnis {
    let e = Ereignis {
        aufrufer: art,
        vorgang: Vorgang::aus_name(op, eingabe).expect("op"),
    };
    entscheide(z, &e, t)
}

/// The state of `mensch-senkt-pflicht-aus` after the start of session `s-1`, with these keys; and the time of the start.
pub(crate) fn gestartet(mensch: [u8; 32], bm: Option<[u8; 32]>) -> (Zustand, i64) {
    let f = fall("mensch-senkt-pflicht-aus");
    let start = &f["schritte"][0];
    let t = start["jetzt_ms"].as_i64().expect("time");
    let z = ein(
        &mit_schluesseln(&f, mensch, bm),
        Aufrufer::Kern,
        "sitzung.starten",
        start["eingabe"].clone(),
        t,
    )
    .zustand;
    (z, t)
}

/// The request of step 1 of `mensch-senkt-pflicht-aus` with `aendern`, then signed with `schluessel` (`mcp.handeln`).
pub(crate) fn handeln(schluessel: &[u8; 32], aendern: &dyn Fn(&mut Value)) -> Value {
    let f = fall("mensch-senkt-pflicht-aus");
    let mut e = f["schritte"][1]["eingabe"].clone();
    // valid for the steps right after the start (`t + 1`, `t + 2`)
    let t = f["schritte"][0]["jetzt_ms"].as_i64().expect("time");
    e["bis_ms"] = json!(t + 1 + crate::HANDELN_FENSTER_MS);
    aendern(&mut e);
    signieren(schluessel, &mut e);
    e
}

/// Signs the frame `mcp.handeln` with `schluessel` (replaces `nachweis`).
pub(crate) fn signieren(schluessel: &[u8; 32], e: &mut Value) {
    let bytes = crate::herausforderung_handeln(e, &super::digest(e));
    let person = e["person"].as_str().expect("person").to_owned();
    e["nachweis"] = json!(crate::nachweis_h1(schluessel, &person, &bytes));
}

/// H1: `mcp.handeln` of `brain_mensch` is checked only with `schluessel_h1_bm`, every operation of `mensch` only with
/// `schluessel_h1`. A proof with the key of the bridge fails at `brain_mensch`, one with the key of `braind` fails at `mensch`;
/// without the second key every request of `brain_mensch` is refused.
#[test]
fn getrennte_schluessel_fuer_bruecke_und_braind() {
    let (z, t) = gestartet(BRUECKE, Some(BM));
    let nein = |a: &crate::Ergebnis| a.antwort.json()["code"].clone();
    // the key of the bridge at `brain_mensch`: refused; the own key: lowered without a release
    let r = ein(
        &z,
        Aufrufer::BrainMensch,
        "mcp.anfragen",
        handeln(&BRUECKE, &|_| {}),
        t + 1,
    );
    assert_eq!(nein(&r), "stelle.nachweis_ungueltig");
    let r = ein(
        &z,
        Aufrufer::BrainMensch,
        "mcp.anfragen",
        handeln(&BM, &|_| {}),
        t + 1,
    );
    assert_eq!(r.antwort.json()["ergebnis"], "ohne_freigabe");
    // the key of `braind` at `mensch`: an open request of the hub, released with each key
    let hub = json!({"argumente": {"id": 1}, "frist_ms": 60000, "person": format!("ps_{}1", "0".repeat(31)),
                     "server": "tickets", "sitzung": "s-1", "vorschau": null, "werkzeug": "update"});
    let offen = ein(&z, Aufrufer::Hub, "mcp.anfragen", hub.clone(), t + 1);
    let anfrage = offen.antwort.json()["anfrage"]
        .as_str()
        .expect("request")
        .to_owned();
    let entscheiden = |k: &[u8; 32]| {
        let h = crate::herausforderung(&anfrage, &super::digest(&hub), "erteilen", None);
        json!({"anfrage": anfrage, "entscheidung": "erteilen",
               "nachweis": crate::nachweis_h1(k, &format!("ps_{}a", "0".repeat(31)), &h)})
    };
    let r = ein(
        &offen.zustand,
        Aufrufer::Mensch,
        "mcp.entscheiden",
        entscheiden(&BM),
        t + 2,
    );
    assert_eq!(nein(&r), "stelle.nachweis_ungueltig");
    let r = ein(
        &offen.zustand,
        Aufrufer::Mensch,
        "mcp.entscheiden",
        entscheiden(&BRUECKE),
        t + 2,
    );
    assert_eq!(
        r.antwort.json()["ergebnis"],
        "erteilt",
        "{}",
        r.antwort.json()
    );
    // without `schluessel_h1_bm`: refused even with the key of the bridge (fail closed)
    let (ohne, t) = gestartet(BRUECKE, None);
    for k in [&BRUECKE, &BM] {
        let r = ein(
            &ohne,
            Aufrufer::BrainMensch,
            "mcp.anfragen",
            handeln(k, &|_| {}),
            t + 1,
        );
        assert_eq!(nein(&r), "stelle.nachweis_ungueltig");
    }
}

/// M1: a waiting request (`zweite_person`) without a session is refused for now; with a session it stays open.
#[test]
fn zweite_person_braucht_vorerst_eine_sitzung() {
    let (z, t) = gestartet(BRUECKE, Some(BM));
    let ohne = handeln(&BM, &|e| {
        e["sitzung"] = Value::Null;
        e["zweite_person"] = json!(true);
    });
    let r = ein(&z, Aufrufer::BrainMensch, "mcp.anfragen", ohne, t + 1);
    assert_eq!(r.antwort.json()["code"], "stelle.eingabe_ungueltig");
    let mit = handeln(&BM, &|e| e["zweite_person"] = json!(true));
    let r = ein(&z, Aufrufer::BrainMensch, "mcp.anfragen", mit, t + 1);
    assert_eq!(r.antwort.json()["ergebnis"], "offen");
    // without `zweite_person` a request without a session still lowers
    let r = ein(
        &z,
        Aufrufer::BrainMensch,
        "mcp.anfragen",
        handeln(&BM, &|e| e["sitzung"] = Value::Null),
        t + 1,
    );
    assert_eq!(r.antwort.json()["ergebnis"], "ohne_freigabe");
}

/// M2: stage 4.0 also for the hub: the server `brain` gives `stelle.server_nicht_erlaubt` (version 2, section 4.4).
#[test]
fn der_hub_fragt_den_server_brain_nie() {
    let (z, t) = gestartet(BRUECKE, Some(BM));
    let eingabe = json!({"argumente": {"id": 1}, "frist_ms": 60000, "person": format!("ps_{}1", "0".repeat(31)),
                         "server": "brain", "sitzung": "s-1", "vorschau": null, "werkzeug": "brain_senken"});
    let r = ein(&z, Aufrufer::Hub, "mcp.anfragen", eingabe.clone(), t + 1);
    assert_eq!(r.antwort.json()["code"], "stelle.server_nicht_erlaubt");
    // the same request at another server is the hub's as before
    let mut tickets = eingabe;
    tickets["server"] = json!("tickets");
    tickets["werkzeug"] = json!("update");
    let r = ein(&z, Aufrufer::Hub, "mcp.anfragen", tickets, t + 1);
    assert_eq!(r.antwort.json()["ergebnis"], "offen");
}

/// N3: the proof comes before the session and before `lesend`: without a valid proof neither an unknown session nor a reading
/// tool shows.
#[test]
fn der_nachweis_kommt_vor_sitzung_und_lesend() {
    let (z, t) = gestartet(BRUECKE, Some(BM));
    let fremd = |e: &mut Value| e["sitzung"] = json!("s-9");
    let lesend = |e: &mut Value| e["werkzeug"] = json!("brain_suche");
    for aendern in [&fremd as &dyn Fn(&mut Value), &lesend] {
        let r = ein(
            &z,
            Aufrufer::BrainMensch,
            "mcp.anfragen",
            handeln(&BRUECKE, aendern),
            t + 1,
        );
        assert_eq!(r.antwort.json()["code"], "stelle.nachweis_ungueltig");
    }
    // with a valid proof the session and the reading tool answer as before
    let r = ein(
        &z,
        Aufrufer::BrainMensch,
        "mcp.anfragen",
        handeln(&BM, &fremd),
        t + 1,
    );
    assert_eq!(r.antwort.json()["code"], "stelle.sitzung_unbekannt");
    let r = ein(
        &z,
        Aufrufer::BrainMensch,
        "mcp.anfragen",
        handeln(&BM, &lesend),
        t + 1,
    );
    assert_eq!(r.antwort.json()["ergebnis"], "lesend");
}

// ---- addendum 17.12.2026: N1 and N2 ----

/// N1, N2 as in version 2: `bis_ms` out of its window, a changed `frist_ms`, `vorschau` or `zweite_person`, the key of the bridge
/// and a missing `bis_ms`; a proof with the key of `brain_mensch` does not hold for `mensch`.
#[test]
fn der_nachweis_bindet_zeit_und_rahmen_wie_fassung_2() {
    assert_eq!(
        nachspielen("mensch-nachweis-bindet-zeit-und-rahmen", false, &|_, _| {}),
        14
    );
}

/// N1: a valid frame accepted before a restart of the point is refused after it (new core, same key, nonces gone); a new proof
/// after the load holds. Answers and lines as in version 2.
#[test]
fn ein_nachweis_gilt_nach_einem_neustart_nicht_wieder() {
    assert_eq!(
        nachspielen("mensch-nachweis-nach-neustart", true, &|_, _| {}),
        4
    );
    // the same frame twice, directly: accepted in the first load, refused in the second
    let f = fall("mensch-nachweis-nach-neustart");
    let schritte = f["schritte"].as_array().expect("steps");
    let rahmen = schritte[1]["eingabe"].clone();
    let vorher = ein(
        &geladen(&f),
        Aufrufer::BrainMensch,
        "mcp.anfragen",
        rahmen.clone(),
        schritte[1]["jetzt_ms"].as_i64().expect("time"),
    );
    assert_eq!(vorher.antwort.json()["ergebnis"], "ohne_freigabe");
    let neu = geladen_um(
        &f,
        schritte[2]["neustart"]["laden_ms"].as_i64().expect("load"),
    );
    let nachher = ein(
        &neu,
        Aufrufer::BrainMensch,
        "mcp.anfragen",
        rahmen,
        schritte[3]["jetzt_ms"].as_i64().expect("time"),
    );
    assert_eq!(nachher.antwort.json()["code"], "stelle.nachweis_ungueltig");
}

/// N2: each field of the frame outside the arguments is part of the challenge; changing one after signing makes the proof
/// invalid. The same change signed again holds (with a session, since a waiting request needs one for now).
#[test]
fn jedes_feld_des_rahmens_steht_in_der_herausforderung() {
    let (z, t) = gestartet(BRUECKE, Some(BM));
    let aenderungen: [(&str, Value); 4] = [
        ("frist_ms", json!(30_000)),
        ("vorschau", json!("andere Vorschau")),
        ("zweite_person", json!(true)),
        ("bis_ms", json!(t + 2 + crate::HANDELN_FENSTER_MS)),
    ];
    for (feld, wert) in aenderungen {
        let mut e = handeln(&BM, &|_| {});
        e[feld] = wert.clone();
        let r = ein(&z, Aufrufer::BrainMensch, "mcp.anfragen", e.clone(), t + 2);
        assert_eq!(
            r.antwort.json()["code"],
            "stelle.nachweis_ungueltig",
            "{feld}"
        );
        signieren(&BM, &mut e);
        let r = ein(&z, Aufrufer::BrainMensch, "mcp.anfragen", e, t + 2);
        assert_eq!(
            r.antwort.json()["ok"],
            true,
            "{feld} signed again: {}",
            r.antwort.json()
        );
    }
}

/// Addendum 17.12.2026, floor of the chain: the clock went back over a restart, the new load lies before the acceptance. The
/// time of the last line of the chain (here the line of the acceptance) keeps the old proof invalid. Counter-check: without
/// the floor the same frame holds again.
#[test]
fn ein_nachweis_gilt_nach_einem_neustart_mit_zurueckgestellter_uhr_nicht_wieder() {
    let f = fall("mensch-nachweis-nach-neustart");
    let schritte = f["schritte"].as_array().expect("steps");
    let rahmen = schritte[1]["eingabe"].clone();
    let angenommen = schritte[1]["jetzt_ms"].as_i64().expect("time");
    let r = ein(
        &geladen(&f),
        Aufrufer::BrainMensch,
        "mcp.anfragen",
        rahmen.clone(),
        angenommen,
    );
    assert_eq!(r.antwort.json()["ergebnis"], "ohne_freigabe");
    assert_eq!(
        r.zeit_ms, angenommen,
        "the time of the line of the acceptance"
    );
    // the restart with the clock 500 ms before the acceptance, the frame again 500 ms after it
    let zurueck = angenommen - 500;
    let mit_boden = geladen_um(&f, zurueck).mit_kette_ms(r.zeit_ms);
    let nachher = ein(
        &mit_boden,
        Aufrufer::BrainMensch,
        "mcp.anfragen",
        rahmen.clone(),
        angenommen + 500,
    );
    assert_eq!(nachher.antwort.json()["code"], "stelle.nachweis_ungueltig");
    let ohne_boden = ein(
        &geladen_um(&f, zurueck),
        Aufrufer::BrainMensch,
        "mcp.anfragen",
        rahmen,
        angenommen + 500,
    );
    assert_eq!(ohne_boden.antwort.json()["ergebnis"], "ohne_freigabe");
}
