//! Pausing, switching off, waking and the inbox (contract, "Nachtrag 08.12.2026: Pausieren, Abschalten, Wecken und Eingang", DI-R1 to
//! DI-R8): every change of state, every refusal, the fold with place, name, workers and the line on stderr, the failed waking, the limit
//! of P26 and the Bestand over a restart. The sessions run the fixed child `lauf` of `wb-dienst`; the plan `marke` with `"laeuft": true`
//! writes the line `laeuft` on the report socket after the start byte, as `lauf` does once its harness runs.
//! Every wait is for a state with a deadline; the clock of the test mode moves in every wait.
#![cfg(unix)] // Unix only; under Windows see `rust/spec/dienst/windows/` (contract section 21d)
#![cfg(feature = "pruefbau")]
// the fixed child programs `--kind` exist in the test build only
// w, p, v as in the other tests of the service (tests/verwaltung.rs); e, l, a for an entry, a list and a count
#![allow(clippy::many_single_char_names)]

mod gemeinsam;

use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use gemeinsam::{DIENST, Probe, Prozess, Wegwerf, startdatei};
use serde_json::{Value, json};

/// The frame `Eingang` of the test mode (DI-R7 point 2).
const A_EINGANG: u8 = 0x14;

/// The plan of a session that runs until it is ended and sends `laeuft` after its start byte.
fn laeuft() -> Value {
    json!({"modus": "marke", "text": "x", "sek": 60, "laeuft": true})
}

/// The program of the sessions: a script that runs the fixed child `lauf` of `wb-dienst` with its arguments.
fn programm(w: &Wegwerf) -> String {
    let pfad = w.0.join("laufkind.sh");
    std::fs::write(
        &pfad,
        format!("#!/bin/sh\nexec {DIENST} --kind lauf \"$0\" \"$@\"\n"),
    )
    .expect("script");
    std::fs::set_permissions(&pfad, std::fs::Permissions::from_mode(0o700)).expect("mode");
    pfad.to_string_lossy().into_owned()
}

/// A start file with `lauf` and no first session; `plan` is the `KIND_PLAN` of the children, `lauf` adds keys to `lauf`.
fn lauf_start(w: &Wegwerf, plan: &Value, lauf: &Value) -> Value {
    let einst = w.0.join("einst.json");
    std::fs::write(
        &einst,
        include_str!("werkzeug/einstellungen/vorfuehrung.json"),
    )
    .expect("settings");
    std::fs::set_permissions(&einst, std::fs::Permissions::from_mode(0o600)).expect("mode 0600");
    let mut start = startdatei(w, &[DIENST], &json!({}));
    let o = start.as_object_mut().expect("object");
    o.remove("kind");
    o.remove("groesse");
    start["anfang"]["sitzungen"] = json!([]);
    start["lauf"] = json!({
        "programm": programm(w),
        "env": {"KIND_PLAN": plan.to_string(), "LC_ALL": "C.UTF-8"},
        "groesse": [40, 10],
        "einstellungen": einst.to_string_lossy(),
    });
    for (k, v) in lauf.as_object().expect("object") {
        start["lauf"][k] = v.clone();
    }
    start
}

/// A start structure of version 2: only such a session continues (DI-L3 point 2).
fn gut2() -> Value {
    json!({"fassung": 2, "harness": "claude", "modell": "m", "route": "cloud-beispiel", "kunde": null, "arbeitsordner": "/tmp",
        "effort": null, "name": null})
}

fn starten_ereignis(start: &Value) -> Value {
    json!({"art": "Starten", "kennung": gemeinsam::start_kennung(), "start": start})
}

/// The test mode clock only moves by the frame `Uhr`; every wait moves it.
fn takt(p: &mut Probe) {
    static T: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    p.uhr(T.fetch_add(100, std::sync::atomic::Ordering::Relaxed) + 100);
}

/// Sends `e` and waits for `Gestartet` or a refusal; returns the identifier or the whole refusal.
fn antwort(v: &mut Probe, e: &Value) -> Result<String, Value> {
    let (n, a) = (v.nachrichten.len(), v.ablehnungen_voll.len());
    v.ereignis(e);
    assert!(
        v.warte(Duration::from_secs(15), |p| p.ablehnungen_voll.len() > a
            || p.nachrichten[n..].iter().any(|m| m["art"] == "Gestartet")),
        "no answer to {e}"
    );
    if let Some(ab) = v.ablehnungen_voll.get(a) {
        return Err(ab.clone());
    }
    Ok(v.nachrichten[n..]
        .iter()
        .find(|m| m["art"] == "Gestartet")
        .and_then(|m| m["sitzung"].as_str())
        .expect("identifier")
        .to_owned())
}

/// Sends `e` and returns the whole refusal that answers it.
fn abgelehnt(v: &mut Probe, e: &Value) -> Value {
    let a = v.ablehnungen_voll.len();
    v.ereignis(e);
    assert!(
        v.warte(Duration::from_secs(15), |p| p.ablehnungen_voll.len() > a),
        "no refusal of {e}"
    );
    v.ablehnungen_voll[a].clone()
}

/// The frame `Eingang` for `sitzung` with `art`.
fn eingang(v: &mut Probe, sitzung: &str, art: &str) {
    v.rahmen_senden(
        A_EINGANG,
        json!({"sitzung": sitzung, "art": art})
            .to_string()
            .as_bytes(),
    );
}

/// The last list of sessions the viewer saw, after a barrier (the answer to `Zustand`).
fn liste(v: &mut Probe) -> Vec<Value> {
    let z = v.zustand();
    assert!(z.is_object());
    v.nachrichten
        .iter()
        .rev()
        .find(|m| m["art"] == "Sitzungsliste")
        .and_then(|m| m["sitzungen"].as_array().cloned())
        .unwrap_or_default()
}

fn ids(l: &[Value]) -> Vec<String> {
    l.iter()
        .map(|s| s["id"].as_str().unwrap_or("").to_owned())
        .collect()
}

fn eintrag(l: &[Value], id: &str) -> Value {
    l.iter()
        .find(|s| s["id"] == id)
        .cloned()
        .unwrap_or(Value::Null)
}

/// Waits until the list holds what `bis` asks for and returns it.
fn warte_liste(v: &mut Probe, was: &str, bis: impl Fn(&[Value]) -> bool) -> Vec<Value> {
    let ende = Instant::now() + Duration::from_secs(20);
    loop {
        let l = liste(v);
        if bis(&l) {
            return l;
        }
        assert!(Instant::now() < ende, "{was}: {l:?}");
        takt(v);
        v.lesen(Duration::from_millis(50));
    }
}

fn warte_zustand(v: &mut Probe, id: &str, zustand: &str) -> Value {
    let l = warte_liste(v, &format!("{id} {zustand}"), |l| {
        eintrag(l, id)["zustand"] == zustand
    });
    eintrag(&l, id)
}

/// Waits until the child of `id` has ended (the state of the test mode).
fn warte_kindende(v: &mut Probe, id: &str) {
    let ende = Instant::now() + Duration::from_secs(20);
    loop {
        let z = v.zustand();
        if z["dienst"]["kind"][id]["ende"] == true {
            return;
        }
        assert!(Instant::now() < ende, "the child of {id} did not end: {z}");
        takt(v);
        v.lesen(Duration::from_millis(50));
    }
}

/// Subscribes `id`, waits for `BEREIT`, sends the start byte and lets the subscription go: then the child runs its plan.
fn los(v: &mut Probe, id: &str) {
    v.ereignis(&json!({"art": "Abo", "sitzung": id, "an": true, "spalten": 40, "zeilen": 10}));
    let ende = Instant::now() + Duration::from_secs(20);
    loop {
        let z = v.zustand();
        if z["dienst"]["traeger_zeilen"][id][0] == "BEREIT" {
            break;
        }
        assert!(Instant::now() < ende, "{id} shows no BEREIT: {z}");
        takt(v);
        v.lesen(Duration::from_millis(50));
    }
    v.ereignis(&json!({"art": "Text", "sitzung": id, "text": "g"}));
    v.ereignis(&json!({"art": "Abo", "sitzung": id, "an": false}));
}

/// Starts a session of version 2 and lets it run; returns its identifier.
fn laufend(v: &mut Probe) -> String {
    let id = antwort(v, &starten_ereignis(&gut2())).expect("start");
    los(v, &id);
    id
}

/// Waits for the fold of `alt` into its successor (DI-R5 point 5) and returns the list.
fn warte_faltung(v: &mut Probe, alt: &str, neu: &str) -> Vec<Value> {
    warte_liste(v, &format!("fold {alt} into {neu}"), |l| {
        !ids(l).iter().any(|i| i == alt) && eintrag(l, neu)["zustand"] == "laeuft"
    })
}

/// DI-R2, DI-R4, DI-R5: running, paused at once, the child ends, `Wecken` starts a successor that stays out of the list until `laeuft`,
/// then the fold: the successor stands at the place of the old one with its name, the old one is gone, one line on stderr.
#[test]
fn pausieren_und_wecken_falten_an_dieselbe_stelle() {
    let w = Wegwerf::neu("ruhe-wecken");
    let mut p = Prozess::starten(&w, &lauf_start(&w, &json!({"*": laeuft()}), &json!({})));
    let mut v = Probe::neu(&w.socket(), false);
    let s1 = laufend(&mut v);
    let s2 = laufend(&mut v);
    v.ereignis(&json!({"art": "Umbenennen", "sitzung": s1, "name": "Planung"}));
    v.ereignis(&json!({"art": "Pausieren", "sitzung": s1}));
    let e = warte_zustand(&mut v, &s1, "pausiert");
    assert_eq!(e.get("code"), None, "no code at rest: {e}");
    assert_eq!(e.get("abgestuerzt"), None, "{e}");
    assert_eq!(e.get("grund"), None, "{e}");
    // the child ends like at `Beenden`; the state stays `pausiert`
    warte_kindende(&mut v, &s1);
    assert_eq!(warte_zustand(&mut v, &s1, "pausiert")["name"], "Planung");
    // `Wecken`: the successor gets `Gestartet` and stays out of the list until it sent `laeuft`
    let s3 = antwort(&mut v, &json!({"art": "Wecken", "sitzung": s1})).expect("waking");
    // while the successor starts, the old one stays as it was: a failure of the waking needs an end of the successor (point 7)
    for _ in 0..5 {
        takt(&mut v);
        v.lesen(Duration::from_millis(50));
    }
    let l = liste(&mut v);
    assert_eq!(ids(&l), [s1.clone(), s2.clone()]);
    assert_eq!(eintrag(&l, &s1).get("weckfehler"), None, "{l:?}");
    // the waking runs: `Beenden` and `Abschalten` of the old one wait for it (DI-R6 point 1, DI-R3)
    for art in ["Beenden", "Abschalten"] {
        assert_eq!(
            abgelehnt(&mut v, &json!({"art": art, "sitzung": s1}))["grund"],
            "schon_fortgesetzt",
            "{art}"
        );
    }
    los(&mut v, &s3);
    let l = warte_faltung(&mut v, &s1, &s3);
    assert_eq!(
        ids(&l),
        [s3.clone(), s2.clone()],
        "the place of the old one"
    );
    let neu = eintrag(&l, &s3);
    assert_eq!(neu["name"], "Planung");
    assert_eq!(neu["fortsetzung_von"], json!(s1));
    assert!(
        p.stderr_zeilen()
            .contains(&format!("wb-dienst: gefaltet {s1} {s3}")),
        "{:?}",
        p.stderr_zeilen()
    );
    // the old identifier is unknown now
    assert_eq!(
        abgelehnt(&mut v, &json!({"art": "Pausieren", "sitzung": s1}))["grund"],
        "sitzung_unbekannt"
    );
    p.signal("TERM");
    assert_eq!(p.warte_ende(Duration::from_secs(15)), Some(0));
}

/// DI-R3, DI-R7: a session that is off wakes neither by `Wecken` nor by a message; messages wait in the inbox; only `Fortsetzen` wakes
/// it, and the inbox goes over with the fold. A paused session wakes by a direct message, never by an info.
#[test]
fn aus_wacht_nur_mit_fortsetzen_und_info_weckt_nie() {
    let w = Wegwerf::neu("ruhe-aus");
    let mut p = Prozess::starten(&w, &lauf_start(&w, &json!({"*": laeuft()}), &json!({})));
    let mut v = Probe::neu(&w.socket(), false);
    let s1 = laufend(&mut v);
    v.ereignis(&json!({"art": "Abschalten", "sitzung": s1}));
    warte_zustand(&mut v, &s1, "aus");
    warte_kindende(&mut v, &s1);
    assert_eq!(
        abgelehnt(&mut v, &json!({"art": "Wecken", "sitzung": s1})),
        json!({"grund": "sitzung_aus", "code": "sitzung_aus", "text": "Sitzung ist aus"})
    );
    eingang(&mut v, &s1, "direkt");
    eingang(&mut v, &s1, "info");
    let e = warte_liste(&mut v, "two messages wait", |l| {
        eintrag(l, &s1)["eingang"] == 2
    });
    assert_eq!(eintrag(&e, &s1)["zustand"], "aus", "nothing wakes it");
    // E11: no start came for it (a waking would answer the sender of the frame with `Gestartet`)
    assert_eq!(
        v.nachrichten
            .iter()
            .filter(|m| m["art"] == "Gestartet")
            .count(),
        1,
        "only the start of {s1}"
    );
    assert_eq!(ids(&e), std::slice::from_ref(&s1));
    let s2 = antwort(&mut v, &json!({"art": "Fortsetzen", "sitzung": s1})).expect("Fortsetzen");
    los(&mut v, &s2);
    let l = warte_faltung(&mut v, &s1, &s2);
    assert_eq!(eintrag(&l, &s2).get("eingang"), None, "the inbox went over");
    // paused: an info only counts, a direct message wakes
    v.ereignis(&json!({"art": "Pausieren", "sitzung": s2}));
    warte_zustand(&mut v, &s2, "pausiert");
    warte_kindende(&mut v, &s2);
    eingang(&mut v, &s2, "info");
    let l = warte_liste(&mut v, "an info waits", |l| eintrag(l, &s2)["eingang"] == 1);
    assert_eq!(eintrag(&l, &s2)["zustand"], "pausiert");
    for _ in 0..5 {
        takt(&mut v);
        v.lesen(Duration::from_millis(50));
    }
    assert!(
        !v.nachrichten.iter().any(|m| m["art"] == "Gestartet"
            && m["sitzung"] != json!(s2)
            && m["sitzung"] != json!(s1)),
        "an info wakes nothing"
    );
    let n = v.nachrichten.len();
    eingang(&mut v, &s2, "direkt");
    assert!(
        v.warte(Duration::from_secs(15), |p| p.nachrichten[n..]
            .iter()
            .any(|m| m["art"] == "Gestartet")),
        "a direct message wakes"
    );
    let s3 = v.nachrichten[n..]
        .iter()
        .find(|m| m["art"] == "Gestartet")
        .and_then(|m| m["sitzung"].as_str())
        .expect("identifier")
        .to_owned();
    los(&mut v, &s3);
    let l = warte_faltung(&mut v, &s2, &s3);
    assert_eq!(ids(&l), std::slice::from_ref(&s3));
    assert_eq!(eintrag(&l, &s3).get("eingang"), None);
    p.signal("TERM");
    assert_eq!(p.warte_ende(Duration::from_secs(15)), Some(0));
}

/// The folder of the chain of the run (`lauf.protokoll`), made with mode 0700.
fn kettenordner(w: &Wegwerf) -> PathBuf {
    let ordner = w.0.join("protokoll");
    std::fs::create_dir_all(&ordner).expect("folder of the chain");
    std::fs::set_permissions(&ordner, std::fs::Permissions::from_mode(0o700)).expect("mode");
    ordner
}

/// The lines of the source `sitzung` in `ordner`, in the order of the month files, as JSON.
fn faltzeilen(ordner: &std::path::Path) -> Vec<Value> {
    let mut namen: Vec<String> = std::fs::read_dir(ordner)
        .expect("folder")
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| {
            n.starts_with("sitzung-")
                && std::path::Path::new(n)
                    .extension()
                    .is_some_and(|e| e == "jsonl")
        })
        .collect();
    namen.sort();
    namen
        .iter()
        .flat_map(|n| {
            std::fs::read_to_string(ordner.join(n))
                .expect("month file")
                .lines()
                .map(|z| serde_json::from_str::<Value>(z).expect("a line of the chain"))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Nachtrag 21.12.2026, contract 5 section 6.19: every fold writes exactly one line `sitzung.gefaltet` into the chain of
/// `lauf.protokoll`, for each reason of a waking (`wecken`, `fortsetzen`, `nachricht`), with the old and the new identifier, the place in
/// the list and the number of waiting messages. The line on stderr stays. `formate` checks the whole chain.
#[test]
#[allow(clippy::too_many_lines)] // three folds of one run of the service, each with its own check of the line
fn jede_faltung_schreibt_genau_eine_zeile_in_die_kette() {
    let w = Wegwerf::neu("ruhe-kette");
    let kette = kettenordner(&w);
    let lauf = json!({"protokoll": kette.to_string_lossy()});
    let mut p = Prozess::starten(&w, &lauf_start(&w, &json!({"*": laeuft()}), &lauf));
    let mut v = Probe::neu(&w.socket(), false);
    let s1 = laufend(&mut v);
    let s2 = laufend(&mut v);
    assert!(faltzeilen(&kette).is_empty(), "no fold, no line");

    // 1. `Wecken` of the second session: place 1, nothing waits
    v.ereignis(&json!({"art": "Pausieren", "sitzung": s2}));
    warte_zustand(&mut v, &s2, "pausiert");
    warte_kindende(&mut v, &s2);
    let s3 = antwort(&mut v, &json!({"art": "Wecken", "sitzung": s2})).expect("waking");
    los(&mut v, &s3);
    warte_faltung(&mut v, &s2, &s3);
    let z = faltzeilen(&kette);
    assert_eq!(z.len(), 1, "exactly one line for one fold: {z:?}");
    assert_eq!(
        (z[0]["aktionsname"].clone(), z[0]["ergebnis"].clone()),
        (json!("sitzung.gefaltet"), json!("gefaltet"))
    );
    assert_eq!(
        (&z[0]["alt"], &z[0]["neu"], &z[0]["grund"]),
        (&json!(s2), &json!(s3), &json!("wecken"))
    );
    assert_eq!((&z[0]["platz"], &z[0]["eingang"]), (&json!(1), &json!(0)));

    // 2. `Fortsetzen` of a session that is off, two messages waiting: place 0
    v.ereignis(&json!({"art": "Abschalten", "sitzung": s1}));
    warte_zustand(&mut v, &s1, "aus");
    warte_kindende(&mut v, &s1);
    eingang(&mut v, &s1, "direkt");
    eingang(&mut v, &s1, "info");
    warte_liste(&mut v, "two messages wait", |l| {
        eintrag(l, &s1)["eingang"] == 2
    });
    let s4 = antwort(&mut v, &json!({"art": "Fortsetzen", "sitzung": s1})).expect("Fortsetzen");
    los(&mut v, &s4);
    warte_faltung(&mut v, &s1, &s4);
    let z = faltzeilen(&kette);
    assert_eq!(z.len(), 2, "{z:?}");
    assert_eq!(
        (&z[1]["alt"], &z[1]["neu"], &z[1]["grund"]),
        (&json!(s1), &json!(s4), &json!("fortsetzen"))
    );
    assert_eq!((&z[1]["platz"], &z[1]["eingang"]), (&json!(0), &json!(2)));

    // 3. a direct message to a paused session wakes it: place 1, the one message that woke it waits
    v.ereignis(&json!({"art": "Pausieren", "sitzung": s3}));
    warte_zustand(&mut v, &s3, "pausiert");
    warte_kindende(&mut v, &s3);
    let n = v.nachrichten.len();
    eingang(&mut v, &s3, "direkt");
    assert!(
        v.warte(Duration::from_secs(15), |p| p.nachrichten[n..]
            .iter()
            .any(|m| m["art"] == "Gestartet")),
        "a direct message wakes"
    );
    let s5 = v.nachrichten[n..]
        .iter()
        .find(|m| m["art"] == "Gestartet")
        .and_then(|m| m["sitzung"].as_str())
        .expect("identifier")
        .to_owned();
    los(&mut v, &s5);
    warte_faltung(&mut v, &s3, &s5);
    let z = faltzeilen(&kette);
    assert_eq!(z.len(), 3, "{z:?}");
    assert_eq!(
        (&z[2]["alt"], &z[2]["neu"], &z[2]["grund"]),
        (&json!(s3), &json!(s5), &json!("nachricht"))
    );
    assert_eq!((&z[2]["platz"], &z[2]["eingang"]), (&json!(1), &json!(1)));

    // the whole chain checks green; every line has exactly the ten fields; stderr keeps one line per fold
    let pruefung =
        formate::kette::pruefe_quelle(&kette, "sitzung", formate::kette::NULL_HASH, None)
            .expect("source");
    assert!(pruefung.ok(), "{pruefung:?}");
    assert_eq!(pruefung.zeilen, 3);
    for zeile in &z {
        assert_eq!(
            zeile.as_object().map(serde_json::Map::len),
            Some(10),
            "{zeile}"
        );
    }
    let stderr = p.stderr_zeilen();
    for (alt, neu) in [(&s2, &s3), (&s1, &s4), (&s3, &s5)] {
        assert_eq!(
            stderr
                .iter()
                .filter(|l| **l == format!("wb-dienst: gefaltet {alt} {neu}"))
                .count(),
            1,
            "{stderr:?}"
        );
    }
    assert!(
        !stderr.iter().any(|l| l.contains("nicht geschrieben")),
        "{stderr:?}"
    );
    p.signal("TERM");
    assert_eq!(p.warte_ende(Duration::from_secs(15)), Some(0));
}

/// A folder of the chain that cannot take the line does not stop the fold: the successor takes the place, stderr names the code, and the
/// line of the chain is missing (the fold grants nothing; contract, Nachtrag 21.12.2026).
#[test]
fn eine_kette_die_nicht_schreibt_haelt_die_faltung_nicht_auf() {
    let w = Wegwerf::neu("ruhe-kette-fehlt");
    // the folder does not exist, so `formate` cannot write
    let lauf = json!({"protokoll": w.0.join("gibt-es-nicht").to_string_lossy()});
    let mut p = Prozess::starten(&w, &lauf_start(&w, &json!({"*": laeuft()}), &lauf));
    let mut v = Probe::neu(&w.socket(), false);
    let s1 = laufend(&mut v);
    v.ereignis(&json!({"art": "Pausieren", "sitzung": s1}));
    warte_zustand(&mut v, &s1, "pausiert");
    warte_kindende(&mut v, &s1);
    let s2 = antwort(&mut v, &json!({"art": "Wecken", "sitzung": s1})).expect("waking");
    los(&mut v, &s2);
    let l = warte_faltung(&mut v, &s1, &s2);
    assert_eq!(ids(&l), std::slice::from_ref(&s2));
    let stderr = p.stderr_zeilen();
    assert!(
        stderr.contains(&format!("wb-dienst: gefaltet {s1} {s2}")),
        "{stderr:?}"
    );
    assert!(
        stderr
            .iter()
            .any(|z| z.starts_with("wb-dienst: sitzung.gefaltet nicht geschrieben: ")),
        "{stderr:?}"
    );
    p.signal("TERM");
    assert_eq!(p.warte_ende(Duration::from_secs(15)), Some(0));
}

/// DI-R2 to DI-R7: every refusal in the order of the contract, and `Beenden` of a resting session.
#[test]
#[allow(clippy::too_many_lines)] // one run of the service through every refusal
fn jede_ablehnung_der_ruhe() {
    let w = Wegwerf::neu("ruhe-ablehnungen");
    let mut p = Prozess::starten(&w, &lauf_start(&w, &json!({"*": laeuft()}), &json!({})));
    let mut v = Probe::neu(&w.socket(), false);
    let s1 = laufend(&mut v);
    let g = |v: &mut Probe, e: Value| abgelehnt(v, &e)["grund"].clone();
    for (art, form) in [
        ("Pausieren", "pausieren_form"),
        ("Abschalten", "abschalten_form"),
    ] {
        assert_eq!(g(&mut v, json!({"art": art})), form);
        assert_eq!(g(&mut v, json!({"art": art, "sitzung": s1, "x": 1})), form);
        assert_eq!(
            g(&mut v, json!({"art": art, "sitzung": "s-99"})),
            "sitzung_unbekannt"
        );
    }
    assert_eq!(
        abgelehnt(&mut v, &json!({"art": "Wecken", "sitzung": 1})),
        json!({"grund": "wecken_form", "code": "wecken_form", "text": "Wecken hat falsche Form"})
    );
    assert_eq!(
        abgelehnt(&mut v, &json!({"art": "Wecken", "sitzung": s1})),
        json!({"grund": "sitzung_laeuft", "code": "sitzung_laeuft", "text": "Sitzung läuft"})
    );
    // a structure of version 1 cannot be continued, so it cannot rest
    let alt = antwort(
        &mut v,
        &starten_ereignis(
            &json!({"fassung": 1, "harness": "claude", "modell": "m", "route": "cloud-beispiel", "kunde": null, "arbeitsordner": "/tmp"}),
        ),
    )
    .expect("start of version 1");
    assert_eq!(
        g(&mut v, json!({"art": "Pausieren", "sitzung": alt})),
        "nicht_fortsetzbar"
    );
    assert_eq!(
        g(&mut v, json!({"art": "Abschalten", "sitzung": alt})),
        "nicht_fortsetzbar"
    );
    // paused
    v.ereignis(&json!({"art": "Pausieren", "sitzung": s1}));
    warte_zustand(&mut v, &s1, "pausiert");
    assert_eq!(
        g(&mut v, json!({"art": "Pausieren", "sitzung": s1})),
        "schon_pausiert"
    );
    // while its child ends a resting session cannot be closed yet; afterwards it can
    let z = v.zustand();
    if z["dienst"]["kind"][&s1]["ende"] != true {
        assert_eq!(
            g(&mut v, json!({"art": "Beenden", "sitzung": s1})),
            "sitzung_endet"
        );
    }
    warte_kindende(&mut v, &s1);
    assert_eq!(
        g(
            &mut v,
            json!({"art": "Loeschen", "sitzung": s1, "bestaetigung": s1})
        ),
        "sitzung_ruht"
    );
    assert_eq!(
        abgelehnt(&mut v, &json!({"art": "Wiederbeleben", "sitzung": s1}))["grund"],
        "nicht_abgestuerzt"
    );
    // a resting session is no running orchestrator
    let mut worker = starten_ereignis(&gut2());
    worker["orchestrator"] = json!(s1);
    assert_eq!(abgelehnt(&mut v, &worker)["grund"], "orchestrator_beendet");
    // off
    v.ereignis(&json!({"art": "Abschalten", "sitzung": s1}));
    warte_zustand(&mut v, &s1, "aus");
    assert_eq!(
        g(&mut v, json!({"art": "Abschalten", "sitzung": s1})),
        "schon_aus"
    );
    assert_eq!(
        g(&mut v, json!({"art": "Pausieren", "sitzung": s1})),
        "sitzung_aus"
    );
    // the inbox: unknown, full form; a running session takes a message without a number
    let a = v.ablehnungen.len();
    eingang(&mut v, "s-99", "direkt");
    assert!(v.warte(Duration::from_secs(10), |p| p.ablehnungen.len() > a));
    assert_eq!(v.ablehnungen[a], "sitzung_unbekannt");
    eingang(&mut v, &alt, "direkt");
    let l = liste(&mut v);
    assert_eq!(eintrag(&l, &alt).get("eingang"), None);
    // `Beenden` of a resting session: `beendet`, the inbox goes
    eingang(&mut v, &s1, "info");
    warte_liste(&mut v, "one message waits", |l| {
        eintrag(l, &s1)["eingang"] == 1
    });
    v.ereignis(&json!({"art": "Beenden", "sitzung": s1}));
    let e = warte_zustand(&mut v, &s1, "beendet");
    assert_eq!(e.get("eingang"), None, "{e}");
    assert_eq!(e["abgestuerzt"], false, "{e}");
    for (art, grund) in [
        ("Pausieren", "sitzung_beendet"),
        ("Abschalten", "sitzung_beendet"),
    ] {
        assert_eq!(g(&mut v, json!({"art": art, "sitzung": s1})), grund);
    }
    assert_eq!(
        abgelehnt(&mut v, &json!({"art": "Wecken", "sitzung": s1})),
        json!({"grund": "sitzung_beendet", "code": "sitzung_beendet", "text": "Sitzung ist beendet"})
    );
    let a = v.ablehnungen.len();
    eingang(&mut v, &s1, "direkt");
    assert!(v.warte(Duration::from_secs(10), |p| p.ablehnungen.len() > a));
    assert_eq!(v.ablehnungen[a], "sitzung_beendet");
    // a frame of a wrong form is the error `eingang_ungueltig`; the connection ends
    let mut x = Probe::neu(&w.socket(), false);
    x.rahmen_senden(A_EINGANG, br#"{"sitzung": "s-1", "art": "laut"}"#);
    assert!(x.warte(Duration::from_secs(10), |p| p.ende));
    assert_eq!(x.fehler, ["eingang_ungueltig"]);
    p.signal("TERM");
    assert_eq!(p.warte_ende(Duration::from_secs(15)), Some(0));
}

/// DI-R7 point 2: without the test mode the frame `Eingang` is the error `art_nicht_erlaubt`.
#[test]
fn eingang_nur_im_pruefmodus() {
    let w = Wegwerf::neu("ruhe-ohne-pruefmodus");
    let mut start = lauf_start(&w, &json!({"*": laeuft()}), &json!({}));
    start["pruefmodus"] = json!(false);
    let mut p = Prozess::starten(&w, &start);
    let mut v = Probe::neu(&w.socket(), false);
    eingang(&mut v, "s-1", "direkt");
    assert!(v.warte(Duration::from_secs(10), |p| p.ende));
    assert_eq!(v.fehler, ["art_nicht_erlaubt"]);
    p.signal("TERM");
    assert_eq!(p.warte_ende(Duration::from_secs(15)), Some(0));
}

/// DI-R5 points 6 and 7: a successor that `lauf` ends with its reason before the child vanishes, the old session keeps its state and
/// gets `weckfehler`, and wakes again; a successor that ends without `laeuft` and without a reason leaves `fortgesetzt_als` (fail closed).
#[test]
fn gescheitertes_aufwachen() {
    let w = Wegwerf::neu("ruhe-weckfehler");
    let plan = json!({"*": laeuft(), "s-2": {"modus": "melden", "code": 69, "grund": "lauf.fortsetzung_fehlt"},
                      "s-5": {"modus": "ende", "code": 3}});
    let mut p = Prozess::starten(&w, &lauf_start(&w, &plan, &json!({})));
    let mut v = Probe::neu(&w.socket(), false);
    let s1 = laufend(&mut v);
    assert_eq!(s1, "s-1");
    v.ereignis(&json!({"art": "Pausieren", "sitzung": s1}));
    warte_zustand(&mut v, &s1, "pausiert");
    warte_kindende(&mut v, &s1);
    // s-2 ends with the reason of `lauf` before the child: it never shows, s-1 rests on with `weckfehler`
    assert_eq!(
        antwort(&mut v, &json!({"art": "Wecken", "sitzung": s1})).as_deref(),
        Ok("s-2")
    );
    los(&mut v, "s-2");
    let l = warte_liste(&mut v, "weckfehler", |l| {
        !eintrag(l, &s1)["weckfehler"].is_null()
    });
    assert_eq!(
        eintrag(&l, &s1)["weckfehler"],
        json!({"code": 69, "grund": "lauf.fortsetzung_fehlt"})
    );
    assert_eq!(eintrag(&l, &s1)["zustand"], "pausiert");
    assert_eq!(eintrag(&l, &s1).get("fortgesetzt_als"), None);
    assert_eq!(ids(&l), std::slice::from_ref(&s1), "s-2 never in the list");
    assert!(
        !v.nachrichten
            .iter()
            .filter(|m| m["art"] == "Sitzungsliste")
            .any(|m| ids(m["sitzungen"].as_array().expect("list")).contains(&"s-2".to_owned())),
        "s-2 never in any list"
    );
    // it wakes again: s-3 folds
    assert_eq!(
        antwort(&mut v, &json!({"art": "Wecken", "sitzung": s1})).as_deref(),
        Ok("s-3")
    );
    los(&mut v, "s-3");
    warte_faltung(&mut v, &s1, "s-3");
    // fail closed: s-5 continues s-4 and ends without `laeuft` and without a reason
    let s4 = laufend(&mut v);
    assert_eq!(s4, "s-4");
    v.ereignis(&json!({"art": "Pausieren", "sitzung": s4}));
    warte_zustand(&mut v, &s4, "pausiert");
    warte_kindende(&mut v, &s4);
    assert_eq!(
        antwort(&mut v, &json!({"art": "Wecken", "sitzung": s4})).as_deref(),
        Ok("s-5")
    );
    los(&mut v, "s-5");
    let l = warte_liste(&mut v, "fail closed", |l| {
        eintrag(l, "s-5")["zustand"] == "beendet"
    });
    let alt = eintrag(&l, &s4);
    assert_eq!(alt["zustand"], "pausiert");
    assert_eq!(alt["fortgesetzt_als"], "s-5");
    let l = warte_liste(&mut v, "weckfehler of s-4", |l| {
        !eintrag(l, &s4)["weckfehler"].is_null()
    });
    assert_eq!(eintrag(&l, &s4)["weckfehler"]["code"], 3);
    // it can only be closed now
    assert_eq!(
        abgelehnt(&mut v, &json!({"art": "Fortsetzen", "sitzung": s4}))["grund"],
        "schon_fortgesetzt"
    );
    v.ereignis(&json!({"art": "Beenden", "sitzung": s4}));
    warte_zustand(&mut v, &s4, "beendet");
    p.signal("TERM");
    assert_eq!(p.warte_ende(Duration::from_secs(15)), Some(0));
}

/// DI-R5 point 5: the workers of the old orchestrator follow the fold (`Agenten`).
#[test]
fn worker_folgen_der_faltung() {
    let w = Wegwerf::neu("ruhe-worker");
    let mut p = Prozess::starten(&w, &lauf_start(&w, &json!({"*": laeuft()}), &json!({})));
    let mut v = Probe::neu(&w.socket(), false);
    let o = laufend(&mut v);
    let mut e = starten_ereignis(&gut2());
    e["orchestrator"] = json!(o);
    let wk = antwort(&mut v, &e).expect("worker");
    los(&mut v, &wk);
    v.ereignis(&json!({"art": "Pausieren", "sitzung": o}));
    warte_zustand(&mut v, &o, "pausiert");
    warte_kindende(&mut v, &o);
    // the worker of a resting orchestrator runs on
    assert_eq!(eintrag(&liste(&mut v), &wk)["zustand"], "laeuft");
    let neu = antwort(&mut v, &json!({"art": "Wecken", "sitzung": o})).expect("waking");
    los(&mut v, &neu);
    warte_faltung(&mut v, &o, &neu);
    let ende = Instant::now() + Duration::from_secs(20);
    loop {
        let agenten = v
            .nachrichten
            .iter()
            .rev()
            .find(|m| m["art"] == "Agenten")
            .cloned()
            .unwrap_or(Value::Null);
        if agenten["agenten"][0]["sitzung"] == json!(neu) {
            assert_eq!(agenten["agenten"][0]["worker"], json!(wk));
            break;
        }
        assert!(
            Instant::now() < ende,
            "the worker did not follow: {agenten}"
        );
        takt(&mut v);
        v.lesen(Duration::from_millis(50));
    }
    p.signal("TERM");
    assert_eq!(p.warte_ende(Duration::from_secs(15)), Some(0));
}

/// DI-R8 point 3: P26 never takes a resting session out of the list.
#[test]
fn p26_nimmt_keine_ruhende() {
    let w = Wegwerf::neu("ruhe-p26");
    let plan = json!({"*": laeuft()});
    let mut p = Prozess::starten(&w, &lauf_start(&w, &plan, &json!({"beendet_max": 1})));
    let mut v = Probe::neu(&w.socket(), false);
    let s1 = laufend(&mut v);
    v.ereignis(&json!({"art": "Pausieren", "sitzung": s1}));
    warte_zustand(&mut v, &s1, "pausiert");
    warte_kindende(&mut v, &s1);
    let s2 = laufend(&mut v);
    let s3 = laufend(&mut v);
    for s in [&s2, &s3] {
        v.ereignis(&json!({"art": "Beenden", "sitzung": s}));
        warte_kindende(&mut v, s);
    }
    let l = warte_liste(&mut v, "one ended session left", |l| !ids(l).contains(&s2));
    assert_eq!(ids(&l), [s1.clone(), s3.clone()]);
    assert_eq!(eintrag(&l, &s1)["zustand"], "pausiert");
    p.signal("TERM");
    assert_eq!(p.warte_ende(Duration::from_secs(15)), Some(0));
}

/// The folder of the Bestand (mode 0700) and its file.
fn bestand_ort(w: &Wegwerf) -> PathBuf {
    let ordner = w.0.join("bestand");
    std::fs::create_dir(&ordner).expect("folder");
    std::fs::set_permissions(&ordner, std::fs::Permissions::from_mode(0o700)).expect("mode");
    ordner.join("bestand.json")
}

/// DI-R8 point 2: the Bestand carries the state of rest and the inbox; after a restart a resting session rests on and wakes.
#[test]
fn bestand_haelt_die_ruhe_ueber_den_neustart() {
    let w = Wegwerf::neu("ruhe-bestand");
    let datei = bestand_ort(&w);
    let start = lauf_start(
        &w,
        &json!({"*": laeuft()}),
        &json!({"bestand": datei.to_string_lossy()}),
    );
    let mut p = Prozess::starten(&w, &start);
    let mut v = Probe::neu(&w.socket(), false);
    let s1 = laufend(&mut v);
    let s2 = laufend(&mut v);
    v.ereignis(&json!({"art": "Pausieren", "sitzung": s1}));
    v.ereignis(&json!({"art": "Abschalten", "sitzung": s2}));
    warte_zustand(&mut v, &s2, "aus");
    warte_kindende(&mut v, &s1);
    warte_kindende(&mut v, &s2);
    eingang(&mut v, &s1, "info");
    warte_liste(&mut v, "one message waits", |l| {
        eintrag(l, &s1)["eingang"] == 1
    });
    let b: Value = serde_json::from_slice(&std::fs::read(&datei).expect("Bestand")).expect("json");
    let e1 = &b["sitzungen"][0];
    assert_eq!(
        (&e1["zustand"], &e1["eingang"]),
        (&json!("pausiert"), &json!(1))
    );
    assert_eq!(
        (e1.get("code"), e1.get("abgestuerzt")),
        (None, None),
        "{e1}"
    );
    assert_eq!(b["sitzungen"][1]["zustand"], "aus");
    drop(v);
    p.signal("TERM");
    assert_eq!(p.warte_ende(Duration::from_secs(15)), Some(0));
    // at the end of the service a resting session stays resting
    let b: Value = serde_json::from_slice(&std::fs::read(&datei).expect("Bestand")).expect("json");
    assert_eq!(b["sitzungen"][0]["zustand"], "pausiert");
    assert_eq!(b["sitzungen"][1]["zustand"], "aus");
    drop(p);
    let mut p = Prozess::starten(&w, &start);
    let mut v = Probe::neu(&w.socket(), false);
    let l = liste(&mut v);
    let e1 = eintrag(&l, &s1);
    assert_eq!(
        (&e1["zustand"], &e1["eingang"]),
        (&json!("pausiert"), &json!(1))
    );
    assert_eq!(e1["nr"], Value::Null);
    assert_eq!(e1.get("grund"), None, "{e1}");
    assert_eq!(eintrag(&l, &s2)["zustand"], "aus");
    let neu = antwort(&mut v, &json!({"art": "Wecken", "sitzung": s1})).expect("waking");
    los(&mut v, &neu);
    let l = warte_faltung(&mut v, &s1, &neu);
    assert_eq!(ids(&l), [neu.clone(), s2.clone()]);
    p.signal("TERM");
    assert_eq!(p.warte_ende(Duration::from_secs(15)), Some(0));
}

/// A first run of the service with a Bestand: one session paused, its child ended, then the end of the service. Returns the start file,
/// the path of the Bestand and its content.
fn ein_ruhender_im_bestand(w: &Wegwerf) -> (Value, PathBuf, Value) {
    let datei = bestand_ort(w);
    let start = lauf_start(
        w,
        &json!({"*": laeuft()}),
        &json!({"bestand": datei.to_string_lossy()}),
    );
    let mut p = Prozess::starten(w, &start);
    let mut v = Probe::neu(&w.socket(), false);
    let s1 = laufend(&mut v);
    v.ereignis(&json!({"art": "Pausieren", "sitzung": s1}));
    warte_zustand(&mut v, &s1, "pausiert");
    warte_kindende(&mut v, &s1);
    drop(v);
    p.signal("TERM");
    assert_eq!(p.warte_ende(Duration::from_secs(15)), Some(0));
    drop(p);
    let b: Value = serde_json::from_slice(&std::fs::read(&datei).expect("Bestand")).expect("json");
    assert_eq!(b["sitzungen"][0]["zustand"], "pausiert", "{b}");
    (start, datei, b)
}

/// DI-R2 point 6 and DI-R3: with 64 resting sessions (from the Bestand) neither `Pausieren` nor `Abschalten` lets a running session rest;
/// with one resting session less it may.
#[test]
fn hoechstens_64_ruhende() {
    let w = Wegwerf::neu("ruhe-grenze");
    let (start, datei, mut b) = ein_ruhender_im_bestand(&w);
    let muster = b["sitzungen"][0].clone();
    let ruhende: Vec<Value> = (1..=64)
        .map(|n| {
            let mut e = muster.clone();
            e["id"] = json!(format!("s-{}", 100 + n));
            e
        })
        .collect();
    b["sitzungen"] = Value::Array(ruhende);
    std::fs::write(&datei, b.to_string()).expect("Bestand");
    let mut p = Prozess::starten(&w, &start);
    let mut v = Probe::neu(&w.socket(), false);
    let l = liste(&mut v);
    assert_eq!(
        l.iter().filter(|e| e["zustand"] == "pausiert").count(),
        64,
        "{l:?}"
    );
    let s = laufend(&mut v);
    for art in ["Pausieren", "Abschalten"] {
        assert_eq!(
            abgelehnt(&mut v, &json!({"art": art, "sitzung": s}))["grund"],
            "zu_viele_ruhend",
            "{art}"
        );
    }
    // a paused session may still be switched off: it rests already and does not count again
    v.ereignis(&json!({"art": "Abschalten", "sitzung": "s-102"}));
    warte_zustand(&mut v, "s-102", "aus");
    v.ereignis(&json!({"art": "Beenden", "sitzung": "s-101"}));
    warte_zustand(&mut v, "s-101", "beendet");
    v.ereignis(&json!({"art": "Pausieren", "sitzung": s}));
    warte_zustand(&mut v, &s, "pausiert");
    p.signal("TERM");
    assert_eq!(p.warte_ende(Duration::from_secs(15)), Some(0));
}

/// DI-R5 point 7, last sentence: a successor that still ran at the restart of the service is no failed waking. The paused session gets
/// no `weckfehler`, the successor stands as `beendet`.
#[test]
fn ein_nachfolger_der_beim_neustart_lief_ist_kein_weckfehler() {
    let w = Wegwerf::neu("ruhe-neustart");
    let (start, datei, mut b) = ein_ruhender_im_bestand(&w);
    let alt = b["sitzungen"][0]["id"].as_str().expect("id").to_owned();
    let mut folge = b["sitzungen"][0].clone();
    folge["id"] = json!("s-9");
    folge["zustand"] = json!("laeuft");
    folge["fortsetzung_von"] = json!(alt);
    b["sitzungen"][0]["fortgesetzt_als"] = json!("s-9");
    b["sitzungen"]
        .as_array_mut()
        .expect("sitzungen")
        .push(folge);
    std::fs::write(&datei, b.to_string()).expect("Bestand");
    let mut p = Prozess::starten(&w, &start);
    let mut v = Probe::neu(&w.socket(), false);
    // a few turns, in which a failure of the waking would show
    for _ in 0..5 {
        takt(&mut v);
        v.lesen(Duration::from_millis(50));
    }
    let l = liste(&mut v);
    let e = eintrag(&l, &alt);
    assert_eq!(e["zustand"], "pausiert", "{l:?}");
    assert_eq!(e.get("weckfehler"), None, "{l:?}");
    assert_eq!(eintrag(&l, "s-9")["zustand"], "beendet", "{l:?}");
    p.signal("TERM");
    assert_eq!(p.warte_ende(Duration::from_secs(15)), Some(0));
}

/// DI-R5 point 6: only a successor that ended with a reason of `lauf` stays out of the list. An ended successor that the resting session
/// does not name and that has no such reason (from the Bestand) stands as `beendet`; the resting one gets no `weckfehler`.
#[test]
fn ein_nachfolger_ohne_grund_von_lauf_bleibt_in_der_liste() {
    let w = Wegwerf::neu("ruhe-ohne-grund");
    let (start, datei, mut b) = ein_ruhender_im_bestand(&w);
    let alt = b["sitzungen"][0]["id"].as_str().expect("id").to_owned();
    let mut folge = b["sitzungen"][0].clone();
    folge["id"] = json!("s-9");
    folge["zustand"] = json!("beendet");
    folge["code"] = json!(0);
    folge["fortsetzung_von"] = json!(alt);
    b["sitzungen"]
        .as_array_mut()
        .expect("sitzungen")
        .push(folge);
    std::fs::write(&datei, b.to_string()).expect("Bestand");
    let mut p = Prozess::starten(&w, &start);
    let mut v = Probe::neu(&w.socket(), false);
    for _ in 0..5 {
        takt(&mut v);
        v.lesen(Duration::from_millis(50));
    }
    let l = liste(&mut v);
    assert_eq!(ids(&l), [alt.clone(), "s-9".to_owned()]);
    assert_eq!(eintrag(&l, "s-9")["zustand"], "beendet", "{l:?}");
    assert_eq!(eintrag(&l, &alt).get("weckfehler"), None, "{l:?}");
    p.signal("TERM");
    assert_eq!(p.warte_ende(Duration::from_secs(15)), Some(0));
}

/// A local server that answers every request after `verzoegerung` with `503`, as in `tests/messung.rs`; each accepted connection is
/// reported on the channel.
fn langsamer_server(verzoegerung: Duration) -> (u16, Receiver<Instant>) {
    let hoerer = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = hoerer.local_addr().expect("address").port();
    let (sender, empfang) = channel();
    std::thread::spawn(move || {
        for strom in hoerer.incoming() {
            let Ok(mut strom) = strom else { continue };
            let _ = sender.send(Instant::now());
            std::thread::spawn(move || {
                let mut puffer = [0_u8; 4096];
                let _ = strom.set_read_timeout(Some(Duration::from_millis(200)));
                let _ = strom.read(&mut puffer);
                std::thread::sleep(verzoegerung);
                let _ = strom.write_all(
                    b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                );
            });
        }
    });
    (port, empfang)
}

/// DI-R3 and DI-R6 point 1 while the waking waits for its measurement: the session runs `pi` on a local route, whose server answers late
/// (`tests/messung.rs`). Until the successor starts, `Beenden` and `Abschalten` of the paused session are `schon_fortgesetzt`; then the
/// successor starts and folds.
#[test]
fn ein_aufwachen_wartet_auf_die_messung() {
    let w = Wegwerf::neu("ruhe-messung");
    let (port, empfang) = langsamer_server(Duration::from_secs(3));
    let einst = w.0.join("einst-lokal.json");
    std::fs::write(
        &einst,
        json!({"fassung": 2, "klassen": ["oeffentlich", "intern", "kundendaten"], "vorgabestufe": "kundendaten",
            "routen": [
                {"schluessel": "lokal-langsam", "art": "lokal", "klasse": "kundendaten",
                 "ziel": format!("http://127.0.0.1:{port}/v1"), "modell": "qwen3:8b", "netzziele": []}],
            "kunden": [{"schluessel": "k-beispiel", "erlaubt": ["lokal-langsam"], "verboten": []}],
            "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []}})
        .to_string(),
    )
    .expect("settings");
    std::fs::set_permissions(&einst, std::fs::Permissions::from_mode(0o600)).expect("mode 0600");
    let heim = w.0.join("heim");
    std::fs::create_dir(&heim).expect("home");
    let start = lauf_start(
        &w,
        &json!({"*": laeuft()}),
        &json!({"einstellungen": einst.to_string_lossy(), "modellwahl": {"heim": heim.to_string_lossy()}}),
    );
    let mut p = Prozess::starten(&w, &start);
    let mut v = Probe::neu(&w.socket(), false);
    let pi = json!({"fassung": 2, "harness": "pi", "modell": "qwen3:8b", "route": "lokal-langsam", "kunde": "k-beispiel",
        "arbeitsordner": "/tmp", "effort": null, "name": null});
    let s1 = antwort(&mut v, &starten_ereignis(&pi)).expect("start");
    empfang
        .recv_timeout(Duration::from_secs(10))
        .expect("the start measured the server");
    los(&mut v, &s1);
    v.ereignis(&json!({"art": "Pausieren", "sitzung": s1}));
    warte_zustand(&mut v, &s1, "pausiert");
    warte_kindende(&mut v, &s1);
    let n = v.nachrichten.len();
    v.ereignis(&json!({"art": "Wecken", "sitzung": s1}));
    empfang
        .recv_timeout(Duration::from_secs(10))
        .expect("the waking measured the server");
    for art in ["Beenden", "Abschalten"] {
        assert_eq!(
            abgelehnt(&mut v, &json!({"art": art, "sitzung": s1}))["grund"],
            "schon_fortgesetzt",
            "{art}"
        );
    }
    assert!(
        v.warte(Duration::from_secs(15), |p| p.nachrichten[n..]
            .iter()
            .any(|m| m["art"] == "Gestartet")),
        "the successor starts after the measurement"
    );
    let s2 = v.nachrichten[n..]
        .iter()
        .find(|m| m["art"] == "Gestartet")
        .and_then(|m| m["sitzung"].as_str())
        .expect("identifier")
        .to_owned();
    los(&mut v, &s2);
    warte_faltung(&mut v, &s1, &s2);
    p.signal("TERM");
    assert_eq!(p.warte_ende(Duration::from_secs(15)), Some(0));
}

/// DI-R5 point 2: a waking starts only after the child of the resting session ended. The child of the plan `warte` ignores SIGHUP, so it
/// ends only by the SIGKILL of the service 1 s after `Pausieren`; right after `Gestartet` its end must be known.
#[test]
fn das_aufwachen_wartet_auf_das_kindende() {
    let w = Wegwerf::neu("ruhe-kindende");
    let mut p = Prozess::starten(
        &w,
        &lauf_start(&w, &json!({"*": {"modus": "warte", "sek": 60}}), &json!({})),
    );
    let mut v = Probe::neu(&w.socket(), false);
    let s1 = laufend(&mut v);
    // the child ignores SIGHUP once it wrote its process id
    let ende = Instant::now() + Duration::from_secs(20);
    loop {
        let z = v.zustand();
        let zeilen = z["dienst"]["traeger_zeilen"][&s1].to_string();
        if zeilen.contains("PID=") {
            break;
        }
        assert!(Instant::now() < ende, "no PID line of {s1}: {z}");
        takt(&mut v);
        v.lesen(Duration::from_millis(50));
    }
    v.ereignis(&json!({"art": "Pausieren", "sitzung": s1}));
    let n = v.nachrichten.len();
    v.ereignis(&json!({"art": "Wecken", "sitzung": s1}));
    assert!(
        v.warte(Duration::from_secs(15), |p| p.nachrichten[n..]
            .iter()
            .any(|m| m["art"] == "Gestartet")),
        "the successor starts after the end of the child"
    );
    let z = v.zustand();
    assert_eq!(
        z["dienst"]["kind"][&s1]["ende"], true,
        "the successor started before the child of {s1} ended: {z}"
    );
    p.signal("TERM");
    assert_eq!(p.warte_ende(Duration::from_secs(15)), Some(0));
}
