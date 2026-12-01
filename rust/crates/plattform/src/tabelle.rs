//! The table of the runs: one entry per person and session, with its state, its job and the hold time of [`HALTEFRIST`]
//! (contract, Nachtrag 29.11.2026 "Ende je Lauf bis `lauf_ende`" and Nachtrag 30.11.2026).
//!
//! An entry is `offen` from `lauf_start` until its job empties (`leer`) or the service closes the job itself
//! (`geschlossen`). The service keeps such an entry until `lauf_ende`, at most [`HALTEFRIST`] after the emptying or closing;
//! the permissions of the run go at once (the ports of an entry that is not `offen` are free). `leer` needs two things: the
//! message of the completion port that the job has no active process ([`Tabelle::null_gemeldet`]) and then a count of 0
//! ([`Tabelle::geleert`]); the count alone never sets it. The clock is passed in, so that the hold time is testable without
//! waiting. The job of an entry is held as an [`Arc`]: a caller takes a clone out of the table and asks the system with it
//! after it has released the lock of the table.

use std::collections::BTreeMap;
use std::sync::Arc;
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

/// The key of a run: the user SID of the person who started it, and its session.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Schluessel {
    /// The user SID of the caller of `lauf_start`, as text.
    pub nutzer: String,
    /// The session.
    pub sitzung: Sitzung,
}

/// One run.
#[derive(Debug)]
struct Eintrag<J> {
    id: u64,
    ordner: Ordner,
    ports: Vec<u16>,
    zustand: Zustand,
    /// When the job emptied or closed; `None` while `offen`.
    seit: Option<Instant>,
    /// The completion port reported that the job has no active process.
    null: bool,
    job: Arc<J>,
}

/// The table of the runs; `J` is the job of a run.
#[derive(Debug)]
pub struct Tabelle<U: Uhr, J> {
    uhr: U,
    laeufe: BTreeMap<Schluessel, Eintrag<J>>,
}

impl<U: Uhr, J> Tabelle<U, J> {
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

    /// Whether the person has an entry for the session (stage 10 for `lauf_start`), in any state: an entry that is `leer` or
    /// `geschlossen` blocks the session until the end of the hold time (fail closed).
    pub fn besteht(&mut self, s: &Schluessel) -> bool {
        self.abraeumen();
        self.laeufe.contains_key(s)
    }

    /// Whether `port` is allowed for a run that is `offen`, of any person (part of stage 13).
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

    /// The jobs of the runs that are `offen` (a listener in one of them is no listener of a forwarder, rule 4).
    pub fn offene_jobs(&mut self) -> Vec<Arc<J>> {
        self.abraeumen();
        self.laeufe
            .values()
            .filter(|e| e.zustand == Zustand::Offen)
            .map(|e| Arc::clone(&e.job))
            .collect()
    }

    /// Enters a run as `offen` after its job holds the agent.
    ///
    /// # Errors
    /// `dienst.sitzung_besteht` if the person has an entry for the session, `dienst.port_fremd` if a port is allowed for
    /// another run; the table stays as it was, and the job is dropped.
    pub fn eintragen(
        &mut self,
        s: Schluessel,
        ordner: Ordner,
        ports: Vec<u16>,
        id: u64,
        job: Arc<J>,
    ) -> Result<(), Code> {
        if self.besteht(&s) {
            return Err(Code::SitzungBesteht);
        }
        if ports.iter().any(|p| self.port_vergeben(*p)) {
            return Err(Code::PortFremd);
        }
        self.laeufe.insert(
            s,
            Eintrag {
                id,
                ordner,
                ports,
                zustand: Zustand::Offen,
                seit: None,
                null: false,
                job,
            },
        );
        Ok(())
    }

    fn offen_mit_id(&mut self, id: u64) -> Option<&mut Eintrag<J>> {
        self.abraeumen();
        self.laeufe
            .values_mut()
            .find(|e| e.id == id && e.zustand == Zustand::Offen)
    }

    /// The job of the run `id` while it is `offen`.
    pub fn job_offen(&mut self, id: u64) -> Option<Arc<J>> {
        self.offen_mit_id(id).map(|e| Arc::clone(&e.job))
    }

    /// Ends the `offen` run `id` with `zustand`; `true` if it was `offen` (then the permissions of the run go now).
    fn enden(&mut self, id: u64, zustand: Zustand) -> bool {
        let jetzt = self.uhr.jetzt();
        match self.offen_mit_id(id) {
            Some(e) => {
                e.zustand = zustand;
                e.seit = Some(jetzt);
                true
            }
            None => false,
        }
    }

    /// The completion port reported for the run `id` that its job has no active process. Returns the job of the run if it is
    /// `offen`, so that the caller can confirm the count (then [`Tabelle::geleert`]); the run stays `offen` until then.
    pub fn null_gemeldet(&mut self, id: u64) -> Option<Arc<J>> {
        let e = self.offen_mit_id(id)?;
        e.null = true;
        Some(Arc::clone(&e.job))
    }

    /// The run of `s` and its job, if it is `offen` and the completion port has reported it empty: the confirmation is due.
    pub fn zu_bestaetigen(&mut self, s: &Schluessel) -> Option<(u64, Arc<J>)> {
        self.abraeumen();
        self.laeufe
            .get(s)
            .filter(|e| e.zustand == Zustand::Offen && e.null)
            .map(|e| (e.id, Arc::clone(&e.job)))
    }

    /// The job of the run `id` emptied by itself: `offen` becomes `leer`, but only after the message of the completion port
    /// ([`Tabelle::null_gemeldet`]) and with the count `aktive` of the job at 0. Returns `true` if the run became `leer`.
    ///
    /// A run that is `leer` or `geschlossen` keeps its state and its time.
    pub fn geleert(&mut self, id: u64, aktive: u32) -> bool {
        let gemeldet = self.offen_mit_id(id).is_some_and(|e| e.null);
        gemeldet && aktive == 0 && self.enden(id, Zustand::Leer)
    }

    /// The service closed or ended the job of the run `id` itself (also when the caller of `lauf_start` ended): `offen`
    /// becomes `geschlossen`. Returns `true` if the run was `offen`. A run that is `leer` stays `leer`.
    pub fn geschlossen(&mut self, id: u64) -> bool {
        self.enden(id, Zustand::Geschlossen)
    }

    /// The state of the run (`lauf_zustand`).
    ///
    /// # Errors
    /// `dienst.sitzung_unbekannt` without an entry of this person (stage 11), also after the hold time.
    pub fn zustand(&mut self, s: &Schluessel) -> Result<Zustand, Code> {
        self.abraeumen();
        self.laeufe
            .get(s)
            .map(|e| e.zustand)
            .ok_or(Code::SitzungUnbekannt)
    }

    /// Removes the run (`lauf_ende`) and returns the state it had and its job; `offen` means the job still holds processes,
    /// which end when the last clone of the job is dropped.
    ///
    /// # Errors
    /// `dienst.sitzung_unbekannt` without an entry of this person (stage 11), also after the hold time.
    pub fn beenden(&mut self, s: &Schluessel) -> Result<(Zustand, Arc<J>), Code> {
        self.abraeumen();
        self.laeufe
            .remove(s)
            .map(|e| (e.zustand, e.job))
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

    fn s(n: &str) -> Schluessel {
        k("S-1-5-21-1", n)
    }

    fn k(nutzer: &str, n: &str) -> Schluessel {
        Schluessel {
            nutzer: nutzer.to_owned(),
            sitzung: Sitzung::aus_text(n).expect("Form"),
        }
    }

    fn o(c: char) -> Ordner {
        Ordner::aus_text(&c.to_string().repeat(64)).expect("Form")
    }

    type T = Tabelle<Testuhr, &'static str>;

    fn tabelle() -> (T, Testuhr) {
        let uhr = Testuhr(Rc::new(Cell::new(Instant::now())));
        (Tabelle::neu(uhr.clone()), uhr)
    }

    fn rein(t: &mut T, sitzung: &str, id: u64, ports: Vec<u16>) {
        t.eintragen(s(sitzung), o('a'), ports, id, Arc::new("job"))
            .expect("frei");
    }

    /// The emptying of a job as the service sees it: the message, then the count 0.
    fn leeren(t: &mut T, id: u64) -> bool {
        t.null_gemeldet(id).is_some() && t.geleert(id, 0)
    }

    #[test]
    fn ein_lauf_von_offen_bis_lauf_ende() {
        let (mut t, _) = tabelle();
        assert_eq!(t.zustand(&s("s-1")), Err(Code::SitzungUnbekannt));
        rein(&mut t, "s-1", 1, vec![50101, 50102]);
        assert!(t.besteht(&s("s-1")));
        assert!(!t.besteht(&s("s-2")));
        assert_eq!(t.zustand(&s("s-1")), Ok(Zustand::Offen));
        assert_eq!(t.offene_jobs().len(), 1);
        let (zustand, job) = t.beenden(&s("s-1")).expect("Eintrag");
        assert_eq!((zustand, *job), (Zustand::Offen, "job"));
        assert_eq!(t.zustand(&s("s-1")), Err(Code::SitzungUnbekannt));
        assert!(t.beenden(&s("s-1")).is_err());
        assert!(!t.besteht(&s("s-1")));
        assert_eq!(t.offene_jobs().len(), 0);
    }

    #[test]
    fn leer_und_geschlossen_bis_lauf_ende() {
        let (mut t, _) = tabelle();
        rein(&mut t, "s-1", 1, vec![1]);
        rein(&mut t, "s-2", 2, vec![2]);
        assert!(leeren(&mut t, 1));
        assert!(t.geschlossen(2));
        assert_eq!(t.zustand(&s("s-1")), Ok(Zustand::Leer));
        assert_eq!(t.zustand(&s("s-2")), Ok(Zustand::Geschlossen));
        assert_eq!(t.offene_jobs().len(), 0);
        assert_eq!(t.beenden(&s("s-1")).map(|z| z.0), Ok(Zustand::Leer));
        assert_eq!(t.beenden(&s("s-2")).map(|z| z.0), Ok(Zustand::Geschlossen));
    }

    #[test]
    fn leer_nur_nach_nachricht_und_zaehler_null() {
        let (mut t, _) = tabelle();
        rein(&mut t, "s-1", 1, vec![1]);
        // the count alone never empties a run (contract `dienst`, 21a point 13 (k))
        assert!(!t.geleert(1, 0));
        assert_eq!(t.zustand(&s("s-1")), Ok(Zustand::Offen));
        assert_eq!(t.zu_bestaetigen(&s("s-1")), None);
        // the message alone does not either: the count must be 0
        assert_eq!(t.null_gemeldet(1).as_deref(), Some(&"job"));
        assert_eq!(t.zu_bestaetigen(&s("s-1")).map(|z| z.0), Some(1));
        assert!(!t.geleert(1, 1));
        assert_eq!(t.zustand(&s("s-1")), Ok(Zustand::Offen));
        assert!(t.geleert(1, 0));
        assert_eq!(t.zustand(&s("s-1")), Ok(Zustand::Leer));
        assert_eq!(t.zu_bestaetigen(&s("s-1")), None);
        // an unknown or ended run has nothing to report
        assert!(t.null_gemeldet(1).is_none());
        assert!(t.null_gemeldet(9).is_none());
        assert!(!t.geleert(9, 0));
    }

    #[test]
    fn das_erste_ende_bleibt() {
        let (mut t, uhr) = tabelle();
        rein(&mut t, "s-1", 1, vec![1]);
        assert!(leeren(&mut t, 1));
        uhr.weiter(Duration::from_secs(30));
        assert!(!t.geschlossen(1));
        assert!(!leeren(&mut t, 1));
        assert_eq!(t.zustand(&s("s-1")), Ok(Zustand::Leer));
        // the time of the first end counts: 30 s plus 30 s is the hold time
        uhr.weiter(Duration::from_secs(30));
        assert_eq!(t.zustand(&s("s-1")), Err(Code::SitzungUnbekannt));
        assert!(!t.geschlossen(9));
    }

    #[test]
    fn die_haltefrist_endet_bei_60_s() {
        for leer in [true, false] {
            let (mut t, uhr) = tabelle();
            rein(&mut t, "s-1", 1, vec![1]);
            uhr.weiter(Duration::from_secs(600));
            // an `offen` run has no hold time
            assert_eq!(t.zustand(&s("s-1")), Ok(Zustand::Offen));
            assert!(if leer {
                leeren(&mut t, 1)
            } else {
                t.geschlossen(1)
            });
            uhr.weiter(Duration::from_millis(59_999));
            assert!(t.zustand(&s("s-1")).is_ok());
            assert!(t.besteht(&s("s-1")));
            uhr.weiter(Duration::from_millis(1));
            assert_eq!(t.zustand(&s("s-1")), Err(Code::SitzungUnbekannt));
            assert!(!t.besteht(&s("s-1")));
            assert!(t.beenden(&s("s-1")).is_err());
        }
    }

    #[test]
    fn jede_abfrage_raeumt_ab() {
        let (mut t, uhr) = tabelle();
        rein(&mut t, "s-1", 1, vec![1]);
        leeren(&mut t, 1);
        uhr.weiter(HALTEFRIST);
        assert!(t.beenden(&s("s-1")).is_err());
        let (mut t, uhr) = tabelle();
        rein(&mut t, "s-1", 1, vec![1]);
        t.null_gemeldet(1);
        uhr.weiter(HALTEFRIST);
        // an `offen` run stays, also with the message
        assert_eq!(t.zu_bestaetigen(&s("s-1")).map(|z| z.0), Some(1));
        assert!(t.geleert(1, 0));
        uhr.weiter(HALTEFRIST);
        assert_eq!(t.zu_bestaetigen(&s("s-1")), None);
        assert!(!t.geschlossen(1));
        // the session is free again after the hold time
        assert_eq!(
            t.eintragen(s("s-1"), o('a'), vec![1], 2, Arc::new("job")),
            Ok(())
        );
    }

    /// Counter check `haltefrist_umgangen`: `lauf_start` for a session in the state `leer` or `geschlossen` before the end of
    /// the hold time is refused with `dienst.sitzung_besteht` (Nachtrag 30.11.2026).
    #[test]
    fn haltefrist_umgangen() {
        for leer in [true, false] {
            let (mut t, uhr) = tabelle();
            rein(&mut t, "s-1", 1, vec![1]);
            assert!(if leer {
                leeren(&mut t, 1)
            } else {
                t.geschlossen(1)
            });
            uhr.weiter(Duration::from_secs(59));
            assert_eq!(
                t.eintragen(s("s-1"), o('b'), vec![2], 2, Arc::new("neu")),
                Err(Code::SitzungBesteht)
            );
            // the refused entry changed nothing
            assert_eq!(
                t.zustand(&s("s-1")),
                Ok(if leer {
                    Zustand::Leer
                } else {
                    Zustand::Geschlossen
                })
            );
            assert!(!t.port_vergeben(2));
        }
        let (mut t, _) = tabelle();
        rein(&mut t, "s-1", 1, vec![1]);
        assert_eq!(
            t.eintragen(s("s-1"), o('b'), vec![2], 2, Arc::new("neu")),
            Err(Code::SitzungBesteht)
        );
    }

    #[test]
    fn jede_person_hat_ihre_eigenen_laeufe() {
        let (mut t, _) = tabelle();
        rein(&mut t, "s-1", 1, vec![50101]);
        let fremd = k("S-1-5-21-2", "s-1");
        assert!(!t.besteht(&fremd));
        assert_eq!(t.zustand(&fremd), Err(Code::SitzungUnbekannt));
        assert!(t.beenden(&fremd).is_err());
        // the run of the first person stays
        assert_eq!(t.zustand(&s("s-1")), Ok(Zustand::Offen));
        // the same session of another person is a run of its own, but a port belongs to one run of any person
        assert_eq!(
            t.eintragen(fremd.clone(), o('a'), vec![50101], 2, Arc::new("job")),
            Err(Code::PortFremd)
        );
        assert_eq!(
            t.eintragen(fremd.clone(), o('a'), vec![50102], 2, Arc::new("job")),
            Ok(())
        );
        assert_eq!(t.offene_jobs().len(), 2);
        assert_eq!(t.beenden(&fremd).map(|z| z.0), Ok(Zustand::Offen));
        assert_eq!(t.zustand(&s("s-1")), Ok(Zustand::Offen));
    }

    #[test]
    fn ein_port_gehoert_nur_einem_offenen_lauf() {
        let (mut t, _) = tabelle();
        rein(&mut t, "s-1", 1, vec![50101, 50102]);
        assert!(t.port_vergeben(50102));
        assert!(!t.port_vergeben(50103));
        assert_eq!(
            t.eintragen(s("s-2"), o('a'), vec![50103, 50102], 2, Arc::new("job")),
            Err(Code::PortFremd)
        );
        assert!(!t.besteht(&s("s-2")));
        assert!(!t.port_vergeben(50103));
        // the permissions of a run go when its job empties, its entry stays
        leeren(&mut t, 1);
        assert!(!t.port_vergeben(50102));
        rein(&mut t, "s-2", 2, vec![50103, 50102]);
        assert!(t.port_vergeben(50103));
        t.geschlossen(2);
        assert!(!t.port_vergeben(50103));
    }

    #[test]
    fn ein_lauf_lebt_nur_offen_und_im_eigenen_ordner() {
        let (mut t, _) = tabelle();
        assert!(!t.lauf_lebt(&o('a')));
        rein(&mut t, "s-1", 1, vec![1]);
        t.eintragen(s("s-2"), o('b'), vec![2], 2, Arc::new("job"))
            .expect("frei");
        assert!(t.lauf_lebt(&o('a')));
        assert!(!t.lauf_lebt(&o('c')));
        leeren(&mut t, 1);
        assert!(!t.lauf_lebt(&o('a')));
        assert!(t.lauf_lebt(&o('b')));
        t.beenden(&s("s-2")).expect("Eintrag");
        assert!(!t.lauf_lebt(&o('b')));
    }

    #[test]
    fn die_systemuhr_geht_vorwaerts() {
        let a = Systemuhr.jetzt();
        assert!(Systemuhr.jetzt() >= a);
        let mut t: Tabelle<Systemuhr, ()> = Tabelle::neu(Systemuhr);
        assert_eq!(t.zustand(&s("s-1")), Err(Code::SitzungUnbekannt));
    }
}
