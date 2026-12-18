//! Tests of the HTTP framing, the start arguments and a call through a socket of the model path.

use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use serde_json::json;

use super::{Modellstart, ProzessModellweg, anfrage_bytes, antwort_zerlegen, kopffeld};
use crate::Fehlercode;
use crate::chat::Modellweg;

static ZAEHLER: AtomicU32 = AtomicU32::new(0);

fn ordner() -> PathBuf {
    let n = ZAEHLER.fetch_add(1, Ordering::SeqCst);
    let p = std::env::temp_dir().join(format!("bm{}-{n}", std::process::id()));
    std::fs::create_dir_all(&p).expect("folder");
    p
}

fn start(programm: &Path, socket: &Path) -> Modellstart {
    Modellstart::openai_lokal(
        programm.to_path_buf(),
        socket.to_path_buf(),
        "lokal-l",
        "/var/protokoll".into(),
        "http://127.0.0.1:11434/v1",
        "lokal-beispiel/modell-a",
        "/etc/schluessel".into(),
    )
}

/// A server that answers one request with `antwort` and returns the bytes it read.
fn dienen(socket: &Path, antwort: Vec<u8>) -> std::thread::JoinHandle<Vec<u8>> {
    let hoerer = UnixListener::bind(socket).expect("bind");
    std::thread::spawn(move || {
        let (mut strom, _) = hoerer.accept().expect("accept");
        let mut gelesen = Vec::new();
        let mut puffer = [0u8; 4096];
        loop {
            let n = strom.read(&mut puffer).expect("read");
            gelesen.extend_from_slice(&puffer[..n]);
            if let Some(i) = gelesen.windows(4).position(|w| w == b"\r\n\r\n") {
                let kopf = String::from_utf8_lossy(&gelesen[..i]).to_ascii_lowercase();
                let laenge: usize = kopf
                    .split("content-length:")
                    .nth(1)
                    .and_then(|r| r.split("\r\n").next())
                    .and_then(|l| l.trim().parse().ok())
                    .unwrap_or(0);
                if gelesen.len() >= i + 4 + laenge {
                    break;
                }
            }
            assert!(n > 0, "the client closed early");
        }
        strom.write_all(&antwort).expect("write");
        gelesen
    })
}

fn antwort_200(body: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ntransfer-encoding: chunked\r\nConnection: close\r\n\r\n\
         {:x}\r\n{body}\r\n0\r\n\r\n",
        body.len()
    )
    .into_bytes()
}

#[test]
fn the_arguments_of_a_local_route_follow_the_contract_of_the_model_path() {
    let a: Vec<String> = start(Path::new("/p/modellweg"), Path::new("/s/m.sock"))
        .argumente()
        .expect("arguments")
        .into_iter()
        .map(|x| x.to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        a,
        vec![
            "--betriebsart",
            "openai-lokal",
            "--socket",
            "/s/m.sock",
            "--socket-rechte",
            "0600",
            "--sitzung",
            "braind-lokal-l",
            "--route",
            "lokal-l",
            "--protokoll",
            "/var/protokoll",
            "--ziel",
            "http://127.0.0.1:11434/v1",
            "--modell",
            "lokal-beispiel/modell-a",
            "--schluessel-datei",
            "/etc/schluessel",
        ]
    );
}

#[test]
fn a_route_that_is_no_key_or_makes_the_session_key_too_long_is_not_started() {
    let mut s = start(Path::new("/p/m"), Path::new("/s/m.sock"));
    s.route = "Lokal L".into();
    assert!(s.argumente().is_none());
    s.route = "a".repeat(60);
    assert!(s.argumente().is_none(), "braind- and 60 characters are 67");
    s.route = "a".repeat(57);
    assert!(s.argumente().is_some());
    assert_eq!(s.sitzung().expect("key").len(), 64);
}

#[test]
fn the_request_names_the_one_path_and_closes_the_connection() {
    let b = anfrage_bytes(b"{\"a\":1}");
    let t = String::from_utf8(b).expect("utf8");
    assert!(t.starts_with("POST /v1/chat/completions HTTP/1.1\r\n"));
    assert!(t.contains("Content-Length: 7\r\n") && t.contains("Connection: close\r\n"));
    assert!(t.ends_with("\r\n\r\n{\"a\":1}"));
    assert!(
        !t.contains("Authorization"),
        "the service never sends a key"
    );
}

#[test]
fn a_chunked_answer_is_read_and_a_cut_off_one_is_refused() {
    let (s, b) = antwort_zerlegen(&antwort_200("{\"x\":1}")).expect("answer");
    assert_eq!((s, b.as_slice()), (200, b"{\"x\":1}".as_slice()));
    let mehr =
        b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n3\r\nabc\r\n2\r\nde\r\n0\r\n\r\n";
    assert_eq!(antwort_zerlegen(mehr).expect("answer").1, b"abcde");
    for kaputt in [
        &b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n3\r\nabc\r\n"[..],
        b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n3\r\nabc\r\n0\r\n",
        b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n5\r\nabc\r\n0\r\n\r\n",
        b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\nzz\r\n",
        b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\nffffffffffffffff\r\n",
        b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n3\r\nabcXX0\r\n\r\n",
    ] {
        assert_eq!(
            antwort_zerlegen(kaputt).expect_err("an error"),
            Fehlercode::ModellFehler,
            "{}",
            String::from_utf8_lossy(kaputt)
        );
    }
}

#[test]
fn a_length_that_does_not_match_and_an_unknown_framing_are_refused() {
    let (s, b) =
        antwort_zerlegen(b"HTTP/1.1 404 Not Found\r\nContent-Length: 2\r\n\r\nno").expect("answer");
    assert_eq!((s, b.as_slice()), (404, b"no".as_slice()));
    for kaputt in [
        &b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nno"[..],
        b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\n\r\nno",
        b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\nContent-Length: 1\r\n\r\nn",
        b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\ntransfer-encoding: chunked\r\n\r\nn",
        b"HTTP/1.1 200 OK\r\ntransfer-encoding: gzip\r\n\r\nn",
        b"HTTP/1.0 200 OK\r\n\r\n",
        b"HTTP/1.1 2x0 OK\r\n\r\n",
        b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\n",
        b"",
    ] {
        assert_eq!(
            antwort_zerlegen(kaputt).expect_err("an error"),
            Fehlercode::ModellFehler,
            "{}",
            String::from_utf8_lossy(kaputt)
        );
    }
}

#[test]
fn a_header_field_is_found_by_name_without_regard_to_case_and_a_double_one_is_an_error() {
    let kopf = "HTTP/1.1 200 OK\r\nContent-Length: 5\r\nX-A: b\r\n\r\n";
    assert_eq!(kopffeld(kopf, "content-length"), Ok(Some("5")));
    assert_eq!(kopffeld(kopf, "x-b"), Ok(None));
    let doppelt = "HTTP/1.1 200 OK\r\nA: 1\r\na: 2\r\n\r\n";
    assert_eq!(kopffeld(doppelt, "a"), Err(Fehlercode::ModellFehler));
}

#[test]
fn a_call_sets_the_model_of_the_route_and_turns_streaming_off() {
    let w = ordner();
    let socket = w.join("m.sock");
    let faden = dienen(
        &socket,
        antwort_200("{\"choices\":[{\"message\":{\"content\":\"hallo\"}}]}"),
    );
    let p = ProzessModellweg::verbunden("lokal-l", "lokal-beispiel/modell-a", socket);
    assert_eq!(p.route(), "lokal-l");
    let a = p
        .rufe(&json!({"model": "fremdes-modell", "stream": true, "messages": []}))
        .expect("answer");
    assert_eq!(a["choices"][0]["message"]["content"], "hallo");
    let gelesen = String::from_utf8(faden.join().expect("thread")).expect("utf8");
    let koerper: serde_json::Value =
        serde_json::from_str(gelesen.split("\r\n\r\n").nth(1).expect("body")).expect("json");
    assert_eq!(
        koerper["model"], "lokal-beispiel/modell-a",
        "the model of the registry, never the asked one"
    );
    assert_eq!(koerper["stream"], false);
    std::fs::remove_dir_all(&w).expect("remove");
}

#[test]
fn the_status_of_the_model_path_decides_the_error() {
    for (status, erwartet) in [
        (503, Fehlercode::ModellwegStumm),
        (429, Fehlercode::ModellFehler),
        (403, Fehlercode::ModellFehler),
        (502, Fehlercode::ModellFehler),
    ] {
        let w = ordner();
        let socket = w.join("m.sock");
        let faden = dienen(
            &socket,
            format!("HTTP/1.1 {status} X\r\nContent-Length: 2\r\n\r\n{{}}").into_bytes(),
        );
        let p = ProzessModellweg::verbunden("lokal-l", "m", socket);
        assert_eq!(
            p.rufe(&json!({"messages": []})).expect_err("an error"),
            erwartet,
            "{status}"
        );
        faden.join().expect("thread");
        std::fs::remove_dir_all(&w).expect("remove");
    }
}

#[test]
fn a_body_that_is_no_json_and_a_request_that_is_no_object_are_errors() {
    let w = ordner();
    let socket = w.join("m.sock");
    let faden = dienen(&socket, antwort_200("kein json"));
    let p = ProzessModellweg::verbunden("lokal-l", "m", socket);
    assert_eq!(
        p.rufe(&json!({"messages": []})).expect_err("an error"),
        Fehlercode::ModellFehler
    );
    faden.join().expect("thread");
    assert_eq!(
        p.rufe(&json!([1])).expect_err("an error"),
        Fehlercode::ModellFehler
    );
    std::fs::remove_dir_all(&w).expect("remove");
}

#[test]
fn a_socket_nobody_listens_on_is_a_silent_model_path() {
    let w = ordner();
    let p = ProzessModellweg::verbunden("lokal-l", "m", w.join("nirgends.sock"));
    assert_eq!(
        p.rufe(&json!({"messages": []})).expect_err("an error"),
        Fehlercode::ModellwegStumm
    );
    std::fs::remove_dir_all(&w).expect("remove");
}

fn skript(ordner: &Path, inhalt: &str) -> PathBuf {
    let p = ordner.join("modellweg");
    std::fs::write(&p, format!("#!/bin/sh\n{inhalt}\n")).expect("script");
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).expect("mode");
    p
}

#[test]
fn a_model_path_is_started_after_its_readiness_line_and_ended_by_beenden() {
    let w = ordner();
    let prog = skript(&w, "echo '{\"bereit\":true}'\nexec sleep 30");
    let p = ProzessModellweg::starten(&start(&prog, &w.join("m.sock")), "m").expect("start");
    let pid = p
        .kind
        .lock()
        .expect("lock")
        .as_ref()
        .map(std::process::Child::id)
        .expect("child");
    p.beenden();
    let lebt = std::process::Command::new("kill")
        .arg("-0")
        .arg(pid.to_string())
        .stderr(std::process::Stdio::null())
        .status()
        .expect("kill")
        .success();
    assert!(!lebt);
    std::fs::remove_dir_all(&w).expect("remove");
}

#[test]
fn a_model_path_that_stays_silent_or_whose_program_is_missing_is_not_started() {
    let w = ordner();
    let stumm = skript(&w, "exec sleep 30");
    let r = ProzessModellweg::starten_mit_frist(
        &start(&stumm, &w.join("m.sock")),
        "m",
        Duration::from_millis(300),
    );
    assert_eq!(r.err(), Some(Fehlercode::ModellwegStumm));
    let fehlt = ProzessModellweg::starten(&start(&w.join("gibt-es-nicht"), &w.join("m.sock")), "m");
    assert_eq!(fehlt.err(), Some(Fehlercode::ModellwegStumm));
    let mut schlecht = start(&stumm, &w.join("m.sock"));
    schlecht.route = "A B".into();
    assert_eq!(
        ProzessModellweg::starten(&schlecht, "m").err(),
        Some(Fehlercode::ModellwegStumm)
    );
    std::fs::remove_dir_all(&w).expect("remove");
}

#[test]
fn a_model_path_is_reachable_while_its_socket_takes_a_connection() {
    let w = ordner();
    let socket = w.join("e.sock");
    let weg = ProzessModellweg::verbunden("lokal-l", "m", socket.clone());
    assert!(!weg.erreichbar(), "no socket yet");
    let hoerer = UnixListener::bind(&socket).expect("bind");
    assert!(weg.erreichbar());
    drop(hoerer);
    std::fs::remove_file(&socket).expect("remove");
    assert!(!weg.erreichbar(), "the socket is gone");
}
