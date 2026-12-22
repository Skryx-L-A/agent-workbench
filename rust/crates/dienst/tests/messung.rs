//! The measurement of a local server for the fallback of a start by the human (contract `dienst`, Nachtrag "Modellwahl beim Start
//! (28.11.2026)", point 3): `pi` and `opencode` on a local route measure the target of the route (`modellwahl::lokal::messen`, up to
//! 2 s per step). The server of the test is an own `TcpListener` on 127.0.0.1 (port 0) that answers only after a delay; the child
//! is a shell script as in `tests/modellwahl.rs`. Every wait is for a state with a deadline.

#![cfg(any(target_os = "linux", target_os = "macos"))]

mod gemeinsam;

use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use gemeinsam::{DIENST, Probe, Prozess, Wegwerf, startdatei};
use serde_json::{Value, json};

/// How long the server of the test holds its answer.
const VERZOEGERUNG: Duration = Duration::from_millis(1500);

/// The child: copies its start file (the last argument) to `start-<id>.json`, then waits until the file `ende` exists.
fn programm(w: &Wegwerf) -> String {
    let pfad = w.0.join("kind.sh");
    let d = w.0.display();
    let skript = format!(
        "#!/bin/sh\nfor a; do D=\"$a\"; done\nS=$(basename \"$(dirname \"$D\")\")\n\
         cp \"$D\" \"{d}/start-$S.tmp\"\nmv \"{d}/start-$S.tmp\" \"{d}/start-$S.json\"\n\
         while [ ! -e \"{d}/ende\" ]; do sleep 0.05; done\nexit 0\n"
    );
    std::fs::write(&pfad, skript).expect("script");
    std::fs::set_permissions(&pfad, std::fs::Permissions::from_mode(0o700)).expect("mode");
    pfad.to_string_lossy().into_owned()
}

/// A local server that answers every request after `verzoegerung` with `503` (not usable: the list is "nicht geprueft", and pi
/// takes way (a)). Each accepted connection is reported on the channel; each connection has its own thread, so two measurements
/// wait at the same time.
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

/// Settings of fassung 2 with the local route `lokal-langsam` to the server of the test (fixed model `qwen3:8b`).
fn einstellungen(port: u16) -> Value {
    json!({"fassung": 2, "klassen": ["oeffentlich", "intern", "kundendaten"], "vorgabestufe": "kundendaten",
        "routen": [
            {"schluessel": "lokal-langsam", "art": "lokal", "klasse": "kundendaten", "ziel": format!("http://127.0.0.1:{port}/v1"),
             "modell": "qwen3:8b", "netzziele": []}],
        "kunden": [{"schluessel": "k-beispiel", "erlaubt": ["lokal-langsam"], "verboten": []}],
        "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []}})
}

/// The service with `lauf.modellwahl` (a home of the test without a list) and the settings of [`einstellungen`].
fn dienst(w: &Wegwerf, port: u16) -> (Prozess, Probe) {
    dienst_mit(w, port, &json!({}))
}

/// [`dienst`] with more keys of `lauf`.
fn dienst_mit(w: &Wegwerf, port: u16, lauf_zusatz: &Value) -> (Prozess, Probe) {
    let heim = w.0.join("heim");
    std::fs::create_dir(&heim).expect("home");
    let datei = w.0.join("einst.json");
    std::fs::write(&datei, einstellungen(port).to_string()).expect("settings");
    // Nachtrag "Arbeitskopie nach E4" point 4: the service writes the settings file only with the mode 0600
    std::fs::set_permissions(&datei, std::fs::Permissions::from_mode(0o600)).expect("mode 0600");
    let mut start = startdatei(w, &[DIENST], &json!({}));
    let o = start.as_object_mut().expect("object");
    o.remove("kind");
    o.remove("groesse");
    start["anfang"]["sitzungen"] = json!([]);
    start["lauf"] = json!({
        "programm": programm(w),
        "env": {"LC_ALL": "C.UTF-8", "PATH": "/usr/bin:/bin"},
        "groesse": [40, 10],
        "einstellungen": datei.to_string_lossy(),
        "modellwahl": {"heim": heim.to_string_lossy()},
    });
    for (k, v) in lauf_zusatz.as_object().into_iter().flatten() {
        start["lauf"][k] = v.clone();
    }
    let prozess = Prozess::starten(w, &start);
    let probe = Probe::neu(&w.socket(), false);
    (prozess, probe)
}

fn ende(mut prozess: Prozess, w: &Wegwerf) {
    std::fs::write(w.0.join("ende"), "").expect("ende");
    prozess.signal("TERM");
    assert_eq!(prozess.warte_ende(Duration::from_secs(15)), Some(0));
}

/// The start of pi on the slow local route.
fn starten_ereignis() -> Value {
    json!({"art": "Starten", "kennung": gemeinsam::start_kennung(), "start": {"fassung": 2, "harness": "pi", "modell": "qwen3:8b", "route": "lokal-langsam",
           "kunde": "k-beispiel", "arbeitsordner": "/tmp", "effort": null, "name": null}})
}

/// Waits for the first connection of a measurement at the server.
fn angenommen(empfang: &Receiver<Instant>) -> Instant {
    empfang
        .recv_timeout(Duration::from_secs(10))
        .expect("the service measured the server")
}

fn gestartet(p: &Probe) -> Vec<String> {
    p.nachrichten
        .iter()
        .filter(|m| m["art"] == "Gestartet")
        .filter_map(|m| m["sitzung"].as_str().map(str::to_owned))
        .collect()
}

fn startdatei_da(w: &Wegwerf, sid: &str) -> bool {
    w.0.join(format!("start-{sid}.json")).exists()
}

/// The folder of the session `sid` below the socket folder.
fn ordner(w: &Wegwerf, sid: &str) -> PathBuf {
    w.socket().parent().expect("folder").join(sid)
}

/// Waits until the start file of `sid` exists (at most 10 s).
fn warte_startdatei(w: &Wegwerf, sid: &str) -> bool {
    let ende = Instant::now() + Duration::from_secs(10);
    while !startdatei_da(w, sid) && Instant::now() < ende {
        std::thread::sleep(Duration::from_millis(10));
    }
    startdatei_da(w, sid)
}

/// The identifiers of the last `Sitzungsliste` of `p`.
fn liste(p: &mut Probe) -> Vec<String> {
    let _ = p.zustand();
    p.nachrichten
        .iter()
        .rev()
        .find(|m| m["art"] == "Sitzungsliste")
        .and_then(|m| m["sitzungen"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|e| e["id"].as_str().map(str::to_owned))
        .collect()
}

/// The measurement and the loop: while the service measures the server of a start in its thread, a second client asks for the state
/// and gets its answer at once (under 500 ms; before the thread it waited for the measurement, measured 1524 ms). The start goes on
/// after the measurement and gets `s-1`. Counter proof `messung_in_der_schleife` (the measurement runs in the loop again).
#[test]
fn die_messung_haelt_die_schleife_nicht_an() {
    let w = Wegwerf::neu("mf-halt");
    let (port, empfang) = langsamer_server(VERZOEGERUNG);
    let (prozess, mut a) = dienst(&w, port);
    let _ = a.zustand();
    a.ereignis(&starten_ereignis());
    let beginn = angenommen(&empfang);
    let mut b = Probe::neu(&w.socket(), false);
    let vorher = Instant::now();
    let _ = b.zustand();
    let dauer = vorher.elapsed();
    let _ = writeln!(
        std::io::stderr(),
        "answer to the second client: {} ms (measurement under way for {} ms when it asked)",
        dauer.as_millis(),
        vorher.duration_since(beginn).as_millis()
    );
    assert!(
        dauer < Duration::from_millis(500),
        "the loop waited for the measurement: {} ms",
        dauer.as_millis()
    );
    assert!(
        gestartet(&a).is_empty(),
        "started before the measurement ended"
    );
    assert!(a.warte(Duration::from_secs(10), |p| !gestartet(p).is_empty()));
    assert_eq!(gestartet(&a), ["s-1"]);
    assert!(warte_startdatei(&w, "s-1"));
    ende(prozess, &w);
}

/// Two starts measure at the same time: the server sees the second measurement before it answers the first, and both start, with
/// the identifiers `s-1` and `s-2`.
#[test]
fn zwei_starts_messen_zugleich() {
    let w = Wegwerf::neu("mf-zwei");
    let (port, empfang) = langsamer_server(VERZOEGERUNG);
    let (prozess, mut a) = dienst(&w, port);
    let mut b = Probe::neu(&w.socket(), false);
    let _ = (a.zustand(), b.zustand());
    a.ereignis(&starten_ereignis());
    let erste = angenommen(&empfang);
    b.ereignis(&starten_ereignis());
    let zweite = angenommen(&empfang);
    let abstand = zweite.duration_since(erste);
    let _ = writeln!(
        std::io::stderr(),
        "second measurement {} ms after the first",
        abstand.as_millis()
    );
    assert!(
        abstand < Duration::from_secs(1),
        "the second measurement waited for the first: {} ms",
        abstand.as_millis()
    );
    assert!(a.warte(Duration::from_secs(10), |p| !gestartet(p).is_empty()));
    assert!(b.warte(Duration::from_secs(10), |p| !gestartet(p).is_empty()));
    let mut alle = [gestartet(&a), gestartet(&b)].concat();
    alle.sort();
    assert_eq!(alle, ["s-1", "s-2"]);
    assert!(warte_startdatei(&w, "s-1") && warte_startdatei(&w, "s-2"));
    ende(prozess, &w);
}

/// The end of the connection of the starting client during the measurement: no session, no folder and no start file come of it,
/// and the identifier stays free (it is taken only at the start file): the next start gets `s-1`. A `Beenden` during the measurement
/// is answered at once; the start that waits has no identifier yet, so `Beenden s-1` is `sitzung_unbekannt`, and that start goes on.
/// Counter proof `start_nach_abbruch` (a start broken off during the measurement writes a start file after all).
#[test]
fn abbruch_waehrend_der_messung() {
    let w = Wegwerf::neu("mf-abbruch");
    let (port, empfang) = langsamer_server(VERZOEGERUNG);
    let (prozess, mut a) = dienst(&w, port);
    let _ = a.zustand();
    a.ereignis(&starten_ereignis());
    let _ = angenommen(&empfang);
    drop(a);
    // the measurement ends after VERZOEGERUNG; then the loop has the result
    std::thread::sleep(VERZOEGERUNG + Duration::from_millis(700));
    let mut b = Probe::neu(&w.socket(), false);
    assert_eq!(liste(&mut b), Vec::<String>::new(), "a session came of it");
    assert!(
        !ordner(&w, "s-1").exists(),
        "a folder of the session was made"
    );
    assert!(!startdatei_da(&w, "s-1"), "a start file was written");
    // Beenden during the measurement of the next start
    b.ereignis(&starten_ereignis());
    let _ = angenommen(&empfang);
    let n = b.ablehnungen.len();
    let vorher = Instant::now();
    b.ereignis(&json!({"art": "Beenden", "sitzung": "s-1"}));
    assert!(b.warte(Duration::from_secs(10), |p| p.ablehnungen.len() > n));
    let dauer = vorher.elapsed();
    assert_eq!(b.ablehnungen[n], "sitzung_unbekannt");
    assert!(
        dauer < Duration::from_millis(500),
        "Beenden waited for the measurement: {} ms",
        dauer.as_millis()
    );
    assert!(b.warte(Duration::from_secs(10), |p| !gestartet(p).is_empty()));
    assert_eq!(
        gestartet(&b),
        ["s-1"],
        "the identifier was taken by the broken start"
    );
    assert!(warte_startdatei(&w, "s-1"));
    ende(prozess, &w);
}

/// The same start identifier from a second client during the measurement, then the end of the first client: after the
/// measurement the second client takes the start over and gets `Gestartet s-1` (Nachtrag 29.11.2026, `startkennung.rs`). Without
/// the takeover the start ends with its first client, and the second waits in vain.
#[test]
fn die_kennung_uebernimmt_der_naechste_nach_der_messung() {
    let w = Wegwerf::neu("mf-uebergabe");
    let (port, empfang) = langsamer_server(VERZOEGERUNG);
    let (prozess, mut a) = dienst(&w, port);
    let mut b = Probe::neu(&w.socket(), false);
    let _ = (a.zustand(), b.zustand());
    let ereignis = starten_ereignis();
    a.ereignis(&ereignis);
    let _ = angenommen(&empfang);
    b.ereignis(&ereignis);
    // the repeat waits for the first start; it measures nothing of its own
    assert!(
        empfang.recv_timeout(Duration::from_millis(300)).is_err(),
        "the repeat measured again"
    );
    let _ = b.zustand();
    drop(a);
    assert!(
        b.warte(Duration::from_secs(10), |p| !gestartet(p).is_empty()),
        "the second client did not take the start over"
    );
    assert_eq!(gestartet(&b), ["s-1"]);
    assert!(warte_startdatei(&w, "s-1"));
    ende(prozess, &w);
}

/// A start identifier starts once (Nachtrag 29.11.2026, `startkennung.rs`): a second client that sends the same identifier during
/// the measurement waits for the first start and then gets the same `Gestartet s-1`; a third client that sends it after the answer
/// gets that answer at once. Neither measures again, and no second session comes of it.
#[test]
fn die_wiederholung_bekommt_die_antwort_des_ersten_starts() {
    let w = Wegwerf::neu("mf-wiederholung");
    let (port, empfang) = langsamer_server(VERZOEGERUNG);
    let (prozess, mut a) = dienst(&w, port);
    let mut b = Probe::neu(&w.socket(), false);
    let _ = (a.zustand(), b.zustand());
    let ereignis = starten_ereignis();
    a.ereignis(&ereignis);
    let _ = angenommen(&empfang);
    b.ereignis(&ereignis);
    assert!(a.warte(Duration::from_secs(10), |p| !gestartet(p).is_empty()));
    assert!(
        b.warte(Duration::from_secs(10), |p| !gestartet(p).is_empty()),
        "the client that waited got no answer"
    );
    assert_eq!(
        (gestartet(&a), gestartet(&b)),
        (vec!["s-1".to_owned()], vec!["s-1".to_owned()])
    );
    let mut c = Probe::neu(&w.socket(), false);
    let _ = c.zustand();
    c.ereignis(&ereignis);
    assert!(
        c.warte(Duration::from_secs(10), |p| !gestartet(p).is_empty()),
        "the repeat after the answer got no answer"
    );
    assert_eq!(gestartet(&c), ["s-1"]);
    assert!(
        empfang.recv_timeout(Duration::from_millis(300)).is_err(),
        "a repeat measured again"
    );
    assert_eq!(liste(&mut c), ["s-1"]);
    assert!(warte_startdatei(&w, "s-1"));
    ende(prozess, &w);
}

/// SIGTERM during the measurement: the service ends at once with 0 (under 1 s; the thread does not hold it, and the server answers
/// only after 1.5 s), and the start leaves no folder and no start file.
#[test]
fn sigterm_waehrend_der_messung() {
    let w = Wegwerf::neu("mf-term");
    let (port, empfang) = langsamer_server(VERZOEGERUNG);
    let (mut prozess, mut a) = dienst(&w, port);
    let _ = a.zustand();
    a.ereignis(&starten_ereignis());
    let _ = angenommen(&empfang);
    let vorher = Instant::now();
    prozess.signal("TERM");
    assert_eq!(prozess.warte_ende(Duration::from_secs(15)), Some(0));
    let dauer = vorher.elapsed();
    let _ = writeln!(
        std::io::stderr(),
        "end of the service {} ms after SIGTERM",
        dauer.as_millis()
    );
    assert!(
        dauer < Duration::from_secs(1),
        "the end waited for the measurement: {} ms",
        dauer.as_millis()
    );
    std::thread::sleep(VERZOEGERUNG);
    assert!(
        !ordner(&w, "s-1").exists(),
        "a folder of the session was made"
    );
    assert!(!startdatei_da(&w, "s-1"), "a start file was written");
}

/// Nachtrag 22.12.2026 of the route state, point 4 (rot vor grün): a route blocked while its start waits for the measurement refuses
/// that start with the code of a blocked route; no child, no start file.
#[test]
fn eine_sperre_waehrend_der_messung_haelt_den_start_auf() {
    let w = Wegwerf::neu("mf-sperre");
    let (port, empfang) = langsamer_server(VERZOEGERUNG);
    let datei = w.0.join("routenlage.json");
    let lage = |status: &str| {
        json!({"fassung": 1, "routen_status": [{"route": "lokal-langsam", "status": status, "grund": "Test"}]})
            .to_string()
    };
    std::fs::write(&datei, lage("frei")).expect("route state");
    let (prozess, mut a) = dienst_mit(&w, port, &json!({"routenlage": datei.to_string_lossy()}));
    let _ = a.zustand();
    a.ereignis(&starten_ereignis());
    let _ = angenommen(&empfang);
    let neu = w.0.join("routenlage.neu");
    std::fs::write(&neu, lage("gesperrt")).expect("route state");
    std::fs::rename(&neu, &datei).expect("replace");
    assert!(
        a.warte(Duration::from_secs(10), |p| !p.ablehnungen_voll.is_empty()
            || !gestartet(p).is_empty())
    );
    assert_eq!(gestartet(&a), Vec::<String>::new());
    let abl = a.ablehnungen_voll[0].clone();
    assert_eq!(abl["code"], "route_gesperrt");
    assert_eq!(abl["text"], "Route lokal-langsam ist gesperrt: Test");
    assert!(!ordner(&w, "s-1").exists() && !startdatei_da(&w, "s-1"));
    ende(prozess, &w);
}
