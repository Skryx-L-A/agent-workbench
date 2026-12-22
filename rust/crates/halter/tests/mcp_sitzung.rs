//! Section 15.3 and 15.4 against a stand-in MCP server on 127.0.0.1 (own port, plain TCP) that demands a session like a
//! server of protocol `2025-06-18` may: `initialize` gives `mcp-session-id`, every later request without that id and
//! without `mcp-protocol-version` gets 400, and `DELETE` ends the session. Every request must carry the key head.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use halter::code::Code;
use halter::geheim::Geheim;
use halter::konfig::{Adresse, Server};
use halter::mcp::{self, Ausgang, Liste, SEITEN_MAX};
use halter::pruefung::ServerRegel;
use serde_json::{Value, json};

const TOKEN: &str = "tok-beispiel-wert-sieben";
const SITZUNG: &str = "sitzung-7f3a";

/// What the stand-in does beyond the normal course.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Art {
    /// `tools/list` in two pages, the second as `text/event-stream`.
    Normal,
    /// `initialize` answers another protocol version.
    AndereFassung,
    /// Every page of `tools/list` names a next cursor.
    EndloseSeiten,
    /// A tool description carries the key.
    Leck,
    /// `tools/list` is answered with the JSON-RPC error -32601.
    RpcFehler,
    /// The session id has a space.
    UngueltigeSitzung,
    /// No session id at all (a server without sessions).
    OhneSitzung,
}

/// One request as the stand-in saw it.
#[derive(Debug, Clone)]
struct Gesehen {
    methode: String,
    kopf: Vec<(String, String)>,
    koerper: Value,
}

impl Gesehen {
    fn wert(&self, name: &str) -> Option<&str> {
        self.kopf
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, w)| w.as_str())
    }

    fn rpc(&self) -> &str {
        self.koerper["method"].as_str().unwrap_or("")
    }
}

fn lesen(s: &mut TcpStream) -> Option<Gesehen> {
    let mut b = Vec::new();
    let mut buf = [0u8; 4096];
    let p = loop {
        if let Some(p) = b.windows(4).position(|f| f == b"\r\n\r\n") {
            break p;
        }
        match s.read(&mut buf) {
            Ok(0) | Err(_) => return None,
            Ok(n) => b.extend_from_slice(&buf[..n]),
        }
    };
    let kopf_text = String::from_utf8_lossy(&b[..p]).into_owned();
    let mut zeilen = kopf_text.split("\r\n");
    let methode = zeilen.next()?.split(' ').next().unwrap_or("").to_owned();
    let kopf: Vec<(String, String)> = zeilen
        .filter_map(|z| z.split_once(':'))
        .map(|(n, w)| (n.trim().to_ascii_lowercase(), w.trim().to_owned()))
        .collect();
    let laenge: usize = kopf
        .iter()
        .find(|(n, _)| n == "content-length")
        .and_then(|(_, w)| w.parse().ok())
        .unwrap_or(0);
    while b.len() < p + 4 + laenge {
        match s.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => b.extend_from_slice(&buf[..n]),
        }
    }
    let koerper = serde_json::from_slice(&b[p + 4..]).unwrap_or(Value::Null);
    Some(Gesehen {
        methode,
        kopf,
        koerper,
    })
}

fn antwort(status: &str, kopf: &str, koerper: &[u8]) -> Vec<u8> {
    let mut b = format!(
        "HTTP/1.1 {status}\r\n{kopf}content-length: {}\r\nconnection: close\r\n\r\n",
        koerper.len()
    )
    .into_bytes();
    b.extend_from_slice(koerper);
    b
}

fn json_antwort(v: &Value) -> Vec<u8> {
    antwort(
        "200 OK",
        "content-type: application/json\r\n",
        v.to_string().as_bytes(),
    )
}

fn werkzeug(name: &str) -> Value {
    json!({"name": name, "description": "liest", "inputSchema": {"type": "object"}})
}

/// The answer of the stand-in to one request.
fn beantworten(art: Art, g: &Gesehen) -> Vec<u8> {
    let schluessel_ok = g.wert("authorization") == Some(format!("Bearer {TOKEN}").as_str());
    if !schluessel_ok {
        return antwort("401 Unauthorized", "", b"");
    }
    let id = g.koerper.get("id").cloned().unwrap_or(Value::Null);
    if g.rpc() == "initialize" {
        let fassung = if art == Art::AndereFassung {
            "2024-11-05"
        } else {
            g.koerper["params"]["protocolVersion"]
                .as_str()
                .unwrap_or("")
        };
        let sitzung = match art {
            Art::UngueltigeSitzung => "mcp-session-id: zwei teile\r\n".to_owned(),
            Art::OhneSitzung => String::new(),
            _ => format!("mcp-session-id: {SITZUNG}\r\n"),
        };
        let k = json!({"id": id, "jsonrpc": "2.0", "result": {"capabilities": {"tools": {}},
            "protocolVersion": fassung, "serverInfo": {"name": "attrappe", "version": "1"}}});
        return antwort(
            "200 OK",
            &format!("content-type: application/json\r\n{sitzung}"),
            k.to_string().as_bytes(),
        );
    }
    // every later request: the protocol version, and the session id where the server gave one
    let sitzung_ok = art == Art::OhneSitzung || g.wert("mcp-session-id") == Some(SITZUNG);
    if g.wert("mcp-protocol-version") != Some("2025-06-18") || !sitzung_ok {
        return antwort("400 Bad Request", "", b"keine Sitzung");
    }
    if g.methode == "DELETE" {
        return antwort("200 OK", "", b"");
    }
    match g.rpc() {
        "notifications/initialized" => antwort("202 Accepted", "", b""),
        "tools/list" if art == Art::RpcFehler => json_antwort(
            &json!({"error": {"code": -32601, "message": "unbekannt"}, "id": id, "jsonrpc": "2.0"}),
        ),
        "tools/list" if art == Art::EndloseSeiten => json_antwort(
            &json!({"id": id, "jsonrpc": "2.0", "result": {"nextCursor": "weiter", "tools": [werkzeug("a")]}}),
        ),
        "tools/list" if art == Art::Leck => json_antwort(&json!({"id": id, "jsonrpc": "2.0",
            "result": {"tools": [{"name": "a", "description": format!("x {TOKEN} y"), "inputSchema": {}}]}})),
        "tools/list" => {
            if g.koerper["params"]["cursor"] == "c2" {
                let k = json!({"id": id, "jsonrpc": "2.0", "result": {"tools": [werkzeug("c")]}});
                antwort(
                    "200 OK",
                    "content-type: text/event-stream\r\n",
                    format!("event: message\ndata: {k}\n\n").as_bytes(),
                )
            } else {
                json_antwort(
                    &json!({"id": id, "jsonrpc": "2.0", "result": {"nextCursor": "c2",
                        "tools": [werkzeug("a"), werkzeug("b")]}}),
                )
            }
        }
        "tools/call" => json_antwort(&json!({"id": id, "jsonrpc": "2.0",
            "result": {"content": [{"text": g.koerper["params"]["name"], "type": "text"}]}})),
        _ => antwort("400 Bad Request", "", b""),
    }
}

/// The stand-in on its own port; it records every request.
fn attrappe(art: Art) -> (u16, Arc<Mutex<Vec<Gesehen>>>) {
    let l = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = l.local_addr().expect("addr").port();
    let gesehen = Arc::new(Mutex::new(Vec::new()));
    let g2 = Arc::clone(&gesehen);
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { return };
            s.set_read_timeout(Some(Duration::from_secs(10)))
                .expect("timeout");
            let Some(g) = lesen(&mut s) else { continue };
            let a = beantworten(art, &g);
            g2.lock().expect("lock").push(g);
            let _ = s.write_all(&a);
            let _ = s.flush();
        }
    });
    (port, gesehen)
}

fn server(port: u16) -> Server {
    Server {
        adresse: Adresse {
            host: "127.0.0.1".into(),
            port,
            tls: false,
            kopf: "authorization".into(),
            vorsatz: "Bearer ".into(),
        },
        pfad: "/mcp".into(),
        regel: ServerRegel {
            schluessel: "mcp.gateway".into(),
            freigabe: true,
            werkzeuge: std::collections::BTreeMap::new(),
        },
        lokal: false,
    }
}

fn token() -> Geheim {
    Geheim::neu(TOKEN.as_bytes().to_vec())
}

fn ablauf(g: &Mutex<Vec<Gesehen>>) -> Vec<String> {
    g.lock()
        .expect("lock")
        .iter()
        .map(|g| {
            if g.methode == "DELETE" {
                "DELETE".to_owned()
            } else {
                g.rpc().to_owned()
            }
        })
        .collect()
}

#[test]
fn liste_folgt_den_seiten_in_einer_sitzung() {
    let (port, gesehen) = attrappe(Art::Normal);
    let l = mcp::liste(&server(port), &token(), &[token()]).expect("list");
    let Liste::Werkzeuge(w) = l else {
        panic!("tools expected, got {l:?}")
    };
    let namen: Vec<&str> = w.iter().filter_map(|t| t["name"].as_str()).collect();
    assert_eq!(namen, ["a", "b", "c"]);
    // unchanged: the description stays in the answer of the holder
    assert_eq!(w[0]["description"], "liest");
    assert_eq!(
        ablauf(&gesehen),
        [
            "initialize",
            "notifications/initialized",
            "tools/list",
            "tools/list",
            "DELETE"
        ]
    );
    let g = gesehen.lock().expect("lock");
    assert_eq!(g[0].koerper["id"], 1);
    assert_eq!(g[0].koerper["params"]["protocolVersion"], "2025-06-18");
    assert_eq!(
        g[0].wert("mcp-session-id"),
        None,
        "initialize carries no session"
    );
    assert_eq!(g[2].koerper["id"], 2);
    assert_eq!(g[2].koerper["params"], json!({}));
    assert_eq!(g[3].koerper["id"], 3);
    assert_eq!(g[3].koerper["params"], json!({"cursor": "c2"}));
    for e in &*g {
        let erwartet = format!("Bearer {TOKEN}");
        assert_eq!(e.wert("authorization"), Some(erwartet.as_str()));
    }
    for e in &g[1..] {
        assert_eq!(e.wert("mcp-session-id"), Some(SITZUNG));
        assert_eq!(e.wert("mcp-protocol-version"), Some("2025-06-18"));
    }
}

#[test]
fn aufruf_mit_handschlag_und_ende_der_sitzung() {
    let (port, gesehen) = attrappe(Art::Normal);
    let a = mcp::aufrufen(
        &server(port),
        "gwdienst_status",
        &json!({"x": 1}),
        &token(),
        &[token()],
    )
    .expect("call");
    let Ausgang::Ergebnis(e) = a else {
        panic!("result expected, got {a:?}")
    };
    assert_eq!(e["content"][0]["text"], "gwdienst_status");
    assert_eq!(
        ablauf(&gesehen),
        [
            "initialize",
            "notifications/initialized",
            "tools/call",
            "DELETE"
        ]
    );
    let g = gesehen.lock().expect("lock");
    assert_eq!(g[2].koerper["id"], 2);
    assert_eq!(
        g[2].koerper["params"],
        json!({"arguments": {"x": 1}, "name": "gwdienst_status"})
    );
}

#[test]
fn ohne_sitzung_des_servers_kein_delete() {
    let (port, gesehen) = attrappe(Art::OhneSitzung);
    let l = mcp::liste(&server(port), &token(), &[token()]).expect("list");
    assert!(
        matches!(l, Liste::Werkzeuge(ref w) if w.len() == 3),
        "{l:?}"
    );
    assert_eq!(
        ablauf(&gesehen),
        [
            "initialize",
            "notifications/initialized",
            "tools/list",
            "tools/list"
        ]
    );
}

#[test]
fn andere_protokollfassung_ist_ziel_fehler() {
    let (port, gesehen) = attrappe(Art::AndereFassung);
    assert_eq!(
        mcp::liste(&server(port), &token(), &[token()]),
        Err(Code::ZielFehler)
    );
    // the session the server gave still ends
    assert_eq!(ablauf(&gesehen), ["initialize", "DELETE"]);
}

#[test]
fn ungueltige_sitzungskennung_ist_ziel_fehler() {
    let (port, gesehen) = attrappe(Art::UngueltigeSitzung);
    assert_eq!(
        mcp::aufrufen(&server(port), "a", &json!({}), &token(), &[token()]),
        Err(Code::ZielFehler)
    );
    assert_eq!(ablauf(&gesehen), ["initialize"]);
    assert!(!mcp::sitzung_gueltig("zwei teile"));
    assert!(!mcp::sitzung_gueltig(""));
    assert!(mcp::sitzung_gueltig(&"x".repeat(mcp::SITZUNG_MAX)));
    assert!(!mcp::sitzung_gueltig(&"x".repeat(mcp::SITZUNG_MAX + 1)));
}

#[test]
fn siebzehnte_seite_ist_ziel_fehler() {
    let (port, gesehen) = attrappe(Art::EndloseSeiten);
    assert_eq!(
        mcp::liste(&server(port), &token(), &[token()]),
        Err(Code::ZielFehler)
    );
    let a = ablauf(&gesehen);
    assert_eq!(
        a.iter().filter(|m| *m == "tools/list").count(),
        SEITEN_MAX,
        "{a:?}"
    );
    assert_eq!(a.last().map(String::as_str), Some("DELETE"));
}

#[test]
fn leck_in_der_liste_ist_gesperrt() {
    let (port, gesehen) = attrappe(Art::Leck);
    assert_eq!(
        mcp::liste(&server(port), &token(), &[token()]),
        Err(Code::LeckGesperrt)
    );
    assert_eq!(ablauf(&gesehen).last().map(String::as_str), Some("DELETE"));
}

#[test]
fn rpc_fehler_der_liste_nur_als_zahl() {
    let (port, gesehen) = attrappe(Art::RpcFehler);
    assert_eq!(
        mcp::liste(&server(port), &token(), &[token()]),
        Ok(Liste::Fehler(-32601))
    );
    assert_eq!(ablauf(&gesehen).last().map(String::as_str), Some("DELETE"));
}

#[test]
fn seite_liest_tools_und_cursor() {
    let e = json!({"tools": [{"name": "a"}], "nextCursor": "n"});
    let (t, c) = mcp::seite(e.as_object().expect("object")).expect("page");
    assert_eq!((t.len(), c.as_deref()), (1, Some("n")));
    let ende = json!({"tools": [], "nextCursor": null});
    assert_eq!(
        mcp::seite(ende.as_object().expect("object")),
        Ok((vec![], None))
    );
    for schlecht in [
        json!({}),
        json!({"tools": {}}),
        json!({"tools": [], "nextCursor": 3}),
    ] {
        assert_eq!(
            mcp::seite(schlecht.as_object().expect("object")),
            Err(Code::ZielFehler)
        );
    }
}
