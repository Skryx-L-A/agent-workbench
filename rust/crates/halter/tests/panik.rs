//! A panic in a thread of the pipe (section 2.2a, "Dienstrahmen", point 7): the thread catches it, the connection no longer counts
//! as open, the end of [`pipe::annehmen_pipe`] gets one event and one call. The streams here are stand-ins: one panics at its
//! first read (a panic inside `Dienst::pipe_verbindung`, without a switch in the delivered build), one ends at once.
//!
//! [`prozessende_endet_mit_70`] runs the delivered end ([`Prozessende`]) in a child process of this test program and measures its
//! exit code 70 and the line on stderr; on every system, so also in the Windows VM, where the end also writes the event with the
//! id `ereignis::ID_PANIK` in the Application log. It prints one line `GEMESSEN` on stderr.
#![allow(clippy::print_stderr, reason = "the line GEMESSEN of the VM")]

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use halter::dienst::Dienst;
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

/// A stream of the stand-in: `Panisch` panics at its first read, `Leer` is at its end at once.
enum Test {
    Panisch,
    Leer,
}

impl Read for Test {
    fn read(&mut self, _b: &mut [u8]) -> io::Result<usize> {
        match self {
            Test::Panisch => panic!("panic of the stand-in in pipe_verbindung"),
            Test::Leer => Ok(0),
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
        if t.is_none() {
            std::thread::sleep(Duration::from_millis(10));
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

/// A disk without secrets.
struct Nichts;

impl Speicher for Nichts {
    fn alle(&self) -> Vec<Gehalten> {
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
    let k = format!(
        r#"{{"fassung": 1, "konten": {{"{SID_A}": {{"person": null}}}}, "rollen": {{}}, "ziele": {{}}, "server": {{}}, "kids": {{}}}}"#
    );
    let konfig = konfig::lesen_als(k.as_bytes(), Plattform::Windows).expect("konfig");
    let konten: BTreeSet<String> = konfig.konten.keys().cloned().collect();
    let kette = std::env::temp_dir().join(format!("halter-panik-{}", std::process::id()));
    let d = Arc::new(Dienst::mit_speicher(
        konfig,
        Box::new(Nichts),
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

/// Sets the stop and returns how long `annehmen_pipe` took to return.
fn anhalten(halt: &AtomicBool, lauf: std::thread::JoinHandle<()>) -> Duration {
    let t0 = Instant::now();
    halt.store(true, Ordering::SeqCst);
    lauf.join().expect("annehmen_pipe");
    t0.elapsed()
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

/// The child of [`prozessende_endet_mit_70`]: `annehmen_pipe` with the delivered end and one connection that panics. It does
/// nothing without the variable [`KIND`]. Should the end return, a guard sets the stop after [`WARTE`], and the child ends
/// with 0, which the parent reports as red.
#[test]
#[ignore = "child process of prozessende_endet_mit_70 only"]
fn kind_panik() {
    if std::env::var_os(KIND).is_none() {
        return;
    }
    let liste = Arc::new(Liste::default());
    let (halt, lauf) = server(&liste, Arc::new(Prozessende), 4);
    liste.dazu(Test::Panisch);
    std::thread::sleep(WARTE);
    let _ = anhalten(&halt, lauf);
}

/// The delivered end in a child process of this program: a panic in `pipe_verbindung` ends the process with 70 and the line
/// `halter.panik` on stderr (under Windows also the event with `ereignis::ID_PANIK`; the VM reads it from the log).
#[test]
fn prozessende_endet_mit_70() {
    let t0 = Instant::now();
    let aus = std::process::Command::new(std::env::current_exe().expect("own program"))
        .args(["--exact", "kind_panik", "--ignored", "--nocapture"])
        .env(KIND, "1")
        .output()
        .expect("child");
    let fehler = String::from_utf8_lossy(&aus.stderr);
    eprintln!(
        "GEMESSEN prozessende: code={:?} ms={} zeile={}",
        aus.status.code(),
        t0.elapsed().as_millis(),
        fehler.contains("halter.panik: Panik in einem Faden der Annahme, Ende mit 70")
    );
    assert_eq!(aus.status.code(), Some(70), "stderr: {fehler}");
    let zeile = String::from_utf8_lossy(ereignis::PANIK_ZEILE);
    assert!(fehler.contains(zeile.as_ref()), "stderr: {fehler}");
}
