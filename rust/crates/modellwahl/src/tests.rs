//! The 100 cases of the contract `modellwahl` through the reader, the reader rule of the file of `copilot` and the
//! measurement of a local server against a stand-in.

use std::path::{Path, PathBuf};

use einstellungen::json::{Wert, feld};

use super::*;
use crate::lokal::{Abruf, Lokal};

const SPEC: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../spec/modellwahl");

fn json(p: &Path) -> Wert {
    einstellungen::json::lesen(&std::fs::read(p).expect("read")).expect("json")
}

fn f<'a>(w: &'a Wert, name: &str) -> &'a Wert {
    match w {
        Wert::Objekt(o) => feld(o, name).unwrap_or_else(|| panic!("field {name}")),
        _ => panic!("no object at {name}"),
    }
}

fn text(w: &Wert) -> Option<&str> {
    match w {
        Wert::Text(t) => Some(t),
        _ => None,
    }
}

fn zahl(w: &Wert) -> Option<i64> {
    match w {
        Wert::Ganzzahl(t) => t.parse().ok(),
        _ => None,
    }
}

/// One call of a case: `status` `null` is a server that is not reachable.
fn abruf(w: &Wert) -> Abruf {
    match zahl(f(w, "status")) {
        None => Abruf::NichtErreichbar,
        Some(s) => Abruf::Antwort {
            status: u16::try_from(s).expect("status"),
            koerper: Some(f(w, "koerper").clone()),
        },
    }
}

/// The result of a case of the kind `wahl` in the words of `erwartet/`.
fn wahl(fall: &Wert) -> Vec<(String, Option<String>)> {
    let liste = match f(fall, "liste") {
        Wert::Null => None,
        w => aus_wert(w),
    };
    let s = f(fall, "start");
    let harness = text(f(s, "harness")).expect("harness");
    let modell = text(f(s, "modell"));
    let effort = text(f(s, "effort"));
    let worker = matches!(f(s, "worker"), Wert::Bool(true));
    let grenze = matches!(f(s, "grenze"), Wert::Bool(true));
    let jetzt = zahl(f(fall, "jetzt_ms")).expect("jetzt");
    let l = lage(liste.as_ref(), harness, modell, effort, jetzt);
    let o = |x: &str| Some(x.to_owned());
    let route_modell = text(f(s, "route_modell"));
    let entscheid = entscheiden(l, worker, modell, route_modell, grenze);
    let entscheid = match tragfaehig(
        entscheid,
        modell,
        liste.as_ref(),
        harness,
        route_modell,
        jetzt,
    ) {
        Wahl::Entscheid(e) => e,
        Wahl::Rueckfall {
            weg,
            modell,
            hinweis,
            werkbank,
        } => {
            let mut w = vec![
                ("ergebnis".into(), o("rueckfall")),
                ("weg".into(), o(weg.wort())),
                ("modell".into(), Some(modell)),
                ("hinweis".into(), o(hinweis)),
            ];
            if werkbank {
                w.push(("wahl".into(), o("werkbank")));
            }
            return w;
        }
        Wahl::Ende { grund } => {
            return vec![
                ("ergebnis".into(), o("ende")),
                ("code".into(), o(KEIN_WAEHLBARES_MODELL)),
                ("grund".into(), o(grund)),
            ];
        }
    };
    match entscheid {
        Entscheid::Start => vec![
            ("ergebnis".into(), o("start")),
            ("modell".into(), modell.map(str::to_owned)),
            ("effort".into(), effort.map(str::to_owned)),
        ],
        Entscheid::Abbruch(code) => vec![
            ("ergebnis".into(), o("abbruch")),
            ("exit".into(), Some(EXIT_ABBRUCH.to_string())),
            ("code".into(), o(code)),
        ],
        Entscheid::Rueckfall { .. } => panic!("tragfaehig passes no fallback through"),
    }
}

/// The result of a case of the kind `werkbankwahl` (way (b), [`wahl_der_werkbank`]) in the words of `erwartet/`.
fn werkbankwahl(fall: &Wert) -> Vec<(String, Option<String>)> {
    let liste = match f(fall, "liste") {
        Wert::Null => None,
        w => Some(aus_wert(w).expect("valid list")),
    };
    let o = |x: &str| Some(x.to_owned());
    match wahl_der_werkbank(
        liste.as_ref(),
        text(f(fall, "harness")).expect("harness"),
        text(f(fall, "route_modell")),
        text(f(fall, "effort")),
        zahl(f(fall, "jetzt_ms")).expect("jetzt"),
    ) {
        Some(m) => vec![("ergebnis".into(), o("modell")), ("modell".into(), o(m))],
        None => vec![
            ("ergebnis".into(), o("kein_waehlbares_modell")),
            ("code".into(), o("modellwahl.kein_waehlbares_modell")),
        ],
    }
}

/// The expected object of a case in the same words: every field, a text, a number or `null`.
fn erwartet_worte(w: &Wert) -> Vec<(String, Option<String>)> {
    let Wert::Objekt(o) = w else {
        panic!("expected object");
    };
    o.iter()
        .map(|(k, v)| {
            let wert = match v {
                Wert::Null => None,
                Wert::Text(t) | Wert::Ganzzahl(t) => Some(t.clone()),
                andere => panic!("value {andere:?}"),
            };
            (k.clone(), wert)
        })
        .collect()
}

fn sortiert(mut v: Vec<(String, Option<String>)>) -> Vec<(String, Option<String>)> {
    v.sort();
    v
}

#[test]
fn the_100_cases_of_the_contract_run_through_the_reader() {
    let mut namen: Vec<PathBuf> = std::fs::read_dir(Path::new(SPEC).join("faelle"))
        .expect("faelle")
        .map(|e| e.expect("entry").path())
        .collect();
    namen.sort();
    let (mut listen, mut messungen, mut copilot, mut wahlen, mut werkbank) = (0, 0, 0, 0, 0);
    let mut fehler = Vec::new();
    for pfad in &namen {
        let name = pfad
            .file_name()
            .expect("name")
            .to_string_lossy()
            .into_owned();
        let fall = json(pfad);
        let soll = json(&Path::new(SPEC).join("erwartet").join(&name));
        match text(f(&fall, "art")) {
            Some("liste") => {
                listen += 1;
                let gilt = aus_wert(f(&fall, "liste")).is_some();
                let soll_gilt = matches!(f(&soll, "gueltig"), Wert::Bool(true));
                if !soll_gilt {
                    assert_eq!(text(f(&soll, "code")), Some(CODE_UNGUELTIG), "{name}");
                }
                if gilt != soll_gilt {
                    fehler.push(format!("{name}: gueltig {gilt}"));
                }
            }
            Some("messung") => {
                messungen += 1;
                let Some(erw) = aus_wert(f(&soll, "liste")) else {
                    fehler.push(format!("{name}: expected list invalid for the reader"));
                    continue;
                };
                let harness = text(f(&fall, "harness")).expect("harness");
                if harness == "copilot" {
                    // the measurement of copilot is the writer of the holder (`halter::modellwahl::liste`, checked by
                    // `modellwahl::tests::faelle_messung_copilot` of the crate halter); the reader takes its list
                    copilot += 1;
                    if erw.harness() != "copilot" || erw.anbieter() != ANBIETER_COPILOT {
                        fehler.push(format!("{name}: provider"));
                    }
                    continue;
                }
                let lokal = Lokal::aus(harness).expect("local harness");
                let tags = match f(&fall, "api_tags") {
                    Wert::Null => None,
                    w => Some(abruf(w)),
                };
                let ist = lokal::liste(
                    lokal,
                    &abruf(f(&fall, "v1_models")),
                    tags.as_ref(),
                    zahl(f(&fall, "gemessen_ms")).expect("time"),
                );
                if ist != erw {
                    fehler.push(format!("{name}: {ist:?}"));
                }
            }
            Some("wahl") => {
                wahlen += 1;
                let ist = sortiert(wahl(&fall));
                let erw = sortiert(erwartet_worte(&soll));
                if ist != erw {
                    fehler.push(format!("{name}: {ist:?} != {erw:?}"));
                }
            }
            Some("werkbankwahl") => {
                werkbank += 1;
                let ist = sortiert(werkbankwahl(&fall));
                let erw = sortiert(erwartet_worte(&soll));
                if ist != erw {
                    fehler.push(format!("{name}: {ist:?} != {erw:?}"));
                }
            }
            andere => fehler.push(format!("{name}: kind {andere:?}")),
        }
    }
    assert!(fehler.is_empty(), "{fehler:#?}");
    assert_eq!(
        (namen.len(), listen, messungen, copilot, wahlen, werkbank),
        (100, 18, 21, 10, 51, 10)
    );
}

/// A valid list of `harness` with the given entries as JSON text.
fn liste_text(harness: &str, gemessen_ms: i64, modelle: &str) -> String {
    let (anbieter, quelle) = if harness == "copilot" {
        ("copilot", "halter-get-models")
    } else {
        ("wb-lokal", "lokal-api-tags")
    };
    format!(
        "{{\"fassung\":1,\"harness\":\"{harness}\",\"anbieter\":\"{anbieter}\",\"quelle\":\"{quelle}\",\"stand\":\"gemessen\",\"grund\":null,\"gemessen_ms\":{gemessen_ms},\"verworfen\":0,\"abgeschnitten\":false,\"modelle\":[{modelle}]}}"
    )
}

const LUNA: &str = "{\"modell\":\"gpt-6-luna\",\"verfuegbar\":\"ja\",\"grund\":null,\"efforts\":[\"none\",\"low\",\"medium\"]}";

/// The names of `glieder.json` of the contract, part `teil` (`gesperrt` or `frei`); never an empty part.
fn glieder(teil: &str) -> Vec<String> {
    let g = json(&Path::new(SPEC).join("glieder.json"));
    let Wert::Liste(werte) = f(&g, teil) else {
        panic!("glieder.json: {teil} is no list");
    };
    let namen: Vec<String> = werte
        .iter()
        .map(|w| text(w).expect("a name").to_owned())
        .collect();
    assert!(!namen.is_empty(), "glieder.json: {teil} is empty");
    namen
}

/// A name that carries `auto` as a part of its own is never waehlbar; a part is the text between two separators (decision of
/// the orchestrator, 29.11.2026). `autopilot` and `gpt-auton` stay possible. The names are those of `glieder.json` of the
/// contract, which the window checks against its own version of the rule as well.
#[test]
fn a_name_with_auto_as_a_part_is_never_waehlbar() {
    for traegt_auto in glieder("gesperrt") {
        assert!(fuehrt_auto(&traegt_auto), "{traegt_auto}");
    }
    for frei in glieder("frei") {
        assert!(!fuehrt_auto(&frei), "{frei}");
    }
}

#[test]
fn every_part_of_the_schema_is_checked() {
    let gut = liste_text("copilot", 1000, LUNA);
    assert!(lesen(gut.as_bytes()).is_ok());
    // the provider at its limits: 64 characters, digits and separators after the first one; all seven efforts
    for gilt in [
        gut.replace(
            "\"anbieter\":\"copilot\"",
            &format!("\"anbieter\":\"{}\"", "a".repeat(64)),
        ),
        gut.replace("\"anbieter\":\"copilot\"", "\"anbieter\":\"0a._-9\""),
        gut.replace(
            "\"efforts\":[\"none\",\"low\",\"medium\"]",
            "\"efforts\":[\"none\",\"minimal\",\"low\",\"medium\",\"high\",\"xhigh\",\"max\"]",
        ),
    ] {
        assert!(lesen(gilt.as_bytes()).is_ok(), "{gilt}");
    }
    let schlecht = [
        gut.replace("\"anbieter\":\"copilot\"", "\"anbieter\":\"coPilot\""),
        gut.replace("\"anbieter\":\"copilot\"", "\"anbieter\":\"co pilot\""),
        gut.replace("\"anbieter\":\"copilot\"", "\"anbieter\":\"-copilot\""),
        gut.replace("\"fassung\":1", "\"fassung\":2"),
        gut.replace("\"fassung\":1", "\"fassung\":1.0"),
        gut.replace("\"fassung\":1", "\"fassung\":\"1\""),
        gut.replace("\"harness\":\"copilot\"", "\"harness\":\"claude\""),
        gut.replace("\"anbieter\":\"copilot\"", "\"anbieter\":\"Copilot\""),
        gut.replace("\"anbieter\":\"copilot\"", "\"anbieter\":\".copilot\""),
        gut.replace("\"anbieter\":\"copilot\"", &format!("\"anbieter\":\"{}\"", "a".repeat(65))),
        gut.replace("\"anbieter\":\"copilot\"", "\"anbieter\":\"\""),
        gut.replace("\"anbieter\":\"copilot\"", "\"anbieter\":1"),
        gut.replace("\"quelle\":\"halter-get-models\"", "\"quelle\":\"lokal-api-tags\""),
        gut.replace("\"quelle\":\"halter-get-models\"", "\"quelle\":\"andere\""),
        gut.replace("\"stand\":\"gemessen\"", "\"stand\":\"geprueft\""),
        gut.replace("\"grund\":null,\"gemessen_ms\"", "\"grund\":\"keine_messung\",\"gemessen_ms\""),
        gut.replace("\"grund\":null,\"gemessen_ms\"", "\"grund\":\"anders\",\"gemessen_ms\""),
        gut.replace("\"gemessen_ms\":1000", "\"gemessen_ms\":-1"),
        gut.replace("\"gemessen_ms\":1000", "\"gemessen_ms\":9007199254740992"),
        gut.replace("\"gemessen_ms\":1000", "\"gemessen_ms\":null"),
        gut.replace("\"gemessen_ms\":1000", "\"gemessen_ms\":\"1000\""),
        gut.replace("\"verworfen\":0", "\"verworfen\":-1"),
        gut.replace("\"verworfen\":0", "\"verworfen\":1000001"),
        gut.replace("\"abgeschnitten\":false", "\"abgeschnitten\":0"),
        format!("{}}}", gut.replace("\"modelle\":[", "\"modelle\":{\"a\":[")),
        gut.replace(",\"modelle\"", ",\"mehr\":1,\"modelle\""),
        gut.replace("\"verworfen\":0,", ""),
        gut.replace("\"verfuegbar\":\"ja\"", "\"verfuegbar\":\"vielleicht\""),
        gut.replace("\"verfuegbar\":\"ja\",\"grund\":null", "\"verfuegbar\":\"ja\",\"grund\":\"picker_aus\""),
        gut.replace("\"efforts\":[\"none\",\"low\",\"medium\"]", "\"efforts\":[\"low\",\"none\"]"),
        gut.replace("\"efforts\":[\"none\",\"low\",\"medium\"]", "\"efforts\":[\"low\",\"low\"]"),
        gut.replace("\"efforts\":[\"none\",\"low\",\"medium\"]", "\"efforts\":[\"off\"]"),
        gut.replace("\"efforts\":[\"none\",\"low\",\"medium\"]", "\"efforts\":[\"turbo\"]"),
        gut.replace("\"efforts\":[\"none\",\"low\",\"medium\"]", "\"efforts\":\"low\""),
        gut.replace("\"efforts\":[\"none\",\"low\",\"medium\"]", "\"efforts\":[\"none\",\"minimal\",\"low\",\"medium\",\"high\",\"xhigh\",\"max\",\"off\"]"),
        gut.replace(",\"efforts\"", ",\"mehr\":1,\"efforts\""),
        gut.replace("\"modell\":\"gpt-6-luna\"", "\"modell\":\"gpt-6-luna\",\"modell\":\"b\""),
        gut.replace("\"modell\":\"gpt-6-luna\"", "\"modell\":\"\""),
        gut.replace("\"modell\":\"gpt-6-luna\"", "\"modell\":1"),
        gut.replace("\"modell\":\"gpt-6-luna\"", "\"modell\":\"ghp_abcdef\""),
        liste_text("copilot", 1000, &format!("{LUNA},{LUNA}")),
        format!("{gut} x"),
        format!("\u{feff}{gut}"),
        "[]".to_owned(),
    ];
    for s in &schlecht {
        assert_eq!(lesen(s.as_bytes()), Err(Ungueltig), "{s}");
    }
    // 200 entries are valid, 201 are not
    let eintraege = |n: usize| {
        (0..n)
            .map(|i| {
                format!(
                    "{{\"modell\":\"m{i}\",\"verfuegbar\":\"ja\",\"grund\":null,\"efforts\":[]}}"
                )
            })
            .collect::<Vec<_>>()
            .join(",")
    };
    assert!(lesen(liste_text("pi", 1, &eintraege(200)).as_bytes()).is_ok());
    assert!(lesen(liste_text("pi", 1, &eintraege(201)).as_bytes()).is_err());
}

#[test]
fn the_rules_of_state_and_reason() {
    let leer = |stand: &str, grund: &str, zeit: &str, modelle: &str| {
        format!(
            "{{\"fassung\":1,\"harness\":\"pi\",\"anbieter\":\"wb-lokal\",\"quelle\":\"lokal-v1-models\",\"stand\":\"{stand}\",\"grund\":{grund},\"gemessen_ms\":{zeit},\"verworfen\":0,\"abgeschnitten\":false,\"modelle\":[{modelle}]}}"
        )
    };
    let m = "{\"modell\":\"qwen3:8b\",\"verfuegbar\":\"ja\",\"grund\":null,\"efforts\":null}";
    assert!(lesen(leer("nicht_geprueft", "\"keine_messung\"", "null", "").as_bytes()).is_ok());
    assert!(lesen(leer("nicht_geprueft", "\"antwort_ungueltig\"", "5", "").as_bytes()).is_ok());
    assert!(
        lesen(leer("nicht_geprueft", "\"quelle_nicht_erreichbar\"", "5", "").as_bytes()).is_ok()
    );
    assert!(lesen(leer("nicht_geprueft", "\"nicht_berechtigt\"", "5", "").as_bytes()).is_ok());
    assert!(lesen(leer("gemessen", "null", "5", m).as_bytes()).is_ok());
    for s in [
        leer("nicht_geprueft", "\"nicht_berechtigt\"", "5", m),
        leer("gemessen", "\"nicht_berechtigt\"", "5", m),
        leer("nicht_geprueft", "\"keine_messung\"", "5", ""),
        leer("nicht_geprueft", "\"antwort_ungueltig\"", "null", ""),
        leer("nicht_geprueft", "null", "5", ""),
        leer("nicht_geprueft", "\"antwort_ungueltig\"", "5", m),
        leer("gemessen", "\"antwort_ungueltig\"", "5", m),
        leer("gemessen", "null", "null", m),
    ] {
        assert!(lesen(s.as_bytes()).is_err(), "{s}");
    }
    // the reasons of the table per harness
    let e = |v: &str, g: &str| {
        format!("{{\"modell\":\"m\",\"verfuegbar\":\"{v}\",\"grund\":{g},\"efforts\":null}}")
    };
    for (h, v, g, gilt) in [
        ("copilot", "nein", "\"policy_disabled\"", true),
        ("copilot", "nein", "\"policy_anderer\"", true),
        ("copilot", "nein", "\"picker_aus\"", true),
        ("copilot", "nicht_geprueft", "\"policy_fehlt\"", true),
        ("copilot", "nicht_geprueft", "\"picker_fehlt\"", true),
        ("copilot", "nein", "\"kein_chat\"", false),
        ("copilot", "nein", "null", false),
        ("copilot", "nicht_geprueft", "\"picker_aus\"", false),
        ("copilot", "nein", "\"picker_fehlt\"", false),
        ("pi", "nein", "\"kein_chat\"", true),
        ("opencode", "nein", "\"kein_chat\"", true),
        ("pi", "nein", "\"picker_aus\"", false),
        ("pi", "nicht_geprueft", "\"policy_fehlt\"", false),
        ("pi", "nicht_geprueft", "\"kein_chat\"", false),
        ("pi", "ja", "\"kein_chat\"", false),
    ] {
        assert_eq!(
            lesen(liste_text(h, 1, &e(v, g)).as_bytes()).is_ok(),
            gilt,
            "{h} {v} {g}"
        );
    }
    // the efforts of opencode never hold off; those of pi never none
    let ef = |h: &str, x: &str| {
        lesen(
            liste_text(
                h,
                1,
                &format!(
                    "{{\"modell\":\"m\",\"verfuegbar\":\"ja\",\"grund\":null,\"efforts\":[{x}]}}"
                ),
            )
            .as_bytes(),
        )
        .is_ok()
    };
    assert!(ef("pi", "\"off\",\"minimal\""));
    assert!(!ef("pi", "\"none\""));
    assert!(ef("opencode", "\"none\",\"low\""));
    assert!(!ef("opencode", "\"off\""));
}

#[test]
fn the_name_rule() {
    for gut in [
        "gpt-6-luna",
        "qwen3:8b",
        "huihui_ai/qwen3-abliterated:4b",
        "a",
        &"a".repeat(19),
    ] {
        assert!(name_gilt(gut), "{gut}");
    }
    let lang = format!("{}b", vec!["a".repeat(15); 8].join("."));
    assert!(name_gilt(&lang) && lang.len() == 128);
    for schlecht in [
        "",
        "qwen3 8b",
        "Ghp_abc",
        "sk-abc",
        "GITHUB_PAT_x",
        "my-token",
        "SECRET",
        "apikey",
        "session-1",
        "credentials",
        "modell\u{e4}",
        &"a".repeat(20),
        &format!("x.{}", "a".repeat(20)),
        &format!("{lang}c"),
    ] {
        assert!(!name_gilt(schlecht), "{schlecht}");
    }
}

fn gueltige(harness: &str, zeit: i64, modelle: &str) -> Liste {
    lesen(liste_text(harness, zeit, modelle).as_bytes()).expect("valid")
}

#[test]
fn the_rule_waehlbar_in_its_order() {
    let ja_ohne = "{\"modell\":\"b\",\"verfuegbar\":\"ja\",\"grund\":null,\"efforts\":null}";
    let nein =
        "{\"modell\":\"n\",\"verfuegbar\":\"nein\",\"grund\":\"picker_aus\",\"efforts\":[\"low\"]}";
    let l = gueltige("copilot", 1_000, &format!("{LUNA},{ja_ohne},{nein}"));
    let c = |m: Option<&str>, e: Option<&str>, jetzt: i64| lage(Some(&l), "copilot", m, e, jetzt);
    assert_eq!(c(Some("gpt-6-luna"), Some("low"), 1_000), Lage::Waehlbar);
    assert_eq!(c(Some("gpt-6-luna"), None, 1_000), Lage::Waehlbar);
    assert_eq!(c(Some("gpt-6-luna"), Some("none"), 1_000), Lage::Waehlbar);
    // the neutral effort passes also without efforts; any other needs the list
    assert_eq!(c(Some("b"), Some("none"), 1_000), Lage::Waehlbar);
    assert_eq!(c(Some("b"), Some("low"), 1_000), Lage::EffortNichtWaehlbar);
    assert_eq!(
        c(Some("gpt-6-luna"), Some("high"), 1_000),
        Lage::EffortNichtWaehlbar
    );
    // model before effort, exact names
    assert_eq!(c(Some("n"), Some("high"), 1_000), Lage::ModellNichtWaehlbar);
    assert_eq!(
        c(Some("GPT-6-LUNA"), None, 1_000),
        Lage::ModellNichtWaehlbar
    );
    assert_eq!(c(None, None, 1_000), Lage::ModellNichtWaehlbar);
    // the longest age, inclusive at the border, and a time from the future
    assert_eq!(
        c(Some("gpt-6-luna"), None, 1_000 + HOECHSTDAUER_MS),
        Lage::Waehlbar
    );
    assert_eq!(
        c(Some("gpt-6-luna"), None, 1_001 + HOECHSTDAUER_MS),
        Lage::NichtGeprueft
    );
    assert_eq!(c(Some("gpt-6-luna"), None, 999), Lage::NichtGeprueft);
    assert_eq!(c(Some("gpt-6-luna"), None, i64::MIN), Lage::NichtGeprueft);
    // another harness or no list
    assert_eq!(
        lage(Some(&l), "pi", Some("gpt-6-luna"), None, 1_000),
        Lage::NichtGeprueft
    );
    assert_eq!(
        lage(None, "copilot", Some("gpt-6-luna"), None, 1_000),
        Lage::NichtGeprueft
    );
    // no entry with ja
    let keine = gueltige("copilot", 1_000, nein);
    assert_eq!(
        lage(Some(&keine), "copilot", Some("n"), None, 1_000),
        Lage::KeineWaehlbar
    );
    // a list of another provider is not the list of the harness
    let fremd = lesen(
        liste_text("copilot", 1_000, LUNA)
            .replace("\"anbieter\":\"copilot\"", "\"anbieter\":\"anderer\"")
            .as_bytes(),
    )
    .expect("valid");
    assert_eq!(
        lage(Some(&fremd), "copilot", Some("gpt-6-luna"), None, 1_000),
        Lage::NichtGeprueft
    );
    // a list nicht_geprueft
    let ng = lesen(
        b"{\"fassung\":1,\"harness\":\"copilot\",\"anbieter\":\"copilot\",\"quelle\":\"halter-get-models\",\"stand\":\"nicht_geprueft\",\"grund\":\"antwort_ungueltig\",\"gemessen_ms\":1000,\"verworfen\":0,\"abgeschnitten\":false,\"modelle\":[]}",
    )
    .expect("valid");
    assert_eq!(
        lage(Some(&ng), "copilot", Some("gpt-6-luna"), None, 1_000),
        Lage::NichtGeprueft
    );
    // pi: off is neutral; opencode has no neutral effort
    let pi = gueltige(
        "pi",
        1_000,
        "{\"modell\":\"q\",\"verfuegbar\":\"ja\",\"grund\":null,\"efforts\":[]}",
    );
    assert_eq!(
        lage(Some(&pi), "pi", Some("q"), Some("off"), 1_000),
        Lage::Waehlbar
    );
    assert_eq!(
        lage(Some(&pi), "pi", Some("q"), Some("low"), 1_000),
        Lage::EffortNichtWaehlbar
    );
    let oc = gueltige(
        "opencode",
        1_000,
        "{\"modell\":\"q\",\"verfuegbar\":\"ja\",\"grund\":null,\"efforts\":[]}",
    );
    assert_eq!(
        lage(Some(&oc), "opencode", Some("q"), Some("none"), 1_000),
        Lage::EffortNichtWaehlbar
    );
    assert_eq!(
        lage(Some(&oc), "opencode", Some("q"), None, 1_000),
        Lage::Waehlbar
    );
}

#[test]
fn codes_notes_and_the_fallback() {
    let alle = [
        Lage::NichtGeprueft,
        Lage::KeineWaehlbar,
        Lage::ModellNichtWaehlbar,
        Lage::EffortNichtWaehlbar,
        Lage::Waehlbar,
    ];
    let codes: Vec<_> = alle.iter().map(|l| l.worker_code()).collect();
    assert_eq!(
        codes,
        [
            Some("lauf.modellwahl_nicht_geprueft"),
            Some("lauf.modell_nicht_waehlbar"),
            Some("lauf.modell_nicht_waehlbar"),
            Some("lauf.effort_nicht_waehlbar"),
            None
        ]
    );
    let hinweise: Vec<_> = alle.iter().map(|l| l.hinweis()).collect();
    assert_eq!(
        hinweise,
        [
            Some("modellwahl.nicht_geprueft"),
            Some("modellwahl.keine_waehlbar"),
            Some("modellwahl.modell_nicht_waehlbar"),
            Some("modellwahl.effort_nicht_waehlbar"),
            None
        ]
    );
    assert_eq!(
        entscheiden(Lage::NichtGeprueft, true, None, Some("r"), true),
        Entscheid::Abbruch("lauf.modellwahl_nicht_geprueft")
    );
    assert_eq!(
        entscheiden(Lage::Waehlbar, true, Some("m"), None, false),
        Entscheid::Start
    );
    assert_eq!(
        entscheiden(Lage::NichtGeprueft, false, None, Some("r"), true),
        Entscheid::Start
    );
    assert_eq!(
        entscheiden(Lage::Waehlbar, false, Some("m"), Some("r"), true),
        Entscheid::Start
    );
    assert_eq!(
        entscheiden(Lage::EffortNichtWaehlbar, false, Some("m"), None, false),
        Entscheid::Rueckfall {
            weg: Weg::OhneEffort,
            modell: "m".into(),
            hinweis: "modellwahl.effort_nicht_waehlbar"
        }
    );
    assert_eq!(
        entscheiden(Lage::KeineWaehlbar, false, Some("m"), Some("r"), true),
        Entscheid::Rueckfall {
            weg: Weg::NeutralerEffort,
            modell: "r".into(),
            hinweis: "modellwahl.keine_waehlbar"
        }
    );
    assert_eq!(Weg::OhneEffort.wort(), "ohne_effort");
    assert_eq!(Weg::NeutralerEffort.wort(), "neutraler_effort");
    assert_eq!(
        (
            neutraler_effort("copilot"),
            neutraler_effort("pi"),
            neutraler_effort("opencode")
        ),
        (Some("none"), Some("off"), None)
    );
    assert_eq!(
        (
            anbieter("copilot"),
            anbieter("pi"),
            anbieter("opencode"),
            anbieter("claude")
        ),
        (Some("copilot"), Some("wb-lokal"), Some("wb-lokal"), None)
    );
    assert_eq!(werte("claude"), &[] as &[&str]);
}

/// The rule "tragfaehig" of section 5: the table of way (a), never (b) in lage 1, `auto` never takes way (a).
#[test]
fn the_rule_tragfaehig() {
    let rf = |modell: &str, hinweis| Entscheid::Rueckfall {
        weg: Weg::OhneEffort,
        modell: modell.into(),
        hinweis,
    };
    assert_eq!(
        (
            a_tragfaehig("copilot"),
            a_tragfaehig("pi"),
            a_tragfaehig("opencode"),
            a_tragfaehig("claude")
        ),
        (false, true, true, false)
    );
    assert_eq!(
        tragfaehig(Entscheid::Start, Some("m"), None, "copilot", None, 0),
        Wahl::Entscheid(Entscheid::Start)
    );
    assert_eq!(
        tragfaehig(
            rf("m", "modellwahl.keine_waehlbar"),
            Some("m"),
            None,
            "pi",
            None,
            0
        ),
        Wahl::Rueckfall {
            weg: Weg::OhneEffort,
            modell: "m".into(),
            hinweis: "modellwahl.keine_waehlbar",
            werkbank: false
        }
    );
    for (start, rueck) in [("auto", "m"), ("m", "x-auto"), ("Auto", "Auto")] {
        assert_eq!(
            tragfaehig(
                rf(rueck, "modellwahl.modell_nicht_waehlbar"),
                Some(start),
                None,
                "pi",
                None,
                0
            ),
            Wahl::Ende {
                grund: "modellwahl.modell_nicht_waehlbar"
            },
            "{start} {rueck}"
        );
    }
    assert_eq!(
        (
            effort_des_rueckfalls("copilot", Weg::OhneEffort),
            effort_des_rueckfalls("pi", Weg::OhneEffort),
            effort_des_rueckfalls("copilot", Weg::NeutralerEffort),
            effort_des_rueckfalls("pi", Weg::NeutralerEffort),
            effort_des_rueckfalls("opencode", Weg::NeutralerEffort)
        ),
        (Some("medium"), None, Some("none"), Some("off"), None)
    );
}

#[test]
fn an_entry_thinks_with_more_than_off() {
    let e = |ef: Option<Vec<&'static str>>| Eintrag {
        modell: "q".into(),
        verfuegbar: Verfuegbar::Ja,
        grund: None,
        efforts: ef,
    };
    assert!(e(Some(vec!["off", "minimal"])).denkt());
    assert!(e(Some(vec!["low"])).denkt());
    assert!(!e(Some(vec!["off"])).denkt());
    assert!(!e(Some(vec![])).denkt());
    assert!(!e(None).denkt());
    let l = gueltige(
        "pi",
        1,
        "{\"modell\":\"q\",\"verfuegbar\":\"ja\",\"grund\":null,\"efforts\":[\"off\",\"low\"]}",
    );
    let q = l.eintrag("q").expect("entry");
    assert_eq!(
        (q.modell(), q.verfuegbar(), q.grund(), q.efforts()),
        ("q", Verfuegbar::Ja, None, Some(&["off", "low"][..]))
    );
    assert_eq!(
        (
            l.harness(),
            l.anbieter(),
            l.quelle(),
            l.stand(),
            l.grund(),
            l.gemessen_ms(),
            l.verworfen(),
            l.abgeschnitten(),
            l.modelle().len()
        ),
        (
            "pi",
            "wb-lokal",
            "lokal-api-tags",
            Stand::Gemessen,
            None,
            Some(1),
            0,
            false,
            1
        )
    );
}

#[cfg(unix)]
mod datei_regel {
    use std::os::unix::fs::{PermissionsExt, symlink};

    use super::*;
    use crate::datei::{
        DATEI_MAX, copilot_lesen, copilot_pfad, datei, datei_gilt, gateway_datei, ordner_gilt,
        route_ziele, ziel_gilt,
    };

    /// The one bound target of the route `cloud-beispiel` of [`EINST`].
    const ZIEL: &str = "api.cloud.example";

    fn heim(name: &str) -> PathBuf {
        let h = std::env::temp_dir().join(format!("modellwahl-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&h);
        std::fs::create_dir_all(&h).expect("home");
        h
    }

    fn uid() -> u32 {
        rustix::process::geteuid().as_raw()
    }

    fn modus(p: &Path, m: u32) {
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(m)).expect("mode");
    }

    /// The folder and the file as the holder lays them down.
    fn ablegen(h: &Path, inhalt: &str) -> PathBuf {
        ablegen_bei(h, ZIEL, inhalt)
    }

    /// The same for the target `ziel`.
    fn ablegen_bei(h: &Path, ziel: &str, inhalt: &str) -> PathBuf {
        let datei = copilot_pfad(h, ziel).expect("name");
        let ordner = datei.parent().expect("folder");
        std::fs::create_dir_all(ordner).expect("folder");
        modus(ordner, 0o700);
        std::fs::write(&datei, inhalt).expect("write");
        modus(&datei, 0o600);
        datei
    }

    #[test]
    fn the_path_is_the_one_of_the_holder() {
        assert_eq!(
            copilot_pfad(
                Path::new("/heim/beispiel"),
                "api.individual.githubcopilot.com"
            )
            .as_deref(),
            Some(Path::new(
                "/heim/beispiel/.local/state/agent-workbench/halter/modellwahl/copilot-api.individual.githubcopilot.com.json"
            ))
        );
        assert_eq!(datei("copilot").as_deref(), Some("copilot-copilot.json"));
        assert_eq!(copilot_pfad(Path::new("/heim/beispiel"), "../x"), None);
    }

    /// The gateway of the company (section 3, "Gateway über den Halter", 18.12.2026): for a route with an `https` target the
    /// reader takes the list `pi-<host>.json` of the holder, for `pi` and `opencode` alike, and never measures. Counter-checks:
    /// a list of `copilot` under that name, a list from `GET /api/tags` and a missing file are "nicht geprueft".
    #[test]
    fn the_gateway_takes_the_list_of_the_holder() {
        let einst = einstellungen::lesen(
            br#"{"fassung": 2, "klassen": ["oeffentlich", "intern", "kundendaten"], "vorgabestufe": "kundendaten",
 "kunden": [], "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []}, "routen": [
 {"schluessel": "lokal", "art": "lokal", "klasse": "kundendaten",
  "ziel": "https://gateway.firma.example:8443/v1", "modell": "lokal-beispiel/modell-a", "netzziele": []}]}"#,
        )
        .expect("settings");
        let route = einst.route("lokal").expect("route");
        let h = heim("gateway");
        let ordner = copilot_pfad(&h, "x")
            .expect("name")
            .parent()
            .expect("folder")
            .to_path_buf();
        std::fs::create_dir_all(&ordner).expect("folder");
        modus(&ordner, 0o700);
        let datei = ordner.join(gateway_datei("gateway.firma.example").expect("name"));
        let lies = |harness: &str| liste_fuer(harness, route, &h, uid(), None, 0);
        assert!(lies("pi").is_none(), "missing");
        let modell = "{\"modell\":\"lokal-beispiel/modell-a\",\"verfuegbar\":\"ja\",\"grund\":null,\"efforts\":null}";
        let gut = liste_text("pi", 5, modell).replace("lokal-api-tags", "lokal-v1-models");
        for (inhalt, gilt) in [
            (gut.clone(), true),
            (liste_text("pi", 5, modell), false),
            (liste_text("copilot", 5, LUNA), false),
        ] {
            std::fs::write(&datei, &inhalt).expect("write");
            modus(&datei, 0o600);
            for harness in ["pi", "opencode"] {
                let l = lies(harness);
                assert_eq!(l.is_some(), gilt, "{harness} {inhalt}");
                if let Some(l) = l {
                    assert_eq!(l.harness, harness);
                    assert!(l.eintrag("lokal-beispiel/modell-a").is_some());
                }
            }
        }
        assert_eq!(gateway_datei("../x"), None);
        let _ = std::fs::remove_dir_all(&h);
    }

    #[test]
    fn only_an_own_folder_0700_and_an_own_file_0600_count() {
        let h = heim("regel");
        assert_eq!(copilot_lesen(&h, ZIEL, uid()), None, "missing");
        let datei = ablegen(&h, &liste_text("copilot", 5, LUNA));
        let ordner = datei.parent().expect("folder").to_path_buf();
        let l = copilot_lesen(&h, ZIEL, uid()).expect("valid");
        assert_eq!(
            l.eintrag("gpt-6-luna").map(Eintrag::modell),
            Some("gpt-6-luna")
        );
        // another uid owns neither
        assert_eq!(copilot_lesen(&h, ZIEL, uid().wrapping_add(1)), None);
        for m in [0o755, 0o750, 0o701, 0o1700, 0o500] {
            modus(&ordner, m);
            assert_eq!(copilot_lesen(&h, ZIEL, uid()), None, "folder {m:o}");
        }
        modus(&ordner, 0o700);
        for m in [0o644, 0o640, 0o400, 0o700, 0o4600] {
            modus(&datei, m);
            assert_eq!(copilot_lesen(&h, ZIEL, uid()), None, "file {m:o}");
        }
        modus(&datei, 0o600);
        assert!(copilot_lesen(&h, ZIEL, uid()).is_some());
        let _ = std::fs::remove_dir_all(&h);
    }

    #[test]
    fn a_link_is_never_followed() {
        let h = heim("verweis");
        let datei = ablegen(&h, &liste_text("copilot", 5, LUNA));
        let ordner = datei.parent().expect("folder").to_path_buf();
        // the file as a link to a valid file
        let echt = ordner.join("echt.json");
        std::fs::rename(&datei, &echt).expect("rename");
        symlink(&echt, &datei).expect("link");
        assert_eq!(copilot_lesen(&h, ZIEL, uid()), None, "file link");
        std::fs::remove_file(&datei).expect("remove");
        std::fs::rename(&echt, &datei).expect("rename");
        assert!(copilot_lesen(&h, ZIEL, uid()).is_some());
        // the folder as a link to a valid folder
        let echt_ordner = h.join("echt-ordner");
        std::fs::rename(&ordner, &echt_ordner).expect("rename");
        symlink(&echt_ordner, &ordner).expect("link");
        assert_eq!(copilot_lesen(&h, ZIEL, uid()), None, "folder link");
        let _ = std::fs::remove_dir_all(&h);
    }

    #[test]
    fn a_fifo_a_folder_a_large_or_an_invalid_file_are_not_checked() {
        let h = heim("art");
        let datei = ablegen(&h, &liste_text("copilot", 5, LUNA));
        std::fs::remove_file(&datei).expect("remove");
        let rc = std::process::Command::new("mkfifo")
            .arg(&datei)
            .status()
            .expect("mkfifo");
        assert!(rc.success());
        modus(&datei, 0o600);
        // the open does not block on a FIFO without a writer
        assert_eq!(copilot_lesen(&h, ZIEL, uid()), None, "fifo");
        std::fs::remove_file(&datei).expect("remove");
        std::fs::create_dir(&datei).expect("folder");
        modus(&datei, 0o600);
        assert_eq!(copilot_lesen(&h, ZIEL, uid()), None, "folder");
        modus(&datei, 0o700);
        std::fs::remove_dir(&datei).expect("remove");
        let gut = liste_text("copilot", 5, LUNA);
        let gross = format!(
            "{gut}{}",
            " ".repeat(usize::try_from(DATEI_MAX).expect("size") - gut.len() + 1)
        );
        ablegen(&h, &gross);
        assert_eq!(copilot_lesen(&h, ZIEL, uid()), None, "too large");
        ablegen(&h, &gross[..usize::try_from(DATEI_MAX).expect("size")]);
        assert!(copilot_lesen(&h, ZIEL, uid()).is_some(), "at the limit");
        ablegen(&h, "{");
        assert_eq!(copilot_lesen(&h, ZIEL, uid()), None, "broken");
        // a valid list of another harness in the place of copilot
        ablegen(
            &h,
            &liste_text("pi", 5, LUNA.replace("\"none\",", "").as_str()),
        );
        assert_eq!(copilot_lesen(&h, ZIEL, uid()), None, "pi list");
        let _ = std::fs::remove_dir_all(&h);
    }

    #[test]
    fn the_list_of_a_route_by_harness() {
        // copilot reads the file; claude has no list
        let h = heim("route");
        ablegen(&h, &liste_text("copilot", 5, LUNA));
        let einst = einstellungen::lesen(EINST.as_bytes()).expect("settings");
        let cloud = einst.route("cloud-beispiel").expect("route");
        let lokal = einst.route("lokal-beispiel").expect("route");
        assert!(liste_fuer("copilot", cloud, &h, uid(), None, 6).is_some());
        assert_eq!(liste_fuer("claude", cloud, &h, uid(), None, 6), None);
        // pi on a cloud route has no list; on the local route it measures (a closed port here)
        assert_eq!(liste_fuer("pi", cloud, &h, uid(), None, 6), None);
        let l = liste_fuer("pi", lokal, &h, uid(), None, 6).expect("measured");
        assert_eq!(
            (l.stand(), l.grund(), l.gemessen_ms()),
            (
                Stand::NichtGeprueft,
                Some("quelle_nicht_erreichbar"),
                Some(6)
            )
        );
        // the target of the route with http is measured without TLS: a stand-in at the port of the route answers
        let (port, _rx) = messung::attrappe(vec![
            (
                "/v1/models",
                Some(messung::json_antwort("200 OK", messung::V1)),
            ),
            (
                "/api/tags",
                Some(messung::json_antwort("200 OK", messung::TAGS)),
            ),
        ]);
        let einst = einstellungen::lesen(
            EINST
                .replace("127.0.0.1:1/v1", &format!("127.0.0.1:{port}/v1"))
                .as_bytes(),
        )
        .expect("settings");
        let lokal = einst.route("lokal-beispiel").expect("route");
        let l = liste_fuer("opencode", lokal, &h, uid(), None, 7).expect("measured");
        assert_eq!(
            (l.harness(), l.stand(), l.quelle()),
            ("opencode", Stand::Gemessen, "lokal-api-tags")
        );
        assert!(l.eintrag("qwen3:8b").is_some_and(Eintrag::denkt));
        let _ = std::fs::remove_dir_all(&h);
    }

    /// The name rule of a target in a file name, the same as the one of the holder: each part alone, with names that pass.
    #[test]
    fn the_name_of_a_target_in_a_file_name() {
        let teil19 = "a".repeat(19);
        let lang = "a-".repeat(31) + "ab";
        assert_eq!(lang.len(), 64);
        for n in [
            "copilot",
            "api.individual.githubcopilot.com",
            "api.business.githubcopilot.com",
            "ziel-2",
            "a_b",
            "0",
            teil19.as_str(),
            lang.as_str(),
            "x.zuletzt-a",
        ] {
            assert!(ziel_gilt(n), "{n}");
            assert_eq!(datei(n), Some(format!("copilot-{n}.json")), "{n}");
        }
        let teil20 = "a".repeat(20);
        let zu_lang = format!("{lang}a");
        for n in [
            "",
            "a/b",
            "../a",
            "a/../b",
            "..",
            "a..b",
            ".a",
            "-a",
            "_a",
            "A",
            "api.Example",
            "a b",
            "a\0b",
            "a:b",
            "a@b",
            "x.zuletzt",
            "gho_a",
            "ghu_a",
            "github_pat_a",
            "sk-a",
            "a.token.b",
            "secret",
            "monkey",
            "a-session",
            "credential",
            teil20.as_str(),
            zu_lang.as_str(),
        ] {
            assert!(!ziel_gilt(n), "{n:?}");
            assert_eq!(datei(n), None, "{n:?}");
        }
        let h = heim("name");
        assert_eq!(copilot_lesen(&h, "../x", uid()), None);
        let _ = std::fs::remove_dir_all(&h);
    }

    /// A list `nicht_geprueft` of copilot at `gemessen_ms`.
    fn ungeprueft(gemessen_ms: i64) -> String {
        format!(
            "{{\"fassung\":1,\"harness\":\"copilot\",\"anbieter\":\"copilot\",\"quelle\":\"halter-get-models\",\"stand\":\"nicht_geprueft\",\"grund\":\"antwort_ungueltig\",\"gemessen_ms\":{gemessen_ms},\"verworfen\":0,\"abgeschnitten\":false,\"modelle\":[]}}"
        )
    }

    /// The list of the target of the route (decision of the orchestrator, 29.11.2026): one route target reads its file, also
    /// one `nicht_geprueft`; never the old shared file. With two targets the one list `gemessen` within 24 h counts; none
    /// or two give "nicht geprueft".
    #[test]
    fn the_list_of_the_target_of_the_route() {
        const T: i64 = 1_000_000_000;
        const TAG: i64 = 86_400_000;
        let (ia, ib) = (
            "api.individual.githubcopilot.com",
            "api.business.githubcopilot.com",
        );
        // one target: its file, never the one of another name
        let h = heim("ziel-der-route");
        let einst = einstellungen::lesen(EINST.as_bytes()).expect("settings");
        let cloud = einst.route("cloud-beispiel").expect("route");
        assert_eq!(route_ziele(cloud), [ZIEL]);
        ablegen_bei(&h, "copilot", &liste_text("copilot", T, LUNA));
        assert_eq!(
            liste_fuer("copilot", cloud, &h, uid(), None, T),
            None,
            "the old file copilot-copilot.json is no list of the route"
        );
        ablegen_bei(&h, ia, &liste_text("copilot", T, LUNA));
        assert_eq!(
            liste_fuer("copilot", cloud, &h, uid(), None, T),
            None,
            "another target"
        );
        ablegen(&h, &ungeprueft(T));
        let l = liste_fuer("copilot", cloud, &h, uid(), None, T).expect("the one target");
        assert_eq!(
            (l.stand(), l.grund()),
            (Stand::NichtGeprueft, Some("antwort_ungueltig"))
        );
        let _ = std::fs::remove_dir_all(&h);
        // two bound targets, an unbound one and one host twice
        let zwei = EINST.replace(
            r#""netzziele": [{"host": "api.cloud.example", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": true, "pfade": [{"methode": "GET", "pfad": "/copilot_internal/*"}]}]"#,
            r#""netzziele": [{"host": "api.individual.githubcopilot.com", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": true, "pfade": [{"methode": "GET", "pfad": "/models"}]}, {"host": "telemetry.individual.githubcopilot.com", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": false, "pfade": [{"methode": "POST", "pfad": "/telemetry"}]}, {"host": "api.business.githubcopilot.com", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": true, "pfade": [{"methode": "GET", "pfad": "/models"}]}, {"host": "api.individual.githubcopilot.com", "port": 8443, "zugriff": "kopf-einsetzen", "schluessel": true, "pfade": [{"methode": "GET", "pfad": "/models"}]}]"#,
        );
        assert_ne!(zwei, EINST);
        let einst = einstellungen::lesen(zwei.as_bytes()).expect("settings");
        let route = einst.route("cloud-beispiel").expect("route");
        assert_eq!(route_ziele(route), [ia, ib]);
        let h = heim("zwei-ziele");
        let mit = |a: Option<String>, b: Option<String>, jetzt: i64| {
            for (z, t) in [(ia, a), (ib, b)] {
                let p = copilot_pfad(&h, z).expect("name");
                let _ = std::fs::remove_file(&p);
                if let Some(t) = t {
                    ablegen_bei(&h, z, &t);
                }
            }
            liste_fuer("copilot", route, &h, uid(), None, jetzt)
                .and_then(|l| l.eintrag("gpt-6-luna").map(|_| l.gemessen_ms()))
        };
        let g = |t: i64| Some(liste_text("copilot", t, LUNA));
        assert_eq!(mit(None, None, T), None, "no list");
        assert_eq!(
            mit(g(T), None, T),
            Some(Some(T)),
            "only the individual host"
        );
        assert_eq!(
            mit(None, g(T - 1), T),
            Some(Some(T - 1)),
            "only the business host"
        );
        assert_eq!(
            mit(g(T), Some(ungeprueft(T)), T),
            Some(Some(T)),
            "the business host answered 401"
        );
        assert_eq!(
            mit(g(T), g(T), T),
            None,
            "two measured lists: no unique target"
        );
        assert_eq!(
            mit(g(T - TAG - 1), g(T), T),
            Some(Some(T)),
            "a list older than 24 h does not count"
        );
        assert_eq!(
            mit(g(T - TAG), g(T), T),
            None,
            "a list of exactly 24 h counts"
        );
        assert_eq!(
            mit(g(T + 1), g(T), T),
            Some(Some(T)),
            "a list from the future does not count"
        );
        assert_eq!(
            mit(Some(ungeprueft(T)), Some(ungeprueft(T)), T),
            None,
            "none measured"
        );
        // a list of another provider at one of two targets does not count either
        let fremd = liste_text("copilot", T, LUNA)
            .replace("\"anbieter\":\"copilot\"", "\"anbieter\":\"anderer\"");
        assert_eq!(mit(Some(fremd), g(T), T), Some(Some(T)));
        // no bound target: no list
        let ohne = EINST.replace(r#""schluessel": true"#, r#""schluessel": false"#);
        let einst = einstellungen::lesen(ohne.as_bytes()).expect("settings");
        let route = einst.route("cloud-beispiel").expect("route");
        assert_eq!(route_ziele(route), Vec::<&str>::new());
        ablegen(&h, &liste_text("copilot", T, LUNA));
        assert_eq!(liste_fuer("copilot", route, &h, uid(), None, T), None);
        let _ = std::fs::remove_dir_all(&h);
    }

    /// The route `copilot` of the first-start profile of the package (`spec/einstellungen/erststart.json`, the template of
    /// `halter.json` in `postinst`): its targets of the holder are the four bound hosts; only the two model hosts get a list
    /// (only they have `GET /models`). The list of the individual host counts when the business host has none or one
    /// `nicht_geprueft`; two measured lists give "nicht geprueft".
    #[test]
    fn the_targets_of_the_route_copilot_of_the_package() {
        const T: i64 = 1_000_000_000;
        let (ia, ib) = (
            "api.individual.githubcopilot.com",
            "api.business.githubcopilot.com",
        );
        let profil = std::fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/einstellungen/erststart.json"),
        )
        .expect("profile");
        let einst = einstellungen::lesen(&profil).expect("settings");
        let route = einst.route("copilot").expect("route");
        assert_eq!(
            route_ziele(route),
            ["api.github.com", "api.githubcopilot.com", ia, ib]
        );
        let h = heim("paket");
        assert_eq!(
            liste_fuer("copilot", route, &h, uid(), None, T),
            None,
            "no list"
        );
        ablegen_bei(&h, ia, &liste_text("copilot", T, LUNA));
        let l = liste_fuer("copilot", route, &h, uid(), None, T).expect("individual");
        assert_eq!(l.gemessen_ms(), Some(T));
        ablegen_bei(&h, ib, &ungeprueft(T));
        assert!(
            liste_fuer("copilot", route, &h, uid(), None, T).is_some(),
            "business 401"
        );
        ablegen_bei(&h, ib, &liste_text("copilot", T, LUNA));
        assert_eq!(
            liste_fuer("copilot", route, &h, uid(), None, T),
            None,
            "both model hosts measured: no unique target"
        );
        let _ = std::fs::remove_dir_all(&h);
    }

    /// The route `copilot` of the first-start profile carries no fixed model (decision of the orchestrator, 29.11.2026): the
    /// choice of way (b) takes the first waehlbar entry of the list as the account allows it, never `auto`. With the fixed
    /// model `gpt-6-luna` of before, a list that blocks it chose nothing.
    #[test]
    fn the_route_copilot_of_the_package_has_no_fixed_model_and_takes_the_list() {
        const T: i64 = 1_000_000_000;
        let profil = std::fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/einstellungen/erststart.json"),
        )
        .expect("profile");
        let einst = einstellungen::lesen(&profil).expect("settings");
        let route = einst.route("copilot").expect("route");
        assert_eq!(route.modell(), None, "no fixed model at the route copilot");
        let gesperrt = r#"{"modell":"auto","verfuegbar":"ja","grund":null,"efforts":["none","low"]},
            {"modell":"gpt-6-luna","verfuegbar":"nein","grund":"policy_disabled","efforts":["none","low"]},
            {"modell":"gpt-4.1","verfuegbar":"ja","grund":null,"efforts":null}"#;
        let l = lesen(liste_text("copilot", T, gesperrt).as_bytes()).expect("list");
        assert_eq!(
            wahl_der_werkbank(Some(&l), "copilot", route.modell(), Some("none"), T),
            Some("gpt-4.1"),
            "the first waehlbar entry, not auto and not the blocked gpt-6-luna"
        );
        assert_eq!(
            wahl_der_werkbank(Some(&l), "copilot", Some("gpt-6-luna"), Some("none"), T),
            None,
            "counter check: the fixed model of before chooses nothing with this account"
        );
    }

    #[test]
    fn the_rules_of_folder_and_file_on_the_raw_fields() {
        let u = 1000;
        assert!(ordner_gilt(0o040_700, u, u));
        assert!(!ordner_gilt(0o040_700, u, u + 1));
        assert!(!ordner_gilt(0o040_750, u, u));
        assert!(!ordner_gilt(0o041_700, u, u));
        assert!(
            !ordner_gilt(0o100_700, u, u),
            "a file with 0700 is no folder"
        );
        assert!(datei_gilt(0o100_600, u, u));
        assert!(!datei_gilt(0o100_600, u + 1, u));
        assert!(!datei_gilt(0o100_640, u, u));
        assert!(!datei_gilt(0o104_600, u, u));
        assert!(!datei_gilt(0o010_600, u, u), "a FIFO with 0600 is no file");
        assert!(
            !datei_gilt(0o040_600, u, u),
            "a folder with 0600 is no file"
        );
    }

    #[test]
    fn a_list_of_another_provider_in_the_place_of_copilot_is_not_checked() {
        let h = heim("anbieter");
        ablegen(
            &h,
            &liste_text("copilot", 5, LUNA)
                .replace("\"anbieter\":\"copilot\"", "\"anbieter\":\"anderer\""),
        );
        assert_eq!(copilot_lesen(&h, ZIEL, uid()), None);
        let _ = std::fs::remove_dir_all(&h);
    }

    /// Settings of version 2 with a local route at a closed port (1) and a cloud route.
    const EINST: &str = r#"{"fassung": 2, "klassen": ["oeffentlich", "intern", "kundendaten"], "vorgabestufe": "kundendaten", "routen": [{"schluessel": "cloud-beispiel", "art": "cloud", "klasse": "intern", "netzziele": [{"host": "api.cloud.example", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": true, "pfade": [{"methode": "GET", "pfad": "/copilot_internal/*"}]}]}, {"schluessel": "lokal-beispiel", "art": "lokal", "klasse": "kundendaten", "ziel": "http://127.0.0.1:1/v1", "modell": "qwen3:8b", "netzziele": []}], "kunden": [{"schluessel": "k-beispiel", "erlaubt": ["lokal-beispiel"], "verboten": []}], "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []}}"#;
}

/// The place and the pure rules of the list under Windows (holder contract, section 2.2a, "Rechte der Modellliste"; decision of the
/// orchestrator, 01.12.2026), on every system: the paths, the form of the SID, the check of the bytes, the rule over the targets and
/// the service SID of the holder. The system calls are tests of the Windows VM (`winsys`, `tests_fremd`).
mod windows_ort {
    use super::*;
    use crate::datei::{
        DATEI_MAX, HALTER_DIENST, ORDNER_WINDOWS, liste_aus, sid_gilt, windows_datei,
        windows_ebene, windows_ordner,
    };

    const PD: &str = r"C:\ProgramData";
    const SID: &str = "S-1-5-21-1000-1000-1000-1001";

    /// The folder and the file of the account, the levels in their order, and the name rule of the target as under Unix.
    #[test]
    fn the_path_is_the_one_of_the_holder_under_windows() {
        assert_eq!(ORDNER_WINDOWS, ["agent-workbench", "halter", "modellwahl"]);
        let o = windows_ordner(PD, SID).expect("folder");
        assert_eq!(
            o,
            r"C:\ProgramData\agent-workbench\halter\modellwahl\S-1-5-21-1000-1000-1000-1001"
        );
        assert_eq!(
            windows_datei(&o, "api.individual.githubcopilot.com").as_deref(),
            Some(
                r"C:\ProgramData\agent-workbench\halter\modellwahl\S-1-5-21-1000-1000-1000-1001\copilot-api.individual.githubcopilot.com.json"
            )
        );
        assert_eq!(
            windows_ordner(r"D:\Daten", "S-1-12-1-1-2-3-4").as_deref(),
            Some(r"D:\Daten\agent-workbench\halter\modellwahl\S-1-12-1-1-2-3-4")
        );
        for schlecht in ["", "..", "x.zuletzt", "A", "a\\b", "a/b", "a:b", ".a"] {
            assert_eq!(windows_datei(&o, schlecht), None, "{schlecht:?}");
        }
        // the level checked before the folder lies above it
        let ebene = windows_ebene(PD).expect("level");
        assert_eq!(ebene, r"C:\ProgramData\agent-workbench");
        assert!(o.starts_with(&format!("{ebene}\\")));
        assert_eq!(windows_ebene(""), None);
        assert_eq!(windows_ebene(r"C:\ProgramData\"), None);
        // an empty folder of the system or one with a closing backslash gives no path
        assert_eq!(windows_ordner("", SID), None);
        assert_eq!(windows_ordner(r"C:\ProgramData\", SID), None);
        assert_eq!(windows_ordner(r"C:\", SID), None);
    }

    /// The SID of the folder has the form of a person of `konten`: no service, no app container, no other form, no separator.
    #[test]
    fn only_the_sid_of_a_person_names_a_folder() {
        for gut in [
            SID,
            "S-1-12-1-1-2-3-4",
            "S-1-5-21-0-0-0-0",
            "S-1-5-21-4294967295-4294967295-4294967295-4294967295",
        ] {
            assert!(sid_gilt(gut), "{gut}");
            assert!(windows_ordner(PD, gut).is_some(), "{gut}");
        }
        for schlecht in [
            "",
            "S-1-5-18",
            "S-1-5-80-1-2-3-4-5",
            "S-1-15-2-1-2-3-4-5-6-7",
            "S-1-5-21-1-2-3",
            "S-1-5-21-1-2-3-4-5",
            "S-1-5-21-1-2-3-01",
            "S-1-5-21-1-2-3-4294967296",
            "S-1-5-21-1-2-3-12345678901",
            "S-1-5-21-1-2-3-",
            "S-1-5-21-1-2-3-x",
            "S-1-5-21-1-2-3-+4",
            "s-1-5-21-1-2-3-4",
            r"S-1-5-21-1-2-3-4\..\x",
            "S-1-5-21-1-2-3-4:strom",
        ] {
            assert!(!sid_gilt(schlecht), "{schlecht}");
            assert_eq!(windows_ordner(PD, schlecht), None, "{schlecht}");
        }
    }

    /// The bytes count only as a valid list of copilot of the provider copilot; the size limit is the one of Unix.
    #[test]
    fn the_bytes_count_only_as_a_list_of_copilot() {
        assert_eq!(DATEI_MAX, 262_144);
        let l = liste_aus(liste_text("copilot", 5, LUNA).as_bytes()).expect("list");
        assert_eq!(l.harness(), "copilot");
        assert_eq!(liste_aus(liste_text("pi", 5, LUNA).as_bytes()), None);
        let anderer = liste_text("copilot", 5, LUNA)
            .replace("\"anbieter\":\"copilot\"", "\"anbieter\":\"anderer\"");
        assert_eq!(liste_aus(anderer.as_bytes()), None);
        assert_eq!(liste_aus(b""), None);
        assert_eq!(liste_aus(b"{}"), None);
    }

    /// The rule over the targets of a route (the same as under Unix): one target its list (also one `nicht_geprueft`); with more
    /// the one list `gemessen` within 24 h; none, two, an old one or one from the future give `None`.
    #[test]
    fn the_rule_over_the_targets() {
        const T: i64 = 1_000_000_000;
        const TAG: i64 = 86_400_000;
        let gut = gueltige("copilot", T, LUNA);
        let alt = gueltige("copilot", T - TAG - 1, LUNA);
        let ungeprueft = liste_aus(
            liste_text("copilot", T, "")
                .replace(
                    "\"stand\":\"gemessen\",\"grund\":null",
                    "\"stand\":\"nicht_geprueft\",\"grund\":\"antwort_ungueltig\"",
                )
                .as_bytes(),
        )
        .expect("list nicht_geprueft");
        let lies = |a: Option<&Liste>, b: Option<&Liste>| {
            let (a, b) = (a.cloned(), b.cloned());
            move |z: &str| match z {
                "a" => a.clone(),
                "b" => b.clone(),
                _ => None,
            }
        };
        assert_eq!(aus_zielen(&[], T, lies(Some(&gut), None)), None);
        assert_eq!(
            aus_zielen(&["a"], T, lies(Some(&gut), None)),
            Some(gut.clone())
        );
        assert_eq!(
            aus_zielen(&["a"], T, lies(Some(&ungeprueft), None)),
            Some(ungeprueft.clone()),
            "one target takes its list also nicht_geprueft"
        );
        assert_eq!(aus_zielen(&["a"], T, lies(None, Some(&gut))), None);
        assert_eq!(
            aus_zielen(&["a", "b"], T, lies(Some(&ungeprueft), Some(&gut))),
            Some(gut.clone())
        );
        assert_eq!(
            aus_zielen(&["a", "b"], T, lies(Some(&gut), Some(&gut))),
            None
        );
        assert_eq!(aus_zielen(&["a", "b"], T, lies(None, None)), None);
        assert_eq!(aus_zielen(&["a", "b"], T, lies(Some(&alt), None)), None);
        assert_eq!(aus_zielen(&["a", "b"], T - 1, lies(Some(&gut), None)), None);
        assert_eq!(
            aus_zielen(&["a", "b"], T + TAG, lies(Some(&gut), None)),
            Some(gut.clone())
        );
    }

    /// The owner of every list under Windows is the service SID of `NT SERVICE\wb-halter`, computed from the name; the value is the
    /// one of the holder contract and its cases.
    #[test]
    fn the_owner_is_the_service_sid_of_the_holder() {
        assert_eq!(HALTER_DIENST, "wb-halter");
        let sid = peerkanal::Sid::dienst(HALTER_DIENST).expect("service SID");
        assert_eq!(
            sid.als_str(),
            "S-1-5-80-286258773-1510758352-1102737213-2997315986-225928801"
        );
    }
}

mod messung {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;

    use super::*;
    use crate::lokal::messen_an;

    /// A stand-in of the local server: answers each request by its path from `antworten` (`None`: closes without an
    /// answer) and sends the head of each request back.
    pub(super) fn attrappe(
        antworten: Vec<(&'static str, Option<String>)>,
    ) -> (u16, mpsc::Receiver<String>) {
        let hoerer = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = hoerer.local_addr().expect("addr").port();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for strom in hoerer.incoming().take(antworten.len()) {
                let Ok(mut s) = strom else { return };
                let mut kopf = Vec::new();
                let mut b = [0_u8; 1];
                while !kopf.ends_with(b"\r\n\r\n") && s.read(&mut b).unwrap_or(0) == 1 {
                    kopf.push(b[0]);
                }
                let kopf = String::from_utf8_lossy(&kopf).into_owned();
                let pfad = kopf.split(' ').nth(1).unwrap_or("").to_owned();
                let _ = tx.send(kopf);
                if let Some((_, Some(a))) = antworten.iter().find(|(p, _)| *p == pfad) {
                    let _ = s.write_all(a.as_bytes());
                }
            }
        });
        (port, rx)
    }

    pub(super) fn json_antwort(status: &str, koerper: &str) -> String {
        format!(
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{koerper}",
            koerper.len()
        )
    }

    pub(super) const V1: &str = r#"{"object":"list","data":[{"id":"qwen3:8b","object":"model"},{"id":"granite4:micro","object":"model"},{"id":"embeddinggemma:latest","object":"model"}]}"#;
    pub(super) const TAGS: &str = r#"{"models":[{"name":"qwen3:8b","capabilities":["completion","tools","thinking"]},{"name":"granite4:micro","capabilities":["completion","tools"]},{"name":"embeddinggemma:latest","capabilities":["embedding"]}]}"#;

    #[test]
    fn names_from_v1_and_capabilities_from_the_tags() {
        let (port, rx) = attrappe(vec![
            ("/v1/models", Some(json_antwort("200 OK", V1))),
            ("/api/tags", Some(json_antwort("200 OK", TAGS))),
        ]);
        let l = messen_an(Lokal::Pi, false, "127.0.0.1", port, "/v1", None, 0, 42);
        assert_eq!(
            (l.stand(), l.quelle(), l.gemessen_ms()),
            (Stand::Gemessen, "lokal-api-tags", Some(42))
        );
        let q = l.eintrag("qwen3:8b").expect("entry");
        assert!(q.denkt());
        assert_eq!(
            q.efforts(),
            Some(&["off", "minimal", "low", "medium", "high"][..])
        );
        assert!(!l.eintrag("granite4:micro").expect("entry").denkt());
        assert_eq!(
            l.eintrag("embeddinggemma:latest").map(Eintrag::grund),
            Some(Some("kein_chat"))
        );
        // two plain GETs without a key, in this order
        let koepfe: Vec<String> = rx.iter().take(2).collect();
        assert!(
            koepfe[0].starts_with("GET /v1/models HTTP/1.1\r\n"),
            "{}",
            koepfe[0]
        );
        assert!(
            koepfe[1].starts_with("GET /api/tags HTTP/1.1\r\n"),
            "{}",
            koepfe[1]
        );
        for k in &koepfe {
            let klein = k.to_ascii_lowercase();
            assert!(
                !klein.contains("authorization")
                    && !klein.contains("cookie")
                    && !klein.contains("key"),
                "{k}"
            );
            assert!(
                klein.contains(&format!("host: 127.0.0.1:{port}\r\n")),
                "{k}"
            );
        }
        // opencode: the three levels with thinking, none without
        let (port, _rx) = attrappe(vec![
            ("/v1/models", Some(json_antwort("200 OK", V1))),
            ("/api/tags", Some(json_antwort("200 OK", TAGS))),
        ]);
        let l = messen_an(
            Lokal::Opencode,
            false,
            "127.0.0.1",
            port,
            "/v1",
            None,
            0,
            42,
        );
        assert_eq!(
            l.eintrag("qwen3:8b").and_then(Eintrag::efforts),
            Some(&["low", "medium", "high"][..])
        );
        assert_eq!(
            l.eintrag("granite4:micro").and_then(Eintrag::efforts),
            Some(&[][..])
        );
    }

    #[test]
    fn without_tags_the_names_stay_and_efforts_are_not_checked() {
        let (port, _rx) = attrappe(vec![
            ("/v1/models", Some(json_antwort("200 OK", V1))),
            ("/api/tags", Some(json_antwort("404 Not Found", "{}"))),
        ]);
        let l = messen_an(Lokal::Pi, false, "127.0.0.1", port, "/v1", None, 0, 1);
        assert_eq!(
            (l.stand(), l.quelle(), l.modelle().len()),
            (Stand::Gemessen, "lokal-v1-models", 3)
        );
        assert_eq!(l.eintrag("qwen3:8b").and_then(Eintrag::efforts), None);
        assert!(!l.eintrag("qwen3:8b").expect("entry").denkt());
        // the tags close without an answer
        let (port, _rx) = attrappe(vec![
            ("/v1/models", Some(json_antwort("200 OK", V1))),
            ("/api/tags", None),
        ]);
        let l = messen_an(Lokal::Pi, false, "127.0.0.1", port, "/v1", None, 0, 1);
        assert_eq!(
            (l.stand(), l.quelle()),
            (Stand::Gemessen, "lokal-v1-models")
        );
    }

    #[test]
    fn a_broken_or_missing_server_is_not_checked() {
        for (antwort, grund) in [
            (Some(json_antwort("500 Internal Server Error", V1)), "antwort_ungueltig"),
            // without a key file the first answer is the last one: 401 and 403 are `nicht_berechtigt`
            (Some(json_antwort("401 Unauthorized", "{}")), "nicht_berechtigt"),
            (Some(json_antwort("403 Forbidden", V1)), "nicht_berechtigt"),
            (Some(json_antwort("200 OK", "{\"data\":{}}")), "antwort_ungueltig"),
            (Some(json_antwort("200 OK", "[1]")), "antwort_ungueltig"),
            (Some("HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\n{\"da".to_owned()), "antwort_ungueltig"),
            (Some("HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/\r\nContent-Length: 0\r\n\r\n".to_owned()), "antwort_ungueltig"),
            (Some("kein http\r\n\r\n".to_owned()), "quelle_nicht_erreichbar"),
            (None, "quelle_nicht_erreichbar"),
        ] {
            let (port, rx) = attrappe(vec![("/v1/models", antwort)]);
            let l = messen_an(Lokal::Pi, false, "127.0.0.1", port, "/v1", None, 0, 7);
            assert_eq!((l.stand(), l.grund(), l.gemessen_ms(), l.modelle().len()), (Stand::NichtGeprueft, Some(grund), Some(7), 0), "{grund}");
            // no second call after a failed first one
            assert_eq!(rx.iter().count(), 1);
            assert_eq!(lage(Some(&l), "pi", Some("qwen3:8b"), None, 7), Lage::NichtGeprueft);
        }
        // TLS against a server without TLS: the handshake waits for an answer that never comes and ends at the limit of
        // the call; a watcher of 5 s makes a reader without a limit red, not hang
        let (port, _rx) = attrappe(vec![("/v1/models", Some(json_antwort("200 OK", V1)))]);
        let (tx, ergebnis) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(messen_an(
                Lokal::Pi,
                true,
                "127.0.0.1",
                port,
                "/v1",
                None,
                0,
                7,
            ));
        });
        let l = ergebnis
            .recv_timeout(std::time::Duration::from_secs(5))
            .expect("the reader ends within its limit");
        assert_eq!(
            (l.stand(), l.grund()),
            (Stand::NichtGeprueft, Some("quelle_nicht_erreichbar"))
        );
    }

    #[test]
    fn the_mapping_counts_drops_and_cuts_at_200() {
        let mut daten: Vec<String> = (0..202).map(|i| format!("{{\"id\":\"m{i}\"}}")).collect();
        daten.insert(0, "{\"id\":\"m0\"}".to_owned());
        daten.insert(1, "{\"id\":\"my-token\"}".to_owned());
        daten.insert(2, "{\"id\":1}".to_owned());
        daten.insert(3, "\"m9\"".to_owned());
        let koerper =
            einstellungen::json::lesen(format!("{{\"data\":[{}]}}", daten.join(",")).as_bytes())
                .expect("json");
        let l = lokal::liste(
            Lokal::Pi,
            &Abruf::Antwort {
                status: 200,
                koerper: Some(koerper),
            },
            None,
            3,
        );
        assert_eq!(
            (l.modelle().len(), l.verworfen(), l.abgeschnitten()),
            (200, 4, true)
        );
        assert_eq!(l.modelle()[0].modell(), "m0");
        // the last entry of a name in the tags counts
        let v1 = einstellungen::json::lesen(br#"{"data":[{"id":"q"}]}"#).expect("json");
        let tags = einstellungen::json::lesen(
            br#"{"models":[{"name":"q","capabilities":["embedding"]},{"name":"q","capabilities":["completion"]},{"name":"x"},"y"]}"#,
        )
        .expect("json");
        let l = lokal::liste(
            Lokal::Pi,
            &Abruf::Antwort {
                status: 200,
                koerper: Some(v1),
            },
            Some(&Abruf::Antwort {
                status: 200,
                koerper: Some(tags),
            }),
            3,
        );
        assert_eq!(
            l.eintrag("q").map(Eintrag::verfuegbar),
            Some(Verfuegbar::Ja)
        );
        assert_eq!(Lokal::aus("copilot"), None);
        assert_eq!(
            (Lokal::Pi.name(), Lokal::Opencode.name()),
            ("pi", "opencode")
        );
    }
}

/// The key of the route at a server that asks for it (decision of the orchestrator, 29.11.2026). Only a marker value, never a
/// real key.
/// The stand-in of a local server that wants a key, for the tests of the measurement with the key file on every system.
mod standin {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;

    use super::messung::{TAGS, V1, json_antwort};

    /// The marker value of the key in every test.
    pub(super) const MARKE: &str = "MARKE7q2x9w4";

    /// Whether a head of a request carries the key `k` in the form of the model path.
    pub(super) fn traegt(kopf: &str, k: &str) -> bool {
        kopf.to_ascii_lowercase().contains(&format!(
            "authorization: bearer {}\r\n",
            k.to_ascii_lowercase()
        ))
    }

    /// A stand-in of a local server that wants the key `will`: each request gets the answer of its path, `mit` for a
    /// request with that key, `ohne` for any other (`None`: closes without an answer). Sends the head of each request
    /// back before it answers, so all heads are there when the measurement returns.
    pub(super) fn schloss(
        will: &'static str,
        antworten: Vec<(&'static str, Option<String>, Option<String>)>,
    ) -> (u16, mpsc::Receiver<String>) {
        schloss_an("127.0.0.1", will, antworten)
    }

    /// [`schloss`] on the address `ip` of the loopback.
    pub(super) fn schloss_an(
        ip: &str,
        will: &'static str,
        antworten: Vec<(&'static str, Option<String>, Option<String>)>,
    ) -> (u16, mpsc::Receiver<String>) {
        let hoerer = TcpListener::bind((ip, 0)).expect("bind");
        let port = hoerer.local_addr().expect("addr").port();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for strom in hoerer.incoming().take(8) {
                let Ok(mut s) = strom else { return };
                let mut kopf = Vec::new();
                let mut b = [0_u8; 1];
                while !kopf.ends_with(b"\r\n\r\n") && s.read(&mut b).unwrap_or(0) == 1 {
                    kopf.push(b[0]);
                }
                let kopf = String::from_utf8_lossy(&kopf).into_owned();
                let pfad = kopf.split(' ').nth(1).unwrap_or("").to_owned();
                let mit = traegt(&kopf, will);
                let _ = tx.send(kopf);
                let antwort = antworten
                    .iter()
                    .find(|(p, _, _)| *p == pfad)
                    .and_then(|(_, m, o)| if mit { m.clone() } else { o.clone() });
                if let Some(a) = antwort {
                    let _ = s.write_all(a.as_bytes());
                }
            }
        });
        (port, rx)
    }

    pub(super) fn verweigert() -> String {
        json_antwort("401 Unauthorized", r#"{"error":"unauthorized"}"#)
    }

    /// A server that wants `MARKE` for `GET /v1/models`; the tags are open.
    pub(super) fn gewoehnlich() -> (u16, mpsc::Receiver<String>) {
        gewoehnlich_an("127.0.0.1")
    }

    /// [`gewoehnlich`] on the address `ip` of the loopback.
    pub(super) fn gewoehnlich_an(ip: &str) -> (u16, mpsc::Receiver<String>) {
        schloss_an(
            ip,
            MARKE,
            vec![
                (
                    "/v1/models",
                    Some(json_antwort("200 OK", V1)),
                    Some(verweigert()),
                ),
                (
                    "/api/tags",
                    Some(json_antwort("200 OK", TAGS)),
                    Some(json_antwort("200 OK", TAGS)),
                ),
            ],
        )
    }
}

/// The measurement with a reader of the key that is given in, so the order of the calls and the fail-closed rule hold on
/// every system whatever the reader is (the reader of Unix and the one of Windows are tested apart).
mod messung_mit_leser {
    use std::cell::Cell;
    use std::net::ToSocketAddrs;

    use super::messung::{V1, json_antwort};
    use super::standin::{MARKE, gewoehnlich, gewoehnlich_an, schloss, traegt};
    use super::*;
    use crate::lokal::messen_mit;
    use crate::schluessel::Geheim;

    fn geheim(k: &str) -> Geheim {
        let mut g = Geheim::mit_kapazitaet(k.len());
        g.anhaengen(k.as_bytes());
        g
    }

    fn messen(host: &str, port: u16, leser: impl FnOnce() -> Option<Geheim>) -> Liste {
        messen_mit(Lokal::Pi, false, host, port, "/v1", leser, 9)
    }

    #[test]
    fn the_reader_is_asked_once_after_a_401_and_its_key_goes_in_the_second_call_only() {
        let (port, rx) = gewoehnlich();
        let gefragt = Cell::new(0);
        let l = messen("127.0.0.1", port, || {
            gefragt.set(gefragt.get() + 1);
            Some(geheim(MARKE))
        });
        assert_eq!(
            (l.stand(), l.quelle(), l.gemessen_ms()),
            (Stand::Gemessen, "lokal-api-tags", Some(9))
        );
        assert_eq!(gefragt.get(), 1);
        let koepfe: Vec<String> = rx.try_iter().collect();
        assert_eq!(
            koepfe.iter().map(|k| traegt(k, MARKE)).collect::<Vec<_>>(),
            [false, true, false]
        );
    }

    #[test]
    fn a_reader_without_a_key_leaves_the_list_nicht_geprueft_after_one_call() {
        let (port, rx) = gewoehnlich();
        let l = messen("127.0.0.1", port, || None);
        assert_eq!(
            (l.stand(), l.grund()),
            (Stand::NichtGeprueft, Some("nicht_berechtigt"))
        );
        let koepfe: Vec<String> = rx.try_iter().collect();
        assert_eq!(koepfe.len(), 1, "{koepfe:?}");
        assert!(!koepfe[0].to_ascii_lowercase().contains("authorization"));
    }

    #[test]
    fn the_reader_is_not_asked_without_a_demand_for_the_key_or_where_it_may_not_go() {
        // a server that needs no key: no call of the reader
        let (port, _rx) = schloss(
            MARKE,
            vec![(
                "/v1/models",
                Some(json_antwort("200 OK", V1)),
                Some(json_antwort("200 OK", V1)),
            )],
        );
        let gefragt = Cell::new(false);
        let l = messen("127.0.0.1", port, || {
            gefragt.set(true);
            None
        });
        assert_eq!(l.stand(), Stand::Gemessen);
        assert!(!gefragt.get(), "no demand, no read");
        // a name over http: the key never goes there, so the file is not read either. The server listens on the first
        // address of the name, the one the measurement tries first: under Windows `localhost` is `::1` first, and a
        // refused try there takes about 2 s, the whole time of the measurement, so `127.0.0.1` would never be tried
        let erste = ("localhost", 0)
            .to_socket_addrs()
            .expect("localhost resolves")
            .next()
            .expect("localhost has an address")
            .ip()
            .to_string();
        let (port, rx) = gewoehnlich_an(&erste);
        let l = messen("localhost", port, || {
            gefragt.set(true);
            Some(geheim(MARKE))
        });
        assert_eq!(l.stand(), Stand::NichtGeprueft);
        assert!(!gefragt.get(), "no place for the key, no read");
        assert_eq!(rx.try_iter().count(), 1);
    }
}

/// The key file of a local route under Windows with the real checks of the model path (`winsys::eigen_oeffnen`,
/// `winsys::nicht_umgelenkt`). They need the system and run in the VM only, in the account of a person without elevated
/// rights (a file of an elevated account belongs to the group of administrators, which the rule refuses as another owner),
/// with a temporary folder in its long form (a short name on the way is a redirection to the rule).
#[cfg(windows)]
mod mit_schluessel_windows {
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use super::standin::{MARKE, gewoehnlich, traegt};
    use super::*;
    use crate::lokal::messen_an;
    use crate::schluessel::lesen;

    /// A folder of its own for the key files of one test.
    fn ordner(name: &str) -> PathBuf {
        let o = std::env::temp_dir().join(format!(
            "modellwahl-schluessel-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&o);
        std::fs::create_dir_all(&o).expect("folder");
        o
    }

    fn icacls(pfad: &Path, rest: &[&str]) {
        let aus = Command::new("icacls")
            .arg(pfad)
            .args(rest)
            .output()
            .expect("icacls");
        assert!(
            aus.status.success(),
            "icacls {rest:?}: {}",
            String::from_utf8_lossy(&aus.stdout)
        );
    }

    /// A file of the own user with `inhalt` and a protected list that allows only the own user (read, write) and `SYSTEM`.
    fn eigene(o: &Path, name: &str, inhalt: &str) -> PathBuf {
        let p = o.join(name);
        std::fs::write(&p, inhalt).expect("write");
        let eigen = format!("*{}:(R,W)", winsys::eigene_sid().expect("own sid").text());
        icacls(&p, &["/inheritance:r"]);
        icacls(&p, &["/grant:r", &eigen]);
        icacls(&p, &["/grant:r", "*S-1-5-18:(F)"]);
        p
    }

    fn messen(port: u16, schluessel: &Path) -> Liste {
        messen_an(
            Lokal::Pi,
            false,
            "127.0.0.1",
            port,
            "/v1",
            Some(schluessel),
            0,
            9,
        )
    }

    #[test]
    fn an_own_protected_file_gives_the_key_and_the_measurement_sends_it_once() {
        let o = ordner("vorhanden");
        let p = eigene(&o, "lokal", &format!("{MARKE}\n"));
        assert_eq!(
            lesen(&p, 0).as_ref().map(schluessel::Geheim::bytes),
            Some(MARKE.as_bytes())
        );
        let (port, rx) = gewoehnlich();
        let l = messen(port, &p);
        assert_eq!(
            (l.stand(), l.quelle(), l.gemessen_ms()),
            (Stand::Gemessen, "lokal-api-tags", Some(9))
        );
        let koepfe: Vec<String> = rx.try_iter().collect();
        assert_eq!(
            koepfe.iter().map(|k| traegt(k, MARKE)).collect::<Vec<_>>(),
            [false, true, false]
        );
        let _ = std::fs::remove_dir_all(&o);
    }

    #[test]
    fn every_fault_of_the_rule_is_none_and_the_server_never_gets_the_key() {
        let o = ordner("fehler");
        // a protected list that also allows everyone
        let offen = eigene(&o, "offen", MARKE);
        icacls(&offen, &["/grant", "*S-1-1-0:R"]);
        // a list that inherits from the folder
        let geerbt = o.join("geerbt");
        std::fs::write(&geerbt, MARKE).expect("write");
        // a file of another owner: the hosts file belongs to the system
        let fremd = PathBuf::from(std::env::var_os("SystemRoot").expect("SystemRoot"))
            .join(r"System32\drivers\etc\hosts");
        // a junction on the way to a good file
        let gut = eigene(&o, "gut", MARKE);
        let verweis = std::env::temp_dir().join(format!(
            "modellwahl-schluessel-{}-verweis",
            std::process::id()
        ));
        let _ = std::fs::remove_dir(&verweis);
        let aus = Command::new("cmd")
            .arg("/c")
            .arg("mklink")
            .arg("/J")
            .arg(&verweis)
            .arg(&o)
            .output()
            .expect("mklink");
        assert!(
            aus.status.success(),
            "{}",
            String::from_utf8_lossy(&aus.stdout)
        );
        let faelle: Vec<(&str, PathBuf)> = vec![
            ("missing file", o.join("fehlt")),
            ("a folder", o.clone()),
            ("an open list", offen),
            ("an inherited list", geerbt),
            ("another owner", fremd),
            ("a junction on the way", verweis.join("gut")),
            ("empty", eigene(&o, "leer", "")),
            ("two lines", eigene(&o, "zwei", &format!("{MARKE}\nx\n"))),
            ("a space", eigene(&o, "leerzeichen", "MARKE 7q2x")),
            ("too long", eigene(&o, "lang", &"a".repeat(4097))),
        ];
        for (fall, pfad) in &faelle {
            assert!(lesen(pfad, 0).is_none(), "{fall}");
            let (port, rx) = gewoehnlich();
            let l = messen(port, pfad);
            assert_eq!(
                (l.stand(), l.grund()),
                (Stand::NichtGeprueft, Some("nicht_berechtigt")),
                "{fall}"
            );
            let koepfe: Vec<String> = rx.try_iter().collect();
            assert_eq!(koepfe.len(), 1, "{fall}: {koepfe:?}");
            assert!(
                !koepfe[0].to_ascii_lowercase().contains("authorization"),
                "{fall}"
            );
        }
        // the control: the file behind the junction is good when it is opened without it
        assert!(lesen(&gut, 0).is_some());
        std::fs::remove_dir(&verweis).expect("remove the junction");
        let _ = std::fs::remove_dir_all(&o);
    }
}

#[cfg(unix)]
mod mit_schluessel {
    use std::net::TcpListener;
    use std::os::unix::fs::{PermissionsExt, symlink};

    use super::messung::{TAGS, V1, json_antwort};
    use super::standin::{MARKE, gewoehnlich, schloss, traegt, verweigert};
    use super::*;
    use crate::lokal::messen_an;

    fn uid() -> u32 {
        rustix::process::geteuid().as_raw()
    }

    /// A folder of its own for the key files of one test.
    fn ordner(name: &str) -> PathBuf {
        let o = std::env::temp_dir().join(format!(
            "modellwahl-schluessel-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&o);
        std::fs::create_dir_all(&o).expect("folder");
        o
    }

    /// A key file with `inhalt` and `modus`.
    fn datei(o: &Path, name: &str, inhalt: &str, modus: u32) -> PathBuf {
        let p = o.join(name);
        std::fs::write(&p, inhalt).expect("write");
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(modus)).expect("mode");
        p
    }

    /// The marker is in no list: not in its debug text and not in a name.
    fn ohne_marke(l: &Liste) {
        let text = format!("{l:?}");
        assert!(!text.contains(MARKE), "{text}");
        assert!(l.modelle().iter().all(|e| !e.modell().contains(MARKE)));
    }

    fn messen(port: u16, schluessel: Option<&Path>) -> Liste {
        messen_an(
            Lokal::Pi,
            false,
            "127.0.0.1",
            port,
            "/v1",
            schluessel,
            uid(),
            9,
        )
    }

    #[test]
    fn a_server_that_wants_the_key_gets_it_exactly_once() {
        let o = ordner("einmal");
        let k = datei(&o, "lokal", &format!("{MARKE}\n"), 0o600);
        let (port, rx) = gewoehnlich();
        let l = messen(port, Some(&k));
        assert_eq!(
            (l.stand(), l.quelle(), l.gemessen_ms()),
            (Stand::Gemessen, "lokal-api-tags", Some(9))
        );
        assert!(l.eintrag("qwen3:8b").is_some_and(Eintrag::denkt));
        ohne_marke(&l);
        let koepfe: Vec<String> = rx.try_iter().collect();
        assert_eq!(koepfe.len(), 3, "{koepfe:?}");
        assert!(koepfe[0].starts_with("GET /v1/models HTTP/1.1\r\n"));
        assert!(koepfe[1].starts_with("GET /v1/models HTTP/1.1\r\n"));
        assert!(koepfe[2].starts_with("GET /api/tags HTTP/1.1\r\n"));
        // the key only in the second call, exactly the head of the model path, and never to the tags
        assert_eq!(
            koepfe.iter().map(|k| traegt(k, MARKE)).collect::<Vec<_>>(),
            [false, true, false]
        );
        assert_eq!(koepfe.iter().filter(|k| k.contains(MARKE)).count(), 1);
        assert!(koepfe[1].contains(&format!(
            "\r\nAuthorization: Bearer {MARKE}\r\nConnection: close\r\n\r\n"
        )));
        // 403 asks for the key as well; a key file without a line feed counts
        let k2 = datei(&o, "ohne-lf", MARKE, 0o600);
        let (port, rx) = schloss(
            MARKE,
            vec![(
                "/v1/models",
                Some(json_antwort("200 OK", V1)),
                Some(json_antwort("403 Forbidden", "{}")),
            )],
        );
        let l = messen(port, Some(&k2));
        assert_eq!(
            (l.stand(), l.quelle()),
            (Stand::Gemessen, "lokal-v1-models")
        );
        assert_eq!(rx.try_iter().filter(|k| traegt(k, MARKE)).count(), 1);
        // a server that needs no key never sees it
        let (port, rx) = schloss(
            MARKE,
            vec![(
                "/v1/models",
                Some(json_antwort("200 OK", V1)),
                Some(json_antwort("200 OK", V1)),
            )],
        );
        assert_eq!(messen(port, Some(&k)).stand(), Stand::Gemessen);
        let koepfe: Vec<String> = rx.try_iter().collect();
        assert!(!koepfe.is_empty() && koepfe.iter().all(|k| !k.contains(MARKE)));
        let _ = std::fs::remove_dir_all(&o);
    }

    #[test]
    fn without_a_valid_key_it_stays_nicht_geprueft() {
        let o = ordner("ungueltig");
        let gut = datei(&o, "gut", &format!("{MARKE}\n"), 0o600);
        let link = o.join("verweis");
        symlink(&gut, &link).expect("link");
        let faelle: Vec<(&str, Option<PathBuf>)> = vec![
            ("no key file of the route", None),
            ("missing file", Some(o.join("fehlt"))),
            ("mode 0644", Some(datei(&o, "offen", MARKE, 0o644))),
            ("mode 0400", Some(datei(&o, "nur-lesen", MARKE, 0o400))),
            ("a link", Some(link)),
            ("a folder", Some(o.clone())),
            (
                "two lines",
                Some(datei(&o, "zwei", &format!("{MARKE}\nx\n"), 0o600)),
            ),
            ("empty", Some(datei(&o, "leer", "", 0o600))),
            (
                "a space",
                Some(datei(&o, "leerzeichen", "MARKE 7q2x", 0o600)),
            ),
            (
                "too long",
                Some(datei(&o, "lang", &"a".repeat(4097), 0o600)),
            ),
        ];
        for (fall, pfad) in faelle {
            let (port, rx) = gewoehnlich();
            let l = messen(port, pfad.as_deref());
            assert_eq!(
                (l.stand(), l.grund()),
                (Stand::NichtGeprueft, Some("nicht_berechtigt")),
                "{fall}"
            );
            ohne_marke(&l);
            let koepfe: Vec<String> = rx.try_iter().collect();
            assert_eq!(koepfe.len(), 1, "{fall}: {koepfe:?}");
            assert!(
                !koepfe[0].to_ascii_lowercase().contains("authorization"),
                "{fall}"
            );
        }
        // a file of another owner: the rule of the model path refuses it
        let (port, rx) = gewoehnlich();
        let l = messen_an(
            Lokal::Pi,
            false,
            "127.0.0.1",
            port,
            "/v1",
            Some(&gut),
            uid() + 1,
            9,
        );
        assert_eq!(l.stand(), Stand::NichtGeprueft);
        assert_eq!(rx.try_iter().count(), 1);
        // a wrong key: asked once with it, then not checked (the server says 401 again); no third call
        let falsch = datei(&o, "falsch", "ANDERS3k8", 0o600);
        let (port, rx) = gewoehnlich();
        let l = messen(port, Some(&falsch));
        assert_eq!(
            (l.stand(), l.grund()),
            (Stand::NichtGeprueft, Some("nicht_berechtigt"))
        );
        let koepfe: Vec<String> = rx.try_iter().collect();
        assert_eq!(
            koepfe
                .iter()
                .map(|k| traegt(k, "ANDERS3k8"))
                .collect::<Vec<_>>(),
            [false, true]
        );
        // only 401 and 403 ask for the key: a 500, a 404 or a 407 never get it
        for status in [
            "500 Internal Server Error",
            "404 Not Found",
            "407 Proxy Authentication Required",
        ] {
            let (port, rx) = schloss(
                MARKE,
                vec![(
                    "/v1/models",
                    Some(json_antwort("200 OK", V1)),
                    Some(json_antwort(status, "{}")),
                )],
            );
            let l = messen(port, Some(&gut));
            assert_eq!(
                (l.stand(), l.grund()),
                (Stand::NichtGeprueft, Some("antwort_ungueltig")),
                "{status}"
            );
            let koepfe: Vec<String> = rx.try_iter().collect();
            assert_eq!(koepfe.len(), 1, "{status}");
            assert!(!koepfe[0].contains(MARKE), "{status}");
        }
        let _ = std::fs::remove_dir_all(&o);
    }

    #[test]
    fn the_key_never_follows_a_redirect_and_never_leaves_the_target() {
        let o = ordner("umleitung");
        let k = datei(&o, "lokal", MARKE, 0o600);
        // another host: a listener that must never see a connection
        let anderer = TcpListener::bind("127.0.0.1:0").expect("bind");
        anderer.set_nonblocking(true).expect("nonblocking");
        let ort = format!(
            "http://127.0.0.1:{}/v1/models",
            anderer.local_addr().expect("addr").port()
        );
        let umleitung =
            format!("HTTP/1.1 302 Found\r\nLocation: {ort}\r\nContent-Length: 0\r\n\r\n");
        // the call with the key is redirected
        let (port, rx) = schloss(
            MARKE,
            vec![("/v1/models", Some(umleitung.clone()), Some(verweigert()))],
        );
        let l = messen(port, Some(&k));
        assert_eq!(
            (l.stand(), l.grund()),
            (Stand::NichtGeprueft, Some("antwort_ungueltig"))
        );
        assert_eq!(rx.try_iter().count(), 2);
        // the first answer is a redirect: no key at all
        let (port, rx) = schloss(
            MARKE,
            vec![(
                "/v1/models",
                Some(json_antwort("200 OK", V1)),
                Some(umleitung),
            )],
        );
        assert_eq!(messen(port, Some(&k)).stand(), Stand::NichtGeprueft);
        let koepfe: Vec<String> = rx.try_iter().collect();
        assert!(
            koepfe.len() == 1 && !koepfe[0].contains(MARKE),
            "{koepfe:?}"
        );
        assert!(
            anderer
                .accept()
                .is_err_and(|e| e.kind() == std::io::ErrorKind::WouldBlock),
            "the other host was reached"
        );
        // http only on 127.0.0.1, as the model path: the name `localhost` never gets the key over http
        let (port, rx) = gewoehnlich();
        let l = messen_an(
            Lokal::Pi,
            false,
            "localhost",
            port,
            "/v1",
            Some(&k),
            uid(),
            9,
        );
        assert_eq!(l.stand(), Stand::NichtGeprueft);
        let koepfe: Vec<String> = rx.try_iter().collect();
        assert!(
            koepfe.len() == 1 && !koepfe[0].contains(MARKE),
            "{koepfe:?}"
        );
        let _ = std::fs::remove_dir_all(&o);
    }

    #[test]
    fn an_answer_that_holds_the_key_is_stopped_by_the_leak_lock() {
        let o = ordner("leck");
        let k = datei(&o, "lokal", MARKE, 0o600);
        let roh = format!(r#"{{"data":[{{"id":"qwen3:8b"}},{{"id":"{MARKE}"}}]}}"#);
        // the same name in a JSON escape: the raw bytes do not hold it, the text does
        let maskiert = format!(
            r#"{{"data":[{{"id":"qwen3:8b"}},{{"id":"M{}"}}]}}"#,
            &MARKE[1..]
        );
        let in_feldname = format!(r#"{{"data":[{{"id":"qwen3:8b"}}],"{MARKE}":1}}"#);
        let im_kopf = format!(
            "HTTP/1.1 200 OK\r\nX-Echo: {MARKE}\r\nContent-Length: {}\r\n\r\n{V1}",
            V1.len()
        );
        for (fall, antwort) in [
            ("raw", json_antwort("200 OK", &roh)),
            ("escaped", json_antwort("200 OK", &maskiert)),
            ("key of an object", json_antwort("200 OK", &in_feldname)),
            ("head", im_kopf),
        ] {
            let (port, rx) = schloss(
                MARKE,
                vec![
                    ("/v1/models", Some(antwort), Some(verweigert())),
                    (
                        "/api/tags",
                        Some(json_antwort("200 OK", TAGS)),
                        Some(json_antwort("200 OK", TAGS)),
                    ),
                ],
            );
            let l = messen(port, Some(&k));
            assert_eq!(
                (l.stand(), l.grund()),
                (Stand::NichtGeprueft, Some("antwort_ungueltig")),
                "{fall}"
            );
            ohne_marke(&l);
            // no call to the tags after a stopped answer
            assert_eq!(rx.try_iter().count(), 2, "{fall}");
        }
        // the lock is what stops it: the same name without a key at stake is a valid entry
        let (port, _rx) = schloss(
            "ANDERS3k8",
            vec![(
                "/v1/models",
                Some(json_antwort("200 OK", &maskiert)),
                Some(json_antwort("200 OK", &maskiert)),
            )],
        );
        let l = messen(port, None);
        assert!(l.eintrag(MARKE).is_some(), "{l:?}");
        let _ = std::fs::remove_dir_all(&o);
    }
}
