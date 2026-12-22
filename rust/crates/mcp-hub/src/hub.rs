//! The core of the hub process (contract `mcp-hub`, sections 3 to 7): the JSON-RPC of the harness, the lists of the servers
//! with their pin, and the course of one call through the decision point and the key holder. The clients of the key holder
//! and of the decision point are traits ([`Halter`], [`Stelle`]); the files of the pin are the only I/O here.
//!
//! SECURITY, fail closed: the hub never holds a key and never decides a class. A tool that is not pinned or whose
//! definition changed is locked until a review renews the pin: it does not appear at the harness, and a call is refused
//! without the decision point and without the key holder. No call reaches the key holder before the decision point
//! answered `lesend`, `ohne_freigabe` or, after a release, `eingeloest`. A refusal goes to the harness as its code only.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use formate::kette::{kanonisch, sha256_hex};
use serde_json::{Map, Value, json};

use crate::start::Start;
use crate::{
    Abgelegt, Abgleich, Werkzeug, abgelegt_json, abgelegt_lesen, abgleichen, ablegen,
    fingerabdruck, gesperrt, liste_lesen, name_am_harness, name_trennen, sicht,
};

/// The protocol version the hub prefers at the harness.
pub const PROTOKOLL: &str = "2025-06-18";
/// The versions the hub answers with when the harness asks for one of them.
pub const FASSUNGEN: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];
/// How often the hub reads the lists anew (section 4, point 4).
pub const TAKT_LISTE: Duration = Duration::from_secs(300);
/// How often the hub asks `mcp.stand` while a request is open (section 5, point 4).
pub const TAKT_STAND: Duration = Duration::from_secs(2);
/// `frist_ms` of `mcp.anfragen` (section 5, point 2).
pub const FRIST_MS: i64 = 60_000;
/// How long after `frist_bis_ms` the hub still asks before it gives up (the point ends the request itself).
pub const NACHLAUF_MS: i64 = 10_000;
/// Largest preview in bytes (section 5, point 2).
pub const VORSCHAU_MAX: usize = 65_536;

/// A refusal of the key holder: its code and, for `halter.mcp_fehler`, the number of the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HalterFehler {
    /// The code (`halter.*`, or `hub.halter_fehler` when the holder was not reached).
    pub code: String,
    /// The number of a JSON-RPC error of the server.
    pub mcp_code: Option<i64>,
}

impl HalterFehler {
    /// A refusal without a number.
    #[must_use]
    pub fn code(code: &str) -> Self {
        Self {
            code: code.to_owned(),
            mcp_code: None,
        }
    }
}

/// The key holder (contract `halter`, sections 4 and 15.4), role `hub`.
pub trait Halter: Send + Sync {
    /// `mcp.liste`: the list `werkzeuge`.
    ///
    /// # Errors
    /// The refusal of the holder.
    fn liste(&self, server: &str) -> Result<Value, HalterFehler>;

    /// `mcp.aufruf`: the result object of the server.
    ///
    /// # Errors
    /// The refusal of the holder.
    fn aufruf(
        &self,
        a: &Aufruf,
        vorschau_sha256: &str,
        schein: Option<&Value>,
    ) -> Result<Map<String, Value>, HalterFehler>;
}

/// The decision point, kind `hub` (contract `stelle`, section 4).
pub trait Stelle: Send + Sync {
    /// One process of the point: the answer with `ok: true`.
    ///
    /// # Errors
    /// The code of the point (`stelle.*`), or `hub.stelle_fehler` when it was not reached or answered outside the form.
    fn frage(&self, vorgang: &str, eingabe: Value) -> Result<Map<String, Value>, String>;
}

/// One call of the harness that passed the checks of the hub.
#[derive(Debug, Clone, PartialEq)]
pub struct Aufruf {
    /// The JSON-RPC id of the harness.
    pub id: Value,
    /// The server.
    pub server: String,
    /// The tool at the server.
    pub werkzeug: String,
    /// The arguments, an object.
    pub argumente: Value,
}

/// What a line of the harness asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum Schritt {
    /// Lines to send now (none for a notification).
    Antworten(Vec<Value>),
    /// A call to run (it waits for the point, so the caller runs it apart).
    Aufrufen(Aufruf),
}

/// The pin file of a server.
#[must_use]
pub fn pin_datei(stand: &Path, server: &str) -> PathBuf {
    stand.join(format!("{server}.liste.json"))
}

/// The file of a changed list that waits for a review.
#[must_use]
pub fn neu_datei(stand: &Path, server: &str) -> PathBuf {
    stand.join(format!("{server}.neu.json"))
}

/// Writes a file through a temporary file in the same folder and a rename, mode 0600 under Unix.
///
/// # Errors
/// The error of the system.
pub fn schreiben(pfad: &Path, inhalt: &[u8]) -> std::io::Result<()> {
    let tmp = pfad.with_extension("tmp");
    let _ = std::fs::remove_file(&tmp);
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    let mut f = o.open(&tmp)?;
    std::io::Write::write_all(&mut f, inhalt)?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, pfad)
}

/// The review of a changed list (section 4, point 6): the waiting list of `server` becomes its pin.
///
/// # Errors
/// `hub.nichts_zu_bewerten` without a waiting list, `hub.stand_ungueltig` when it is outside the form or cannot be moved.
pub fn neu_bewerten(stand: &Path, server: &str) -> Result<(), &'static str> {
    let neu = neu_datei(stand, server);
    let bytes = std::fs::read(&neu).map_err(|_| "hub.nichts_zu_bewerten")?;
    let v: Value = serde_json::from_slice(&bytes).map_err(|_| "hub.stand_ungueltig")?;
    abgelegt_lesen(&v).ok_or("hub.stand_ungueltig")?;
    std::fs::rename(&neu, pin_datei(stand, server)).map_err(|_| "hub.stand_ungueltig")
}

/// A JSON-RPC answer.
#[must_use]
pub fn ergebnis(id: &Value, result: Value) -> Value {
    let mut o = Map::new();
    o.insert("id".to_owned(), id.clone());
    o.insert("jsonrpc".to_owned(), json!("2.0"));
    o.insert("result".to_owned(), result);
    Value::Object(o)
}

/// A JSON-RPC error.
#[must_use]
pub fn rpc_fehler(id: &Value, code: i64, text: &str) -> Value {
    json!({"error": {"code": code, "message": text}, "id": id, "jsonrpc": "2.0"})
}

/// A refusal as the result of a call (section 5, point 5): exactly one text, the code.
#[must_use]
pub fn abgelehnt(id: &Value, code: &str) -> Value {
    ergebnis(
        id,
        json!({"content": [{"text": code, "type": "text"}], "isError": true}),
    )
}

/// The preview (section 5, point 2): a line `<server> <werkzeug>`, LF, the arguments in RFC 8785; cut at a character
/// border with `…` so that it holds at most [`VORSCHAU_MAX`] bytes.
#[must_use]
pub fn vorschau(server: &str, werkzeug: &str, argumente: &Value) -> String {
    let args = kanonisch(argumente).unwrap_or_default();
    let mut t = format!("{server} {werkzeug}\n{args}");
    if t.len() > VORSCHAU_MAX {
        let mut ende = VORSCHAU_MAX - '…'.len_utf8();
        while !t.is_char_boundary(ende) {
            ende -= 1;
        }
        t.truncate(ende);
        t.push('…');
    }
    t
}

/// The state of one server.
#[derive(Debug, Clone, Default)]
struct Liste {
    /// The tools that may be called.
    frei: Vec<Werkzeug>,
    /// Names that are locked until a review.
    gesperrt: BTreeSet<String>,
    /// The fingerprint of the list read last, so that a change is written once.
    gelesen: Option<String>,
    /// The fingerprint of the free tools, to tell the harness of a change.
    sichtbar: Option<String>,
}

/// The hub of one session.
pub struct Hub {
    start: Start,
    listen: BTreeMap<String, Liste>,
    initialisiert: bool,
    journal: Box<dyn Fn(&str) + Send>,
}

impl Hub {
    /// A hub with its start file; `journal` takes the lines of the protocol (section 7).
    #[must_use]
    pub fn neu(start: Start, journal: Box<dyn Fn(&str) + Send>) -> Self {
        Self {
            start,
            listen: BTreeMap::new(),
            initialisiert: false,
            journal,
        }
    }

    /// The start file.
    #[must_use]
    pub fn start(&self) -> &Start {
        &self.start
    }

    fn zeile(&self, art: &str, wert: &Value) {
        (self.journal)(&format!("{art}: {}", kanonisch(wert).unwrap_or_default()));
    }

    /// Reads the list of every server (section 4); `true` if the tools the harness sees changed.
    pub fn alle_lesen(&mut self, halter: &dyn Halter) -> bool {
        let mut anders = false;
        for s in self.start.server.clone() {
            anders |= self.liste_lesen(halter, &s);
        }
        anders
    }

    /// Reads the list of one server, compares it with its pin and locks what changed; `true` if the tools the harness
    /// sees changed. A failed read keeps the tools read before (none at the start).
    pub fn liste_lesen(&mut self, halter: &dyn Halter, server: &str) -> bool {
        let gelesen = halter
            .liste(server)
            .ok()
            .and_then(|v| liste_lesen(&v).ok())
            .and_then(|w| ablegen(&w).ok().map(|a| (w, a)));
        let Some((werkzeuge, jetzt)) = gelesen else {
            self.zeile(
                "hub.liste_fehler",
                &json!({"server": server, "sitzung": self.start.sitzung}),
            );
            return false;
        };
        let pin = self.pin(server, &jetzt);
        let vorher = self.listen.get(server).and_then(|l| l.gelesen.clone());
        if let Some(pin) = &pin
            && let Abgleich::Geaendert {
                neu,
                entfallen,
                schema_geaendert,
            } = abgleichen(Some(pin), &jetzt)
            && vorher.as_deref() != Some(jetzt.fingerabdruck.as_str())
        {
            self.zeile(
                "hub.liste_geaendert",
                &json!({"entfallen": entfallen, "fingerabdruck": jetzt.fingerabdruck, "neu": neu,
                    "schema_geaendert": schema_geaendert, "server": server, "sitzung": self.start.sitzung,
                    "vorher": pin.fingerabdruck}),
            );
            let bytes = kanonisch(&abgelegt_json(&jetzt)).unwrap_or_default();
            if schreiben(&neu_datei(&self.start.stand, server), bytes.as_bytes()).is_err() {
                self.zeile(
                    "hub.stand_fehler",
                    &json!({"server": server, "sitzung": self.start.sitzung}),
                );
            }
        }
        // a pin that cannot be read or written locks every tool (fail closed)
        let gesperrt: BTreeSet<String> = match &pin {
            Some(p) => gesperrt(Some(p), &jetzt),
            None => jetzt.schemata.keys().cloned().collect(),
        };
        let frei: Vec<Werkzeug> = werkzeuge
            .into_iter()
            .filter(|w| !gesperrt.contains(&w.name))
            .collect();
        let (_, zu_lang) = sicht(server, &frei);
        for name in &zu_lang {
            self.zeile(
                "hub.name_zu_lang",
                &json!({"server": server, "sitzung": self.start.sitzung, "werkzeug": name}),
            );
        }
        let sichtbar = fingerabdruck(&frei).ok();
        let l = self.listen.entry(server.to_owned()).or_default();
        let anders = l.sichtbar != sichtbar;
        *l = Liste {
            frei,
            gesperrt,
            gelesen: Some(jetzt.fingerabdruck),
            sichtbar,
        };
        anders
    }

    /// The pin of a server: the stored file, or the list read now when there is none (first read). `None` when the file
    /// is outside the form or the first pin cannot be written.
    fn pin(&self, server: &str, jetzt: &Abgelegt) -> Option<Abgelegt> {
        let pfad = pin_datei(&self.start.stand, server);
        match std::fs::read(&pfad) {
            Ok(b) => {
                let pin = serde_json::from_slice(&b)
                    .ok()
                    .and_then(|v: Value| abgelegt_lesen(&v));
                if pin.is_none() {
                    self.zeile(
                        "hub.stand_ungueltig",
                        &json!({"server": server, "sitzung": self.start.sitzung}),
                    );
                }
                pin
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let bytes = kanonisch(&abgelegt_json(jetzt)).ok()?;
                if schreiben(&pfad, bytes.as_bytes()).is_err() {
                    self.zeile(
                        "hub.stand_fehler",
                        &json!({"server": server, "sitzung": self.start.sitzung}),
                    );
                    return None;
                }
                Some(jetzt.clone())
            }
            Err(_) => {
                self.zeile(
                    "hub.stand_fehler",
                    &json!({"server": server, "sitzung": self.start.sitzung}),
                );
                None
            }
        }
    }

    /// The notification for the harness after a change, if it finished `initialize`.
    #[must_use]
    pub fn geaendert(&self) -> Option<Value> {
        self.initialisiert
            .then(|| json!({"jsonrpc": "2.0", "method": "notifications/tools/list_changed"}))
    }

    /// The tools at the harness (section 3).
    #[must_use]
    pub fn werkzeuge(&self) -> Vec<Value> {
        let mut alle = Vec::new();
        for s in &self.start.server {
            if let Some(l) = self.listen.get(s) {
                alle.extend(sicht(s, &l.frei).0);
            }
        }
        alle
    }

    /// One line of the harness.
    pub fn nachricht(&mut self, zeile: &[u8]) -> Schritt {
        let antwort = |v: Value| Schritt::Antworten(vec![v]);
        let Ok(v) = serde_json::from_slice::<Value>(zeile) else {
            return antwort(rpc_fehler(&Value::Null, -32700, "Parse error"));
        };
        let Some(o) = v.as_object() else {
            return antwort(rpc_fehler(&Value::Null, -32600, "Invalid Request"));
        };
        let Some(methode) = o.get("method").and_then(Value::as_str) else {
            // an answer of the harness to nothing the hub asked: ignored
            return Schritt::Antworten(Vec::new());
        };
        let Some(id) = o.get("id").cloned() else {
            if methode == "notifications/initialized" {
                self.initialisiert = true;
            }
            return Schritt::Antworten(Vec::new());
        };
        let params = o.get("params").cloned().unwrap_or(Value::Null);
        match methode {
            "initialize" => {
                let gefragt = params.get("protocolVersion").and_then(Value::as_str);
                let fassung = gefragt
                    .filter(|f| FASSUNGEN.contains(f))
                    .unwrap_or(PROTOKOLL);
                antwort(ergebnis(
                    &id,
                    json!({"capabilities": {"tools": {"listChanged": true}}, "protocolVersion": fassung,
                        "serverInfo": {"name": "werkbank-mcp-hub", "version": env!("CARGO_PKG_VERSION")}}),
                ))
            }
            "ping" => antwort(ergebnis(&id, json!({}))),
            "tools/list" => antwort(ergebnis(&id, json!({"tools": self.werkzeuge()}))),
            "tools/call" => self.aufruf_pruefen(id, &params),
            _ => antwort(rpc_fehler(&id, -32601, "Method not found")),
        }
    }

    /// Section 5, point 1: the name must be a free tool of the list read last.
    fn aufruf_pruefen(&self, id: Value, params: &Value) -> Schritt {
        let antwort = |v: Value| Schritt::Antworten(vec![v]);
        let Some(name) = params.get("name").and_then(Value::as_str) else {
            return antwort(rpc_fehler(&id, -32602, "Invalid params"));
        };
        let argumente = match params.get("arguments") {
            None | Some(Value::Null) => json!({}),
            Some(a) if a.is_object() => a.clone(),
            Some(_) => return antwort(rpc_fehler(&id, -32602, "Invalid params")),
        };
        let Some((server, werkzeug)) = name_trennen(name) else {
            return antwort(abgelehnt(&id, "hub.werkzeug_unbekannt"));
        };
        let Some(l) = self.listen.get(server) else {
            return antwort(abgelehnt(&id, "hub.werkzeug_unbekannt"));
        };
        if l.gesperrt.contains(werkzeug) {
            return antwort(abgelehnt(&id, "hub.werkzeug_gesperrt"));
        }
        let bekannt = l.frei.iter().any(|w| {
            w.name == werkzeug && name_am_harness(server, &w.name).as_deref() == Some(name)
        });
        if !bekannt {
            return antwort(abgelehnt(&id, "hub.werkzeug_unbekannt"));
        }
        Schritt::Aufrufen(Aufruf {
            id,
            server: server.to_owned(),
            werkzeug: werkzeug.to_owned(),
            argumente,
        })
    }
}

/// The outcome of a call: the line for the harness, and whether the list of the server must be read at once (section 4,
/// point 4: the server answered `-32601` or `-32602`).
#[derive(Debug, Clone, PartialEq)]
pub struct Ausgang {
    /// The JSON-RPC answer.
    pub antwort: Value,
    /// Read the list of the server anew.
    pub neu_lesen: bool,
}

/// Section 5, points 2 to 7: the course of one call. `jetzt` is the clock in ms since 1970; `warten` sleeps.
#[must_use]
pub fn aufrufen(
    halter: &dyn Halter,
    stelle: &dyn Stelle,
    start: &Start,
    a: &Aufruf,
    jetzt: &dyn Fn() -> i64,
    warten: &dyn Fn(Duration),
) -> Ausgang {
    let fertig = |antwort: Value| Ausgang {
        antwort,
        neu_lesen: false,
    };
    let nein = |code: &str| fertig(abgelehnt(&a.id, code));
    let text = vorschau(&a.server, &a.werkzeug, &a.argumente);
    let vorschau_sha256 = sha256_hex(text.as_bytes());
    let anfrage = json!({"argumente": a.argumente, "frist_ms": FRIST_MS, "person": start.person,
        "server": a.server, "sitzung": start.sitzung, "vorschau": text, "werkzeug": a.werkzeug});
    let antwort = match stelle.frage("mcp.anfragen", anfrage) {
        Ok(o) => o,
        Err(code) => return nein(&code),
    };
    let schein = match antwort.get("ergebnis").and_then(Value::as_str) {
        Some("lesend" | "ohne_freigabe") => None,
        Some("offen") => {
            let Some(kennung) = antwort.get("anfrage").and_then(Value::as_str) else {
                return nein("hub.stelle_fehler");
            };
            let bis = antwort
                .get("frist_bis_ms")
                .and_then(Value::as_i64)
                .unwrap_or(0);
            if let Err(code) = warten_auf_entscheidung(stelle, kennung, bis, jetzt, warten) {
                return nein(&code);
            }
            let einloesen = json!({"anfrage": kennung, "argumente": a.argumente, "server": a.server,
                "werkzeug": a.werkzeug});
            match stelle.frage("mcp.einloesen", einloesen) {
                Ok(o) if o.get("ergebnis").and_then(Value::as_str) == Some("eingeloest") => {
                    // OPEN 1: the point gives no ticket yet; without one the holder refuses (`halter.schein_fehlt`)
                    o.get("schein").cloned()
                }
                Ok(_) => return nein("hub.stelle_fehler"),
                Err(code) => return nein(&code),
            }
        }
        _ => return nein("hub.stelle_fehler"),
    };
    match halter.aufruf(a, &vorschau_sha256, schein.as_ref()) {
        Ok(e) => {
            let e = Value::Object(e);
            let groesse = kanonisch(&e).map_or(usize::MAX, |t| t.len());
            if u64::try_from(groesse).unwrap_or(u64::MAX) > start.daten_max {
                return nein("hub.daten_zu_gross");
            }
            fertig(ergebnis(&a.id, e))
        }
        Err(f) => Ausgang {
            antwort: abgelehnt(&a.id, &f.code),
            neu_lesen: matches!(f.mcp_code, Some(-32601 | -32602)),
        },
    }
}

/// Section 5, point 4: `mcp.stand` every [`TAKT_STAND`] until the request is decided.
fn warten_auf_entscheidung(
    stelle: &dyn Stelle,
    kennung: &str,
    bis: i64,
    jetzt: &dyn Fn() -> i64,
    warten: &dyn Fn(Duration),
) -> Result<(), String> {
    loop {
        if jetzt() > bis.saturating_add(NACHLAUF_MS) {
            return Err("hub.nicht_freigegeben".to_owned());
        }
        warten(TAKT_STAND);
        let o = stelle.frage("mcp.stand", json!({"anfrage": kennung}))?;
        match o.get("zustand").and_then(Value::as_str) {
            Some("offen") => {}
            Some("erteilt") => return Ok(()),
            Some("abgelehnt" | "abgelaufen" | "eingeloest") => {
                return Err("hub.nicht_freigegeben".to_owned());
            }
            _ => return Err("hub.stelle_fehler".to_owned()),
        }
    }
}

#[cfg(test)]
mod tests;
