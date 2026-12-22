//! Finding M3 of the review (addendum 17.12.2026): the cost of one event with many nonces, the expiry of nonces, the limit of
//! `mcp.anfragen` of `brain_mensch` per window and the end of ended requests. The undo of an event whose lines fail stands in
//! `huelle/schleife_tests.rs`, the way back of every visible case in `tests/faelle.rs`.

#![allow(
    clippy::many_single_char_names,
    reason = "state, time, answer and frame are short names in these tests"
)]

use std::time::Instant;

use serde_json::{Value, json};

use super::mensch_tests::{BM, BRUECKE, gestartet, handeln, nachspielen};
use super::{ENDE_HALTEN_MS, HANDELN_GRENZE, PSEUDONYM_FENSTER_MS};
use crate::{Antwort, Aufrufer, Ereignis, HANDELN_FENSTER_MS, Vorgang, Zustand, entscheide_mit};

/// One event as the shell runs it: decided in place.
fn schritt(z: &mut Zustand, art: Aufrufer, op: &str, eingabe: Value, t: i64) -> Antwort {
    let e = Ereignis {
        aufrufer: art,
        vorgang: Vorgang::aus_name(op, eingabe).expect("op"),
    };
    entscheide_mit(z, &e, t).antwort
}

/// `n` nonces of earlier requests in the state, valid far beyond the steps of the test.
fn mit_nonces(z: &mut Zustand, n: usize) {
    for i in 0..n {
        z.nonces.insert(format!("{i:032x}"), crate::ZEIT_MAX);
    }
}

/// A frame with its own nonce `n` and `bis_ms`.
fn rahmen(n: i64, bis: i64) -> Value {
    handeln(&BM, &|e| {
        e["nonce"] = json!(format!("{:032x}", 0xffff_0000 + n));
        e["bis_ms"] = json!(bis);
    })
}

/// The measurement of M3: the time per event with 0 and with 200 000 nonces, for a reading event (`mcp.offene` of `mensch`,
/// 200 events) and a writing one (`mcp.anfragen` of `brain_mensch`, a new nonce each; 60 events, below the limit of one
/// window). Run with `cargo test --release -p stelle --lib messung_m3 -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement of time, not a check: run on demand with --ignored --nocapture"]
fn messung_m3_zeit_je_ereignis() {
    const LESEN: i64 = 200;
    const SCHREIBEN: i64 = 60;
    for nonces in [0, 200_000] {
        let (mut z, t) = gestartet(BRUECKE, Some(BM));
        mit_nonces(&mut z, nonces);
        let start = Instant::now();
        for i in 0..LESEN {
            schritt(&mut z, Aufrufer::Mensch, "mcp.offene", json!({}), t + 2 + i);
        }
        let lesen = start.elapsed();
        let (mut z, t) = gestartet(BRUECKE, Some(BM));
        mit_nonces(&mut z, nonces);
        let alle: Vec<Value> = (0..SCHREIBEN)
            .map(|i| rahmen(i, t + 1 + HANDELN_FENSTER_MS))
            .collect();
        let start = Instant::now();
        for e in alle {
            let a = schritt(&mut z, Aufrufer::BrainMensch, "mcp.anfragen", e, t + 2);
            assert_eq!(a.json()["ok"], true, "{}", a.json());
        }
        let schreiben = start.elapsed();
        #[allow(
            clippy::print_stdout,
            reason = "the measured values belong in the log of the run"
        )]
        {
            println!(
                "messung_m3: nonces {nonces}: mcp.offene {} ns je Ereignis ({LESEN}), mcp.anfragen {} ns je Ereignis ({SCHREIBEN})",
                lesen.as_nanos() / u128::from(LESEN.unsigned_abs()),
                schreiben.as_nanos() / u128::from(SCHREIBEN.unsigned_abs()),
            );
        }
    }
}

/// E2: the clock drops a nonce once its `bis_ms` has come, and only then; the same frame afterwards is refused by the window,
/// not by the nonce. Before its `bis_ms` the nonce stays, and the frame is refused as used.
#[test]
fn eine_nonce_verfaellt_mit_ihrem_bis_ms_und_bleibt_abgelehnt() {
    let (mut z, t) = gestartet(BRUECKE, Some(BM));
    let bis = t + 1 + HANDELN_FENSTER_MS;
    let e = rahmen(1, bis);
    let a = schritt(
        &mut z,
        Aufrufer::BrainMensch,
        "mcp.anfragen",
        e.clone(),
        t + 2,
    );
    assert_eq!(a.json()["ergebnis"], "ohne_freigabe");
    // the clock before `bis_ms`: the nonce stays
    let a = schritt(&mut z, Aufrufer::Takt, "ablauf.pruefen", json!({}), bis - 1);
    assert_eq!(a.json()["ergebnis"], "geprueft");
    assert_eq!(z.nonces.len(), 1);
    let a = schritt(
        &mut z,
        Aufrufer::BrainMensch,
        "mcp.anfragen",
        e.clone(),
        bis - 1,
    );
    assert_eq!(a.json()["code"], "stelle.nonce_benutzt");
    // the clock at `bis_ms`: the nonce goes, and the window refuses the frame
    schritt(&mut z, Aufrufer::Takt, "ablauf.pruefen", json!({}), bis);
    assert!(z.nonces.is_empty());
    let a = schritt(&mut z, Aufrufer::BrainMensch, "mcp.anfragen", e, bis);
    assert_eq!(a.json()["code"], "stelle.nachweis_ungueltig");
}

/// E3: at most `HANDELN_GRENZE` valid `mcp.anfragen` of `brain_mensch` per window; the next one is refused with
/// `stelle.handeln_grenze` and uses no nonce; an invalid proof does not count; the next window is free again.
#[test]
fn hoechstens_64_anfragen_von_brain_mensch_je_fenster() {
    let (mut z, t) = gestartet(BRUECKE, Some(BM));
    let bis = t + 1 + HANDELN_FENSTER_MS;
    // an invalid proof does not count
    let falsch = handeln(&BRUECKE, &|_| {});
    let a = schritt(&mut z, Aufrufer::BrainMensch, "mcp.anfragen", falsch, t + 2);
    assert_eq!(a.json()["code"], "stelle.nachweis_ungueltig");
    let grenze = i64::from(HANDELN_GRENZE);
    for i in 0..grenze {
        let a = schritt(
            &mut z,
            Aufrufer::BrainMensch,
            "mcp.anfragen",
            rahmen(i, bis),
            t + 2,
        );
        assert_eq!(a.json()["ergebnis"], "ohne_freigabe", "{i}");
    }
    let mehr = rahmen(grenze, bis);
    let a = schritt(
        &mut z,
        Aufrufer::BrainMensch,
        "mcp.anfragen",
        mehr.clone(),
        t + 2,
    );
    assert_eq!(a.json()["code"], "stelle.handeln_grenze");
    assert_eq!(
        z.nonces.len(),
        usize::try_from(HANDELN_GRENZE).expect("size"),
        "no nonce for the refused one"
    );
    // the next window
    let fenster = (t + 2 - z.laden_ms) / PSEUDONYM_FENSTER_MS;
    let naechstes = z.laden_ms + (fenster + 1) * PSEUDONYM_FENSTER_MS;
    let a = schritt(
        &mut z,
        Aufrufer::BrainMensch,
        "mcp.anfragen",
        rahmen(grenze, naechstes + HANDELN_FENSTER_MS),
        naechstes,
    );
    assert_eq!(a.json()["ergebnis"], "ohne_freigabe");
}

/// E4: an ended request answers `mcp.stand` and `mcp.einloesen` as before until `ENDE_HALTEN_MS` after its deadline; then
/// stage 1 drops it, without a line, and both answer `stelle.anfrage_unbekannt`.
#[test]
fn eine_beendete_anfrage_faellt_nach_der_haltezeit_weg() {
    let (mut z, t) = gestartet(BRUECKE, Some(BM));
    let a = schritt(
        &mut z,
        Aufrufer::Hub,
        "mcp.anfragen",
        json!({"argumente": {"id": 1}, "frist_ms": 60000, "person": format!("ps_{}1", "0".repeat(31)),
               "server": "tickets", "sitzung": "s-1", "vorschau": null, "werkzeug": "update"}),
        t + 1,
    )
    .json();
    assert_eq!(a["ergebnis"], "offen");
    let bis = a["frist_bis_ms"].as_i64().expect("deadline");
    let kennung = json!({"anfrage": a["anfrage"]});
    let einloesen = json!({"anfrage": a["anfrage"], "argumente": {"id": 1}, "server": "tickets", "werkzeug": "update"});
    let stand = |z: &mut Zustand, jetzt| {
        schritt(z, Aufrufer::Hub, "mcp.stand", kennung.clone(), jetzt).json()
    };
    assert_eq!(stand(&mut z, bis)["zustand"], "abgelaufen");
    let letzte = bis + ENDE_HALTEN_MS - 1;
    assert_eq!(stand(&mut z, letzte)["zustand"], "abgelaufen");
    let e = schritt(
        &mut z,
        Aufrufer::Hub,
        "mcp.einloesen",
        einloesen.clone(),
        letzte,
    )
    .json();
    assert_eq!(e["code"], "stelle.anfrage_abgelaufen");
    let ereignis = Ereignis {
        aufrufer: Aufrufer::Hub,
        vorgang: Vorgang::aus_name("mcp.stand", kennung.clone()).expect("op"),
    };
    let r = entscheide_mit(&mut z, &ereignis, bis + ENDE_HALTEN_MS);
    assert_eq!(r.antwort.json()["code"], "stelle.anfrage_unbekannt");
    assert_eq!(r.zeilen.len(), 1, "only the refusal, no line of the drop");
    let e = schritt(
        &mut z,
        Aufrufer::Hub,
        "mcp.einloesen",
        einloesen,
        bis + ENDE_HALTEN_MS,
    )
    .json();
    assert_eq!(e["code"], "stelle.anfrage_unbekannt");
    assert!(z.anfragen().is_empty());
}

/// E3 and E4 as in version 2: the cases of the model, answers and lines byte for byte.
#[test]
fn grenze_und_haltezeit_wie_fassung_2() {
    assert_eq!(nachspielen("mensch-handeln-grenze", true, &|_, _| {}), 67);
    assert_eq!(
        nachspielen("mensch-anfrage-faellt-nach-haltezeit", true, &|_, _| {}),
        7
    );
}

/// Version 2, section 6.1 (addendum 17.12.2026): at most 16 running requests per session; the 17th is refused with
/// `stelle.zu_viele_offen`. A call without a release does not count and still goes; once the running ones end, a new one
/// waits again.
#[test]
fn hoechstens_16_laufende_anfragen_je_sitzung() {
    let (mut z, t) = gestartet(BRUECKE, Some(BM));
    let anfrage = |n: usize| {
        json!({"argumente": {"id": n}, "frist_ms": 60000, "person": format!("ps_{}1", "0".repeat(31)),
               "server": "tickets", "sitzung": "s-1", "vorschau": null, "werkzeug": "update"})
    };
    for n in 0..super::OFFENE_JE_SITZUNG {
        let a = schritt(&mut z, Aufrufer::Hub, "mcp.anfragen", anfrage(n), t + 1);
        assert_eq!(a.json()["ergebnis"], "offen", "{n}");
    }
    let a = schritt(&mut z, Aufrufer::Hub, "mcp.anfragen", anfrage(99), t + 1);
    assert_eq!(a.json()["code"], "stelle.zu_viele_offen");
    // without the duty of a second person the human acts herself: no running request, no limit
    let a = schritt(
        &mut z,
        Aufrufer::BrainMensch,
        "mcp.anfragen",
        rahmen(1, t + 1 + HANDELN_FENSTER_MS),
        t + 2,
    );
    assert_eq!(a.json()["ergebnis"], "ohne_freigabe");
    // after the deadline of the running ones a new request waits again
    let a = schritt(
        &mut z,
        Aufrufer::Hub,
        "mcp.anfragen",
        anfrage(99),
        t + 1 + 60_000,
    );
    assert_eq!(a.json()["ergebnis"], "offen");
}

/// The kind of a step of a case of version 2.
fn art(text: &str) -> Aufrufer {
    match text {
        "kern" => Aufrufer::Kern,
        "hub" => Aufrufer::Hub,
        "mensch" => Aufrufer::Mensch,
        "brain" => Aufrufer::Brain,
        "brain_mensch" => Aufrufer::BrainMensch,
        "hersteller" => Aufrufer::Hersteller,
        "agent" => Aufrufer::Agent,
        "takt" => Aufrufer::Takt,
        _ => Aufrufer::Unbekannt,
    }
}

/// The state of a case of version 2 loaded at `laden_ms`, as `mensch_tests` loads it (without the block `stelle` and the
/// lists `zweite_person`), or `None` when this build cannot load its settings.
fn laden_f2(f: &Value, laden_ms: i64) -> Option<Zustand> {
    let mut e: serde_json::Map<String, Value> =
        serde_json::from_str(f["einstellungen"]["text"].as_str()?).ok()?;
    e.remove("stelle");
    for server in e.get_mut("mcp")?.as_object_mut()?.values_mut() {
        let server = server.as_object_mut()?;
        server.remove("zweite_person");
        // the cases of version 2 predate the release of the inventory (section 21); their servers count as released
        server.insert("inventar_freigegeben".to_owned(), Value::Bool(true));
    }
    let k = |feld: &str| {
        super::mensch_tests::schluessel(f["pruefer"][feld].as_str().unwrap_or_default())
    };
    let z = crate::laden(
        Value::Object(e).to_string().as_bytes(),
        laden_ms,
        Box::new(crate::PrueferH1::neu(k("schluessel_hex"))),
    )
    .ok()?;
    Some(z.mit_pruefer_bm(Box::new(crate::PrueferH1::neu(k("schluessel_bm_hex")))))
}

/// Everything of the state an event may change, also what `abbild` only counts.
fn alles(z: &Zustand) -> Value {
    json!({
        "abbild": z.abbild(),
        "nonces": z.nonces,
        "handeln_fenster": [z.handeln_fenster.0, z.handeln_fenster.1],
        "kette_ms": z.kette_ms,
    })
}

/// Part F of M3: every step of every case of version 2 runs in place and as `entscheide`; answer, lines and state are the
/// same, and the way back gives the state before the step. Steps this build cannot carry are counted with their reason.
#[test]
fn jeder_schritt_von_fassung_2_in_place_und_zurueck() {
    let ordner = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../spec/stelle/fassung2/faelle");
    let mut namen: Vec<_> = std::fs::read_dir(&ordner)
        .expect("dir")
        .map(|e| e.expect("entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    namen.sort();
    let mut gespielt = 0;
    let mut uebersprungen: std::collections::BTreeMap<String, usize> =
        std::collections::BTreeMap::new();
    for pfad in &namen {
        let f: Value =
            serde_json::from_str(&std::fs::read_to_string(pfad).expect("case")).expect("JSON");
        let schritte = f["schritte"].as_array().cloned().unwrap_or_default();
        let Some(mut z) = laden_f2(&f, f["laden_ms"].as_i64().unwrap_or_default()) else {
            *uebersprungen
                .entry("Einstellungen in diesem Bau nicht ladbar".into())
                .or_default() += schritte.len().max(1);
            continue;
        };
        let mut vorher = "0".repeat(64);
        for (i, s) in schritte.iter().enumerate() {
            let wo = format!("{} Schritt {}", pfad.display(), i + 1);
            if let Some(laden_ms) = s["neustart"]["laden_ms"].as_i64() {
                z = laden_f2(&f, laden_ms).expect("restart");
                continue;
            }
            let name = s["vorgang"].as_str().expect("op");
            let Some(vorgang) = Vorgang::aus_name(name, s["eingabe"].clone()) else {
                *uebersprungen
                    .entry(format!("Vorgang {name} nicht gebaut"))
                    .or_default() += 1;
                continue;
            };
            let ereignis = Ereignis {
                aufrufer: art(s["aufrufer"].as_str().expect("kind")),
                vorgang,
            };
            let jetzt = s["jetzt_ms"].as_i64().expect("time");
            let r = crate::entscheide(&z, &ereignis, jetzt);
            let davor = alles(&z);
            let schritt = entscheide_mit(&mut z, &ereignis, jetzt);
            assert_eq!(schritt.antwort.json(), r.antwort.json(), "{wo}: answer");
            let texte = schritt.zeilen_texte(&vorher).ok();
            assert_eq!(texte, r.zeilen_texte(&vorher).ok(), "{wo}: lines");
            assert_eq!(alles(&z), alles(&r.zustand), "{wo}: state");
            let rueck = schritt.rueckweg;
            rueck.zuruecknehmen(&mut z);
            assert_eq!(alles(&z), davor, "{wo}: way back");
            z = r.zustand;
            if let Some(letzte) = texte.and_then(|t| t.last().cloned()) {
                vorher = formate::kette::sha256_hex(letzte.as_bytes());
            }
            gespielt += 1;
        }
    }
    #[allow(
        clippy::print_stdout,
        reason = "the skipped steps and their reasons belong in the log of the run"
    )]
    {
        println!(
            "fassung2 in place: {} Faelle, {gespielt} Schritte gespielt, uebersprungen: {uebersprungen:?}",
            namen.len()
        );
    }
    assert!(gespielt > 200, "{gespielt}");
}
