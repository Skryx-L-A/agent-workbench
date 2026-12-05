//! The server over the pipe under Windows (section 2.2; plan "Halter unter Windows", step H-W4): the role from the SID of the
//! caller, the limit of connections per SID of a person and of connections without a role (stage 2a), the threads that accept,
//! and the stop through a signal.
//!
//! Everything here runs against two seams, so that it is tested on every system: [`Annehmer`] gives the accepted connections
//! (under Windows `peerkanal::Server` in `main.rs`, in the tests a channel of sockets that behave like a pipe), and
//! [`Haltesignal`] says when to stop (today a flag that nothing sets in the delivered build; the frame of the service, plan step
//! H-W2, sets it on Stop and Shutdown).

use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::antwort;
use crate::code::Code;
use crate::dienst::Dienst;
use crate::ereignis::{self, Ereignis};
use crate::pruefung::{Aufrufer, Rolle};
use crate::strom::Strom;

/// Most open connections of one SID of a person (role `oberflaeche`; decision of the orchestrator, 01.12.2026, W4); the
/// connections without a role of the same SID count into the same places (decision of the orchestrator, 01.12.2026).
pub const JE_PERSON: usize = 16;
/// The key of the one shared place of [`Grenze`] for every connection without a measured SID. A SID is never empty.
pub const OHNE_SID: &str = "";
/// How long the stop waits for open calls before the holder ends (answer to the frame of the service, taken over in the
/// decision of the orchestrator, 01.12.2026).
pub const STOP_FRIST: Duration = Duration::from_millis(8000);
/// How often the main thread looks at the stop signal.
pub const HALT_TAKT: Duration = Duration::from_millis(100);
/// The rest of a thread after an error of the system while it waited for a client.
pub const RUHE: Duration = Duration::from_millis(50);

/// The measured caller of a connection of the pipe, as far as the holder reads it (section 2.1, table of the peer).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Gemessen {
    /// `TokenUser` of the impersonated token.
    pub sid: Option<String>,
    /// `TokenAppContainerSid`, `None` outside a container.
    pub appcontainer_sid: Option<String>,
    /// The token carries restricting SIDs.
    pub eingeschraenkt: Option<bool>,
}

/// The roles from the SID (section 2.2): the persons of `konten` and the SIDs of the services of `rollen`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidRollen {
    konten: BTreeSet<String>,
    dienste: BTreeMap<String, Rolle>,
}

impl SidRollen {
    /// The keys of `konten` and the SIDs of the services to their role (from step 2, `start_windows::Bereit::rollen`).
    #[must_use]
    pub fn neu(konten: BTreeSet<String>, dienste: BTreeMap<String, Rolle>) -> Self {
        SidRollen { konten, dienste }
    }

    /// The caller of the measurement `m` (stage 2): without SID, inside an app container or with restricting SIDs no role; the
    /// SID of the service of `hub` or `bruecke` gives that role as a deputy (section 2.1); a SID of `konten` gives `oberflaeche`;
    /// every other SID no role. The account is the SID.
    #[must_use]
    pub fn aufrufer(&self, m: &Gemessen) -> Aufrufer {
        let konto = m.sid.clone().unwrap_or_default();
        let ohne = |konto: String| Aufrufer {
            rolle: None,
            konto,
            vertreter: false,
        };
        let Some(sid) = m.sid.as_deref() else {
            return ohne(konto);
        };
        if m.appcontainer_sid.is_some() || m.eingeschraenkt != Some(false) {
            return ohne(konto);
        }
        if let Some(rolle) = self.dienste.get(sid) {
            return Aufrufer {
                rolle: Some(*rolle),
                konto,
                vertreter: true,
            };
        }
        if self.konten.contains(sid) {
            return Aufrufer {
                rolle: Some(Rolle::Oberflaeche),
                konto,
                vertreter: false,
            };
        }
        ohne(konto)
    }
}

/// The limit of open connections per key of [`platz_schluessel`] (stage 2a).
#[derive(Debug)]
pub struct Grenze {
    max: usize,
    offen: Mutex<BTreeMap<String, usize>>,
}

/// One taken place of [`Grenze`]; dropped, it is free again.
#[derive(Debug)]
pub struct Platz<'a> {
    grenze: &'a Grenze,
    sid: String,
}

impl Grenze {
    /// At most `max` open connections per SID.
    #[must_use]
    pub fn neu(max: usize) -> Self {
        Grenze {
            max,
            offen: Mutex::new(BTreeMap::new()),
        }
    }

    /// A place for one more connection of `sid`, `None` when `sid` holds `max` already.
    pub fn nehmen(&self, sid: &str) -> Option<Platz<'_>> {
        let mut o = self.offen.lock().ok()?;
        let n = o.entry(sid.to_owned()).or_insert(0);
        if *n >= self.max {
            return None;
        }
        *n += 1;
        Some(Platz {
            grenze: self,
            sid: sid.to_owned(),
        })
    }

    /// The open connections of `sid`.
    #[must_use]
    pub fn offen(&self, sid: &str) -> usize {
        self.offen
            .lock()
            .ok()
            .and_then(|o| o.get(sid).copied())
            .unwrap_or(0)
    }
}

/// The key of the place a connection of `aufrufer` takes in [`Grenze`] (stage 2a): `None` for hub and bridge (no limit); the
/// measured SID for the role `oberflaeche` and for a connection without a role; [`OHNE_SID`] for a connection without a
/// measured SID, so all of those share one place of [`JE_PERSON`].
#[must_use]
pub fn platz_schluessel(aufrufer: &Aufrufer) -> Option<&str> {
    match aufrufer.rolle {
        Some(Rolle::Hub | Rolle::Bruecke) => None,
        Some(Rolle::Oberflaeche) | None => Some(aufrufer.konto.as_str()),
    }
}

impl Drop for Platz<'_> {
    fn drop(&mut self) {
        if let Ok(mut o) = self.grenze.offen.lock()
            && let Some(n) = o.get_mut(&self.sid)
        {
            *n = n.saturating_sub(1);
            if *n == 0 {
                o.remove(&self.sid);
            }
        }
    }
}

/// One accepted connection: the measured caller and its stream, before the first line.
pub struct Angenommen<S> {
    /// The measurement.
    pub gemessen: Gemessen,
    /// The stream.
    pub strom: S,
}

/// An error of the system while a thread waited for a client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wartefehler;

/// The source of connections of the pipe.
pub trait Annehmer: Send + Sync + 'static {
    /// The stream of one connection.
    type Strom: Strom + Send + 'static;

    /// Blocks until a client connects. `Ok(None)` for a client the channel refused itself (it wrote its event), `Err` for an
    /// error of the system while waiting.
    ///
    /// # Errors
    /// [`Wartefehler`] for an error of the system; the caller rests [`RUHE`] and waits again.
    fn annehmen(&self) -> Result<Option<Angenommen<Self::Strom>>, Wartefehler>;
}

/// The signal to stop (the seam for the frame of the service).
pub trait Haltesignal: Send + Sync {
    /// `true` once the holder shall stop.
    fn gesetzt(&self) -> bool;
}

impl Haltesignal for AtomicBool {
    fn gesetzt(&self) -> bool {
        self.load(Ordering::Relaxed)
    }
}

/// The end of the holder after a caught panic in a thread of the pipe (Entscheid des Orchestrators, 03.12.2026): a holder
/// without a living thread of the pipe must not run on silently; the restart of the service shall take over. The delivered
/// build passes [`Prozessende`]; a test passes its own end, which may return.
pub trait Panikende: Send + Sync {
    /// Writes the event `e` ([`ereignis::panik`]) with the id [`ereignis::ID_PANIK`], then ends the holder. Called once per
    /// caught panic, after the line on stderr.
    fn enden(&self, e: &Ereignis);
}

/// The end of the delivered build: the event in the Application log (under Windows; elsewhere none), then
/// `std::process::exit(70)` (`dienstrahmen::PANIK`) without `SERVICE_STOPPED`, so that the service control manager counts a crash
/// and restarts the service. A failed write of the event changes nothing; the process ends all the same.
#[derive(Debug, Clone, Copy, Default)]
pub struct Prozessende;

impl Panikende for Prozessende {
    fn enden(&self, e: &Ereignis) {
        #[cfg(windows)]
        {
            let _ = dienstrahmen::sys::protokoll_ereignis_von(
                ereignis::QUELLE,
                e.typ,
                ereignis::ID_PANIK,
                &e.text,
            );
        }
        #[cfg(not(windows))]
        let _ = e;
        std::process::exit(i32::from(dienstrahmen::PANIK));
    }
}

/// The end under Linux after a caught panic in the thread of the own query (Entscheid des Orchestrators, 03.12.2026): it keeps
/// the panic and sets the stop instead of ending the process, so that the accept loop returns and the socket is removed; the
/// run then ends with [`Haltende::code`], 70 (`dienstrahmen::PANIK`) after a panic, the same code as under Windows. Under Linux
/// there is no event log; the line on stderr goes to the journal.
#[derive(Debug)]
pub struct Haltende {
    halt: Arc<AtomicBool>,
    panik: AtomicBool,
}

impl Haltende {
    /// The end that sets `halt`.
    #[must_use]
    pub fn neu(halt: Arc<AtomicBool>) -> Self {
        Haltende {
            halt,
            panik: AtomicBool::new(false),
        }
    }

    /// The exit code of the run: 70 (`dienstrahmen::PANIK`) once the end was called, else 0.
    #[must_use]
    pub fn code(&self) -> u8 {
        if self.panik.load(Ordering::SeqCst) {
            dienstrahmen::PANIK
        } else {
            0
        }
    }

    /// The main path of the run under Linux from the moment the socket exists (Entscheid des Orchestrators, 03.12.2026): runs
    /// `lauf` and returns its code. A panic in it is caught. Unless this end was called before (a thread then already wrote its
    /// own line), the line [`ereignis::PANIK_ZEILE`] goes to stderr and the end is called once; the code is then 70
    /// (`dienstrahmen::PANIK`). The standard panic hook writes its own text before that. What `lauf` owns is dropped while the
    /// panic unwinds, the guard of the socket (`start::Socketweg`) among it.
    pub fn abfangen(&self, lauf: impl FnOnce() -> u8) -> u8 {
        let Ok(code) = catch_unwind(AssertUnwindSafe(lauf)) else {
            if self.code() == 0 {
                nach_panik(ereignis::PANIK_ZEILE, self);
            }
            return dienstrahmen::PANIK;
        };
        code
    }
}

impl Panikende for Haltende {
    fn enden(&self, _e: &Ereignis) {
        // the panic first, so that whoever sees the stop also sees the panic
        self.panik.store(true, Ordering::SeqCst);
        self.halt.store(true, Ordering::SeqCst);
    }
}

/// After a caught panic: the line `z` on stderr, then the end with its event ([`ereignis::panik_von`]).
pub(crate) fn nach_panik(z: &[u8], ende: &dyn Panikende) {
    crate::dienst::journal_stderr(z);
    ende.enden(&ereignis::panik_von(z));
}

/// The thread of the own query (section 4, "Eigene Abfrage"): [`dienst::eigenabfrage_schleife`] until `halt` is set. A panic in
/// it is caught (Entscheid des Orchestrators, 03.12.2026: a holder whose query is dead must not run on silently): the line
/// [`ereignis::PANIK_ZEILE_ABFRAGE`] goes to stderr, and `ende` is called once with its event; in the delivered build it writes
/// the event and ends the process with 70. An end that returns (a test) ends the thread.
///
/// [`dienst::eigenabfrage_schleife`]: crate::dienst::eigenabfrage_schleife
pub fn eigenabfrage_faden(
    d: &dyn crate::dienst::Abfrage,
    halt: &AtomicBool,
    takt: Duration,
    ende: &dyn Panikende,
) {
    let gelaufen = catch_unwind(AssertUnwindSafe(|| {
        crate::dienst::eigenabfrage_schleife(d, halt, takt);
    }));
    if gelaufen.is_err() {
        nach_panik(ereignis::PANIK_ZEILE_ABFRAGE, ende);
    }
}

/// One open connection of [`annehmen_pipe`]: counts while it lives, also when a panic unwinds through it.
struct Offen<'a>(&'a AtomicUsize);

impl<'a> Offen<'a> {
    fn neu(n: &'a AtomicUsize) -> Self {
        n.fetch_add(1, Ordering::SeqCst);
        Offen(n)
    }
}

impl Drop for Offen<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Dienst {
    /// Serves one connection of the pipe of the measured `aufrufer`: a person (role `oberflaeche`) and a connection without a
    /// role take a place of `grenze` first (key [`platz_schluessel`]); the 17th open connection of the same SID, or the 17th
    /// without a measured SID, gets `halter.zu_viele` with `id` `null` before any line is read and is closed (stage 2a). The
    /// place is free again when the connection ends, on every way. Hub and bridge have no limit.
    pub fn pipe_verbindung<S: Strom>(&self, mut strom: S, aufrufer: &Aufrufer, grenze: &Grenze) {
        let Some(schluessel) = platz_schluessel(aufrufer) else {
            self.bedienen(strom, aufrufer);
            return;
        };
        let Some(platz) = grenze.nehmen(schluessel) else {
            let _ = strom.write_all(&antwort::zeile(&antwort::fehler(None, Code::ZuViele)));
            return;
        };
        self.bedienen(strom, aufrufer);
        drop(platz);
    }
}

/// The server over the pipe: `faeden` threads, each waits in [`Annehmer::annehmen`] and serves the connection it got; the main
/// thread looks at `halt` every [`HALT_TAKT`]. Once `halt` is set, no thread takes a new connection (one accepted afterwards is
/// closed unanswered), the open calls get up to [`STOP_FRIST`], and the function returns. A thread still waiting for a client
/// ends with the process.
///
/// A panic while a thread waits for, measures or serves a connection (in [`Annehmer::annehmen`], [`SidRollen::aufrufer`] or
/// [`Dienst::pipe_verbindung`]) is caught there: the connection no longer counts as open, the line
/// [`ereignis::PANIK_ZEILE`] goes to stderr, and `ende` is called once with the event; in the delivered build it writes the event
/// and ends the process with 70. An end that returns (a test) ends that thread.
pub fn annehmen_pipe<A: Annehmer>(
    d: &Arc<Dienst>,
    a: &Arc<A>,
    rollen: &Arc<SidRollen>,
    halt: &Arc<dyn Haltesignal>,
    ende: &Arc<dyn Panikende>,
    faeden: usize,
) {
    let offen = Arc::new(AtomicUsize::new(0));
    let grenze = Arc::new(Grenze::neu(JE_PERSON));
    for _ in 0..faeden {
        let (d, a, rollen, halt, ende, offen, grenze) = (
            Arc::clone(d),
            Arc::clone(a),
            Arc::clone(rollen),
            Arc::clone(halt),
            Arc::clone(ende),
            Arc::clone(&offen),
            Arc::clone(&grenze),
        );
        let _ = std::thread::Builder::new().spawn(move || {
            while !halt.gesetzt() {
                // one catch around the whole step: a panic in `annehmen`, in `aufrufer` or in `pipe_verbindung` gives one
                // call of the end; `Offen` gives the place back while the panic unwinds
                let schritt = catch_unwind(AssertUnwindSafe(|| match a.annehmen() {
                    Ok(Some(an)) => {
                        if halt.gesetzt() {
                            return false; // closed unanswered
                        }
                        let _offen = Offen::neu(&offen);
                        let aufrufer = rollen.aufrufer(&an.gemessen);
                        d.pipe_verbindung(an.strom, &aufrufer, &grenze);
                        true
                    }
                    Ok(None) => true,
                    Err(Wartefehler) => {
                        std::thread::sleep(RUHE);
                        true
                    }
                }));
                match schritt {
                    Ok(true) => {}
                    Ok(false) => return,
                    Err(_) => {
                        nach_panik(ereignis::PANIK_ZEILE, &*ende);
                        return;
                    }
                }
            }
        });
    }
    while !halt.gesetzt() {
        std::thread::sleep(HALT_TAKT);
    }
    let ende = Instant::now() + STOP_FRIST;
    // The time left is asked for, not two instants compared: the mutant `<` to `<=` of a comparison of `Instant::now()` with
    // `ende` cannot be told apart by any test (two readings of the clock are never equal at the nanosecond).
    while offen.load(Ordering::SeqCst) > 0
        && !ende.saturating_duration_since(Instant::now()).is_zero()
    {
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The decision of the pipe as the source of connections, without the library: `angenommen` is the answer of the wait
/// (`Err` for an error of the system, `Ok(None)` for a client the channel refused itself, `Ok(Some((gemessen, vorlaeufig)))` for
/// one the list let through), `bestaetigen` the confirmation of a connection (the hello goes back; `None` if it fails). An
/// error of the system is a [`Wartefehler`]; a refused client and a failed confirmation give `Ok(None)`, no connection; every
/// other client is handed over with its measurement and the stream of its confirmation.
///
/// The pipe itself ([`Pipe`], under Windows) only turns the answer of `peerkanal` into these arguments.
///
/// # Errors
/// [`Wartefehler`] when `angenommen` is an error.
pub fn annahme_auswerten<V, S>(
    angenommen: Result<Option<(Gemessen, V)>, ()>,
    bestaetigen: impl FnOnce(V) -> Option<S>,
) -> Result<Option<Angenommen<S>>, Wartefehler> {
    match angenommen {
        Err(()) => Err(Wartefehler),
        Ok(None) => Ok(None),
        Ok(Some((gemessen, vorlaeufig))) => {
            Ok(bestaetigen(vorlaeufig).map(|strom| Angenommen { gemessen, strom }))
        }
    }
}

/// The pipe of step 4 as the source of connections of the server (the source stands in `sys/windows.rs`).
#[cfg(windows)]
pub use crate::sys::windows::Pipe;

#[cfg(test)]
mod tests {
    use super::*;

    const SID_A: &str = "S-1-5-21-1000-1000-1000-1001";
    const SID_B: &str = "S-1-5-21-1000-1000-1000-1002";
    const HUB: &str = "S-1-5-80-1000-1000-1000-1000-1001";
    const BRUECKE: &str = "S-1-5-80-1000-1000-1000-1000-1002";

    fn rollen() -> SidRollen {
        SidRollen::neu(
            BTreeSet::from([SID_A.to_owned(), SID_B.to_owned()]),
            BTreeMap::from([
                (HUB.to_owned(), Rolle::Hub),
                (BRUECKE.to_owned(), Rolle::Bruecke),
            ]),
        )
    }

    fn gemessen(sid: Option<&str>) -> Gemessen {
        Gemessen {
            sid: sid.map(str::to_owned),
            appcontainer_sid: None,
            eingeschraenkt: Some(false),
        }
    }

    /// W1 in the build: the role follows from the SID alone; the services are deputies; an app container, restricting SIDs,
    /// a missing measurement and a SID outside the list give no role.
    #[test]
    fn rolle_aus_der_sid() {
        let rl = rollen();
        let person = rl.aufrufer(&gemessen(Some(SID_A)));
        assert_eq!(
            person,
            Aufrufer {
                rolle: Some(Rolle::Oberflaeche),
                konto: SID_A.to_owned(),
                vertreter: false
            }
        );
        let hub = rl.aufrufer(&gemessen(Some(HUB)));
        assert_eq!((hub.rolle, hub.vertreter), (Some(Rolle::Hub), true));
        let bruecke = rl.aufrufer(&gemessen(Some(BRUECKE)));
        assert_eq!(
            (bruecke.rolle, bruecke.vertreter, bruecke.konto.as_str()),
            (Some(Rolle::Bruecke), true, BRUECKE)
        );
        assert_eq!(rl.aufrufer(&gemessen(Some("S-1-5-21-1-2-3-4"))).rolle, None);
        assert_eq!(rl.aufrufer(&gemessen(None)).rolle, None);
        let mut agent = gemessen(Some(SID_A));
        agent.appcontainer_sid = Some("S-1-15-2-1".to_owned());
        assert_eq!(rl.aufrufer(&agent).rolle, None);
        let mut beschraenkt = gemessen(Some(BRUECKE));
        beschraenkt.eingeschraenkt = Some(true);
        assert_eq!(rl.aufrufer(&beschraenkt).rolle, None);
        beschraenkt.eingeschraenkt = None;
        assert_eq!(rl.aufrufer(&beschraenkt).rolle, None);
    }

    /// Stage 2a in the build: 16 places per SID, the 17th refused, a place dropped is free again, another SID counts apart.
    #[test]
    fn grenze_je_sid() {
        let g = Grenze::neu(JE_PERSON);
        let plaetze: Vec<Platz<'_>> = (0..JE_PERSON)
            .map(|_| g.nehmen(SID_A).expect("place"))
            .collect();
        assert_eq!(g.offen(SID_A), 16);
        assert!(g.nehmen(SID_A).is_none());
        let b = g.nehmen(SID_B).expect("another person");
        assert_eq!(g.offen(SID_B), 1);
        drop(b);
        assert_eq!(g.offen(SID_B), 0);
        let mut plaetze = plaetze;
        plaetze.pop();
        assert_eq!(g.offen(SID_A), 15);
        assert!(g.nehmen(SID_A).is_some());
        drop(plaetze);
        assert_eq!(g.offen(SID_A), 0);
    }

    fn ohne_rolle(sid: Option<&str>) -> Aufrufer {
        Aufrufer {
            rolle: None,
            konto: sid.unwrap_or_default().to_owned(),
            vertreter: false,
        }
    }

    /// Stage 2a for connections without a role: the key is the measured SID, the same as that of the role `oberflaeche`; without
    /// a measured SID all share [`OHNE_SID`]; hub and bridge, also as deputies, have none.
    #[test]
    fn platz_auch_ohne_rolle() {
        let rl = rollen();
        let person = rl.aufrufer(&gemessen(Some(SID_A)));
        let mut agent = gemessen(Some(SID_A));
        agent.eingeschraenkt = Some(true);
        let agent = rl.aufrufer(&agent);
        assert_eq!(agent.rolle, None);
        assert_eq!(platz_schluessel(&person), Some(SID_A));
        assert_eq!(platz_schluessel(&agent), Some(SID_A));
        let fremd = rl.aufrufer(&gemessen(Some("S-1-5-21-1-2-3-4")));
        assert_eq!(platz_schluessel(&fremd), Some("S-1-5-21-1-2-3-4"));
        let ohne = rl.aufrufer(&gemessen(None));
        assert_eq!(platz_schluessel(&ohne), Some(OHNE_SID));
        assert_eq!(platz_schluessel(&rl.aufrufer(&gemessen(Some(HUB)))), None);
        assert_eq!(
            platz_schluessel(&rl.aufrufer(&gemessen(Some(BRUECKE)))),
            None
        );
        // a process under the SID of a service with a restricted token has no role and counts under that SID
        let mut beschraenkt = gemessen(Some(HUB));
        beschraenkt.eingeschraenkt = Some(true);
        assert_eq!(platz_schluessel(&rl.aufrufer(&beschraenkt)), Some(HUB));
    }

    /// 16 without a role and the 17th of the role `oberflaeche` of the same SID: refused; 16 without a measured SID share one
    /// place; two SIDs with 16 each count apart.
    #[test]
    fn grenze_ohne_rolle() {
        let g = Grenze::neu(JE_PERSON);
        let schluessel = |a: &Aufrufer| platz_schluessel(a).expect("limited").to_owned();
        let a = ohne_rolle(Some(SID_A));
        let plaetze: Vec<Platz<'_>> = (0..JE_PERSON)
            .map(|_| g.nehmen(&schluessel(&a)).expect("place"))
            .collect();
        assert!(g.nehmen(&schluessel(&a)).is_none());
        let person = rollen().aufrufer(&gemessen(Some(SID_A)));
        assert!(g.nehmen(&schluessel(&person)).is_none());
        let b: Vec<Platz<'_>> = (0..JE_PERSON)
            .map(|_| {
                g.nehmen(&schluessel(&ohne_rolle(Some(SID_B))))
                    .expect("another SID")
            })
            .collect();
        let ohne: Vec<Platz<'_>> = (0..JE_PERSON)
            .map(|_| {
                g.nehmen(&schluessel(&ohne_rolle(None)))
                    .expect("without SID")
            })
            .collect();
        assert!(g.nehmen(&schluessel(&ohne_rolle(None))).is_none());
        assert_eq!(
            (g.offen(SID_A), g.offen(SID_B), g.offen(OHNE_SID)),
            (16, 16, 16)
        );
        drop((plaetze, b, ohne));
        assert_eq!(
            (g.offen(SID_A), g.offen(SID_B), g.offen(OHNE_SID)),
            (0, 0, 0)
        );
    }

    #[test]
    fn das_signal_ist_die_flagge() {
        let f = AtomicBool::new(false);
        assert!(!Haltesignal::gesetzt(&f));
        f.store(true, Ordering::Relaxed);
        assert!(Haltesignal::gesetzt(&f));
        f.store(false, Ordering::Relaxed);
        assert!(!Haltesignal::gesetzt(&f));
    }

    /// The choice over the answer of the pipe: an error of the system is a `Wartefehler` and confirms nothing; a refused client
    /// is no connection and confirms nothing; a failed confirmation is no connection; a confirmed one is handed over with its
    /// measurement and the stream of the confirmation.
    #[test]
    fn annahme_auswerten_je_antwort() {
        use std::cell::Cell;
        let gerufen = Cell::new(0);
        let bestaetigen = |v: u8| {
            gerufen.set(gerufen.get() + 1);
            Some(v + 1)
        };
        assert!(matches!(
            annahme_auswerten::<u8, u8>(Err(()), bestaetigen),
            Err(Wartefehler)
        ));
        assert!(matches!(
            annahme_auswerten::<u8, u8>(Ok(None), bestaetigen),
            Ok(None)
        ));
        assert_eq!(gerufen.get(), 0, "confirmed without a client");
        let an = annahme_auswerten(Ok(Some((gemessen(Some(SID_A)), 7u8))), bestaetigen)
            .expect("no error")
            .expect("a connection");
        assert_eq!(an.gemessen, gemessen(Some(SID_A)));
        assert_eq!(an.strom, 8);
        assert_eq!(gerufen.get(), 1);
        let nichts = annahme_auswerten(Ok(Some((gemessen(Some(SID_A)), 7u8))), |_| None::<u8>);
        assert!(matches!(nichts, Ok(None)));
    }
}
