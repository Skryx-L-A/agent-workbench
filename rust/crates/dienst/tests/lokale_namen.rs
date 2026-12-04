//! The names of the local measurement in `Startwahl` and the check of a start at an open local route (contract `dienst`, Nachtrag
//! 30.11.2026 "Namen der lokalen Messung in der `Startwahl`"). The server of the test is an own `TcpListener` on 127.0.0.1 (port 0)
//! in the form of an `OpenAI` server: `GET /v1/models` gives `data[].id` after a delay, `GET /api/tags` gives 404. The child is a
//! shell script as in `tests/modellwahl.rs`. Every wait is for a state with a deadline.

#![cfg(any(target_os = "linux", target_os = "macos"))]

mod gemeinsam;

use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gemeinsam::{DIENST, Probe, Prozess, Wegwerf, startdatei};
use serde_json::{Value, json};

/// How long the server of the test holds its answer to `GET /v1/models`.
const VERZOEGERUNG: Duration = Duration::from_millis(1000);

/// The child: copies its start file (the last argument) to `start-<id>.json` and its arguments to `argv-<id>` (one per line), then
/// waits until the file `ende` exists.
fn programm(w: &Wegwerf) -> String {
    let pfad = w.0.join("kind.sh");
    let d = w.0.display();
    let skript = format!(
        "#!/bin/sh\nfor a; do D=\"$a\"; done\nS=$(basename \"$(dirname \"$D\")\")\nprintf '%s\\n' \"$@\" > \"{d}/argv-$S.tmp\"\n\
         mv \"{d}/argv-$S.tmp\" \"{d}/argv-$S\"\ncp \"$D\" \"{d}/start-$S.tmp\"\nmv \"{d}/start-$S.tmp\" \"{d}/start-$S.json\"\n\
         while [ ! -e \"{d}/ende\" ]; do sleep 0.05; done\nexit 0\n"
    );
    std::fs::write(&pfad, skript).expect("script");
    std::fs::set_permissions(&pfad, std::fs::Permissions::from_mode(0o700)).expect("mode");
    pfad.to_string_lossy().into_owned()
}

/// The names the server lists now; the test changes them while the service runs.
type Namen = Arc<Mutex<Vec<String>>>;

/// The server of the test: `GET /v1/models` answers after [`VERZOEGERUNG`] with `{"object": "list", "data": [{"id": ..}..]}` of the
/// names now, every other request at once with 404. Each connection has its own thread.
fn server(namen: &Namen) -> u16 {
    let hoerer = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = hoerer.local_addr().expect("address").port();
    let namen = Arc::clone(namen);
    std::thread::spawn(move || {
        for strom in hoerer.incoming() {
            let Ok(mut strom) = strom else { continue };
            let namen = Arc::clone(&namen);
            std::thread::spawn(move || {
                let mut puffer = [0_u8; 4096];
                let _ = strom.set_read_timeout(Some(Duration::from_millis(500)));
                let n = strom.read(&mut puffer).unwrap_or(0);
                let zeile = String::from_utf8_lossy(&puffer[..n]).into_owned();
                let antwort = if zeile.starts_with("GET /v1/models ") {
                    std::thread::sleep(VERZOEGERUNG);
                    let daten: Vec<Value> = namen
                        .lock()
                        .expect("names")
                        .iter()
                        .map(|n| json!({"id": n, "object": "model", "owned_by": "test"}))
                        .collect();
                    let koerper = json!({"object": "list", "data": daten}).to_string();
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{koerper}",
                        koerper.len()
                    )
                } else {
                    "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                        .to_owned()
                };
                let _ = strom.write_all(antwort.as_bytes());
            });
        }
    });
    port
}

/// Settings of fassung 2 with the open local route `lokal-frei` (target the server of the test, no model) and the local route
/// `lokal-fest` with the fixed model `qwen3:8b` at the same target.
fn einstellungen(port: u16) -> Value {
    let ziel = format!("http://127.0.0.1:{port}/v1");
    json!({"fassung": 2, "klassen": ["oeffentlich", "intern", "kundendaten"], "vorgabestufe": "kundendaten",
        "routen": [
            {"schluessel": "lokal-frei", "art": "lokal", "klasse": "kundendaten", "ziel": ziel, "netzziele": []},
            {"schluessel": "lokal-fest", "art": "lokal", "klasse": "kundendaten", "ziel": ziel, "modell": "qwen3:8b",
             "netzziele": []}],
        "kunden": [{"schluessel": "k-beispiel", "erlaubt": ["lokal-frei", "lokal-fest"], "verboten": []}],
        "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []}})
}

/// The service with the settings of [`einstellungen`] and, with `heim`, `lauf.modellwahl`.
fn dienst(w: &Wegwerf, port: u16, heim: Option<&Path>) -> (Prozess, Probe) {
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
    });
    if let Some(h) = heim {
        start["lauf"]["modellwahl"] = json!({"heim": h.to_string_lossy()});
    }
    let prozess = Prozess::starten(w, &start);
    let probe = Probe::neu(&w.socket(), false);
    (prozess, probe)
}

fn heim(w: &Wegwerf) -> PathBuf {
    let h = w.0.join("heim");
    std::fs::create_dir(&h).expect("home");
    h
}

fn ende(mut prozess: Prozess, w: &Wegwerf) {
    std::fs::write(w.0.join("ende"), "").expect("ende");
    prozess.signal("TERM");
    assert_eq!(prozess.warte_ende(Duration::from_secs(15)), Some(0));
}

fn namen(liste: &[&str]) -> Namen {
    Arc::new(Mutex::new(liste.iter().map(|n| (*n).to_owned()).collect()))
}

fn setzen(n: &Namen, liste: &[&str]) {
    *n.lock().expect("names") = liste.iter().map(|n| (*n).to_owned()).collect();
}

/// The field `modelle` of the route `schluessel` in the `Startwahl` `s` (`null` without the field).
fn modelle(s: &Value, schluessel: &str) -> Value {
    s["routen"]
        .as_array()
        .and_then(|r| r.iter().find(|r| r["schluessel"] == schluessel))
        .map_or(Value::Null, |r| {
            r.get("modelle").cloned().unwrap_or(Value::Null)
        })
}

fn startwahlen(p: &Probe) -> Vec<Value> {
    p.nachrichten
        .iter()
        .filter(|m| m["art"] == "Startwahl")
        .cloned()
        .collect()
}

/// The field `modelle` of `lokal-frei` with the names `namen` for both harnesses.
fn beide(namen: &[&str]) -> Value {
    json!([{"harness": "pi", "namen": namen}, {"harness": "opencode", "namen": namen}])
}

/// Waits until a `Startwahl` carries `soll` at `lokal-frei` (at most `frist`).
fn warte_modelle(p: &mut Probe, soll: &Value, frist: Duration) -> bool {
    p.warte(frist, |p| {
        startwahlen(p)
            .last()
            .is_some_and(|s| &modelle(s, "lokal-frei") == soll)
    })
}

/// Points 1 to 4: the first `Startwahl` comes before any finished measurement and carries empty names (never `auto`); after the
/// measurement the names of the server that are waehlbar (no name with `auto` as a part of its own); a changed list of the server
/// reaches the page without a start; the route with a model has no field. Counter proofs `ohne_messung_namen` (the rebuild measures
/// itself: the first `Startwahl` carries names) and `auto_zurueck` (a route without a list gets `auto`).
#[test]
fn die_startwahl_traegt_die_gemessenen_namen() {
    let w = Wegwerf::neu("ln-startwahl");
    let h = heim(&w);
    let liste = namen(&["qwen3:8b", "auto", "llama3.3:70b", "qwen-auto"]);
    let port = server(&liste);
    let (prozess, mut p) = dienst(&w, port, Some(&h));
    assert!(
        p.warte(Duration::from_secs(10), |p| !startwahlen(p).is_empty()),
        "no Startwahl"
    );
    let erste = startwahlen(&p)[0].clone();
    assert_eq!(modelle(&erste, "lokal-frei"), beide(&[]), "{erste}");
    assert_eq!(modelle(&erste, "lokal-fest"), Value::Null, "{erste}");
    assert!(
        warte_modelle(
            &mut p,
            &beide(&["qwen3:8b", "llama3.3:70b"]),
            Duration::from_secs(15)
        ),
        "the measured names did not come: {:?}",
        startwahlen(&p).last()
    );
    let _ = writeln!(
        std::io::stderr(),
        "gemessen: {}",
        modelle(startwahlen(&p).last().expect("Startwahl"), "lokal-frei")
    );
    // a new list of the server goes out without a start (a new measurement at the latest 10 s after the end of the last)
    setzen(&liste, &["mistral:7b"]);
    assert!(
        warte_modelle(&mut p, &beide(&["mistral:7b"]), Duration::from_secs(20)),
        "the new list did not go out: {:?}",
        startwahlen(&p).last()
    );
    // a list with only names with `auto` as a part gives empty names, never `auto`
    setzen(&liste, &["auto", "x-auto"]);
    assert!(
        warte_modelle(&mut p, &beide(&[]), Duration::from_secs(20)),
        "the list with auto only did not give empty names: {:?}",
        startwahlen(&p).last()
    );
    for s in startwahlen(&p) {
        assert!(!s.to_string().contains("\"auto\""), "auto in {s}");
    }
    ende(prozess, &w);
}

fn start(modell: &Value, route: &str, effort: &Value) -> Value {
    json!({"fassung": 2, "harness": "pi", "modell": modell, "route": route, "kunde": "k-beispiel", "arbeitsordner": "/tmp",
           "effort": effort, "name": null})
}

/// Sends `Starten` and returns the identifier of `Gestartet` or the whole refusal.
fn starten(p: &mut Probe, start: &Value) -> Result<String, Value> {
    starten_mit(p, start, &json!({}))
}

/// [`starten`] with more keys of the event (`orchestrator`, `rolle`).
fn starten_mit(p: &mut Probe, start: &Value, extra: &Value) -> Result<String, Value> {
    let (n, a) = (p.nachrichten.len(), p.ablehnungen_voll.len());
    let mut e = json!({"art": "Starten", "kennung": gemeinsam::start_kennung(), "start": start});
    for (k, v) in extra.as_object().into_iter().flatten() {
        e[k] = v.clone();
    }
    p.ereignis(&e);
    assert!(
        p.warte(Duration::from_secs(20), |p| p.ablehnungen_voll.len() > a
            || p.nachrichten[n..].iter().any(|m| m["art"] == "Gestartet")),
        "no answer to {e}"
    );
    if let Some(m) = p.nachrichten[n..].iter().find(|m| m["art"] == "Gestartet") {
        return Ok(m["sitzung"].as_str().expect("id").to_owned());
    }
    Err(p.ablehnungen_voll[a].clone())
}

/// The start file the child got.
fn startdatei_von(w: &Wegwerf, sid: &str) -> Value {
    let pfad = w.0.join(format!("start-{sid}.json"));
    let ende = Instant::now() + Duration::from_secs(15);
    loop {
        if let Ok(b) = std::fs::read(&pfad) {
            return serde_json::from_slice(&b).expect("start file");
        }
        assert!(Instant::now() < ende, "{} did not appear", pfad.display());
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The field `modellwahl` of the entry of `sid` in the last `Sitzungsliste` (`null` without the field): the hint the page shows at
/// the session (contract `seite`, addendum of 29.11.2026; `ansicht::modellwahl::Modellwahl::kurz`).
fn modellwahl_feld(p: &mut Probe, sid: &str) -> Value {
    let _ = p.zustand();
    p.nachrichten
        .iter()
        .rev()
        .find(|m| m["art"] == "Sitzungsliste")
        .and_then(|m| m["sitzungen"].as_array().cloned())
        .unwrap_or_default()
        .into_iter()
        .find(|e| e["id"] == sid)
        .and_then(|e| e.get("modellwahl").cloned())
        .unwrap_or(Value::Null)
}

/// The arguments the child of `sid` got.
fn argv(w: &Wegwerf, sid: &str) -> Vec<String> {
    let pfad = w.0.join(format!("argv-{sid}"));
    let ende = Instant::now() + Duration::from_secs(15);
    loop {
        if let Ok(b) = std::fs::read_to_string(&pfad) {
            return b.lines().map(str::to_owned).collect();
        }
        assert!(Instant::now() < ende, "{} did not appear", pfad.display());
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn kein_modell(grund: &str) -> Value {
    json!({"grund": grund, "code": "modellwahl.kein_waehlbares_modell", "text": "kein waehlbares Modell"})
}

/// Point 5: a name of the measurement starts as it came; a name that the server does not list never reaches the start file (way (b):
/// the first waehlbar entry); with an effort the entry does not have, way (a) keeps the model without the effort; without a waehlbar
/// entry the start ends without a start file. Counter proof `fremdes_modell_angenommen` (way (a) in every lage: the foreign name
/// starts).
#[test]
fn ein_start_nimmt_nur_ein_gemessenes_modell() {
    let wegwerf = Wegwerf::neu("ln-start");
    let hm = heim(&wegwerf);
    let liste = namen(&["qwen3:8b", "llama3.3:70b"]);
    let port = server(&liste);
    let (prozess, mut p) = dienst(&wegwerf, port, Some(&hm));
    let sid = starten(
        &mut p,
        &start(&json!("llama3.3:70b"), "lokal-frei", &Value::Null),
    )
    .expect("measured name");
    let s = startdatei_von(&wegwerf, &sid);
    assert_eq!(
        (&s["modell"], &s["effort"]),
        (&json!("llama3.3:70b"), &Value::Null),
        "{s}"
    );
    assert_eq!(
        modellwahl_feld(&mut p, &sid),
        Value::Null,
        "a measured name has no hint"
    );
    let sid = starten(
        &mut p,
        &start(&json!("fremd:1b"), "lokal-frei", &Value::Null),
    )
    .expect("the choice of the workbench");
    let s = startdatei_von(&wegwerf, &sid);
    let _ = writeln!(std::io::stderr(), "fremd -> {}", s["modell"]);
    assert_eq!(
        s["modell"],
        json!("qwen3:8b"),
        "a foreign name reached the start file: {s}"
    );
    // the human sees at the session that the workbench chose the model (the same field as at the fallback of copilot)
    let feld = modellwahl_feld(&mut p, &sid);
    let _ = writeln!(std::io::stderr(), "hinweis fremd -> {feld}");
    assert_eq!(
        feld,
        json!({"hinweis": "modellwahl.modell_nicht_waehlbar", "weg": "ohne_effort", "wahl": "werkbank"})
    );
    let sid = starten(
        &mut p,
        &start(&json!("llama3.3:70b"), "lokal-frei", &json!("high")),
    )
    .expect("way (a) in lage 4");
    let s = startdatei_von(&wegwerf, &sid);
    assert_eq!(
        (&s["modell"], &s["effort"]),
        (&json!("llama3.3:70b"), &Value::Null),
        "{s}"
    );
    assert_eq!(
        modellwahl_feld(&mut p, &sid),
        json!({"hinweis": "modellwahl.effort_nicht_waehlbar", "weg": "ohne_effort"})
    );
    // a server without a waehlbar entry: the start ends
    setzen(&liste, &["auto"]);
    let abgelehnt = starten(
        &mut p,
        &start(&json!("fremd:1b"), "lokal-frei", &Value::Null),
    )
    .expect_err("no waehlbar entry");
    let _ = writeln!(std::io::stderr(), "ohne waehlbaren Eintrag -> {abgelehnt}");
    assert_eq!(abgelehnt, kein_modell("modellwahl.keine_waehlbar"));
    // the route with a model keeps way (a), as before
    let sid = starten(
        &mut p,
        &start(&json!("qwen3:8b"), "lokal-fest", &Value::Null),
    )
    .expect("route with a model");
    assert_eq!(startdatei_von(&wegwerf, &sid)["modell"], json!("qwen3:8b"));
    ende(prozess, &wegwerf);
}

/// Point 6: without `lauf.modellwahl` a start of pi at an open local route ends at once, without a measurement; the route with a
/// model starts as before; no route carries `modelle`.
#[test]
fn ohne_modellwahl_kein_start() {
    let w = Wegwerf::neu("ln-ohne");
    let liste = namen(&["qwen3:8b"]);
    let port = server(&liste);
    let (prozess, mut p) = dienst(&w, port, None);
    let a = starten(
        &mut p,
        &start(&json!("qwen3:8b"), "lokal-frei", &Value::Null),
    )
    .expect_err("fail closed");
    assert_eq!(a, kein_modell("modellwahl.nicht_geprueft"));
    let sid = starten(
        &mut p,
        &start(&json!("qwen3:8b"), "lokal-fest", &Value::Null),
    )
    .expect("route with a model");
    assert_eq!(startdatei_von(&w, &sid)["modell"], json!("qwen3:8b"));
    for s in startwahlen(&p) {
        assert_eq!(modelle(&s, "lokal-frei"), Value::Null, "{s}");
    }
    ende(prozess, &w);
}

/// Nachtrag 1 (decision of the operator, 28.11.2026: a worker does not start, its orchestrator gets the error): a start of a worker
/// with a foreign name at an open local route gets no fallback in the service. Its start file keeps the foreign name, it has no hint,
/// and its child gets `--worker`; "Lauf starten" then ends in step 4b with exit code 69 `lauf.modell_nicht_waehlbar` before any
/// marker (`crates/lauf/src/ablauf/tests.rs`, `step_4b_checks_the_model_of_the_start_at_a_route_without_a_model`). Counter proof
/// `worker_mit_ersatz` (the service gives a worker way (b)).
#[test]
fn ein_worker_mit_fremdem_namen_bekommt_keinen_ersatz() {
    let wegwerf = Wegwerf::neu("ln-worker");
    let hm = heim(&wegwerf);
    let liste = namen(&["qwen3:8b", "llama3.3:70b"]);
    let port = server(&liste);
    let (prozess, mut p) = dienst(&wegwerf, port, Some(&hm));
    let o = starten(
        &mut p,
        &start(&json!("qwen3:8b"), "lokal-fest", &Value::Null),
    )
    .expect("orchestrator");
    let fremd = start(&json!("fremd:1b"), "lokal-frei", &Value::Null);
    let sid = starten_mit(
        &mut p,
        &fremd,
        &json!({"orchestrator": o, "rolle": "pruefer"}),
    )
    .expect("worker");
    let s = startdatei_von(&wegwerf, &sid);
    assert_eq!(
        s["modell"],
        json!("fremd:1b"),
        "the service replaced the name of a worker: {s}"
    );
    assert_eq!(
        modellwahl_feld(&mut p, &sid),
        Value::Null,
        "a worker gets no hint"
    );
    let a = argv(&wegwerf, &sid);
    assert_eq!(a.get(2).map(String::as_str), Some("--worker"), "{a:?}");
    ende(prozess, &wegwerf);
}
