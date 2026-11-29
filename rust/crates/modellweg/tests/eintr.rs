//! A signal never ends a wait of the model path (mode 1 and the way to the target). The process stops once and goes on
//! while a reader waits (`frist::testhilfe::anhalten_und_fortsetzen`): under Linux every blocked read on a socket with
//! a time limit then ends with `EINTR` (signal(7)). The reader must wait on until the other side sends or closes.
//!
//! This file is its own test program, so the stop reaches no reader of another test; its tests run one after the
//! other (the lock of the test help).
// Linux only: no test with a stop runs on the Mac, and the effect is measured under Linux.
#![cfg(target_os = "linux")]

mod gemeinsam;

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use frist::testhilfe::{anhalten_und_fortsetzen, sperre};
use gemeinsam::{Antwort, MODELL, SCHLUESSEL, Skript, Wegwerf, anfrage, dienst, koerper, post};
use modellweg::tls::SystemTls;
use modellweg::ziel::{FRISTEN, NetzVerbinder, Verbinder};

/// Time for the reader to block in its read before the stop, and after it.
const WARTEN: Duration = Duration::from_millis(300);

/// The answer of a stand-in target.
const ANTWORT: &[u8] =
    b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n{}";

/// Reads one request with its body (`content-length` in any case) from `s`.
fn anfrage_lesen(s: &mut TcpStream) {
    let mut puf = Vec::new();
    let mut b = [0_u8; 4096];
    let ende = loop {
        if let Some(e) = puf.windows(4).position(|f| f == b"\r\n\r\n") {
            break e;
        }
        let n = s.read(&mut b).expect("request");
        assert!(n > 0, "the request ended early");
        puf.extend_from_slice(&b[..n]);
    };
    let kopf = String::from_utf8_lossy(&puf[..ende]).to_ascii_lowercase();
    let laenge: usize = kopf
        .lines()
        .find_map(|z| z.strip_prefix("content-length:"))
        .and_then(|w| w.trim().parse().ok())
        .unwrap_or(0);
    while puf.len() < ende + 4 + laenge {
        let n = s.read(&mut b).expect("body");
        assert!(n > 0, "the body ended early");
        puf.extend_from_slice(&b[..n]);
    }
}

/// A stand-in target on the loopback for one connection: it reads the request (when `lesen`), waits for the go and
/// then sends `antwort` and closes. Returns its address, the go and its thread.
fn attrappe(
    lesen: bool,
    antwort: &'static [u8],
) -> (SocketAddr, mpsc::Sender<()>, thread::JoinHandle<()>) {
    let l = TcpListener::bind("127.0.0.1:0").expect("bind");
    let adresse = l.local_addr().expect("addr");
    let (los, warten) = mpsc::channel::<()>();
    let faden = thread::spawn(move || {
        let (mut s, _) = l.accept().expect("accept");
        if lesen {
            anfrage_lesen(&mut s);
        }
        warten.recv().expect("go");
        s.write_all(antwort).expect("answer");
    });
    (adresse, los, faden)
}

/// The harness (`dienst.rs`, the limit of the harness): the head of the request comes in two parts, the stop between
/// them. The request goes on to the target and its answer back.
#[test]
fn ein_signal_beendet_das_lesen_der_anfrage_nicht() {
    let gesperrt = sperre();
    let w = Wegwerf::neu("eintr-harness");
    let d = dienst(
        &w,
        "https://modelle.example.invalid/v1",
        MODELL,
        SCHLUESSEL,
        Box::new(Skript::ok()),
    );
    let (mut harness, modellweg) = UnixStream::pair().expect("pair");
    let dd = Arc::clone(&d);
    let faden = thread::spawn(move || dd.bediene(modellweg));
    let roh = post(&koerper("Hallo"), "");
    harness.write_all(&roh[..10]).expect("first part");
    thread::sleep(WARTEN);
    anhalten_und_fortsetzen(&gesperrt).expect("stop and go on");
    harness.write_all(&roh[10..]).expect("second part");
    harness
        .shutdown(std::net::Shutdown::Write)
        .expect("half close");
    let mut antwort = Vec::new();
    harness.read_to_end(&mut antwort).expect("answer");
    faden.join().expect("service");
    let a = Antwort::lies(&antwort);
    assert_eq!(
        (a.status, a.koerper.as_slice()),
        (200, &b"{}"[..]),
        "a signal ended the read of the request: {}",
        String::from_utf8_lossy(&antwort)
    );
}

/// The head of the answer of the target (`ziel.rs`, the limit after the connection): the stop comes while the model
/// path waits for it, the answer after the stop. The finding was 502 `mw.ziel_nicht_erreichbar` here.
#[test]
fn ein_signal_beendet_das_warten_auf_das_ziel_nicht() {
    let gesperrt = sperre();
    let (adresse, los, ziel) = attrappe(true, ANTWORT);
    let w = Wegwerf::neu("eintr-ziel");
    let verbinder = NetzVerbinder::neu(vec![adresse], "127.0.0.1".to_owned(), None, FRISTEN);
    let d = dienst(
        &w,
        &format!("http://127.0.0.1:{}/v1", adresse.port()),
        MODELL,
        SCHLUESSEL,
        Box::new(verbinder),
    );
    let harness = thread::spawn(move || anfrage(&d, &post(&koerper("Hallo"), "")));
    thread::sleep(WARTEN);
    anhalten_und_fortsetzen(&gesperrt).expect("stop and go on");
    los.send(()).expect("go");
    let antwort = harness.join().expect("harness");
    ziel.join().expect("stand-in");
    let a = Antwort::lies(&antwort);
    assert_eq!(
        (a.status, a.koerper.as_slice()),
        (200, &b"{}"[..]),
        "a signal ended the wait for the target: {}",
        String::from_utf8_lossy(&antwort)
    );
}

/// The TLS handshake to the target (`ziel.rs`, the limit of connecting): the stand-in takes the greeting and stays
/// silent; the stop comes while the handshake waits, and the stand-in closes only after it. The connection fails, but
/// not before the close.
#[test]
fn ein_signal_beendet_den_tls_handschlag_nicht() {
    let gesperrt = sperre();
    let l = TcpListener::bind("127.0.0.1:0").expect("bind");
    let adresse = l.local_addr().expect("addr");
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
    let tls = SystemTls::neu().expect("tls");
    let verbinder = NetzVerbinder::neu(
        vec![adresse],
        "modelle.example.invalid".to_owned(),
        Some(Box::new(tls)),
        FRISTEN,
    );
    let leser = thread::spawn(move || {
        let fehler = verbinder.verbinde().is_none();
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

/// The limit of a switched connection (`ziel.rs`, `lesefrist`, which the tunnel sets to its round): one read with that
/// limit, the stop while it waits, the bytes after the stop.
#[test]
fn ein_signal_beendet_ein_lesen_mit_der_lesefrist_nicht() {
    let gesperrt = sperre();
    let (adresse, los, ziel) = attrappe(false, b"abc");
    let verbinder = NetzVerbinder::neu(vec![adresse], "127.0.0.1".to_owned(), None, FRISTEN);
    let v = verbinder.verbinde().expect("connection");
    (v.lesefrist)(Some(Duration::from_secs(5)));
    let mut strom = v.strom;
    let leser = thread::spawn(move || {
        let mut b = [0_u8; 16];
        strom
            .read(&mut b)
            .map(|n| b[..n].to_vec())
            .map_err(|e| e.kind())
    });
    thread::sleep(WARTEN);
    anhalten_und_fortsetzen(&gesperrt).expect("stop and go on");
    los.send(()).expect("go");
    let gelesen = leser.join().expect("reader");
    ziel.join().expect("stand-in");
    assert_eq!(gelesen, Ok(b"abc".to_vec()), "a signal ended the read");
}

/// The client of the holder (`halter.rs`, `Klient`): a read of an answer with its limit through `frist::Strom`. Stops
/// that come faster than the limit must neither end the wait early nor stretch it: the read ends as a passed deadline
/// (`Ok(None)`) about at its limit. A read that starts again with the whole limit after each `EINTR` waits as long as the
/// stops go on.
#[test]
fn ein_signal_verlaengert_das_warten_auf_den_halter_nicht() {
    let gesperrt = sperre();
    let (a, _halter) = UnixStream::pair().expect("pair");
    let k = modellweg::halter::Klient::auf(a);
    k.frist(Some(Duration::from_millis(300))).expect("limit");
    let (tx, rx) = mpsc::channel();
    let leser = thread::spawn(move || {
        let mut k = k;
        let t = std::time::Instant::now();
        let r = k.zeile_oder_nichts().map(|z| z.is_some());
        tx.send((r, t.elapsed())).expect("result");
    });
    let beginn = std::time::Instant::now();
    let ergebnis = loop {
        if let Ok(e) = rx.try_recv() {
            break e;
        }
        assert!(
            beginn.elapsed() < Duration::from_secs(3),
            "the read of the client outlasted its limit while the stops went on"
        );
        anhalten_und_fortsetzen(&gesperrt).expect("stop and go on");
    };
    leser.join().expect("reader");
    let (r, dauer) = ergebnis;
    assert_eq!(r, Ok(false), "no line came, the deadline passed");
    assert!(dauer < Duration::from_millis(1500), "{dauer:?}");
}
