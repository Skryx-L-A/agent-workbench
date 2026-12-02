//! The table of the runs: one entry per person and session, with its state and its job (contract, Nachtrag 29.11.2026 "Ende je
//! Lauf bis `lauf_ende`", Nachtrag 30.11.2026 and finding W6 of the Nachtrag 01.12.2026).
//!
//! An entry is `offen` from `lauf_start` until its job empties (`leer`) or the service closes the job itself (`geschlossen`).
//! The service keeps such an entry until `lauf_ende` of its person or until the caller of `lauf_start` ends
//! ([`Tabelle::aufrufer_weg`]); there is no hold time, so a starter that asks late still reads the end its run had (W6). The
//! permissions of the run go at once (the ports of an entry that is not `offen` are free). A person holds at most
//! [`LAEUFE_JE_PERSON`] entries. `leer` needs two things: the message of the completion port that the job has no active
//! process ([`Tabelle::null_gemeldet`]) and then a count of 0 ([`Tabelle::geleert`]); the count alone never sets it. The job of
//! an entry is held as an [`Arc`]: a caller takes a clone out of the table and asks the system with it after it has released
//! the lock of the table.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::antwort::{Code, Zustand};
use crate::form::{Ordner, Sitzung};

/// The most entries of one person in the table, in any state (finding W6 with the limits of K2 and W5, decision of the
/// orchestrator, 01.12.2026): an entry lives until `lauf_ende` or the end of its caller, and this limit keeps a person from
/// piling up entries meanwhile. A further `lauf_start` for a new session is `dienst.grenze`.
pub const LAEUFE_JE_PERSON: usize = 32;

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
    /// The process id of the agent of the run (with [`Eintrag::start`] it names the agent: `peer` reads the token of the agent only).
    agent: u32,
    /// The start time of the agent of the run, as a FILETIME (no process of its job started before it).
    start: u64,
    zustand: Zustand,
    /// The completion port reported that the job has no active process.
    null: bool,
    job: Arc<J>,
}

/// A run that is `offen`, copied out of the table for `peer`.
#[derive(Debug)]
pub struct OffenerLauf<J> {
    /// The user SID of its person.
    pub nutzer: String,
    /// Its session.
    pub sitzung: Sitzung,
    /// Its folder key.
    pub ordner: Ordner,
    /// The process id of its agent.
    pub agent: u32,
    /// The start time of its agent.
    pub start: u64,
    /// Its job.
    pub job: Arc<J>,
}

/// The table of the runs; `J` is the job of a run.
#[derive(Debug)]
pub struct Tabelle<J> {
    laeufe: BTreeMap<Schluessel, Eintrag<J>>,
}

impl<J> Default for Tabelle<J> {
    fn default() -> Self {
        Self::neu()
    }
}

impl<J> Tabelle<J> {
    /// An empty table.
    #[must_use]
    pub fn neu() -> Self {
        Self {
            laeufe: BTreeMap::new(),
        }
    }

    /// Whether the person has an entry for the session (stage 10 for `lauf_start`), in any state: an entry that is `leer` or
    /// `geschlossen` blocks the session until `lauf_ende` or the end of its caller (fail closed).
    #[must_use]
    pub fn besteht(&self, s: &Schluessel) -> bool {
        self.laeufe.contains_key(s)
    }

    /// Whether the person `nutzer` holds [`LAEUFE_JE_PERSON`] entries.
    #[must_use]
    pub fn person_voll(&self, nutzer: &str) -> bool {
        self.laeufe.keys().filter(|s| s.nutzer == nutzer).count() >= LAEUFE_JE_PERSON
    }

    /// Whether `port` is allowed for a run that is `offen`, of any person (part of stage 13).
    #[must_use]
    pub fn port_vergeben(&self, port: u16) -> bool {
        self.laeufe
            .values()
            .any(|e| e.zustand == Zustand::Offen && e.ports.contains(&port))
    }

    /// Whether a run of the person `nutzer` in the folder is `offen` (stage 14 for `projekt_loeschen`): the project of the
    /// person and the folder has one SID, and a run of another person in a folder with the same key has another.
    #[must_use]
    pub fn lauf_lebt(&self, nutzer: &str, ordner: &Ordner) -> bool {
        self.laeufe
            .iter()
            .any(|(s, e)| e.zustand == Zustand::Offen && s.nutzer == nutzer && &e.ordner == ordner)
    }

    /// The jobs of the runs that are `offen` (a listener in one of them is no listener of a forwarder, rule 4).
    #[must_use]
    pub fn offene_jobs(&self) -> Vec<Arc<J>> {
        self.laeufe
            .values()
            .filter(|e| e.zustand == Zustand::Offen)
            .map(|e| Arc::clone(&e.job))
            .collect()
    }

    /// The runs that are `offen`, of every person, for `peer` (stage 15): person, session, folder, agent and job. `peer` needs
    /// all of them: a process in the jobs of two runs is no peer (way (C), condition (d)), and a process in the job of a run of
    /// another person is no peer for the caller (finding H10).
    #[must_use]
    pub fn offene_laeufe(&self) -> Vec<OffenerLauf<J>> {
        self.laeufe
            .iter()
            .filter(|(_, e)| e.zustand == Zustand::Offen)
            .map(|(s, e)| OffenerLauf {
                nutzer: s.nutzer.clone(),
                sitzung: s.sitzung.clone(),
                ordner: e.ordner.clone(),
                agent: e.agent,
                start: e.start,
                job: Arc::clone(&e.job),
            })
            .collect()
    }

    /// Enters a run as `offen` after its job holds the agent: `agent` is its process id and its start time.
    ///
    /// # Errors
    /// `dienst.sitzung_besteht` if the person has an entry for the session, `dienst.grenze` if the person holds
    /// [`LAEUFE_JE_PERSON`] entries, `dienst.port_fremd` if a port is allowed for another run; the table stays as it was, and
    /// the job is dropped.
    pub fn eintragen(
        &mut self,
        s: Schluessel,
        ordner: Ordner,
        ports: Vec<u16>,
        id: u64,
        agent: (u32, u64),
        job: Arc<J>,
    ) -> Result<(), Code> {
        let (agent, start) = agent;
        if self.besteht(&s) {
            return Err(Code::SitzungBesteht);
        }
        if self.person_voll(&s.nutzer) {
            return Err(Code::Grenze);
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
                agent,
                start,
                zustand: Zustand::Offen,
                null: false,
                job,
            },
        );
        Ok(())
    }

    fn offen_mit_id(&mut self, id: u64) -> Option<&mut Eintrag<J>> {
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
        match self.offen_mit_id(id) {
            Some(e) => {
                e.zustand = zustand;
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
    #[must_use]
    pub fn zu_bestaetigen(&self, s: &Schluessel) -> Option<(u64, Arc<J>)> {
        self.laeufe
            .get(s)
            .filter(|e| e.zustand == Zustand::Offen && e.null)
            .map(|e| (e.id, Arc::clone(&e.job)))
    }

    /// The job of the run `id` emptied by itself: `offen` becomes `leer`, but only after the message of the completion port
    /// ([`Tabelle::null_gemeldet`]) and with the count `aktive` of the job at 0. Returns `true` if the run became `leer`.
    ///
    /// A run that is `leer` or `geschlossen` keeps its state.
    pub fn geleert(&mut self, id: u64, aktive: u32) -> bool {
        let gemeldet = self.offen_mit_id(id).is_some_and(|e| e.null);
        gemeldet && aktive == 0 && self.enden(id, Zustand::Leer)
    }

    /// The service closed or ended the job of the run `id` itself: `offen` becomes `geschlossen`. Returns `true` if the run was
    /// `offen`. A run that is `leer` stays `leer`.
    pub fn geschlossen(&mut self, id: u64) -> bool {
        self.enden(id, Zustand::Geschlossen)
    }

    /// The caller of `lauf_start` of the run `id` ended (finding W6): the entry goes, in any state, and nobody asks for it any
    /// more. Returns the state it had and its job; `offen` means the job still holds processes, which the caller ends.
    pub fn aufrufer_weg(&mut self, id: u64) -> Option<(Zustand, Arc<J>)> {
        let s = self
            .laeufe
            .iter()
            .find(|(_, e)| e.id == id)
            .map(|(s, _)| s.clone())?;
        self.laeufe.remove(&s).map(|e| (e.zustand, e.job))
    }

    /// The state of the run (`lauf_zustand`).
    ///
    /// # Errors
    /// `dienst.sitzung_unbekannt` without an entry of this person (stage 11).
    pub fn zustand(&self, s: &Schluessel) -> Result<Zustand, Code> {
        self.laeufe
            .get(s)
            .map(|e| e.zustand)
            .ok_or(Code::SitzungUnbekannt)
    }

    /// Removes the run (`lauf_ende`) and returns the state it had and its job; `offen` means the job still holds processes,
    /// which end when the last clone of the job is dropped.
    ///
    /// # Errors
    /// `dienst.sitzung_unbekannt` without an entry of this person (stage 11).
    pub fn beenden(&mut self, s: &Schluessel) -> Result<(Zustand, Arc<J>), Code> {
        self.laeufe
            .remove(s)
            .map(|e| (e.zustand, e.job))
            .ok_or(Code::SitzungUnbekannt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    type T = Tabelle<&'static str>;

    fn rein(t: &mut T, sitzung: &str, id: u64, ports: Vec<u16>) {
        t.eintragen(s(sitzung), o('a'), ports, id, (7, 0), Arc::new("job"))
            .expect("frei");
    }

    /// The emptying of a job as the service sees it: the message, then the count 0.
    fn leeren(t: &mut T, id: u64) -> bool {
        t.null_gemeldet(id).is_some() && t.geleert(id, 0)
    }

    #[test]
    fn ein_lauf_von_offen_bis_lauf_ende() {
        let mut t = T::default();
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
        let mut t = T::default();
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
        let mut t = T::default();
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
        let mut t = T::default();
        rein(&mut t, "s-1", 1, vec![1]);
        assert!(leeren(&mut t, 1));
        assert!(!t.geschlossen(1));
        assert!(!leeren(&mut t, 1));
        assert_eq!(t.zustand(&s("s-1")), Ok(Zustand::Leer));
        assert!(!t.geschlossen(9));
    }

    /// Counter check `eintrag_verfaellt_vor_starter` (finding W6): the entry of a run that is `leer` or `geschlossen` stays
    /// until `lauf_ende` or until its caller ends, however often and however late the starter asks.
    #[test]
    fn eintrag_verfaellt_vor_starter() {
        for leer in [true, false] {
            let mut t = T::default();
            rein(&mut t, "s-1", 1, vec![1]);
            assert!(if leer {
                leeren(&mut t, 1)
            } else {
                t.geschlossen(1)
            });
            let ende = if leer {
                Zustand::Leer
            } else {
                Zustand::Geschlossen
            };
            for _ in 0..3 {
                assert_eq!(t.zustand(&s("s-1")), Ok(ende));
                assert!(t.besteht(&s("s-1")));
            }
            // a new run of the person changes nothing at it
            rein(&mut t, "s-2", 2, vec![1]);
            assert_eq!(t.zustand(&s("s-1")), Ok(ende));
            assert_eq!(t.beenden(&s("s-1")).map(|z| z.0), Ok(ende));
            assert_eq!(t.zustand(&s("s-1")), Err(Code::SitzungUnbekannt));
        }
    }

    #[test]
    fn das_ende_des_aufrufers_nimmt_den_eintrag() {
        let mut t = T::default();
        rein(&mut t, "s-1", 1, vec![1]);
        rein(&mut t, "s-2", 2, vec![2]);
        rein(&mut t, "s-3", 3, vec![3]);
        assert!(leeren(&mut t, 2));
        assert!(t.geschlossen(3));
        // in any state the entry goes, and its session is free again
        assert_eq!(t.aufrufer_weg(1).map(|z| z.0), Some(Zustand::Offen));
        assert_eq!(t.aufrufer_weg(2).map(|z| z.0), Some(Zustand::Leer));
        assert_eq!(t.aufrufer_weg(3).map(|z| z.0), Some(Zustand::Geschlossen));
        assert!(t.aufrufer_weg(1).is_none());
        for n in ["s-1", "s-2", "s-3"] {
            assert_eq!(t.zustand(&s(n)), Err(Code::SitzungUnbekannt));
            assert!(!t.besteht(&s(n)));
        }
        assert!(!t.port_vergeben(1));
        rein(&mut t, "s-1", 4, vec![1]);
    }

    /// Counter check `haltefrist_umgangen`: `lauf_start` for a session in the state `leer` or `geschlossen` is refused with
    /// `dienst.sitzung_besteht` (Nachtrag 30.11.2026), now until `lauf_ende` or the end of the caller.
    #[test]
    fn haltefrist_umgangen() {
        for leer in [true, false] {
            let mut t = T::default();
            rein(&mut t, "s-1", 1, vec![1]);
            assert!(if leer {
                leeren(&mut t, 1)
            } else {
                t.geschlossen(1)
            });
            assert_eq!(
                t.eintragen(s("s-1"), o('b'), vec![2], 2, (7, 0), Arc::new("neu")),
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
        let mut t = T::default();
        rein(&mut t, "s-1", 1, vec![1]);
        assert_eq!(
            t.eintragen(s("s-1"), o('b'), vec![2], 2, (7, 0), Arc::new("neu")),
            Err(Code::SitzungBesteht)
        );
    }

    /// Counter check `eintraege_ohne_grenze` (finding W6): a person holds at most `LAEUFE_JE_PERSON` entries in any state; one
    /// more is `dienst.grenze`, another person is not counted, and an entry that goes makes room.
    #[test]
    fn eintraege_ohne_grenze() {
        let mut t = T::default();
        // the number of the contract (Nachtrag 01.12.2026, W6)
        for i in 0..32 {
            let id = u64::try_from(i).expect("klein");
            rein(&mut t, &format!("s-{i}"), id, vec![]);
            assert!(t.geschlossen(id));
        }
        assert!(t.person_voll("S-1-5-21-1"));
        assert_eq!(
            t.eintragen(s("s-x"), o('a'), vec![], 99, (7, 0), Arc::new("job")),
            Err(Code::Grenze)
        );
        assert!(!t.besteht(&s("s-x")));
        assert_eq!(
            t.eintragen(
                k("S-1-5-21-2", "s-x"),
                o('a'),
                vec![],
                99,
                (7, 0),
                Arc::new("job")
            ),
            Ok(())
        );
        assert!(t.aufrufer_weg(0).is_some());
        assert!(!t.person_voll("S-1-5-21-1"));
        rein(&mut t, "s-x", 100, vec![]);
    }

    #[test]
    fn jede_person_hat_ihre_eigenen_laeufe() {
        let mut t = T::default();
        rein(&mut t, "s-1", 1, vec![50101]);
        let fremd = k("S-1-5-21-2", "s-1");
        assert!(!t.besteht(&fremd));
        assert_eq!(t.zustand(&fremd), Err(Code::SitzungUnbekannt));
        assert!(t.beenden(&fremd).is_err());
        // the run of the first person stays
        assert_eq!(t.zustand(&s("s-1")), Ok(Zustand::Offen));
        // the same session of another person is a run of its own, but a port belongs to one run of any person
        assert_eq!(
            t.eintragen(
                fremd.clone(),
                o('a'),
                vec![50101],
                2,
                (7, 0),
                Arc::new("job")
            ),
            Err(Code::PortFremd)
        );
        assert_eq!(
            t.eintragen(
                fremd.clone(),
                o('a'),
                vec![50102],
                2,
                (7, 0),
                Arc::new("job")
            ),
            Ok(())
        );
        assert_eq!(t.offene_jobs().len(), 2);
        assert_eq!(t.beenden(&fremd).map(|z| z.0), Ok(Zustand::Offen));
        assert_eq!(t.zustand(&s("s-1")), Ok(Zustand::Offen));
    }

    #[test]
    fn ein_port_gehoert_nur_einem_offenen_lauf() {
        let mut t = T::default();
        rein(&mut t, "s-1", 1, vec![50101, 50102]);
        assert!(t.port_vergeben(50102));
        assert!(!t.port_vergeben(50103));
        assert_eq!(
            t.eintragen(
                s("s-2"),
                o('a'),
                vec![50103, 50102],
                2,
                (7, 0),
                Arc::new("job")
            ),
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
        let mut t = T::default();
        let ich = "S-1-5-21-1";
        assert!(!t.lauf_lebt(ich, &o('a')));
        rein(&mut t, "s-1", 1, vec![1]);
        t.eintragen(s("s-2"), o('b'), vec![2], 2, (7, 0), Arc::new("job"))
            .expect("frei");
        assert!(t.lauf_lebt(ich, &o('a')));
        assert!(!t.lauf_lebt(ich, &o('c')));
        // the same folder key of another person is another project
        assert!(!t.lauf_lebt("S-1-5-21-2", &o('a')));
        leeren(&mut t, 1);
        assert!(!t.lauf_lebt(ich, &o('a')));
        assert!(t.lauf_lebt(ich, &o('b')));
        t.beenden(&s("s-2")).expect("Eintrag");
        assert!(!t.lauf_lebt(ich, &o('b')));
    }

    #[test]
    fn die_offenen_laeufe_aller_personen() {
        let mut t = T::default();
        t.eintragen(s("s-1"), o('a'), vec![1], 1, (7, 300), Arc::new("a"))
            .expect("frei");
        t.eintragen(s("s-2"), o('b'), vec![2], 2, (7, 400), Arc::new("b"))
            .expect("frei");
        t.eintragen(
            k("S-1-5-21-2", "s-3"),
            o('a'),
            vec![3],
            3,
            (9, 500),
            Arc::new("c"),
        )
        .expect("frei");
        let kurz = |t: &T| -> Vec<_> {
            t.offene_laeufe()
                .iter()
                .map(|e| {
                    (
                        e.nutzer.clone(),
                        e.sitzung.as_str().to_owned(),
                        e.ordner.clone(),
                        e.agent,
                        e.start,
                        *e.job,
                    )
                })
                .collect()
        };
        let ich = "S-1-5-21-1".to_owned();
        let fremd = "S-1-5-21-2".to_owned();
        assert_eq!(
            kurz(&t),
            [
                (ich.clone(), "s-1".to_owned(), o('a'), 7, 300, "a"),
                (ich.clone(), "s-2".to_owned(), o('b'), 7, 400, "b"),
                (fremd.clone(), "s-3".to_owned(), o('a'), 9, 500, "c")
            ]
        );
        assert!(leeren(&mut t, 1));
        assert_eq!(
            kurz(&t),
            [
                (ich, "s-2".to_owned(), o('b'), 7, 400, "b"),
                (fremd, "s-3".to_owned(), o('a'), 9, 500, "c")
            ]
        );
    }
}
