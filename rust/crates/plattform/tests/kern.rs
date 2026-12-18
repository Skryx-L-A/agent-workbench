//! The cases of the form `steuer` of the stages 9 to 13 and the valid cases of `projekt_neu` and the runs, through the core of
//! the service with a dummy of the system part. Each case of `rust/spec/windows-einschluss/faelle/` that needs the service
//! gets its situation (`lage`) here as a world of processes, tokens and listeners ([`welt`], [`lage`]); the line of the case
//! goes through the stages 1 to 8 and then to the core, and the answer must be the expected one.
//!
//! Also here: the counter checks of the core, each with the weakness it shows (`regel4_ohne_job`, `breakaway_erlaubt`,
//! `leer_ohne_bestaetigung`, `aufraeumen_haengt_an_pruefung`, `rechte_mit_vm_read`).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use plattform::ereignis::{Ereignis, Quelle, Schwere};
use plattform::kern::{
    ANGEHALTEN_WARTEN, Eintrag, Hoerer, JOB_GRENZEN, JOB_VERBOTEN, Kennzahlen, Kern, Prozessdaten,
    RECHTE_AGENT, RECHTE_AUFRUFER, RECHTE_PEER, RECHTE_VERBOTEN, System, Token, ZUSTAND_WARTEN,
};
use plattform::steuerpipe::{Aufrufer, Bediener};
use plattform::wfp::{self, Engine, Filter, Gefunden, Kennung, Lebensdauer, Wert};
use plattform::{Antwort, Code, Zustand, anfrage};
use serde_json::{Value, json};
use winsys::Sid;

const ICH: &str = "S-1-5-21-1-2-3-1001";
const FREMD: &str = "S-1-5-21-1-2-3-1002";
const PROJEKT: &str = "S-1-15-2-1-2-3-4-5-6-7";
const ANDERES: &str = "S-1-15-2-9-9-9-9-9-9-9";
/// The SID of the capability `werkbankEinschluss` in the dummy, and another capability.
const FAEHIG: &str = "S-1-15-3-1024-1-2-3-4-5-6-7-8";
const FREMD_FAEHIG: &str = "S-1-15-3-1024-9-9-9-9-9-9-9-9";
/// The SID of the capability of a run in the dummy (every run the same, see [`Probe::lauf_streng`]).
const LAUF_FAEHIG: &str = "S-1-15-3-1024-5-5-5-5-5-5-5-5";
const O: &str = "3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f";

/// "Lauf starten", the caller (starter of the form `geerbt`), the agent and the forwarders.
const LAUF: u32 = 50;
const STARTER: u32 = 100;
const AGENT: u32 = 4242;
/// The model way, the caller of `peer`; it listens on its session port 41001 in its own job.
const MODELLWEG: u32 = 500;

/// What the dummy knows of an openable process: its token and its handle data.
#[derive(Clone)]
struct Bild {
    nutzer: String,
    appcontainer: Option<String>,
    start: u64,
    im_job: bool,
    /// Whether the token can be opened (the access list of the token allows the service).
    token_offen: bool,
    /// Whether the process still runs.
    lebt: bool,
    faehigkeiten: Vec<String>,
    /// The token from the second read on (`AppContainer` SID, user, readable): a token that changes after `lauf_start`.
    spaeter: Option<(Option<&'static str>, &'static str, bool)>,
}

/// `PEB.Ldr` in the dummy.
#[derive(Default, Clone, Copy)]
enum Lader {
    /// NULL: the loader never ran.
    #[default]
    Leer,
    /// Not NULL: the loader ran.
    Gelaufen,
    /// Not readable (the access list of the agent gives the service no `PROCESS_VM_READ`).
    Unlesbar,
}

/// The dummy of the system part.
// one switch per failure the dummy can play; a type of their own would say no more than the names
#[allow(clippy::struct_excessive_bools)]
#[derive(Default)]
struct Probe {
    liste: Vec<Eintrag>,
    token: BTreeMap<u32, Bild>,
    hoerer: BTreeMap<u16, Hoerer>,
    aktive: Mutex<Option<u32>>,
    rechte: Mutex<Vec<(u32, u32)>>,
    jobs: Mutex<Vec<(u64, u32)>>,
    /// The watches of the callers: run, job and caller.
    wachen: Mutex<Vec<(u64, u64, u32)>>,
    /// The watch of a caller cannot start.
    wache_scheitert: bool,
    /// No job can be made.
    job_scheitert: bool,
    /// The SID of a project cannot be formed (finding W16: the source `projekt_sid`).
    sid_fehlt: bool,
    /// The filter engine cannot be opened over handle A (the service `BFE` is stopped or missing): [`System::sperre`] fails
    /// with the step [`wfp::Schritt::Engine`] before any transaction, as `FwpmEngineOpen0` does in the system part.
    engine_fehlt: bool,
    /// Every name of a run has its own capability SID (`cap:<name>`); otherwise all runs share [`LAUF_FAEHIG`].
    lauf_streng: bool,
    /// Processes that each new job holds besides the agent (children of the agent).
    im_job: Vec<u32>,
    beendet: Mutex<Vec<u64>>,
    schlaf: Mutex<Duration>,
    /// The clock of the dummy ([`System::jetzt`]), as time since [`uhr_null`]: each sleep moves it by its length plus
    /// [`Probe::nachlauf`]. It follows the sleeps, not the clock of the machine, so a slow machine changes no case.
    uhr: Mutex<Duration>,
    /// So much longer than asked each sleep takes on the clock of the dummy (a loaded machine).
    nachlauf: Duration,
    /// The dummy does not sleep for real; only its clock moves. Off, it sleeps for real as well, for the cases whose threads
    /// act meanwhile.
    nur_uhr: bool,
    /// So many reads of the list show the agent in `vorher` (a state before its suspension) instead of suspended.
    vorlauf: Mutex<(usize, bool)>,
    /// The owners of the loopback connections by (local port, remote port), V4 and V6 together.
    tcp: BTreeMap<(u16, u16), Vec<u32>>,
    /// Answers of the connection table that come first, one per read (to change the owner between two reads).
    tcp_folge: Mutex<Vec<Vec<u32>>>,
    /// Reads of the connection table.
    tcp_lesen: Mutex<usize>,
    /// How long a read of the process list takes (a slow call of the system, risk R-P1).
    langsam: Mutex<Duration>,
    /// Reads of the token per process.
    token_lesen: Mutex<BTreeMap<u32, usize>>,
    /// A process that takes the place of another pid from now on (a pid given anew).
    token_tausch: Mutex<Option<(u32, Bild)>>,
    /// What `PEB.Ldr` of a process says.
    lader: Lader,
    /// Reads of `PEB.Ldr`.
    lader_lesen: Mutex<usize>,
    /// The process cycles the agent has run (`QueryProcessCycleTime`); only for the protocol line.
    zyklen: Mutex<u64>,
    /// The six I/O counters of the agent (`GetProcessIoCounters`); all 0 by default (fresh).
    io: Mutex<[u64; 6]>,
    /// The counter query fails (fail closed): [`System::kennzahlen`] gives `io: None`.
    io_fehler: bool,
    /// The lines of a stage-12 rejection: (measured values, distance, switches).
    protokoll: Mutex<Vec<(Kennzahlen, u64, u32)>>,
    /// The lines of the core that are no refusal (event 130).
    ereignisse: Mutex<Vec<Ereignis>>,
    /// The filter engine of the dummy, with its two handles over the same objects.
    engine: Mutex<Filterwelt>,
    /// The admin helper of the dummy: its list of the loopback exceptions and how it answers.
    helfer: Mutex<Helfer>,
}

/// The objects of the dummy engine.
#[derive(Default, Clone)]
struct Objekte {
    provider: bool,
    sublayer: bool,
    filter: Vec<(Kennung, Filter)>,
}

/// The dummy of the filter engine: a transaction keeps a copy and an abort puts it back, as the engine promises.
#[derive(Default)]
struct Filterwelt {
    stand: Objekte,
    sicherung: Option<Objekte>,
    naechster: u32,
    /// The adds of filters in the open transaction.
    angelegt: usize,
    /// The add of a filter with this number in a transaction fails (e.g. 2: after the first block).
    scheitert_bei: Option<usize>,
    /// So many starts of a transaction answer `FWP_E_TIMEOUT` (the lock of the engine is busy).
    belegt: usize,
    /// Every start of a transaction over handle A answers an error (the lasting objects cannot be had).
    dauerhaft_kaputt: bool,
    /// Every start of a transaction over handle B answers an error (`E_ACCESSDENIED`, the code of the case of point 22).
    dynamisch_kaputt: bool,
    /// Starts of a transaction, per handle: (lasting, dynamic).
    beginne: (usize, usize),
    /// The engine answers success to the add of a filter and keeps nothing (an object that never arrived): only the read back
    /// in the transaction can see it.
    verschluckt: bool,
}

/// One handle of the dummy engine.
struct Griff<'a> {
    w: &'a mut Filterwelt,
    dauerhaft: bool,
}

impl Engine for Griff<'_> {
    fn transaktion_beginnen(&mut self) -> Result<(), u32> {
        if self.dauerhaft {
            self.w.beginne.0 += 1;
        } else {
            self.w.beginne.1 += 1;
        }
        if self.dauerhaft && self.w.dauerhaft_kaputt {
            return Err(5);
        }
        if !self.dauerhaft && self.w.dynamisch_kaputt {
            return Err(0x8007_0005);
        }
        if self.w.belegt > 0 {
            self.w.belegt -= 1;
            return Err(wfp::FWP_E_TIMEOUT);
        }
        self.w.sicherung = Some(self.w.stand.clone());
        self.w.angelegt = 0;
        Ok(())
    }
    fn transaktion_abbrechen(&mut self) {
        if let Some(s) = self.w.sicherung.take() {
            self.w.stand = s;
        }
    }
    fn transaktion_abschliessen(&mut self) -> Result<(), u32> {
        self.w.sicherung = None;
        Ok(())
    }
    fn provider_da(&mut self) -> Result<bool, u32> {
        Ok(self.w.stand.provider)
    }
    fn sublayer_da(&mut self) -> Result<bool, u32> {
        Ok(self.w.stand.sublayer)
    }
    fn filter_im_sublayer(&mut self) -> Result<Vec<Gefunden>, u32> {
        Ok(self.w.stand.filter.iter().map(gefunden).collect())
    }
    fn provider_anlegen(&mut self) -> Result<(), u32> {
        self.w.stand.provider = true;
        Ok(())
    }
    fn sublayer_anlegen(&mut self) -> Result<(), u32> {
        self.w.stand.sublayer = true;
        Ok(())
    }
    fn filter_anlegen(&mut self, filter: &Filter, schluessel: Kennung) -> Result<(), u32> {
        self.w.angelegt += 1;
        if self.w.scheitert_bei == Some(self.w.angelegt) {
            return Err(0x8032_0001);
        }
        if self.w.verschluckt {
            return Ok(());
        }
        self.w.stand.filter.push((schluessel, filter.clone()));
        Ok(())
    }
    fn filter_loeschen(&mut self, schluessel: Kennung) -> Result<(), u32> {
        let vorher = self.w.stand.filter.len();
        self.w.stand.filter.retain(|(k, _)| *k != schluessel);
        if self.w.stand.filter.len() == vorher {
            return Err(wfp::FWP_E_FILTER_NOT_FOUND);
        }
        Ok(())
    }
    fn schluessel(&mut self) -> Option<Kennung> {
        self.w.naechster += 1;
        let mut b = [0_u8; 16];
        b[..4].copy_from_slice(&self.w.naechster.to_be_bytes());
        Some(Kennung::aus_bytes(b))
    }
    fn dauerhaft(&self) -> bool {
        self.dauerhaft
    }
}

/// A filter of the dummy as the enumeration gives it.
fn gefunden((schluessel, f): &(Kennung, Filter)) -> Gefunden {
    Gefunden {
        schluessel: *schluessel,
        sublayer: wfp::SUBLAYER,
        schicht: f.schicht(),
        aktion: f.aktion,
        provider: Some(f.provider),
        lebensdauer: f.lebensdauer,
        paket: f.bedingungen.iter().find_map(|b| match &b.wert {
            Wert::Paket(s) => Some(s.clone()),
            _ => None,
        }),
        form: wfp::form_von(f.schicht(), &f.bedingungen),
    }
}

/// The admin helper of the dummy. Like the real one it sets only for a SID whose pair of blocks stands (stage 6).
// each switch is one state of the system that a case names
#[allow(clippy::struct_excessive_bools)]
#[derive(Default)]
struct Helfer {
    /// The list of the loopback exceptions.
    liste: Vec<String>,
    /// The helper is stopped: no answer.
    gestoppt: bool,
    /// The name of the pipe belongs to a process that is not SYSTEM: the way to the helper refuses before the first byte
    /// (the check of the server, point 19 of the addendum "Netzgrenze je AppContainer-SID (Schritt N1)").
    fremd: bool,
    /// The helper answers `OK entfernt` without removing (a process that is not the helper).
    luegt: bool,
    /// The helper refuses `SETZE` with a word the service does not expect (finding W16: the source `helfer`).
    ablehnen: bool,
    /// The list cannot be read by the service.
    unlesbar: bool,
    /// How long one request takes.
    dauer: Duration,
    /// The lines it got.
    zeilen: Vec<String>,
    /// Reads of the list by the service.
    gelesen: usize,
}

impl Probe {
    /// The pair of blocks of `sid` as the dummy engine holds it: (V4, V6).
    fn sperren(&self, sid: &str) -> (usize, usize) {
        let w = self.engine.lock().expect("engine");
        let liste: Vec<Gefunden> = w.stand.filter.iter().map(gefunden).collect();
        wfp::sperren_zaehlen(&liste, &Sid::aus_text(sid).expect("SID"))
    }

    /// The permissions in the dummy engine: (port, dynamic).
    fn erlaubnisse(&self) -> Vec<u16> {
        let w = self.engine.lock().expect("engine");
        let mut ports: Vec<u16> = w
            .stand
            .filter
            .iter()
            .filter(|(_, f)| f.aktion == wfp::Aktion::Erlauben)
            .inspect(|(_, f)| assert_eq!(f.lebensdauer, Lebensdauer::Dynamisch))
            .filter_map(|(_, f)| {
                f.bedingungen.iter().find_map(|b| match b.wert {
                    Wert::Port(p) => Some(p),
                    _ => None,
                })
            })
            .collect();
        ports.sort_unstable();
        ports
    }

    /// One handle of the dummy engine for `lauf`.
    fn mit_engine<T>(&self, dauerhaft: bool, lauf: impl FnOnce(&mut Griff<'_>) -> T) -> T {
        let mut w = self.engine.lock().expect("engine");
        lauf(&mut Griff {
            w: &mut w,
            dauerhaft,
        })
    }
}

/// The SID of a text, or the error of the engine step for a text that is none.
fn sid_von(sid: &str) -> Result<Sid, wfp::Fehler> {
    Sid::aus_text(sid).map_err(|_| wfp::Fehler {
        schritt: wfp::Schritt::Engine,
        code: 0,
    })
}

/// A job of the dummy: its key and the agent in it.
struct Job {
    id: u64,
    pids: Vec<u32>,
}

impl System for Probe {
    type Griff = u32;
    type Job = Job;

    fn projekt_sid(&self, nutzer: &str, ordner: &plattform::Ordner) -> Option<String> {
        if self.sid_fehlt {
            return None;
        }
        Some(
            if nutzer == ICH && ordner.as_str() == O {
                PROJEKT
            } else {
                ANDERES
            }
            .to_owned(),
        )
    }

    fn liste(&self) -> Option<Vec<Eintrag>> {
        let langsam = *self.langsam.lock().expect("langsam");
        std::thread::sleep(langsam);
        let mut l = self.liste.clone();
        let mut v = self.vorlauf.lock().expect("vorlauf");
        if v.0 > 0 {
            v.0 -= 1;
            let e = l.iter_mut().find(|e| e.pid == AGENT).expect("Agent");
            e.angehalten = false;
            e.vor_dem_ersten_lauf = v.1;
        }
        Some(l)
    }

    fn oeffnen(&self, pid: u32, rechte: u32) -> Option<(u32, Prozessdaten)> {
        self.rechte.lock().expect("rechte").extend([(pid, rechte)]);
        if let Some((p, b)) = self.token_tausch.lock().expect("token_tausch").as_ref()
            && *p == pid
        {
            return Some((
                pid,
                Prozessdaten {
                    start: b.start,
                    im_job: b.im_job,
                    lebt: b.lebt,
                },
            ));
        }
        self.token.get(&pid).map(|t| {
            (
                pid,
                Prozessdaten {
                    start: t.start,
                    im_job: t.im_job,
                    lebt: t.lebt,
                },
            )
        })
    }

    fn lader_leer(&self, pid: u32, start: u64) -> Option<bool> {
        *self.lader_lesen.lock().expect("lader_lesen") += 1;
        let b = self.token.get(&pid)?;
        match self.lader {
            Lader::Unlesbar => None,
            l => (b.start == start).then_some(matches!(l, Lader::Leer)),
        }
    }

    fn token(&self, griff: &u32) -> Option<Token> {
        if let Some((p, b)) = self.token_tausch.lock().expect("token_tausch").as_ref()
            && p == griff
        {
            return b.token_offen.then(|| Token {
                nutzer: b.nutzer.clone(),
                appcontainer: b.appcontainer.clone(),
                faehigkeiten: b.faehigkeiten.clone(),
            });
        }
        let mut lesen = self.token_lesen.lock().expect("token_lesen");
        let n = lesen.entry(*griff).or_insert(0);
        *n += 1;
        let t = self.token.get(griff)?;
        let (appcontainer, nutzer, offen) = match t.spaeter {
            Some((a, n2, o)) if *n > 1 => (a.map(str::to_owned), n2.to_owned(), o),
            _ => (t.appcontainer.clone(), t.nutzer.clone(), t.token_offen),
        };
        offen.then(|| Token {
            nutzer,
            appcontainer,
            faehigkeiten: t.faehigkeiten.clone(),
        })
    }

    fn kennzahlen(&self, _griff: &u32) -> Kennzahlen {
        Kennzahlen {
            io: (!self.io_fehler).then(|| *self.io.lock().expect("io")),
            zyklen: Some(*self.zyklen.lock().expect("zyklen")),
        }
    }

    fn protokoll_stufe12(&self, kennzahlen: &Kennzahlen, abstand: u64, wechsel: u32) {
        self.protokoll
            .lock()
            .expect("protokoll")
            .push((*kennzahlen, abstand, wechsel));
    }

    fn ereignis(&self, ereignis: &Ereignis) {
        self.ereignisse
            .lock()
            .expect("ereignisse")
            .push(ereignis.clone());
    }

    fn faehigkeit_sid(&self, name: &str) -> Option<String> {
        if name == plattform::kern::FAEHIGKEIT {
            return Some(FAEHIG.to_owned());
        }
        // strict: one SID per name of a run; otherwise every run has the same one
        Some(if self.lauf_streng {
            format!("cap:{name}")
        } else {
            LAUF_FAEHIG.to_owned()
        })
    }

    fn hoerer(&self, port: u16) -> Option<Hoerer> {
        Some(self.hoerer.get(&port).cloned().unwrap_or_default())
    }

    fn job_pids(&self, job: &Job) -> Option<Vec<u32>> {
        Some(job.pids.clone())
    }

    fn verbindung(&self, quelle: u16, ziel: u16) -> Option<Vec<u32>> {
        *self.tcp_lesen.lock().expect("tcp_lesen") += 1;
        let mut folge = self.tcp_folge.lock().expect("tcp_folge");
        if !folge.is_empty() {
            return Some(folge.remove(0));
        }
        Some(self.tcp.get(&(quelle, ziel)).cloned().unwrap_or_default())
    }

    fn im_job(&self, griff: &u32, job: &Job) -> Option<bool> {
        Some(job.pids.contains(griff))
    }

    fn job(&self, agent: u32, id: u64) -> Option<Job> {
        if self.job_scheitert {
            return None;
        }
        self.jobs.lock().expect("jobs").extend([(id, agent)]);
        let mut pids = vec![agent];
        pids.extend(&self.im_job);
        Some(Job { id, pids })
    }

    fn wachen(&self, job: &Job, aufrufer: u32, id: u64) -> bool {
        // the entry of the run stands before its watch starts (finding W-1)
        self.wachen
            .lock()
            .expect("wachen")
            .extend([(id, job.id, aufrufer)]);
        !self.wache_scheitert
    }

    fn aktive(&self, _job: &Job) -> Option<u32> {
        *self.aktive.lock().expect("aktive")
    }

    fn beenden(&self, job: &Job) {
        self.beendet.lock().expect("beendet").extend([job.id]);
    }

    fn schlafen(&self, dauer: Duration) -> bool {
        let mut schlaf = self.schlaf.lock().expect("schlaf");
        // the dummy stops after 3 s of waiting in all: a wait without end (a mutant of a loop) ends, and its case fails on time
        if *schlaf >= SCHLAF_MAX {
            return false;
        }
        *schlaf += dauer;
        drop(schlaf);
        *self.uhr.lock().expect("uhr") += dauer + self.nachlauf;
        if !self.nur_uhr {
            std::thread::sleep(dauer);
        }
        true
    }

    fn jetzt(&self) -> Instant {
        uhr_null() + *self.uhr.lock().expect("uhr")
    }

    fn vergiftet(&self) {
        unreachable!("no test of this file poisons the lock")
    }

    fn sperre(&self, sid: &str) -> Result<(), wfp::Fehler> {
        let sid = sid_von(sid)?;
        if self.engine_fehlt {
            // `EPT_S_NOT_REGISTERED`: the code of `FwpmEngineOpen0` while `BFE` is stopped
            return Err(wfp::Fehler {
                schritt: wfp::Schritt::Engine,
                code: 0x6D9,
            });
        }
        self.mit_engine(true, |g| wfp::sperre_anlegen(g, &sid).map(|_| ()))
    }

    fn sperre_weg(&self, sid: &str) -> Result<(), wfp::Fehler> {
        let sid = sid_von(sid)?;
        self.mit_engine(true, |g| wfp::sperre_loeschen(g, &sid).map(|_| ()))
    }

    fn erlaubnis(&self, sid: &str, ports: &[u16]) -> Result<Vec<Kennung>, wfp::Fehler> {
        let sid = sid_von(sid)?;
        self.mit_engine(false, |g| wfp::erlaubnis_anlegen(g, &sid, ports))
    }

    fn erlaubnis_weg(&self, schluessel: &[Kennung]) -> Result<(), wfp::Fehler> {
        self.mit_engine(false, |g| wfp::erlaubnis_loeschen(g, schluessel))
    }

    fn helfer(&self, zeile: &str) -> Option<Vec<u8>> {
        let dauer = {
            let mut h = self.helfer.lock().expect("helfer");
            if h.fremd {
                return None;
            }
            h.zeilen.push(zeile.to_owned());
            h.dauer
        };
        // the request takes its time without any lock of the dummy, as the pipe does
        std::thread::sleep(dauer);
        let mut h = self.helfer.lock().expect("helfer");
        if h.gestoppt {
            return None;
        }
        let (wort, sid) = zeile.split_once(' ')?;
        let vorher = u8::from(h.liste.iter().any(|s| s == sid));
        let antwort = match wort {
            "SETZE" if self.sperren(sid) == (1, 1) && !h.ablehnen => {
                if vorher == 0 {
                    h.liste.push(sid.to_owned());
                }
                format!("OK gesetzt vorher={vorher}")
            }
            "SETZE" => "ABGELEHNT ohne_sperre".to_owned(),
            "ENTFERNE" => {
                if !h.luegt {
                    h.liste.retain(|s| s != sid);
                }
                format!("OK entfernt vorher={vorher}")
            }
            _ => "ABGELEHNT anfrage_unbekannt".to_owned(),
        };
        Some(antwort.into_bytes())
    }

    fn ausnahmen(&self) -> Option<Vec<String>> {
        let mut h = self.helfer.lock().expect("helfer");
        h.gelesen += 1;
        (!h.unlesbar).then(|| h.liste.clone())
    }
}

fn eintrag(pid: u32, eltern: u32, start: u64, angehalten: bool) -> Eintrag {
    Eintrag {
        pid,
        eltern,
        start,
        // the one thread of a real suspended agent starts with the process (difference 0): fresh by default
        faden_start: start,
        wechsel: 1,
        angehalten,
        vor_dem_ersten_lauf: false,
    }
}

fn token(nutzer: &str, appcontainer: Option<&str>, start: u64, im_job: bool) -> Bild {
    Bild {
        nutzer: nutzer.to_owned(),
        appcontainer: appcontainer.map(str::to_owned),
        start,
        im_job,
        token_offen: true,
        lebt: true,
        faehigkeiten: vec![FAEHIG.to_owned(), LAUF_FAEHIG.to_owned()],
        spaeter: None,
    }
}

fn beide(pid: u32) -> Hoerer {
    Hoerer {
        v4: vec![pid],
        v6: vec![pid],
    }
}

/// The world of a valid run of the form `geerbt`: "Lauf starten" (50) started the forwarders 60, 61 and 62 and then the starter
/// (100), the starter made the agent (200) suspended in the project; a second agent (201) belongs to a run `s-2`. Beside them
/// the browser bridge (70, port 8443) and a foreign service (80, port 5432).
fn welt() -> Probe {
    let mut p = Probe {
        liste: vec![
            eintrag(LAUF, 10, 1000, false),
            eintrag(60, LAUF, 1500, false),
            eintrag(61, LAUF, 1600, false),
            eintrag(62, LAUF, 1700, false),
            eintrag(STARTER, LAUF, 2000, false),
            eintrag(AGENT, STARTER, 3000, true),
            eintrag(201, STARTER, 3100, true),
            eintrag(70, 5, 500, false),
            eintrag(80, 4, 100, false),
        ],
        ..Probe::default()
    };
    p.token.insert(STARTER, token(ICH, None, 2000, true));
    p.token.insert(AGENT, token(ICH, Some(PROJEKT), 3000, true));
    p.token.insert(201, token(ICH, Some(PROJEKT), 3100, true));
    for (port, pid) in [
        (50101, 60),
        (50102, 61),
        (50201, 62),
        (8443, 70),
        (5432, 80),
    ] {
        p.hoerer.insert(port, beide(pid));
    }
    *p.aktive.lock().expect("aktive") = Some(1);
    // the model way (500, own job) listens on 41001; the agent connected from 50123
    p.token.insert(MODELLWEG, token(ICH, None, 1800, true));
    p.tcp.insert((50123, 41001), vec![AGENT]);
    p.tcp.insert((41001, 50123), vec![MODELLWEG]);
    p
}

type K = Kern<Probe>;

/// The most time the dummy sleeps in all before it reports the stop of the service.
const SCHLAF_MAX: Duration = Duration::from_secs(3);

/// The zero of the clock of every dummy ([`Probe::uhr`]).
fn uhr_null() -> Instant {
    static NULL: OnceLock<Instant> = OnceLock::new();
    *NULL.get_or_init(Instant::now)
}

fn kern(p: Probe) -> K {
    Kern::neu(p)
}

fn wer(sid: &str) -> Aufrufer {
    Aufrufer {
        sid: sid.to_owned(),
        pid: STARTER,
    }
}

/// One request through the stages 1 to 8 and the core.
fn frage(k: &K, aufrufer: &Aufrufer, zeile: &str) -> Antwort {
    let a = anfrage(zeile.as_bytes())
        .expect("Zeile")
        .expect("Stufen 1 bis 8");
    k.antworten(&a, aufrufer)
}

fn neu(k: &K, sid: &str) {
    let z = format!("{{\"op\":\"projekt_neu\",\"ordner\":\"{O}\"}}\n");
    assert!(matches!(frage(k, &wer(sid), &z), Antwort::Projekt { .. }));
}

fn start(sitzung: &str, pid: u32, ports: &str) -> String {
    format!(
        "{{\"op\":\"lauf_start\",\"ordner\":\"{O}\",\"sitzung\":\"{sitzung}\",\"pid\":{pid},\"ports\":[{ports}]}}\n"
    )
}

fn zustand(sitzung: &str) -> String {
    format!("{{\"op\":\"lauf_zustand\",\"sitzung\":\"{sitzung}\"}}\n")
}

/// A run `s-1` of the person (job 1).
fn lauf(k: &K) {
    assert_eq!(
        frage(k, &wer(ICH), &start("s-1", AGENT, "50101,50102")),
        Antwort::Ok
    );
}

/// The run `s-2` (job 2, agent 201, port 50201).
fn lauf2(k: &K) {
    assert_eq!(
        frage(k, &wer(ICH), &start("s-2", 201, "50201")),
        Antwort::Ok
    );
}

/// The emptying of job `id` as the system reports it: the count 0 and the message of the completion port.
fn leeren(k: &K, id: u64) {
    *k.system().aktive.lock().expect("aktive") = Some(0);
    k.null_gemeldet(id);
}

/// The service closes job `id` itself: after the message of the completion port the count cannot be read.
fn schliessen(k: &K, id: u64) {
    *k.system().aktive.lock().expect("aktive") = None;
    k.null_gemeldet(id);
    *k.system().aktive.lock().expect("aktive") = Some(1);
}

fn mit_liste(mut p: Probe, pid: u32, f: impl FnOnce(&mut Eintrag)) -> Probe {
    f(p.liste.iter_mut().find(|e| e.pid == pid).expect("pid"));
    p
}

/// The situation of a case: the world, what happens before the line, and who sends it. `None` for a case whose stage the
/// service does not have yet (14 to 17, `peer`, `projekt_loeschen`).
/// What happens before the line of a case.
type Vorher = Box<dyn Fn(&K)>;

// one arm per case: the list is the table of the situations
#[allow(clippy::too_many_lines)]
fn lage(name: &str) -> Option<(Probe, Vorher, &'static str)> {
    let nichts: Vorher = Box::new(|_| {});
    let projekt: Vorher = Box::new(|k| neu(k, ICH));
    let mit_lauf: Vorher = Box::new(|k| {
        neu(k, ICH);
        lauf(k);
    });
    let w = welt();
    Some(match name {
        "steuer-projekt-neu"
        | "steuer-projekt-loeschen-wiederholt"
        | "steuer-projekt-unbekannt"
        | "steuer-sitzung-unbekannt"
        | "steuer-lauf-zustand-unbekannt" => (w, nichts, ICH),
        "steuer-projekt-neu-wiederholt"
        | "steuer-lauf-start"
        | "steuer-lauf-start-geerbt"
        | "steuer-lauf-start-ein-port"
        | "steuer-port-fremd-bruecke"
        | "steuer-port-fremd-dienst"
        | "steuer-port-fremd-kein-hoerer"
        | "steuer-projekt-loeschen"
        | "steuer-projekt-loeschen-sublayer-bleibt"
        // peer: the agent of the project outside every run, since no run was started
        | "steuer-peer-ohne-job"
        | "steuer-peer-ohne-lauf" => (w, projekt, ICH),
        "steuer-lauf-ende"
        | "steuer-sitzung-besteht"
        | "steuer-lauf-zustand-offen"
        | "steuer-lauf-lebt"
        // peer: the run s-1 holds the agent 4242, which connected from 50123 to the model way on 41001
        | "steuer-peer-tcp"
        | "steuer-peer-tcp-v6"
        | "steuer-peer-pid"
        | "steuer-peer-seiten-vertauscht" => (w, mit_lauf, ICH),
        "steuer-lauf-ende-anderer-lebt" => (
            w,
            Box::new(|k| {
                neu(k, ICH);
                lauf(k);
                lauf2(k);
            }),
            ICH,
        ),
        "steuer-port-fremd-anderer-lauf" => (
            w,
            Box::new(|k| {
                neu(k, ICH);
                lauf2(k);
            }),
            ICH,
        ),
        // the run is one of the person, the caller another person (also for peer)
        "steuer-lauf-zustand-fremde-person"
        | "steuer-lauf-ende-fremde-person"
        | "steuer-aufrufer-peer-fremd"
        | "steuer-peer-fremde-person-pid" => (w, mit_lauf, FREMD),
        "steuer-projekt-unbekannt-fremde-person" => (w, Box::new(|k| neu(k, FREMD)), ICH),
        "steuer-lauf-zustand-leer" => (
            w,
            Box::new(|k| {
                neu(k, ICH);
                lauf(k);
                leeren(k, 1);
            }),
            ICH,
        ),
        // the message of the completion port comes 200 ms after the request (the test sends it, see below)
        "steuer-lauf-zustand-leer-nachricht-spaet" => (
            w,
            Box::new(|k| {
                neu(k, ICH);
                lauf(k);
                *k.system().aktive.lock().expect("aktive") = Some(0);
            }),
            ICH,
        ),
        // the service closes the job itself: the count of the job cannot be read after the message (the end of the caller
        // removes the entry since finding W6)
        "steuer-lauf-zustand-geschlossen" | "steuer-sitzung-besteht-geschlossen" => (
            w,
            Box::new(|k| {
                neu(k, ICH);
                lauf(k);
                schliessen(k, 1);
            }),
            ICH,
        ),
        // no hold time since finding W6: the entry stays however late the starter asks
        "steuer-sitzung-besteht-leer" | "steuer-lauf-zustand-leer-ohne-frist" => (
            w,
            Box::new(|k| {
                neu(k, ICH);
                lauf(k);
                leeren(k, 1);
            }),
            ICH,
        ),
        "steuer-lauf-zustand-nach-aufrufer-ende" | "steuer-lauf-start-nach-aufrufer-ende" => (
            w,
            Box::new(|k| {
                neu(k, ICH);
                lauf(k);
                leeren(k, 1);
                k.aufrufer_beendet(1);
            }),
            ICH,
        ),
        "steuer-prozess-laeuft" => (mit_liste(w, AGENT, |e| e.angehalten = false), projekt, ICH),
        "steuer-stufe-12-vor-13" => (mit_liste(w, AGENT, |e| e.angehalten = false), projekt, ICH),
        // decision of the orchestrator, 01.12.2026: the loader of the agent ran, or `PEB.Ldr` cannot be read
        "steuer-prozess-lader-gelaufen" => (
            Probe {
                lader: Lader::Gelaufen,
                ..w
            },
            projekt,
            ICH,
        ),
        "steuer-prozess-ohne-vm-read" => (
            Probe {
                lader: Lader::Unlesbar,
                ..w
            },
            projekt,
            ICH,
        ),
        // the run s-1 has the agent 201; the agent 4242 of the line is not suspended
        "steuer-stufe-10-vor-12" => (
            mit_liste(w, AGENT, |e| e.angehalten = false),
            Box::new(|k| {
                neu(k, ICH);
                assert_eq!(
                    frage(k, &wer(ICH), &start("s-1", 201, "50201")),
                    Antwort::Ok
                );
            }),
            ICH,
        ),
        "steuer-prozess-anderer-eltern" => (mit_liste(w, AGENT, |e| e.eltern = 77), projekt, ICH),
        "steuer-prozess-ohne-container" | "steuer-prozess-anderes-projekt" => {
            let mut w = w;
            let ac = (name == "steuer-prozess-anderes-projekt").then_some(ANDERES);
            w.token.insert(AGENT, token(ICH, ac, 3000, true));
            (w, projekt, ICH)
        }
        "steuer-port-fremd-nur-v4" => {
            let mut w = w;
            w.hoerer.insert(
                50101,
                Hoerer {
                    v4: vec![60],
                    v6: vec![],
                },
            );
            (w, projekt, ICH)
        }
        "steuer-port-fremd-hoerer-vor-eltern" => {
            (mit_liste(w, 60, |e| e.start = 900), projekt, ICH)
        }
        // the checkable form of rule 4 (a): "outside the clean-up job" is checked as "in no job"
        "steuer-port-fremd-aufrufer-ausser-job" | "steuer-port-fremd-aufrufer-ohne-job" => {
            let mut w = w;
            w.token.insert(STARTER, token(ICH, None, 2000, false));
            (w, projekt, ICH)
        }
        // peer (Nachtrag 01.12.2026): the run s-1 holds the agent 4242, which connected from 50123 to the model way on 41001
        "steuer-peer-zweiter-lauf" => {
            let mut w = w;
            w.tcp.insert((50123, 41001), vec![201]);
            (
                w,
                Box::new(|k| {
                    neu(k, ICH);
                    lauf(k);
                    lauf2(k);
                }),
                ICH,
            )
        }
        "steuer-peer-unbekannt" | "steuer-peer-kein-eintrag" => {
            let mut w = w;
            w.tcp.clear();
            (w, mit_lauf, ICH)
        }
        "steuer-peer-zweite-abfrage-anders" => {
            *w.tcp_folge.lock().expect("tcp_folge") = vec![vec![AGENT], vec![4243]];
            (w, mit_lauf, ICH)
        }
        "steuer-peer-beendet" => {
            let mut w = w;
            if let Some(b) = w.token.get_mut(&AGENT) {
                b.lebt = false;
            }
            (w, mit_lauf, ICH)
        }
        // peer for children, way (C): the child 4300 of the agent lies in the job of s-1
        "steuer-peer-kind" => {
            let mut w = w;
            w.im_job = vec![4300];
            w.token.insert(4300, token(FREMD, None, 3500, true));
            (w, mit_lauf, ICH)
        }
        "steuer-peer-kind-vor-dem-lauf" => {
            let mut w = w;
            w.im_job = vec![4300];
            w.token.insert(4300, token(ICH, Some(PROJEKT), 2999, true));
            (w, mit_lauf, ICH)
        }
        "steuer-peer-zwei-laeufe" => {
            let mut w = w;
            w.im_job = vec![4300];
            w.token.insert(4300, token(ICH, Some(PROJEKT), 3500, true));
            (
                w,
                Box::new(|k| {
                    neu(k, ICH);
                    lauf(k);
                    lauf2(k);
                }),
                ICH,
            )
        }
        "steuer-peer-agent-fremdes-token" => {
            let mut w = w;
            if let Some(b) = w.token.get_mut(&AGENT) {
                b.spaeter = Some((Some(ANDERES), ICH, true));
            }
            (w, mit_lauf, ICH)
        }
        // the stages 16 and 17 and the addendum "Netzgrenze je AppContainer-SID (Schritt N1)": the dummy engine and the dummy
        // helper; [`nachher`] checks the state of both after the line
        "steuer-helfer-fehlt-neu" => {
            w.helfer.lock().expect("helfer").gestoppt = true;
            (w, nichts, ICH)
        }
        "steuer-helfer-server-fremd" => {
            w.helfer.lock().expect("helfer").fremd = true;
            (w, nichts, ICH)
        }
        "steuer-ausnahme-bleibt" => (
            w,
            Box::new(|k| {
                neu(k, ICH);
                k.system().helfer.lock().expect("helfer").gestoppt = true;
            }),
            ICH,
        ),
        // the transaction fails at the second filter, after the first block
        "steuer-projekt-neu-filter-halb" => {
            w.engine.lock().expect("engine").scheitert_bei = Some(2);
            (w, nichts, ICH)
        }
        // the pair stands from the time before a restart of the service; the table of the projects is empty
        "steuer-projekt-neu-sperre-besteht" => {
            w.sperre(PROJEKT).expect("pair");
            (w, nichts, ICH)
        }
        // Nachtrag 11.12.2026 "EP3 aufgehoben, fail closed": the engine cannot be opened, or the read back finds no pair
        "steuer-projekt-neu-engine-fehlt" => {
            let mut w = w;
            w.engine_fehlt = true;
            (w, nichts, ICH)
        }
        "steuer-projekt-neu-rueckgelesen-falsch" => {
            w.engine.lock().expect("engine").verschluckt = true;
            (w, nichts, ICH)
        }
        // the lock of the engine stays busy for both attempts
        "steuer-projekt-neu-transaktion-belegt" => {
            w.engine.lock().expect("engine").belegt = 2;
            (w, nichts, ICH)
        }
        // the second permission (V6 of the first port) fails
        "steuer-lauf-start-erlaubnis-halb" => (
            w,
            Box::new(|k| {
                neu(k, ICH);
                k.system().engine.lock().expect("engine").scheitert_bei = Some(2);
            }),
            ICH,
        ),
        "steuer-lauf-ende-erlaubnis-bleibt-fremde" => (
            w,
            Box::new(|k| {
                neu(k, ICH);
                lauf(k);
                lauf2(k);
            }),
            ICH,
        ),
        // a run with one port (two permissions); the delete over handle B fails
        "steuer-lauf-ende-erlaubnis-loeschen-scheitert" => (
            w,
            Box::new(|k| {
                neu(k, ICH);
                assert_eq!(
                    frage(k, &wer(ICH), &start("s-1", AGENT, "50101")),
                    Antwort::Ok
                );
                k.system().engine.lock().expect("engine").dynamisch_kaputt = true;
            }),
            ICH,
        ),
        // the exception of the project stands, its block not (a rest from the time before N1); handle A works or not
        "steuer-dienststart-ausnahme-ohne-sperre-gesetzt"
        | "steuer-dienststart-ausnahme-ohne-sperre-scheitert" => {
            let kaputt = name.ends_with("scheitert");
            (
                w,
                Box::new(move |k| {
                    neu(k, ICH);
                    k.system().sperre_weg(PROJEKT).expect("block away");
                    assert_eq!(k.system().sperren(PROJEKT), (0, 0));
                    k.system().engine.lock().expect("engine").dauerhaft_kaputt = kaputt;
                }),
                ICH,
            )
        }
        _ => return None,
    })
}

/// The state of the dummy engine and of the dummy helper after the line of a case of the addendum "Netzgrenze je
/// AppContainer-SID (Schritt N1)" and of the stages 16 and 17 (the column `danach` of the case).
fn nachher(name: &str, k: &K) {
    let s = k.system();
    let liste = s.helfer.lock().expect("helfer").liste.clone();
    let mit_ausnahme = liste == [PROJEKT];
    let ohne_lauf = |k: &K| {
        assert!(s.jobs.lock().expect("jobs").is_empty(), "{name}: a job");
        assert_eq!(
            frage(k, &wer(ICH), &zustand("s-1")),
            Antwort::Fehler(Code::SitzungUnbekannt),
            "{name}"
        );
    };
    match name {
        // the block stands, the exception not, and no project: a run cannot start
        "steuer-helfer-fehlt-neu" => {
            assert_eq!(s.sperren(PROJEKT), (1, 1), "{name}");
            assert!(liste.is_empty(), "{name}");
            assert_eq!(
                frage(k, &wer(ICH), &start("s-1", AGENT, "50101")),
                Antwort::Fehler(Code::ProjektUnbekannt),
                "{name}"
            );
        }
        "steuer-ausnahme-bleibt" => {
            assert_eq!(s.sperren(PROJEKT), (1, 1), "{name}");
            assert!(mit_ausnahme, "{name}");
        }
        // as without a helper, and not one line went to the server of the pipe
        "steuer-helfer-server-fremd" => {
            assert_eq!(s.sperren(PROJEKT), (1, 1), "{name}");
            assert!(liste.is_empty(), "{name}");
            assert!(s.helfer.lock().expect("helfer").zeilen.is_empty(), "{name}");
            assert_eq!(
                frage(k, &wer(ICH), &start("s-1", AGENT, "50101")),
                Antwort::Fehler(Code::ProjektUnbekannt),
                "{name}"
            );
        }
        // nothing of the failed transaction stands, and the helper was not asked
        "steuer-projekt-neu-filter-halb"
        | "steuer-projekt-neu-transaktion-belegt"
        | "steuer-projekt-neu-engine-fehlt"
        | "steuer-projekt-neu-rueckgelesen-falsch" => {
            let w = s.engine.lock().expect("engine");
            assert!(w.stand.filter.is_empty(), "{name}");
            assert!(!w.stand.provider && !w.stand.sublayer, "{name}");
            assert!(s.helfer.lock().expect("helfer").zeilen.is_empty(), "{name}");
            if name.ends_with("belegt") {
                // one attempt and one repetition (point 8)
                assert_eq!(w.beginne, (2, 0), "{name}");
            }
            drop(w);
            assert!(liste.is_empty(), "{name}");
            assert_eq!(
                frage(k, &wer(ICH), &start("s-1", AGENT, "50101")),
                Antwort::Fehler(Code::ProjektUnbekannt),
                "{name}"
            );
        }
        "steuer-projekt-neu-sperre-besteht" => {
            assert_eq!(s.sperren(PROJEKT), (1, 1), "{name}: one pair");
            assert!(mit_ausnahme, "{name}");
        }
        "steuer-lauf-start-erlaubnis-halb" => {
            assert!(s.erlaubnisse().is_empty(), "{name}");
            ohne_lauf(k);
        }
        // only the two permissions of s-2 (port 50201) stay, and the block
        "steuer-lauf-ende-erlaubnis-bleibt-fremde" => {
            assert_eq!(s.erlaubnisse(), [50201, 50201], "{name}");
            assert_eq!(s.sperren(PROJEKT), (1, 1), "{name}");
        }
        // the run ends, its two permissions stay, and exactly one line of event 130 names them without SID, path or name
        // (point 22)
        "steuer-lauf-ende-erlaubnis-loeschen-scheitert" => {
            assert_eq!(
                *s.ereignisse.lock().expect("ereignisse"),
                [bleibt("lauf_ende", 2)],
                "{name}"
            );
            assert_eq!(s.erlaubnisse(), [50101, 50101], "{name}");
            assert_eq!(s.sperren(PROJEKT), (1, 1), "{name}");
            assert_eq!(*s.beendet.lock().expect("beendet"), [1], "{name}");
            assert_eq!(
                frage(k, &wer(ICH), &zustand("s-1")),
                Antwort::Fehler(Code::SitzungUnbekannt),
                "{name}"
            );
        }
        "steuer-projekt-loeschen-sublayer-bleibt" => {
            let w = s.engine.lock().expect("engine");
            assert!(w.stand.provider && w.stand.sublayer, "{name}");
            assert!(w.stand.filter.is_empty(), "{name}");
            assert!(liste.is_empty(), "{name}");
        }
        "steuer-dienststart-ausnahme-ohne-sperre-gesetzt" => {
            assert_eq!(s.sperren(PROJEKT), (1, 1), "{name}");
            assert!(mit_ausnahme, "{name}");
            assert_eq!(s.erlaubnisse(), [50101, 50101, 50102, 50102], "{name}");
        }
        "steuer-dienststart-ausnahme-ohne-sperre-scheitert" => {
            assert_eq!(s.sperren(PROJEKT), (0, 0), "{name}");
            assert!(mit_ausnahme, "{name}");
            assert!(s.erlaubnisse().is_empty(), "{name}");
            ohne_lauf(k);
        }
        _ => {}
    }
}

/// Cases of the hold time that finding W6 replaced (Nachtrag 01.12.2026), with the case that holds instead. They stay in the
/// folder unchanged; the core no longer has a hold time.
const ERSETZT: &[(&str, &str)] = &[
    (
        "steuer-lauf-zustand-nach-haltefrist",
        "steuer-lauf-zustand-leer-ohne-frist",
    ),
    (
        "steuer-lauf-start-nach-haltefrist",
        "steuer-lauf-start-nach-aufrufer-ende",
    ),
];

fn ordner() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/windows-einschluss")
}

fn json(pfad: &PathBuf) -> Value {
    serde_json::from_str(&std::fs::read_to_string(pfad).expect("Datei")).expect("JSON")
}

#[test]
fn die_faelle_der_stufen_9_bis_13_durch_den_kern() {
    let mut namen: Vec<String> = std::fs::read_dir(ordner().join("faelle"))
        .expect("faelle/")
        .map(|e| e.expect("Eintrag").file_name().into_string().expect("Name"))
        .filter(|n| n.starts_with("steuer-"))
        .map(|n| n.trim_end_matches(".json").to_owned())
        .collect();
    namen.sort();
    let mut gefahren = 0;
    for name in &namen {
        let fall = json(&ordner().join("faelle").join(format!("{name}.json")));
        let erw = json(&ordner().join("erwartet").join(format!("{name}.json")));
        let Some(text) = fall["text"].as_str() else {
            continue;
        };
        // stages 1 to 8 are the cases of `tests/faelle.rs`
        let gueltig_bis_8 = matches!(anfrage(text.as_bytes()), Some(Ok(_)));
        if !gueltig_bis_8 {
            continue;
        }
        if let Some((_, statt)) = ERSETZT.iter().find(|(alt, _)| alt == name) {
            assert!(namen.iter().any(|n| n == statt), "{name}: {statt} fehlt");
            continue;
        }
        let Some((probe, vorher, sid)) = lage(name) else {
            panic!("{name}: ohne Lage");
        };
        let k = kern(probe);
        vorher(&k);
        let ist = if name == "steuer-lauf-zustand-leer-nachricht-spaet" {
            std::thread::scope(|s| {
                s.spawn(|| {
                    std::thread::sleep(Duration::from_millis(200));
                    k.null_gemeldet(1);
                });
                frage(&k, &wer(sid), text)
            })
        } else {
            frage(&k, &wer(sid), text)
        };
        let ist: Value = serde_json::from_slice(&ist.zeile()).expect("JSON");
        if erw["gueltig"] == json!(false) {
            assert_eq!(ist, json!({"ok": false, "code": erw["code"]}), "{name}");
        } else if name.starts_with("steuer-projekt-neu") {
            assert_eq!(ist, json!({"ok": true, "sid": PROJEKT}), "{name}");
        } else if erw["antwort"]["sitzung"].is_string() {
            // `peer`: start time and SID stand as placeholders in the case
            let mut soll = erw["antwort"].clone();
            soll["sid"] = json!(PROJEKT);
            soll["start"] = ist["start"].clone();
            assert!(ist["start"].is_u64(), "{name}");
            assert_eq!(ist, soll, "{name}");
        } else if erw["antwort"].is_null() {
            assert_eq!(ist, json!({"ok": true}), "{name}");
        } else {
            assert_eq!(ist, erw["antwort"], "{name}");
        }
        nachher(name, &k);
        gefahren += 1;
    }
    // 61 cases of the form steuer before the addendum of 30.11.2026, 15 new, 3 of finding W6, 11 of `peer` and 4 of `peer` for
    // children (way (C)), 2 of `PEB.Ldr` (decision of the orchestrator, 01.12.2026), 8 of the addendum of 04.12.2026
    // "Netzgrenze je AppContainer-SID (Schritt N1)", 1 of its point 19, 1 of its point 22 and 2 of the addendum of 11.12.2026
    // "EP3 aufgehoben, fail closed"; of them 33 fail a stage 1 to 8 and 2 are replaced by W6, the other 73 run here, the two
    // of the helper (stages 16 and 17), the eight of the addendum, the one of the server of the helper pipe, the one of a
    // permission that stays with the dummy engine and the dummy helper, and the two without a whole block
    assert_eq!(namen.len(), 108);
    assert_eq!(gefahren, 73);
}

#[test]
fn der_lauf_traegt_die_rechte_und_den_aufrufer() {
    let k = kern(welt());
    neu(&k, ICH);
    lauf(&k);
    let rechte = k.system().rechte.lock().expect("rechte").clone();
    assert_eq!(rechte, [(STARTER, RECHTE_AUFRUFER), (AGENT, RECHTE_AGENT)]);
    assert_eq!(*k.system().jobs.lock().expect("jobs"), [(1, AGENT)]);
    assert_eq!(
        *k.system().wachen.lock().expect("wachen"),
        [(1, 1, STARTER)]
    );
    assert_eq!(
        frage(&k, &wer(ICH), &zustand("s-1")),
        Antwort::Zustand(Zustand::Offen)
    );
}

#[test]
fn lauf_ende_beendet_den_job_und_gibt_die_sitzung_frei() {
    let k = kern(welt());
    neu(&k, ICH);
    lauf(&k);
    lauf2(&k);
    let ende = "{\"op\":\"lauf_ende\",\"sitzung\":\"s-1\"}\n";
    assert_eq!(
        frage(&k, &wer(FREMD), ende),
        Antwort::Fehler(Code::SitzungUnbekannt)
    );
    assert!(k.system().beendet.lock().expect("beendet").is_empty());
    assert_eq!(frage(&k, &wer(ICH), ende), Antwort::Ok);
    assert_eq!(*k.system().beendet.lock().expect("beendet"), [1]);
    assert_eq!(
        frage(&k, &wer(ICH), ende),
        Antwort::Fehler(Code::SitzungUnbekannt)
    );
    // the other run lives on, and the session is free
    assert_eq!(
        frage(&k, &wer(ICH), &zustand("s-2")),
        Antwort::Zustand(Zustand::Offen)
    );
    lauf(&k);
}

/// Counter check `sitzung_ohne_person` (finding K1): two persons start a run with the same session name; each reaches only its
/// own run, and `lauf_ende` of one leaves the run of the other.
#[test]
fn sitzung_ohne_person() {
    let mut w = welt();
    // the other person: its starter 300 (child of its own "Lauf starten" 55), its agent 301 in its project, its forwarder 63
    w.liste.extend([
        eintrag(55, 10, 1000, false),
        eintrag(63, 55, 1500, false),
        eintrag(300, 55, 2000, false),
        eintrag(301, 300, 3000, true),
    ]);
    w.token.insert(300, token(FREMD, None, 2000, true));
    w.token.insert(301, token(FREMD, Some(ANDERES), 3000, true));
    w.hoerer.insert(50301, beide(63));
    let k = kern(w);
    neu(&k, ICH);
    neu(&k, FREMD);
    lauf(&k);
    let b = Aufrufer {
        sid: FREMD.to_owned(),
        pid: 300,
    };
    assert_eq!(frage(&k, &b, &start("s-1", 301, "50301")), Antwort::Ok);
    let ende = "{\"op\":\"lauf_ende\",\"sitzung\":\"s-1\"}\n";
    assert_eq!(frage(&k, &b, ende), Antwort::Ok);
    // only the job of the other person ended (job 2); the run of the person stays
    assert_eq!(*k.system().beendet.lock().expect("beendet"), [2]);
    assert_eq!(
        frage(&k, &wer(ICH), &zustand("s-1")),
        Antwort::Zustand(Zustand::Offen)
    );
    assert_eq!(
        frage(&k, &b, &zustand("s-1")),
        Antwort::Fehler(Code::SitzungUnbekannt)
    );
    // the session name of the person stays taken for the person, but the other person can take it again
    assert_eq!(
        frage(&k, &wer(ICH), &start("s-1", AGENT, "50101,50102")),
        Antwort::Fehler(Code::SitzungBesteht)
    );
    assert_eq!(frage(&k, &b, &start("s-1", 301, "50301")), Antwort::Ok);
}

/// EP3 lifted (decision of the orchestrator, 11.12.2026): the core of every build makes the project with its block, and only
/// then a run can start. (alt: the delivered build refused `projekt_neu` with `dienst.intern` and no run could start.)
#[test]
fn projekt_neu_im_lieferbau_mit_sperre() {
    let k = Kern::neu(welt());
    let z = format!("{{\"op\":\"projekt_neu\",\"ordner\":\"{O}\"}}\n");
    assert_eq!(
        frage(&k, &wer(ICH), &z),
        Antwort::Projekt {
            sid: PROJEKT.to_owned()
        }
    );
    assert_eq!(k.system().sperren(PROJEKT), (1, 1));
    assert_eq!(k.system().helfer.lock().expect("helfer").liste, [PROJEKT]);
    lauf(&k);
}

/// Fail closed in place of EP3 (decision of the orchestrator, 11.12.2026): every way on which the lasting block of the SID does
/// not stand whole is a refusal, with no project in the table and without a line to the helper, so no exception. The ways: the
/// engine cannot be opened (`BFE` stopped), the lasting handle cannot start a transaction, the second filter fails (half pair),
/// the read back in the transaction finds no pair, and the lock of the engine stays busy. Counter check: without the check of
/// the result of [`System::sperre`] in `projekt_neu`, or without the read back of `wfp::sperre_anlegen`, a line reaches the
/// helper and this test is red.
#[test]
fn projekt_neu_ohne_sperre_lehnt_ab() {
    type Stellen = fn(&mut Probe);
    let wege: [(&str, Stellen, wfp::Schritt); 5] = [
        (
            "engine_fehlt",
            |w| w.engine_fehlt = true,
            wfp::Schritt::Engine,
        ),
        (
            "dauerhaft_kaputt",
            |w| w.engine.lock().expect("engine").dauerhaft_kaputt = true,
            wfp::Schritt::Beginn,
        ),
        (
            "halbes_paar",
            |w| w.engine.lock().expect("engine").scheitert_bei = Some(2),
            wfp::Schritt::SperreV6,
        ),
        (
            "rueckgelesen",
            |w| w.engine.lock().expect("engine").verschluckt = true,
            wfp::Schritt::Rueckgelesen,
        ),
        (
            "belegt",
            |w| w.engine.lock().expect("engine").belegt = 2,
            wfp::Schritt::Beginn,
        ),
    ];
    for (wie, stellen, schritt) in wege {
        let mut w = welt();
        stellen(&mut w);
        let k = kern(w);
        let (antwort, quelle) = frage_mit_quelle(&k, &wer(ICH), &projekt_neu(O));
        assert_eq!(antwort, INTERN, "{wie}");
        assert!(
            matches!(quelle, Some(Quelle::Engine(f)) if f.schritt == schritt),
            "{wie}: {quelle:?}"
        );
        assert_eq!(k.system().sperren(PROJEKT), (0, 0), "{wie}");
        let h = k.system().helfer.lock().expect("helfer");
        assert!(h.zeilen.is_empty(), "{wie}: the helper was asked");
        assert!(h.liste.is_empty(), "{wie}");
        drop(h);
        assert_eq!(
            frage(&k, &wer(ICH), &start("s-1", AGENT, "50101")),
            Antwort::Fehler(Code::ProjektUnbekannt),
            "{wie}"
        );
        assert!(k.system().jobs.lock().expect("jobs").is_empty(), "{wie}");
    }
}

/// Fail closed after the block: the block stands and the helper does not confirm `SETZE` (no answer, a server of the pipe that
/// is not the helper, another word). Each is a refusal, and the project does not enter the table.
#[test]
fn projekt_neu_ohne_bestaetigung_des_helfers_lehnt_ab() {
    type Stellen = fn(&mut Helfer);
    let wege: [(&str, Stellen, Antwort); 3] = [
        (
            "gestoppt",
            |h| h.gestoppt = true,
            Antwort::Fehler(Code::HelferFehlt),
        ),
        (
            "fremd",
            |h| h.fremd = true,
            Antwort::Fehler(Code::HelferFehlt),
        ),
        ("ablehnen", |h| h.ablehnen = true, INTERN),
    ];
    for (wie, stellen, soll) in wege {
        let w = welt();
        stellen(&mut w.helfer.lock().expect("helfer"));
        let k = kern(w);
        assert_eq!(frage(&k, &wer(ICH), &projekt_neu(O)), soll, "{wie}");
        assert_eq!(k.system().sperren(PROJEKT), (1, 1), "{wie}");
        assert!(
            k.system().helfer.lock().expect("helfer").liste.is_empty(),
            "{wie}"
        );
        assert_eq!(
            frage(&k, &wer(ICH), &start("s-1", AGENT, "50101")),
            Antwort::Fehler(Code::ProjektUnbekannt),
            "{wie}"
        );
    }
}

#[test]
fn ohne_job_oder_liste_intern_und_kein_eintrag() {
    // the process list cannot be read
    let k = kern(Probe::default());
    let z = format!("{{\"op\":\"projekt_neu\",\"ordner\":\"{O}\"}}\n");
    assert!(matches!(frage(&k, &wer(ICH), &z), Antwort::Projekt { .. }));
    let p = |w: Probe| {
        let k = kern(w);
        neu(&k, ICH);
        frage(&k, &wer(ICH), &start("s-1", AGENT, "50101"))
    };
    // the agent or the caller cannot be opened: no check, no run
    let mut w = welt();
    w.token.remove(&AGENT);
    assert_eq!(p(w), Antwort::Fehler(Code::ProzessFalsch));
    let mut w = welt();
    w.token.remove(&STARTER);
    assert_eq!(p(w), Antwort::Fehler(Code::ProzessFalsch));
    // a pid reused between the list and the handle
    let mut w = welt();
    w.token.insert(AGENT, token(ICH, Some(PROJEKT), 3001, true));
    assert_eq!(p(w), Antwort::Fehler(Code::ProzessFalsch));
    let mut w = welt();
    w.token.insert(STARTER, token(ICH, None, 2001, true));
    assert_eq!(p(w), Antwort::Fehler(Code::ProzessFalsch));
    // the agent of another person
    let mut w = welt();
    w.token
        .insert(AGENT, token(FREMD, Some(PROJEKT), 3000, true));
    assert_eq!(p(w), Antwort::Fehler(Code::ProzessFalsch));
    // the token of the agent cannot be opened (no `TOKEN_QUERY` for the service): no check, no run; the token of the caller is
    // never read (the service account cannot open it, measured), so neither a closed nor a foreign caller token changes the answer
    let mut w = welt();
    w.token.get_mut(&AGENT).expect("Agent").token_offen = false;
    assert_eq!(p(w), Antwort::Fehler(Code::ProzessFalsch));
    let mut w = welt();
    w.token.get_mut(&STARTER).expect("Starter").token_offen = false;
    assert_eq!(p(w), Antwort::Ok);
    let mut w = welt();
    w.token.insert(STARTER, token(FREMD, None, 2000, true));
    assert_eq!(p(w), Antwort::Ok);
    // the agent started before the caller (a pid of the caller reused)
    assert_eq!(
        p(mit_liste(welt(), AGENT, |e| e.start = 1999)),
        Antwort::Fehler(Code::ProzessFalsch)
    );
    // the agent or the caller is not in the list
    let mut w = welt();
    w.liste.retain(|e| e.pid != AGENT);
    assert_eq!(p(w), Antwort::Fehler(Code::ProzessFalsch));
    let mut w = welt();
    w.liste.retain(|e| e.pid != STARTER);
    assert_eq!(p(w), Antwort::Fehler(Code::ProzessFalsch));
}

#[test]
fn regel_4_im_einzelnen() {
    let p = |w: Probe, ports: &str| {
        let k = kern(w);
        neu(&k, ICH);
        frage(&k, &wer(ICH), &start("s-1", AGENT, ports))
    };
    let fremd = Antwort::Fehler(Code::PortFremd);
    assert_eq!(p(welt(), "50101,50102"), Antwort::Ok);
    // the parent of the caller is missing, of another person or started after the caller
    let mut w = welt();
    w.liste.retain(|e| e.pid != LAUF);
    assert_eq!(p(w, "50101"), fremd);
    assert_eq!(
        p(mit_liste(welt(), LAUF, |e| e.start = 2001), "50101"),
        fremd
    );
    // the parent and its listener start in the same tick: the listener is still after it
    assert_eq!(
        p(mit_liste(welt(), LAUF, |e| e.start = 1500), "50101"),
        Antwort::Ok
    );
    // a listener of another parent, of another person, without a user, or started in the same tick as its parent
    assert_eq!(p(mit_liste(welt(), 60, |e| e.eltern = 5), "50101"), fremd);
    assert_eq!(
        p(mit_liste(welt(), 60, |e| e.start = 1000), "50101"),
        Antwort::Ok
    );
    // a listener not in the list
    let mut w = welt();
    w.liste.retain(|e| e.pid != 60);
    assert_eq!(p(w, "50101"), fremd);
    // two listeners on v4: each must pass
    let mut w = welt();
    w.hoerer.insert(
        50101,
        Hoerer {
            v4: vec![60, 70],
            v6: vec![60],
        },
    );
    assert_eq!(p(w, "50101"), fremd);
    let mut w = welt();
    w.hoerer.insert(
        50101,
        Hoerer {
            v4: vec![],
            v6: vec![60],
        },
    );
    assert_eq!(p(w, "50101"), fremd);
    // one port of four fails: the whole request fails
    assert_eq!(p(welt(), "50101,50102,5432"), fremd);
}

/// Counter check `regel4_ohne_job`: a caller with "Lauf starten" as parent but in no job is refused, and no job is made.
#[test]
fn regel4_ohne_job() {
    let mut w = welt();
    w.token.insert(STARTER, token(ICH, None, 2000, false));
    let k = kern(w);
    neu(&k, ICH);
    assert_eq!(
        frage(&k, &wer(ICH), &start("s-1", AGENT, "50101")),
        Antwort::Fehler(Code::PortFremd)
    );
    assert!(k.system().jobs.lock().expect("jobs").is_empty());
}

/// A listener that lies in the job of a run that is `offen` is no forwarder (rule 4: "in keinem Job eines Laufs").
#[test]
fn ein_hoerer_im_job_eines_laufs_zaehlt_nicht() {
    let welt_63 = || {
        let mut w = welt();
        // 63 is a child of "Lauf starten" that listens on 50103; it lies in the job of every run made here
        w.liste.extend([eintrag(63, LAUF, 1800, false)]);
        w.hoerer.insert(50103, beide(63));
        w.im_job = vec![63];
        w
    };
    // without a run 63 passes the rule
    let k = kern(welt_63());
    neu(&k, ICH);
    assert_eq!(
        frage(&k, &wer(ICH), &start("s-2", 201, "50103")),
        Antwort::Ok
    );
    // in the job of run s-1 it does not
    let k = kern(welt_63());
    neu(&k, ICH);
    lauf(&k);
    assert_eq!(
        frage(&k, &wer(ICH), &start("s-2", 201, "50103")),
        Antwort::Fehler(Code::PortFremd)
    );
    // after the end of s-1 it passes again
    leeren(&k, 1);
    assert_eq!(
        frage(&k, &wer(ICH), &start("s-2", 201, "50103")),
        Antwort::Ok
    );
}

/// Counter check `breakaway_erlaubt`: the limits of the security job are exactly `KILL_ON_JOB_CLOSE`, without `BREAKAWAY_OK`
/// and `SILENT_BREAKAWAY_OK`.
#[test]
fn breakaway_erlaubt() {
    assert_eq!(JOB_GRENZEN, 0x2000);
    assert_eq!(JOB_GRENZEN & JOB_VERBOTEN, 0);
    assert_eq!(JOB_VERBOTEN, 0x800 | 0x1000);
}

/// Counter check `rechte_mit_vm_read`: the rights the service asks for hold none of `PROCESS_QUERY_INFORMATION`,
/// `PROCESS_VM_READ` and `PROCESS_DUP_HANDLE`.
#[test]
fn rechte_mit_vm_read() {
    assert_eq!(RECHTE_AGENT, 0x1101);
    assert_eq!(RECHTE_AUFRUFER, 0x0010_1000);
    assert_eq!(RECHTE_VERBOTEN, 0x400 | 0x10 | 0x40);
    assert_eq!(RECHTE_AGENT & RECHTE_VERBOTEN, 0);
    assert_eq!(RECHTE_AUFRUFER & RECHTE_VERBOTEN, 0);
}

/// Counter check `leer_ohne_bestaetigung`: the count 0 alone, without the message of the completion port, never gives `leer`;
/// nor does the message with a count above 0. `lauf_zustand` waits its time and answers `offen`.
#[test]
fn leer_ohne_bestaetigung() {
    let k = kern(welt());
    neu(&k, ICH);
    lauf(&k);
    *k.system().aktive.lock().expect("aktive") = Some(0);
    let vorher = Instant::now();
    assert_eq!(
        frage(&k, &wer(ICH), &zustand("s-1")),
        Antwort::Zustand(Zustand::Offen)
    );
    assert!(vorher.elapsed() >= ZUSTAND_WARTEN);
    assert_eq!(*k.system().schlaf.lock().expect("schlaf"), ZUSTAND_WARTEN);
    *k.system().aktive.lock().expect("aktive") = Some(1);
    k.null_gemeldet(1);
    assert_eq!(
        frage(&k, &wer(ICH), &zustand("s-1")),
        Antwort::Zustand(Zustand::Offen)
    );
    // the count is asked again while the run waits: at 0 the run is `leer`
    *k.system().aktive.lock().expect("aktive") = Some(0);
    assert_eq!(
        frage(&k, &wer(ICH), &zustand("s-1")),
        Antwort::Zustand(Zustand::Leer)
    );
}

#[test]
fn die_nachricht_kommt_waehrend_lauf_zustand_wartet() {
    let k = kern(welt());
    neu(&k, ICH);
    lauf(&k);
    *k.system().aktive.lock().expect("aktive") = Some(0);
    std::thread::scope(|s| {
        s.spawn(|| {
            std::thread::sleep(Duration::from_millis(200));
            k.null_gemeldet(1);
        });
        let vorher = Instant::now();
        assert_eq!(
            frage(&k, &wer(ICH), &zustand("s-1")),
            Antwort::Zustand(Zustand::Leer)
        );
        assert!(vorher.elapsed() < ZUSTAND_WARTEN, "{:?}", vorher.elapsed());
    });
}

#[test]
fn ohne_zaehler_schliesst_der_dienst_den_lauf() {
    let k = kern(welt());
    neu(&k, ICH);
    lauf(&k);
    *k.system().aktive.lock().expect("aktive") = None;
    k.null_gemeldet(1);
    assert_eq!(*k.system().beendet.lock().expect("beendet"), [1]);
    assert_eq!(
        frage(&k, &wer(ICH), &zustand("s-1")),
        Antwort::Zustand(Zustand::Geschlossen)
    );
}

/// Counter check `aufraeumen_haengt_an_pruefung`: when the caller of `lauf_start` ends, the service ends the run at once: its
/// job ends, its ports are free, and its entry goes (finding W6), so `lauf_zustand` says `dienst.sitzung_unbekannt`. A run
/// that is `leer` loses its entry the same way, without a second end of its job.
#[test]
fn aufraeumen_haengt_an_pruefung() {
    let k = kern(welt());
    neu(&k, ICH);
    lauf(&k);
    k.aufrufer_beendet(1);
    assert_eq!(*k.system().beendet.lock().expect("beendet"), [1]);
    assert_eq!(
        frage(&k, &wer(ICH), &zustand("s-1")),
        Antwort::Fehler(Code::SitzungUnbekannt)
    );
    // the ports of the run are free for another run
    assert_eq!(
        frage(&k, &wer(ICH), &start("s-2", 201, "50101")),
        Antwort::Ok
    );
    // a run that emptied by itself before its caller ended
    leeren(&k, 2);
    assert_eq!(
        frage(&k, &wer(ICH), &zustand("s-2")),
        Antwort::Zustand(Zustand::Leer)
    );
    k.aufrufer_beendet(2);
    assert_eq!(*k.system().beendet.lock().expect("beendet"), [1]);
    assert_eq!(
        frage(&k, &wer(ICH), &zustand("s-2")),
        Antwort::Fehler(Code::SitzungUnbekannt)
    );
    // an unknown run changes nothing
    k.aufrufer_beendet(9);
    assert_eq!(*k.system().beendet.lock().expect("beendet"), [1]);
}

/// Findings W-1 and H-1 of the review of the platform service (decision of the orchestrator, 01.12.2026): the caller must still
/// run at stage 12, and a watch that cannot start ends the run at once (fail closed), as the end of the caller does.
#[test]
fn aufrufer_ohne_wache() {
    let mut w = welt();
    w.token.get_mut(&STARTER).expect("Starter").lebt = false;
    let k = kern(w);
    neu(&k, ICH);
    assert_eq!(
        frage(&k, &wer(ICH), &start("s-1", AGENT, "50101")),
        Antwort::Fehler(Code::ProzessFalsch)
    );
    assert!(k.system().jobs.lock().expect("jobs").is_empty());
    let k = kern(Probe {
        wache_scheitert: true,
        ..welt()
    });
    neu(&k, ICH);
    assert_eq!(
        frage(&k, &wer(ICH), &start("s-1", AGENT, "50101")),
        Antwort::Ok
    );
    assert_eq!(*k.system().beendet.lock().expect("beendet"), [1]);
    assert_eq!(
        frage(&k, &wer(ICH), &zustand("s-1")),
        Antwort::Fehler(Code::SitzungUnbekannt)
    );
    // the port is free again
    assert_eq!(
        frage(&k, &wer(ICH), &start("s-2", 201, "50101")),
        Antwort::Ok
    );
}

/// `lauf_zustand` of a run that stays `offen` waits at most `ZUSTAND_WARTEN` for the confirmation of `leer`, then answers
/// `offen` (contract `dienst`, 21a point 13 (k)); never longer. The dummy sleeps only on its clock, so the request takes less
/// than 2.5 s also on a slow machine.
#[test]
fn lauf_zustand_wartet_hoechstens_eine_sekunde() {
    let k = kern(Probe {
        nur_uhr: true,
        ..welt()
    });
    neu(&k, ICH);
    lauf(&k);
    let vorher = Instant::now();
    assert_eq!(
        frage(&k, &wer(ICH), &zustand("s-1")),
        Antwort::Zustand(Zustand::Offen)
    );
    let schlaf = *k.system().schlaf.lock().expect("schlaf");
    assert!(schlaf >= ZUSTAND_WARTEN, "{schlaf:?}");
    assert!(
        schlaf < ZUSTAND_WARTEN + Duration::from_millis(100),
        "{schlaf:?}"
    );
    assert!(
        vorher.elapsed() < Duration::from_millis(2500),
        "{:?}",
        vorher.elapsed()
    );
}

/// The wait of `lauf_zustand` runs on the clock (decision of the orchestrator, 17.12.2026): on a slow machine each step of
/// 10 ms takes 50 ms, and the request ends after 1 s on the clock, after 20 steps instead of 100, and answers `offen`.
#[test]
fn lauf_zustand_endet_nach_der_uhr() {
    let k = kern(Probe {
        nur_uhr: true,
        nachlauf: Duration::from_millis(40),
        ..welt()
    });
    neu(&k, ICH);
    lauf(&k);
    let uhr = || *k.system().uhr.lock().expect("uhr");
    let schlaf = || *k.system().schlaf.lock().expect("schlaf");
    let (uhr_vorher, schlaf_vorher) = (uhr(), schlaf());
    let vorher = Instant::now();
    assert_eq!(
        frage(&k, &wer(ICH), &zustand("s-1")),
        Antwort::Zustand(Zustand::Offen)
    );
    let dauer = vorher.elapsed();
    let gewartet = uhr().checked_sub(uhr_vorher).expect("the clock runs on");
    let geschlafen = schlaf()
        .checked_sub(schlaf_vorher)
        .expect("the sleeps add up");
    // exactly 1 s on the clock of the dummy: never one step of 50 ms beyond it
    assert_eq!(
        gewartet, ZUSTAND_WARTEN,
        "{gewartet:?}, asleep {geschlafen:?}"
    );
    assert_eq!(geschlafen, Duration::from_millis(200), "{geschlafen:?}");
    assert!(dauer < Duration::from_millis(2500), "{dauer:?}");
}

/// EP3 lifted (decision of the orchestrator, 11.12.2026): `projekt_loeschen` runs in every build and stays fail closed without
/// the helper: the exception may stand, so stage 17. (alt: the delivered build refused it with `dienst.intern`.)
#[test]
fn spaetere_ops_bleiben_fail_closed() {
    let w = welt();
    w.helfer.lock().expect("helfer").gestoppt = true;
    let k = Kern::neu(w);
    let z = format!("{{\"op\":\"projekt_loeschen\",\"ordner\":\"{O}\"}}\n");
    assert_eq!(
        frage(&k, &wer(ICH), &z),
        Antwort::Fehler(Code::AusnahmeBleibt)
    );
}

fn peer_tcp(lokal: u16, fern: u16) -> String {
    format!("{{\"op\":\"peer\",\"tcp\":{{\"lokal\":{lokal},\"fern\":{fern}}}}}\n")
}

fn peer_pid(pid: u32) -> String {
    format!("{{\"op\":\"peer\",\"pid\":{pid}}}\n")
}

/// The answer of `peer` for the agent of the run s-1.
fn peer_ok() -> Antwort {
    Antwort::Peer {
        pid: AGENT,
        start: 3000,
        sid: PROJEKT.to_owned(),
        sitzung: "s-1".to_owned(),
    }
}

/// A core with the run s-1 of the person (agent 4242 in job 1).
fn mit_lauf_s1(w: Probe) -> K {
    let k = kern(w);
    neu(&k, ICH);
    lauf(&k);
    k
}

#[test]
fn peer_mit_tcp_und_pid() {
    let k = mit_lauf_s1(welt());
    let vorher = k.system().rechte.lock().expect("rechte").len();
    assert_eq!(frage(&k, &wer(ICH), &peer_tcp(41001, 50123)), peer_ok());
    assert_eq!(frage(&k, &wer(ICH), &peer_pid(AGENT)), peer_ok());
    // the tables are read twice for `tcp`, never for `pid`
    assert_eq!(*k.system().tcp_lesen.lock().expect("tcp_lesen"), 2);
    // the peer is opened with exactly these rights, never with a forbidden one
    let rechte = k.system().rechte.lock().expect("rechte")[vorher..].to_vec();
    assert_eq!(rechte, [(AGENT, RECHTE_PEER), (AGENT, RECHTE_PEER)]);
    assert_eq!(RECHTE_PEER & RECHTE_VERBOTEN, 0);
    // the list of the agent gives the service exactly `RECHTE_AGENT`: a right outside it fails to open the agent
    assert_eq!(RECHTE_PEER & !RECHTE_AGENT, 0);
    // a child of the agent in the job of the run is a peer of the run as well
    let mut w = welt();
    w.im_job = vec![4300];
    w.token.insert(4300, token(ICH, Some(PROJEKT), 3500, true));
    let k = mit_lauf_s1(w);
    assert_eq!(
        frage(&k, &wer(ICH), &peer_pid(4300)),
        Antwort::Peer {
            pid: 4300,
            start: 3500,
            sid: PROJEKT.to_owned(),
            sitzung: "s-1".to_owned()
        }
    );
}

/// The checks of `peer` on the handle and the run, with a child 4300 of the agent in the job of the run s-1 (way (C), decision
/// of the orchestrator, 01.12.2026): the handle, `STILL_ACTIVE`, the start time and the job; the token of a child is not read.
#[test]
fn peer_prueft_griff_und_lauf_beim_kind() {
    let p = |f: &dyn Fn(&mut Bild)| {
        let mut w = welt();
        w.im_job = vec![4300];
        let mut b = token(ICH, Some(PROJEKT), 3500, true);
        f(&mut b);
        w.token.insert(4300, b);
        let k = mit_lauf_s1(w);
        frage(&k, &wer(ICH), &peer_pid(4300))
    };
    let nein = Antwort::Fehler(Code::PeerUnbekannt);
    let kind = Antwort::Peer {
        pid: 4300,
        start: 3500,
        sid: PROJEKT.to_owned(),
        sitzung: "s-1".to_owned(),
    };
    assert_eq!(p(&|_| {}), kind);
    assert_eq!(p(&|b| b.lebt = false), nein);
    // started before the agent of the run (3000): not a process of the run
    assert_eq!(p(&|b| b.start = 2999), nein);
    assert!(matches!(
        p(&|b| b.start = 3000),
        Antwort::Peer { pid: 4300, .. }
    ));
    // the token of a child is not read: person and SID come from the run
    assert_eq!(p(&|b| b.token_offen = false), kind);
    assert_eq!(p(&|b| b.appcontainer = Some(ANDERES.to_owned())), kind);
    assert_eq!(p(&|b| b.nutzer = FREMD.to_owned()), kind);
    // a process that cannot be opened
    let k = mit_lauf_s1(welt());
    assert_eq!(frage(&k, &wer(ICH), &peer_pid(9999)), nein);
}

/// Counter check `peer_token_beim_agenten_fehlt`: the token is read for the agent of the run itself (its pid and start time); a
/// wrong `AppContainer` SID, another user or a token that cannot be read is `dienst.peer_unbekannt`.
#[test]
fn peer_token_beim_agenten_fehlt() {
    let p = |f: &dyn Fn(&mut Bild)| {
        let mut w = welt();
        let mut b = token(ICH, Some(PROJEKT), 3000, true);
        f(&mut b);
        w.token.insert(AGENT, b);
        // the token of the agent changes after `lauf_start`, which read it at stage 12
        let k = mit_lauf_s1(w);
        frage(&k, &wer(ICH), &peer_pid(AGENT))
    };
    let nein = Antwort::Fehler(Code::PeerUnbekannt);
    assert_eq!(p(&|_| {}), peer_ok());
    assert_eq!(p(&|b| b.spaeter = Some((Some(ANDERES), ICH, true))), nein);
    assert_eq!(p(&|b| b.spaeter = Some((None, ICH, true))), nein);
    assert_eq!(p(&|b| b.spaeter = Some((Some(PROJEKT), FREMD, true))), nein);
    assert_eq!(p(&|b| b.spaeter = Some((Some(PROJEKT), ICH, false))), nein);
    assert_eq!(
        p(&|b| b.spaeter = Some((Some(PROJEKT), ICH, true))),
        peer_ok()
    );
}

/// A child of the run that got the pid of the ended agent (the pid given anew within the job): its start time is not the one of
/// the agent, so it is a child, and its token is not read (the service cannot read the token of a child, measured 01.12.2026).
#[test]
fn peer_kind_mit_der_pid_des_agenten() {
    let mut w = welt();
    let mut b = token(ICH, Some(PROJEKT), 3500, true);
    b.token_offen = false;
    w.token.insert(AGENT, token(ICH, Some(PROJEKT), 3000, true));
    let k = mit_lauf_s1(w);
    // the agent ends, and a child of the run gets its pid
    k.system()
        .token_tausch
        .lock()
        .expect("token_tausch")
        .replace((AGENT, b));
    assert_eq!(
        frage(&k, &wer(ICH), &peer_pid(AGENT)),
        Antwort::Peer {
            pid: AGENT,
            start: 3500,
            sid: PROJEKT.to_owned(),
            sitzung: "s-1".to_owned(),
        }
    );
}

/// Counter check `peer_zwei_laeufe_angenommen` (way (C), condition (d)): a pid in the jobs of two runs must not be and is
/// `dienst.peer_unbekannt`; each agent alone in its job stays a peer of its run.
#[test]
fn peer_zwei_laeufe_angenommen() {
    let mut w = welt();
    // every job of the dummy holds 4300 besides its agent
    w.im_job = vec![4300];
    w.token.insert(4300, token(ICH, Some(PROJEKT), 3500, true));
    let k = kern(w);
    neu(&k, ICH);
    lauf(&k);
    assert!(matches!(
        frage(&k, &wer(ICH), &peer_pid(4300)),
        Antwort::Peer { pid: 4300, .. }
    ));
    lauf2(&k);
    let nein = Antwort::Fehler(Code::PeerUnbekannt);
    assert_eq!(frage(&k, &wer(ICH), &peer_pid(4300)), nein);
    assert_eq!(frage(&k, &wer(ICH), &peer_pid(AGENT)), peer_ok());
    assert!(matches!(
        frage(&k, &wer(ICH), &peer_pid(201)),
        Antwort::Peer { pid: 201, .. }
    ));
}

/// Counter check `peer_ohne_zweite_tabelle`: the owner of the connection is read again after the process is opened; another
/// owner, or none, is `dienst.peer_unbekannt`.
#[test]
fn peer_ohne_zweite_tabelle() {
    let p = |folge: Vec<Vec<u32>>| {
        let w = welt();
        let k = mit_lauf_s1(w);
        *k.system().tcp_folge.lock().expect("tcp_folge") = folge;
        frage(&k, &wer(ICH), &peer_tcp(41001, 50123))
    };
    let nein = Antwort::Fehler(Code::PeerUnbekannt);
    assert_eq!(p(vec![vec![AGENT], vec![AGENT]]), peer_ok());
    assert_eq!(p(vec![vec![AGENT], vec![4243]]), nein);
    assert_eq!(p(vec![vec![AGENT], vec![]]), nein);
    assert_eq!(p(vec![vec![AGENT], vec![AGENT, 4243]]), nein);
    // two different owners in the first read, or none
    assert_eq!(p(vec![vec![AGENT, 4243]]), nein);
    assert_eq!(p(vec![vec![]]), nein);
    // the same owner twice (a row in V4 and in V6) is one owner
    assert_eq!(p(vec![vec![AGENT, AGENT], vec![AGENT]]), peer_ok());
}

/// Counter check `peer_seiten_vertauscht_angenommen`: `lokal` is the port of the caller; with the sides swapped the service finds
/// the row of the caller itself, whose owner is in no job of a run.
#[test]
fn peer_seiten_vertauscht_angenommen() {
    let k = mit_lauf_s1(welt());
    assert_eq!(frage(&k, &wer(ICH), &peer_tcp(41001, 50123)), peer_ok());
    assert_eq!(
        frage(&k, &wer(ICH), &peer_tcp(50123, 41001)),
        Antwort::Fehler(Code::PeerUnbekannt)
    );
}

/// Counter check `peer_ohne_job_angenommen`: a process of the project and of the person, alive, with a readable token, but in
/// no job of a run, is no peer; neither is the agent of a run that is no longer `offen`.
#[test]
fn peer_ohne_job_angenommen() {
    let mut w = welt();
    w.token.insert(4400, token(ICH, Some(PROJEKT), 3500, false));
    let k = mit_lauf_s1(w);
    let nein = Antwort::Fehler(Code::PeerUnbekannt);
    assert_eq!(frage(&k, &wer(ICH), &peer_pid(4400)), nein);
    assert_eq!(frage(&k, &wer(ICH), &peer_pid(AGENT)), peer_ok());
    leeren(&k, 1);
    assert_eq!(frage(&k, &wer(ICH), &peer_pid(AGENT)), nein);
}

/// Counter check `peer_fremde_person_angenommen`: the peer lies in the job of a run of another person; the caller gets
/// `dienst.peer_unbekannt`, for the agent and for a child of it.
#[test]
fn peer_fremde_person_angenommen() {
    let k = mit_lauf_s1(welt());
    let nein = Antwort::Fehler(Code::PeerUnbekannt);
    assert_eq!(frage(&k, &wer(FREMD), &peer_pid(AGENT)), nein);
    assert_eq!(frage(&k, &wer(FREMD), &peer_tcp(41001, 50123)), nein);
    assert_eq!(frage(&k, &wer(ICH), &peer_pid(AGENT)), peer_ok());
    // a child in the job of the run of the person is no peer for another person either
    let mut w = welt();
    w.im_job = vec![4300];
    w.token.insert(4300, token(ICH, Some(PROJEKT), 3500, true));
    let k = mit_lauf_s1(w);
    assert_eq!(frage(&k, &wer(FREMD), &peer_pid(4300)), nein);
    assert!(matches!(
        frage(&k, &wer(ICH), &peer_pid(4300)),
        Antwort::Peer { pid: 4300, .. }
    ));
}

/// Counter check `peer_wartet_hinter_sperre` (risk R-P1): while `lauf_start` of another thread waits 3 s for the system, 200
/// `peer` at the same time each answer within 500 ms.
#[test]
fn peer_wartet_hinter_sperre() {
    let k = mit_lauf_s1(welt());
    *k.system().langsam.lock().expect("langsam") = Duration::from_secs(3);
    let frist = Duration::from_millis(500);
    std::thread::scope(|s| {
        let start = s.spawn(|| frage(&k, &wer(ICH), &start("s-2", 201, "50201")));
        // the start is inside its slow read of the process list
        std::thread::sleep(Duration::from_millis(200));
        let fragen: Vec<_> = (0..200)
            .map(|i| {
                let k = &k;
                s.spawn(move || {
                    let vorher = Instant::now();
                    let z = if i % 2 == 0 {
                        peer_pid(AGENT)
                    } else {
                        peer_tcp(41001, 50123)
                    };
                    let a = frage(k, &wer(ICH), &z);
                    (a, vorher.elapsed())
                })
            })
            .collect();
        for f in fragen {
            let (a, dauer) = f.join().expect("Faden");
            assert_eq!(a, peer_ok());
            assert!(dauer < frist, "peer nach {dauer:?}");
        }
        assert_eq!(start.join().expect("Faden"), Antwort::Ok);
    });
}

fn projekt_neu(ordner: &str) -> String {
    format!("{{\"op\":\"projekt_neu\",\"ordner\":\"{ordner}\"}}\n")
}

/// Counter check `projekt_ohne_grenze` (finding K2): a person makes at most `PROJEKTE_JE_PERSON` projects; one more is
/// `dienst.grenze` and changes nothing, a project the person has already still answers, and another person is not counted.
#[test]
fn projekt_ohne_grenze() {
    let k = kern(welt());
    let ordner = |i: usize| format!("{i:064x}");
    // the number of the contract (Nachtrag 01.12.2026, K2)
    for i in 0..32 {
        assert!(matches!(
            frage(&k, &wer(ICH), &projekt_neu(&ordner(i))),
            Antwort::Projekt { .. }
        ));
    }
    let mehr = projekt_neu(&ordner(32));
    assert_eq!(frage(&k, &wer(ICH), &mehr), Antwort::Fehler(Code::Grenze));
    assert!(matches!(
        frage(&k, &wer(ICH), &projekt_neu(&ordner(0))),
        Antwort::Projekt { .. }
    ));
    assert!(matches!(
        frage(&k, &wer(FREMD), &mehr),
        Antwort::Projekt { .. }
    ));
    // after `projekt_loeschen` of one project there is room for one more
    let weg = format!(
        "{{\"op\":\"projekt_loeschen\",\"ordner\":\"{}\"}}\n",
        ordner(1)
    );
    assert_eq!(frage(&k, &wer(ICH), &weg), Antwort::Ok);
    assert!(matches!(
        frage(&k, &wer(ICH), &mehr),
        Antwort::Projekt { .. }
    ));
    assert_eq!(
        frage(&k, &wer(ICH), &projekt_neu(&ordner(1))),
        Antwort::Fehler(Code::Grenze)
    );
}

/// Counter check `loeschen_fremder_schluessel` (finding K2): `projekt_loeschen` with the raw key of the project of another
/// person removes nothing of it; only the own project goes, and not while a run of the person in it is `offen`.
#[test]
fn loeschen_fremder_schluessel() {
    let k = kern(welt());
    neu(&k, ICH);
    let weg = format!("{{\"op\":\"projekt_loeschen\",\"ordner\":\"{O}\"}}\n");
    assert_eq!(frage(&k, &wer(FREMD), &weg), Antwort::Ok);
    lauf(&k);
    // a run of the other person in a folder with the same key does not stop the person
    assert_eq!(frage(&k, &wer(FREMD), &weg), Antwort::Ok);
    assert_eq!(frage(&k, &wer(ICH), &weg), Antwort::Fehler(Code::LaufLebt));
    assert_eq!(
        frage(
            &k,
            &wer(ICH),
            "{\"op\":\"lauf_ende\",\"sitzung\":\"s-1\"}\n"
        ),
        Antwort::Ok
    );
    assert_eq!(frage(&k, &wer(ICH), &weg), Antwort::Ok);
    assert_eq!(
        frage(&k, &wer(ICH), &start("s-1", AGENT, "50101,50102")),
        Antwort::Fehler(Code::ProjektUnbekannt)
    );
}

/// Counter check `fremde_capability_angenommen`: the agent carries exactly the capability `werkbankEinschluss` and the one of
/// its run, in this order; none, another one or one more is refused.
#[test]
fn fremde_capability_angenommen() {
    let p = |faehig: &[&str]| {
        let mut w = welt();
        w.token.get_mut(&AGENT).expect("Agent").faehigkeiten =
            faehig.iter().map(|s| (*s).to_owned()).collect();
        let k = kern(w);
        neu(&k, ICH);
        frage(&k, &wer(ICH), &start("s-1", AGENT, "50101"))
    };
    let falsch = Antwort::Fehler(Code::ProzessFalsch);
    assert_eq!(p(&[FAEHIG, LAUF_FAEHIG]), Antwort::Ok);
    assert_eq!(p(&[FAEHIG]), falsch);
    assert_eq!(p(&[]), falsch);
    assert_eq!(p(&[FREMD_FAEHIG]), falsch);
    assert_eq!(p(&[FAEHIG, FREMD_FAEHIG]), falsch);
    assert_eq!(p(&[LAUF_FAEHIG, FAEHIG]), falsch);
    assert_eq!(p(&[FAEHIG, LAUF_FAEHIG, FREMD_FAEHIG]), falsch);
    assert_eq!(p(&[FAEHIG, FAEHIG]), falsch);
    assert_eq!(plattform::kern::FAEHIGKEIT, "werkbankEinschluss");
}

/// Counter check `lauf_capability_fremd_angenommen` (way "Capability je Lauf", decision of the orchestrator, 01.12.2026): the
/// capability of the run is the one of the person and the session of the request; the capability of another session or of another
/// person is refused.
#[test]
fn lauf_capability_fremd_angenommen() {
    let p = |lauf: &str| {
        let mut w = Probe {
            lauf_streng: true,
            ..welt()
        };
        w.token.get_mut(&AGENT).expect("Agent").faehigkeiten =
            vec![FAEHIG.to_owned(), lauf.to_owned()];
        let k = kern(w);
        neu(&k, ICH);
        frage(&k, &wer(ICH), &start("s-1", AGENT, "50101"))
    };
    let falsch = Antwort::Fehler(Code::ProzessFalsch);
    assert_eq!(p("cap:werkbankLauf.S-1-5-21-1-2-3-1001.s-1"), Antwort::Ok);
    assert_eq!(p("cap:werkbankLauf.S-1-5-21-1-2-3-1001.s-2"), falsch);
    assert_eq!(p("cap:werkbankLauf.S-1-5-21-1-2-3-1002.s-1"), falsch);
    assert_eq!(p("cap:werkbankLauf.s-1"), falsch);
    assert_eq!(p("cap:"), falsch);
    assert_eq!(
        plattform::kern::lauf_faehigkeit(
            ICH,
            &plattform::Sitzung::aus_text("s-1").expect("Sitzung")
        ),
        "werkbankLauf.S-1-5-21-1-2-3-1001.s-1"
    );
}

/// The rule for "angehalten" (decision of the orchestrator, 30.11.2026): the check waits only while the thread of the agent stands
/// before its first run, at most 500 ms; any other state is refused at once (counter check `wiederholung_bei_gelaufenem`).
#[test]
fn angehalten_warten_nur_vor_dem_ersten_lauf() {
    let p = |zahl: usize, vor: bool| {
        let w = welt();
        *w.vorlauf.lock().expect("vorlauf") = (zahl, vor);
        let k = kern(w);
        neu(&k, ICH);
        let a = frage(&k, &wer(ICH), &start("s-1", AGENT, "50101"));
        let s = *k.system().schlaf.lock().expect("schlaf");
        (a, s)
    };
    let falsch = Antwort::Fehler(Code::ProzessFalsch);
    // before the first run: the check waits and passes
    assert_eq!(p(3, true), (Antwort::Ok, Duration::from_millis(30)));
    assert_eq!(p(0, true), (Antwort::Ok, Duration::ZERO));
    // another state (a thread that ran, also one that suspended itself): refused at once, no wait
    assert_eq!(p(3, false), (falsch.clone(), Duration::ZERO));
    // the wait ends after 500 ms, fail closed
    let (a, s) = p(1000, true);
    assert_eq!(a, falsch);
    assert_eq!(s, ANGEHALTEN_WARTEN);
    // before the suspension, but the loader ran: refused at once, no wait (decision of the orchestrator, 01.12.2026)
    let gelaufen = Probe {
        lader: Lader::Gelaufen,
        ..welt()
    };
    *gelaufen.vorlauf.lock().expect("vorlauf") = (3, true);
    let kern_gelaufen = kern(gelaufen);
    neu(&kern_gelaufen, ICH);
    assert_eq!(
        frage(&kern_gelaufen, &wer(ICH), &start("s-1", AGENT, "50101")),
        falsch
    );
    assert_eq!(
        *kern_gelaufen.system().schlaf.lock().expect("schlaf"),
        Duration::ZERO
    );
}

/// `PEB.Ldr` (decision of the orchestrator, 01.12.2026): the run starts only when the loader of the agent never ran and the field
/// can be read; the user time is no criterion. Each check reads the field once per read of the list and once at the end.
#[test]
fn lader_des_agenten() {
    let p = |welt_: Probe| {
        let kern_ = kern(welt_);
        neu(&kern_, ICH);
        let antwort = frage(&kern_, &wer(ICH), &start("s-1", AGENT, "50101"));
        let gelesen = *kern_.system().lader_lesen.lock().expect("lader_lesen");
        (antwort, gelesen)
    };
    let falsch = Antwort::Fehler(Code::ProzessFalsch);
    assert_eq!(p(welt()), (Antwort::Ok, 1));
    assert_eq!(
        p(Probe {
            lader: Lader::Gelaufen,
            ..welt()
        }),
        (falsch.clone(), 1)
    );
    assert_eq!(
        p(Probe {
            lader: Lader::Unlesbar,
            ..welt()
        }),
        (falsch.clone(), 1)
    );
    // another process under the pid (another start time): no answer from the field, refused
    let mut andere = welt();
    if let Some(bild) = andere.token.get_mut(&AGENT) {
        bild.start += 1;
    }
    assert_eq!(p(andere).0, falsch);
    // waiting before the suspension reads the field each round: 3 rounds, then the check at the end
    let vorher = welt();
    *vorher.vorlauf.lock().expect("vorlauf") = (3, true);
    assert_eq!(p(vorher), (Antwort::Ok, 4));
}

/// "Lauf starten" started after the caller (its pid reused): refused by the parent alone, also when the listeners started after it.
#[test]
fn eltern_nach_dem_aufrufer_gestartet() {
    let mut w = mit_liste(welt(), LAUF, |e| e.start = 2001);
    for e in &mut w.liste {
        if [60, 61].contains(&e.pid) {
            e.start = 2100;
        }
    }
    let k = kern(w);
    neu(&k, ICH);
    assert_eq!(
        frage(&k, &wer(ICH), &start("s-1", AGENT, "50101,50102")),
        Antwort::Fehler(Code::PortFremd)
    );
}

/// Stage 12 freshness (decision of the orchestrator, 02.12.2026, G5 OPEN 2): the agent whose one thread was made long after the process
/// but whose six I/O counters are 0 is not refused for it (the distance is no threshold any more).
#[test]
fn stufe12_nimmt_den_spaeten_faden_ohne_io() {
    let w = mit_liste(welt(), AGENT, |e| e.faden_start = e.start + 50_000);
    let k = kern(w);
    neu(&k, ICH);
    assert_eq!(
        frage(&k, &wer(ICH), &start("s-1", AGENT, "50101,50102")),
        Antwort::Ok
    );
    assert!(k.system().protokoll.lock().expect("protokoll").is_empty());
}

/// Stage 12: the agent with an I/O counter above 0 (a forger that ran the loader) is refused, and the measured values go to the
/// protocol line.
#[test]
fn stufe12_weist_die_io_ab() {
    let w = mit_liste(welt(), AGENT, |e| e.faden_start = e.start + 50_000);
    let k = kern(w);
    *k.system().io.lock().expect("io") = [15, 0, 3, 40_960, 0, 200];
    *k.system().zyklen.lock().expect("zyklen") = 8_500_000;
    neu(&k, ICH);
    assert_eq!(
        frage(&k, &wer(ICH), &start("s-1", AGENT, "50101,50102")),
        Antwort::Fehler(Code::ProzessFalsch)
    );
    assert_eq!(
        *k.system().protokoll.lock().expect("protokoll"),
        [(
            Kennzahlen {
                io: Some([15, 0, 3, 40_960, 0, 200]),
                zyklen: Some(8_500_000),
            },
            50_000,
            1
        )]
    );
}

/// Stage 12: many cycles alone are no rejection any more (no threshold); the counters decide.
#[test]
fn stufe12_nimmt_hohe_zyklen_ohne_io() {
    let k = kern(welt());
    *k.system().zyklen.lock().expect("zyklen") = 8_500_000;
    neu(&k, ICH);
    assert_eq!(
        frage(&k, &wer(ICH), &start("s-1", AGENT, "50101,50102")),
        Antwort::Ok
    );
}

/// Stage 12: a failed counter query is fail closed (`dienst.prozess_falsch`); the protocol line carries the other values.
#[test]
fn stufe12_io_fehler_ist_fail_closed() {
    let mut w = welt();
    w.io_fehler = true;
    let k = kern(w);
    neu(&k, ICH);
    assert_eq!(
        frage(&k, &wer(ICH), &start("s-1", AGENT, "50101,50102")),
        Antwort::Fehler(Code::ProzessFalsch)
    );
    assert_eq!(
        *k.system().protokoll.lock().expect("protokoll"),
        [(
            Kennzahlen {
                io: None,
                zyklen: Some(0),
            },
            0,
            1
        )]
    );
}

fn ende(sitzung: &str) -> String {
    format!("{{\"op\":\"lauf_ende\",\"sitzung\":\"{sitzung}\"}}\n")
}

fn loeschen() -> String {
    format!("{{\"op\":\"projekt_loeschen\",\"ordner\":\"{O}\"}}\n")
}

/// One way a run ends, by name.
type Ende = (&'static str, fn(&K));

/// Point 5 of the addendum: every end of a run takes exactly its permissions, over their keys, and the block stays: `lauf_ende`,
/// the emptying of its job, the service closing the job itself, and the end of its caller.
#[test]
fn erlaubnis_faellt_mit_jedem_ende_des_laufs() {
    let enden: [Ende; 4] = [
        ("lauf_ende", |k| {
            assert_eq!(frage(k, &wer(ICH), &ende("s-1")), Antwort::Ok);
        }),
        ("leer", |k| leeren(k, 1)),
        ("geschlossen", |k| schliessen(k, 1)),
        ("aufrufer", |k| k.aufrufer_beendet(1)),
    ];
    for (wie, f) in enden {
        let k = kern(welt());
        neu(&k, ICH);
        lauf(&k);
        lauf2(&k);
        assert_eq!(
            k.system().erlaubnisse(),
            [50101, 50101, 50102, 50102, 50201, 50201],
            "{wie}"
        );
        f(&k);
        assert_eq!(k.system().erlaubnisse(), [50201, 50201], "{wie}");
        assert_eq!(k.system().sperren(PROJEKT), (1, 1), "{wie}");
        // a second message of the same end takes nothing more
        k.null_gemeldet(1);
        k.aufrufer_beendet(1);
        assert_eq!(k.system().erlaubnisse(), [50201, 50201], "{wie}");
    }
}

/// Point 4 of the addendum: the job cannot be made after the permissions stand; they are taken again, and no run arises.
#[test]
fn erlaubnis_zurueck_ohne_job() {
    let mut w = welt();
    w.job_scheitert = true;
    let k = kern(w);
    neu(&k, ICH);
    assert_eq!(
        frage(&k, &wer(ICH), &start("s-1", AGENT, "50101,50102")),
        Antwort::Fehler(Code::Intern)
    );
    assert_eq!(k.system().erlaubnisse(), [0_u16; 0]);
    assert_eq!(
        frage(&k, &wer(ICH), &zustand("s-1")),
        Antwort::Fehler(Code::SitzungUnbekannt)
    );
}

/// Point 8 of the addendum: a busy lock of the engine is tried once more after 200 ms; the second attempt may succeed. The same
/// holds for the permissions of a run.
#[test]
fn belegte_engine_einmal_wiederholt() {
    let k = kern(welt());
    k.system().engine.lock().expect("engine").belegt = 1;
    neu(&k, ICH);
    assert_eq!(k.system().engine.lock().expect("engine").beginne, (2, 0));
    assert_eq!(k.system().sperren(PROJEKT), (1, 1));
    k.system().engine.lock().expect("engine").belegt = 1;
    lauf(&k);
    assert_eq!(k.system().erlaubnisse(), [50101, 50101, 50102, 50102]);
    // twice busy is `dienst.intern`, and no run
    k.system().engine.lock().expect("engine").belegt = 2;
    assert_eq!(
        frage(&k, &wer(ICH), &start("s-2", 201, "50201")),
        Antwort::Fehler(Code::Intern)
    );
    assert_eq!(k.system().erlaubnisse(), [50101, 50101, 50102, 50102]);
    // the wait between the attempts went through the system part
    assert!(*k.system().schlaf.lock().expect("schlaf") >= wfp::WIEDERHOLUNG * 2);
}

/// Point 6 of the addendum, review H-5: the service never trusts the answer `OK entfernt` alone. A helper that answers it and
/// does not remove, and a list the service cannot read, are `dienst.ausnahme_bleibt`; the block and the project stay.
#[test]
fn loeschen_liest_die_liste_selbst_nach() {
    for luegt in [true, false] {
        let k = kern(welt());
        neu(&k, ICH);
        {
            let mut h = k.system().helfer.lock().expect("helfer");
            h.luegt = luegt;
            h.unlesbar = !luegt;
        }
        assert_eq!(
            frage(&k, &wer(ICH), &loeschen()),
            Antwort::Fehler(Code::AusnahmeBleibt),
            "luegt {luegt}"
        );
        assert_eq!(k.system().sperren(PROJEKT), (1, 1), "luegt {luegt}");
        {
            let mut h = k.system().helfer.lock().expect("helfer");
            h.luegt = false;
            h.unlesbar = false;
        }
        // the project stays: a run can start, and a later delete succeeds
        lauf(&k);
        assert_eq!(frage(&k, &wer(ICH), &ende("s-1")), Antwort::Ok);
        assert_eq!(frage(&k, &wer(ICH), &loeschen()), Antwort::Ok);
        assert_eq!(k.system().sperren(PROJEKT), (0, 0));
        assert_eq!(k.system().helfer.lock().expect("helfer").liste, [""; 0]);
    }
}

/// Point 6 of the addendum: the order of `projekt_loeschen` is the helper first, then the read of the list, then the block; a
/// block that is gone already is success, and a failed delete of the block is `dienst.intern` with the block standing.
#[test]
fn loeschen_reihenfolge_und_wiederholung() {
    let k = kern(welt());
    neu(&k, ICH);
    k.system().engine.lock().expect("engine").dauerhaft_kaputt = true;
    assert_eq!(
        frage(&k, &wer(ICH), &loeschen()),
        Antwort::Fehler(Code::Intern)
    );
    // the exception went first, the block stays: never an exception without a block
    assert_eq!(k.system().helfer.lock().expect("helfer").liste, [""; 0]);
    assert_eq!(k.system().sperren(PROJEKT), (1, 1));
    k.system().engine.lock().expect("engine").dauerhaft_kaputt = false;
    assert_eq!(frage(&k, &wer(ICH), &loeschen()), Antwort::Ok);
    assert_eq!(frage(&k, &wer(ICH), &loeschen()), Antwort::Ok);
    let h = k.system().helfer.lock().expect("helfer");
    assert_eq!(
        h.zeilen,
        [
            format!("SETZE {PROJEKT}"),
            format!("ENTFERNE {PROJEKT}"),
            format!("ENTFERNE {PROJEKT}"),
            format!("ENTFERNE {PROJEKT}"),
        ]
    );
}

/// Point 5 of the addendum: a delete of a permission that fails does not stop the end of the run; the rest goes with the next
/// `projekt_loeschen` of the project.
#[test]
fn erlaubnis_rest_geht_mit_projekt_loeschen() {
    let k = kern(welt());
    neu(&k, ICH);
    lauf(&k);
    k.system().engine.lock().expect("engine").dynamisch_kaputt = true;
    assert_eq!(frage(&k, &wer(ICH), &ende("s-1")), Antwort::Ok);
    assert_eq!(*k.system().beendet.lock().expect("beendet"), [1]);
    assert_eq!(k.system().erlaubnisse(), [50101, 50101, 50102, 50102]);
    assert_eq!(
        *k.system().ereignisse.lock().expect("ereignisse"),
        [bleibt("lauf_ende", 4)]
    );
    // while the engine fails, the delete of the project fails before the helper is asked
    assert_eq!(
        frage(&k, &wer(ICH), &loeschen()),
        Antwort::Fehler(Code::Intern)
    );
    assert_eq!(k.system().helfer.lock().expect("helfer").liste, [PROJEKT]);
    k.system().engine.lock().expect("engine").dynamisch_kaputt = false;
    assert_eq!(frage(&k, &wer(ICH), &loeschen()), Antwort::Ok);
    assert_eq!(k.system().erlaubnisse(), [0_u16; 0]);
    assert_eq!(k.system().sperren(PROJEKT), (0, 0));
}

/// The line of event 130 in the dummy: a warning with `anlass` and `rest`, the code of the failed start of the transaction over
/// handle B.
fn bleibt(anlass: &str, rest: usize) -> Ereignis {
    Ereignis {
        id: 130,
        schwere: Schwere::Warnung,
        text: format!("erlaubnis_bleibt anlass={anlass} rest={rest} fehler=0x80070005"),
    }
}

/// Point 22 of the addendum: the emptying of the job is the second end of a run that writes event 130, with `job_leer`. A later
/// `lauf_ende` of the same run and a second message write nothing more: at most one line per run.
#[test]
fn erlaubnis_bleibt_beim_leeren_des_jobs_einmal() {
    let k = kern(welt());
    neu(&k, ICH);
    lauf(&k);
    k.system().engine.lock().expect("engine").dynamisch_kaputt = true;
    leeren(&k, 1);
    assert_eq!(
        frage(&k, &wer(ICH), &zustand("s-1")),
        Antwort::Zustand(Zustand::Leer)
    );
    assert_eq!(
        *k.system().ereignisse.lock().expect("ereignisse"),
        [bleibt("job_leer", 4)]
    );
    k.null_gemeldet(1);
    let _ = frage(&k, &wer(ICH), &ende("s-1"));
    k.null_gemeldet(1);
    k.aufrufer_beendet(1);
    assert_eq!(k.system().ereignisse.lock().expect("ereignisse").len(), 1);
    assert_eq!(k.system().erlaubnisse(), [50101, 50101, 50102, 50102]);
}

/// Point 22 of the addendum: the line comes only when a delete fails. Every end of a run with a working engine writes nothing,
/// and so does an end that the contract gives no `anlass`.
#[test]
fn erlaubnis_bleibt_nur_wenn_das_loeschen_scheitert() {
    let enden: [Ende; 4] = [
        ("lauf_ende", |k| {
            assert_eq!(frage(k, &wer(ICH), &ende("s-1")), Antwort::Ok);
        }),
        ("leer", |k| leeren(k, 1)),
        ("geschlossen", |k| schliessen(k, 1)),
        ("aufrufer", |k| k.aufrufer_beendet(1)),
    ];
    for (wie, f) in enden {
        let k = kern(welt());
        neu(&k, ICH);
        lauf(&k);
        f(&k);
        assert_eq!(k.system().erlaubnisse(), [0_u16; 0], "{wie}");
        assert!(
            k.system().ereignisse.lock().expect("ereignisse").is_empty(),
            "{wie}"
        );
    }
}

/// Point 22 of the addendum: the flood brake does not hold the line. Seven runs whose delete fails, one more than the cap of a
/// code, write seven lines, one per run.
#[test]
fn erlaubnis_bleibt_ohne_flutbremse() {
    let k = kern(welt());
    neu(&k, ICH);
    for n in 0..7 {
        k.system().engine.lock().expect("engine").dynamisch_kaputt = false;
        lauf(&k);
        k.system().engine.lock().expect("engine").dynamisch_kaputt = true;
        assert_eq!(frage(&k, &wer(ICH), &ende("s-1")), Antwort::Ok, "{n}");
    }
    assert_eq!(
        *k.system().ereignisse.lock().expect("ereignisse"),
        vec![bleibt("lauf_ende", 4); 7]
    );
}

/// The check at the start of the service (O-2, point 17 of the addendum) runs before the first `lauf_start` and, once green,
/// never again; red, it runs again at the next `lauf_start` until it is green. A project without an exception needs no check.
#[test]
fn startpruefung_einmal_gruen() {
    let k = kern(welt());
    neu(&k, ICH);
    k.system().sperre_weg(PROJEKT).expect("block away");
    k.system().engine.lock().expect("engine").dauerhaft_kaputt = true;
    for _ in 0..2 {
        assert_eq!(
            frage(&k, &wer(ICH), &start("s-1", AGENT, "50101,50102")),
            Antwort::Fehler(Code::Intern)
        );
    }
    assert_eq!(k.system().helfer.lock().expect("helfer").gelesen, 2);
    k.system().engine.lock().expect("engine").dauerhaft_kaputt = false;
    lauf(&k);
    assert_eq!(k.system().sperren(PROJEKT), (1, 1));
    // green once: the block is gone again, and the next run does not look
    k.system().sperre_weg(PROJEKT).expect("block away");
    lauf2(&k);
    assert_eq!(k.system().helfer.lock().expect("helfer").gelesen, 3);
    assert_eq!(k.system().sperren(PROJEKT), (0, 0));
}

/// The check at the start: a list that cannot be read is fail closed; a project whose SID is not in the list gets no block.
#[test]
fn startpruefung_liste_und_fremde_sid() {
    let k = kern(welt());
    neu(&k, ICH);
    k.system().helfer.lock().expect("helfer").unlesbar = true;
    assert_eq!(
        frage(&k, &wer(ICH), &start("s-1", AGENT, "50101,50102")),
        Antwort::Fehler(Code::Intern)
    );
    // the list holds only another SID: the block of the project is not laid again
    {
        let mut h = k.system().helfer.lock().expect("helfer");
        h.unlesbar = false;
        h.liste = vec![ANDERES.to_owned()];
    }
    k.system().sperre_weg(PROJEKT).expect("block away");
    lauf(&k);
    assert_eq!(k.system().sperren(PROJEKT), (0, 0));
    assert_eq!(k.system().sperren(ANDERES), (0, 0));
}

/// E-9 and point 9 of the addendum: while `projekt_neu` waits 1.5 s for the helper, `peer`, `lauf_start` and `lauf_ende` answer
/// within 500 ms each: no lock of the state is held during the call of the helper. (`lauf_zustand` of an `offen` run waits 1 s
/// for the confirmation of `leer` by design and is not in the list.)
#[test]
fn peer_antwortet_waehrend_des_helfers() {
    let k = mit_lauf_s1(welt());
    k.system().helfer.lock().expect("helfer").dauer = Duration::from_millis(1500);
    let frist = Duration::from_millis(500);
    std::thread::scope(|s| {
        let neu_faden = s.spawn(|| frage(&k, &wer(ICH), &projekt_neu(O)));
        std::thread::sleep(Duration::from_millis(200));
        for z in [
            peer_pid(AGENT),
            peer_tcp(41001, 50123),
            start("s-2", 201, "50201"),
            ende("s-2"),
        ] {
            let vorher = Instant::now();
            let a = frage(&k, &wer(ICH), &z);
            let dauer = vorher.elapsed();
            assert!(!matches!(a, Antwort::Fehler(_)), "{z}: {a:?}");
            assert!(dauer < frist, "{z} nach {dauer:?}");
        }
        assert!(matches!(
            neu_faden.join().expect("Faden"),
            Antwort::Projekt { .. }
        ));
    });
}

/// A project deleted while `lauf_start` reads the process list (without the lock) starts no run: no permission, no job.
#[test]
fn projekt_weg_waehrend_lauf_start() {
    let k = kern(welt());
    neu(&k, ICH);
    *k.system().langsam.lock().expect("langsam") = Duration::from_millis(600);
    std::thread::scope(|s| {
        let start = s.spawn(|| frage(&k, &wer(ICH), &start("s-1", AGENT, "50101,50102")));
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(frage(&k, &wer(ICH), &loeschen()), Antwort::Ok);
        assert_eq!(
            start.join().expect("Faden"),
            Antwort::Fehler(Code::ProjektUnbekannt)
        );
    });
    assert_eq!(k.system().erlaubnisse(), [0_u16; 0]);
    assert!(k.system().jobs.lock().expect("jobs").is_empty());
}

/// A message of the completion port while the job still holds a process leaves the run `offen` and its permissions standing.
#[test]
fn erlaubnis_bleibt_bei_aktivem_job() {
    let k = kern(welt());
    neu(&k, ICH);
    lauf(&k);
    k.null_gemeldet(1);
    assert_eq!(k.system().erlaubnisse(), [50101, 50101, 50102, 50102]);
}

/// Point 8 of the addendum: only a busy lock is tried again. Any other error of the start of the transaction is `dienst.intern`
/// at once, without a wait and without a second attempt.
#[test]
fn nur_die_belegte_engine_wird_wiederholt() {
    let k = kern(welt());
    k.system().engine.lock().expect("engine").dauerhaft_kaputt = true;
    assert_eq!(
        frage(&k, &wer(ICH), &projekt_neu(O)),
        Antwort::Fehler(Code::Intern)
    );
    assert_eq!(k.system().engine.lock().expect("engine").beginne, (1, 0));
    assert_eq!(*k.system().schlaf.lock().expect("schlaf"), Duration::ZERO);
}

/// One request through the stages 1 to 8 and the core, with the source of a `dienst.intern` as the frame gets it (finding W16).
fn frage_mit_quelle(k: &K, aufrufer: &Aufrufer, zeile: &str) -> (Antwort, Option<Quelle>) {
    let a = anfrage(zeile.as_bytes())
        .expect("Zeile")
        .expect("Stufen 1 bis 8");
    k.antworten_mit_quelle(&a, aufrufer)
}

const INTERN: Antwort = Antwort::Fehler(Code::Intern);

/// Finding W16 (09.12.2026), source engine: the step and the code of the failed run reach the frame; the answer stays
/// `dienst.intern`. A busy lock in both attempts names the start of the transaction and `FWP_E_TIMEOUT`.
#[test]
fn intern_aus_der_engine_nennt_schritt_und_code() {
    let w = welt();
    w.engine.lock().expect("engine").scheitert_bei = Some(2);
    let k = kern(w);
    assert_eq!(
        frage_mit_quelle(&k, &wer(ICH), &projekt_neu(O)),
        (
            INTERN,
            Some(Quelle::Engine(wfp::Fehler {
                schritt: wfp::Schritt::SperreV6,
                code: 0x8032_0001
            }))
        )
    );
    let w = welt();
    w.engine.lock().expect("engine").belegt = 2;
    let k = kern(w);
    assert_eq!(
        frage_mit_quelle(&k, &wer(ICH), &projekt_neu(O)),
        (
            INTERN,
            Some(Quelle::Engine(wfp::Fehler {
                schritt: wfp::Schritt::Beginn,
                code: wfp::FWP_E_TIMEOUT
            }))
        )
    );
}

/// Finding W16, source `projekt_sid`: in `projekt_neu` and in `projekt_loeschen`.
#[test]
fn intern_ohne_sid_des_projekts_nennt_die_quelle() {
    let mut w = welt();
    w.sid_fehlt = true;
    let k = kern(w);
    let loeschen = format!("{{\"op\":\"projekt_loeschen\",\"ordner\":\"{O}\"}}\n");
    for z in [projekt_neu(O), loeschen] {
        assert_eq!(
            frage_mit_quelle(&k, &wer(ICH), &z),
            (INTERN, Some(Quelle::ProjektSid)),
            "{z}"
        );
    }
}

/// Finding W16, source `helfer`: the helper answers, but not `OK gesetzt`. A helper without an answer stays stage 16 and has
/// no source.
#[test]
fn intern_vom_helfer_nennt_die_quelle() {
    let w = welt();
    w.helfer.lock().expect("helfer").ablehnen = true;
    let k = kern(w);
    assert_eq!(
        frage_mit_quelle(&k, &wer(ICH), &projekt_neu(O)),
        (INTERN, Some(Quelle::Helfer))
    );
    let w = welt();
    w.helfer.lock().expect("helfer").gestoppt = true;
    let k = kern(w);
    assert_eq!(
        frage_mit_quelle(&k, &wer(ICH), &projekt_neu(O)),
        (Antwort::Fehler(Code::HelferFehlt), None)
    );
}

/// Finding W16 with EP3 lifted (decision of the orchestrator, 11.12.2026): no `dienst.intern` of a project op comes from a
/// switch of the build any more; a granted `projekt_neu` and `projekt_loeschen` have no source. (alt: the delivered build
/// refused both with the source `ep3`.)
#[test]
fn projekt_ops_ohne_quelle_des_baus() {
    let k = Kern::neu(welt());
    let loeschen = format!("{{\"op\":\"projekt_loeschen\",\"ordner\":\"{O}\"}}\n");
    assert_eq!(
        frage_mit_quelle(&k, &wer(ICH), &projekt_neu(O)),
        (
            Antwort::Projekt {
                sid: PROJEKT.to_owned()
            },
            None
        )
    );
    assert_eq!(
        frage_mit_quelle(&k, &wer(ICH), &loeschen),
        (Antwort::Ok, None)
    );
}

/// The source belongs to one request: a source left by a call without the frame (plain `antworten`) never reaches the next
/// request, a `dienst.intern` without a known source has none, and a granted request has none.
#[test]
fn die_quelle_gilt_nur_fuer_ihre_anfrage() {
    let mut w = welt();
    w.job_scheitert = true;
    let k = kern(w);
    neu(&k, ICH);
    // a second project: leaves the source `helfer` behind on this thread
    k.system().helfer.lock().expect("helfer").ablehnen = true;
    assert_eq!(
        frage(&k, &wer(ICH), &projekt_neu(&format!("{:064x}", 1))),
        INTERN
    );
    // the job cannot be made: `dienst.intern` from a place without a source
    assert_eq!(
        frage_mit_quelle(&k, &wer(ICH), &start("s-1", AGENT, "50101")),
        (INTERN, None)
    );
    let k = kern(welt());
    assert_eq!(
        frage_mit_quelle(&k, &wer(ICH), &projekt_neu(O)),
        (
            Antwort::Projekt {
                sid: PROJEKT.to_owned()
            },
            None
        )
    );
}
