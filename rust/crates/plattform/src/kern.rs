//! The stages 9 to 13 of the control pipe without the system: projects per person, the check of the agent and of the caller of
//! `lauf_start` (stage 12), rule 4 of the session ports (stage 13), the table of the runs behind a short lock, and the
//! confirmation of `leer` (contract, sections "Steuer-Pipe des Plattformdienstes" and "Weiterleiter und Sitzungsports").
//!
//! The system part ([`System`]) gathers facts and makes jobs; this module decides. The lock of the state is held only for
//! reading and changing the table and the projects, never while the system is asked about a process, a job is made or the
//! service waits (risk R-P1 of the plan): a request takes clones out of the state, releases the lock, asks the system, and
//! takes the lock again for the change. A change that no longer fits then (a session or a port taken meanwhile) is refused, and
//! the job made for it is dropped, which ends the agent.
//!
//! Threat model of rule 4 (Nachtrag 30.11.2026 in the contract): the opponents of the enclosure are the agent and other users.
//! A process of the person outside the container counts on the level of the person; it can name "Lauf starten" as its parent
//! (`PROC_THREAD_ATTRIBUTE_PARENT_PROCESS`) and is not told apart from a child of it.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use crate::antwort::{Antwort, Code, Zustand};
use crate::form::{Anfrage, Ordner, Sitzung};
use crate::steuerpipe::{Aufrufer, Bediener};
use crate::tabelle::{Schluessel, Tabelle, Uhr};

/// How long `lauf_zustand` waits for the confirmation of `leer` while the run is `offen` (contract `dienst`, 21a point 13 (k)).
pub const ZUSTAND_WARTEN: Duration = Duration::from_secs(1);
/// The step of that wait.
pub const ZUSTAND_SCHRITT: Duration = Duration::from_millis(10);
/// How long `lauf_start` reads the process list again while the agent is not yet suspended ([`Kern::liste_fuer`]).
pub const ANGEHALTEN_WARTEN: Duration = Duration::from_millis(500);
/// The step of that wait.
pub const ANGEHALTEN_SCHRITT: Duration = Duration::from_millis(10);

/// `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`: the limits of the security job. Never `JOB_OBJECT_LIMIT_BREAKAWAY_OK` (`0x800`) or
/// `JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK` (`0x1000`): no process of the run may leave the job (W6).
pub const JOB_GRENZEN: u32 = 0x0000_2000;
/// The bits a limit of the security job must never have: `BREAKAWAY_OK` and `SILENT_BREAKAWAY_OK`.
pub const JOB_VERBOTEN: u32 = 0x0000_0800 + 0x0000_1000;

/// The name of the one capability of the agent (decision of the orchestrator, 30.11.2026): its SID comes from
/// `DeriveCapabilitySidsFromName`. The agent carries exactly this capability and no other.
pub const FAEHIGKEIT: &str = "werkbankEinschluss";

/// The rights of the service on the agent: `PROCESS_SET_QUOTA | PROCESS_TERMINATE` (`0x101`, the assignment to the job) and
/// `PROCESS_QUERY_LIMITED_INFORMATION` (`0x1000`, the check). Decision of the orchestrator, 30.11.2026.
pub const RECHTE_AGENT: u32 = 0x0000_1101;
/// The rights of the service on the caller of `lauf_start` (the starter of the form `geerbt`): `SYNCHRONIZE` (its end ends the
/// run) and `PROCESS_QUERY_LIMITED_INFORMATION`.
pub const RECHTE_AUFRUFER: u32 = 0x0010_1000;
/// Rights the service never asks for on a process of the person: `PROCESS_QUERY_INFORMATION` (`0x400`), `PROCESS_VM_READ`
/// (`0x10`) and `PROCESS_DUP_HANDLE` (`0x40`).
pub const RECHTE_VERBOTEN: u32 = 0x0400 + 0x0010 + 0x0040;

/// One process from the list of the system (no handle needed).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Eintrag {
    /// The process id.
    pub pid: u32,
    /// The process id of its parent at its start.
    pub eltern: u32,
    /// Its start time as a FILETIME.
    pub start: u64,
    /// Whether it is suspended by the rule of 30.11.2026: one thread, waiting with the reason `Suspended`, no user time, at
    /// most `systemdaten::prozess::WECHSEL_MAX` context switches.
    pub angehalten: bool,
    /// Whether its one thread stands before its first run: `Initialized` or `Ready`, no user time, no context switch.
    pub vor_dem_ersten_lauf: bool,
}

/// What the handle of an opened process says (`GetProcessTimes`, `IsProcessInJob`; `PROCESS_QUERY_LIMITED_INFORMATION`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prozessdaten {
    /// The start time of the opened process, as a FILETIME (against the reuse of a pid between the list and the handle).
    pub start: u64,
    /// Whether the process lies in a job.
    pub im_job: bool,
}

/// What the token of an opened process says (`OpenProcessToken` with `TOKEN_QUERY`). Only the token of the agent is read: the
/// user of the caller is the one of the impersonation at the pipe, and a process in an `AppContainer` cannot open the pipe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    /// The user SID.
    pub nutzer: String,
    /// The `AppContainer` SID, if the process runs in one.
    pub appcontainer: Option<String>,
    /// The capability SIDs of the token (`TokenCapabilities`), in their order.
    pub faehigkeiten: Vec<String>,
}

/// The owners of the listeners on one port of the loopback.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hoerer {
    /// The processes listening on `127.0.0.1`.
    pub v4: Vec<u32>,
    /// The processes listening on `[::1]`.
    pub v6: Vec<u32>,
}

/// The system part of the service.
pub trait System {
    /// An open handle on a process.
    type Griff;
    /// A security job, made by [`System::job`]; dropping it closes the job (its processes end).
    type Job;

    /// The `AppContainer` SID of the project of `nutzer` and `ordner`; `None` if it cannot be formed.
    fn projekt_sid(&self, nutzer: &str, ordner: &Ordner) -> Option<String>;
    /// The list of the processes; `None` if it cannot be read.
    fn liste(&self) -> Option<Vec<Eintrag>>;
    /// Opens the process `pid` with `rechte` and reads its start time and whether it lies in a job.
    fn oeffnen(&self, pid: u32, rechte: u32) -> Option<(Self::Griff, Prozessdaten)>;
    /// Reads the token of an opened process.
    fn token(&self, griff: &Self::Griff) -> Option<Token>;
    /// The SID of the capability [`FAEHIGKEIT`]; `None` if it cannot be formed.
    fn faehigkeit_sid(&self) -> Option<String>;
    /// The listeners on `port`; `None` if the tables cannot be read.
    fn hoerer(&self, port: u16) -> Option<Hoerer>;
    /// The processes in `job`; `None` if the list cannot be read.
    fn job_pids(&self, job: &Self::Job) -> Option<Vec<u32>>;
    /// Makes a security job with [`JOB_GRENZEN`], assigns the agent to it, reports its emptying with the key `id`
    /// ([`Kern::null_gemeldet`]) and the end of the caller ([`Kern::aufrufer_beendet`]).
    fn job(&self, agent: Self::Griff, aufrufer: Self::Griff, id: u64) -> Option<Self::Job>;
    /// The number of active processes in `job`.
    fn aktive(&self, job: &Self::Job) -> Option<u32>;
    /// Ends every process in `job` (`TerminateJobObject`); the job itself closes when it is dropped.
    fn beenden(&self, job: &Self::Job);
    /// Waits `dauer`; `false` when the service stops meanwhile.
    fn schlafen(&self, dauer: Duration) -> bool;
}

/// The state behind the lock.
struct Stand<U: Uhr, J> {
    /// The projects: the person and the folder key, with the `AppContainer` SID.
    projekte: BTreeMap<(String, Ordner), String>,
    tabelle: Tabelle<U, J>,
    naechste: u64,
}

/// The core of the service: the system and the state.
pub struct Kern<S: System, U: Uhr> {
    system: S,
    stand: Mutex<Stand<U, S::Job>>,
    /// Decision EP3: only the test build (feature `ohne_filter`) answers `projekt_neu` with success without the network limit.
    ohne_filter: bool,
}

/// The check of the agent (stage 12): suspended, with the `AppContainer` SID of the project and exactly the capability
/// `faehigkeit`, of the person of the caller, a child of the caller started after it, and the same process as in the list.
#[must_use]
pub fn agent_passt(
    agent: &Eintrag,
    daten: &Prozessdaten,
    token: &Token,
    aufrufer: &Aufrufer,
    aufrufer_eintrag: &Eintrag,
    projekt: &str,
    faehigkeit: &str,
) -> bool {
    agent.angehalten
        && token.appcontainer.as_deref() == Some(projekt)
        && token
            .faehigkeiten
            .iter()
            .map(String::as_str)
            .eq([faehigkeit])
        && token.nutzer == aufrufer.sid
        && daten.start == agent.start
        && agent.eltern == aufrufer.pid
        && aufrufer_eintrag.start <= agent.start
}

/// The check of the caller (stage 12): the opened process is the one of the list (its user is the one of the pipe).
#[must_use]
pub fn aufrufer_passt(eintrag: &Eintrag, daten: &Prozessdaten) -> bool {
    daten.start == eintrag.start
}

/// Rule 4 for the caller (Nachtrag 30.11.2026, in the checkable form of the decisions of the orchestrator): the caller lies in a
/// job, and its parent ("Lauf starten") is a living process of the list that started before the caller. The user of "Lauf
/// starten" is not read from the system: the user of the caller is the one of the pipe, and "Lauf starten" is its living parent
/// (EP4); a process of another account cannot name "Lauf starten" as its parent without `PROCESS_CREATE_PROCESS` on it.
#[must_use]
pub fn eltern_passt(
    aufrufer_eintrag: &Eintrag,
    aufrufer_daten: &Prozessdaten,
    eltern: Option<&Eintrag>,
) -> bool {
    aufrufer_daten.im_job
        && eltern
            .is_some_and(|e| e.pid == aufrufer_eintrag.eltern && e.start <= aufrufer_eintrag.start)
}

/// Rule 4 for one listener (Nachtrag 30.11.2026 to rule 4 (b)): a child of the parent of the caller, started after it, and in no
/// job of a run (the process lists of the own jobs). Its user follows from the structure, as for "Lauf starten".
#[must_use]
pub fn hoerer_passt(hoerer: Option<&Eintrag>, eltern: &Eintrag, in_lauf: bool) -> bool {
    !in_lauf && hoerer.is_some_and(|h| h.eltern == eltern.pid && h.start >= eltern.start)
}

/// Whether a port has a listener on `127.0.0.1` and on `[::1]`, each passing [`hoerer_passt`].
pub fn port_passt(h: &Hoerer, mut passt: impl FnMut(u32) -> bool) -> bool {
    !h.v4.is_empty() && !h.v6.is_empty() && h.v4.iter().chain(&h.v6).all(|p| passt(*p))
}

impl<S: System, U: Uhr> Kern<S, U> {
    /// A core with the system `system`, the clock `uhr` and the decision EP3 (`ohne_filter`: the test build).
    pub fn neu(system: S, uhr: U, ohne_filter: bool) -> Self {
        Self {
            system,
            stand: Mutex::new(Stand {
                projekte: BTreeMap::new(),
                tabelle: Tabelle::neu(uhr),
                naechste: 1,
            }),
            ohne_filter,
        }
    }

    /// The list of the processes for the check of the agent `pid` (decision of the orchestrator, 30.11.2026): read again, at most
    /// [`ANGEHALTEN_WARTEN`], while the one thread of the agent stands before its first run ([`Eintrag::vor_dem_ersten_lauf`]).
    /// A thread made with `CREATE_SUSPENDED` passes `Initialized` and sometimes `Ready` before it waits suspended (measured in
    /// the Windows VM, 30.11.2026). Any other state ends the wait at once; the check of stage 12 then decides (fail closed).
    fn liste_fuer(&self, pid: u32) -> Result<Vec<Eintrag>, Code> {
        let mut gewartet = Duration::ZERO;
        loop {
            let liste = self.system.liste().ok_or(Code::Intern)?;
            let fertig = liste
                .iter()
                .find(|e| e.pid == pid)
                .is_none_or(|e| !e.vor_dem_ersten_lauf);
            if fertig || gewartet >= ANGEHALTEN_WARTEN || !self.system.schlafen(ANGEHALTEN_SCHRITT)
            {
                return Ok(liste);
            }
            gewartet += ANGEHALTEN_SCHRITT;
        }
    }

    /// The system part.
    pub fn system(&self) -> &S {
        &self.system
    }

    /// The lock of the state; a thread that panicked with it leaves a state that is still whole (each change is one call).
    fn stand(&self) -> MutexGuard<'_, Stand<U, S::Job>> {
        self.stand
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn projekt_neu(&self, ordner: &Ordner, aufrufer: &Aufrufer) -> Result<Antwort, Code> {
        if !self.ohne_filter {
            // EP3: without the lasting block of the SID (step N1) the delivered build makes no project (fail closed)
            return Err(Code::Intern);
        }
        let sid = self
            .system
            .projekt_sid(&aufrufer.sid, ordner)
            .ok_or(Code::Intern)?;
        self.stand()
            .projekte
            .insert((aufrufer.sid.clone(), ordner.clone()), sid.clone());
        Ok(Antwort::Projekt { sid })
    }

    fn lauf_start(
        &self,
        ordner: &Ordner,
        sitzung: &Sitzung,
        pid: u32,
        ports: &[u16],
        aufrufer: &Aufrufer,
    ) -> Result<Antwort, Code> {
        let schluessel = Schluessel {
            nutzer: aufrufer.sid.clone(),
            sitzung: sitzung.clone(),
        };
        let (projekt, jobs) = {
            let mut st = self.stand();
            let projekt = st
                .projekte
                .get(&(aufrufer.sid.clone(), ordner.clone()))
                .cloned()
                .ok_or(Code::ProjektUnbekannt)?;
            if st.tabelle.besteht(&schluessel) {
                return Err(Code::SitzungBesteht);
            }
            (projekt, st.tabelle.offene_jobs())
        };
        // stage 12, without the lock
        let liste = self.liste_fuer(pid)?;
        let finde = |p: u32| liste.iter().find(|e| e.pid == p);
        let falsch = Code::ProzessFalsch;
        let a_eintrag = finde(aufrufer.pid).ok_or(falsch)?;
        let (a_griff, a_daten) = self
            .system
            .oeffnen(aufrufer.pid, RECHTE_AUFRUFER)
            .ok_or(falsch)?;
        let agent = finde(pid).ok_or(falsch)?;
        let (g_griff, g_daten) = self.system.oeffnen(pid, RECHTE_AGENT).ok_or(falsch)?;
        let g_token = self.system.token(&g_griff).ok_or(falsch)?;
        let faehigkeit = self.system.faehigkeit_sid().ok_or(Code::Intern)?;
        if !aufrufer_passt(a_eintrag, &a_daten)
            || !agent_passt(
                agent,
                &g_daten,
                &g_token,
                aufrufer,
                a_eintrag,
                &projekt,
                &faehigkeit,
            )
        {
            return Err(falsch);
        }
        // stage 13 (rule 4 with the parent of the caller as reference), without the lock
        let fremd = Code::PortFremd;
        let eltern = finde(a_eintrag.eltern);
        if !eltern_passt(a_eintrag, &a_daten, eltern) {
            return Err(fremd);
        }
        let eltern = eltern.ok_or(fremd)?;
        let mut in_laeufen = Vec::new();
        for job in &jobs {
            in_laeufen.extend(self.system.job_pids(job).ok_or(Code::Intern)?);
        }
        for port in ports {
            let h = self.system.hoerer(*port).ok_or(Code::Intern)?;
            let passt = |p: u32| hoerer_passt(finde(p), eltern, in_laeufen.contains(&p));
            if !port_passt(&h, passt) {
                return Err(fremd);
            }
        }
        drop(jobs);
        let id = {
            let mut st = self.stand();
            // stage 13: a port allowed for another run (checked again when the run is entered)
            if ports.iter().any(|p| st.tabelle.port_vergeben(*p)) {
                return Err(fremd);
            }
            let id = st.naechste;
            st.naechste += 1;
            id
        };
        let job = Arc::new(self.system.job(g_griff, a_griff, id).ok_or(Code::Intern)?);
        // the change: a session or a port taken meanwhile refuses it, and the job ends with the agent
        self.stand()
            .tabelle
            .eintragen(schluessel, ordner.clone(), ports.to_vec(), id, job)?;
        Ok(Antwort::Ok)
    }

    fn lauf_zustand(&self, sitzung: &Sitzung, aufrufer: &Aufrufer) -> Result<Antwort, Code> {
        let schluessel = Schluessel {
            nutzer: aufrufer.sid.clone(),
            sitzung: sitzung.clone(),
        };
        let mut gewartet = Duration::ZERO;
        loop {
            let faellig = self.stand().tabelle.zu_bestaetigen(&schluessel);
            if let Some((id, job)) = faellig {
                self.bestaetigen(id, &job);
            }
            let zustand = self.stand().tabelle.zustand(&schluessel)?;
            if zustand != Zustand::Offen
                || gewartet >= ZUSTAND_WARTEN
                || !self.system.schlafen(ZUSTAND_SCHRITT)
            {
                return Ok(Antwort::Zustand(zustand));
            }
            gewartet += ZUSTAND_SCHRITT;
        }
    }

    /// Counts the active processes of the job of the run `id` (without the lock) and empties the run at 0; otherwise the run
    /// waits for the next message.
    fn bestaetigen(&self, id: u64, job: &S::Job) {
        match self.system.aktive(job) {
            Some(n) => {
                // a count above 0 leaves the run `offen`; it is counted again at the next request
                self.stand().tabelle.geleert(id, n);
            }
            None => self.schliessen(id),
        }
    }

    /// The service ends the run `id` itself (fail closed): `offen` becomes `geschlossen`, and every process of its job ends.
    fn schliessen(&self, id: u64) {
        let job = {
            let mut st = self.stand();
            let job = st.tabelle.job_offen(id);
            st.tabelle.geschlossen(id);
            job
        };
        if let Some(job) = job {
            self.system.beenden(&job);
        }
    }

    fn lauf_ende(&self, sitzung: &Sitzung, aufrufer: &Aufrufer) -> Result<Antwort, Code> {
        let schluessel = Schluessel {
            nutzer: aufrufer.sid.clone(),
            sitzung: sitzung.clone(),
        };
        let (_, job) = self.stand().tabelle.beenden(&schluessel)?;
        // outside the lock: every process of the job ends, and the job closes when its last clone goes
        self.system.beenden(&job);
        Ok(Antwort::Ok)
    }

    /// The completion port of the job of the run `id` reported that it has no active process (`JOB_OBJECT_MSG_ACTIVE_PROCESS_ZERO`).
    pub fn null_gemeldet(&self, id: u64) {
        let job = self.stand().tabelle.null_gemeldet(id);
        if let Some(job) = job {
            self.bestaetigen(id, &job);
        }
    }

    /// The caller of `lauf_start` of the run `id` ended: the service ends the run (the job closes, its processes end, the
    /// permissions go), whatever its checks said (decision of the orchestrator, 30.11.2026). A run that is `leer` stays `leer`.
    pub fn aufrufer_beendet(&self, id: u64) {
        self.schliessen(id);
    }
}

impl<S: System, U: Uhr> Bediener for Kern<S, U> {
    fn antworten(&self, anfrage: &Anfrage, aufrufer: &Aufrufer) -> Antwort {
        let aus = match anfrage {
            Anfrage::ProjektNeu { ordner } => self.projekt_neu(ordner, aufrufer),
            Anfrage::LaufStart {
                ordner,
                sitzung,
                pid,
                ports,
            } => self.lauf_start(ordner, sitzung, *pid, ports, aufrufer),
            Anfrage::LaufZustand { sitzung } => self.lauf_zustand(sitzung, aufrufer),
            Anfrage::LaufEnde { sitzung } => self.lauf_ende(sitzung, aufrufer),
            // `projekt_loeschen` comes with the helper (step N2), `peer` with step G4: until then fail closed
            Anfrage::ProjektLoeschen { .. } | Anfrage::Peer(_) => Err(Code::Intern),
        };
        aus.unwrap_or_else(Antwort::Fehler)
    }
}
