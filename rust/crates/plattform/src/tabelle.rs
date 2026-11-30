//! The table of the runs: one entry per session, with its state and the hold time of [`HALTEFRIST`] (contract,
//! Nachtrag 29.11.2026 "Ende je Lauf bis `lauf_ende`").
//!
//! An entry is `offen` from `lauf_start` until its job empties (`leer`) or the service closes the job itself
//! (`geschlossen`). The service keeps such an entry until `lauf_ende`, at most [`HALTEFRIST`] after the emptying or closing;
//! the permissions of the run go at once (the ports of an entry that is not `offen` are free). The clock is passed in, so
//! that the hold time is testable without waiting.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use crate::antwort::{Code, Zustand};
use crate::form::{Ordner, Sitzung};

/// How long the table keeps an entry after its job emptied or closed.
pub const HALTEFRIST: Duration = Duration::from_secs(60);

/// A monotonic clock.
pub trait Uhr {
    /// The time now.
    fn jetzt(&self) -> Instant;
}

/// The clock of the system.
#[derive(Debug, Clone, Copy, Default)]
pub struct Systemuhr;

impl Uhr for Systemuhr {
    fn jetzt(&self) -> Instant {
        Instant::now()
    }
}

/// One run.
#[derive(Debug, Clone)]
struct Eintrag {
    ordner: Ordner,
    ports: Vec<u16>,
    zustand: Zustand,
    /// When the job emptied or closed; `None` while `offen`.
    seit: Option<Instant>,
}

/// The table of the runs.
#[derive(Debug)]
pub struct Tabelle<U: Uhr> {
    uhr: U,
    laeufe: BTreeMap<Sitzung, Eintrag>,
}

impl<U: Uhr> Tabelle<U> {
    /// An empty table with the clock `uhr`.
    pub fn neu(uhr: U) -> Self {
        Self {
            uhr,
            laeufe: BTreeMap::new(),
        }
    }

    /// Removes every entry whose hold time is over: at [`HALTEFRIST`] after the emptying or closing it is gone.
    fn abraeumen(&mut self) {
        let jetzt = self.uhr.jetzt();
        self.laeufe.retain(|_, e| {
            e.seit
                .is_none_or(|t| jetzt.saturating_duration_since(t) < HALTEFRIST)
        });
    }

    /// Whether the table has an entry for `sitzung` (stage 10 for `lauf_start`), in any state.
    pub fn besteht(&mut self, sitzung: &Sitzung) -> bool {
        self.abraeumen();
        self.laeufe.contains_key(sitzung)
    }

    /// Whether `port` is allowed for a run that is `offen` (part of stage 13).
    pub fn port_vergeben(&mut self, port: u16) -> bool {
        self.abraeumen();
        self.laeufe
            .values()
            .any(|e| e.zustand == Zustand::Offen && e.ports.contains(&port))
    }

    /// Whether a run of the folder is `offen` (stage 14 for `projekt_loeschen`).
    pub fn lauf_lebt(&mut self, ordner: &Ordner) -> bool {
        self.abraeumen();
        self.laeufe
            .values()
            .any(|e| e.zustand == Zustand::Offen && &e.ordner == ordner)
    }

    /// Enters a run as `offen` after its job holds the agent.
    ///
    /// # Errors
    /// `dienst.sitzung_besteht` if the session has an entry, `dienst.port_fremd` if a port is allowed for another run;
    /// the table stays as it was.
    pub fn eintragen(
        &mut self,
        sitzung: Sitzung,
        ordner: Ordner,
        ports: Vec<u16>,
    ) -> Result<(), Code> {
        if self.besteht(&sitzung) {
            return Err(Code::SitzungBesteht);
        }
        if ports.iter().any(|p| self.port_vergeben(*p)) {
            return Err(Code::PortFremd);
        }
        self.laeufe.insert(
            sitzung,
            Eintrag {
                ordner,
                ports,
                zustand: Zustand::Offen,
                seit: None,
            },
        );
        Ok(())
    }

    /// Ends an `offen` run with `zustand`; `true` if it was `offen` (then the permissions of the run go now).
    fn enden(&mut self, sitzung: &Sitzung, zustand: Zustand) -> bool {
        self.abraeumen();
        let jetzt = self.uhr.jetzt();
        match self.laeufe.get_mut(sitzung) {
            Some(e) if e.zustand == Zustand::Offen => {
                e.zustand = zustand;
                e.seit = Some(jetzt);
                true
            }
            _ => false,
        }
    }

    /// The job of the run emptied because its processes ended by themselves: `offen` becomes `leer`.
    ///
    /// Returns `true` if the run was `offen`. A run that is `leer` or `geschlossen` keeps its state and its time.
    pub fn geleert(&mut self, sitzung: &Sitzung) -> bool {
        self.enden(sitzung, Zustand::Leer)
    }

    /// The service closed or ended the job of the run itself: `offen` becomes `geschlossen`.
    ///
    /// Returns `true` if the run was `offen`. A run that is `leer` stays `leer`: closing an empty job ends no process.
    pub fn geschlossen(&mut self, sitzung: &Sitzung) -> bool {
        self.enden(sitzung, Zustand::Geschlossen)
    }

    /// The state of the run (`lauf_zustand`).
    ///
    /// # Errors
    /// `dienst.sitzung_unbekannt` without an entry (stage 11), also after the hold time.
    pub fn zustand(&mut self, sitzung: &Sitzung) -> Result<Zustand, Code> {
        self.abraeumen();
        self.laeufe
            .get(sitzung)
            .map(|e| e.zustand)
            .ok_or(Code::SitzungUnbekannt)
    }

    /// Removes the run (`lauf_ende`) and returns the state it had; `offen` means the service still has to close its job.
    ///
    /// # Errors
    /// `dienst.sitzung_unbekannt` without an entry (stage 11), also after the hold time.
    pub fn beenden(&mut self, sitzung: &Sitzung) -> Result<Zustand, Code> {
        self.abraeumen();
        self.laeufe
            .remove(sitzung)
            .map(|e| e.zustand)
            .ok_or(Code::SitzungUnbekannt)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::*;

    /// A clock that moves only when the test says so.
    #[derive(Clone)]
    struct Testuhr(Rc<Cell<Instant>>);

    impl Testuhr {
        fn weiter(&self, d: Duration) {
            self.0.set(self.0.get() + d);
        }
    }

    impl Uhr for Testuhr {
        fn jetzt(&self) -> Instant {
            self.0.get()
        }
    }

    fn s(n: &str) -> Sitzung {
        Sitzung::aus_text(n).expect("Form")
    }

    fn o(c: char) -> Ordner {
        Ordner::aus_text(&c.to_string().repeat(64)).expect("Form")
    }

    fn tabelle() -> (Tabelle<Testuhr>, Testuhr) {
        let uhr = Testuhr(Rc::new(Cell::new(Instant::now())));
        (Tabelle::neu(uhr.clone()), uhr)
    }

    #[test]
    fn ein_lauf_von_offen_bis_lauf_ende() {
        let (mut t, _) = tabelle();
        assert_eq!(t.zustand(&s("s-1")), Err(Code::SitzungUnbekannt));
        assert_eq!(t.eintragen(s("s-1"), o('a'), vec![50101, 50102]), Ok(()));
        assert!(t.besteht(&s("s-1")));
        assert!(!t.besteht(&s("s-2")));
        assert_eq!(t.zustand(&s("s-1")), Ok(Zustand::Offen));
        assert_eq!(t.beenden(&s("s-1")), Ok(Zustand::Offen));
        assert_eq!(t.zustand(&s("s-1")), Err(Code::SitzungUnbekannt));
        assert_eq!(t.beenden(&s("s-1")), Err(Code::SitzungUnbekannt));
        assert!(!t.besteht(&s("s-1")));
    }

    #[test]
    fn leer_und_geschlossen_bis_lauf_ende() {
        let (mut t, _) = tabelle();
        t.eintragen(s("s-1"), o('a'), vec![1]).expect("frei");
        t.eintragen(s("s-2"), o('a'), vec![2]).expect("frei");
        assert!(t.geleert(&s("s-1")));
        assert!(t.geschlossen(&s("s-2")));
        assert_eq!(t.zustand(&s("s-1")), Ok(Zustand::Leer));
        assert_eq!(t.zustand(&s("s-2")), Ok(Zustand::Geschlossen));
        assert_eq!(t.beenden(&s("s-1")), Ok(Zustand::Leer));
        assert_eq!(t.beenden(&s("s-2")), Ok(Zustand::Geschlossen));
    }

    #[test]
    fn das_erste_ende_bleibt() {
        let (mut t, uhr) = tabelle();
        t.eintragen(s("s-1"), o('a'), vec![1]).expect("frei");
        assert!(t.geleert(&s("s-1")));
        uhr.weiter(Duration::from_secs(30));
        assert!(!t.geschlossen(&s("s-1")));
        assert!(!t.geleert(&s("s-1")));
        assert_eq!(t.zustand(&s("s-1")), Ok(Zustand::Leer));
        // the time of the first end counts: 30 s plus 30 s is the hold time
        uhr.weiter(Duration::from_secs(30));
        assert_eq!(t.zustand(&s("s-1")), Err(Code::SitzungUnbekannt));
        assert!(!t.geleert(&s("s-9")));
        assert!(!t.geschlossen(&s("s-9")));
    }

    #[test]
    fn die_haltefrist_endet_bei_60_s() {
        for ende in [
            Tabelle::<Testuhr>::geleert as fn(&mut Tabelle<Testuhr>, &Sitzung) -> bool,
            Tabelle::geschlossen,
        ] {
            let (mut t, uhr) = tabelle();
            t.eintragen(s("s-1"), o('a'), vec![1]).expect("frei");
            uhr.weiter(Duration::from_secs(600));
            // an `offen` run has no hold time
            assert_eq!(t.zustand(&s("s-1")), Ok(Zustand::Offen));
            assert!(ende(&mut t, &s("s-1")));
            uhr.weiter(Duration::from_millis(59_999));
            assert!(t.zustand(&s("s-1")).is_ok());
            assert!(t.besteht(&s("s-1")));
            uhr.weiter(Duration::from_millis(1));
            assert_eq!(t.zustand(&s("s-1")), Err(Code::SitzungUnbekannt));
            assert!(!t.besteht(&s("s-1")));
            assert_eq!(t.beenden(&s("s-1")), Err(Code::SitzungUnbekannt));
        }
    }

    #[test]
    fn jede_abfrage_raeumt_ab() {
        let (mut t, uhr) = tabelle();
        t.eintragen(s("s-1"), o('a'), vec![1]).expect("frei");
        t.geleert(&s("s-1"));
        uhr.weiter(HALTEFRIST);
        assert_eq!(t.beenden(&s("s-1")), Err(Code::SitzungUnbekannt));
        let (mut t, uhr) = tabelle();
        t.eintragen(s("s-1"), o('a'), vec![1]).expect("frei");
        t.geleert(&s("s-1"));
        uhr.weiter(HALTEFRIST);
        assert!(!t.geschlossen(&s("s-1")));
        assert!(!t.geleert(&s("s-1")));
        // the session is free again after the hold time
        assert_eq!(t.eintragen(s("s-1"), o('a'), vec![1]), Ok(()));
    }

    #[test]
    fn eine_sitzung_mit_eintrag_besteht_in_jedem_zustand() {
        let (mut t, uhr) = tabelle();
        t.eintragen(s("s-1"), o('a'), vec![1]).expect("frei");
        assert_eq!(
            t.eintragen(s("s-1"), o('b'), vec![2]),
            Err(Code::SitzungBesteht)
        );
        t.geschlossen(&s("s-1"));
        uhr.weiter(Duration::from_secs(59));
        assert_eq!(
            t.eintragen(s("s-1"), o('b'), vec![2]),
            Err(Code::SitzungBesteht)
        );
        // the refused entry changed nothing
        assert_eq!(t.zustand(&s("s-1")), Ok(Zustand::Geschlossen));
        assert!(!t.port_vergeben(2));
    }

    #[test]
    fn ein_port_gehoert_nur_einem_offenen_lauf() {
        let (mut t, _) = tabelle();
        t.eintragen(s("s-1"), o('a'), vec![50101, 50102])
            .expect("frei");
        assert!(t.port_vergeben(50102));
        assert!(!t.port_vergeben(50103));
        assert_eq!(
            t.eintragen(s("s-2"), o('a'), vec![50103, 50102]),
            Err(Code::PortFremd)
        );
        assert!(!t.besteht(&s("s-2")));
        assert!(!t.port_vergeben(50103));
        // the permissions of a run go when its job empties, its entry stays
        t.geleert(&s("s-1"));
        assert!(!t.port_vergeben(50102));
        assert_eq!(t.eintragen(s("s-2"), o('a'), vec![50103, 50102]), Ok(()));
        assert!(t.port_vergeben(50103));
        t.geschlossen(&s("s-2"));
        assert!(!t.port_vergeben(50103));
    }

    #[test]
    fn ein_lauf_lebt_nur_offen_und_im_eigenen_ordner() {
        let (mut t, _) = tabelle();
        assert!(!t.lauf_lebt(&o('a')));
        t.eintragen(s("s-1"), o('a'), vec![1]).expect("frei");
        t.eintragen(s("s-2"), o('b'), vec![2]).expect("frei");
        assert!(t.lauf_lebt(&o('a')));
        assert!(!t.lauf_lebt(&o('c')));
        t.geleert(&s("s-1"));
        assert!(!t.lauf_lebt(&o('a')));
        assert!(t.lauf_lebt(&o('b')));
        t.beenden(&s("s-2")).expect("Eintrag");
        assert!(!t.lauf_lebt(&o('b')));
    }

    #[test]
    fn die_systemuhr_geht_vorwaerts() {
        let a = Systemuhr.jetzt();
        assert!(Systemuhr.jetzt() >= a);
        let mut t = Tabelle::neu(Systemuhr);
        assert_eq!(t.zustand(&s("s-1")), Err(Code::SitzungUnbekannt));
    }
}
