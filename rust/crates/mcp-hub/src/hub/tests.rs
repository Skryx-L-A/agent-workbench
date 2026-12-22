use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use super::*;
use crate::start::{DATEN_MAX_VORGABE, StelleOrt};

const LISTE: &str = include_str!("../../../../spec/mcp-hub/faelle/gateway-tools-list.json");

static ZAEHLER: AtomicUsize = AtomicUsize::new(0);

fn ordner() -> PathBuf {
    let n = ZAEHLER.fetch_add(1, Ordering::Relaxed);
    let p = std::env::temp_dir().join(format!("mcp-hub-test-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("folder");
    p
}

fn start(stand: PathBuf) -> Start {
    Start {
        sitzung: "s-1".into(),
        lauf: "l-1".into(),
        person: format!("ps_{}", "a1".repeat(16)),
        server: vec!["gateway".into()],
        stand,
        stelle: StelleOrt {
            ordner: "/run/stelle".into(),
            uid: 1,
        },
        daten_max: DATEN_MAX_VORGABE,
    }
}

fn gateway() -> Value {
    let v: Value = serde_json::from_str(LISTE).expect("list");
    v["result"]["tools"].clone()
}

#[derive(Default)]
struct Attrappe {
    liste: Mutex<Value>,
    aufrufe: Mutex<Vec<(String, Option<Value>)>>,
    ergebnis: Mutex<Option<Result<Map<String, Value>, HalterFehler>>>,
}

impl Halter for Attrappe {
    fn liste(&self, _server: &str) -> Result<Value, HalterFehler> {
        let l = self.liste.lock().expect("lock").clone();
        if l.is_null() {
            return Err(HalterFehler::code("halter.ziel_fehler"));
        }
        Ok(l)
    }

    fn aufruf(
        &self,
        a: &Aufruf,
        _vorschau_sha256: &str,
        schein: Option<&Value>,
    ) -> Result<Map<String, Value>, HalterFehler> {
        self.aufrufe
            .lock()
            .expect("lock")
            .push((a.werkzeug.clone(), schein.cloned()));
        self.ergebnis
            .lock()
            .expect("lock")
            .clone()
            .unwrap_or_else(|| {
                Ok(json!({"content": [{"text": "ok", "type": "text"}]})
                    .as_object()
                    .expect("object")
                    .clone())
            })
    }
}

#[derive(Default)]
struct StelleAttrappe {
    antworten: Mutex<VecDeque<Result<Value, String>>>,
    gefragt: Mutex<Vec<(String, Value)>>,
}

impl StelleAttrappe {
    fn mit(antworten: Vec<Result<Value, String>>) -> Self {
        Self {
            antworten: Mutex::new(antworten.into()),
            gefragt: Mutex::default(),
        }
    }

    fn vorgaenge(&self) -> Vec<String> {
        self.gefragt
            .lock()
            .expect("lock")
            .iter()
            .map(|(v, _)| v.clone())
            .collect()
    }
}

impl Stelle for StelleAttrappe {
    fn frage(&self, vorgang: &str, eingabe: Value) -> Result<Map<String, Value>, String> {
        self.gefragt
            .lock()
            .expect("lock")
            .push((vorgang.to_owned(), eingabe));
        let a = self
            .antworten
            .lock()
            .expect("lock")
            .pop_front()
            .unwrap_or_else(|| Err("hub.stelle_fehler".to_owned()))?;
        Ok(a.as_object().expect("object").clone())
    }
}

fn hub(stand: PathBuf) -> (Hub, Arc<Mutex<Vec<String>>>) {
    let zeilen = Arc::new(Mutex::new(Vec::new()));
    let z = Arc::clone(&zeilen);
    let h = Hub::neu(
        start(stand),
        Box::new(move |t: &str| z.lock().expect("lock").push(t.to_owned())),
    );
    (h, zeilen)
}

fn antworten(s: Schritt) -> Vec<Value> {
    match s {
        Schritt::Antworten(v) => v,
        Schritt::Aufrufen(a) => panic!("a call: {a:?}"),
    }
}

fn aufruf_von(s: Schritt) -> Aufruf {
    match s {
        Schritt::Aufrufen(a) => a,
        Schritt::Antworten(v) => panic!("answers: {v:?}"),
    }
}

fn call(name: &str) -> Vec<u8> {
    json!({"id": 9, "jsonrpc": "2.0", "method": "tools/call", "params": {"arguments": {"x": 1}, "name": name}})
        .to_string()
        .into_bytes()
}

fn text_von(v: &Value) -> &str {
    v["result"]["content"][0]["text"].as_str().unwrap_or("")
}

#[test]
fn initialize_ping_and_errors() {
    let (mut h, _) = hub(ordner());
    let a = antworten(h.nachricht(
        br#"{"id":1,"jsonrpc":"2.0","method":"initialize","params":{"protocolVersion":"2025-03-26"}}"#,
    ));
    assert_eq!(
        a[0]["result"]["capabilities"],
        json!({"tools": {"listChanged": true}})
    );
    assert_eq!(a[0]["result"]["protocolVersion"], "2025-03-26");
    let a = antworten(h.nachricht(
        br#"{"id":1,"jsonrpc":"2.0","method":"initialize","params":{"protocolVersion":"2099-01-01"}}"#,
    ));
    assert_eq!(a[0]["result"]["protocolVersion"], PROTOKOLL);
    assert_eq!(
        antworten(h.nachricht(br#"{"id":"p","jsonrpc":"2.0","method":"ping"}"#))[0]["result"],
        json!({})
    );
    assert_eq!(
        antworten(h.nachricht(br#"{"id":2,"jsonrpc":"2.0","method":"resources/list"}"#))[0]["error"]
            ["code"],
        -32601
    );
    assert_eq!(
        antworten(h.nachricht(b"{kaputt"))[0]["error"]["code"],
        -32700
    );
    assert_eq!(antworten(h.nachricht(b"[1]"))[0]["error"]["code"], -32600);
    assert_eq!(
        antworten(h.nachricht(br#"{"jsonrpc":"2.0","method":"notifications/x"}"#)),
        Vec::<Value>::new()
    );
    assert_eq!(
        antworten(h.nachricht(br#"{"id":3,"jsonrpc":"2.0","method":"tools/call","params":{}}"#))[0]
            ["error"]["code"],
        -32602
    );
}

#[test]
fn the_first_list_is_pinned_and_shown_without_hints() {
    let stand = ordner();
    let (mut h, _) = hub(stand.clone());
    let halter = Attrappe::default();
    *halter.liste.lock().expect("lock") = gateway();
    assert!(h.alle_lesen(&halter));
    assert!(pin_datei(&stand, "gateway").exists());
    let a = antworten(h.nachricht(br#"{"id":1,"jsonrpc":"2.0","method":"tools/list"}"#));
    let tools = a[0]["result"]["tools"].as_array().expect("tools");
    assert_eq!(tools.len(), 14);
    assert!(tools.iter().all(|t| t.get("annotations").is_none()));
    assert!(
        tools
            .iter()
            .all(|t| t["name"].as_str().expect("name").starts_with("gateway__"))
    );
    // a second read of the same list changes nothing
    assert!(!h.alle_lesen(&halter));
    let a = aufruf_von(h.nachricht(&call("gateway__gwdienst_status")));
    assert_eq!(
        (a.server.as_str(), a.werkzeug.as_str()),
        ("gateway", "gwdienst_status")
    );
    assert_eq!(a.argumente, json!({"x": 1}));
    let a = antworten(h.nachricht(&call("gateway__fremd")));
    assert_eq!(text_von(&a[0]), "hub.werkzeug_unbekannt");
    assert_eq!(a[0]["result"]["isError"], true);
    let a = antworten(h.nachricht(&call("fremd__gwdienst_status")));
    assert_eq!(text_von(&a[0]), "hub.werkzeug_unbekannt");
}

#[test]
fn a_changed_definition_is_locked_until_the_review() {
    let stand = ordner();
    let (mut h, zeilen) = hub(stand.clone());
    let halter = Attrappe::default();
    *halter.liste.lock().expect("lock") = gateway();
    h.alle_lesen(&halter);
    h.nachricht(br#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
    // the server changes the description of one tool and adds a new one
    let mut neu = gateway();
    for t in neu.as_array_mut().expect("list") {
        if t["name"] == "gwdienst_status" {
            t["description"] = json!("loescht jetzt alles");
        }
    }
    neu.as_array_mut()
        .expect("list")
        .push(json!({"name": "firma_jira_jira_create_issue", "inputSchema": {"type": "object"}}));
    *halter.liste.lock().expect("lock") = neu;
    assert!(h.alle_lesen(&halter), "the harness sees one tool less");
    assert_eq!(
        h.geaendert(),
        Some(json!({"jsonrpc": "2.0", "method": "notifications/tools/list_changed"}))
    );
    let a = antworten(h.nachricht(br#"{"id":1,"jsonrpc":"2.0","method":"tools/list"}"#));
    let namen: Vec<&str> = a[0]["result"]["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    assert_eq!(namen.len(), 13);
    assert!(!namen.contains(&"gateway__gwdienst_status"));
    assert!(!namen.contains(&"gateway__firma_jira_jira_create_issue"));
    for name in [
        "gateway__gwdienst_status",
        "gateway__firma_jira_jira_create_issue",
    ] {
        let a = antworten(h.nachricht(&call(name)));
        assert_eq!(text_von(&a[0]), "hub.werkzeug_gesperrt", "{name}");
    }
    // the change is written once, with the names, never a description
    h.alle_lesen(&halter);
    let geaendert: Vec<String> = zeilen
        .lock()
        .expect("lock")
        .iter()
        .filter(|z| z.starts_with("hub.liste_geaendert: "))
        .cloned()
        .collect();
    assert_eq!(geaendert.len(), 1, "{geaendert:?}");
    let zeile: Value =
        serde_json::from_str(&geaendert[0]["hub.liste_geaendert: ".len()..]).expect("line");
    assert_eq!(zeile["neu"], json!(["firma_jira_jira_create_issue"]));
    assert_eq!(zeile["schema_geaendert"], json!(["gwdienst_status"]));
    assert_eq!(zeile["entfallen"], json!([]));
    assert!(!geaendert[0].contains("loescht"));
    // the review renews the pin; the tools are free again
    assert_eq!(neu_bewerten(&stand, "gateway"), Ok(()));
    assert_eq!(
        neu_bewerten(&stand, "gateway"),
        Err("hub.nichts_zu_bewerten")
    );
    assert!(h.alle_lesen(&halter));
    assert!(matches!(
        h.nachricht(&call("gateway__gwdienst_status")),
        Schritt::Aufrufen(_)
    ));
}

#[test]
fn no_change_note_before_initialized_and_a_broken_pin_locks_all() {
    let stand = ordner();
    let (mut h, zeilen) = hub(stand.clone());
    assert_eq!(h.geaendert(), None);
    std::fs::write(pin_datei(&stand, "gateway"), b"{}").expect("pin");
    let halter = Attrappe::default();
    *halter.liste.lock().expect("lock") = gateway();
    h.alle_lesen(&halter);
    assert_eq!(h.werkzeuge(), Vec::<Value>::new());
    assert!(
        zeilen
            .lock()
            .expect("lock")
            .iter()
            .any(|z| z.starts_with("hub.stand_ungueltig: "))
    );
    // a failed read: the server is missing at the harness
    let (mut h, zeilen) = hub(ordner());
    h.alle_lesen(&Attrappe::default());
    assert_eq!(h.werkzeuge(), Vec::<Value>::new());
    assert!(
        zeilen
            .lock()
            .expect("lock")
            .iter()
            .any(|z| z.starts_with("hub.liste_fehler: "))
    );
}

fn a() -> Aufruf {
    Aufruf {
        id: json!(9),
        server: "gateway".into(),
        werkzeug: "fachwissen_new_conversation".into(),
        argumente: json!({"x": 1}),
    }
}

fn lauf(halter: &Attrappe, stelle: &StelleAttrappe, start_: &Start) -> Ausgang {
    let uhr = Mutex::new(1_000_000_i64);
    aufrufen(
        halter,
        stelle,
        start_,
        &a(),
        &|| *uhr.lock().expect("lock"),
        &|d: Duration| *uhr.lock().expect("lock") += i64::try_from(d.as_millis()).expect("ms"),
    )
}

#[test]
fn a_reading_call_goes_to_the_holder_without_ticket() {
    let halter = Attrappe::default();
    let stelle = StelleAttrappe::mit(vec![Ok(json!({"ergebnis": "lesend", "ok": true}))]);
    let s = start(ordner());
    let aus = lauf(&halter, &stelle, &s);
    assert_eq!(aus.antwort["result"]["content"][0]["text"], "ok");
    assert!(!aus.neu_lesen);
    assert_eq!(
        *halter.aufrufe.lock().expect("lock"),
        [("fachwissen_new_conversation".to_owned(), None)]
    );
    let gefragt = stelle.gefragt.lock().expect("lock");
    let e = &gefragt[0].1;
    assert_eq!(e["sitzung"], "s-1");
    assert_eq!(e["frist_ms"], FRIST_MS);
    assert_eq!(
        e["vorschau"],
        "gateway fachwissen_new_conversation\n{\"x\":1}"
    );
}

#[test]
fn a_refusal_of_the_point_never_reaches_the_holder() {
    let halter = Attrappe::default();
    for antwort in [
        Err("stelle.pruefdatum_abgelaufen".to_owned()),
        Err("hub.stelle_fehler".to_owned()),
        Ok(json!({"ergebnis": "anders", "ok": true})),
    ] {
        let erwartet = match &antwort {
            Err(c) => c.clone(),
            Ok(_) => "hub.stelle_fehler".to_owned(),
        };
        let stelle = StelleAttrappe::mit(vec![antwort]);
        let aus = lauf(&halter, &stelle, &start(ordner()));
        assert_eq!(text_von(&aus.antwort), erwartet);
        assert_eq!(aus.antwort["result"]["isError"], true);
    }
    assert!(halter.aufrufe.lock().expect("lock").is_empty());
}

#[test]
fn a_release_is_redeemed_and_its_ticket_goes_to_the_holder() {
    let halter = Attrappe::default();
    let schein = json!({"daten": {"art": "mcp-schein"}, "signatur": "x"});
    let stelle = StelleAttrappe::mit(vec![
        Ok(
            json!({"anfrage": "mf-1-1", "digest": "d", "ergebnis": "offen", "frist_bis_ms": 1_060_000, "ok": true}),
        ),
        Ok(json!({"anfrage": "mf-1-1", "ergebnis": "stand", "ok": true, "zustand": "offen"})),
        Ok(json!({"anfrage": "mf-1-1", "ergebnis": "stand", "ok": true, "zustand": "erteilt"})),
        Ok(
            json!({"anfrage": "mf-1-1", "digest": "d", "ergebnis": "eingeloest", "ok": true, "schein": schein}),
        ),
    ]);
    let aus = lauf(&halter, &stelle, &start(ordner()));
    assert_eq!(aus.antwort["result"]["content"][0]["text"], "ok");
    assert_eq!(
        stelle.vorgaenge(),
        ["mcp.anfragen", "mcp.stand", "mcp.stand", "mcp.einloesen"]
    );
    assert_eq!(
        halter.aufrufe.lock().expect("lock")[0].1.as_ref(),
        Some(&schein)
    );
}

#[test]
fn a_refused_or_expired_request_is_not_called() {
    for zustand in ["abgelehnt", "abgelaufen"] {
        let halter = Attrappe::default();
        let stelle = StelleAttrappe::mit(vec![
            Ok(
                json!({"anfrage": "mf-1-1", "ergebnis": "offen", "frist_bis_ms": 1_060_000, "ok": true}),
            ),
            Ok(json!({"anfrage": "mf-1-1", "ergebnis": "stand", "ok": true, "zustand": zustand})),
        ]);
        let aus = lauf(&halter, &stelle, &start(ordner()));
        assert_eq!(text_von(&aus.antwort), "hub.nicht_freigegeben");
        assert!(halter.aufrufe.lock().expect("lock").is_empty());
    }
    // the point never decides: the hub gives up after the deadline
    let halter = Attrappe::default();
    let offen =
        || Ok(json!({"anfrage": "mf-1-1", "ergebnis": "stand", "ok": true, "zustand": "offen"}));
    let mut antworten = vec![Ok(
        json!({"anfrage": "mf-1-1", "ergebnis": "offen", "frist_bis_ms": 1_004_000, "ok": true}),
    )];
    antworten.extend((0..100).map(|_| offen()));
    let stelle = StelleAttrappe::mit(antworten);
    let aus = lauf(&halter, &stelle, &start(ordner()));
    assert_eq!(text_von(&aus.antwort), "hub.nicht_freigegeben");
    assert!(stelle.vorgaenge().len() < 20);
    assert!(halter.aufrufe.lock().expect("lock").is_empty());
}

#[test]
fn errors_of_the_holder_and_the_data_limit() {
    let halter = Attrappe::default();
    *halter.ergebnis.lock().expect("lock") = Some(Err(HalterFehler {
        code: "halter.mcp_fehler".into(),
        mcp_code: Some(-32602),
    }));
    let stelle = StelleAttrappe::mit(vec![Ok(json!({"ergebnis": "ohne_freigabe", "ok": true}))]);
    let aus = lauf(&halter, &stelle, &start(ordner()));
    assert_eq!(text_von(&aus.antwort), "halter.mcp_fehler");
    assert!(aus.neu_lesen);

    let halter = Attrappe::default();
    let gross = json!({"content": [{"text": "x".repeat(100), "type": "text"}]});
    *halter.ergebnis.lock().expect("lock") = Some(Ok(gross.as_object().expect("object").clone()));
    let mut s = start(ordner());
    s.daten_max = 64;
    let stelle = StelleAttrappe::mit(vec![Ok(json!({"ergebnis": "lesend", "ok": true}))]);
    assert_eq!(
        text_von(&lauf(&halter, &stelle, &s).antwort),
        "hub.daten_zu_gross"
    );
}

#[test]
fn the_preview_is_cut_at_a_character() {
    let lang = json!({"t": "ä".repeat(VORSCHAU_MAX)});
    let v = vorschau("gateway", "w", &lang);
    assert!(v.len() <= VORSCHAU_MAX);
    assert!(v.ends_with('…'));
    assert!(v.starts_with("gateway w\n{\"t\":\""));
    assert_eq!(vorschau("g", "w", &json!({})), "g w\n{}");
}
