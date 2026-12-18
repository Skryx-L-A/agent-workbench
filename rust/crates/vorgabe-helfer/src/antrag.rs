//! A loosening with the confirmation of a second admin (contract `rust/spec/regelebenen/README.md`, section 15.12.7,
//! "Bestätigung"; OPEN 35 g, way 2).
//!
//! An admin makes a request with `Beantragen`: the whole new file and its basis. The helper holds it in its memory only, never in
//! a file, with an id and a deadline. Another admin confirms it over a connection of their own with `Bestaetigen`: the id, the
//! basis and the sha256 of the new bytes. The helper measures both peers itself (`SO_PEERCRED`); the two uids differ, and both are
//! uids of accounts of the list `admins` of the valid file. A request is used at most once. It ends when it is used, when its
//! deadline runs out, when the file is no longer its basis, and when the helper ends.

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::code::Code;
use crate::form::Anfrage;

/// Deadline of a request in ms, the same as the one of a request at the decision point (contract 6, version 2, section 2,
/// `antrag_frist_ms`, default 600 000). The helper does not read the settings of the decision point; the value is fixed.
pub const FRIST_MS: u64 = 600_000;
/// Most open requests of other admins when a new one comes (H10b); each admin has at most one.
pub const ANTRAEGE_MAX: usize = 8;

/// The system clock in ms since 1970. A clock before 1970 gives `u64::MAX`: every request has then run out (fail closed).
#[must_use]
pub fn jetzt_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(u64::MAX, |d| {
            u64::try_from(d.as_millis()).unwrap_or(u64::MAX)
        })
}

/// One open request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Antrag {
    /// The id, `an-<start of the helper in ms>-<number>`.
    pub kennung: String,
    /// The measured uid of the applicant.
    pub uid: u32,
    /// The account of that uid when the request was made (`getpwuid_r`), for the list `Offene`.
    pub konto: String,
    /// sha256 (hex, lower case) of the file the request was made against.
    pub basis: String,
    /// sha256 (hex, lower case) of the bytes the helper writes for `inhalt`.
    pub neu: String,
    /// The whole new company default.
    pub inhalt: Value,
    /// The end of the deadline in ms since 1970; the request is valid while the clock is below it.
    pub bis_ms: u64,
}

impl Antrag {
    /// The entry of the request in the answer to `Offene`.
    #[must_use]
    pub fn eintrag(&self) -> Value {
        json!({"antrag": self.kennung, "antragsteller": self.konto, "basis": self.basis, "bis_ms": self.bis_ms,
               "inhalt": self.inhalt, "neu": self.neu})
    }
}

/// The open requests of the helper, in its memory only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Antraege {
    start_ms: u64,
    zaehler: u64,
    offen: Vec<Antrag>,
}

impl Antraege {
    /// No open request; `start_ms` is the start of the helper and part of every id, so that an id of an earlier run is
    /// never given again.
    #[must_use]
    pub fn neu(start_ms: u64) -> Antraege {
        Antraege {
            start_ms,
            zaehler: 0,
            offen: Vec::new(),
        }
    }

    /// The open requests in the order they were made, also those whose deadline has run out and which were not dropped yet.
    #[must_use]
    pub fn alle(&self) -> &[Antrag] {
        &self.offen
    }

    /// H10b: takes the request `anfrage` of the peer `uid` with the account `konto`; `neu` is the sha256 of the bytes for its
    /// content, `jetzt_ms` the clock. First it drops every request whose deadline has run out or whose basis is not the basis of
    /// `anfrage` (the valid file after H9). A request of the same uid is replaced. Returns the new request.
    ///
    /// # Errors
    /// [`Code::AntraegeVoll`] if [`ANTRAEGE_MAX`] requests of other uids are open; the request of the same uid then stays.
    pub fn stellen(
        &mut self,
        uid: u32,
        konto: &str,
        anfrage: Anfrage,
        neu: String,
        jetzt_ms: u64,
    ) -> Result<Antrag, Code> {
        self.offen
            .retain(|a| jetzt_ms < a.bis_ms && a.basis == anfrage.basis);
        if self.offen.iter().filter(|a| a.uid != uid).count() >= ANTRAEGE_MAX {
            return Err(Code::AntraegeVoll);
        }
        self.offen.retain(|a| a.uid != uid);
        self.zaehler = self.zaehler.saturating_add(1);
        let a = Antrag {
            kennung: format!("an-{}-{}", self.start_ms, self.zaehler),
            uid,
            konto: konto.to_owned(),
            basis: anfrage.basis,
            neu,
            inhalt: anfrage.inhalt,
            bis_ms: jetzt_ms.saturating_add(FRIST_MS),
        };
        self.offen.push(a.clone());
        Ok(a)
    }

    /// The open request with the id `kennung`.
    #[must_use]
    pub fn finden(&self, kennung: &str) -> Option<&Antrag> {
        self.offen.iter().find(|a| a.kennung == kennung)
    }

    /// Drops the request with the id `kennung`; a later `Bestaetigen` with it gets [`Code::AntragUnbekannt`].
    pub fn entfernen(&mut self, kennung: &str) {
        self.offen.retain(|a| a.kennung != kennung);
    }

    /// The entries of `Offene`: every request with the basis `basis` (the valid file) whose deadline has not run out at
    /// `jetzt_ms`, in the order they were made. Reading drops nothing.
    #[must_use]
    pub fn offene(&self, basis: &str, jetzt_ms: u64) -> Vec<Value> {
        self.offen
            .iter()
            .filter(|a| jetzt_ms < a.bis_ms && a.basis == basis)
            .map(Antrag::eintrag)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anfrage(basis: &str) -> Anfrage {
        Anfrage {
            basis: basis.to_owned(),
            inhalt: json!({"admins": ["a"], "leseklassen": []}),
        }
    }

    #[test]
    fn frist_und_kennung() {
        assert_eq!((FRIST_MS, ANTRAEGE_MAX), (600_000, 8));
        let mut s = Antraege::neu(7);
        let a = s
            .stellen(1001, "konto-a", anfrage("b"), "n".into(), 1000)
            .expect("request");
        assert_eq!((a.kennung.as_str(), a.bis_ms), ("an-7-1", 601_000));
        let b = s
            .stellen(1002, "konto-b", anfrage("b"), "n".into(), 1000)
            .expect("request");
        assert_eq!(b.kennung, "an-7-2");
        assert_eq!(s.finden("an-7-1"), Some(&a));
        assert_eq!(s.offene("b", 600_999).len(), 2, "1 ms before the end");
        assert!(
            s.offene("b", 601_000).is_empty(),
            "at the end it has run out"
        );
        assert!(s.offene("x", 1000).is_empty(), "another basis");
        s.entfernen("an-7-1");
        assert_eq!(s.finden("an-7-1"), None);
        assert!(jetzt_ms() > 1_795_000_000_000, "the system clock");
    }

    #[test]
    fn eine_je_uid_und_hoechstens_acht_andere() {
        let mut s = Antraege::neu(0);
        s.stellen(1, "k", anfrage("b"), "n1".into(), 0)
            .expect("first");
        let zweite = s
            .stellen(1, "k", anfrage("b"), "n2".into(), 0)
            .expect("second");
        assert_eq!(
            s.alle(),
            [zweite].as_slice(),
            "the same uid replaces its request"
        );
        for uid in 2..=8 {
            s.stellen(uid, "k", anfrage("b"), "n".into(), 0)
                .expect("room");
        }
        assert_eq!(s.alle().len(), 8);
        assert_eq!(
            s.stellen(9, "k", anfrage("b"), "n".into(), 0),
            Err(Code::AntraegeVoll)
        );
        assert_eq!(s.alle().len(), 8, "nothing changed");
        // the counter-check: one of the eight replaces its own request
        s.stellen(8, "k", anfrage("b"), "n".into(), 0).expect("own");
        // run out and stale requests make room
        assert!(
            s.stellen(9, "k", anfrage("b"), "n".into(), FRIST_MS)
                .is_ok()
        );
        assert_eq!(s.alle().len(), 1);
        assert!(
            s.stellen(10, "k", anfrage("c"), "n".into(), FRIST_MS)
                .is_ok()
        );
        assert_eq!(s.alle().len(), 1, "another basis drops the old ones");
    }
}
