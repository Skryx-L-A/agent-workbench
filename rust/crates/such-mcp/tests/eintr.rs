//! A read with a time limit that `EINTR` interrupts (29.11.2026). Under Linux a stop and go on of the process
//! (`frist::testhilfe::anhalten_und_fortsetzen`) ends every read with a time limit with `EINTR`, in every thread; so does
//! the end of a child of another thread (`frist::testhilfe::Kinderquelle`). An answer that comes a little later must still
//! arrive.
//!
//! An own test program: the stop and go on reaches every thread of the process, and no other test runs here meanwhile.
//! Only under Linux: there the signal interrupts the read, and the Mac runs no loop of children (29.11.2026).

#![cfg(target_os = "linux")]

mod gemeinsam;

use std::io::Write;
use std::thread;
use std::time::Duration;

use frist::testhilfe::{Kinderquelle, anhalten_und_fortsetzen, sperre};
use gemeinsam::{StandIn, Wegwerf};
use such_mcp::suche::{Befrager, UnixSocket};

/// A stand-in that answers `a` after `ms` milliseconds.
fn spaet(wegwerf: &Wegwerf, ms: u64) -> (std::path::PathBuf, StandIn) {
    let pfad = wegwerf.pfad("s.sock");
    let stand_in = StandIn::start(&pfad, move |_, mut strom| {
        thread::sleep(Duration::from_millis(ms));
        let _ = strom.write_all(b"a\n");
    });
    (pfad, stand_in)
}

#[test]
fn the_answer_arrives_while_the_process_is_stopped_and_goes_on() {
    let gesperrt = sperre();
    let wegwerf = Wegwerf::neu("anhalten");
    let (pfad, _stand_in) = spaet(&wegwerf, 300);
    let socket = UnixSocket::mit_grenzen(&pfad, Duration::from_secs(5), 1000);
    let antwort = thread::scope(|t| {
        t.spawn(|| {
            thread::sleep(Duration::from_millis(100));
            anhalten_und_fortsetzen(&gesperrt).expect("stop and go on");
        });
        socket.frage("x")
    });
    assert_eq!(
        antwort,
        Ok("a".to_owned()),
        "the answer was lost to an interrupted read"
    );
}

#[test]
fn an_answer_arrives_while_other_threads_start_children() {
    let wegwerf = Wegwerf::neu("kinder");
    let (pfad, _stand_in) = spaet(&wegwerf, 20);
    let socket = UnixSocket::mit_grenzen(&pfad, Duration::from_secs(5), 1000);
    let quelle = Kinderquelle::starten(4, 100_000);
    let verloren = (0..200)
        .filter(|_| socket.frage("x") != Ok("a".to_owned()))
        .count();
    drop(quelle);
    assert_eq!(verloren, 0, "answers lost to an interrupted read");
}
