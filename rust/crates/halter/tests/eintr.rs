//! A signal never ends a wait on the way to a target. The process stops once and goes on while a reader waits
//! (`frist::testhilfe::anhalten_und_fortsetzen`): under Linux every blocked read on a socket with a time limit then ends
//! with `EINTR` (signal(7)). The reader must wait on until the stand-in answers or closes.
//!
//! This file is its own test program, so the stop reaches no reader of another test; its tests run one after the
//! other (the lock of the test help).
// Linux only: no test with a stop runs on the Mac, and the effect is measured under Linux.
#![cfg(target_os = "linux")]

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use frist::testhilfe::{anhalten_und_fortsetzen, sperre};
use halter::code::Code;
use halter::konfig::Adresse;
use halter::ziel;

/// Time for the reader to block in its read before the stop.
const WARTEN: Duration = Duration::from_millis(300);

fn adresse(port: u16, tls: bool) -> Adresse {
    Adresse {
        host: "127.0.0.1".to_owned(),
        port,
        tls,
        kopf: "authorization".to_owned(),
        vorsatz: "Bearer ".to_owned(),
    }
}

/// The head of the answer (`ziel::kopf_lesen`): the stop comes while the reader waits for it, the head after the stop.
#[test]
fn ein_signal_beendet_das_warten_auf_den_kopf_nicht() {
    let gesperrt = sperre();
    let l = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = l.local_addr().expect("addr").port();
    let (los, warten) = mpsc::channel::<()>();
    let attrappe = thread::spawn(move || {
        let (mut s, _) = l.accept().expect("accept");
        let mut anfrage = Vec::new();
        let mut b = [0_u8; 1024];
        while !anfrage.windows(4).any(|f| f == b"\r\n\r\n") {
            let n = s.read(&mut b).expect("request");
            assert!(n > 0, "the request ended early");
            anfrage.extend_from_slice(&b[..n]);
        }
        warten.recv().expect("go");
        s.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\n\r\n")
            .expect("answer");
    });
    let leser = thread::spawn(move || -> Result<u16, Code> {
        let mut l = ziel::verbinden(&adresse(port, false))?;
        l.write_all(b"GET /v1/models HTTP/1.1\r\nhost: 127.0.0.1\r\n\r\n")
            .map_err(|_| Code::ZielFehler)?;
        let (k, _) = ziel::kopf_lesen(l.as_mut(), Duration::from_secs(10))?;
        Ok(k.status)
    });
    thread::sleep(WARTEN);
    anhalten_und_fortsetzen(&gesperrt).expect("stop and go on");
    los.send(()).expect("go");
    let status = leser.join().expect("reader");
    attrappe.join().expect("stand-in");
    assert_eq!(status, Ok(200), "a signal ended the wait for the head");
}

/// The TLS handshake (`ziel::verbinden` with `tls`): the stand-in takes the greeting and stays silent; the stop comes
/// while the handshake waits, and the stand-in closes only after it. The handshake fails, but not before the close.
#[test]
fn ein_signal_beendet_den_tls_handschlag_nicht() {
    let gesperrt = sperre();
    let l = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = l.local_addr().expect("addr").port();
    let (los, warten) = mpsc::channel::<()>();
    let zu = Arc::new(AtomicBool::new(false));
    let zu_attrappe = Arc::clone(&zu);
    let attrappe = thread::spawn(move || {
        let (mut s, _) = l.accept().expect("accept");
        let mut gruss = [0_u8; 512];
        let n = s.read(&mut gruss).expect("greeting");
        assert!(n > 0, "no greeting of the client");
        warten.recv().expect("go");
        zu_attrappe.store(true, Ordering::SeqCst);
        drop(s);
    });
    let leser = thread::spawn(move || {
        let fehler = ziel::verbinden(&adresse(port, true)).is_err();
        (fehler, zu.load(Ordering::SeqCst))
    });
    thread::sleep(WARTEN);
    anhalten_und_fortsetzen(&gesperrt).expect("stop and go on");
    thread::sleep(WARTEN);
    los.send(()).expect("go");
    let (fehler, nach_dem_schluss) = leser.join().expect("reader");
    attrappe.join().expect("stand-in");
    assert!(fehler, "a silent stand-in is no TLS server");
    assert!(
        nach_dem_schluss,
        "the handshake ended before the stand-in closed: a signal ended it"
    );
}
