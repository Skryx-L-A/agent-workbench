//! The limit per person (contract 8, section 17a.10, point 4; decision c): at most 32 open connections per SID of a person, 64
//! instances of the pipe for all. The 33rd connection of the same SID is closed before a line is read, without an answer and
//! without a line in the chain. A 65th connection never reaches the service: the system answers `ERROR_PIPE_BUSY` (231); the
//! count holds it anyway, so the model of the cases runs whole. Pure.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

/// The decision about a new connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entscheid {
    /// Served; the place is free again when its [`Platz`] is dropped.
    Angenommen,
    /// The SID holds its 32 already: closed without an answer.
    Geschlossen,
    /// All instances are taken (in the real pipe the system answers 231).
    Besetzt,
}

#[derive(Debug, Default)]
struct Stand {
    je_sid: BTreeMap<String, usize>,
    summe: usize,
}

/// The count of open connections.
#[derive(Debug, Clone)]
pub struct Grenze {
    instanzen: usize,
    je_sid: usize,
    stand: Arc<Mutex<Stand>>,
}

/// One taken place; dropped, it is free again.
#[derive(Debug)]
pub struct Platz {
    sid: String,
    stand: Arc<Mutex<Stand>>,
}

impl Drop for Platz {
    fn drop(&mut self) {
        let mut s = self.stand.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(n) = s.je_sid.get_mut(&self.sid) {
            *n = n.saturating_sub(1);
            if *n == 0 {
                s.je_sid.remove(&self.sid);
            }
        }
        s.summe = s.summe.saturating_sub(1);
    }
}

impl Grenze {
    /// A count with `instanzen` places for all and `je_sid` places per SID.
    #[must_use]
    pub fn neu(instanzen: usize, je_sid: usize) -> Self {
        Self {
            instanzen,
            je_sid,
            stand: Arc::new(Mutex::new(Stand::default())),
        }
    }

    /// The decision for a new connection of `sid`; with [`Entscheid::Angenommen`] its place.
    #[must_use]
    pub fn nehmen(&self, sid: &str) -> (Entscheid, Option<Platz>) {
        let mut s = self.stand.lock().unwrap_or_else(PoisonError::into_inner);
        if s.summe >= self.instanzen {
            return (Entscheid::Besetzt, None);
        }
        let offen = s.je_sid.get(sid).copied().unwrap_or(0);
        if offen >= self.je_sid {
            return (Entscheid::Geschlossen, None);
        }
        s.je_sid.insert(sid.to_owned(), offen + 1);
        s.summe += 1;
        (
            Entscheid::Angenommen,
            Some(Platz {
                sid: sid.to_owned(),
                stand: Arc::clone(&self.stand),
            }),
        )
    }

    /// The open connections of `sid`.
    #[must_use]
    pub fn offen(&self, sid: &str) -> usize {
        let s = self.stand.lock().unwrap_or_else(PoisonError::into_inner);
        s.je_sid.get(sid).copied().unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platz_kommt_zurueck() {
        let g = Grenze::neu(2, 1);
        let (e, p) = g.nehmen("a");
        assert_eq!((e, g.offen("a")), (Entscheid::Angenommen, 1));
        assert_eq!(g.nehmen("a").0, Entscheid::Geschlossen);
        let (_, q) = g.nehmen("b");
        assert_eq!(g.nehmen("c").0, Entscheid::Besetzt);
        drop(p);
        assert_eq!(g.offen("a"), 0);
        assert_eq!(g.nehmen("c").0, Entscheid::Angenommen);
        drop(q);
    }

    #[test]
    fn ein_platz_von_zweien_zurueck() {
        let grenze = Grenze::neu(4, 2);
        let (_, erster) = grenze.nehmen("a");
        let (_, zweiter) = grenze.nehmen("a");
        drop(erster);
        // the other place of the SID stays counted
        assert_eq!(grenze.offen("a"), 1);
        let (entscheid, dritter) = grenze.nehmen("a");
        assert_eq!(entscheid, Entscheid::Angenommen);
        assert_eq!(grenze.nehmen("a").0, Entscheid::Geschlossen);
        drop((zweiter, dritter));
    }
}
