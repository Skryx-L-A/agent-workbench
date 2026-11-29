//! The fallback of a start by the human (contract `dienst`, Nachtrag "Modellwahl beim Start (28.11.2026)", point 3): with
//! `lauf.modellwahl` the service decides before it writes the start file, with the shared reader `modellwahl`, and shows the note in
//! the `Sitzungsliste` (field `modellwahl`). The child is a shell script (it runs in both builds); the list of `copilot` lies in a
//! home of the test with the reader rule (folder 0700, file 0600). Every wait is for a state with a deadline.

#![cfg(any(target_os = "linux", target_os = "macos"))]

mod gemeinsam;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gemeinsam::{DIENST, Probe, Prozess, Wegwerf, startdatei};
use serde_json::{Value, json};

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

/// Settings of fassung 2: `cloud-frei` without a model, `cloud-fest` with the model `gpt-5.6-sol`, `lokal-zu` a local route whose
/// target listens nowhere (port 9 of the loopback, refused at once), `extra` the block `effort`.
fn einstellungen(extra: &Value) -> Value {
    let netz = json!([{"host": "api.cloud.example", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": true,
                       "pfade": [{"methode": "GET", "pfad": "/copilot_internal/*"}]}]);
    let mut e = json!({"fassung": 2, "klassen": ["oeffentlich", "intern", "kundendaten"], "vorgabestufe": "kundendaten",
        "routen": [
            {"schluessel": "cloud-frei", "art": "cloud", "klasse": "intern", "netzziele": netz},
            {"schluessel": "cloud-fest", "art": "cloud", "klasse": "intern", "modell": "gpt-5.6-sol", "netzziele": netz},
            {"schluessel": "lokal-zu", "art": "lokal", "klasse": "kundendaten", "ziel": "http://127.0.0.1:9/v1",
             "modell": "qwen3:8b", "netzziele": []}],
        "kunden": [{"schluessel": "k-beispiel", "erlaubt": ["lokal-zu"], "verboten": []}],
        "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []}});
    if !extra.is_null() {
        e["effort"] = extra.clone();
    }
    e
}

fn jetzt_ms() -> i64 {
    i64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_millis(),
    )
    .expect("ms")
}

/// The list of `copilot` the holder lays down, below `heim` (contract `modellwahl`, section 1), with the entries `modelle`: one file
/// per target, here the one bound net target `api.cloud.example` of the routes `cloud-frei` and `cloud-fest`.
fn liste_ablegen(heim: &Path, modelle: &Value) {
    let ordner = [".local", "state", "agent-workbench", "halter", "modellwahl"]
        .iter()
        .fold(heim.to_path_buf(), |p, e| p.join(e));
    std::fs::create_dir_all(&ordner).expect("folder");
    std::fs::set_permissions(&ordner, std::fs::Permissions::from_mode(0o700)).expect("mode");
    let liste = json!({"fassung": 1, "harness": "copilot", "anbieter": "copilot", "quelle": "halter-get-models",
        "stand": "gemessen", "grund": null, "gemessen_ms": jetzt_ms() - 1000, "verworfen": 0, "abgeschnitten": false,
        "modelle": modelle});
    let datei = ordner.join("copilot-api.cloud.example.json");
    let tmp = ordner.join("neu.tmp");
    std::fs::write(&tmp, liste.to_string()).expect("list");
    std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600)).expect("mode");
    std::fs::rename(&tmp, &datei).expect("rename");
}

/// An entry of the list: `ja` with `efforts`, or `nein` (`policy_disabled`).
fn ja(modell: &str, efforts: &Value) -> Value {
    json!({"modell": modell, "verfuegbar": "ja", "grund": null, "efforts": efforts})
}

fn nein(modell: &str) -> Value {
    json!({"modell": modell, "verfuegbar": "nein", "grund": "policy_disabled", "efforts": null})
}

/// The end of point 5: `modellwahl.kein_waehlbares_modell` with the note of the lage as `grund`.
fn kein_modell(grund: &str) -> Value {
    json!({"grund": grund, "code": "modellwahl.kein_waehlbares_modell", "text": "kein waehlbares Modell"})
}

/// The service with the settings `einst` and, with `heim`, `lauf.modellwahl`.
fn dienst(w: &Wegwerf, einst: &Value, heim: Option<&Path>) -> (Prozess, Probe) {
    let datei = w.0.join("einst.json");
    std::fs::write(&datei, einst.to_string()).expect("settings");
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

fn ende(mut prozess: Prozess, w: &Wegwerf) {
    std::fs::write(w.0.join("ende"), "").expect("ende");
    prozess.signal("TERM");
    assert_eq!(prozess.warte_ende(Duration::from_secs(15)), Some(0));
}

/// A start structure of fassung 2.
fn start2(harness: &str, modell: &Value, route: &str, effort: &Value) -> Value {
    json!({"fassung": 2, "harness": harness, "modell": modell, "route": route, "kunde": "k-beispiel", "arbeitsordner": "/tmp",
           "effort": effort, "name": null})
}

/// Sends `Starten` and returns the identifier of `Gestartet` or the whole refusal.
fn starten(p: &mut Probe, start: &Value, extra: &Value) -> Result<String, Value> {
    let (n, a) = (p.nachrichten.len(), p.ablehnungen_voll.len());
    let mut e = json!({"art": "Starten", "start": start});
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

fn warte_datei(pfad: &PathBuf) -> Vec<u8> {
    let ende = Instant::now() + Duration::from_secs(15);
    loop {
        if let Ok(b) = std::fs::read(pfad) {
            return b;
        }
        assert!(Instant::now() < ende, "{} did not appear", pfad.display());
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The start file the child got, without `sitzung` and `fortsetzung_von`.
fn startdatei_von(w: &Wegwerf, sid: &str) -> Value {
    let mut s: Value = serde_json::from_slice(&warte_datei(&w.0.join(format!("start-{sid}.json"))))
        .expect("start file");
    let o = s.as_object_mut().expect("object");
    o.remove("sitzung");
    o.remove("fortsetzung_von");
    s
}

fn argv(w: &Wegwerf, sid: &str) -> Vec<String> {
    String::from_utf8(warte_datei(&w.0.join(format!("argv-{sid}"))))
        .expect("text")
        .lines()
        .map(str::to_owned)
        .collect()
}

/// The entry of `sid` in the last list.
fn eintrag(p: &mut Probe, sid: &str) -> Value {
    let _ = p.zustand();
    p.nachrichten
        .iter()
        .rev()
        .find(|m| m["art"] == "Sitzungsliste")
        .and_then(|m| m["sitzungen"].as_array().cloned())
        .unwrap_or_default()
        .into_iter()
        .find(|e| e["id"] == sid)
        .unwrap_or_default()
}

/// Point 5, rule "tragfaehig": copilot without a list ends with `modellwahl.kein_waehlbares_modell` and no start file (way (a) does
/// not hold for copilot, way (b) not in lage 1); with a list way (b) takes the first entry that is available and waehlbar with the
/// effort of the fallback (`weglassen` counts as `medium`); a list without such an entry ends again. A start the list allows stays as
/// it came and has no field; pi takes way (a). Counter proofs `copilot_a_tragfaehig` (way (a) holds for copilot),
/// `ende_mit_startdatei` (the end writes a start file after all) and `rueckfall_ohne_modell` (the fallback takes the way without a
/// model).
#[test]
#[allow(clippy::too_many_lines)] // one service through the lagen of the rule, in the order of the contract
fn copilot_endet_ohne_tragfaehigen_rueckfall_und_nimmt_sonst_die_wahl_der_werkbank() {
    let w = Wegwerf::neu("mw-rueckfall");
    let heim = w.0.join("heim");
    std::fs::create_dir(&heim).expect("home");
    // limits that do not match: one of another harness, one of copilot for another class than the route; the fallback stays
    // `ohne_effort`
    let fremd = json!({"grenzen": [{"harness": "opencode", "erlaubt": ["low"]},
                                    {"harness": "copilot", "klasse": "kundendaten", "erlaubt": ["low"]}]});
    let (prozess, mut p) = dienst(&w, &einstellungen(&fremd), Some(&heim));
    // no list: lage 1, the end, nothing written
    let a = starten(
        &mut p,
        &start2("copilot", &json!("gpt-x"), "cloud-frei", &json!("high")),
        &json!({}),
    )
    .expect_err("the end");
    assert_eq!(a, kein_modell("modellwahl.nicht_geprueft"));
    let ordner = w.socket().parent().expect("folder").to_path_buf();
    assert!(
        !ordner.join("s-1").exists(),
        "a folder of the session was made"
    );
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        !w.0.join("start-s-1.json").exists(),
        "a start file was written"
    );
    // a list: gpt-x is available with medium, gpt-alt is the first entry but takes no medium, gpt-nein is not available
    liste_ablegen(
        &heim,
        &json!([
            ja("gpt-alt", &json!(["low"])),
            ja("gpt-x", &json!(["low", "medium", "high"])),
            nein("gpt-nein")
        ]),
    );
    let s1 = starten(
        &mut p,
        &start2("copilot", &json!("gpt-nein"), "cloud-frei", &json!("high")),
        &json!({}),
    )
    .unwrap_or_else(|a| panic!("refused: {a}"));
    assert_eq!(s1, "s-1", "the end used no identifier");
    assert_eq!(
        startdatei_von(&w, &s1),
        json!({"fassung": 2, "harness": "copilot", "modell": "gpt-x", "route": "cloud-frei", "kunde": "k-beispiel",
               "arbeitsordner": "/tmp", "effort": "weglassen", "name": null})
    );
    assert_eq!(
        eintrag(&mut p, &s1)["modellwahl"],
        json!({"hinweis": "modellwahl.modell_nicht_waehlbar", "weg": "ohne_effort", "wahl": "werkbank"})
    );
    let s2 = starten(
        &mut p,
        &start2("copilot", &json!("gpt-x"), "cloud-frei", &json!("xhigh")),
        &json!({}),
    )
    .expect("s-2");
    assert_eq!(startdatei_von(&w, &s2)["modell"], "gpt-x");
    assert_eq!(
        eintrag(&mut p, &s2)["modellwahl"]["hinweis"],
        "modellwahl.effort_nicht_waehlbar"
    );
    // without an effort `lauf` passes `none` on, the neutral effort: waehlbar (without a limit stage 18 takes no explicit effort)
    let s3 = starten(
        &mut p,
        &start2("copilot", &json!("gpt-x"), "cloud-frei", &Value::Null),
        &json!({}),
    )
    .expect("s-3");
    assert_eq!(startdatei_von(&w, &s3)["effort"], Value::Null);
    let e3 = eintrag(&mut p, &s3);
    assert!(e3.get("modellwahl").is_none(), "{e3}");
    // the way without a model of contract 1 (copilot without a model) is not checked and stays
    let s4 = starten(
        &mut p,
        &start2("copilot", &Value::Null, "cloud-frei", &Value::Null),
        &json!({}),
    )
    .expect("s-4");
    assert_eq!(startdatei_von(&w, &s4)["modell"], Value::Null);
    assert!(eintrag(&mut p, &s4).get("modellwahl").is_none());
    // pi on a local route whose server does not answer: way (a), the model of the route, no effort
    let s5 = starten(
        &mut p,
        &start2("pi", &json!("qwen3:8b"), "lokal-zu", &json!("low")),
        &json!({}),
    )
    .expect("s-5");
    assert_eq!(
        (
            startdatei_von(&w, &s5)["modell"].clone(),
            startdatei_von(&w, &s5)["effort"].clone()
        ),
        (json!("qwen3:8b"), Value::Null)
    );
    assert_eq!(
        eintrag(&mut p, &s5)["modellwahl"],
        json!({"hinweis": "modellwahl.nicht_geprueft", "weg": "ohne_effort"})
    );
    // a harness without a list (claude) takes no fallback
    let s6 = starten(
        &mut p,
        &start2("claude", &json!("m"), "cloud-frei", &Value::Null),
        &json!({}),
    )
    .expect("s-6");
    assert!(eintrag(&mut p, &s6).get("modellwahl").is_none());
    // a list without an available entry: lage 2, the end with its note
    liste_ablegen(&heim, &json!([nein("gpt-x")]));
    let a = starten(
        &mut p,
        &start2("copilot", &json!("gpt-x"), "cloud-frei", &json!("high")),
        &json!({}),
    )
    .expect_err("the end");
    assert_eq!(a, kein_modell("modellwahl.keine_waehlbar"));
    ende(prozess, &w);
}

/// Way (a) takes the fixed model of the route, so the start passes stage 15; way (b) takes only the fixed model of the route, also
/// behind another available entry, and ends when the list does not offer it. Counter proofs `rueckfall_uebergeht_route` (way (a)
/// ignores the fixed model of the route: the start ends with `start.modell_route`) and `b_uebergeht_route` (way (b) takes another
/// model than the fixed one of the route).
#[test]
fn rueckfall_nimmt_das_feste_modell_der_route() {
    let w = Wegwerf::neu("mw-route");
    let heim = w.0.join("heim");
    std::fs::create_dir(&heim).expect("home");
    let (prozess, mut p) = dienst(&w, &einstellungen(&Value::Null), Some(&heim));
    let s1 = starten(
        &mut p,
        &start2("pi", &json!("anderes"), "lokal-zu", &Value::Null),
        &json!({}),
    )
    .unwrap_or_else(|a| panic!("refused: {a}"));
    assert_eq!(startdatei_von(&w, &s1)["modell"], "qwen3:8b");
    assert_eq!(
        eintrag(&mut p, &s1)["modellwahl"]["hinweis"],
        "modellwahl.nicht_geprueft"
    );
    liste_ablegen(
        &heim,
        &json!([
            ja("gpt-x", &json!(["medium"])),
            ja("gpt-5.6-sol", &json!(["medium"])),
            nein("gpt-nein")
        ]),
    );
    let s2 = starten(
        &mut p,
        &start2("copilot", &json!("gpt-nein"), "cloud-fest", &Value::Null),
        &json!({}),
    )
    .unwrap_or_else(|a| panic!("refused: {a}"));
    assert_eq!(startdatei_von(&w, &s2)["modell"], "gpt-5.6-sol");
    assert_eq!(eintrag(&mut p, &s2)["modellwahl"]["wahl"], "werkbank");
    liste_ablegen(
        &heim,
        &json!([ja("gpt-x", &json!(["medium"])), nein("gpt-5.6-sol")]),
    );
    let a = starten(
        &mut p,
        &start2("copilot", &json!("gpt-5.6-sol"), "cloud-fest", &Value::Null),
        &json!({}),
    )
    .expect_err("the end");
    assert_eq!(a, kein_modell("modellwahl.modell_nicht_waehlbar"));
    ende(prozess, &w);
    // without `lauf.modellwahl` nothing changes: the start of another model ends at stage 15 as before
    let w = Wegwerf::neu("mw-route-ohne");
    let (prozess, mut p) = dienst(&w, &einstellungen(&Value::Null), None);
    let a = starten(
        &mut p,
        &start2("copilot", &json!("gpt-x"), "cloud-fest", &Value::Null),
        &json!({}),
    )
    .expect_err("refused");
    assert_eq!(a["code"], "start.modell_route");
    let s1 = starten(
        &mut p,
        &start2("copilot", &json!("gpt-x"), "cloud-frei", &Value::Null),
        &json!({}),
    )
    .expect("s-1");
    assert_eq!(startdatei_von(&w, &s1)["effort"], Value::Null);
    assert!(eintrag(&mut p, &s1).get("modellwahl").is_none());
    ende(prozess, &w);
}

/// A matching entry of the limit gives the neutral effort explicitly, in way (a) (pi: `off`) and in way (b) (copilot: `none`); a
/// limit that forbids it refuses the start of the human with `start.effort_grenze` (the check of contract 1 after the fallback holds).
#[test]
fn mit_grenze_der_neutrale_effort_und_die_pruefung_danach_gilt() {
    let w = Wegwerf::neu("mw-grenze");
    let heim = w.0.join("heim");
    std::fs::create_dir(&heim).expect("home");
    let grenze = json!({"grenzen": [{"harness": "pi", "klasse": "kundendaten", "erlaubt": ["off", "low"]},
                                     {"harness": "copilot", "klasse": "intern", "erlaubt": ["none", "low"]}]});
    let (prozess, mut p) = dienst(&w, &einstellungen(&grenze), Some(&heim));
    let s1 = starten(
        &mut p,
        &start2("pi", &json!("qwen3:8b"), "lokal-zu", &json!("low")),
        &json!({}),
    )
    .unwrap_or_else(|a| panic!("refused: {a}"));
    assert_eq!(startdatei_von(&w, &s1)["effort"], "off");
    assert_eq!(
        eintrag(&mut p, &s1)["modellwahl"],
        json!({"hinweis": "modellwahl.nicht_geprueft", "weg": "neutraler_effort"})
    );
    liste_ablegen(
        &heim,
        &json!([ja("gpt-x", &json!(["low"])), nein("gpt-nein")]),
    );
    let s2 = starten(
        &mut p,
        &start2("copilot", &json!("gpt-nein"), "cloud-frei", &json!("low")),
        &json!({}),
    )
    .unwrap_or_else(|a| panic!("refused: {a}"));
    assert_eq!(
        (
            startdatei_von(&w, &s2)["modell"].clone(),
            startdatei_von(&w, &s2)["effort"].clone()
        ),
        (json!("gpt-x"), json!("none"))
    );
    assert_eq!(
        eintrag(&mut p, &s2)["modellwahl"],
        json!({"hinweis": "modellwahl.modell_nicht_waehlbar", "weg": "neutraler_effort", "wahl": "werkbank"})
    );
    ende(prozess, &w);
    let w = Wegwerf::neu("mw-grenze-zu");
    let heim = w.0.join("heim");
    std::fs::create_dir(&heim).expect("home");
    let grenze = json!({"grenzen": [{"harness": "pi", "erlaubt": ["low"]}]});
    let (prozess, mut p) = dienst(&w, &einstellungen(&grenze), Some(&heim));
    let a = starten(
        &mut p,
        &start2("pi", &json!("qwen3:8b"), "lokal-zu", &json!("low")),
        &json!({}),
    )
    .expect_err("refused");
    assert_eq!(a["code"], "start.effort_grenze");
    ende(prozess, &w);
}

/// A worker (a start with `orchestrator`, DI-L1) never takes the fallback: its start file stays as it came, and its `lauf` gets
/// `--worker`. Counter proof `rueckfall_beim_worker` (the worker takes the fallback instead of `--worker`).
#[test]
fn ein_worker_bekommt_keinen_rueckfall_sondern_worker() {
    let w = Wegwerf::neu("mw-worker");
    let heim = w.0.join("heim");
    std::fs::create_dir(&heim).expect("home");
    let grenze = json!({"grenzen": [{"harness": "copilot", "erlaubt": ["low", "high"]}]});
    let (prozess, mut p) = dienst(&w, &einstellungen(&grenze), Some(&heim));
    let o = starten(
        &mut p,
        &start2("claude", &json!("m"), "cloud-frei", &Value::Null),
        &json!({}),
    )
    .expect("s-1");
    let start = start2("copilot", &json!("gpt-x"), "cloud-frei", &json!("high"));
    let s2 = starten(
        &mut p,
        &start,
        &json!({"orchestrator": o, "rolle": "pruefer"}),
    )
    .expect("s-2");
    let mut erwartet = start.clone();
    erwartet["fassung"] = json!(2);
    assert_eq!(startdatei_von(&w, &s2), erwartet);
    assert!(eintrag(&mut p, &s2).get("modellwahl").is_none());
    let a = argv(&w, &s2);
    assert_eq!(a.get(2).map(String::as_str), Some("--worker"), "{a:?}");
    ende(prozess, &w);
}
