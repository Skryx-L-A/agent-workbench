//! A read with a time limit that `EINTR` interrupts (29.11.2026). Under Linux a stop and go on of the process
//! (`frist::testhilfe::anhalten_und_fortsetzen`) ends every read with a time limit with `EINTR`, in every thread; so does
//! the end of a child of another thread (`frist::testhilfe::Kinderquelle`; measured 29.11.2026: 263 and 286 of 1000
//! embeddings without a vector while eight threads started children). An answer that comes a little later must still
//! arrive, and an interrupted read must cost no try: one connection of the stand-in per embedding.
//!
//! An own test program: the stop and go on reaches every thread of the process, and no other test runs here meanwhile.
//! Only under Linux: there the signal interrupts the read, and the Mac runs no loop of children (29.11.2026).

#![cfg(target_os = "linux")]

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use frist::testhilfe::{Kinderquelle, anhalten_und_fortsetzen, sperre};
use rangkern::embed::Embedder;

/// The body of every answer: one vector.
const KOERPER: &str = r#"{"embeddings":[[0.5,0.25]]}"#;

/// A stand-in on 127.0.0.1 that reads each request (head and body), waits `ms` milliseconds and answers 200 with
/// [`KOERPER`]; it counts the connections. Its own reads have no time limit, so the kernel restarts them after a signal.
struct Attrappe {
    url: String,
    verbindungen: Arc<AtomicUsize>,
    halt: Arc<AtomicBool>,
    faden: Option<JoinHandle<()>>,
}

impl Attrappe {
    fn starten(ms: u64) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let url = format!(
            "http://127.0.0.1:{}",
            listener.local_addr().expect("addr").port()
        );
        listener.set_nonblocking(true).expect("nonblocking");
        let verbindungen = Arc::new(AtomicUsize::new(0));
        let halt = Arc::new(AtomicBool::new(false));
        let (zahl, ende) = (Arc::clone(&verbindungen), Arc::clone(&halt));
        let faden = thread::spawn(move || {
            while !ende.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut strom, _)) => {
                        zahl.fetch_add(1, Ordering::SeqCst);
                        let _ = strom.set_nonblocking(false);
                        if anfrage_lesen(&mut strom) {
                            thread::sleep(Duration::from_millis(ms));
                            let _ = write!(
                                strom,
                                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{KOERPER}",
                                KOERPER.len()
                            );
                        }
                    }
                    Err(_) => thread::sleep(Duration::from_millis(2)),
                }
            }
        });
        Self {
            url,
            verbindungen,
            halt,
            faden: Some(faden),
        }
    }

    fn verbindungen(&self) -> usize {
        self.verbindungen.load(Ordering::SeqCst)
    }
}

impl Drop for Attrappe {
    fn drop(&mut self) {
        self.halt.store(true, Ordering::Relaxed);
        if let Some(f) = self.faden.take() {
            let _ = f.join();
        }
    }
}

/// Reads the head and the body of one request; `false` when the connection ended before.
fn anfrage_lesen(strom: &mut impl Read) -> bool {
    let mut daten = Vec::new();
    let mut stueck = [0_u8; 4096];
    loop {
        if let Some(kopf) = daten.windows(4).position(|w| w == b"\r\n\r\n") {
            let text = String::from_utf8_lossy(&daten[..kopf]).to_ascii_lowercase();
            let laenge: usize = text
                .lines()
                .find_map(|z| z.strip_prefix("content-length:"))
                .and_then(|v| v.trim().parse().ok())
                .unwrap_or(0);
            if daten.len() >= kopf + 4 + laenge {
                return true;
            }
        }
        match strom.read(&mut stueck) {
            Ok(0) | Err(_) => return false,
            Ok(n) => daten.extend_from_slice(&stueck[..n]),
        }
    }
}

#[test]
fn an_embedding_survives_a_stop_and_go_on_of_the_process_with_one_try() {
    let gesperrt = sperre();
    let attrappe = Attrappe::starten(300);
    let embedder = Embedder::new(&attrappe.url, "m", "k", 5000).expect("loopback");
    let vektor = thread::scope(|t| {
        t.spawn(|| {
            thread::sleep(Duration::from_millis(100));
            anhalten_und_fortsetzen(&gesperrt).expect("stop and go on");
        });
        embedder.embed("q")
    });
    assert_eq!(vektor, Some(vec![0.5, 0.25]));
    assert_eq!(
        attrappe.verbindungen(),
        1,
        "a try was spent on an interrupted read"
    );
}

#[test]
fn embeddings_arrive_with_one_try_each_while_other_threads_start_children() {
    let attrappe = Attrappe::starten(20);
    let embedder = Embedder::new(&attrappe.url, "m", "k", 5000).expect("loopback");
    let quelle = Kinderquelle::starten(4, 100_000);
    let runden = 200;
    let verloren = (0..runden)
        .filter(|_| embedder.embed("q") != Some(vec![0.5, 0.25]))
        .count();
    drop(quelle);
    assert_eq!(verloren, 0, "vectors lost to an interrupted read");
    assert_eq!(
        attrappe.verbindungen(),
        runden,
        "a try was spent on an interrupted read"
    );
}
