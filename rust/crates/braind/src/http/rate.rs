//! Part a: the sliding windows of the rates (contract `braind`, section 2.2), per pseudonym in the memory of the one
//! process.

use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::typen::grenzen;

/// One sliding window: at most `grenze` events within `fenster`.
#[derive(Clone, Debug)]
pub struct Fenster {
    /// The largest number of events.
    pub grenze: u32,
    /// The length of the window.
    pub fenster: Duration,
    /// The times of the counted events, oldest first.
    pub zeiten: VecDeque<Instant>,
}

impl Fenster {
    /// An empty window.
    #[must_use]
    pub fn neu(grenze: u32, fenster: Duration) -> Self {
        Self {
            grenze,
            fenster,
            zeiten: VecDeque::new(),
        }
    }

    /// Counts an event at `jetzt` if the window has room; `false` means 429.
    pub fn zaehle(&mut self, jetzt: Instant) -> bool {
        self.abraeumen(jetzt);
        if self.zeiten.len() >= usize::try_from(self.grenze).unwrap_or(usize::MAX) {
            return false;
        }
        self.zeiten.push_back(jetzt);
        true
    }

    /// Drops the events that left the window.
    fn abraeumen(&mut self, jetzt: Instant) {
        while let Some(&erste) = self.zeiten.front() {
            if jetzt.saturating_duration_since(erste) >= self.fenster {
                self.zeiten.pop_front();
            } else {
                break;
            }
        }
    }
}

/// The kinds of rate of section 2.2. Each has its own table of windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Art {
    /// Requests per person.
    Person,
    /// Sign-ins per source address.
    Anmelden,
    /// Uploads per person.
    Hochladen,
    /// Chat starts per person.
    Chat,
}

impl Art {
    /// The largest number of events in a window.
    #[must_use]
    pub fn grenze(self) -> u32 {
        match self {
            Self::Person => grenzen::RATE_PERSON,
            Self::Anmelden => grenzen::RATE_ANMELDEN,
            Self::Hochladen => grenzen::RATE_HOCHLADEN,
            Self::Chat => grenzen::RATE_CHAT,
        }
    }
}

/// The most keys one table holds before windows that are empty are dropped.
const SCHWELLE: usize = 4096;

/// The windows of all kinds, by kind and key (pseudonym, or source address for the sign-in).
#[derive(Debug, Default)]
pub struct Raten {
    tabelle: Mutex<HashMap<(Art, String), Fenster>>,
}

impl Raten {
    /// Counts an event of `art` for `schluessel` at `jetzt`; `false` means the window is full (429).
    pub fn zaehle(&self, art: Art, schluessel: &str, jetzt: Instant) -> bool {
        let mut t = self.tabelle.lock().unwrap_or_else(PoisonError::into_inner);
        if t.len() >= SCHWELLE {
            t.retain(|_, f| {
                f.abraeumen(jetzt);
                !f.zeiten.is_empty()
            });
        }
        t.entry((art, schluessel.to_string()))
            .or_insert_with(|| Fenster::neu(art.grenze(), Duration::from_secs(grenzen::FENSTER_S)))
            .zaehle(jetzt)
    }

    /// The number of keys in the table, for the tests.
    #[must_use]
    pub fn schluessel(&self) -> usize {
        self.tabelle
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }
}

#[cfg(test)]
mod tests {
    use super::{Art, Fenster, Raten, SCHWELLE};
    use crate::typen::grenzen;
    use std::time::{Duration, Instant};

    #[test]
    fn the_window_slides() {
        let t0 = Instant::now();
        let mut f = Fenster::neu(2, Duration::from_secs(60));
        assert!(f.zaehle(t0));
        assert!(f.zaehle(t0 + Duration::from_secs(1)));
        assert!(!f.zaehle(t0 + Duration::from_secs(2)));
        assert!(!f.zaehle(t0 + Duration::from_secs(59)));
        assert!(f.zaehle(t0 + Duration::from_secs(60)));
        assert!(!f.zaehle(t0 + Duration::from_secs(60)));
        assert!(f.zaehle(t0 + Duration::from_secs(61)));
    }

    #[test]
    fn a_refused_event_is_not_counted() {
        let t0 = Instant::now();
        let mut f = Fenster::neu(1, Duration::from_secs(10));
        assert!(f.zaehle(t0));
        for s in 1..9 {
            assert!(!f.zaehle(t0 + Duration::from_secs(s)));
        }
        assert!(f.zaehle(t0 + Duration::from_secs(10)));
    }

    #[test]
    fn the_limits_are_the_ones_of_the_contract() {
        let r = Raten::default();
        let t0 = Instant::now();
        for _ in 0..grenzen::RATE_PERSON {
            assert!(r.zaehle(Art::Person, "ps_a", t0));
        }
        assert!(!r.zaehle(Art::Person, "ps_a", t0));
        assert!(r.zaehle(Art::Person, "ps_b", t0));
        for _ in 0..grenzen::RATE_HOCHLADEN {
            assert!(r.zaehle(Art::Hochladen, "ps_a", t0));
        }
        assert!(!r.zaehle(Art::Hochladen, "ps_a", t0));
        for _ in 0..grenzen::RATE_ANMELDEN {
            assert!(r.zaehle(Art::Anmelden, "1.2.3.4", t0));
        }
        assert!(!r.zaehle(Art::Anmelden, "1.2.3.4", t0));
        for _ in 0..grenzen::RATE_CHAT {
            assert!(r.zaehle(Art::Chat, "ps_a", t0));
        }
        assert!(!r.zaehle(Art::Chat, "ps_a", t0));
        // after the window every kind counts again
        let spaeter = t0 + Duration::from_secs(grenzen::FENSTER_S);
        assert!(r.zaehle(Art::Person, "ps_a", spaeter));
        assert!(r.zaehle(Art::Chat, "ps_a", spaeter));
    }

    #[test]
    fn old_keys_are_dropped_when_the_table_is_full() {
        let r = Raten::default();
        let t0 = Instant::now();
        for i in 0..SCHWELLE {
            assert!(r.zaehle(Art::Person, &format!("ps_{i}"), t0));
        }
        assert_eq!(r.schluessel(), SCHWELLE);
        let spaeter = t0 + Duration::from_secs(grenzen::FENSTER_S + 1);
        assert!(r.zaehle(Art::Person, "neu", spaeter));
        assert_eq!(r.schluessel(), 1);
    }
}
