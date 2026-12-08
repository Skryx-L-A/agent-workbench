//! A limit of requests per caller and time (sliding window), as a building block of its own.
//!
//! Made for the endpoint "Tor-Urteil" of a later cut: a caller under the agent account must not rebuild a confidential
//! list from many verdicts. The numbers are set by the contract; this module only counts. A caller is the account the
//! platform measures at the endpoint, never a field of the request.

use std::collections::{BTreeMap, VecDeque};

/// The limit: at most `hoechstens` requests of one caller in any window of `fenster_ms`.
#[derive(Debug, Clone)]
pub struct Mengenbegrenzung {
    hoechstens: usize,
    fenster_ms: u64,
    zeiten: BTreeMap<String, VecDeque<u64>>,
}

impl Mengenbegrenzung {
    /// A new limit with no request counted yet.
    #[must_use]
    pub fn neu(hoechstens: usize, fenster_ms: u64) -> Self {
        Mengenbegrenzung {
            hoechstens,
            fenster_ms,
            zeiten: BTreeMap::new(),
        }
    }

    /// True if `aufrufer` may make one more request at `jetzt_ms`; the request is then counted. A refused request is
    /// not counted. A request older than `fenster_ms` no longer counts (a request exactly `fenster_ms` old no longer
    /// counts either).
    pub fn zulassen(&mut self, aufrufer: &str, jetzt_ms: u64) -> bool {
        let liste = self.zeiten.entry(aufrufer.to_owned()).or_default();
        while liste
            .front()
            .is_some_and(|t| jetzt_ms.saturating_sub(*t) >= self.fenster_ms)
        {
            liste.pop_front();
        }
        if liste.len() >= self.hoechstens {
            return false;
        }
        liste.push_back(jetzt_ms);
        true
    }

    /// The number of requests of `aufrufer` that still count at `jetzt_ms`.
    #[must_use]
    pub fn zahl(&self, aufrufer: &str, jetzt_ms: u64) -> usize {
        self.zeiten.get(aufrufer).map_or(0, |l| {
            l.iter()
                .filter(|t| jetzt_ms.saturating_sub(**t) < self.fenster_ms)
                .count()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Mengenbegrenzung;

    #[test]
    fn limit_per_caller_and_window() {
        let mut m = Mengenbegrenzung::neu(2, 1000);
        assert!(m.zulassen("a", 10));
        assert!(m.zulassen("a", 20));
        assert!(!m.zulassen("a", 1009));
        assert_eq!(m.zahl("a", 1009), 2);
        assert!(m.zulassen("b", 1009));
        // the request of 10 is exactly 1000 old at 1010: it no longer counts
        assert_eq!(m.zahl("a", 1010), 1);
        assert!(m.zulassen("a", 1010));
        assert!(!m.zulassen("a", 1011));
        assert_eq!(m.zahl("a", 1011), 2);
        assert_eq!(m.zahl("c", 0), 0);
    }

    #[test]
    fn zero_admits_nothing() {
        let mut m = Mengenbegrenzung::neu(0, 1000);
        assert!(!m.zulassen("a", 0));
        assert_eq!(m.zahl("a", 0), 0);
    }
}
