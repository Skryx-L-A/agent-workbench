//! The wait for the receipt ([`super::quittung_abwarten`]) against scripted reads: only exactly the 9 bytes count, the
//! wait never reads more than one byte past them, and it never waits longer than its time limit.

use std::cell::RefCell;
use std::time::{Duration, Instant};

use super::{Gelesen, QUITTUNG, QUITTUNG_FRIST, Quittung, quittung_abwarten};

/// One step of a scripted connection: bytes, the passing of the time limit, or the end.
#[derive(Clone)]
enum Schritt {
    Bytes(&'static [u8]),
    Frist,
    Ende,
}

/// Runs the wait against `schritte` and returns its result and the sizes of the buffers it offered.
fn abwarten(schritte: &[Schritt]) -> (Quittung, Vec<usize>) {
    let rest = RefCell::new(schritte.to_vec());
    let groessen = RefCell::new(Vec::new());
    let q = quittung_abwarten(
        |puffer, _bleibt| {
            groessen.borrow_mut().push(puffer.len());
            let mut r = rest.borrow_mut();
            if r.is_empty() {
                return Gelesen::Frist;
            }
            match r.remove(0) {
                Schritt::Bytes(b) => {
                    let n = b.len().min(puffer.len());
                    puffer[..n].copy_from_slice(&b[..n]);
                    if n < b.len() {
                        r.insert(0, Schritt::Bytes(&b[n..]));
                    }
                    Gelesen::Daten(n)
                }
                Schritt::Frist => Gelesen::Frist,
                Schritt::Ende => Gelesen::Ende,
            }
        },
        Duration::from_secs(5),
    );
    (q, groessen.into_inner())
}

#[test]
fn the_receipt_is_exactly_nine_bytes_and_the_limit_five_seconds() {
    assert_eq!(QUITTUNG, b"quittung\n");
    assert_eq!(QUITTUNG.len(), 9);
    assert_eq!(QUITTUNG_FRIST, Duration::from_secs(5));
}

#[test]
fn exactly_the_receipt_counts_also_in_pieces() {
    assert_eq!(abwarten(&[Schritt::Bytes(b"quittung\n")]).0, Quittung::Da);
    assert_eq!(
        abwarten(&[Schritt::Bytes(b"quit"), Schritt::Bytes(b"tung\n")]).0,
        Quittung::Da
    );
    let einzeln: Vec<Schritt> = (0..9)
        .map(|i| Schritt::Bytes(&b"quittung\n"[i..=i]))
        .collect();
    assert_eq!(abwarten(&einzeln).0, Quittung::Da);
}

/// Other bytes, more bytes in the same read and bytes without the line end are no receipt; the wait ends at the first
/// byte that is no beginning of the receipt.
#[test]
fn wrong_bytes_are_no_receipt() {
    for falsch in [
        &b"Quittung\n"[..],
        b"quittung\r\n",
        b"quittung \n",
        b"quittung\nx",
        b"abgelehnt stelle_nicht_erreichbar\n",
        b"laeuft\n",
        b"\n",
    ] {
        assert_eq!(
            abwarten(&[Schritt::Bytes(falsch)]).0,
            Quittung::Falsch,
            "{falsch:?}"
        );
    }
    // a wrong first byte ends the wait after one read, even if the right bytes would follow
    let (q, groessen) = abwarten(&[Schritt::Bytes(b"x"), Schritt::Bytes(b"quittung\n")]);
    assert_eq!(q, Quittung::Falsch);
    assert_eq!(groessen, [10]);
}

/// Fewer bytes are no receipt: the end of the connection or the time limit before the ninth byte.
#[test]
fn fewer_bytes_are_no_receipt() {
    assert_eq!(abwarten(&[Schritt::Ende]).0, Quittung::Ende);
    assert_eq!(
        abwarten(&[Schritt::Bytes(b"quittung"), Schritt::Ende]).0,
        Quittung::Ende
    );
    assert_eq!(abwarten(&[Schritt::Frist]).0, Quittung::Frist);
    assert_eq!(
        abwarten(&[Schritt::Bytes(b"quitt"), Schritt::Frist]).0,
        Quittung::Frist
    );
}

/// A read never offers more than the receipt and one byte, so no line of any length is read; a long text gives one read.
#[test]
fn a_read_asks_for_at_most_ten_bytes() {
    let lang: &'static [u8] = &[b'q'; 4096];
    let (q, groessen) = abwarten(&[Schritt::Bytes(lang)]);
    assert_eq!(q, Quittung::Falsch);
    assert_eq!(groessen, [QUITTUNG.len() + 1]);
    let (q, groessen) = abwarten(&[Schritt::Bytes(b"quit"), Schritt::Bytes(b"tung\n")]);
    assert_eq!(q, Quittung::Da);
    assert_eq!(groessen, [10, 6]);
}

/// The wait ends after its time limit even when each read waits as long as it may: the reads get the time left, and the
/// sum stays at the limit.
#[test]
fn the_wait_ends_at_its_limit() {
    let frist = Duration::from_millis(200);
    let anfang = Instant::now();
    let q = quittung_abwarten(
        |_puffer, bleibt| {
            assert!(bleibt <= frist, "{bleibt:?}");
            std::thread::sleep(bleibt.min(Duration::from_millis(50)));
            Gelesen::Frist
        },
        frist,
    );
    assert_eq!(q, Quittung::Frist);
    assert!(anfang.elapsed() < Duration::from_secs(2));
    // a connection that is quiet in pieces: each read returns early with a byte, the whole wait still ends at the limit
    let anfang = Instant::now();
    let mut erst = true;
    let q = quittung_abwarten(
        |puffer, bleibt| {
            std::thread::sleep(bleibt.min(Duration::from_millis(30)));
            if std::mem::take(&mut erst) {
                puffer[0] = b'q';
                Gelesen::Daten(1)
            } else {
                Gelesen::Frist
            }
        },
        frist,
    );
    assert_eq!(q, Quittung::Frist);
    assert!(anfang.elapsed() < Duration::from_secs(2));
    // no time at all: no read
    let q = quittung_abwarten(|_, _| panic!("no read without time"), Duration::ZERO);
    assert_eq!(q, Quittung::Frist);
}

/// A read that claims more bytes than it was offered, or 0 bytes as data, ends the wait as an end of the connection.
#[test]
fn a_read_out_of_form_is_the_end() {
    assert_eq!(
        quittung_abwarten(|_, _| Gelesen::Daten(11), QUITTUNG_FRIST),
        Quittung::Ende
    );
    assert_eq!(
        quittung_abwarten(|_, _| Gelesen::Daten(0), QUITTUNG_FRIST),
        Quittung::Ende
    );
}
