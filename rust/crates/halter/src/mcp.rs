//! `mcp.aufruf` and `mcp.liste` to a remote server (sections 4, 15.3 and 15.4): the handshake of Streamable HTTP
//! (`initialize`, `notifications/initialized`, the request, `DELETE` of the session), each step its own HTTP request with
//! the token of the person in the head named in `halter.json`. The answer is the result object (or the tools of all
//! pages), or the number of a JSON-RPC error without the text of the server. An answer as `text/event-stream` is read up
//! to the first event with a JSON value.

use serde_json::{Map, Value, json};

use crate::code::Code;
use crate::geheim::Geheim;
use crate::json;
use crate::konfig::Server;
use crate::leck;
use crate::ziel::{self, FRIST_KOPF, Koerper};

/// Largest answer of a server in bytes.
pub const ANTWORT_MAX: usize = 33_554_432;

/// The outcome of a call.
#[derive(Debug, Clone, PartialEq)]
pub enum Ausgang {
    /// The result object.
    Ergebnis(Map<String, Value>),
    /// A JSON-RPC error with its number.
    Fehler(i64),
}

fn aus_text(text: &str, sse: bool) -> Option<Value> {
    if !sse {
        return json::streng_lesen(text.as_bytes());
    }
    let mut daten = String::new();
    for zeile in text.split('\n') {
        let zeile = zeile.strip_suffix('\r').unwrap_or(zeile);
        if let Some(d) = zeile.strip_prefix("data:") {
            daten.push_str(d.strip_prefix(' ').unwrap_or(d));
            daten.push('\n');
        } else if zeile.is_empty() && !daten.is_empty() {
            if let Some(w) = json::streng_lesen(daten.trim_end().as_bytes()) {
                return Some(w);
            }
            daten.clear();
        }
    }
    json::streng_lesen(daten.trim_end().as_bytes())
}

/// Appends one part of the body; more than [`ANTWORT_MAX`] bytes in all is `halter.ziel_fehler`.
///
/// # Errors
/// [`Code::ZielFehler`] above the limit.
pub fn anhaengen(alles: &mut Vec<u8>, teil: &[u8]) -> Result<(), Code> {
    alles.extend_from_slice(teil);
    if alles.len() > ANTWORT_MAX {
        return Err(Code::ZielFehler);
    }
    Ok(())
}

/// The outcome of the body of an answer.
#[must_use]
pub fn auswerten(text: &str, sse: bool) -> Option<Ausgang> {
    let w = aus_text(text, sse)?;
    let o = w.as_object()?;
    if o.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return None;
    }
    if let Some(e) = o.get("error") {
        let n = e.get("code")?.as_i64()?;
        return Some(Ausgang::Fehler(
            n.clamp(i64::from(i32::MIN), i64::from(i32::MAX)),
        ));
    }
    o.get("result")?.as_object().cloned().map(Ausgang::Ergebnis)
}

/// The protocol version of the handshake (section 15.3).
pub const PROTOKOLL: &str = "2025-06-18";

/// Most pages of `mcp.liste` (section 15.4); a 17th page is `halter.ziel_fehler`.
pub const SEITEN_MAX: usize = 16;

/// Longest value of `mcp-session-id` (section 15.3).
pub const SITZUNG_MAX: usize = 128;

/// `true` if `wert` is a session id of section 15.3: 1 to 128 characters `\x21` to `\x7e`.
#[must_use]
pub fn sitzung_gueltig(wert: &str) -> bool {
    (1..=SITZUNG_MAX).contains(&wert.len()) && wert.bytes().all(|b| (0x21..=0x7e).contains(&b))
}

/// One exchange with the server on its own connection: the head and the decoded body as text, and whether it is
/// `text/event-stream`.
struct Antwort {
    kopf: ziel::Antwortkopf,
    text: String,
    sse: bool,
}

/// The session of one op (section 15.3): the id the server gave, if any.
struct Sitzung<'a> {
    s: &'a Server,
    token: &'a Geheim,
    id: Option<String>,
}

impl<'a> Sitzung<'a> {
    /// Sends one request (`POST` with a JSON body, or `DELETE` without one) and reads the whole answer. After the
    /// handshake (`nach_initialize`) the request carries `mcp-protocol-version` and, if known, `mcp-session-id`.
    fn senden(
        &self,
        methode: &str,
        koerper: Option<&[u8]>,
        nach_initialize: bool,
    ) -> Result<Antwort, Code> {
        let mut kopf = Map::new();
        if koerper.is_some() {
            kopf.insert(
                "content-type".into(),
                Value::String("application/json".into()),
            );
            kopf.insert(
                "accept".into(),
                Value::String("application/json, text/event-stream".into()),
            );
        }
        if nach_initialize {
            kopf.insert(
                "mcp-protocol-version".into(),
                Value::String(PROTOKOLL.into()),
            );
            if let Some(id) = &self.id {
                kopf.insert("mcp-session-id".into(), Value::String(id.clone()));
            }
        }
        let anfrage = ziel::anfrage(
            methode,
            &self.s.pfad,
            &self.s.adresse,
            &kopf,
            self.token.bytes(),
            koerper,
            false,
        );
        let mut l = ziel::verbinden(&self.s.adresse)?;
        l.sockel()
            .schreibfrist(Some(FRIST_KOPF))
            .map_err(|_| Code::ZielFehler)?;
        std::io::Write::write_all(&mut l, &anfrage).map_err(|_| Code::ZielFehler)?;
        drop(anfrage);
        let (k, vorrat) = ziel::kopf_lesen(l.as_mut(), FRIST_KOPF)?;
        if k.komprimiert() {
            return Err(Code::ZielKomprimiert);
        }
        if !(200..300).contains(&k.status) {
            return Err(Code::ZielFehler);
        }
        let sse = k
            .wert("content-type")
            .is_some_and(|t| t.to_ascii_lowercase().starts_with("text/event-stream"));
        let mut koerper = Koerper::neu(l.as_mut(), &k, vorrat, methode)?;
        let mut alles = Vec::new();
        while let Some(b) = koerper.naechstes()? {
            anhaengen(&mut alles, &b)?;
        }
        let text = String::from_utf8(alles).map_err(|_| Code::ZielFehler)?;
        Ok(Antwort { kopf: k, text, sse })
    }

    /// Steps 1 and 2 of section 15.3: `initialize` with [`PROTOKOLL`], the session id kept, `notifications/initialized`.
    /// `Ok(Some(n))` is a JSON-RPC error of `initialize`.
    fn beginnen(s: &'a Server, token: &'a Geheim) -> Result<(Sitzung<'a>, Option<i64>), Code> {
        let mut sitzung = Sitzung { s, token, id: None };
        let init = json::kanonisch(&json!({
            "id": 1,
            "jsonrpc": "2.0",
            "method": "initialize",
            "params": {
                "capabilities": {},
                "clientInfo": {"name": "werkbank-halter", "version": "1"},
                "protocolVersion": PROTOKOLL,
            },
        }))
        .ok_or(Code::Intern)?;
        let a = sitzung.senden("POST", Some(init.as_bytes()), false)?;
        if let Some(id) = a.kopf.wert("mcp-session-id") {
            if !sitzung_gueltig(id) {
                return Err(Code::ZielFehler);
            }
            sitzung.id = Some(id.to_owned());
        }
        match auswerten(&a.text, a.sse).ok_or(Code::ZielFehler)? {
            Ausgang::Fehler(n) => {
                sitzung.beenden();
                return Ok((sitzung, Some(n)));
            }
            Ausgang::Ergebnis(e) => {
                if e.get("protocolVersion").and_then(Value::as_str) != Some(PROTOKOLL) {
                    sitzung.beenden();
                    return Err(Code::ZielFehler);
                }
            }
        }
        let note = json::kanonisch(&json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized",
        }))
        .ok_or(Code::Intern)?;
        if let Err(c) = sitzung.senden("POST", Some(note.as_bytes()), true) {
            sitzung.beenden();
            return Err(c);
        }
        Ok((sitzung, None))
    }

    /// Step 3: one request with its `id` and its answer.
    fn anfrage(&self, id: u64, methode: &str, params: &Value) -> Result<Ausgang, Code> {
        let koerper = json::kanonisch(&json!({
            "id": id,
            "jsonrpc": "2.0",
            "method": methode,
            "params": params,
        }))
        .ok_or(Code::Intern)?;
        let a = self.senden("POST", Some(koerper.as_bytes()), true)?;
        auswerten(&a.text, a.sse).ok_or(Code::ZielFehler)
    }

    /// Step 4: `DELETE` with a kept session id; its outcome changes nothing.
    fn beenden(&mut self) {
        if self.id.is_some() {
            let _ = self.senden("DELETE", None, true);
            self.id = None;
        }
    }
}

/// Sends `tools/call` with the handshake of section 15.3 and reads the answer. `werte` are all secrets held, for the
/// leak lock over the result.
///
/// # Errors
/// `halter.ziel_fehler`, `halter.ziel_komprimiert` or `halter.leck_gesperrt`.
pub fn aufrufen(
    s: &Server,
    werkzeug: &str,
    argumente: &Value,
    token: &Geheim,
    werte: &[Geheim],
) -> Result<Ausgang, Code> {
    let (mut sitzung, fehler) = Sitzung::beginnen(s, token)?;
    if let Some(n) = fehler {
        return Ok(Ausgang::Fehler(n));
    }
    let ausgang = sitzung.anfrage(
        2,
        "tools/call",
        &json!({"arguments": argumente, "name": werkzeug}),
    );
    sitzung.beenden();
    let ausgang = ausgang?;
    if let Ausgang::Ergebnis(e) = &ausgang {
        let bytes = json::kanonisch(&Value::Object(e.clone())).ok_or(Code::ZielFehler)?;
        if leck::trifft(werte, bytes.as_bytes()) {
            return Err(Code::LeckGesperrt);
        }
    }
    Ok(ausgang)
}

/// The outcome of `mcp.liste`.
#[derive(Debug, Clone, PartialEq)]
pub enum Liste {
    /// The objects of `result.tools` of all pages in their order, unchanged.
    Werkzeuge(Vec<Value>),
    /// A JSON-RPC error with its number.
    Fehler(i64),
}

/// One page of `tools/list`: its tools and the cursor of the next page.
///
/// # Errors
/// `halter.ziel_fehler` if `tools` is no list or `nextCursor` neither text nor `null`.
pub fn seite(e: &Map<String, Value>) -> Result<(Vec<Value>, Option<String>), Code> {
    let tools = e
        .get("tools")
        .and_then(Value::as_array)
        .ok_or(Code::ZielFehler)?;
    let weiter = match e.get("nextCursor") {
        None | Some(Value::Null) => None,
        Some(Value::String(c)) => Some(c.clone()),
        Some(_) => return Err(Code::ZielFehler),
    };
    Ok((tools.clone(), weiter))
}

/// `mcp.liste` (section 15.4): `tools/list` with the handshake of section 15.3, following `nextCursor` up to
/// [`SEITEN_MAX`] pages; all pages together at most [`ANTWORT_MAX`] bytes. `werte` are all secrets held, for the leak
/// lock over the whole list.
///
/// # Errors
/// `halter.ziel_fehler` (also for a 17th page), `halter.ziel_komprimiert` or `halter.leck_gesperrt`.
pub fn liste(s: &Server, token: &Geheim, werte: &[Geheim]) -> Result<Liste, Code> {
    let (mut sitzung, fehler) = Sitzung::beginnen(s, token)?;
    if let Some(n) = fehler {
        return Ok(Liste::Fehler(n));
    }
    let ergebnis = seiten(&sitzung);
    sitzung.beenden();
    let ergebnis = ergebnis?;
    if let Liste::Werkzeuge(w) = &ergebnis {
        let bytes = json::kanonisch(&Value::Array(w.clone())).ok_or(Code::ZielFehler)?;
        if leck::trifft(werte, bytes.as_bytes()) {
            return Err(Code::LeckGesperrt);
        }
    }
    Ok(ergebnis)
}

fn seiten(sitzung: &Sitzung<'_>) -> Result<Liste, Code> {
    let mut alle = Vec::new();
    let mut groesse = 0usize;
    let mut cursor: Option<String> = None;
    for n in 0..SEITEN_MAX {
        let params = match &cursor {
            Some(c) => json!({"cursor": c}),
            None => json!({}),
        };
        let id = 2 + u64::try_from(n).map_err(|_| Code::Intern)?;
        let e = match sitzung.anfrage(id, "tools/list", &params)? {
            Ausgang::Fehler(f) => return Ok(Liste::Fehler(f)),
            Ausgang::Ergebnis(e) => e,
        };
        let (tools, weiter) = seite(&e)?;
        groesse = groesse.saturating_add(
            json::kanonisch(&Value::Array(tools.clone()))
                .ok_or(Code::ZielFehler)?
                .len(),
        );
        if groesse > ANTWORT_MAX {
            return Err(Code::ZielFehler);
        }
        alle.extend(tools);
        match weiter {
            None => return Ok(Liste::Werkzeuge(alle)),
            Some(c) => cursor = Some(c),
        }
    }
    Err(Code::ZielFehler)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn antworten_lesen() {
        let e = auswerten(r#"{"id":1,"jsonrpc":"2.0","result":{"content":[]}}"#, false);
        assert!(matches!(e, Some(Ausgang::Ergebnis(_))));
        let f = auswerten(
            r#"{"error":{"code":-32603,"message":"token abc"},"id":1,"jsonrpc":"2.0"}"#,
            false,
        );
        assert_eq!(f, Some(Ausgang::Fehler(-32603)));
        let s = auswerten(
            "event: message\ndata: {\"id\":1,\"jsonrpc\":\"2.0\",\"result\":{}}\n\n",
            true,
        );
        assert!(matches!(s, Some(Ausgang::Ergebnis(_))));
        assert_eq!(auswerten(r#"{"id":1,"result":{}}"#, false), None);
        assert_eq!(auswerten(r#"{"jsonrpc":"2.0","result":[1]}"#, false), None);
    }

    /// Server-sent events: the data lines of one event form its data, also with another field between them; the first
    /// event whose data is JSON counts; a blank line without data ends nothing.
    #[test]
    fn ereignisse_des_stroms() {
        let zwischen =
            "data: {\"id\":1,\"jsonrpc\":\"2.0\",\ndata: \"result\":{\"a\":1}}\nid: 7\ndata: \n\n";
        assert_eq!(
            aus_text("data: {\"a\":\nevent: x\ndata: 1}\n\n", true),
            Some(serde_json::json!({"a": 1}))
        );
        assert!(matches!(
            auswerten(zwischen, true),
            Some(Ausgang::Ergebnis(_))
        ));
        assert_eq!(
            aus_text("data: {\"x\":1}\n\ndata: {\"y\":2}\n\n", true),
            Some(serde_json::json!({"x": 1}))
        );
        assert_eq!(
            aus_text("\n\r\ndata: {\"x\":1}\r\n\r\n", true),
            Some(serde_json::json!({"x": 1}))
        );
        assert_eq!(aus_text("data: kein json\n\n", true), None);
    }

    #[test]
    fn antwort_bis_zur_grenze() {
        let mut alles = Vec::new();
        assert_eq!(anhaengen(&mut alles, &vec![b'x'; ANTWORT_MAX - 1]), Ok(()));
        assert_eq!(anhaengen(&mut alles, b"y"), Ok(()));
        assert_eq!(alles.len(), ANTWORT_MAX);
        assert_eq!(anhaengen(&mut alles, b""), Ok(()));
        assert_eq!(anhaengen(&mut alles, b"z"), Err(Code::ZielFehler));
        let mut grob = Vec::new();
        assert_eq!(
            anhaengen(&mut grob, &vec![b'x'; ANTWORT_MAX + 5]),
            Err(Code::ZielFehler)
        );
    }
}
