//! The start identifier of `Starten` (DI12 point 3, Nachtrag 29.11.2026): the event may carry `kennung`, 32 lower-case hex
//! characters that the page makes once for one start. The service takes the same identifier only once within [`FRIST`]: a repeat
//! gets the same answer (`Gestartet` with the same session or the same `Ablehnung`) and starts nothing. A repeat while the first
//! start still runs waits and gets the answer of the first. The service is the last place that decides: it is the one that starts.
//! The list holds at most `lauf.start_kennungen_max` identifiers (256); a new one beyond that is refused (`starts_voll`, fail closed),
//! a known one is still answered. An identifier whose start has not answered yet never expires.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::starten::Abgelehnt;

/// How long the service keeps an answered identifier, counted from the first `Starten`.
pub(crate) const FRIST: Duration = Duration::from_secs(300);
/// The most identifiers at once, and the default of `lauf.start_kennungen_max`.
pub(crate) const MAX: usize = 256;

/// The form of `kennung`: a text of exactly 32 lower-case hex characters.
pub(crate) fn form_gut(v: &Value) -> bool {
    v.as_str()
        .is_some_and(|k| k.len() == 32 && k.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
}

/// The answer of a start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Ausgang {
    /// `Gestartet` with this session.
    Gestartet(String),
    /// `Ablehnung` with this refusal.
    Abgelehnt(Abgelehnt),
}

#[derive(Debug)]
enum Zustand {
    /// The start runs; the viewers that sent the same identifier since then wait for its answer.
    Offen(Vec<u64>),
    Fertig(Ausgang),
}

/// What `Starten` with an identifier does.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Annahme {
    /// The first: the service starts, and the answer goes through [`Starts::beantwortet`].
    Neu,
    /// The start of this identifier still runs: the viewer gets its answer later.
    Warten,
    /// A repeat of an answered start: this answer again.
    Antwort(Ausgang),
    /// The list is full.
    Voll,
}

/// The identifiers of the service.
#[derive(Debug)]
pub(crate) struct Starts {
    karte: HashMap<String, (Instant, Zustand)>,
    frist: Duration,
    grenze: usize,
}

impl Starts {
    pub(crate) fn neu(grenze: usize) -> Self {
        Self {
            karte: HashMap::new(),
            frist: FRIST,
            grenze,
        }
    }

    /// The same list with another time an identifier is kept (`lauf.start_kennungen_frist_ms`, test mode only).
    pub(crate) fn mit_frist(mut self, frist: Duration) -> Self {
        self.frist = frist;
        self
    }

    /// `Starten` with the identifier `k` from viewer `nr` at `jetzt`.
    pub(crate) fn annehmen(&mut self, k: &str, nr: u64, jetzt: Instant) -> Annahme {
        let frist = self.frist;
        self.karte.retain(|_, (seit, z)| {
            matches!(z, Zustand::Offen(_)) || jetzt.saturating_duration_since(*seit) < frist
        });
        let voll = self.karte.len() >= self.grenze;
        match self.karte.get_mut(k) {
            Some((_, Zustand::Fertig(a))) => Annahme::Antwort(a.clone()),
            Some((_, Zustand::Offen(warten))) => {
                warten.push(nr);
                Annahme::Warten
            }
            None if voll => Annahme::Voll,
            None => {
                self.karte
                    .insert(k.to_owned(), (jetzt, Zustand::Offen(Vec::new())));
                Annahme::Neu
            }
        }
    }

    /// The next viewer that waits for the start of `k` (it takes the start over when the first viewer is gone).
    pub(crate) fn naechster(&mut self, k: &str) -> Option<u64> {
        match self.karte.get_mut(k) {
            Some((_, Zustand::Offen(w))) if !w.is_empty() => Some(w.remove(0)),
            _ => None,
        }
    }

    /// The start of `k` ended without an answer (nobody waits for it): the identifier is free again.
    pub(crate) fn freigeben(&mut self, k: &str) {
        if matches!(self.karte.get(k), Some((_, Zustand::Offen(_)))) {
            self.karte.remove(k);
        }
    }

    /// The answer of the first start of `k`: kept, and the viewers that waited for it are returned (they get the same answer).
    pub(crate) fn beantwortet(&mut self, k: &str, a: Ausgang) -> Vec<u64> {
        let Some((_, z)) = self.karte.get_mut(k) else {
            return Vec::new();
        };
        let warten = match z {
            Zustand::Offen(w) => std::mem::take(w),
            Zustand::Fertig(_) => Vec::new(),
        };
        *z = Zustand::Fertig(a);
        warten
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const K1: &str = "0123456789abcdef0123456789abcdef";
    const K2: &str = "fedcba9876543210fedcba9876543210";
    const K3: &str = "00000000000000000000000000000003";

    #[test]
    fn die_form_ist_32_kleine_hexzeichen() {
        assert!(form_gut(&json!(K1)));
        assert!(!form_gut(&json!(&K1[..31])));
        assert!(!form_gut(&json!(format!("{K1}0"))));
        assert!(!form_gut(&json!(K1.to_uppercase())));
        assert!(!form_gut(&json!("0123456789abcdef0123456789abcdeg")));
        assert!(!form_gut(&json!(1)));
        assert!(!form_gut(&Value::Null));
    }

    #[test]
    fn eine_wiederholung_bekommt_dieselbe_antwort_und_wartende_die_erste() {
        let mut s = Starts::neu(MAX);
        let t = Instant::now();
        assert_eq!(s.annehmen(K1, 1, t), Annahme::Neu);
        assert_eq!(s.annehmen(K1, 2, t), Annahme::Warten);
        assert_eq!(s.annehmen(K1, 3, t), Annahme::Warten);
        let a = Ausgang::Gestartet("s-1".into());
        assert_eq!(s.beantwortet(K1, a.clone()), vec![2, 3]);
        assert_eq!(s.annehmen(K1, 4, t), Annahme::Antwort(a.clone()));
        assert_eq!(s.beantwortet(K1, a), Vec::<u64>::new());
        assert_eq!(s.annehmen(K2, 4, t), Annahme::Neu);
        let b = Ausgang::Abgelehnt(Abgelehnt::fest("zu_viele_sitzungen"));
        assert_eq!(s.beantwortet(K2, b.clone()), Vec::<u64>::new());
        assert_eq!(s.annehmen(K2, 5, t), Annahme::Antwort(b));
        assert_eq!(
            s.beantwortet(K3, Ausgang::Gestartet("s-9".into())),
            Vec::<u64>::new()
        );
        assert_eq!(s.annehmen(K3, 5, t), Annahme::Neu);
    }

    #[test]
    fn nach_der_frist_neu_offen_bleibt_und_die_volle_liste_lehnt_ab() {
        let mut s = Starts::neu(2);
        let t = Instant::now();
        assert_eq!(s.annehmen(K1, 1, t), Annahme::Neu);
        s.beantwortet(K1, Ausgang::Gestartet("s-1".into()));
        assert_eq!(s.annehmen(K2, 1, t), Annahme::Neu);
        assert_eq!(s.annehmen(K3, 1, t), Annahme::Voll);
        assert_eq!(
            s.annehmen(K1, 1, t + Duration::from_millis(299_999)),
            Annahme::Antwort(Ausgang::Gestartet("s-1".into()))
        );
        // K1 expires, K2 still runs and stays
        assert_eq!(s.annehmen(K3, 1, t + FRIST), Annahme::Neu);
        assert_eq!(s.annehmen(K2, 2, t + FRIST * 2), Annahme::Warten);
        assert_eq!(s.annehmen(K1, 1, t + FRIST * 2), Annahme::Voll);
    }
}
