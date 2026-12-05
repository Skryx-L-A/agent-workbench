//! A panic in a thread of the pipe or of the own query (section 2.2a, "Dienstrahmen", point 7): the thread catches it, the
//! connection no longer counts as open, the end gets one event and one call. The streams here are stand-ins: one panics at its
//! first read (a panic inside `Dienst::pipe_verbindung`, without a switch in the delivered build), one ends at once, one makes
//! `Annehmer::annehmen` panic; the query is a stand-in of `dienst::Abfrage` that panics at a chosen look.
//!
//! The tests `prozessende_*` run the delivered end ([`Prozessende`]) in a child process of this test program, one per way, and
//! measure its exit code 70 and the line on stderr; on every system, so also in the Windows VM, where the end also writes the
//! event with the id `ereignis::ID_PANIK` in the Application log. Each prints one line `GEMESSEN` on stderr.
#![allow(clippy::print_stderr, reason = "the line GEMESSEN of the VM")]

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use halter::dienst::{Abfrage, Dienst};
use halter::ereignis::{self, Ereignis};
use halter::konfig::{self, Plattform};
use halter::pipe::{
    self, Angenommen, Annehmer, Gemessen, Haltesignal, Panikende, Prozessende, STOP_FRIST,
    SidRollen, Wartefehler,
};
use halter::speicher::{Abgelehnt, Gehalten, Speicher};
use halter::strom::{Strom, Warten};

const SID_A: &str = "S-1-5-21-1000-1000-1000-1001";
/// The longest wait of a test for a thread.
const WARTE: Duration = Duration::from_secs(10);
/// The variable that makes [`kind_panik`] the child of [`prozessende_endet_mit_70`]; read by this test program only.
const KIND: &str = "HALTER_PANIK_KIND";

/// A stream of the stand-in: `Panisch` panics at its first read, `Leer` is at its end at once; `Annahme` makes
/// [`Liste::annehmen`] panic when it is its turn (a panic in `Annehmer::annehmen`).
enum Test {
    Panisch,
    Leer,
    Annahme,
    /// Stays open: its first read waits until the flag is set, then it is at its end.
    Halten(Arc<AtomicBool>),
}

impl Read for Test {
    fn read(&mut self, _b: &mut [u8]) -> io::Result<usize> {
        match self {
            Test::Panisch => panic!("panic of the stand-in in pipe_verbindung"),
            Test::Leer | Test::Annahme => Ok(0),
            Test::Halten(frei) => {
                while !frei.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Ok(0)
            }
        }
    }
}

impl Write for Test {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        Ok(b.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Strom for Test {
    const WARTEN: Warten = Warten::Takt;

    fn lesefrist(&mut self, _frist: Option<Duration>) -> io::Result<()> {
        Ok(())
    }

    fn offen(&mut self, _an: bool) -> io::Result<()> {
        Ok(())
    }

    fn warten(&mut self, _ziel: &TcpStream) {}
}

/// The connections of the stand-in, the last one first; without one it waits 10 ms and gives `None`.
#[derive(Default)]
struct Liste(Mutex<Vec<Test>>);

impl Liste {
    fn dazu(&self, t: Test) {
        self.0.lock().expect("lock").push(t);
    }

    fn uebrig(&self) -> usize {
        self.0.lock().expect("lock").len()
    }
}

impl Annehmer for Liste {
    type Strom = Test;

    fn annehmen(&self) -> Result<Option<Angenommen<Test>>, Wartefehler> {
        let t = self.0.lock().map_err(|_| Wartefehler)?.pop();
        match t {
            None => std::thread::sleep(Duration::from_millis(10)),
            Some(Test::Annahme) => panic!("panic of the stand-in in annehmen"),
            Some(_) => {}
        }
        Ok(t.map(|strom| Angenommen {
            gemessen: Gemessen {
                sid: Some(SID_A.to_owned()),
                appcontainer_sid: None,
                eingeschraenkt: Some(false),
            },
            strom,
        }))
    }
}

/// A disk without secrets; it counts the reads of all secrets (each look of the own query and each request read them first)
/// and panics at a read while its switch is on (a panic inside `Dienst::verbindung`, without a switch in the delivered build).
struct Nichts(Arc<AtomicUsize>, Arc<AtomicBool>);

impl Speicher for Nichts {
    fn alle(&self) -> Vec<Gehalten> {
        self.0.fetch_add(1, Ordering::SeqCst);
        assert!(
            !self.1.load(Ordering::SeqCst),
            "panic of the stand-in in the disk"
        );
        Vec::new()
    }
    fn je_konto(&self) -> bool {
        true
    }
    fn nimmt_uebergabe(&self) -> bool {
        false
    }
    fn uebergeben(&self, _konto: &str, _name: &str, _wert: &[u8]) -> Result<(), Abgelehnt> {
        Ok(())
    }
    fn kette_vorbereiten(&self, _ordner: &Path, _zeit_ms: i64) {}
    fn liste_ordner(&self) -> Option<PathBuf> {
        None
    }
    fn liste_schreiben(
        &self,
        _konto: Option<&str>,
        _name: &str,
        _inhalt: &[u8],
    ) -> Result<(), &'static str> {
        Ok(())
    }
    fn liste_lesen(&self, _konto: Option<&str>, _name: &str) -> Option<Vec<u8>> {
        None
    }
    fn liste_entfernen(&self, _konto: Option<&str>, _name: &str) -> bool {
        true
    }
}

/// An end that counts its calls, keeps their events and returns.
#[derive(Default)]
struct Zaehler {
    gemeldet: Mutex<Vec<Ereignis>>,
    beendet: AtomicUsize,
}

impl Panikende for Zaehler {
    fn enden(&self, e: &Ereignis) {
        self.gemeldet.lock().expect("lock").push(e.clone());
        self.beendet.fetch_add(1, Ordering::SeqCst);
    }
}

fn uhr() -> i64 {
    1_795_000_000_000
}

/// The service with `SID_A` as the one person and its roles.
fn dienst() -> (Arc<Dienst>, Arc<SidRollen>) {
    dienst_mit(Arc::default())
}

/// As [`dienst`], with a disk that panics while `panisch` is on.
#[cfg(target_os = "linux")]
fn dienst_panisch(panisch: Arc<AtomicBool>) -> Arc<Dienst> {
    dienst_aus(Arc::default(), panisch).0
}

/// As [`dienst`], with the counter of the reads of its disk.
fn dienst_mit(gelesen: Arc<AtomicUsize>) -> (Arc<Dienst>, Arc<SidRollen>) {
    dienst_aus(gelesen, Arc::default())
}

/// The service over the disk [`Nichts`] with the counter `gelesen` and the switch `panisch`.
fn dienst_aus(
    gelesen: Arc<AtomicUsize>,
    panisch: Arc<AtomicBool>,
) -> (Arc<Dienst>, Arc<SidRollen>) {
    let k = format!(
        r#"{{"fassung": 1, "konten": {{"{SID_A}": {{"person": null}}}}, "rollen": {{}}, "ziele": {{}}, "server": {{}}, "kids": {{}}}}"#
    );
    let konfig = konfig::lesen_als(k.as_bytes(), Plattform::Windows).expect("konfig");
    let konten: BTreeSet<String> = konfig.konten.keys().cloned().collect();
    let kette = std::env::temp_dir().join(format!("halter-panik-{}", std::process::id()));
    let d = Arc::new(Dienst::mit_speicher(
        konfig,
        Box::new(Nichts(gelesen, panisch)),
        uhr(),
        kette,
        uhr,
    ));
    (d, Arc::new(SidRollen::neu(konten, BTreeMap::new())))
}

/// A server over `liste` with `faeden` threads and the end `ende`: its stop flag and the thread of `annehmen_pipe`.
fn server(
    liste: &Arc<Liste>,
    ende: Arc<dyn Panikende>,
    faeden: usize,
) -> (Arc<AtomicBool>, std::thread::JoinHandle<()>) {
    let (d, rollen) = dienst();
    let halt = Arc::new(AtomicBool::new(false));
    let signal: Arc<dyn Haltesignal> = halt.clone();
    let a = Arc::clone(liste);
    let lauf = std::thread::spawn(move || {
        pipe::annehmen_pipe(&d, &a, &rollen, &signal, &ende, faeden);
    });
    (halt, lauf)
}

/// Waits up to [`WARTE`] until `bis` holds.
fn warten(bis: impl Fn() -> bool) -> bool {
    let ende = Instant::now() + WARTE;
    while Instant::now() < ende {
        if bis() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    bis()
}

/// Sets the stop and returns how long `annehmen_pipe` took to return. A function that does not return within [`WARTE`] ends the
/// test red; it never hangs the test program.
fn anhalten(halt: &AtomicBool, lauf: std::thread::JoinHandle<()>) -> Duration {
    let t0 = Instant::now();
    halt.store(true, Ordering::SeqCst);
    assert!(
        warten(|| lauf.is_finished()),
        "annehmen_pipe did not return within {WARTE:?} after the stop"
    );
    lauf.join().expect("annehmen_pipe");
    t0.elapsed()
}

/// The main thread of `annehmen_pipe` waits for the stop: the function does not return while the signal is unset, and it
/// returns soon after the signal is set (no connection is open).
#[test]
fn annehmen_pipe_kehrt_erst_nach_dem_signal_zurueck() {
    let liste = Arc::new(Liste::default());
    let zaehler = Arc::new(Zaehler::default());
    let (halt, lauf) = server(&liste, zaehler, 1);
    std::thread::sleep(Duration::from_millis(500));
    assert!(!lauf.is_finished(), "returned before the stop");
    let dauer = anhalten(&halt, lauf);
    assert!(dauer < STOP_FRIST / 4, "the stop took {dauer:?}");
}

/// The stop waits for an open connection: while it is open the function does not return, and it returns soon after the
/// connection ends, long before [`STOP_FRIST`].
#[test]
fn der_stop_wartet_auf_offene_verbindungen() {
    let liste = Arc::new(Liste::default());
    let zaehler = Arc::new(Zaehler::default());
    let frei = Arc::new(AtomicBool::new(false));
    let (halt, lauf) = server(&liste, zaehler, 1);
    liste.dazu(Test::Halten(Arc::clone(&frei)));
    assert!(warten(|| liste.uebrig() == 0), "connection not taken");
    std::thread::sleep(Duration::from_millis(200));
    halt.store(true, Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(800));
    assert!(!lauf.is_finished(), "returned while a connection was open");
    frei.store(true, Ordering::SeqCst);
    assert!(
        warten(|| lauf.is_finished()),
        "did not return after the connection ended"
    );
    lauf.join().expect("annehmen_pipe");
}

/// One panic in `pipe_verbindung`: exactly one event (the line of the panic, type error) and exactly one call of the end. The end
/// returns; the thread then ends (a later connection stays untaken with one thread), and the stop does not wait the full
/// `STOP_FRIST`, because the connection no longer counts as open.
#[test]
fn panik_ruft_das_ende_genau_einmal() {
    let liste = Arc::new(Liste::default());
    let zaehler = Arc::new(Zaehler::default());
    let (halt, lauf) = server(&liste, zaehler.clone(), 1);
    liste.dazu(Test::Panisch);
    assert!(warten(|| zaehler.beendet.load(Ordering::SeqCst) > 0));
    // the one thread has ended: a later connection is not taken
    liste.dazu(Test::Leer);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(liste.uebrig(), 1, "the thread took another connection");
    assert_eq!(zaehler.beendet.load(Ordering::SeqCst), 1);
    assert_eq!(
        *zaehler.gemeldet.lock().expect("lock"),
        vec![ereignis::panik()]
    );
    let dauer = anhalten(&halt, lauf);
    assert!(
        dauer < STOP_FRIST / 4,
        "the stop waited {dauer:?}: the connection still counted as open"
    );
}

/// One panic in `Annehmer::annehmen`: exactly one event (the line of the panic in the accept loop, type error) and exactly one
/// call of the end. The end returns; the thread then ends, and the stop returns at once (no connection counts as open).
#[test]
fn panik_in_annehmen_ruft_das_ende_genau_einmal() {
    let liste = Arc::new(Liste::default());
    let zaehler = Arc::new(Zaehler::default());
    let (halt, lauf) = server(&liste, zaehler.clone(), 1);
    liste.dazu(Test::Annahme);
    assert!(warten(|| zaehler.beendet.load(Ordering::SeqCst) > 0));
    liste.dazu(Test::Leer);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(liste.uebrig(), 1, "the thread took another connection");
    assert_eq!(zaehler.beendet.load(Ordering::SeqCst), 1);
    assert_eq!(
        *zaehler.gemeldet.lock().expect("lock"),
        vec![ereignis::panik()]
    );
    let dauer = anhalten(&halt, lauf);
    assert!(dauer < STOP_FRIST / 4, "the stop waited {dauer:?}");
}

/// A panic in one of two threads: one call of the end; the other thread keeps taking connections, and an open connection of
/// the other thread is not touched by the catch.
#[test]
fn panik_in_annehmen_laesst_den_anderen_faden() {
    let liste = Arc::new(Liste::default());
    let zaehler = Arc::new(Zaehler::default());
    let (halt, lauf) = server(&liste, zaehler.clone(), 2);
    liste.dazu(Test::Annahme);
    assert!(warten(|| zaehler.beendet.load(Ordering::SeqCst) > 0));
    for _ in 0..3 {
        liste.dazu(Test::Leer);
    }
    assert!(warten(|| liste.uebrig() == 0));
    let dauer = anhalten(&halt, lauf);
    assert_eq!(zaehler.beendet.load(Ordering::SeqCst), 1);
    assert!(dauer < STOP_FRIST / 4, "the stop waited {dauer:?}");
}

/// A query that counts its looks and panics at look `panik_bei` (0: never).
struct Abfragen {
    looks: AtomicUsize,
    panik_bei: usize,
}

impl Abfragen {
    fn neu(panik_bei: usize) -> Self {
        Abfragen {
            looks: AtomicUsize::new(0),
            panik_bei,
        }
    }
}

impl Abfrage for Abfragen {
    fn abfragen(&self) {
        let n = self.looks.fetch_add(1, Ordering::SeqCst) + 1;
        assert!(
            n != self.panik_bei,
            "panic of the stand-in in the own query"
        );
    }
}

/// The thread of the own query over `a` with the end `ende`: its stop flag and the thread.
fn abfrage_faden(
    a: Arc<Abfragen>,
    ende: Arc<dyn Panikende>,
) -> (Arc<AtomicBool>, std::thread::JoinHandle<()>) {
    let halt = Arc::new(AtomicBool::new(false));
    let h2 = Arc::clone(&halt);
    let lauf = std::thread::spawn(move || {
        pipe::eigenabfrage_faden(&*a, &h2, Duration::from_millis(10), &*ende);
    });
    (halt, lauf)
}

/// A panic at the second look of the own query: exactly one event (the line of the own query, type error, id of the panic) and
/// exactly one call of the end; the thread ends by itself, without the stop.
#[test]
fn panik_in_eigenabfrage_ruft_das_ende_genau_einmal() {
    let a = Arc::new(Abfragen::neu(2));
    let zaehler = Arc::new(Zaehler::default());
    let (_halt, lauf) = abfrage_faden(Arc::clone(&a), zaehler.clone());
    assert!(warten(|| lauf.is_finished()), "the thread did not end");
    lauf.join().expect("thread of the query");
    assert_eq!(a.looks.load(Ordering::SeqCst), 2);
    assert_eq!(zaehler.beendet.load(Ordering::SeqCst), 1);
    assert_eq!(
        *zaehler.gemeldet.lock().expect("lock"),
        vec![ereignis::panik_abfrage()]
    );
}

/// The own query without a panic: it looks until the stop, then the thread ends without a call of the end.
#[test]
fn eigenabfrage_ohne_panik_ruft_kein_ende() {
    let a = Arc::new(Abfragen::neu(0));
    let zaehler = Arc::new(Zaehler::default());
    let (halt, lauf) = abfrage_faden(Arc::clone(&a), zaehler.clone());
    assert!(warten(|| a.looks.load(Ordering::SeqCst) >= 3));
    halt.store(true, Ordering::SeqCst);
    lauf.join().expect("thread of the query");
    assert_eq!(zaehler.beendet.load(Ordering::SeqCst), 0);
    assert!(zaehler.gemeldet.lock().expect("lock").is_empty());
}

/// The service is the query of the delivered build: one look of `Abfrage::abfragen` is one look of `Dienst::eigenabfrage`, which
/// reads the secrets of the disk first; the thread of the own query over the service ends at the stop without a call of the end.
#[test]
fn dienst_ist_die_abfrage() {
    let gelesen = Arc::new(AtomicUsize::new(0));
    let (d, _) = dienst_mit(Arc::clone(&gelesen));
    d.abfragen();
    assert_eq!(gelesen.load(Ordering::SeqCst), 1);
    let zaehler = Arc::new(Zaehler::default());
    let halt = Arc::new(AtomicBool::new(false));
    let (d2, h2, z2) = (Arc::clone(&d), Arc::clone(&halt), zaehler.clone());
    let lauf = std::thread::spawn(move || {
        pipe::eigenabfrage_faden(&*d2, &h2, Duration::from_millis(10), &*z2);
    });
    assert!(warten(|| gelesen.load(Ordering::SeqCst) >= 3));
    halt.store(true, Ordering::SeqCst);
    lauf.join().expect("thread of the query");
    assert_eq!(zaehler.beendet.load(Ordering::SeqCst), 0);
}

/// An end that counts its calls and passes each on to the end of Linux ([`pipe::Haltende`]).
struct Gezaehlt {
    beendet: AtomicUsize,
    ende: pipe::Haltende,
}

impl Panikende for Gezaehlt {
    fn enden(&self, e: &Ereignis) {
        self.beendet.fetch_add(1, Ordering::SeqCst);
        self.ende.enden(e);
    }
}

/// The thread of the own query over `a` with the end of Linux on `halt`, counted.
fn halt_faden(
    a: &Arc<Abfragen>,
    halt: &Arc<AtomicBool>,
) -> (Arc<Gezaehlt>, std::thread::JoinHandle<()>) {
    let g = Arc::new(Gezaehlt {
        beendet: AtomicUsize::new(0),
        ende: pipe::Haltende::neu(Arc::clone(halt)),
    });
    let (a2, h2, g2) = (Arc::clone(a), Arc::clone(halt), Arc::clone(&g));
    let lauf = std::thread::spawn(move || {
        pipe::eigenabfrage_faden(&*a2, &h2, Duration::from_millis(10), &*g2);
    });
    (g, lauf)
}

/// The end of Linux after a panic at the second look of the own query: called exactly once, it sets the stop itself (the
/// accept loop then returns), and the code of the run is 70 (`dienstrahmen::PANIK`).
#[test]
fn haltende_setzt_den_halt_und_liefert_70() {
    let halt = Arc::new(AtomicBool::new(false));
    let a = Arc::new(Abfragen::neu(2));
    let (g, lauf) = halt_faden(&a, &halt);
    assert!(warten(|| lauf.is_finished()), "the thread did not end");
    lauf.join().expect("thread of the query");
    assert_eq!(a.looks.load(Ordering::SeqCst), 2);
    assert_eq!(g.beendet.load(Ordering::SeqCst), 1);
    assert!(halt.load(Ordering::SeqCst), "the end did not set the stop");
    assert_eq!(g.ende.code(), 70);
    assert_eq!(g.ende.code(), dienstrahmen::PANIK);
}

/// The end of Linux without a panic: it sets no stop, and the code of the run stays 0, also after a stop from outside (a
/// signal).
#[test]
fn haltende_ohne_panik_liefert_0() {
    let halt = Arc::new(AtomicBool::new(false));
    let a = Arc::new(Abfragen::neu(0));
    let (g, lauf) = halt_faden(&a, &halt);
    assert!(warten(|| a.looks.load(Ordering::SeqCst) >= 3));
    assert!(
        !halt.load(Ordering::SeqCst),
        "the stop was set without a panic"
    );
    assert_eq!(g.ende.code(), 0);
    halt.store(true, Ordering::SeqCst);
    lauf.join().expect("thread of the query");
    assert_eq!(g.beendet.load(Ordering::SeqCst), 0);
    assert_eq!(g.ende.code(), 0);
}

/// The main path of the run without a panic (`pipe::Haltende::abfangen`, the call of `linux::lauf`): its code unchanged, no
/// stop, the end not called.
#[test]
fn abfangen_ohne_panik_liefert_den_code_des_laufs() {
    let halt = Arc::new(AtomicBool::new(false));
    let ende = pipe::Haltende::neu(Arc::clone(&halt));
    assert_eq!(ende.abfangen(|| 3), 3);
    assert_eq!(ende.abfangen(|| 0), 0);
    assert!(!halt.load(Ordering::SeqCst), "the stop was set");
    assert_eq!(ende.code(), 0);
}

/// A panic of the main path (`pipe::Haltende::abfangen`): caught, the code is 70, the end is called (the stop is set).
#[test]
fn abfangen_nach_panik_liefert_70_und_setzt_den_halt() {
    let halt = Arc::new(AtomicBool::new(false));
    let ende = pipe::Haltende::neu(Arc::clone(&halt));
    let code = ende.abfangen(|| panic!("panic of the stand-in in the main path"));
    assert_eq!(code, dienstrahmen::PANIK);
    assert!(halt.load(Ordering::SeqCst), "the stop is not set");
    assert_eq!(ende.code(), dienstrahmen::PANIK);
}

/// The child of [`hauptweg_im_kind`]: the main path of the run in `pipe::Haltende::abfangen`, then the exit with its code.
/// `haupt`: the main path panics. `haupt-abfrage`: the thread of the own query panics first (its line, its call of the same
/// end), then the main path panics.
fn kind_haupt(weg: &str) -> ! {
    let halt = Arc::new(AtomicBool::new(false));
    let ende = pipe::Haltende::neu(Arc::clone(&halt));
    let code = ende.abfangen(|| {
        if weg == "haupt-abfrage" {
            pipe::eigenabfrage_faden(&Abfragen::neu(1), &halt, Duration::from_millis(10), &ende);
        }
        panic!("panic of the stand-in in the main path");
    });
    std::process::exit(i32::from(code));
}

/// Runs [`kind_panik`] on the way `weg` in a child process of this program (with the folder `ort` of a socket under Linux),
/// prints the line `GEMESSEN` and returns the exit code, the number of lines [`ereignis::PANIK_ZEILE`] and
/// [`ereignis::PANIK_ZEILE_ABFRAGE`] on stderr, and stderr.
fn hauptweg_im_kind(weg: &str, ort: Option<&Path>) -> (Option<i32>, usize, usize, String) {
    let t0 = Instant::now();
    let mut kind = std::process::Command::new(std::env::current_exe().expect("own program"));
    kind.args(["--exact", "kind_panik", "--ignored", "--nocapture"])
        .env(KIND, weg);
    if let Some(o) = ort {
        kind.env(ORT, o);
    }
    let aus = kind.output().expect("child");
    let fehler = String::from_utf8_lossy(&aus.stderr).into_owned();
    let zahl = |z: &[u8]| {
        fehler
            .matches(String::from_utf8_lossy(z).trim_end())
            .count()
    };
    let (annahme, abfrage) = (
        zahl(ereignis::PANIK_ZEILE),
        zahl(ereignis::PANIK_ZEILE_ABFRAGE),
    );
    eprintln!(
        "GEMESSEN {weg}: code={:?} ms={} zeilen={annahme} zeilen_abfrage={abfrage}",
        aus.status.code(),
        t0.elapsed().as_millis()
    );
    (aus.status.code(), annahme, abfrage, fehler)
}

/// A panic of the main path in a child process: exit code 70, the line of the accept loop exactly once; the standard panic
/// hook writes its own text besides.
#[test]
fn hauptweg_panik_endet_mit_70_und_einer_zeile() {
    let (code, annahme, abfrage, fehler) = hauptweg_im_kind("haupt", None);
    assert_eq!(code, Some(70), "stderr: {fehler}");
    assert_eq!(annahme, 1, "stderr: {fehler}");
    assert_eq!(abfrage, 0, "stderr: {fehler}");
}

/// A panic of the main path after the thread of the own query already panicked and called the end: exit code 70, the line of
/// the query once, no second line of the main path.
#[test]
fn hauptweg_panik_nach_panik_im_faden_schreibt_keine_zweite_zeile() {
    let (code, annahme, abfrage, fehler) = hauptweg_im_kind("haupt-abfrage", None);
    assert_eq!(code, Some(70), "stderr: {fehler}");
    assert_eq!(annahme, 0, "stderr: {fehler}");
    assert_eq!(abfrage, 1, "stderr: {fehler}");
}

/// Linux: the main path of the program panics while it owns the guard of the socket (child process, `start::Socketweg` in
/// `pipe::Haltende::abfangen`): exit code 70, the line of the accept loop once, the socket is gone.
#[cfg(target_os = "linux")]
#[test]
fn hauptweg_panik_entfernt_den_socket_und_endet_mit_70() {
    hauptweg_mit_socket("haupt-socket");
}

/// Linux: a thread of a connection of `start::dienen` panics (its line, its call of the end), then the main path panics after
/// the run (child process): exit code 70, the line of the accept loop exactly once, the socket is gone.
#[cfg(target_os = "linux")]
#[test]
fn hauptweg_panik_nach_panik_einer_verbindung_entfernt_den_socket_mit_einer_zeile() {
    hauptweg_mit_socket("haupt-verbindung");
}

/// Linux: [`hauptweg_im_kind`] on the way `weg` with a socket in a folder of its own; checks exit code 70, the line of the
/// accept loop exactly once and that the socket is gone.
#[cfg(target_os = "linux")]
fn hauptweg_mit_socket(weg: &str) {
    let ort = std::env::temp_dir().join(format!("halter-panik-{weg}-{}", std::process::id()));
    std::fs::create_dir_all(&ort).expect("folder");
    let sock = ort.join("halter.sock");
    let _ = std::fs::remove_file(&sock);
    let (code, annahme, abfrage, fehler) = hauptweg_im_kind(weg, Some(&ort));
    let entfernt = std::fs::symlink_metadata(&sock).is_err();
    eprintln!("GEMESSEN {weg}: socket_weg={entfernt}");
    let _ = std::fs::remove_dir(&ort);
    assert_eq!(code, Some(70), "stderr: {fehler}");
    assert_eq!(annahme, 1, "stderr: {fehler}");
    assert_eq!(abfrage, 0, "stderr: {fehler}");
    assert!(entfernt, "the socket is left");
}

/// Linux: a panic in the thread of the own query during the run of the program (`start::dienen`, child process): the line of
/// the own query exactly once on stderr (one call of the end), the accept loop returns, the socket is gone, the exit code is 70.
#[cfg(target_os = "linux")]
#[test]
fn dienen_nach_panik_entfernt_den_socket_und_endet_mit_70() {
    dienen_im_kind("dienen", ereignis::PANIK_ZEILE_ABFRAGE);
}

/// Linux: a panic in a thread of a connection of the accept loop (`dienst::annehmen`) during the run of the program
/// (`start::dienen`, child process): the line of the accept loop exactly once on stderr (one call of the same end as the one of
/// the own query), the accept loop returns, the socket is gone, the exit code is 70.
#[cfg(target_os = "linux")]
#[test]
fn dienen_nach_panik_einer_verbindung_entfernt_den_socket_und_endet_mit_70() {
    dienen_im_kind("verbindung", ereignis::PANIK_ZEILE);
}

/// The folder of the socket of [`kind_dienen`], given by its parents.
const ORT: &str = "HALTER_PANIK_ORT";

/// The child of the tests `dienen_nach_panik_*` and `hauptweg_panik_*` with a socket (Linux): the run of the program after
/// the start on a socket `halter.sock` in the folder [`ORT`], with its guard (`start::Socketweg`), inside
/// `pipe::Haltende::abfangen` as in `linux::lauf`, then the exit with the code of the run.
/// - `dienen`: `start::dienen`, the query panics at its first look.
/// - `verbindung`: `start::dienen`, the query never panics, one connection of the child panics in `Dienst::verbindung` (the
///   disk panics at its read).
/// - `haupt-verbindung`: as `verbindung`, then the main path panics after `start::dienen` returned.
/// - `haupt-socket`: the main path panics while it owns the guard of the socket.
///
/// Should the run not return, a guard sets the stop after [`WARTE`], and the code is 0, which the parent reports as red.
#[cfg(target_os = "linux")]
fn kind_dienen(weg: &str) -> ! {
    use std::os::unix::fs::MetadataExt;

    let ort = PathBuf::from(std::env::var_os(ORT).expect("folder of the socket"));
    let pfad = ort.join("halter.sock");
    let hoerer = std::os::unix::net::UnixListener::bind(&pfad).expect("bind");
    hoerer.set_nonblocking(true).expect("non-blocking");
    let ordner: std::os::fd::OwnedFd = std::fs::File::open(&ort).expect("folder").into();
    let m = std::fs::symlink_metadata(&pfad).expect("stat of the socket");
    let sockweg = halter::start::Socketweg::neu(ordner, (m.dev(), m.ino()));
    let halt = Arc::new(AtomicBool::new(false));
    let ende = Arc::new(pipe::Haltende::neu(Arc::<AtomicBool>::clone(&halt)));
    if weg == "haupt-socket" {
        let code = ende.abfangen(|| {
            let _weg = sockweg;
            panic!("panic of the stand-in in the main path");
        });
        std::process::exit(i32::from(code));
    }
    let verbindung = weg != "dienen";
    let d = dienst_panisch(Arc::new(AtomicBool::new(verbindung)));
    let h2 = Arc::<AtomicBool>::clone(&halt);
    std::thread::spawn(move || {
        std::thread::sleep(WARTE);
        h2.store(true, Ordering::SeqCst);
    });
    if verbindung {
        let p2 = pfad.clone();
        std::thread::spawn(move || antwort(&p2));
    }
    let code = ende.abfangen(|| {
        let code = halter::start::dienen(
            &d,
            Arc::new(Abfragen::neu(usize::from(!verbindung))),
            &hoerer,
            sockweg,
            &halt,
            &ende,
            Duration::from_millis(10),
        );
        assert!(
            weg != "haupt-verbindung",
            "panic of the stand-in in the main path after the run"
        );
        code
    });
    std::process::exit(i32::from(code));
}

/// Runs [`kind_dienen`] on the way `weg` in a child process of this program, prints the line `GEMESSEN` and checks exit code
/// 70, the line `zeile` exactly once on stderr and that the socket is gone.
#[cfg(target_os = "linux")]
fn dienen_im_kind(weg: &str, zeile: &[u8]) {
    let ort = std::env::temp_dir().join(format!("halter-panik-{weg}-{}", std::process::id()));
    std::fs::create_dir_all(&ort).expect("folder");
    let sock = ort.join("halter.sock");
    let _ = std::fs::remove_file(&sock);
    let t0 = Instant::now();
    let aus = std::process::Command::new(std::env::current_exe().expect("own program"))
        .args(["--exact", "kind_panik", "--ignored", "--nocapture"])
        .env(KIND, weg)
        .env(ORT, &ort)
        .output()
        .expect("child");
    let fehler = String::from_utf8_lossy(&aus.stderr);
    let zeile = String::from_utf8_lossy(zeile);
    let zeilen = fehler.matches(zeile.trim_end()).count();
    let entfernt = std::fs::symlink_metadata(&sock).is_err();
    eprintln!(
        "GEMESSEN {weg}: code={:?} ms={} zeilen={zeilen} socket_weg={entfernt}",
        aus.status.code(),
        t0.elapsed().as_millis()
    );
    let _ = std::fs::remove_dir(&ort);
    assert_eq!(aus.status.code(), Some(70), "stderr: {fehler}");
    assert_eq!(zeilen, 1, "stderr: {fehler}");
    assert!(entfernt, "the socket is left");
}

/// Linux: one request on the socket `pfad`; the answer up to its LF, empty when the connection ends first (closed unanswered, or
/// its thread panicked).
#[cfg(target_os = "linux")]
fn antwort(pfad: &Path) -> Vec<u8> {
    let mut s = std::os::unix::net::UnixStream::connect(pfad).expect("connect");
    s.set_read_timeout(Some(WARTE)).expect("read timeout");
    let _ = s.write_all(
        b"{\"fassung\": 1, \"id\": \"a-1\", \"name\": \"anmeldung.copilot\", \"op\": \"schluessel.vorhanden\"}\n",
    );
    let mut aus = Vec::new();
    let mut b = [0u8; 256];
    while !aus.contains(&b'\n') {
        match s.read(&mut b) {
            Ok(0) | Err(_) => break,
            Ok(n) => aus.extend_from_slice(&b[..n]),
        }
    }
    aus
}

/// Linux: the accept loop of the program (`dienst::annehmen`) on a socket in a folder of its own with `max` places, over a
/// disk that panics while `panisch` is on, and the end `ende`: the socket, its stop flag and the thread of the loop.
#[cfg(target_os = "linux")]
fn annahme(
    name: &str,
    panisch: &Arc<AtomicBool>,
    ende: Arc<dyn Panikende>,
    max: usize,
) -> (PathBuf, Arc<AtomicBool>, std::thread::JoinHandle<()>) {
    let ort = std::env::temp_dir().join(format!("halter-panik-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&ort).expect("folder");
    let pfad = ort.join("h.sock");
    let _ = std::fs::remove_file(&pfad);
    let hoerer = std::os::unix::net::UnixListener::bind(&pfad).expect("bind");
    hoerer.set_nonblocking(true).expect("non-blocking");
    let d = dienst_panisch(Arc::clone(panisch));
    let halt = Arc::new(AtomicBool::new(false));
    let h2 = Arc::clone(&halt);
    let lauf = std::thread::spawn(move || {
        halter::dienst::annehmen(&d, &hoerer, &h2, max, &ende);
    });
    (pfad, halt, lauf)
}

/// Linux: one panic in a thread of a connection of `dienst::annehmen`: exactly one call of the end with the event of the accept
/// loop; the place of the connection is free again (with one place a later connection is served), and the loop goes on with an
/// end that returns.
#[cfg(target_os = "linux")]
#[test]
fn annahme_panik_ruft_das_ende_genau_einmal_und_gibt_den_platz_frei() {
    let panisch = Arc::new(AtomicBool::new(true));
    let zaehler = Arc::new(Zaehler::default());
    let (pfad, halt, lauf) = annahme("annahme", &panisch, zaehler.clone(), 1);
    assert!(antwort(&pfad).is_empty(), "the connection was answered");
    assert!(warten(|| zaehler.beendet.load(Ordering::SeqCst) > 0));
    panisch.store(false, Ordering::SeqCst);
    // the place is given back before the end is called, so the next connection is served at once
    assert!(
        !antwort(&pfad).is_empty(),
        "the place of the panicked connection still counts as open"
    );
    halt.store(true, Ordering::SeqCst);
    lauf.join().expect("accept loop");
    assert_eq!(zaehler.beendet.load(Ordering::SeqCst), 1);
    assert_eq!(
        *zaehler.gemeldet.lock().expect("lock"),
        vec![ereignis::panik()]
    );
    let _ = std::fs::remove_dir_all(pfad.parent().expect("folder"));
}

/// Linux: connections of `dienst::annehmen` without a panic: each is served, one after the other on one place, and the end is
/// never called.
#[cfg(target_os = "linux")]
#[test]
fn annahme_ohne_panik_ruft_kein_ende() {
    let panisch = Arc::new(AtomicBool::new(false));
    let zaehler = Arc::new(Zaehler::default());
    let (pfad, halt, lauf) = annahme("annahme-ruhig", &panisch, zaehler.clone(), 1);
    for _ in 0..3 {
        // the place of the connection before is free once its thread has ended
        assert!(warten(|| !antwort(&pfad).is_empty()), "not served");
    }
    halt.store(true, Ordering::SeqCst);
    lauf.join().expect("accept loop");
    assert_eq!(zaehler.beendet.load(Ordering::SeqCst), 0);
    assert!(zaehler.gemeldet.lock().expect("lock").is_empty());
    let _ = std::fs::remove_dir_all(pfad.parent().expect("folder"));
}

/// Ordinary connections: no event and no call of the end; the threads keep taking connections; the stop returns at once.
#[test]
fn normale_verbindung_ruft_kein_ende() {
    let liste = Arc::new(Liste::default());
    let zaehler = Arc::new(Zaehler::default());
    let (halt, lauf) = server(&liste, zaehler.clone(), 2);
    for _ in 0..5 {
        liste.dazu(Test::Leer);
    }
    assert!(warten(|| liste.uebrig() == 0));
    std::thread::sleep(Duration::from_millis(100));
    liste.dazu(Test::Leer);
    assert!(warten(|| liste.uebrig() == 0));
    let dauer = anhalten(&halt, lauf);
    assert_eq!(zaehler.beendet.load(Ordering::SeqCst), 0);
    assert!(zaehler.gemeldet.lock().expect("lock").is_empty());
    assert!(dauer < STOP_FRIST / 4, "the stop waited {dauer:?}");
}

/// The child of the tests `prozessende_*`: the delivered end on the way the variable [`KIND`] names. `pipe`: `annehmen_pipe`
/// with one connection that panics in `pipe_verbindung`; `annehmen`: one panic in `Annehmer::annehmen`; `abfrage`: the thread
/// of the own query with a query that panics at its first look. It does nothing without the variable. Should the end return,
/// a guard sets the stop after [`WARTE`], and the child ends with 0, which the parent reports as red.
#[test]
#[ignore = "child process of the tests prozessende_* only"]
fn kind_panik() {
    let Some(weg) = std::env::var_os(KIND) else {
        return;
    };
    #[cfg(target_os = "linux")]
    if ["dienen", "verbindung", "haupt-socket", "haupt-verbindung"]
        .iter()
        .any(|w| weg == *w)
    {
        kind_dienen(&weg.to_string_lossy());
    }
    if weg == "haupt" || weg == "haupt-abfrage" {
        kind_haupt(&weg.to_string_lossy());
    }
    if weg == "abfrage" {
        let (halt, lauf) = abfrage_faden(Arc::new(Abfragen::neu(1)), Arc::new(Prozessende));
        std::thread::sleep(WARTE);
        halt.store(true, Ordering::SeqCst);
        let _ = lauf.join();
        return;
    }
    let liste = Arc::new(Liste::default());
    let (halt, lauf) = server(&liste, Arc::new(Prozessende), 4);
    liste.dazu(if weg == "annehmen" {
        Test::Annahme
    } else {
        Test::Panisch
    });
    std::thread::sleep(WARTE);
    let _ = anhalten(&halt, lauf);
}

/// Runs [`kind_panik`] on the way `weg` in a child process of this program, prints the line `GEMESSEN` and checks exit code 70
/// and the line `zeile` on stderr.
fn prozessende(weg: &str, zeile: &[u8]) {
    let t0 = Instant::now();
    let aus = std::process::Command::new(std::env::current_exe().expect("own program"))
        .args(["--exact", "kind_panik", "--ignored", "--nocapture"])
        .env(KIND, weg)
        .output()
        .expect("child");
    let fehler = String::from_utf8_lossy(&aus.stderr);
    let zeile = String::from_utf8_lossy(zeile);
    let zeile = zeile.trim_end();
    eprintln!(
        "GEMESSEN prozessende {weg}: code={:?} ms={} zeile={}",
        aus.status.code(),
        t0.elapsed().as_millis(),
        fehler.contains(zeile)
    );
    assert_eq!(aus.status.code(), Some(70), "stderr: {fehler}");
    assert!(fehler.contains(zeile), "stderr: {fehler}");
}

/// The delivered end in a child process of this program: a panic in `pipe_verbindung` ends the process with 70 and the line
/// `halter.panik` on stderr (under Windows also the event with `ereignis::ID_PANIK`; the VM reads it from the log).
#[test]
fn prozessende_endet_mit_70() {
    prozessende("pipe", ereignis::PANIK_ZEILE);
}

/// As [`prozessende_endet_mit_70`], for a panic in `Annehmer::annehmen`: exit code 70, the line of the accept loop.
#[test]
fn prozessende_annehmen_endet_mit_70() {
    prozessende("annehmen", ereignis::PANIK_ZEILE);
}

/// As [`prozessende_endet_mit_70`], for a panic in the thread of the own query: exit code 70, the line of the own query.
#[test]
fn prozessende_abfrage_endet_mit_70() {
    prozessende("abfrage", ereignis::PANIK_ZEILE_ABFRAGE);
}
