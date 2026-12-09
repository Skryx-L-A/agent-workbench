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

/// Contract `dienst`, Nachtrag "Arbeitskopie nach E4" points 3a and 10: the limits of the block `effort` of `einst` as `werte` of a real
/// Firmenvorgabe in the throw-away folder (folder 0700, file 0600, both of the user of the test). The service runs in test mode
/// (`gemeinsam::startdatei`), checks it with the owner rule of the test mode (DI9) and writes the same block into its working copy, so
/// the limits of the test hold. Without a block `effort` nothing: there is nothing to narrow.
fn firmenvorgabe(w: &Wegwerf, einst: &Value, lauf: &mut Value) {
    let Some(grenzen) = einst.get("effort").and_then(|e| e.get("grenzen")) else {
        return;
    };
    let inhalt = json!({"admins": [], "leseklassen": [], "werte": {"effort.grenzen": grenzen}});
    lauf["firmenvorgabe"] = json!(vorgabe_ablegen(w, &inhalt, 0o600, false).to_string_lossy());
}

/// The folder of the chain `<w>/protokoll` with the mode 0700, for `lauf.protokoll` next to every `lauf.firmenvorgabe` (contract, Nachtrag
/// 04.12.2026, DI-P3: without it the Firmenvorgabe does not count).
fn protokoll(w: &Wegwerf) -> String {
    let ordner = w.0.join("protokoll");
    std::fs::create_dir_all(&ordner).expect("folder");
    std::fs::set_permissions(&ordner, std::fs::Permissions::from_mode(0o700)).expect("mode");
    ordner.to_string_lossy().into_owned()
}

/// The Firmenvorgabe `inhalt` at `<w>/vorgabe/firmenvorgabe.json` with the mode `modus`; with `verweis` the name is a link to a file
/// of that content next to the folder (DI-E2 point 1: not safe).
fn vorgabe_ablegen(w: &Wegwerf, inhalt: &Value, modus: u32, verweis: bool) -> PathBuf {
    let ordner = w.0.join("vorgabe");
    std::fs::create_dir(&ordner).expect("folder");
    std::fs::set_permissions(&ordner, std::fs::Permissions::from_mode(0o700)).expect("mode");
    let datei = ordner.join("firmenvorgabe.json");
    let echt = if verweis {
        w.0.join("vorgabe-ziel.json")
    } else {
        datei.clone()
    };
    std::fs::write(&echt, inhalt.to_string()).expect("Firmenvorgabe");
    std::fs::set_permissions(&echt, std::fs::Permissions::from_mode(modus)).expect("mode");
    if verweis {
        std::os::unix::fs::symlink(&echt, &datei).expect("link");
    }
    datei
}

/// The service with the settings `einst` and, with `heim`, `lauf.modellwahl`.
fn dienst(w: &Wegwerf, einst: &Value, heim: Option<&Path>) -> (Prozess, Probe) {
    dienst_mit_vorgabe(w, einst, heim, Vorgabe::AusGrenzen, 0o600)
}

/// The Firmenvorgabe of [`dienst_mit_vorgabe`].
#[derive(Clone, Copy)]
enum Vorgabe<'a> {
    /// The limits of the block `effort` of the settings ([`firmenvorgabe`]).
    AusGrenzen,
    /// No `lauf.firmenvorgabe`.
    Keine,
    /// This file as `lauf.firmenvorgabe`.
    Datei(&'a Path),
}

/// [`dienst`] with the Firmenvorgabe `vorgabe` and the mode `modus` of the settings file.
fn dienst_mit_vorgabe(
    w: &Wegwerf,
    einst: &Value,
    heim: Option<&Path>,
    vorgabe: Vorgabe<'_>,
    modus: u32,
) -> (Prozess, Probe) {
    let datei = w.0.join("einst.json");
    std::fs::write(&datei, einst.to_string()).expect("settings");
    // Nachtrag "Arbeitskopie nach E4" point 4: the service writes the settings file only with the mode 0600
    std::fs::set_permissions(&datei, std::fs::Permissions::from_mode(modus)).expect("mode");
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
    match vorgabe {
        Vorgabe::AusGrenzen => firmenvorgabe(w, einst, &mut start["lauf"]),
        Vorgabe::Keine => {}
        Vorgabe::Datei(d) => start["lauf"]["firmenvorgabe"] = json!(d.to_string_lossy()),
    }
    if start["lauf"].get("firmenvorgabe").is_some() {
        start["lauf"]["protokoll"] = json!(protokoll(w));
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
    json!({"fassung": 2, "harness": harness, "modell": modell, "route": route, "kunde": null, "arbeitsordner": "/tmp",
           "effort": effort, "name": null})
}

/// Sends `Starten` and returns the identifier of `Gestartet` or the whole refusal.
fn starten(p: &mut Probe, start: &Value, extra: &Value) -> Result<String, Value> {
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
        json!({"fassung": 2, "harness": "copilot", "modell": "gpt-x", "route": "cloud-frei", "kunde": null,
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

/// Settings of [`einstellungen`] with two more local routes whose server listens nowhere: `lokal-auto` with the fixed model
/// `qwen-auto` (`auto` as a part of its own) and `lokal-autopilot` with `autopilot` (no such part).
fn einstellungen_mit_auto() -> Value {
    let mut e = einstellungen(&Value::Null);
    for (schluessel, modell) in [
        ("lokal-auto", "qwen-auto"),
        ("lokal-autopilot", "autopilot"),
    ] {
        e["routen"].as_array_mut().expect("routes").push(json!({"schluessel": schluessel, "art": "lokal",
            "klasse": "kundendaten", "ziel": "http://127.0.0.1:9/v1", "modell": modell, "netzziele": []}));
        e["kunden"][0]["erlaubt"]
            .as_array_mut()
            .expect("allowed")
            .push(json!(schluessel));
    }
    e
}

/// Point 3a (Nachtrag 29.11.2026): a start by the human whose model carries `auto` as a part of its own is a start without a
/// waehlbar model, for every harness: way (b), else `modellwahl.kein_waehlbares_modell` and no start file; never way (a), never as it
/// came. `autopilot` carries no such part and takes way (a) like any model. A worker with `auto` keeps its start (its `lauf` locks
/// it with `lauf.modell_auto`). Counter proofs `auto_bleibt` (a start with `auto` goes on as it came), `glied_uebersehen`
/// (`qwen-auto` goes on as it came) and `autopilot_gesperrt` (`autopilot` is treated like `auto`).
#[test]
#[allow(clippy::too_many_lines)] // one service through every form of the rule, in the order of the contract
fn ein_modell_mit_auto_als_glied_nimmt_nur_die_wahl_der_werkbank() {
    let w = Wegwerf::neu("mw-auto");
    let heim = w.0.join("heim");
    std::fs::create_dir(&heim).expect("home");
    let (prozess, mut p) = dienst(&w, &einstellungen_mit_auto(), Some(&heim));
    // no list: `auto` and `Auto` end in lage 1 (copilot), and so does `auto` of a harness without a list (claude)
    for (harness, modell) in [("copilot", "auto"), ("copilot", "Auto"), ("claude", "auto")] {
        let a = starten(
            &mut p,
            &start2(harness, &json!(modell), "cloud-frei", &Value::Null),
            &json!({}),
        )
        .expect_err("the end");
        assert_eq!(
            a,
            kein_modell("modellwahl.nicht_geprueft"),
            "{harness} {modell}"
        );
    }
    // pi with the fixed model `qwen-auto` of its route: way (a) would keep it, so the start ends (the server does not answer: lage 1)
    let a = starten(
        &mut p,
        &start2("pi", &json!("qwen-auto"), "lokal-auto", &Value::Null),
        &json!({}),
    )
    .expect_err("the end");
    assert_eq!(a, kein_modell("modellwahl.nicht_geprueft"));
    let ordner = w.socket().parent().expect("folder").to_path_buf();
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        !ordner.join("s-1").exists() && !w.0.join("start-s-1.json").exists(),
        "an end wrote a folder or a start file"
    );
    // `auto` as a part only in the fixed model of the route, or only in the model of the start: never way (a), the end in lage 1
    for (modell, route) in [("anderes", "lokal-auto"), ("auto", "lokal-autopilot")] {
        let a = starten(
            &mut p,
            &start2("pi", &json!(modell), route, &Value::Null),
            &json!({}),
        )
        .expect_err("the end");
        assert_eq!(
            a,
            kein_modell("modellwahl.nicht_geprueft"),
            "{modell} {route}"
        );
    }
    // pi with `autopilot`: way (a) as for any model, the model stays
    let s1 = starten(
        &mut p,
        &start2("pi", &json!("autopilot"), "lokal-autopilot", &json!("low")),
        &json!({}),
    )
    .unwrap_or_else(|a| panic!("refused: {a}"));
    assert_eq!(s1, "s-1", "an end used an identifier");
    assert_eq!(
        (
            startdatei_von(&w, &s1)["modell"].clone(),
            startdatei_von(&w, &s1)["effort"].clone()
        ),
        (json!("autopilot"), Value::Null)
    );
    assert_eq!(
        eintrag(&mut p, &s1)["modellwahl"],
        json!({"hinweis": "modellwahl.nicht_geprueft", "weg": "ohne_effort"})
    );
    // a list: `auto` and `gpt-x-auto` are available but never waehlbar, `gpt-x` is the choice of the workbench
    liste_ablegen(
        &heim,
        &json!([
            ja("auto", &json!(["medium"])),
            ja("gpt-x-auto", &json!(["medium"])),
            ja("gpt-x", &json!(["low", "medium"]))
        ]),
    );
    for (i, modell) in ["auto", "gpt-x-auto", "AUTO"].into_iter().enumerate() {
        let sid = starten(
            &mut p,
            &start2("copilot", &json!(modell), "cloud-frei", &Value::Null),
            &json!({}),
        )
        .unwrap_or_else(|a| panic!("refused {modell}: {a}"));
        assert_eq!(sid, format!("s-{}", i + 2));
        assert_eq!(
            startdatei_von(&w, &sid),
            json!({"fassung": 2, "harness": "copilot", "modell": "gpt-x", "route": "cloud-frei", "kunde": null,
                   "arbeitsordner": "/tmp", "effort": "weglassen", "name": null}),
            "{modell}"
        );
        assert_eq!(
            eintrag(&mut p, &sid)["modellwahl"],
            json!({"hinweis": "modellwahl.modell_nicht_waehlbar", "weg": "ohne_effort", "wahl": "werkbank"}),
            "{modell}"
        );
    }
    // a worker with `auto` keeps its start and gets `--worker`; its `lauf` locks it (contract 1, "Sperre `auto`")
    let start = start2("copilot", &json!("auto"), "cloud-frei", &Value::Null);
    let s5 = starten(
        &mut p,
        &start,
        &json!({"orchestrator": "s-1", "rolle": "pruefer"}),
    )
    .unwrap_or_else(|a| panic!("refused: {a}"));
    assert_eq!(startdatei_von(&w, &s5), start);
    assert!(eintrag(&mut p, &s5).get("modellwahl").is_none());
    assert_eq!(argv(&w, &s5).get(2).map(String::as_str), Some("--worker"));
    // a list with only names that carry `auto`: lage 2, the end
    liste_ablegen(
        &heim,
        &json!([
            ja("auto", &json!(["medium"])),
            ja("x-auto", &json!(["medium"]))
        ]),
    );
    let a = starten(
        &mut p,
        &start2("copilot", &json!("auto"), "cloud-frei", &Value::Null),
        &json!({}),
    )
    .expect_err("the end");
    assert_eq!(a, kein_modell("modellwahl.keine_waehlbar"));
    ende(prozess, &w);
}

/// The last `Startwahl` the probe got.
fn letzte_startwahl(p: &Probe) -> Option<Value> {
    p.nachrichten
        .iter()
        .rev()
        .find(|m| m["art"] == "Startwahl")
        .cloned()
}

/// The route `schluessel` of a `Startwahl`.
fn route_von(startwahl: &Value, schluessel: &str) -> Value {
    startwahl["routen"]
        .as_array()
        .and_then(|r| r.iter().find(|r| r["schluessel"] == schluessel))
        .cloned()
        .unwrap_or_default()
}

/// DI12 point 10 (Nachtrag 29.11.2026): with `lauf.modellwahl` a route without a model carries `modelle`, the names of the list that
/// are waehlbar now, in its order and never with `auto` as a part; a route with a model has no such field. A new list reaches the
/// page without a start and without a new connection (within `STARTWAHL_TAKT`, 2 s). Without `lauf.modellwahl` no route has the field.
/// Counter proofs `startwahl_mit_auto` (a name with `auto` as a part stands in `modelle`) and `route_mit_modell_bekommt_liste` (the
/// field appears at a route with a model).
#[test]
fn die_startwahl_traegt_die_waehlbaren_modelle_einer_route_ohne_modell() {
    let w = Wegwerf::neu("mw-startwahl");
    let heim = w.0.join("heim");
    std::fs::create_dir(&heim).expect("home");
    liste_ablegen(
        &heim,
        &json!([
            ja("auto", &json!(["medium"])),
            ja("gpt-x", &json!(["medium"])),
            ja("gpt-5.6-luna-free-auto", &json!(["medium"])),
            nein("gpt-nein"),
            ja("autopilot", &json!(null))
        ]),
    );
    let (prozess, mut p) = dienst(&w, &einstellungen(&Value::Null), Some(&heim));
    assert!(
        p.warte(Duration::from_secs(10), |p| letzte_startwahl(p).is_some()),
        "no Startwahl"
    );
    let s = letzte_startwahl(&p).expect("Startwahl");
    assert_eq!(
        route_von(&s, "cloud-frei")["modelle"],
        json!([{"harness": "copilot", "namen": ["gpt-x", "autopilot"]}])
    );
    for r in ["cloud-fest", "lokal-zu"] {
        assert!(route_von(&s, r).get("modelle").is_none(), "{r}: {s}");
    }
    // without a change no second `Startwahl` goes out, also over more than two turns of `STARTWAHL_TAKT`
    let n = p.nachrichten.len();
    let _ = p.warte(Duration::from_millis(5000), |_| false);
    let _ = p.zustand();
    assert!(
        !p.nachrichten[n..].iter().any(|m| m["art"] == "Startwahl"),
        "a second Startwahl without a change"
    );
    // a new list goes out on its own
    let n = p.nachrichten.len();
    liste_ablegen(&heim, &json!([ja("gpt-y", &json!(["low"]))]));
    assert!(
        p.warte(Duration::from_secs(10), |p| p.nachrichten[n..]
            .iter()
            .any(|m| m["art"] == "Startwahl")),
        "the new list did not go out"
    );
    let s = letzte_startwahl(&p).expect("Startwahl");
    assert_eq!(
        route_von(&s, "cloud-frei")["modelle"],
        json!([{"harness": "copilot", "namen": ["gpt-y"]}])
    );
    ende(prozess, &w);
    // without `lauf.modellwahl`: no field anywhere
    let w = Wegwerf::neu("mw-startwahl-ohne");
    let (prozess, mut p) = dienst(&w, &einstellungen(&Value::Null), None);
    assert!(
        p.warte(Duration::from_secs(10), |p| letzte_startwahl(p).is_some()),
        "no Startwahl"
    );
    let s = letzte_startwahl(&p).expect("Startwahl");
    for r in ["cloud-frei", "cloud-fest", "lokal-zu"] {
        assert!(route_von(&s, r).get("modelle").is_none(), "{r}: {s}");
    }
    // without `lauf.modellwahl` the loop builds nothing on its own: a changed settings file goes out only at the next start or
    // connection (DI12 point 10), not within more than two turns of `STARTWAHL_TAKT`
    let mut neu = einstellungen(&Value::Null);
    neu["routen"][0]["klasse"] = json!("oeffentlich");
    std::fs::write(w.0.join("einst.json"), neu.to_string()).expect("settings");
    let n = p.nachrichten.len();
    let _ = p.warte(Duration::from_millis(5000), |_| false);
    let _ = p.zustand();
    assert!(
        !p.nachrichten[n..].iter().any(|m| m["art"] == "Startwahl"),
        "a Startwahl without lauf.modellwahl and without a start"
    );
    ende(prozess, &w);
}
/// A case of [`die_arbeitskopie_haelt_den_effort_nur_mit_gueltiger_firmenvorgabe`]: name, content of the Firmenvorgabe, its mode,
/// a link, an effort selectable, the code of the Firmenvorgabe in the state.
type Lage<'a> = (&'a str, Option<&'a Value>, u32, bool, bool, Value);

/// Contract `dienst`, Nachtrag "Arbeitskopie nach E4" points 3, 3a and 9: the service writes its working copy once at its start. With a
/// valid Firmenvorgabe without `lauf.stelle` the block `effort` of the level `firma` stays, and an effort of it is selectable; without
/// a Firmenvorgabe, with an invalid value in `werte`, with a wrong mode or as a link the loader narrows: the file loses its block
/// `effort`, and a start with an effort ends with `start.effort_grenze`. No error of the working copy in any of them.
#[test]
fn die_arbeitskopie_haelt_den_effort_nur_mit_gueltiger_firmenvorgabe() {
    let grenze = json!({"grenzen": [{"harness": "copilot", "klasse": "intern", "erlaubt": ["none", "low"]}]});
    let gueltig =
        json!({"admins": [], "leseklassen": [], "werte": {"effort.grenzen": grenze["grenzen"]}});
    let ungueltig = json!({"admins": [], "leseklassen": [], "werte": {"effort.grenzen":
        [{"harness": "copilot", "klasse": "gibt-es-nicht", "erlaubt": ["low"]}]}});
    let lagen: [Lage<'_>; 5] = [
        (
            "ak-gueltig",
            Some(&gueltig),
            0o600,
            false,
            true,
            Value::Null,
        ),
        ("ak-keine", None, 0o600, false, false, Value::Null),
        (
            "ak-ungueltig",
            Some(&ungueltig),
            0o600,
            false,
            false,
            json!("firmenvorgabe.ladefehler"),
        ),
        (
            "ak-modus",
            Some(&gueltig),
            0o666,
            false,
            false,
            json!("firmenvorgabe.datei_unsicher"),
        ),
        (
            "ak-verweis",
            Some(&gueltig),
            0o600,
            true,
            false,
            json!("firmenvorgabe.datei_unsicher"),
        ),
    ];
    for (name, inhalt, modus, verweis, waehlbar, code) in lagen {
        let w = Wegwerf::neu(name);
        let heim = w.0.join("heim");
        std::fs::create_dir(&heim).expect("home");
        liste_ablegen(&heim, &json!([ja("gpt-x", &json!(["low"]))]));
        let pfad = inhalt.map(|i| vorgabe_ablegen(&w, i, modus, verweis));
        let vorgabe = pfad.as_deref().map_or(Vorgabe::Keine, Vorgabe::Datei);
        let (prozess, mut p) =
            dienst_mit_vorgabe(&w, &einstellungen(&grenze), Some(&heim), vorgabe, 0o600);
        let a = starten(
            &mut p,
            &start2("copilot", &json!("gpt-x"), "cloud-frei", &json!("low")),
            &json!({}),
        );
        let datei: Value =
            serde_json::from_slice(&std::fs::read(w.0.join("einst.json")).expect("read"))
                .expect("JSON");
        let z = p.zustand();
        assert!(
            z["dienst"].get("einstellungsdatei").is_none(),
            "{name}: {z}"
        );
        if inhalt.is_some() {
            assert_eq!(z["dienst"]["firmenvorgabe"]["code"], code, "{name}: {z}");
        } else {
            assert!(z["dienst"].get("firmenvorgabe").is_none(), "{name}: {z}");
        }
        if waehlbar {
            let s1 = a.unwrap_or_else(|a| panic!("{name}: refused: {a}"));
            assert_eq!(startdatei_von(&w, &s1)["effort"], "low", "{name}");
            assert_eq!(datei["effort"], grenze, "{name}");
        } else {
            assert_eq!(a.expect_err(name)["code"], "start.effort_grenze", "{name}");
            assert!(datei.get("effort").is_none(), "{name}: {datei}");
        }
        ende(prozess, &w);
    }
}

/// Contract `dienst`, Nachtrag "Arbeitskopie nach E4" points 4 and 6: a settings file with the mode 0644 is
/// `ebenen.datei_unsicher`. The service starts all the same, names the code in its state, refuses every `Starten` with `grund`
/// `einstellungsdatei` and leaves the file as it was.
#[test]
fn ein_fehler_der_arbeitskopie_lehnt_jedes_starten_ab() {
    let w = Wegwerf::neu("ak-fehler");
    let einst = einstellungen(&Value::Null);
    let (prozess, mut p) = dienst_mit_vorgabe(&w, &einst, None, Vorgabe::Keine, 0o644);
    let erwartet = json!({"grund": "einstellungsdatei", "code": "ebenen.datei_unsicher", "text": "Einstellungsdatei unsicher"});
    for start in [
        start2("copilot", &json!("gpt-x"), "cloud-frei", &Value::Null),
        start2("pi", &json!("qwen3:8b"), "lokal-zu", &Value::Null),
    ] {
        let a = starten(&mut p, &start, &json!({})).expect_err("refused");
        assert_eq!(
            json!({"grund": a["grund"], "code": a["code"], "text": a["text"]}),
            erwartet,
            "{a}"
        );
    }
    let z = p.zustand();
    assert_eq!(
        z["dienst"]["einstellungsdatei"],
        json!({"code": "ebenen.datei_unsicher"}),
        "{z}"
    );
    assert_eq!(
        std::fs::read_to_string(w.0.join("einst.json")).expect("read"),
        einst.to_string()
    );
    ende(prozess, &w);
}

/// Contract `dienst`, Nachtrag "Arbeitskopie nach E4" point 2a: a file of version 1 stays as it is (bytes, inode, time of change), the
/// state names no error, and `Starten` is not refused for the working copy.
#[test]
fn eine_datei_der_fassung_1_bleibt_und_starten_laeuft() {
    use std::os::unix::fs::MetadataExt;
    let w = Wegwerf::neu("ak-fassung1");
    let einst = json!({"fassung": 1, "klassen": ["oeffentlich", "intern", "kundendaten"], "vorgabestufe": "kundendaten",
        "routen": [{"schluessel": "cloud-frei", "art": "cloud", "klasse": "intern"}],
        "kunden": [{"schluessel": "k-beispiel", "erlaubt": [], "verboten": []}],
        "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []}});
    let datei = w.0.join("einst.json");
    let (prozess, mut p) = dienst_mit_vorgabe(&w, &einst, None, Vorgabe::Keine, 0o600);
    let z = p.zustand();
    assert!(z["dienst"].get("einstellungsdatei").is_none(), "{z}");
    let vorher = std::fs::metadata(&datei).expect("meta");
    let a = starten(
        &mut p,
        &start2(
            "claude",
            &json!("claude-sonnet-5-5"),
            "cloud-frei",
            &Value::Null,
        ),
        &json!({}),
    );
    if let Err(a) = &a {
        assert_ne!(a["grund"], "einstellungsdatei", "{a}");
    }
    let nachher = std::fs::metadata(&datei).expect("meta");
    assert_eq!(
        (vorher.ino(), vorher.mtime(), vorher.mtime_nsec()),
        (nachher.ino(), nachher.mtime(), nachher.mtime_nsec())
    );
    assert_eq!(
        std::fs::read_to_string(&datei).expect("read"),
        einst.to_string()
    );
    ende(prozess, &w);
}
