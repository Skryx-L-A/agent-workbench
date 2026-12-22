//! The route state and the zones at the start (contract `dienst`, Nachtrag "Routenlage (A46, A129)"): with `lauf.routenlage` the
//! service sends `Startwahl` of version 3 with `status`, `grund`, `zone` and `waehlbar` per route, refuses a run over a blocked route
//! and a run whose zone may not see the class of its project, before its child, and names the zone of the route in the list. The
//! child is a shell script that copies its start file; a refused run leaves none. Every wait is for a state with a deadline.

#![cfg(any(target_os = "linux", target_os = "macos"))]
#![allow(clippy::many_single_char_names)] // w, p, s, a, l, o, q: the short names of the outer tests

mod gemeinsam;

use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

use gemeinsam::{DIENST, Probe, Prozess, Wegwerf, startdatei};
use serde_json::{Value, json};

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

/// Settings of version 1: `rl` local with the highest class, `rp`, `r2`, `rx` and `ro` cloud; the customer `k` with a release of
/// its data for `rp`, so stage 16a admits it there.
fn einstellungen() -> Value {
    json!({"fassung": 1, "klassen": ["oeffentlich", "intern", "kundendaten"], "vorgabestufe": "kundendaten",
        "routen": [
            {"schluessel": "rl", "art": "lokal", "klasse": "kundendaten"},
            {"schluessel": "rp", "art": "cloud", "klasse": "intern"},
            {"schluessel": "r2", "art": "cloud", "klasse": "intern"},
            {"schluessel": "rx", "art": "cloud", "klasse": "intern"},
            {"schluessel": "ro", "art": "cloud", "klasse": "intern"}],
        "kunden": [{"schluessel": "k", "erlaubt": ["rl", "rp"], "verboten": []}],
        "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []}})
}

/// The route state of the cases of A46 and A129: `r2` blocked with a reason; zones LOCAL (every class) with `rl` and PUBLIC (rule
/// „nur öffentliche“) with `rp` and `r2`; `rx` open without a zone, `ro` without an entry; project `q` of class `kundendaten` in the
/// folder `q`, project `o` of class `oeffentlich` in the folder `o`-projekt of the test.
fn lage(w: &Wegwerf) -> Value {
    json!({"fassung": 1,
        "routen_status": [{"route": "r2", "status": "gesperrt", "grund": "Vertrag in Prüfung"},
                          {"route": "rl", "status": "frei", "grund": "geprüft"},
                          {"route": "rp", "status": "frei", "grund": "geprüft"},
                          {"route": "rx", "status": "frei", "grund": "geprüft"}],
        "zonen": [{"schluessel": "z1", "name": "Z1", "praefix": "LOCAL", "klassen": "alle", "regel": "alle Klassen",
                   "routen": ["rl"]},
                  {"schluessel": "z4", "name": "Z4", "praefix": "PUBLIC", "klassen": "niedrigste",
                   "regel": "nur öffentliche", "routen": ["rp", "r2"]}],
        "projekte": [{"schluessel": "q", "klasse": "kundendaten", "ordner": projektordner(w, "q")},
                     {"schluessel": "o", "klasse": "oeffentlich", "ordner": projektordner(w, "o")}]})
}

/// The folder of project `projekt` in the folder of the test, made when it is missing.
fn projektordner(w: &Wegwerf, projekt: &str) -> String {
    let ordner = w.0.join(format!("projekt-{projekt}"));
    std::fs::create_dir_all(&ordner).expect("project folder");
    ordner.to_string_lossy().into_owned()
}

/// [`start`] in the folder `ordner`.
fn start_in(route: &str, projekt: Option<&str>, ordner: &str) -> Value {
    let (harness, modell) = if route == "rl" {
        ("pi", "qwen3:8b")
    } else {
        ("claude", "m")
    };
    let mut s = start(harness, modell, route, projekt);
    s["arbeitsordner"] = json!(ordner);
    s
}

/// The service with the settings and, with `inhalt`, the file `lauf.routenlage` (a text is written as it is, an object as JSON).
fn dienst(w: &Wegwerf, inhalt: Option<&Value>) -> (Prozess, Probe) {
    let datei = w.0.join("einst.json");
    std::fs::write(&datei, einstellungen().to_string()).expect("settings");
    std::fs::set_permissions(&datei, std::fs::Permissions::from_mode(0o600)).expect("mode");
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
    if let Some(i) = inhalt {
        let pfad = w.0.join("routenlage.json");
        let text = i.as_str().map_or_else(|| i.to_string(), str::to_owned);
        std::fs::write(&pfad, text).expect("route state");
        start["lauf"]["routenlage"] = json!(pfad.to_string_lossy());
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

/// A start structure of version 1 over `route`, with `projekt` when given.
fn start(harness: &str, modell: &str, route: &str, projekt: Option<&str>) -> Value {
    let mut s = json!({"fassung": 1, "harness": harness, "modell": modell, "route": route, "kunde": null,
                       "arbeitsordner": "/tmp"});
    if let Some(p) = projekt {
        s["projekt"] = json!(p);
    }
    s
}

/// Sends `Starten` and returns the identifier of `Gestartet` or the whole refusal.
fn starten(p: &mut Probe, start: &Value) -> Result<String, Value> {
    let (n, a) = (p.nachrichten.len(), p.ablehnungen_voll.len());
    let e = json!({"art": "Starten", "kennung": gemeinsam::start_kennung(), "start": start});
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

/// The last `Startwahl` the probe got.
fn letzte_startwahl(p: &mut Probe) -> Value {
    assert!(
        p.warte(Duration::from_secs(10), |p| p
            .nachrichten
            .iter()
            .any(|m| m["art"] == "Startwahl")),
        "no Startwahl"
    );
    p.nachrichten
        .iter()
        .rev()
        .find(|m| m["art"] == "Startwahl")
        .cloned()
        .unwrap_or_default()
}

/// The fields of version 3 of route `schluessel`.
fn felder(startwahl: &Value, schluessel: &str) -> Value {
    let r = startwahl["routen"]
        .as_array()
        .and_then(|r| r.iter().find(|r| r["schluessel"] == schluessel))
        .cloned()
        .unwrap_or_default();
    json!({"status": r["status"], "grund": r["grund"], "zone": r["zone"], "waehlbar": r["waehlbar"]})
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

/// How many start files the child wrote: a refused run starts no child.
fn kinder(w: &Wegwerf) -> usize {
    std::fs::read_dir(&w.0)
        .expect("folder")
        .filter_map(Result::ok)
        .filter(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.starts_with("start-")
                && std::path::Path::new(&n)
                    .extension()
                    .is_some_and(|x| x == "json")
        })
        .count()
}

/// The refusal as `(grund, code, text)`.
fn ablehnung(a: &Value) -> (&str, &str, &str) {
    (
        a["grund"].as_str().unwrap_or_default(),
        a["code"].as_str().unwrap_or_default(),
        a["text"].as_str().unwrap_or_default(),
    )
}

/// A46 (rot vor grün): `Startwahl` of version 3 shows R1 open and R2 blocked with status, reason and zone; a run over R2 is refused
/// with a code and starts no child; a run over R1 starts.
#[test]
fn a_run_over_a_blocked_route_is_refused_before_its_child() {
    let w = Wegwerf::neu("rl-gesperrt");
    let (prozess, mut p) = dienst(&w, Some(&lage(&w)));
    let s = letzte_startwahl(&mut p);
    assert_eq!(s["fassung"], 3, "{s}");
    assert_eq!(
        felder(&s, "r2"),
        json!({"status": "gesperrt", "grund": "Vertrag in Prüfung", "zone": {"name": "Z4", "praefix": "PUBLIC"},
               "waehlbar": false})
    );
    assert_eq!(
        felder(&s, "rl"),
        json!({"status": "frei", "grund": null, "zone": {"name": "Z1", "praefix": "LOCAL"}, "waehlbar": true})
    );
    assert_eq!(
        felder(&s, "rx"),
        json!({"status": "frei", "grund": "Route hat keine Zone", "zone": null, "waehlbar": false})
    );
    let o = projektordner(&w, "o");
    for projekt in [None, Some("o")] {
        let a = starten(&mut p, &start_in("r2", projekt, &o)).expect_err("blocked");
        assert_eq!(
            ablehnung(&a),
            (
                "route_gesperrt",
                "route_gesperrt",
                "Route r2 ist gesperrt: Vertrag in Prüfung"
            )
        );
    }
    let a = starten(&mut p, &start_in("rx", Some("o"), &o)).expect_err("no zone");
    assert_eq!(
        ablehnung(&a),
        ("zone_fehlt", "zone_fehlt", "Route rx hat keine Zone")
    );
    assert_eq!(kinder(&w), 0, "a refused run started a child");
    let q = projektordner(&w, "q");
    let sid = starten(&mut p, &start_in("rl", Some("q"), &q)).expect("rl starts");
    assert_eq!(
        eintrag(&mut p, &sid)["zone"],
        json!({"name": "Z1", "praefix": "LOCAL"})
    );
    ende(prozess, &w);
}

/// A129 (rot vor grün): in Q (`kundendaten`) a run over RP (PUBLIC, „nur öffentliche“) is refused with zone, class and rule and starts
/// no child; in Q over RL and in O over RP the sessions start and show their zone in the list. A session without a project has the
/// class `vorgabestufe`.
#[test]
fn a_zone_that_may_not_see_the_class_of_the_project_refuses_the_run() {
    let w = Wegwerf::neu("rl-zone");
    let (prozess, mut p) = dienst(&w, Some(&lage(&w)));
    let text = "Zone Z4 [PUBLIC] darf die Klasse kundendaten nicht sehen, Regel: nur öffentliche";
    let (im_q, im_o) = (projektordner(&w, "q"), projektordner(&w, "o"));
    for projekt in [Some("q"), None] {
        let a = starten(&mut p, &start_in("rp", projekt, &im_q)).expect_err("zone");
        assert_eq!(ablehnung(&a), ("zone_klasse", "zone_klasse", text));
    }
    assert_eq!(kinder(&w), 0, "a refused run started a child");
    let q = starten(&mut p, &start_in("rl", Some("q"), &im_q)).expect("Q over RL");
    let o = starten(&mut p, &start_in("rp", Some("o"), &im_o)).expect("O over RP");
    assert_eq!(
        eintrag(&mut p, &q)["zone"],
        json!({"name": "Z1", "praefix": "LOCAL"})
    );
    assert_eq!(
        eintrag(&mut p, &o)["zone"],
        json!({"name": "Z4", "praefix": "PUBLIC"})
    );
    ende(prozess, &w);
}

/// A file that cannot be read: no route is offered, and every run is refused (fail closed). Without the key `Startwahl` stays version
/// 1 without the four fields, and the list has no `zone`.
#[test]
fn an_unreadable_file_blocks_every_route_and_no_key_changes_nothing() {
    let w = Wegwerf::neu("rl-kaputt");
    let (prozess, mut p) = dienst(&w, Some(&json!("{\"fassung\": 2}")));
    let s = letzte_startwahl(&mut p);
    assert_eq!(s["fassung"], 3);
    assert_eq!(
        felder(&s, "rl"),
        json!({"status": "gesperrt", "grund": "Routenlage nicht lesbar", "zone": null, "waehlbar": false})
    );
    let a = starten(&mut p, &start("pi", "qwen3:8b", "rl", None)).expect_err("unreadable");
    assert_eq!(
        ablehnung(&a),
        (
            "routenlage_unlesbar",
            "routenlage_unlesbar",
            "Routenlage nicht lesbar"
        )
    );
    ende(prozess, &w);
    let w = Wegwerf::neu("rl-ohne");
    let (prozess, mut p) = dienst(&w, None);
    let s = letzte_startwahl(&mut p);
    assert_eq!(s["fassung"], 1);
    for r in s["routen"].as_array().expect("routes") {
        for k in ["status", "grund", "zone", "waehlbar"] {
            assert!(r.get(k).is_none(), "{k} in {r}");
        }
    }
    let sid =
        starten(&mut p, &start("claude", "m", "r2", None)).expect("without the key r2 starts");
    assert!(eintrag(&mut p, &sid).get("zone").is_none());
    ende(prozess, &w);
}

/// Nachtrag 22.12.2026, point 1 (rot vor grün): a block under a name that no route can have (`R2`, a blank at the end) makes the
/// whole file unreadable, so no run starts; a route without an entry is blocked in `Startwahl` and at the start.
#[test]
fn a_misspelled_block_and_a_route_without_an_entry_leave_no_route_open() {
    for falsch in ["R2", "r2 "] {
        let w = Wegwerf::neu("rl-form");
        let mut l = lage(&w);
        l["routen_status"][0]["route"] = json!(falsch);
        let (prozess, mut p) = dienst(&w, Some(&l));
        let a = starten(&mut p, &start_in("rl", Some("q"), &projektordner(&w, "q")))
            .expect_err("the form");
        assert_eq!(
            ablehnung(&a),
            (
                "routenlage_unlesbar",
                "routenlage_unlesbar",
                "Routenlage nicht lesbar"
            ),
            "{falsch:?}"
        );
        assert_eq!(kinder(&w), 0, "a refused run started a child");
        ende(prozess, &w);
    }
    // without zones, so that only the status decides
    let w = Wegwerf::neu("rl-eintrag");
    let l = json!({"fassung": 1, "routen_status": [{"route": "rp", "status": "frei", "grund": "geprüft"}]});
    let (prozess, mut p) = dienst(&w, Some(&l));
    let s = letzte_startwahl(&mut p);
    assert_eq!(
        felder(&s, "ro"),
        json!({"status": "gesperrt", "grund": "kein Eintrag in der Routenlage", "zone": null, "waehlbar": false})
    );
    let a = starten(&mut p, &start("claude", "m", "ro", None)).expect_err("no entry");
    assert_eq!(
        ablehnung(&a),
        (
            "route_gesperrt",
            "route_gesperrt",
            "Route ro ist gesperrt: kein Eintrag in der Routenlage"
        )
    );
    assert_eq!(kinder(&w), 0, "a refused run started a child");
    starten(&mut p, &start("claude", "m", "rp", None)).expect("rp has its entry");
    ende(prozess, &w);
}

/// Nachtrag 22.12.2026, point 1 (rot vor grün): a route of the file that the settings do not have is reported on stderr with its
/// code, once while the list stays the same.
#[test]
fn a_route_the_settings_do_not_have_is_reported_once() {
    let w = Wegwerf::neu("rl-fremd");
    let mut l = lage(&w);
    l["routen_status"][0]["route"] = json!("r3");
    l["zonen"][1]["routen"] = json!(["rp", "r3", "r9"]);
    let (prozess, mut p) = dienst(&w, Some(&l));
    let _ = letzte_startwahl(&mut p);
    let mut b = Probe::neu(&w.socket(), false);
    let _ = letzte_startwahl(&mut b);
    // the block meant for r2 has another name: r2 stays closed
    let a = starten(&mut p, &start_in("r2", None, "/tmp")).expect_err("no entry");
    assert_eq!(a["code"], "route_gesperrt");
    let zeilen: Vec<String> = prozess
        .stderr_zeilen()
        .into_iter()
        .filter(|z| z.contains("routenlage_route_unbekannt"))
        .collect();
    assert_eq!(
        zeilen,
        [
            "wb-dienst: routenlage_route_unbekannt: r3",
            "wb-dienst: routenlage_route_unbekannt: r9"
        ]
    );
    ende(prozess, &w);
}

/// Nachtrag 22.12.2026, point 2 (rot vor grün): with a customer the zone counts with the highest class, also when the start names a
/// project of the lowest class; over the zone that admits every class it starts.
#[test]
fn a_customer_counts_with_the_highest_class_whatever_the_project() {
    let w = Wegwerf::neu("rl-kunde");
    let (prozess, mut p) = dienst(&w, Some(&lage(&w)));
    let im_o = projektordner(&w, "o");
    let mit_kunde = |route: &str| {
        let mut s = start_in(route, Some("o"), &im_o);
        s["kunde"] = json!("k");
        s
    };
    let a = starten(&mut p, &mit_kunde("rp")).expect_err("customer");
    assert_eq!(
        ablehnung(&a),
        (
            "zone_klasse",
            "zone_klasse",
            "Zone Z4 [PUBLIC] darf die Klasse kundendaten nicht sehen, Regel: nur öffentliche"
        )
    );
    assert_eq!(kinder(&w), 0, "a refused run started a child");
    starten(&mut p, &mit_kunde("rl")).expect("LOCAL admits every class");
    ende(prozess, &w);
}

/// Nachtrag 22.12.2026, point 3 (rot vor grün): a start in the folder of `q` that names `o` is refused, also through a link and in a
/// folder below; a named project outside its folder too. In its own folder it starts.
#[test]
fn a_project_that_is_not_the_one_of_the_working_folder_is_refused() {
    let w = Wegwerf::neu("rl-ordner");
    let (prozess, mut p) = dienst(&w, Some(&lage(&w)));
    let im_q = projektordner(&w, "q");
    let tief = format!("{im_q}/a/b");
    std::fs::create_dir_all(&tief).expect("folder");
    let verweis = w.0.join("projekt-o/verweis");
    std::fs::create_dir_all(projektordner(&w, "o")).expect("folder");
    std::os::unix::fs::symlink(&im_q, &verweis).expect("link");
    for ordner in [im_q.as_str(), &tief, &verweis.to_string_lossy(), "/tmp"] {
        let a = starten(&mut p, &start_in("rp", Some("o"), ordner)).expect_err(ordner);
        assert_eq!(
            ablehnung(&a),
            (
                "projekt_ordner",
                "projekt_ordner",
                "Projekt o passt nicht zum Arbeitsordner"
            ),
            "{ordner}"
        );
    }
    assert_eq!(kinder(&w), 0, "a refused run started a child");
    starten(&mut p, &start_in("rp", Some("o"), &projektordner(&w, "o"))).expect("in its folder");
    ende(prozess, &w);
}
