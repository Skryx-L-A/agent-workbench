//! The client side of the measurement of the real service `wb-halter` in the Windows VM (holder contract, section 2.2a,
//! "Dienstlauf"). Ignored by default: they need the service running with a `halter.json` whose `konten` holds the SID of the
//! account that runs the test, so they run only in a clone of the VM that is thrown away, with
//! `cargo test -p halter --test dienst_windows -- --ignored --test-threads=1 <name>`. Each prints one line `GEMESSEN`.
#![cfg(windows)]
// the measured lines go to stderr
#![allow(clippy::print_stderr)]

use std::io::{Read, Write};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// A connection to the pipe of the service, which must belong to `NT SERVICE\wb-halter`.
fn verbinden() -> Result<peerkanal::Verbindung, peerkanal::Fehler> {
    let v = peerkanal::ClientVorgabe {
        name: peerkanal::Kanalname::neu(halter::start_windows::PIPE).expect("name"),
        erwartet: peerkanal::Erwartet::Windows {
            sid: peerkanal::Sid::dienst("wb-halter").expect("SID of the service"),
        },
        frist: Duration::from_secs(10),
        unix_ordner: None,
    };
    peerkanal::verbinden(&v)
}

/// One answer line, `None` at the end or after the deadline of the connection.
fn eine(c: &mut peerkanal::Verbindung) -> Option<Value> {
    let mut z = Vec::new();
    let mut b = [0u8; 1];
    loop {
        match c.read(&mut b) {
            Ok(1) if b[0] == b'\n' => return serde_json::from_slice(&z).ok(),
            Ok(1) => z.push(b[0]),
            _ => return None,
        }
    }
}

/// The peer measurement of the service, 100 times: each connection passes the list of `peerkanal` (the service read the hello,
/// then measured the token of the client) and gets the answer of a person to `schluessel.vorhanden`. Run with and without
/// `SeImpersonatePrivilege` in the required privileges of the service.
#[test]
#[ignore = "VM: needs the running service wb-halter with the own SID in konten"]
fn vm_dienst_peer() {
    let mut verbunden = 0;
    let mut ok = 0;
    let mut fehler = Vec::new();
    for i in 0..100 {
        match verbinden() {
            Ok(mut c) => {
                verbunden += 1;
                c.lesefrist(Some(Duration::from_secs(10)));
                let mut z = halter::json::kanonisch(
                    &json!({"fassung": 1, "id": i, "name": "anmeldung.copilot", "op": "schluessel.vorhanden"}),
                )
                .expect("canonical")
                .into_bytes();
                z.push(b'\n');
                let _ = c.write_all(&z);
                match eine(&mut c) {
                    Some(a) if a["ok"] == json!(true) && a["id"] == json!(i) => ok += 1,
                    a => fehler.push(format!("{i}:{a:?}")),
                }
            }
            Err(e) => fehler.push(format!("{i}:{}", e.code)),
        }
    }
    eprintln!(
        "GEMESSEN vm_dienst_peer verbunden={verbunden}/100 ok={ok}/100 fehler={}",
        fehler.iter().take(3).cloned().collect::<Vec<_>>().join(";")
    );
    assert_eq!(ok, 100);
}

/// One connection that never sends a line, held open while the block stops the service: the line tells after how many ms the
/// service closed it (at most the stop deadline of 8000 ms after the stop, section 2.2a), or that it was still open after 40 s.
#[test]
#[ignore = "VM: needs the running service wb-halter with the own SID in konten; the block stops the service meanwhile"]
fn vm_dienst_offen() {
    let mut c = verbinden().expect("connection");
    c.lesefrist(Some(Duration::from_secs(40)));
    eprintln!("GEMESSEN vm_dienst_offen verbunden=ja");
    let beginn = Instant::now();
    let mut b = [0u8; 1];
    let aus = c.read(&mut b);
    eprintln!(
        "GEMESSEN vm_dienst_offen ende_nach_ms={} lesen={}",
        beginn.elapsed().as_millis(),
        match aus {
            Ok(0) => "ende".to_owned(),
            Ok(n) => format!("bytes={n}"),
            Err(e) => format!("fehler={:?}", e.kind()),
        }
    );
}
