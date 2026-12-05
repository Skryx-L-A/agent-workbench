//! `frist::verbinden` gives each try the time left divided by the number of addresses still to try, so the last address gets
//! all the time that is left. The test makes that visible with an address that never answers: the whole time passes at the
//! last address only when its share is the rest, not a part of it.

use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

/// TEST-NET-1 (RFC 5737): nothing answers there, so a try ends only at its limit.
const SCHWARZ: &str = "192.0.2.1:9";

fn adresse(text: &str) -> SocketAddr {
    text.parse().expect("address")
}

/// Whether a try at `SCHWARZ` lasts to its limit here. A host that refuses it at once (no route) cannot show the share.
fn schwarz_haelt_bis_zur_grenze() -> bool {
    let grenze = Duration::from_millis(200);
    let t = Instant::now();
    let r = TcpStream::connect_timeout(&adresse(SCHWARZ), grenze);
    r.is_err() && t.elapsed() >= Duration::from_millis(150)
}

#[test]
fn the_last_address_gets_all_the_time_left_after_earlier_tries_failed_at_once() {
    if !schwarz_haelt_bis_zur_grenze() {
        return;
    }
    // port 0 never takes a connection: the try fails at once and gives its share on
    let schlecht = adresse("127.0.0.1:0");
    let frist = Duration::from_millis(900);
    for adressen in [
        vec![schlecht, adresse(SCHWARZ)],
        vec![schlecht, schlecht, adresse(SCHWARZ)],
    ] {
        let t0 = Instant::now();
        let fehler = frist::verbinden(&adressen, t0 + frist).expect_err("no answer");
        let dauer = t0.elapsed();
        assert_ne!(fehler.kind(), std::io::ErrorKind::InvalidInput);
        // the last try had the whole rest (about 900 ms), not a third or a fifth of it
        assert!(
            dauer >= Duration::from_millis(700),
            "{} addresses: {dauer:?}",
            adressen.len()
        );
        assert!(dauer <= frist + Duration::from_millis(300), "{dauer:?}");
    }
}
