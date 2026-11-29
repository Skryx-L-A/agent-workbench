//! The start identifier (contract section 19, Nachtrag 29.11.2026): `POST /starten` may carry the head `X-Start-Kennung` with 32
//! lower-case hex characters, made once by the page for one start. The bridge takes the same identifier only once within
//! [`FRIST`]: a repeat gets the same answer and reaches the service never. Only a decided answer is kept (200 and 422); after a
//! 502 or 504 the identifier is free again, and the repeat goes to the service, which decides for good (contract `dienst`).
//! While the first request still waits for the service, a repeat waits for its answer. The list holds at most
//! `start_kennungen_max` identifiers; a new one beyond that is refused (503, fail closed), a known one is still answered.

use std::collections::HashMap;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::fehler::Antwort;
use crate::verbindung::sperre;

/// How long the bridge keeps an identifier, counted from its first request.
pub(crate) const FRIST: Duration = Duration::from_secs(300);

/// The form of the head: exactly 32 lower-case hex characters.
pub(crate) fn form_gut(k: &[u8]) -> bool {
    k.len() == 32 && k.iter().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

#[derive(Debug)]
enum Zustand {
    Laeuft,
    Fertig(Antwort),
}

#[derive(Debug)]
struct Eintrag {
    seit: Instant,
    zustand: Zustand,
}

/// What a request with an identifier does.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Annahme {
    /// The first request: the caller passes it on and then calls [`Merker::fertig`] or [`Merker::verwerfen`].
    Neu,
    /// A repeat: this is the answer of the first request.
    Antwort(Antwort),
    /// A repeat whose first request did not end in time (the bridge answers 504 and keeps nothing).
    Zeit,
    /// The list is full: refused, nothing is passed on.
    Voll,
}

/// The identifiers of the bridge.
#[derive(Debug)]
pub(crate) struct Merker {
    karte: Mutex<HashMap<String, Eintrag>>,
    wach: Condvar,
    frist: Duration,
    grenze: usize,
}

impl Merker {
    pub(crate) fn neu(frist: Duration, grenze: usize) -> Self {
        Self {
            karte: Mutex::new(HashMap::new()),
            wach: Condvar::new(),
            frist,
            grenze,
        }
    }

    /// Takes the identifier `k`. A repeat while the first request runs waits until `bis` at the latest.
    pub(crate) fn annehmen(&self, k: &str, bis: Instant) -> Annahme {
        let mut karte = sperre(&self.karte);
        loop {
            let jetzt = Instant::now();
            let frist = self.frist;
            // an entry that still runs stays: its request ends within the time of the service
            karte.retain(|_, e| {
                matches!(e.zustand, Zustand::Laeuft) || jetzt.duration_since(e.seit) < frist
            });
            match karte.get(k).map(|e| &e.zustand) {
                Some(Zustand::Fertig(a)) => return Annahme::Antwort(a.clone()),
                Some(Zustand::Laeuft) => {
                    let rest = bis.saturating_duration_since(jetzt);
                    if rest.is_zero() {
                        return Annahme::Zeit;
                    }
                    karte = self
                        .wach
                        .wait_timeout(karte, rest)
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .0;
                }
                None if karte.len() >= self.grenze => return Annahme::Voll,
                None => {
                    karte.insert(
                        k.to_owned(),
                        Eintrag {
                            seit: jetzt,
                            zustand: Zustand::Laeuft,
                        },
                    );
                    return Annahme::Neu;
                }
            }
        }
    }

    /// The decided answer of the first request: every repeat within the time gets it.
    pub(crate) fn fertig(&self, k: &str, a: &Antwort) {
        if let Some(e) = sperre(&self.karte).get_mut(k) {
            e.zustand = Zustand::Fertig(a.clone());
        }
        self.wach.notify_all();
    }

    /// No decided answer (502, 504, a panic): the identifier is free again.
    pub(crate) fn verwerfen(&self, k: &str) {
        let mut karte = sperre(&self.karte);
        if matches!(karte.get(k).map(|e| &e.zustand), Some(Zustand::Laeuft)) {
            karte.remove(k);
        }
        drop(karte);
        self.wach.notify_all();
    }

    #[cfg(test)]
    fn alt_machen(&self, k: &str, um: Duration) {
        if let Some(e) = sperre(&self.karte).get_mut(k) {
            e.seit = e.seit.checked_sub(um).unwrap_or(e.seit);
        }
    }
}

/// Frees the identifier when the first request ends without [`Merker::fertig`], also by a panic.
pub(crate) struct Offen<'a> {
    pub(crate) merker: &'a Merker,
    pub(crate) kennung: &'a str,
    pub(crate) erledigt: bool,
}

impl Drop for Offen<'_> {
    fn drop(&mut self) {
        if !self.erledigt {
            self.merker.verwerfen(self.kennung);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;

    const K1: &str = "0123456789abcdef0123456789abcdef";
    const K2: &str = "fedcba9876543210fedcba9876543210";
    const K3: &str = "00000000000000000000000000000003";

    fn bald() -> Instant {
        Instant::now() + Duration::from_secs(5)
    }

    #[test]
    fn the_form_is_32_lower_case_hex() {
        assert!(form_gut(K1.as_bytes()));
        assert!(!form_gut(&K1.as_bytes()[..31]));
        assert!(!form_gut(format!("{K1}0").as_bytes()));
        assert!(!form_gut(K1.to_uppercase().as_bytes()));
        assert!(!form_gut(b"0123456789abcdef0123456789abcdeg"));
        assert!(!form_gut(b""));
    }

    #[test]
    fn a_repeat_gets_the_same_answer_and_another_identifier_is_new() {
        let m = Merker::neu(FRIST, 4);
        assert_eq!(m.annehmen(K1, bald()), Annahme::Neu);
        let a = Antwort::mit(200, "application/json", br#"{"sitzung": "s-1"}"#.to_vec());
        m.fertig(K1, &a);
        assert_eq!(m.annehmen(K1, bald()), Annahme::Antwort(a.clone()));
        assert_eq!(m.annehmen(K1, bald()), Annahme::Antwort(a));
        assert_eq!(m.annehmen(K2, bald()), Annahme::Neu);
    }

    #[test]
    fn a_refusal_is_kept_as_well() {
        let m = Merker::neu(FRIST, 4);
        assert_eq!(m.annehmen(K1, bald()), Annahme::Neu);
        let a = Antwort::mit(422, "application/json", br#"{"code": "x"}"#.to_vec());
        m.fertig(K1, &a);
        assert_eq!(m.annehmen(K1, bald()), Annahme::Antwort(a));
    }

    #[test]
    fn without_a_decided_answer_the_identifier_is_free_again() {
        let m = Merker::neu(FRIST, 4);
        assert_eq!(m.annehmen(K1, bald()), Annahme::Neu);
        m.verwerfen(K1);
        assert_eq!(m.annehmen(K1, bald()), Annahme::Neu);
        {
            let _o = Offen {
                merker: &m,
                kennung: K1,
                erledigt: false,
            };
        }
        assert_eq!(m.annehmen(K1, bald()), Annahme::Neu);
        let a = Antwort::leer(200);
        m.fertig(K1, &a);
        m.verwerfen(K1);
        assert_eq!(m.annehmen(K1, bald()), Annahme::Antwort(a));
    }

    #[test]
    fn a_repeat_waits_for_the_first_request() {
        let m = Arc::new(Merker::neu(FRIST, 4));
        assert_eq!(m.annehmen(K1, bald()), Annahme::Neu);
        let m2 = Arc::clone(&m);
        let wiederholung = thread::spawn(move || m2.annehmen(K1, bald()));
        thread::sleep(Duration::from_millis(100));
        let a = Antwort::mit(200, "application/json", br#"{"sitzung": "s-1"}"#.to_vec());
        m.fertig(K1, &a);
        assert_eq!(wiederholung.join().expect("thread"), Annahme::Antwort(a));
    }

    #[test]
    fn a_waiting_repeat_becomes_new_when_the_first_fails_and_ends_at_its_time() {
        let m = Arc::new(Merker::neu(FRIST, 4));
        assert_eq!(m.annehmen(K1, bald()), Annahme::Neu);
        let m2 = Arc::clone(&m);
        let wiederholung = thread::spawn(move || m2.annehmen(K1, bald()));
        thread::sleep(Duration::from_millis(100));
        m.verwerfen(K1);
        assert_eq!(wiederholung.join().expect("thread"), Annahme::Neu);
        let t = Instant::now();
        assert_eq!(
            m.annehmen(K1, Instant::now() + Duration::from_millis(200)),
            Annahme::Zeit
        );
        assert!(t.elapsed() >= Duration::from_millis(150));
    }

    #[test]
    fn after_the_time_the_identifier_is_new_and_the_full_list_fails_closed() {
        let m = Merker::neu(FRIST, 2);
        assert_eq!(m.annehmen(K1, bald()), Annahme::Neu);
        m.fertig(K1, &Antwort::leer(200));
        assert_eq!(m.annehmen(K2, bald()), Annahme::Neu);
        m.fertig(K2, &Antwort::leer(422));
        assert_eq!(m.annehmen(K3, bald()), Annahme::Voll);
        assert_eq!(m.annehmen(K1, bald()), Annahme::Antwort(Antwort::leer(200)));
        m.alt_machen(K1, FRIST);
        assert_eq!(m.annehmen(K1, bald()), Annahme::Neu);
        m.alt_machen(K2, Duration::from_secs(299));
        assert_eq!(m.annehmen(K3, bald()), Annahme::Voll);
        assert_eq!(m.annehmen(K2, bald()), Annahme::Antwort(Antwort::leer(422)));
    }
}
