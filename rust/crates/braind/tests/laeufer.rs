//! The runner of the contract cases (contract `braind`, section 15): every case of `rust/spec/braind/faelle` runs in
//! process against the real code of part a (head parser, router, sessions, rates, line `braind.zugriff`) with the
//! stand-ins of the parts b and c from `attrappen`. A step builds the bytes of a request, reads them with the real head
//! parser, answers them with [`braind::weg::beantworte`] and compares status, body, events, model calls, context and the
//! line with what the case expects. `*` in an expectation means any value.
//!
//! To run the cases against the real parts b and c, build the [`Rahmen`] in `attrappen::rahmen_bauen` with them; nothing
//! else changes.
#![allow(
    clippy::format_push_string,
    reason = "test helpers favour short, explicit code"
)]

mod attrappen;

use std::path::PathBuf;

use braind::Fehlercode;
use braind::http::sitzung::COOKIE;
use braind::http::{Antwort, lesen_kopf};
use braind::weg::beantworte;
use serde_json::{Value, json};

use attrappen::{Aufbau, URSPRUNG, rahmen_bauen};

fn faelle_ordner() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/braind/faelle")
}

fn faelle_lesen() -> Vec<(String, Value)> {
    let mut namen: Vec<PathBuf> = std::fs::read_dir(faelle_ordner())
        .expect("the folder of the cases")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    namen.sort();
    namen
        .into_iter()
        .map(|p| {
            let wert: Value =
                serde_json::from_slice(&std::fs::read(&p).expect("a case")).expect("JSON");
            (
                p.file_stem().expect("name").to_string_lossy().into_owned(),
                wert,
            )
        })
        .collect()
}

fn hex(h: &str) -> Vec<u8> {
    (0..h.len() / 2)
        .map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).expect("hex"))
        .collect()
}

/// What the runner needs from a step: the raw head and the body.
struct Gebaut {
    kopf: Vec<u8>,
    koerper: Vec<u8>,
    laenge: u64,
}

/// Builds the request of a step: cookie of the person, header and origin when `csrf` is true, the body from `koerper` or
/// zero bytes behind the prefix `anfang` of `roh`.
fn anfrage_bauen(a: &Value, pfad: &str, auf: &Aufbau) -> Gebaut {
    let (koerper, laenge) = match (&a["koerper"], &a["roh"]) {
        (Value::Null, Value::Null) => (Vec::new(), 0),
        (k, Value::Null) => {
            let b = serde_json::to_vec(k).expect("JSON");
            let n = b.len() as u64;
            (b, n)
        }
        (_, r) => {
            let n = r["laenge"].as_u64().expect("laenge");
            let anfang = hex(r["anfang"].as_str().expect("anfang"));
            let mut b = vec![0_u8; usize::try_from(n.min(1 << 20)).expect("size")];
            b[..anfang.len()].copy_from_slice(&anfang);
            (b, n)
        }
    };
    let mut kopf = format!(
        "{} {pfad} HTTP/1.1\r\nHost: brain.example.test\r\n",
        a["methode"].as_str().expect("methode")
    );
    if let Some(person) = a["person"].as_str() {
        let (_, cookie, csrf) = auf
            .sitzungen
            .iter()
            .find(|(k, _, _)| k == person)
            .expect("a person of the case");
        kopf.push_str(&format!("Cookie: {COOKIE}={cookie}\r\n"));
        if a["csrf"] == true {
            kopf.push_str(&format!("X-Braind-Csrf: {csrf}\r\nOrigin: {URSPRUNG}\r\n"));
        }
    }
    if !matches!(a["koerper"], Value::Null) {
        kopf.push_str("Content-Type: application/json\r\n");
    }
    if laenge > 0 {
        kopf.push_str(&format!("Content-Length: {laenge}\r\n"));
    }
    kopf.push_str("\r\n");
    Gebaut {
        kopf: kopf.into_bytes(),
        koerper,
        laenge,
    }
}

/// Runs one request through the real parser and router. The body is read only when the router asks for it.
fn ausfuehren(auf: &Aufbau, g: &Gebaut) -> Antwort {
    let mut strom = std::io::Cursor::new(g.kopf.clone());
    let (mut a, _rest) = lesen_kopf(&mut strom).expect("a head");
    a.quelle = "127.0.0.1".to_string();
    assert_eq!(a.laenge, g.laenge);
    let mut lader = || -> Result<Vec<u8>, Fehlercode> {
        if g.koerper.len() as u64 == g.laenge {
            Ok(g.koerper.clone())
        } else {
            Err(Fehlercode::Intern)
        }
    };
    beantworte(&auf.rahmen, &a, &mut lader)
}

/// `erwartet` against `ist`; the text `*` in `erwartet` matches any value.
fn gleich(erwartet: &Value, ist: &Value) -> bool {
    match (erwartet, ist) {
        (Value::String(s), _) if s == "*" => true,
        (Value::Object(e), Value::Object(i)) => {
            e.len() == i.len()
                && e.iter()
                    .all(|(k, v)| i.get(k).is_some_and(|x| gleich(v, x)))
        }
        (Value::Array(e), Value::Array(i)) => {
            e.len() == i.len() && e.iter().zip(i).all(|(a, b)| gleich(a, b))
        }
        _ => erwartet == ist,
    }
}

/// The events of a stream `event: <name>\ndata: <json>\n\n` as objects `{"ereignis": name, ...data}`.
fn ereignisse_lesen(koerper: &[u8]) -> Vec<Value> {
    String::from_utf8_lossy(koerper)
        .split("\n\n")
        .filter(|b| !b.is_empty())
        .map(|block| {
            let name = block
                .lines()
                .find_map(|z| z.strip_prefix("event: "))
                .expect("event line");
            let data = block
                .lines()
                .find_map(|z| z.strip_prefix("data: "))
                .expect("data line");
            let mut w: Value = serde_json::from_str(data).expect("JSON data");
            w.as_object_mut()
                .expect("object")
                .insert("ereignis".to_string(), Value::String(name.to_string()));
            w
        })
        .collect()
}

/// The text a placeholder `{vorschlag:n}` stands for: the key of the n-th proposal of the case so far.
fn platzhalter(pfad: &str, vorschlaege: &[String]) -> String {
    let mut aus = pfad.to_string();
    while let Some(a) = aus.find("{vorschlag:") {
        let e = a + aus[a..].find('}').expect("closing brace");
        let n: usize = aus[a + 11..e].parse().expect("number");
        let kennung = vorschlaege
            .get(n - 1)
            .cloned()
            .unwrap_or_else(|| format!("vs-{n}"));
        aus.replace_range(a..=e, &kennung);
    }
    aus
}

fn schritt_pruefen(
    name: &str,
    nr: usize,
    auf: &Aufbau,
    vorschlaege: &mut Vec<String>,
    a: &Value,
    erw: &Value,
) -> Result<(), String> {
    let wo = format!("{name} step {}", nr + 1);
    let pfad = platzhalter(a["pfad"].as_str().expect("pfad"), vorschlaege);
    {
        let mut w = auf.welt.lock().expect("world");
        w.modellaufrufe = 0;
        w.kontext.clear();
    }
    auf.zeilen.zeilen.lock().expect("lines").clear();
    let g = anfrage_bauen(a, &pfad, auf);
    let antwort = ausfuehren(auf, &g);
    if u64::from(antwort.status) != erw["status"].as_u64().expect("status") {
        return Err(format!(
            "{wo}: status {} instead of {}, body {}",
            antwort.status,
            erw["status"],
            String::from_utf8_lossy(&antwort.koerper)
        ));
    }
    if erw["ereignisse"].is_null() {
        if !erw["koerper"].is_null() {
            let ist: Value = serde_json::from_slice(&antwort.koerper)
                .map_err(|e| format!("{wo}: body is no JSON ({e})"))?;
            if !gleich(&erw["koerper"], &ist) {
                return Err(format!("{wo}: body {ist} instead of {}", erw["koerper"]));
            }
        }
    } else {
        let ist = Value::Array(ereignisse_lesen(&antwort.koerper));
        if !gleich(&erw["ereignisse"], &ist) {
            return Err(format!(
                "{wo}: events {ist} instead of {}",
                erw["ereignisse"]
            ));
        }
        for e in ist.as_array().expect("array") {
            if e["ereignis"] == "vorschlag" {
                vorschlaege.push(e["kennung"].as_str().expect("kennung").to_string());
            }
        }
    }
    {
        let w = auf.welt.lock().expect("world");
        if u64::from(w.modellaufrufe) != erw["modellaufrufe"].as_u64().expect("modellaufrufe") {
            return Err(format!(
                "{wo}: {} model calls instead of {}",
                w.modellaufrufe, erw["modellaufrufe"]
            ));
        }
        if json!(w.kontext) != erw["kontext"] {
            return Err(format!(
                "{wo}: context {:?} instead of {}",
                w.kontext, erw["kontext"]
            ));
        }
    }
    let zeilen = auf.zeilen.zeilen.lock().expect("lines");
    if erw["zeile"].is_null() {
        if !zeilen.is_empty() {
            return Err(format!("{wo}: {} lines instead of none", zeilen.len()));
        }
        return Ok(());
    }
    if zeilen.len() != 1 {
        return Err(format!("{wo}: {} lines instead of one", zeilen.len()));
    }
    let z = &zeilen[0];
    let ist = json!({
        "weg": z.weg.schluessel(),
        "ergebnis": if (200..=299).contains(&z.status) { "geliefert" } else { "abgelehnt" },
        "status": z.status,
        "anzahl": z.anzahl,
        "gesperrt": z.gesperrt,
        "handelnd": z.handelnd,
    });
    if !gleich(&erw["zeile"], &ist) {
        return Err(format!("{wo}: line {ist} instead of {}", erw["zeile"]));
    }
    Ok(())
}

/// Runs the steps of one case. `erwartungen` holds one expectation per step.
fn fall_laufen(name: &str, fall: &Value, erwartungen: &[Value]) -> Vec<String> {
    let schritte = fall["schritte"].as_array().expect("steps");
    assert_eq!(
        schritte.len(),
        erwartungen.len(),
        "{name}: one expectation per step"
    );
    let auf = rahmen_bauen(&fall["lage"], false);
    let mut vorschlaege = Vec::new();
    let mut fehler = Vec::new();
    for (nr, (s, erw)) in schritte.iter().zip(erwartungen).enumerate() {
        if let Err(f) = schritt_pruefen(name, nr, &auf, &mut vorschlaege, &s["anfrage"], erw) {
            fehler.push(f);
        }
    }
    fehler
}

#[test]
fn every_case_of_the_contract_runs() {
    let faelle = faelle_lesen();
    assert_eq!(faelle.len(), 37, "the contract has 37 cases");
    let mut fehler = Vec::new();
    for (name, fall) in &faelle {
        let erw: Vec<Value> = fall["schritte"]
            .as_array()
            .expect("steps")
            .iter()
            .map(|s| s["erwartung"].clone())
            .collect();
        fehler.extend(fall_laufen(name, fall, &erw));
    }
    assert!(
        fehler.is_empty(),
        "{} steps differ:\n{}",
        fehler.len(),
        fehler.join("\n")
    );
}

/// The hidden set: with `BRAIND_VERDECKT=<folder>` every `faelle/*.json` of the folder runs against its
/// `erwartet/<name>.json`. A folder that is set but empty or missing is an error. Without the variable the test passes.
#[test]
fn the_hidden_set_runs_when_it_is_given() {
    let Ok(ordner) = std::env::var("BRAIND_VERDECKT") else {
        return;
    };
    let ordner = PathBuf::from(ordner);
    let mut namen: Vec<PathBuf> = std::fs::read_dir(ordner.join("faelle"))
        .expect("the folder faelle of the hidden set")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    namen.sort();
    assert!(!namen.is_empty(), "the hidden set is empty");
    let lesen = |p: &PathBuf| -> Value {
        serde_json::from_slice(&std::fs::read(p).expect("a file")).expect("JSON")
    };
    let mut fehler = Vec::new();
    for p in &namen {
        let name = p.file_stem().expect("name").to_string_lossy().into_owned();
        let fall = lesen(p);
        let erwartet = lesen(&ordner.join("erwartet").join(format!("{name}.json")));
        let erw = erwartet["schritte"]
            .as_array()
            .expect("expectations")
            .clone();
        fehler.extend(fall_laufen(&name, &fall, &erw));
    }
    assert!(
        fehler.is_empty(),
        "{} steps differ:\n{}",
        fehler.len(),
        fehler.join("\n")
    );
}

#[test]
fn a_blocked_output_of_a_chat_is_logged_before_the_answer() {
    let fall = fall("chat-vorschlag-bestaetigt");
    let auf = rahmen_bauen(&fall["lage"], false);
    let s = &fall["schritte"][0];
    schritt_pruefen(
        "chat",
        0,
        &auf,
        &mut Vec::new(),
        &s["anfrage"],
        &s["erwartung"],
    )
    .expect("the case step");
    let zeilen = auf.zeilen.gesperrt.lock().expect("lines");
    // Two blocked units, as the case expects: the note without class counts too (D7: highest default level, no
    // customer). It blocks in a group of its own, so there are two lines with one unit each.
    assert_eq!(zeilen.len(), 2);
    for z in zeilen.iter() {
        assert_eq!(z.route, "lokal-l");
        assert!(z.sitzung.starts_with("u-"));
        assert_eq!(z.sperre.anzahl, 1);
    }
    drop(zeilen);
    // a write that fails ends the request with 503 and without content
    let kaputt = rahmen_bauen(&fall["lage"], true);
    let a = senden(
        &kaputt,
        "POST",
        "/chat",
        Some("p-eins"),
        Some("echt"),
        Some(URSPRUNG),
        &fall["schritte"][0]["anfrage"]["koerper"],
    );
    assert_eq!((a.status, code(&a)), (503, "braind.protokoll".to_string()));
}

fn fall(name: &str) -> Value {
    faelle_lesen()
        .into_iter()
        .find(|(n, _)| n == name)
        .map(|(_, w)| w)
        .expect("a case by this name")
}

/// One request with the session of `person`; `csrf` and `origin` choose the two checks of a change.
fn senden(
    auf: &Aufbau,
    methode: &str,
    pfad: &str,
    person: Option<&str>,
    csrf: Option<&str>,
    origin: Option<&str>,
    koerper: &Value,
) -> Antwort {
    let mut kopf = format!("{methode} {pfad} HTTP/1.1\r\nHost: brain.example.test\r\n");
    if let Some(p) = person {
        let (_, cookie, echt) = auf
            .sitzungen
            .iter()
            .find(|(k, _, _)| k == p)
            .expect("person");
        kopf.push_str(&format!("Cookie: {COOKIE}={cookie}\r\n"));
        match csrf {
            Some("echt") => kopf.push_str(&format!("X-Braind-Csrf: {echt}\r\n")),
            Some(anders) => kopf.push_str(&format!("X-Braind-Csrf: {anders}\r\n")),
            None => {}
        }
    }
    if let Some(o) = origin {
        kopf.push_str(&format!("Origin: {o}\r\n"));
    }
    let b = if koerper.is_null() {
        Vec::new()
    } else {
        serde_json::to_vec(koerper).expect("JSON")
    };
    if !b.is_empty() {
        kopf.push_str(&format!("Content-Length: {}\r\n", b.len()));
    }
    kopf.push_str("\r\n");
    ausfuehren(
        auf,
        &Gebaut {
            kopf: kopf.into_bytes(),
            laenge: b.len() as u64,
            koerper: b,
        },
    )
}

fn code(a: &Antwort) -> String {
    let w: Value = serde_json::from_slice(&a.koerper).expect("JSON");
    w["fehler"].as_str().unwrap_or_default().to_string()
}

fn neu_anlegen() -> Value {
    json!({"pfad": "a/neu.md", "inhalt": "neu"})
}

#[test]
fn csrf_and_origin_are_both_required_for_a_change() {
    let auf = rahmen_bauen(&fall("anlegen-auto-ort")["lage"], false);
    let p = Some("p-eins");
    let ziel = "/notiz/r-eins";
    let nein = |a: Antwort| {
        assert_eq!((a.status, code(&a)), (403, "braind.csrf".to_string()));
    };
    nein(senden(
        &auf,
        "POST",
        ziel,
        p,
        None,
        Some(URSPRUNG),
        &neu_anlegen(),
    ));
    nein(senden(
        &auf,
        "POST",
        ziel,
        p,
        Some("echt"),
        None,
        &neu_anlegen(),
    ));
    nein(senden(
        &auf,
        "POST",
        ziel,
        p,
        Some("echt"),
        Some("https://anders.example.test"),
        &neu_anlegen(),
    ));
    nein(senden(
        &auf,
        "POST",
        ziel,
        p,
        Some("echt"),
        Some("https://brain.example.test/"),
        &neu_anlegen(),
    ));
    nein(senden(
        &auf,
        "POST",
        ziel,
        p,
        Some("falsch"),
        Some(URSPRUNG),
        &neu_anlegen(),
    ));
    let ok = senden(
        &auf,
        "POST",
        ziel,
        p,
        Some("echt"),
        Some(URSPRUNG),
        &neu_anlegen(),
    );
    assert_eq!(ok.status, 201, "{}", String::from_utf8_lossy(&ok.koerper));
    // A read needs neither.
    assert_eq!(
        senden(&auf, "GET", "/ich", p, None, None, &Value::Null).status,
        200
    );
}

#[test]
fn the_order_of_the_checks_follows_section_six() {
    let auf = rahmen_bauen(&fall("anlegen-auto-ort")["lage"], false);
    let schlecht = json!({"pfad": 1});
    let (egal, echt) = (None, Some("echt"));
    // 3 before 4: an unknown route is 404 even without a session.
    let a = senden(
        &auf,
        "GET",
        "/gibt-es-nicht",
        None,
        None,
        None,
        &Value::Null,
    );
    assert_eq!(
        (a.status, code(&a)),
        (404, "braind.weg_unbekannt".to_string())
    );
    // 4 before 5: no session beats a missing CSRF header.
    let a = senden(&auf, "POST", "/notiz/r-eins", None, None, None, &schlecht);
    assert_eq!(
        (a.status, code(&a)),
        (401, "braind.anmeldung_fehlt".to_string())
    );
    // 5 before 7: a missing CSRF header beats a broken body.
    let a = senden(
        &auf,
        "POST",
        "/notiz/r-eins",
        Some("p-eins"),
        egal,
        None,
        &schlecht,
    );
    assert_eq!((a.status, code(&a)), (403, "braind.csrf".to_string()));
    // 7 before 9: a broken body beats a missing room.
    let a = senden(
        &auf,
        "POST",
        "/notiz/r-unbekannt",
        Some("p-eins"),
        echt,
        Some(URSPRUNG),
        &schlecht,
    );
    assert_eq!(
        (a.status, code(&a)),
        (400, "braind.anfrage_ungueltig".to_string())
    );
    // 9: a person without a role gets 404, a person with the role `lesen` 403.
    let a = senden(
        &auf,
        "POST",
        "/notiz/r-unbekannt",
        Some("p-eins"),
        echt,
        Some(URSPRUNG),
        &neu_anlegen(),
    );
    assert_eq!(
        (a.status, code(&a)),
        (404, "braind.nicht_gefunden".to_string())
    );
    let a = senden(
        &auf,
        "POST",
        "/notiz/r-eins",
        Some("p-zwei"),
        echt,
        Some(URSPRUNG),
        &neu_anlegen(),
    );
    assert_eq!(
        (a.status, code(&a)),
        (403, "braind.schreibrecht_fehlt".to_string())
    );
    // 8 before 9: no reading class is 403 before any room is looked at (`/ich` needs none).
    let a = senden(
        &auf,
        "GET",
        "/raeume",
        Some("p-ohne"),
        None,
        None,
        &Value::Null,
    );
    assert_eq!(
        (a.status, code(&a)),
        (403, "braind.person_ohne_leseklasse".to_string())
    );
    assert_eq!(
        senden(
            &auf,
            "GET",
            "/ich",
            Some("p-ohne"),
            None,
            None,
            &Value::Null
        )
        .status,
        200
    );
}

#[test]
fn a_known_route_with_a_wrong_method_is_405() {
    let auf = rahmen_bauen(&fall("anlegen-auto-ort")["lage"], false);
    let a = senden(
        &auf,
        "DELETE",
        "/ich",
        Some("p-eins"),
        Some("echt"),
        Some(URSPRUNG),
        &Value::Null,
    );
    assert_eq!((a.status, code(&a)), (405, "braind.methode".to_string()));
}

#[test]
fn the_rate_per_person_is_120_in_60_seconds() {
    let auf = rahmen_bauen(&fall("anlegen-auto-ort")["lage"], false);
    for i in 0..120 {
        let a = senden(
            &auf,
            "GET",
            "/ich",
            Some("p-eins"),
            None,
            None,
            &Value::Null,
        );
        assert_eq!(a.status, 200, "request {i}");
    }
    let a = senden(
        &auf,
        "GET",
        "/ich",
        Some("p-eins"),
        None,
        None,
        &Value::Null,
    );
    assert_eq!((a.status, code(&a)), (429, "braind.zu_viele".to_string()));
    // The line of the refused request is written, with the person and no count.
    {
        let zeilen = auf.zeilen.zeilen.lock().expect("lines");
        let z = zeilen.last().expect("a line");
        assert_eq!((z.status, z.anzahl, z.gesperrt), (429, 0, 0));
        assert!(z.handelnd.is_some());
    }
    // Another person has a window of its own.
    assert_eq!(
        senden(
            &auf,
            "GET",
            "/ich",
            Some("p-zwei"),
            None,
            None,
            &Value::Null
        )
        .status,
        200
    );
}

#[test]
fn a_failing_write_of_the_line_answers_503_without_content() {
    let auf = rahmen_bauen(&fall("anlegen-auto-ort")["lage"], true);
    let a = senden(
        &auf,
        "GET",
        "/ich",
        Some("p-eins"),
        None,
        None,
        &Value::Null,
    );
    assert_eq!(a.status, 503);
    let w: Value = serde_json::from_slice(&a.koerper).expect("JSON");
    assert_eq!(w, json!({"fehler": "braind.protokoll"}));
    assert!(auf.zeilen.zeilen.lock().expect("lines").is_empty());
    // The same for a search: no hit, no count, nothing of the content leaves.
    let a = senden(
        &auf,
        "GET",
        "/suche?q=marke&k=5",
        Some("p-eins"),
        None,
        None,
        &Value::Null,
    );
    assert_eq!(a.status, 503);
    assert!(!String::from_utf8_lossy(&a.koerper).contains("treffer"));
}

#[test]
fn the_health_answer_needs_no_session_and_writes_no_line() {
    let auf = rahmen_bauen(&fall("gesund")["lage"], false);
    let a = senden(&auf, "GET", "/gesund", None, None, None, &Value::Null);
    assert_eq!(a.status, 200);
    assert!(auf.zeilen.zeilen.lock().expect("lines").is_empty());
}
