//! The adapter on real sockets with signals. Readers on TCP and Unix sockets with a read limit wait for one byte per round;
//! each reader through [`frist::Strom`] must get every byte and never an error, and the same readers on the bare socket
//! show what the adapter hides.
//!
//! - The counter probe: [`frist::testhilfe::anhalten_und_fortsetzen`] stops the process and lets it go on after each
//!   round, with one child at a time. Every blocked bare reader then sees `EINTR` (signal(7)); the test is red when they
//!   see none.
//! - The case of the finding: a bounded source of children ([`frist::testhilfe::Kinderquelle`]: 4 threads, at most 2000
//!   children each, at most 4 at the same time, each child waited for) runs during the rounds. Under Linux a child that
//!   ends while its thread is still in `posix_spawn` can give a reader `EINTR`; with 4 children at the same time that is
//!   rare (0 in 10 runs, measured), so this test counts the bare readers and does not require an `EINTR`.
//!
//! This file is its own test program, so the signals never reach the readers of another test; its tests with children run
//! one after the other (the lock of the test help).
// Linux only: no test with children runs on the Mac (order of 29.11.2026), and the effects are measured under Linux.
#![cfg(target_os = "linux")]
// One line on standard error with the counts, as the proof of each run.
#![allow(clippy::print_stderr)]

use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::net::{UnixDatagram, UnixStream};
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use frist::testhilfe::{self, HOECHSTENS, Kinderquelle};
use frist::{Datagramm, Strom};

/// Threads of the source of children.
const FAEDEN: usize = 4;
/// Most children per thread.
const JE: u64 = 2000;
/// Rounds with the source of children, one byte per connection each.
const RUNDEN: u64 = 150;
/// Rounds with a stop and go on of the process after each.
const STOPP_RUNDEN: u64 = 12;
/// The pause between two rounds of the writer.
const TAKT: Duration = Duration::from_millis(8);
/// The limit of each read on a bare socket, and the end of the whole run for the adapter: far more than the run needs.
const GRENZE: Duration = Duration::from_secs(20);

/// What one reader saw until the end of its connection.
#[derive(Debug, Default, Clone, Copy)]
struct Zaehlung {
    bytes: u64,
    unterbrochen: u64,
    andere: u64,
}

/// Reads `r` one byte at a time until its end; an `EINTR` is counted and read again, any other fault ends the reader.
fn lesen(mut r: impl Read) -> Zaehlung {
    let mut z = Zaehlung::default();
    let mut b = [0_u8; 1];
    loop {
        match r.read(&mut b) {
            Ok(0) => return z,
            Ok(_) => z.bytes += 1,
            Err(e) if e.kind() == ErrorKind::Interrupted => z.unterbrochen += 1,
            Err(_) => {
                z.andere += 1;
                return z;
            }
        }
    }
}

/// A connected TCP pair on the loopback: the side of the reader and the side of the writer.
fn tcp() -> (TcpStream, TcpStream) {
    let hoerer = TcpListener::bind("127.0.0.1:0").expect("bind");
    let s = TcpStream::connect(hoerer.local_addr().expect("addr")).expect("connect");
    let (drin, _) = hoerer.accept().expect("accept");
    (s, drin)
}

/// The counts of the readers through the adapter (`mit`) and on the bare socket (`ohne`).
struct Ergebnis {
    mit: Vec<Zaehlung>,
    ohne: Vec<Zaehlung>,
}

impl Ergebnis {
    fn unterbrochen(&self) -> u64 {
        self.ohne.iter().map(|z| z.unterbrochen).sum()
    }

    /// Every reader through the adapter got every byte with no error; every bare reader got every byte after the
    /// interruptions it counted.
    fn pruefen(&self, runden: u64) {
        for z in &self.mit {
            assert_eq!(
                (z.bytes, z.unterbrochen, z.andere),
                (runden, 0, 0),
                "{:?}",
                self.mit
            );
        }
        for z in &self.ohne {
            assert_eq!((z.bytes, z.andere), (runden, 0), "{:?}", self.ohne);
        }
    }
}

/// Two TCP and two Unix readers through the adapter and as many on the bare socket, `runden` rounds of one byte each;
/// `zwischen` runs after each round, while every reader waits for the next byte.
fn runden_lesen(runden: u64, mut zwischen: impl FnMut()) -> Ergebnis {
    let ende = Instant::now() + GRENZE;
    let mut schreiber: Vec<Box<dyn Write + Send>> = Vec::new();
    let mut mit: Vec<JoinHandle<Zaehlung>> = Vec::new();
    let mut ohne: Vec<JoinHandle<Zaehlung>> = Vec::new();
    for _ in 0..2 {
        let (s, w) = tcp();
        mit.push(thread::spawn(move || lesen(Strom::neu(s, ende))));
        schreiber.push(Box::new(w));
        let (s, w) = UnixStream::pair().expect("pair");
        mit.push(thread::spawn(move || lesen(Strom::neu(s, ende))));
        schreiber.push(Box::new(w));
        let (s, w) = tcp();
        s.set_read_timeout(Some(GRENZE)).expect("limit");
        ohne.push(thread::spawn(move || lesen(s)));
        schreiber.push(Box::new(w));
        let (s, w) = UnixStream::pair().expect("pair");
        s.set_read_timeout(Some(GRENZE)).expect("limit");
        ohne.push(thread::spawn(move || lesen(s)));
        schreiber.push(Box::new(w));
    }
    for _ in 0..runden {
        for w in &mut schreiber {
            w.write_all(b"x").expect("write");
        }
        thread::sleep(TAKT);
        zwischen();
    }
    // the end of every connection ends its reader
    drop(schreiber);
    let fertig = |h: Vec<JoinHandle<Zaehlung>>| -> Vec<Zaehlung> {
        h.into_iter().map(|h| h.join().expect("reader")).collect()
    };
    Ergebnis {
        mit: fertig(mit),
        ohne: fertig(ohne),
    }
}

#[test]
fn a_stop_of_the_process_never_ends_a_read_through_the_adapter() {
    let gesperrt = testhilfe::sperre();
    let t = Instant::now();
    let e = runden_lesen(STOPP_RUNDEN, || {
        testhilfe::anhalten_und_fortsetzen(&gesperrt).expect("stop and go on");
    });
    eprintln!(
        "stopps={STOPP_RUNDEN} spitze={} dauer_ms={} mit={:?} ohne={:?} ohne_unterbrochen={}",
        testhilfe::spitze(),
        t.elapsed().as_millis(),
        e.mit,
        e.ohne,
        e.unterbrochen()
    );
    e.pruefen(STOPP_RUNDEN);
    // the counter probe: the bare socket sees the signal, so the test can see what the adapter hides
    assert!(
        e.unterbrochen() > 0,
        "the bare socket saw no EINTR: {:?}",
        e.ohne
    );
}

/// The same proof for a datagram socket ([`Datagramm`]): one reader through the adapter and one on the bare socket, a
/// datagram of one byte per round and a stop and go on of the process after each; an empty datagram ends both readers
/// (a read of it gives 0, the end of [`lesen`]).
#[test]
fn a_stop_of_the_process_never_ends_a_read_of_a_datagram_through_the_adapter() {
    let gesperrt = testhilfe::sperre();
    let ende = Instant::now() + GRENZE;
    let (s_mit, w_mit) = UnixDatagram::pair().expect("pair");
    let (s_ohne, w_ohne) = UnixDatagram::pair().expect("pair");
    s_ohne.set_read_timeout(Some(GRENZE)).expect("limit");
    let mit = thread::spawn(move || lesen(Strom::neu(Datagramm(&s_mit), ende)));
    let ohne = thread::spawn(move || lesen(Datagramm(&s_ohne)));
    for _ in 0..STOPP_RUNDEN {
        w_mit.send(b"x").expect("send");
        w_ohne.send(b"x").expect("send");
        thread::sleep(TAKT);
        testhilfe::anhalten_und_fortsetzen(&gesperrt).expect("stop and go on");
    }
    w_mit.send(b"").expect("end");
    w_ohne.send(b"").expect("end");
    let mit = mit.join().expect("reader");
    let ohne = ohne.join().expect("reader");
    eprintln!("datagramm stopps={STOPP_RUNDEN} mit={mit:?} ohne={ohne:?}");
    assert_eq!(
        (mit.bytes, mit.unterbrochen, mit.andere),
        (STOPP_RUNDEN, 0, 0),
        "{mit:?}"
    );
    assert_eq!((ohne.bytes, ohne.andere), (STOPP_RUNDEN, 0), "{ohne:?}");
    // the counter probe: the bare datagram socket sees the signal
    assert!(
        ohne.unterbrochen > 0,
        "the bare socket saw no EINTR: {ohne:?}"
    );
}

#[test]
fn children_of_other_threads_never_end_a_read_through_the_adapter() {
    let quelle = Kinderquelle::starten(FAEDEN, JE);
    let t = Instant::now();
    let e = runden_lesen(RUNDEN, || {});
    let kinder = quelle.beenden();
    eprintln!(
        "kinder={kinder} spitze={} dauer_ms={} mit={:?} ohne={:?} ohne_unterbrochen={}",
        testhilfe::spitze(),
        t.elapsed().as_millis(),
        e.mit,
        e.ohne,
        e.unterbrochen()
    );
    assert!(kinder > 0, "no child started");
    // 4 threads that start 2000 children each reach 4 children at the same time, and never more
    assert_eq!(testhilfe::spitze(), HOECHSTENS);
    e.pruefen(RUNDEN);
}

#[test]
fn the_source_of_children_is_bounded_holds_the_lock_and_leaves_nothing_behind() {
    // more threads than allowed: the source starts 4; few children each: it ends by itself after them
    let q = Kinderquelle::starten(9, 5);
    assert_eq!(q.faeden(), HOECHSTENS);
    // a second taker of the lock waits until the source has ended
    let (tx, rx) = mpsc::channel();
    let warter = thread::spawn(move || {
        let _g = testhilfe::sperre();
        let _ = tx.send(Instant::now());
    });
    let bis = Instant::now() + Duration::from_secs(10);
    while q.gestartet() < 20 && Instant::now() < bis {
        thread::sleep(Duration::from_millis(5));
    }
    thread::sleep(Duration::from_millis(50));
    assert!(
        rx.try_recv().is_err(),
        "the lock was free while the source ran"
    );
    let vor_ende = Instant::now();
    let n = q.beenden();
    let frei_ab = rx
        .recv_timeout(Duration::from_secs(10))
        .expect("lock after the end");
    warter.join().expect("waiter");
    assert!(frei_ab >= vor_ende);
    assert_eq!(n, 20, "each thread runs exactly its children");
    // with the lock held, no other test of this program starts a source meanwhile
    let g = testhilfe::sperre();
    assert_eq!(testhilfe::laufend(), 0);
    let spitze = testhilfe::spitze();
    assert!(spitze > 0 && spitze <= HOECHSTENS, "{spitze}");
    drop(g);
    // a source dropped before its children are done stops its threads and waits for them
    let q = Kinderquelle::starten(2, 100_000);
    let bis = Instant::now() + Duration::from_secs(10);
    while q.gestartet() == 0 && Instant::now() < bis {
        thread::sleep(Duration::from_millis(5));
    }
    assert!(q.gestartet() > 0);
    assert_eq!(testhilfe::laufend(), 2);
    drop(q);
    let g = testhilfe::sperre();
    assert_eq!(testhilfe::laufend(), 0);
    assert!(testhilfe::spitze() <= HOECHSTENS);
    drop(g);
}
