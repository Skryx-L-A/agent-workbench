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
//! The network limit per `AppContainer` SID (contract, addendum "Netzgrenze je AppContainer-SID (Schritt N1)") follows the same
//! rule (point 9): the filter engine and the admin helper are called without the lock of the state. The project operations
//! (`projekt_neu`, `projekt_loeschen` and the check at the start of the service) run one after the other under a lock of their
//! own ([`Kern::projektsperre`]), which is taken before the lock of the state and never inside it; `peer` and `lauf_zustand`
//! never take it. Order of the objects: the block of a SID stands before the helper sets its exception, and the exception is
//! gone, read back by the service itself, before its block goes; never an exception without a block.
//!
//! Threat model of rule 4 (Nachtrag 30.11.2026 in the contract): the opponents of the enclosure are the agent and other users.
//! A process of the person outside the container counts on the level of the person; it can name "Lauf starten" as its parent
//! (`PROC_THREAD_ATTRIBUTE_PARENT_PROCESS`) and is not told apart from a child of it.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::antwort::{Antwort, Code, Zustand};
use crate::ereignis::{self, Anlass, Quelle};
use crate::form::{Anfrage, Ordner, Peer, Sitzung};
use crate::steuerpipe::{Aufrufer, Bediener};
use crate::tabelle::{Schluessel, Tabelle};
use crate::wfp;

pub mod helfer;

/// How long `lauf_zustand` waits for the confirmation of `leer` while the run is `offen` (contract `dienst`, 21a point 13 (k)):
/// at most so many steps, and at most so long on the clock of the system part from the start of the request ([`System::jetzt`]),
/// whichever ends first (decision of the orchestrator, 17.12.2026).
pub const ZUSTAND_WARTEN: Duration = Duration::from_secs(1);
/// The step of that wait.
pub const ZUSTAND_SCHRITT: Duration = Duration::from_millis(10);
/// How long `lauf_start` reads the process list again while the agent is not yet suspended ([`Kern::liste_fuer`]).
pub const ANGEHALTEN_WARTEN: Duration = Duration::from_millis(500);
/// The step of that wait.
pub const ANGEHALTEN_SCHRITT: Duration = Duration::from_millis(10);

thread_local! {
    /// The source of the last `dienst.intern` the core made for the request this thread serves (finding W16, 09.12.2026). The frame
    /// serves one connection on one thread from the read to the answer, and the core calls the engine and the system part on that
    /// thread, so the source of one request never meets another. [`Kern::antworten_mit_quelle`] empties it before the request
    /// and takes it after; only the protocol line of event 118 reads it, never a decision.
    static QUELLE: Cell<Option<Quelle>> = const { Cell::new(None) };
}

/// Notes `quelle` as the source of the `dienst.intern` that the caller returns, and gives that code.
fn intern(quelle: Quelle) -> Code {
    QUELLE.with(|q| q.set(Some(quelle)));
    Code::Intern
}

/// `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`: the limits of the security job. Never `JOB_OBJECT_LIMIT_BREAKAWAY_OK` (`0x800`) or
/// `JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK` (`0x1000`): no process of the run may leave the job (W6).
pub const JOB_GRENZEN: u32 = 0x0000_2000;
/// The bits a limit of the security job must never have: `BREAKAWAY_OK` and `SILENT_BREAKAWAY_OK`.
pub const JOB_VERBOTEN: u32 = 0x0000_0800 + 0x0000_1000;

/// The most projects of one person (finding K2, decision of the orchestrator, 01.12.2026). Every project holds a lasting block
/// of its SID and an entry in the loopback list of the whole machine, which the helper reads and writes whole on every change;
/// without a limit any interactive user could make the list grow without end. A person works on a few dozen projects at most
/// (derived, not measured); a further project needs `projekt_loeschen` of an old one first. A request over the limit is
/// `dienst.grenze`, and nothing changes.
pub const PROJEKTE_JE_PERSON: usize = 32;

/// The name of the capability of the enclosure (decision of the orchestrator, 30.11.2026): its SID comes from
/// `DeriveCapabilitySidsFromName`. The agent carries exactly this capability and the one of its run ([`lauf_faehigkeit`]), in
/// this order, and no other.
pub const FAEHIGKEIT: &str = "werkbankEinschluss";

/// The prefix of the name of the capability of one run (way "Capability je Lauf", decision of the orchestrator, 01.12.2026).
pub const LAUF_FAEHIGKEIT: &str = "werkbankLauf";

/// The name of the capability of the run of the person `nutzer` (user SID as text) and the session `sitzung`:
/// `werkbankLauf.<user SID>.<session>`. The default access list of the agent gives `GA` to its SID instead of the `AppContainer`
/// SID, so that only processes of the same run pass the check of the app container on threads and children. Within one person a
/// session names one entry of the table at a time; the user SID keeps the names of two persons apart.
#[must_use]
pub fn lauf_faehigkeit(nutzer: &str, sitzung: &Sitzung) -> String {
    format!("{LAUF_FAEHIGKEIT}.{nutzer}.{}", sitzung.as_str())
}

/// The rights of the service on the agent: `PROCESS_SET_QUOTA | PROCESS_TERMINATE` (`0x101`, the assignment to the job) and
/// `PROCESS_QUERY_LIMITED_INFORMATION` (`0x1000`, the check). Decision of the orchestrator, 30.11.2026.
pub const RECHTE_AGENT: u32 = 0x0000_1101;
/// The rights of the service on the caller of `lauf_start` (the starter of the form `geerbt`): `SYNCHRONIZE` (its end ends the
/// run) and `PROCESS_QUERY_LIMITED_INFORMATION`.
pub const RECHTE_AUFRUFER: u32 = 0x0010_1000;
/// The rights of the service on a peer (stage 15): `PROCESS_QUERY_LIMITED_INFORMATION` only, enough for the exit code, the start
/// time, `IsProcessInJob` and the token. It must lie within the rights the list of the agent gives the service
/// ([`RECHTE_AGENT`]); `SYNCHRONIZE` is not among them (measured in the Windows VM, 01.12.2026: with `0x101000` the service
/// could not open the agent, and every `peer` was `dienst.peer_unbekannt`). Never more (`RECHTE_VERBOTEN`).
pub const RECHTE_PEER: u32 = 0x0000_1000;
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
    /// The start time of its one thread as a FILETIME (decision of the orchestrator, 02.12.2026); `0` when it has not exactly one
    /// thread. Only for the protocol line of a rejection by [`agent_frisch`] (decision of the orchestrator, 02.12.2026; no threshold).
    pub faden_start: u64,
    /// The context switches of its one thread; `0` when it has not exactly one thread. For the protocol line of a rejection.
    pub wechsel: u32,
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
    /// Whether it still runs (exit code `STILL_ACTIVE`).
    pub lebt: bool,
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
    /// Whether the loader of the process `pid` that started at `start` never ran: its `PEB.Ldr` is NULL, so it never ran code in
    /// user mode (decision of the orchestrator, 01.12.2026). The system part reads only this one field, with a handle of its own
    /// that it closes before it returns, and keeps nothing of it but this answer. `None` when the handle or the field cannot be
    /// had, or the process is another one (start time).
    fn lader_leer(&self, pid: u32, start: u64) -> Option<bool>;
    /// The measured values of the opened agent for stage 12 ([`RECHTE_AGENT`] holds `PROCESS_QUERY_LIMITED_INFORMATION`): its six
    /// I/O counters (`GetProcessIoCounters`) and its process cycles (`QueryProcessCycleTime`); a field is `None` when its query
    /// fails. See [`agent_frisch`].
    fn kennzahlen(&self, griff: &Self::Griff) -> Kennzahlen;
    /// Writes the one protocol line of a stage-12 rejection by [`agent_frisch`] ([`stufe12_zeile`]): only measured numbers, no
    /// contents (decision of the orchestrator, 02.12.2026, point 5).
    fn protokoll_stufe12(&self, kennzahlen: &Kennzahlen, abstand: u64, wechsel: u32);
    /// Writes one line of [`crate::ereignis`] that is no refusal, such as event 130 ([`crate::ereignis::erlaubnis_bleibt`]),
    /// into the Application log, source `wb-plattform`, without the flood brake. The core decides the line; a failed write
    /// changes no decision.
    fn ereignis(&self, ereignis: &ereignis::Ereignis);
    /// The SID of the capability `name` (`DeriveCapabilitySidsFromName`); `None` if it cannot be formed.
    fn faehigkeit_sid(&self, name: &str) -> Option<String>;
    /// The listeners on `port`; `None` if the tables cannot be read.
    fn hoerer(&self, port: u16) -> Option<Hoerer>;
    /// The processes in `job`; `None` if the list cannot be read.
    fn job_pids(&self, job: &Self::Job) -> Option<Vec<u32>>;
    /// The owners of the TCP connections on the loopback in the state `ESTABLISHED` from the local port `quelle` to the remote
    /// port `ziel`, both ends on `127.0.0.1` (V4) or both on `::1` (V6), from the tables V4 and V6 together; `None` if a table
    /// cannot be read. Each call reads the tables anew.
    fn verbindung(&self, quelle: u16, ziel: u16) -> Option<Vec<u32>>;
    /// Whether the opened process lies in `job` (`IsProcessInJob`); `None` if the question fails.
    fn im_job(&self, griff: &Self::Griff, job: &Self::Job) -> Option<bool>;
    /// Makes a security job with [`JOB_GRENZEN`], assigns the agent to it and reports its emptying with the key `id`
    /// ([`Kern::null_gemeldet`]).
    fn job(&self, agent: Self::Griff, id: u64) -> Option<Self::Job>;
    /// Watches the caller of the run `id` after the run is entered: its end, also one before this call, reports
    /// [`Kern::aufrufer_beendet`]; a failed wait as well (fail closed). The watch ends with the job (findings W-1, W-2 and H-1 of
    /// the review of the platform service, decision of the orchestrator, 01.12.2026). `false` if the watch cannot start.
    fn wachen(&self, job: &Self::Job, aufrufer: Self::Griff, id: u64) -> bool;
    /// The number of active processes in `job`.
    fn aktive(&self, job: &Self::Job) -> Option<u32>;
    /// Ends every process in `job` (`TerminateJobObject`); the job itself closes when it is dropped.
    fn beenden(&self, job: &Self::Job);
    /// Waits `dauer`; `false` when the service stops meanwhile.
    fn schlafen(&self, dauer: Duration) -> bool;
    /// The present moment on the clock of the system part (`Instant::now()` under Windows). A loaded machine sleeps longer than
    /// asked, so `lauf_zustand` bounds its wait by this clock beside its steps.
    fn jetzt(&self) -> Instant;
    /// The lock of the state is poisoned (decision of the orchestrator, 02.12.2026): the service ends. The system part writes one
    /// protocol line with only the code [`VERGIFTET_ZEILE`] and then ends the process with [`VERGIFTET_CODE`], without
    /// `SERVICE_STOPPED`, also when the line fails. The service control manager counts that as a crash and starts the service
    /// again; the end of the process closes every job, and `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` ends every agent. Under Windows
    /// it never returns; a dummy of a test returns, and the caller then answers `dienst.intern` as before (fail closed).
    fn vergiftet(&self);
    /// Lays what is missing of the lasting block of the SID `sid` over handle A of the filter engine: provider, sublayer and the
    /// pair V4 and V6, in one transaction with its read back ([`wfp::sperre_anlegen`], one attempt). Nothing of a failed run
    /// stands afterwards.
    ///
    /// # Errors
    /// [`wfp::Fehler`], also for a text that is no SID.
    fn sperre(&self, sid: &str) -> Result<(), wfp::Fehler>;
    /// Deletes both lasting blocks of `sid` over handle A in one transaction ([`wfp::sperre_loeschen`], one attempt); a block that
    /// is gone already is success. The sublayer and the provider stay.
    ///
    /// # Errors
    /// [`wfp::Fehler`], also for a text that is no SID.
    fn sperre_weg(&self, sid: &str) -> Result<(), wfp::Fehler>;
    /// Lays the permissions of one run over handle B, the dynamic session, per port the pair V4 and V6 in one transaction
    /// ([`wfp::erlaubnis_anlegen`], one attempt), and gives their keys. Handle B lives as long as the process of the service, so
    /// every permission falls with it.
    ///
    /// # Errors
    /// [`wfp::Fehler`], also for a text that is no SID.
    fn erlaubnis(&self, sid: &str, ports: &[u16]) -> Result<Vec<wfp::Kennung>, wfp::Fehler>;
    /// Deletes the permissions `schluessel` over handle B in one transaction ([`wfp::erlaubnis_loeschen`], one attempt).
    ///
    /// # Errors
    /// [`wfp::Fehler`].
    fn erlaubnis_weg(&self, schluessel: &[wfp::Kennung]) -> Result<(), wfp::Fehler>;
    /// One request at the admin helper ([`helfer::PIPE`]): sends `zeile` with an LF and gives the answer line without its LF,
    /// all within [`helfer::FRIST`]. `None` when there is no answer: the pipe is missing, the limit passed, or the server of the
    /// pipe fails the check of the system part. The service never holds the lock of its state during this call.
    fn helfer(&self, zeile: &str) -> Option<Vec<u8>>;
    /// The SIDs of the list of the loopback exceptions, read by the service itself (`NetworkIsolationGetAppContainerConfig`);
    /// `None` when the list cannot be read whole.
    fn ausnahmen(&self) -> Option<Vec<String>>;
}

/// The exit code of the process when the lock of the state is poisoned (`EX_SOFTWARE`, decision of the orchestrator, 02.12.2026).
pub const VERGIFTET_CODE: i32 = 70;

/// The one protocol line when the lock of the state is poisoned: only the code, no contents.
pub const VERGIFTET_ZEILE: &str = "kern vergiftet exit=70";

/// The session whose `lauf_zustand` panics under the lock, only in the test build (feature `vergiftung_test`), never in the
/// delivered build: the switch of the measurement of a poisoned lock (decision of the orchestrator, 02.12.2026).
pub const VERGIFTUNG_SITZUNG: &str = "vergiftung-test";

/// Whether `sitzung` is the session of the switch ([`VERGIFTUNG_SITZUNG`]). Built in every build, so that its cases run in each;
/// only the test build calls it.
#[must_use]
pub fn vergiftungssitzung(sitzung: &Sitzung) -> bool {
    sitzung.as_str() == VERGIFTUNG_SITZUNG
}

/// The permissions of one run in the filter engine (point 5 of the addendum): its key in the table, its folder and the keys of its
/// filters (two per port).
struct Erlaubnis {
    lauf: Schluessel,
    ordner: Ordner,
    schluessel: Vec<wfp::Kennung>,
}

/// The state behind the lock.
struct Stand<J> {
    /// The projects: the person and the folder key, with the `AppContainer` SID.
    projekte: BTreeMap<(String, Ordner), String>,
    tabelle: Tabelle<J>,
    naechste: u64,
    /// The permissions of the runs whose job has not ended yet, by the id of the run.
    erlaubnisse: BTreeMap<u64, Erlaubnis>,
    /// Permissions whose delete failed, by person and folder: `projekt_loeschen` of the project tries them again, and the end of
    /// the process of the service takes them in any case (point 5 of the addendum).
    reste: Vec<((String, Ordner), Vec<wfp::Kennung>)>,
    /// The check at the start of the service was green once (point 17 of the addendum).
    start_gruen: bool,
}

/// The core of the service: the system and the state.
pub struct Kern<S: System> {
    system: S,
    stand: Mutex<Stand<S::Job>>,
    /// The project operations one after the other ([`Kern::projektsperre`]).
    projekte: Mutex<()>,
}

/// The one owner of a connection ([`System::verbindung`]): `None` without an owner or with two different ones.
#[must_use]
pub fn einziger(besitzer: &[u32]) -> Option<u32> {
    let erster = *besitzer.first()?;
    besitzer.iter().all(|p| *p == erster).then_some(erster)
}

/// The number of projects of the person `nutzer`.
fn projekte_der_person(projekte: &BTreeMap<(String, Ordner), String>, nutzer: &str) -> usize {
    projekte.keys().filter(|(n, _)| n == nutzer).count()
}

/// The measured values of the agent at stage 12 (decision of the orchestrator, 02.12.2026): its six I/O counters in the order of
/// `IO_COUNTERS` (read, write and other operations, then read, write and other bytes) and its process cycles. A field is `None`
/// when its query failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Kennzahlen {
    /// The six I/O counters of the process (`GetProcessIoCounters`).
    pub io: Option<[u64; 6]>,
    /// The process cycles (`QueryProcessCycleTime`); only for the protocol line, no threshold.
    pub zyklen: Option<u64>,
}

/// The one protocol line of a stage-12 rejection (decision of the orchestrator, 02.12.2026): only the code and numbers, never a
/// path, a name of a person, project or program, and no contents (the Application log is read by every logged-in user). A value
/// whose query failed is left out.
#[must_use]
pub fn stufe12_zeile(kennzahlen: &Kennzahlen, abstand: u64, wechsel: u32) -> String {
    let mut teile = vec![String::from("stufe12 abgewiesen")];
    if let Some(io) = kennzahlen.io {
        let werte: Vec<String> = io.iter().map(u64::to_string).collect();
        teile.push(format!("io={}", werte.join(",")));
    }
    if let Some(zyklen) = kennzahlen.zyklen {
        teile.push(format!("zyklen={zyklen}"));
    }
    teile.push(format!("abstand={abstand} wechsel={wechsel}"));
    teile.join(" ")
}

/// Stage 12, the freshness of the agent (decision of the orchestrator, 02.12.2026, to G5 OPEN 2), apart from the switch cap and
/// `PEB.Ldr` NULL, which stay: all six I/O counters of the agent are 0. A real agent made with `CREATE_SUSPENDED` never ran, so it
/// did no I/O of its own; a forger that ran the loader opened files and mapped sections, so its counters are above 0 (VM-measured
/// 02.12.2026, see the contract). The counters count ended threads too, and no process can reset them. A failed query is not fresh
/// (fail closed). The distance of the thread start and the cycles are no threshold; they go only to the protocol line.
/// alt: the thread start at most `ABSTAND_MAX` (1 ms) after the process and at most `ZYKLEN_MAX` (1 million) cycles.
#[must_use]
pub fn agent_frisch(kennzahlen: &Kennzahlen) -> bool {
    kennzahlen.io == Some([0; 6])
}

/// The check of the agent (stage 12, together with [`System::lader_leer`] in `lauf_start`): suspended, with the `AppContainer` SID of the project and exactly the capabilities
/// `faehigkeiten` in their order (the one of the enclosure and the one of the run), of the person of the caller, a child of the
/// caller started after it, and the same process as in the list.
#[must_use]
pub fn agent_passt(
    agent: &Eintrag,
    daten: &Prozessdaten,
    token: &Token,
    aufrufer: &Aufrufer,
    aufrufer_eintrag: &Eintrag,
    projekt: &str,
    faehigkeiten: &[String],
) -> bool {
    agent.angehalten
        && token.appcontainer.as_deref() == Some(projekt)
        && token.faehigkeiten == faehigkeiten
        && token.nutzer == aufrufer.sid
        && daten.start == agent.start
        && agent.eltern == aufrufer.pid
        && aufrufer_eintrag.start <= agent.start
}

/// The check of the caller (stage 12): the opened process is the one of the list, and it still runs (finding W-1 of the review of
/// the platform service, decision of the orchestrator, 01.12.2026). The token of the caller is not read: the service account cannot
/// open the token of a process of another account (measured). Every run still rests on the reliable pipe SID through
/// [`agent_passt`]: the token user of the agent equals `aufrufer.sid`, and its parent is the caller pid (decision of the
/// orchestrator, 02.12.2026).
#[must_use]
pub fn aufrufer_passt(eintrag: &Eintrag, daten: &Prozessdaten) -> bool {
    daten.start == eintrag.start && daten.lebt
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

/// The key of a run in the table: the user SID of the caller and the session (finding K1, decision of the orchestrator): a
/// caller never reaches the run of another person, and the same session name of two persons gives two runs.
#[must_use]
pub fn schluessel(aufrufer: &Aufrufer, sitzung: &Sitzung) -> Schluessel {
    Schluessel {
        nutzer: aufrufer.sid.clone(),
        sitzung: sitzung.clone(),
    }
}

impl<S: System> Kern<S> {
    /// A core with the system `system`. Every build runs `projekt_neu` and `projekt_loeschen` with the filter engine and the
    /// helper (decision of the orchestrator, 11.12.2026, EP3 lifted); where the block is missing they refuse (fail closed).
    pub fn neu(system: S) -> Self {
        Self {
            system,
            stand: Mutex::new(Stand {
                projekte: BTreeMap::new(),
                tabelle: Tabelle::neu(),
                naechste: 1,
                erlaubnisse: BTreeMap::new(),
                reste: Vec::new(),
                start_gruen: false,
            }),
            projekte: Mutex::new(()),
        }
    }

    /// The list of the processes for the check of the agent `pid` (decision of the orchestrator, 30.11.2026): read again, at most
    /// [`ANGEHALTEN_WARTEN`], while the one thread of the agent stands before its first run ([`Eintrag::vor_dem_ersten_lauf`]).
    /// A thread made with `CREATE_SUSPENDED` passes `Initialized`, `Ready` and `Running` before it waits suspended (measured in
    /// the Windows VM, 30.11. and 01.12.2026). The wait goes on only while the loader of the agent never ran
    /// ([`System::lader_leer`], decision of the orchestrator, 01.12.2026). Any other state ends the wait at once; the check of
    /// stage 12 then decides (fail closed). The request is never repeated.
    fn liste_fuer(&self, pid: u32) -> Result<Vec<Eintrag>, Code> {
        let mut gewartet = Duration::ZERO;
        loop {
            let liste = self.system.liste().ok_or(Code::Intern)?;
            // waiting only before the suspension and while the loader never ran (decision of the orchestrator, 01.12.2026)
            let fertig = liste.iter().find(|e| e.pid == pid).is_none_or(|e| {
                !e.vor_dem_ersten_lauf || self.system.lader_leer(e.pid, e.start) != Some(true)
            });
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

    /// The lock of the state. A poisoned lock (a thread panicked while it held the guard, e.g. a panic in `antworten` that the
    /// connection thread of the frame caught, finding U1) is fail closed: every decision that reads it ends as
    /// [`Code::Intern`] (`dienst.intern`), never as a grant (decision of the orchestrator, 02.12.2026). The lock is never
    /// recovered with `into_inner`, since a panic under it may leave the state torn. The first reader of a poisoned lock ends the
    /// service ([`System::vergiftet`], decision of the orchestrator, 02.12.2026); `dienst.intern` stays the answer where the
    /// system part returns (a test).
    fn stand(&self) -> Result<MutexGuard<'_, Stand<S::Job>>, Code> {
        self.stand.lock().map_err(|_| {
            self.system.vergiftet();
            intern(Quelle::Stand)
        })
    }

    /// Whether the lock of the state is poisoned.
    pub fn vergiftet(&self) -> bool {
        self.stand.is_poisoned()
    }

    /// The lock of the project operations: `projekt_neu`, `projekt_loeschen` and the check at the start of the service run one
    /// after the other, so the order block, exception, read back of one SID is never mixed with another operation on it. It is
    /// taken before the lock of the state, never while that is held. It guards no data, so a panic under it leaves nothing torn,
    /// and a poisoned lock is taken all the same.
    fn projektsperre(&self) -> MutexGuard<'_, ()> {
        self.projekte.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// One call of the filter engine with the one repetition of a busy lock (point 8 of the addendum): fails the start of the
    /// transaction with `FWP_E_TIMEOUT`, the service waits [`wfp::WIEDERHOLUNG`] and tries once more. Every error is
    /// `dienst.intern`, also a stop of the service during the wait. The step and the code of the error are the source of the
    /// line of event 118 (finding W16, 09.12.2026).
    fn engine<T>(&self, lauf: impl FnMut() -> Result<T, wfp::Fehler>) -> Result<T, Code> {
        self.engine_fehler(lauf).map_err(|f| {
            intern(Quelle::Engine(f));
            f.antwort()
        })
    }

    /// [`Kern::engine`] with the error of the engine itself: the step and the code of the last attempt; a stop of the service
    /// during the wait gives the error of the first attempt.
    fn engine_fehler<T>(
        &self,
        mut lauf: impl FnMut() -> Result<T, wfp::Fehler>,
    ) -> Result<T, wfp::Fehler> {
        match lauf() {
            Err(f) if f.schritt == wfp::Schritt::Beginn && wfp::wiederholen(f.code) => {
                if !self.system.schlafen(wfp::WIEDERHOLUNG) {
                    return Err(f);
                }
                lauf()
            }
            ende => ende,
        }
    }

    /// `projekt_neu` (point 3 of the addendum): the lasting block of the SID first, read back in its transaction, then the
    /// helper with `SETZE`; only then the project enters the table. A block that stands already is no error (a second call, or a
    /// project from the time before a restart of the service). Without an answer of the helper the block stands and the
    /// exception not: stage 16. Neither call holds the lock of the state.
    ///
    /// Fail closed (decision of the orchestrator, 11.12.2026, in place of the switch EP3): success only when the pair V4 and V6
    /// stands, read back in its transaction, and the helper confirms `SETZE`. A filter engine that cannot be opened or does not
    /// run, a half pair, a failed read back, a helper without answer or with another word: each is a refusal, the helper is
    /// asked only after the block stands, and the project never enters the table.
    fn projekt_neu(&self, ordner: &Ordner, aufrufer: &Aufrufer) -> Result<Antwort, Code> {
        let sid = self
            .system
            .projekt_sid(&aufrufer.sid, ordner)
            .ok_or_else(|| intern(Quelle::ProjektSid))?;
        let schluessel = (aufrufer.sid.clone(), ordner.clone());
        let _projekte = self.projektsperre();
        {
            let st = self.stand()?;
            // K2: a project the person has already is no new one; a new one only below the limit of the person
            if !st.projekte.contains_key(&schluessel)
                && projekte_der_person(&st.projekte, &aufrufer.sid) >= PROJEKTE_JE_PERSON
            {
                return Err(Code::Grenze);
            }
        }
        self.engine(|| self.system.sperre(&sid))?;
        let antwort = self
            .system
            .helfer(&helfer::zeile(helfer::Befehl::Setze, &sid));
        helfer::gesetzt(antwort.as_deref()).map_err(|code| {
            if code == Code::Intern {
                intern(Quelle::Helfer)
            } else {
                code
            }
        })?;
        self.stand()?.projekte.insert(schluessel, sid.clone());
        Ok(Antwort::Projekt { sid })
    }

    /// `projekt_loeschen` (finding K2, point 6 of the addendum): only the project of the caller under its own user SID, found by
    /// the raw folder key; the SID is formed anew, so a project from the time before a restart of the service goes as well, and a
    /// key of another person reaches only the SID of that key under the caller. Stage 14 while a run of this person in this
    /// folder is `offen`. Order: the rest of the permissions, the helper with `ENTFERNE`, the list read by the service itself
    /// (security bearing: the answer of the helper alone is never trusted), then both blocks in one transaction. A step that
    /// fails leaves the project in the table: stage 17 when the exception stays, `dienst.intern` for the engine; the block
    /// stands in both. Repeatable: a SID without exception and block is success.
    fn projekt_loeschen(&self, ordner: &Ordner, aufrufer: &Aufrufer) -> Result<Antwort, Code> {
        let sid = self
            .system
            .projekt_sid(&aufrufer.sid, ordner)
            .ok_or_else(|| intern(Quelle::ProjektSid))?;
        let schluessel = (aufrufer.sid.clone(), ordner.clone());
        let _projekte = self.projektsperre();
        // the project leaves the table at once, so no run of it starts meanwhile; it comes back on a failure
        let (alt, reste) = {
            let mut st = self.stand()?;
            if st.tabelle.lauf_lebt(&aufrufer.sid, ordner) {
                return Err(Code::LaufLebt);
            }
            let alt = st.projekte.remove(&schluessel);
            let (meine, andere): (Vec<_>, Vec<_>) = std::mem::take(&mut st.reste)
                .into_iter()
                .partition(|(k, _)| *k == schluessel);
            st.reste = andere;
            let reste: Vec<wfp::Kennung> = meine.into_iter().flat_map(|(_, k)| k).collect();
            (alt, reste)
        };
        if !reste.is_empty()
            && let Err(code) = self.engine(|| self.system.erlaubnis_weg(&reste))
        {
            self.zuruecklegen(schluessel, alt, reste);
            return Err(code);
        }
        let antwort = self
            .system
            .helfer(&helfer::zeile(helfer::Befehl::Entferne, &sid));
        // review H-5: the service reads the list itself; this read is security bearing and must not go
        let liste = self.system.ausnahmen();
        let ende = helfer::entfernt(antwort.as_deref(), liste.as_deref(), &sid)
            .and_then(|()| self.engine(|| self.system.sperre_weg(&sid)));
        if let Err(code) = ende {
            self.zuruecklegen(schluessel, alt, Vec::new());
            return Err(code);
        }
        Ok(Antwort::Ok)
    }

    /// A failed `projekt_loeschen` puts the project back into the table, with the rest of its permissions. A poisoned lock
    /// cannot, and never grants (U1).
    fn zuruecklegen(
        &self,
        schluessel: (String, Ordner),
        alt: Option<String>,
        reste: Vec<wfp::Kennung>,
    ) {
        let Ok(mut st) = self.stand() else {
            return;
        };
        if !reste.is_empty() {
            st.reste.push((schluessel.clone(), reste));
        }
        if let Some(sid) = alt {
            st.projekte.insert(schluessel, sid);
        }
    }

    /// The check at the start of the service (point 17 of the addendum, O-2): before the first `lauf_start` is answered, every
    /// project in the table whose SID stands in the list of the loopback exceptions gets its block, laid as by `projekt_neu`
    /// (idempotent: a block that stands is left). Green once, it never runs again; red, `lauf_start` answers `dienst.intern`,
    /// and the next one checks again (fail closed). It removes nothing.
    fn start_pruefen(&self) -> Result<(), Code> {
        if self.stand()?.start_gruen {
            return Ok(());
        }
        let _projekte = self.projektsperre();
        let sids: Vec<String> = self.stand()?.projekte.values().cloned().collect();
        let liste = self.system.ausnahmen().ok_or(Code::Intern)?;
        for sid in sids.iter().filter(|s| liste.contains(s)) {
            self.engine(|| self.system.sperre(sid))?;
        }
        self.stand()?.start_gruen = true;
        Ok(())
    }

    /// Takes the permissions `erlaubnis` of an ended run out of the engine (point 5 of the addendum). A failed delete does not
    /// stop the end of the run; its keys stay as a rest for `projekt_loeschen`, and the end of the process takes them. With an
    /// `anlass` (the end by `lauf_ende` or by the emptying of the job) a failed delete also writes the one line of event 130
    /// (point 22): the delete runs in one transaction, so every permission of the run still stands. The line comes at most once
    /// per run, since the permissions of a run leave the state once.
    fn erlaubnis_weg(&self, erlaubnis: Option<Erlaubnis>, anlass: Option<Anlass>) {
        let Some(e) = erlaubnis else {
            return;
        };
        let Err(fehler) = self.engine_fehler(|| self.system.erlaubnis_weg(&e.schluessel)) else {
            return;
        };
        if let Some(zeile) =
            anlass.and_then(|a| ereignis::erlaubnis_bleibt(a, e.schluessel.len(), fehler.code))
        {
            self.system.ereignis(&zeile);
        }
        if let Ok(mut st) = self.stand() {
            st.reste.push(((e.lauf.nutzer, e.ordner), e.schluessel));
        }
    }

    fn lauf_start(
        &self,
        ordner: &Ordner,
        sitzung: &Sitzung,
        pid: u32,
        ports: &[u16],
        aufrufer: &Aufrufer,
    ) -> Result<Antwort, Code> {
        let schluessel = schluessel(aufrufer, sitzung);
        let (projekt, jobs) = {
            let st = self.stand()?;
            let projekt = st
                .projekte
                .get(&(aufrufer.sid.clone(), ordner.clone()))
                .cloned()
                .ok_or(Code::ProjektUnbekannt)?;
            if st.tabelle.besteht(&schluessel) {
                return Err(Code::SitzungBesteht);
            }
            // W6: an entry lives until `lauf_ende` or the end of its caller; a person holds a limited number of them
            if st.tabelle.person_voll(&aufrufer.sid) {
                return Err(Code::Grenze);
            }
            (projekt, st.tabelle.offene_jobs())
        };
        // point 17 of the addendum: no run before the check at the start of the service was green once
        self.start_pruefen()?;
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
        let faehigkeiten = [
            FAEHIGKEIT.to_owned(),
            lauf_faehigkeit(&aufrufer.sid, sitzung),
        ]
        .iter()
        .map(|n| self.system.faehigkeit_sid(n))
        .collect::<Option<Vec<String>>>()
        .ok_or(Code::Intern)?;
        if !aufrufer_passt(a_eintrag, &a_daten)
            || !agent_passt(
                agent,
                &g_daten,
                &g_token,
                aufrufer,
                a_eintrag,
                &projekt,
                &faehigkeiten,
            )
            // the agent never ran code in user mode: its loader never ran (decision of the orchestrator, 01.12.2026)
            || self.system.lader_leer(pid, agent.start) != Some(true)
        {
            return Err(falsch);
        }
        // stage 12 freshness (decision of the orchestrator, 02.12.2026, G5 OPEN 2): all six I/O counters of the agent are 0; a query that
        // fails is fail closed. On a rejection the measured values go to the protocol line.
        let kennzahlen = self.system.kennzahlen(&g_griff);
        if !agent_frisch(&kennzahlen) {
            self.system.protokoll_stufe12(
                &kennzahlen,
                agent.faden_start.saturating_sub(agent.start),
                agent.wechsel,
            );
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
        let id = self.reservieren(aufrufer, ordner, ports)?;
        // point 4 of the addendum: the permissions of the run, without the lock; nothing of a failed transaction stands
        let erlaubnis = Erlaubnis {
            lauf: schluessel,
            ordner: ordner.clone(),
            schluessel: self.engine(|| self.system.erlaubnis(&projekt, ports))?,
        };
        let job = self.eintragen(erlaubnis, g_griff, id, ports, (pid, agent.start))?;
        // the watch of the caller starts after the entry (finding W-1): a caller that ended before it ends the run at once
        if !self.system.wachen(&job, a_griff, id) {
            self.aufrufer_beendet(id);
        }
        Ok(Antwort::Ok)
    }

    /// The id of a new run of `lauf_start`, under the lock: the project still stands (a project deleted meanwhile starts no run),
    /// and no port is allowed for another run (stage 13, checked again when the run is entered).
    fn reservieren(
        &self,
        aufrufer: &Aufrufer,
        ordner: &Ordner,
        ports: &[u16],
    ) -> Result<u64, Code> {
        let mut st = self.stand()?;
        if !st
            .projekte
            .contains_key(&(aufrufer.sid.clone(), ordner.clone()))
        {
            return Err(Code::ProjektUnbekannt);
        }
        if ports.iter().any(|p| st.tabelle.port_vergeben(*p)) {
            return Err(Code::PortFremd);
        }
        let id = st.naechste;
        st.naechste += 1;
        Ok(id)
    }

    /// The end of `lauf_start` after the permissions stand: the job of the run `id` with the agent, then the entry in the table
    /// together with the permissions. A job that cannot be made, or a session or a port taken meanwhile, takes the permissions
    /// again; the job then ends with the agent.
    fn eintragen(
        &self,
        erlaubnis: Erlaubnis,
        agent: S::Griff,
        id: u64,
        ports: &[u16],
        prozess: (u32, u64),
    ) -> Result<Arc<S::Job>, Code> {
        let Some(job) = self.system.job(agent, id) else {
            self.erlaubnis_weg(Some(erlaubnis), None);
            return Err(Code::Intern);
        };
        let job = Arc::new(job);
        let eingetragen = self.stand().and_then(|mut st| {
            st.tabelle.eintragen(
                erlaubnis.lauf.clone(),
                erlaubnis.ordner.clone(),
                ports.to_vec(),
                id,
                prozess,
                Arc::clone(&job),
            )?;
            Ok(st)
        });
        match eingetragen {
            Ok(mut st) => {
                st.erlaubnisse.insert(id, erlaubnis);
                Ok(job)
            }
            Err(code) => {
                self.erlaubnis_weg(Some(erlaubnis), None);
                Err(code)
            }
        }
    }

    fn lauf_zustand(&self, sitzung: &Sitzung, aufrufer: &Aufrufer) -> Result<Antwort, Code> {
        // the switch of the test build: a panic under the lock (decision of the orchestrator, 02.12.2026)
        #[cfg(feature = "vergiftung_test")]
        if vergiftungssitzung(sitzung) {
            let _st = self.stand()?;
            panic!("vergiftung_test: Panik unter dem Lock");
        }
        let schluessel = schluessel(aufrufer, sitzung);
        let beginn = self.system.jetzt();
        let mut gewartet = Duration::ZERO;
        loop {
            let faellig = self.stand()?.tabelle.zu_bestaetigen(&schluessel);
            if let Some((id, job)) = faellig {
                self.bestaetigen(id, &job);
            }
            let zustand = self.stand()?.tabelle.zustand(&schluessel)?;
            if zustand != Zustand::Offen
                || gewartet >= ZUSTAND_WARTEN
                || self.system.jetzt().saturating_duration_since(beginn) >= ZUSTAND_WARTEN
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
                // a count above 0 leaves the run `offen`; it is counted again at the next request. A poisoned lock cannot
                // clean up here, but it never grants (U1, fail closed): the next request of this run ends as `dienst.intern`.
                let erlaubnis = self.stand().ok().and_then(|mut st| {
                    // the job emptied: its permissions go (point 5 of the addendum)
                    if st.tabelle.geleert(id, n) {
                        st.erlaubnisse.remove(&id)
                    } else {
                        None
                    }
                });
                self.erlaubnis_weg(erlaubnis, Some(Anlass::JobLeer));
            }
            None => self.schliessen(id),
        }
    }

    /// The service ends the run `id` itself (fail closed): `offen` becomes `geschlossen`, and every process of its job ends.
    fn schliessen(&self, id: u64) {
        let (job, erlaubnis) = {
            // a poisoned lock stops the cleanup, never a grant (U1, fail closed)
            let Ok(mut st) = self.stand() else {
                return;
            };
            let job = st.tabelle.job_offen(id);
            st.tabelle.geschlossen(id);
            (job, st.erlaubnisse.remove(&id))
        };
        if let Some(job) = job {
            self.system.beenden(&job);
        }
        // point 22 of the addendum names no `anlass` for this end, so a failed delete writes no line of event 130
        self.erlaubnis_weg(erlaubnis, None);
    }

    fn lauf_ende(&self, sitzung: &Sitzung, aufrufer: &Aufrufer) -> Result<Antwort, Code> {
        let schluessel = schluessel(aufrufer, sitzung);
        let (job, erlaubnis) = {
            let mut st = self.stand()?;
            let (_, job) = st.tabelle.beenden(&schluessel)?;
            // the permissions of this run only: a session has at most one entry with permissions at a time
            let id = st
                .erlaubnisse
                .iter()
                .find(|(_, e)| e.lauf == schluessel)
                .map(|(id, _)| *id);
            (job, id.and_then(|id| st.erlaubnisse.remove(&id)))
        };
        // outside the lock: every process of the job ends, and the job closes when its last clone goes; then its permissions go
        self.system.beenden(&job);
        self.erlaubnis_weg(erlaubnis, Some(Anlass::LaufEnde));
        Ok(Antwort::Ok)
    }

    /// `peer` (stage 15, Nachtrag 01.12.2026, way (C) for the children, decision of the orchestrator, 01.12.2026): only reading,
    /// and the lock of the state only to copy the open runs, never during a call of the system (risk R-P1). With `tcp`, `lokal` is
    /// the port of the caller and `fern` the port of the other side: the peer owns the connection from `fern` to `lokal`. The
    /// tables are read once before and once after the process is opened, with the same one owner (against a pid freed and given
    /// anew in between). The peer is opened with [`RECHTE_PEER`], still runs, started not before the agent of its run, and lies in
    /// the job of exactly one open run of any person, which is a run of the person of the caller. Person and `AppContainer` SID
    /// come from that run. The token is read only for the agent of the run itself (its pid and start time): it must carry the
    /// `AppContainer` SID of the project and the user SID of the caller. A child or grandchild of the agent is a process of the
    /// run by its job alone, since nobody but the service assigns a process to it and no process leaves it (conditions (a) and
    /// (b) of way (C)). Anything else is `dienst.peer_unbekannt`.
    fn peer(&self, frage: Peer, aufrufer: &Aufrufer) -> Result<Antwort, Code> {
        let unbekannt = Code::PeerUnbekannt;
        let besitzer = |lokal: u16, fern: u16| -> Result<Option<u32>, Code> {
            let b = self.system.verbindung(fern, lokal).ok_or(Code::Intern)?;
            Ok(einziger(&b))
        };
        let pid = match frage {
            Peer::Tcp { lokal, fern } => besitzer(lokal, fern)?.ok_or(unbekannt)?,
            Peer::Pid(pid) => pid,
        };
        let (griff, daten) = self.system.oeffnen(pid, RECHTE_PEER).ok_or(unbekannt)?;
        if let Peer::Tcp { lokal, fern } = frage {
            // the second table, with the process held: it must still own the connection
            if besitzer(lokal, fern)? != Some(pid) {
                return Err(unbekannt);
            }
        }
        if !daten.lebt {
            return Err(unbekannt);
        }
        // the copy of the open runs of every person; the lock goes before the system is asked
        let laeufe: Vec<_> = {
            let st = self.stand()?;
            st.tabelle
                .offene_laeufe()
                .into_iter()
                .map(|l| {
                    let sid = st
                        .projekte
                        .get(&(l.nutzer.clone(), l.ordner.clone()))
                        .cloned();
                    (l, sid)
                })
                .collect()
        };
        let mut treffer = None;
        for (lauf, sid) in laeufe {
            if self.system.im_job(&griff, &lauf.job).ok_or(Code::Intern)? {
                // condition (d): a pid in the jobs of two runs must not be, and is no peer
                if treffer.is_some() {
                    return Err(unbekannt);
                }
                treffer = Some((lauf, sid));
            }
        }
        let (lauf, sid) = treffer.ok_or(unbekannt)?;
        let sid = sid.ok_or(unbekannt)?;
        if lauf.nutzer != aufrufer.sid || daten.start < lauf.start {
            return Err(unbekannt);
        }
        if pid == lauf.agent && daten.start == lauf.start {
            let token = self.system.token(&griff).ok_or(unbekannt)?;
            if token.appcontainer.as_deref() != Some(sid.as_str()) || token.nutzer != aufrufer.sid {
                return Err(unbekannt);
            }
        }
        Ok(Antwort::Peer {
            pid,
            start: daten.start,
            sid,
            sitzung: lauf.sitzung.as_str().to_owned(),
        })
    }

    /// The completion port of the job of the run `id` reported that it has no active process (`JOB_OBJECT_MSG_ACTIVE_PROCESS_ZERO`).
    pub fn null_gemeldet(&self, id: u64) {
        // a poisoned lock stops the cleanup, never a grant (U1, fail closed)
        let Ok(mut st) = self.stand() else {
            return;
        };
        let job = st.tabelle.null_gemeldet(id);
        drop(st);
        if let Some(job) = job {
            self.bestaetigen(id, &job);
        }
    }

    /// The caller of `lauf_start` of the run `id` ended: the service ends the run (the job closes, its processes end, the
    /// permissions go), whatever its checks said (decision of the orchestrator, 30.11.2026), and removes its entry in any
    /// state, since nobody asks for it any more (finding W6, decision of the orchestrator, 01.12.2026).
    pub fn aufrufer_beendet(&self, id: u64) {
        // a poisoned lock stops the cleanup, never a grant (U1, fail closed)
        let Ok(mut st) = self.stand() else {
            return;
        };
        let weg = st.tabelle.aufrufer_weg(id);
        let erlaubnis = st.erlaubnisse.remove(&id);
        drop(st);
        if let Some((Zustand::Offen, job)) = weg {
            // outside the lock: every process of the job ends, and the job closes with its last clone
            self.system.beenden(&job);
        }
        // point 22 of the addendum names no `anlass` for this end, so a failed delete writes no line of event 130
        self.erlaubnis_weg(erlaubnis, None);
    }
}

impl<S: System> Bediener for Kern<S> {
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
            Anfrage::ProjektLoeschen { ordner } => self.projekt_loeschen(ordner, aufrufer),
            Anfrage::Peer(frage) => self.peer(*frage, aufrufer),
        };
        aus.unwrap_or_else(Antwort::Fehler)
    }

    /// [`Bediener::antworten`] with the source of a `dienst.intern` ([`QUELLE`]): emptied before the request and taken after it.
    /// The line names it only for `dienst.intern` ([`ereignis::zeile_mit`]).
    fn antworten_mit_quelle(
        &self,
        anfrage: &Anfrage,
        aufrufer: &Aufrufer,
    ) -> (Antwort, Option<Quelle>) {
        QUELLE.with(|q| q.set(None));
        let antwort = self.antworten(anfrage, aufrufer);
        (antwort, QUELLE.with(Cell::take))
    }

    /// After a caught panic: a poisoned lock ends the service at once ([`System::vergiftet`]), not only at its next reader.
    fn nach_panik(&self) {
        if self.vergiftet() {
            self.system.vergiftet();
        }
    }
}

#[cfg(test)]
mod vergiftung {
    //! U1 (decision of the orchestrator, 02.12.2026): a panic in `antworten` poisons the lock of the state. The connection
    //! thread of the frame catches it ([`dienstrahmen`]); the service runs on. This test shows that every later decision that
    //! reads the state is then `dienst.intern` (fail closed), never a grant.
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    /// A system part that is never asked: every grant path reaches the poisoned lock before it calls the system. `projekt_sid`
    /// alone answers, so that `projekt_neu` also reaches the lock. It counts the calls of [`System::vergiftet`], which under
    /// Windows end the process.
    #[derive(Default)]
    struct NieGefragt {
        vergiftet: AtomicUsize,
    }

    impl System for NieGefragt {
        type Griff = ();
        type Job = ();
        fn projekt_sid(&self, _nutzer: &str, _ordner: &Ordner) -> Option<String> {
            Some("S-1-15-2-1".to_owned())
        }
        fn liste(&self) -> Option<Vec<Eintrag>> {
            unreachable!("the poisoned lock is reached first")
        }
        fn oeffnen(&self, _pid: u32, _rechte: u32) -> Option<(Self::Griff, Prozessdaten)> {
            unreachable!()
        }
        fn token(&self, _griff: &Self::Griff) -> Option<Token> {
            unreachable!()
        }
        fn lader_leer(&self, _pid: u32, _start: u64) -> Option<bool> {
            unreachable!()
        }
        fn kennzahlen(&self, _griff: &Self::Griff) -> Kennzahlen {
            unreachable!()
        }
        fn protokoll_stufe12(&self, _kennzahlen: &Kennzahlen, _abstand: u64, _wechsel: u32) {
            unreachable!()
        }
        fn ereignis(&self, _ereignis: &ereignis::Ereignis) {
            unreachable!()
        }
        fn faehigkeit_sid(&self, _name: &str) -> Option<String> {
            unreachable!()
        }
        fn hoerer(&self, _port: u16) -> Option<Hoerer> {
            unreachable!()
        }
        fn job_pids(&self, _job: &Self::Job) -> Option<Vec<u32>> {
            unreachable!()
        }
        fn verbindung(&self, _quelle: u16, _ziel: u16) -> Option<Vec<u32>> {
            unreachable!()
        }
        fn im_job(&self, _griff: &Self::Griff, _job: &Self::Job) -> Option<bool> {
            unreachable!()
        }
        fn job(&self, _agent: Self::Griff, _id: u64) -> Option<Self::Job> {
            unreachable!()
        }
        fn wachen(&self, _job: &Self::Job, _aufrufer: Self::Griff, _id: u64) -> bool {
            unreachable!()
        }
        fn aktive(&self, _job: &Self::Job) -> Option<u32> {
            unreachable!()
        }
        fn beenden(&self, _job: &Self::Job) {
            unreachable!()
        }
        fn schlafen(&self, _dauer: Duration) -> bool {
            unreachable!()
        }
        fn jetzt(&self) -> Instant {
            // `lauf_zustand` reads the clock before the lock; the clock is no question to the system
            Instant::now()
        }
        fn vergiftet(&self) {
            self.vergiftet.fetch_add(1, Ordering::SeqCst);
        }
        fn sperre(&self, _sid: &str) -> Result<(), wfp::Fehler> {
            unreachable!()
        }
        fn sperre_weg(&self, _sid: &str) -> Result<(), wfp::Fehler> {
            unreachable!()
        }
        fn erlaubnis(&self, _sid: &str, _ports: &[u16]) -> Result<Vec<wfp::Kennung>, wfp::Fehler> {
            unreachable!()
        }
        fn erlaubnis_weg(&self, _schluessel: &[wfp::Kennung]) -> Result<(), wfp::Fehler> {
            unreachable!()
        }
        fn helfer(&self, _zeile: &str) -> Option<Vec<u8>> {
            unreachable!()
        }
        fn ausnahmen(&self) -> Option<Vec<String>> {
            unreachable!()
        }
    }

    fn wer() -> Aufrufer {
        Aufrufer {
            sid: "S-1-5-21-1-2-3-1001".to_owned(),
            pid: 100,
        }
    }

    std::thread_local! {
        /// Whether a panic of this thread stays without its message ([`still`]).
        static STILL: Cell<bool> = const { Cell::new(false) };
    }

    /// Ends the silence of this thread when [`still`] returns or unwinds.
    struct Laut;

    impl Drop for Laut {
        fn drop(&mut self) {
            STILL.with(|s| s.set(false));
        }
    }

    /// Runs `f` so that a panic of this thread prints no message (the panics these tests make on purpose). The panic hook is the
    /// whole process's: a hook swapped for a silent one while other tests run would swallow their messages, and two swaps at
    /// once left the silent hook standing for the rest of the run. So a filter is put in front of the hook once, and it hands
    /// every panic of another thread on to that hook.
    fn still<R>(f: impl FnOnce() -> R) -> R {
        static FILTER: std::sync::Once = std::sync::Once::new();
        FILTER.call_once(|| {
            let vorher = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |info| {
                if !STILL.with(Cell::get) {
                    vorher(info);
                }
            }));
        });
        STILL.with(|s| s.set(true));
        let _laut = Laut;
        f()
    }

    /// Poisons the lock of `k` the way a panic in `antworten` would: a thread panics while it holds the guard (no panic message
    /// on stderr while we do it on purpose).
    fn vergiften(k: &Kern<NieGefragt>) {
        std::thread::scope(|s| {
            let _ = s
                .spawn(|| {
                    still(|| {
                        let _g = k.stand.lock().expect("lock");
                        panic!("test poison");
                    })
                })
                .join();
        });
        assert!(k.stand.is_poisoned(), "the lock is poisoned");
    }

    /// The test program run by [`die_stille_gilt_nur_dem_eigenen_faden`] alone in a child: a panic of another thread during
    /// [`still`] keeps its message, the own one has none. Outside that child it does nothing.
    #[test]
    fn stille_zeuge() {
        if !crate::allein::im_kind(STILLE_ZEUGE) {
            return;
        }
        still(|| {
            let fremd = std::thread::spawn(|| panic!("a foreign panic keeps its message")).join();
            assert!(fremd.is_err());
            let eigen = std::panic::catch_unwind(|| panic!("the own panic is silent"));
            assert!(eigen.is_err());
        });
    }

    const STILLE_ZEUGE: &str = "kern::vergiftung::stille_zeuge";

    /// The silence of [`still`] holds for its own thread alone: a test that runs beside it keeps the message of its panic.
    #[test]
    fn die_stille_gilt_nur_dem_eigenen_faden() {
        let aus = crate::allein::kind(STILLE_ZEUGE);
        let fehler = String::from_utf8_lossy(&aus.stderr);
        assert!(aus.status.success(), "{fehler}");
        assert!(
            fehler.contains("a foreign panic keeps its message"),
            "{fehler}"
        );
        assert!(!fehler.contains("the own panic is silent"), "{fehler}");
    }

    #[test]
    fn vergifteter_mutex_fuehrt_zu_intern_nie_zu_zulassen() {
        // without the panic the lock is whole and a dummy call reaches the system part
        let k = Kern::neu(NieGefragt::default());
        assert!(!k.stand.is_poisoned());
        assert!(!k.vergiftet());

        // a panic under the lock poisons it
        vergiften(&k);

        let sitzung = Sitzung::aus_text("s1").expect("session");
        let ordner = Ordner::aus_text(&"a".repeat(64)).expect("folder");
        let a = wer();

        // every grant path ends as `dienst.intern`, and none asks the system part (no `unreachable!`)
        assert!(matches!(k.projekt_neu(&ordner, &a), Err(Code::Intern)));
        assert!(matches!(
            k.lauf_start(&ordner, &sitzung, 4242, &[41000], &a),
            Err(Code::Intern)
        ));
        assert!(matches!(k.lauf_zustand(&sitzung, &a), Err(Code::Intern)));
        assert!(matches!(k.lauf_ende(&sitzung, &a), Err(Code::Intern)));
        assert!(matches!(k.projekt_loeschen(&ordner, &a), Err(Code::Intern)));

        // the public entry point maps it to the answer `dienst.intern`
        let antwort = k.antworten(&Anfrage::LaufZustand { sitzung }, &a);
        assert!(
            matches!(antwort, Antwort::Fehler(Code::Intern)),
            "{antwort:?}"
        );
        // each of the six readers of the poisoned lock asked the system part to end the service (decision of the
        // orchestrator, 02.12.2026); under Windows the first of them ends the process
        assert_eq!(k.system().vergiftet.load(Ordering::SeqCst), 6);
    }

    /// Finding W16 (09.12.2026), source `stand`: a request that meets the poisoned lock names it as the source of its
    /// `dienst.intern`, also when the core reached it after other steps (`projekt_neu` forms the SID first).
    #[test]
    fn intern_aus_dem_vergifteten_lock_nennt_die_quelle() {
        let k = Kern::neu(NieGefragt::default());
        vergiften(&k);
        let a = wer();
        let ordner = Ordner::aus_text(&"a".repeat(64)).expect("folder");
        let sitzung = Sitzung::aus_text("s1").expect("session");
        for anfrage in [
            Anfrage::ProjektNeu { ordner },
            Anfrage::LaufZustand { sitzung },
        ] {
            assert_eq!(
                k.antworten_mit_quelle(&anfrage, &a),
                (Antwort::Fehler(Code::Intern), Some(Quelle::Stand)),
                "{anfrage:?}"
            );
        }
    }

    /// After a caught panic (`nach_panik` of the frame): a whole lock leaves the service running, a poisoned one ends it at
    /// once (decision of the orchestrator, 02.12.2026).
    #[test]
    fn nach_panik_endet_nur_bei_vergiftetem_lock() {
        let k = Kern::neu(NieGefragt::default());
        k.nach_panik();
        assert_eq!(k.system().vergiftet.load(Ordering::SeqCst), 0, "whole lock");
        vergiften(&k);
        assert!(k.vergiftet());
        k.nach_panik();
        assert_eq!(
            k.system().vergiftet.load(Ordering::SeqCst),
            1,
            "poisoned lock"
        );
    }

    /// Only the session `vergiftung-test` is the session of the switch.
    #[test]
    fn nur_die_testsitzung_ist_der_schalter() {
        let ja = Sitzung::aus_text(VERGIFTUNG_SITZUNG).expect("session");
        assert!(vergiftungssitzung(&ja));
        for andere in ["s1", "vergiftung", "vergiftung-test-2", "vg-1"] {
            let n = Sitzung::aus_text(andere).expect("session");
            assert!(!vergiftungssitzung(&n), "{andere}");
        }
    }

    /// The switch of the test build is not in the delivered build: `lauf_zustand` of the session `vergiftung-test` is an ordinary
    /// request there (no run: `dienst.lauf_unbekannt` or another code, never a panic), and the lock stays whole.
    #[cfg(not(feature = "vergiftung_test"))]
    #[test]
    fn ohne_merkmal_vergiftet_die_testsitzung_nichts() {
        let k = Kern::neu(NieGefragt::default());
        let sitzung = Sitzung::aus_text("vergiftung-test").expect("session");
        let antwort = k.antworten(&Anfrage::LaufZustand { sitzung }, &wer());
        assert!(matches!(antwort, Antwort::Fehler(_)), "{antwort:?}");
        assert!(!k.vergiftet(), "the lock stays whole");
        assert_eq!(k.system().vergiftet.load(Ordering::SeqCst), 0);
    }

    /// The switch of the test build: `lauf_zustand` of the session `vergiftung-test` panics under the lock and poisons it; the
    /// next reader asks the system part to end the service.
    #[cfg(feature = "vergiftung_test")]
    #[test]
    fn mit_merkmal_vergiftet_die_testsitzung_den_lock() {
        let k = Kern::neu(NieGefragt::default());
        let sitzung = Sitzung::aus_text(VERGIFTUNG_SITZUNG).expect("session");
        let aus = still(|| {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                k.antworten(&Anfrage::LaufZustand { sitzung }, &wer())
            }))
        });
        assert!(aus.is_err(), "the switch panics");
        assert!(k.vergiftet(), "the lock is poisoned");
        k.nach_panik();
        assert_eq!(k.system().vergiftet.load(Ordering::SeqCst), 1);
    }

    /// The cleanup callbacks reach the poisoned lock and return without a grant and without a touch of the system part.
    #[test]
    fn vergifteter_mutex_haelt_die_aufraeumer_an() {
        let k = Kern::neu(NieGefragt::default());
        vergiften(&k);
        // neither of them panics or calls `beenden` (would be `unreachable!`)
        k.null_gemeldet(1);
        k.aufrufer_beendet(1);
    }
}

#[cfg(test)]
mod frisch_tests {
    use super::{Kennzahlen, agent_frisch, stufe12_zeile};

    fn k(io: [u64; 6]) -> Kennzahlen {
        Kennzahlen {
            io: Some(io),
            zyklen: Some(85_000),
        }
    }

    #[test]
    fn die_protokollzeile_traegt_nur_code_und_zahlen() {
        let z = stufe12_zeile(
            &Kennzahlen {
                io: Some([15, 0, 3, 4096, 0, 120]),
                zyklen: Some(8_500_000),
            },
            50_000,
            7,
        );
        assert_eq!(
            z,
            "stufe12 abgewiesen io=15,0,3,4096,0,120 zyklen=8500000 abstand=50000 wechsel=7"
        );
        // only the code word and digits, no path, no name, no other letters of a name
        let rest: String = z.chars().filter(|c| !c.is_ascii_digit()).collect();
        assert_eq!(rest, "stufe abgewiesen io=,,,,, zyklen= abstand= wechsel=");
        assert!(!z.contains('\\') && !z.contains('/') && !z.contains("C:") && !z.contains("S-1-"));
        // a value whose query failed is left out
        assert_eq!(
            stufe12_zeile(&Kennzahlen::default(), 3, 1),
            "stufe12 abgewiesen abstand=3 wechsel=1"
        );
    }

    #[test]
    fn frisch_akzeptiert_den_echten_start() {
        // all six counters 0: fresh, whatever the cycles
        assert!(agent_frisch(&k([0; 6])));
        assert!(agent_frisch(&Kennzahlen {
            io: Some([0; 6]),
            zyklen: Some(5_100_000),
        }));
        assert!(agent_frisch(&Kennzahlen {
            io: Some([0; 6]),
            zyklen: None,
        }));
    }

    #[test]
    fn frisch_weist_jeden_zaehler_ueber_null_ab() {
        // each of the six counters alone at 1: not fresh
        for i in 0..6 {
            let mut io = [0; 6];
            io[i] = 1;
            assert!(!agent_frisch(&k(io)), "counter {i}");
        }
        // a forger that ran the loader (measured minimum 12 operations)
        assert!(!agent_frisch(&k([12, 0, 3, 40_960, 0, 200])));
    }

    #[test]
    fn frisch_ist_fail_closed() {
        // the counter query failed: never fresh
        assert!(!agent_frisch(&Kennzahlen {
            io: None,
            zyklen: Some(0),
        }));
        assert!(!agent_frisch(&Kennzahlen::default()));
    }
}
