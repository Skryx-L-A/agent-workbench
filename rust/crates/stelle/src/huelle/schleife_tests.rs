//! Tests of the platform-free part of the shell that run on every system: the line `kanal.abgewiesen`, the steps of the loop,
//! the loop under a stop and the report of a refused frame.

use std::cell::RefCell;
use std::io::Cursor;
use std::sync::Arc;

use serde_json::Value;

use super::*;
use crate::{PrueferH1, laden};

const LADEN: i64 = 1_795_179_540_000;

fn einstellungen() -> Vec<u8> {
    json!({
        "fassung": 2, "klassen": ["oeffentlich", "intern", "kundendaten"], "vorgabestufe": "kundendaten",
        "routen": [{"schluessel": "cloud-beispiel", "art": "cloud", "klasse": "intern", "netzziele": []}],
        "kunden": [], "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []},
        "mcp": {"tickets": {"lesen": ["get"], "schreiben": ["update"], "freigabe": true, "frist_ms": 60000, "einloesefrist_ms": 30000}}
    })
    .to_string()
    .into_bytes()
}

/// A folder of the chain for one test, removed at the end.
struct Ordner(PathBuf);

impl Ordner {
    fn neu(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("swsl{}{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).expect("dir");
        Self(p)
    }

    fn stelle(&self) -> Stelle {
        let z = laden(&einstellungen(), LADEN, Box::new(PrueferH1::neu([1; 32]))).expect("load");
        Stelle::neu(z, &self.0).expect("point")
    }

    /// Every line of every file of the chain, as JSON values.
    fn zeilen(&self) -> Vec<Value> {
        let mut namen: Vec<PathBuf> = std::fs::read_dir(&self.0)
            .expect("dir")
            .map(|e| e.expect("entry").path())
            .filter(|p| p.to_string_lossy().contains("stelle-"))
            .collect();
        namen.sort();
        namen
            .iter()
            .flat_map(|p| {
                std::fs::read_to_string(p)
                    .expect("read")
                    .lines()
                    .map(|z| serde_json::from_str(z).expect("json"))
                    .collect::<Vec<Value>>()
            })
            .collect()
    }
}

impl Drop for Ordner {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn start_rahmen() -> Vorgang {
    let s = json!({"fassung": 1, "sitzung": "s-1", "harness": "claude", "modell": "m", "route": "cloud-beispiel",
                   "kunde": null, "arbeitsordner": "/srv/beispiel/projekt"});
    rahmen_lesen(
        json!({"vorgang": "sitzung.starten", "eingabe": {"start": {"text": s.to_string()}}})
            .to_string()
            .as_bytes(),
    )
    .expect("frame")
}

#[test]
fn eine_abweisung_steht_als_zeile_in_der_kette() {
    let ordner = Ordner::neu("ab");
    let mut s = ordner.stelle();
    assert!(s.abweisung("pk.sid_nicht_erlaubt", LADEN + 1));
    let zeilen = ordner.zeilen();
    assert_eq!(zeilen.len(), 1);
    assert_eq!(
        zeilen[0],
        json!({"aktionsname": "kanal.abgewiesen", "ergebnis": "abgewiesen", "fassung": 2, "grund": "pk.sid_nicht_erlaubt",
               "kanal": "stelle", "route": null, "sitzung": null, "vorher": NULL64, "zeit": "2026-11-20T12:59:00.001Z"})
    );
    // the point goes on from that line: the next event with lines appends behind it
    let antwort = s.ereignis(Aufrufer::Kern, start_rahmen(), LADEN + 2);
    assert_eq!(
        serde_json::from_slice::<Value>(&antwort).expect("answer")["ergebnis"],
        "gestartet"
    );
    assert_eq!(ordner.zeilen().len(), 2);
    let pruefung = pruefe_quelle(&ordner.0, "stelle", NULL64, None).expect("check");
    assert!(pruefung.ok());
    // a reason outside the list of contract 5 writes nothing
    assert!(!s.abweisung("stelle.erfunden", LADEN + 3));
    assert_eq!(ordner.zeilen().len(), 2);
}

#[test]
fn eine_fremde_zeile_haelt_auch_die_abweisung_an() {
    let o = Ordner::neu("fremd");
    let mut s = o.stelle();
    assert!(s.abweisung("pk.eingeschraenkt", LADEN + 1));
    // a second writer appends behind the back of the point
    let mut zweite = o.stelle();
    assert!(zweite.abweisung("pk.eingeschraenkt", LADEN + 2));
    assert!(!s.abweisung("pk.eingeschraenkt", LADEN + 3));
    assert_eq!(o.zeilen().len(), 2);
}

#[test]
fn ein_schritt_bedient_anfrage_abweisung_und_takt() {
    let o = Ordner::neu("schritt");
    let mut s = o.stelle();
    let (tx, rx) = mpsc::channel();
    s.schritt(Some(Nachricht::Anfrage(Anfrage {
        aufrufer: Aufrufer::Kern,
        vorgang: start_rahmen(),
        antwort: tx,
    })));
    let a: Value = serde_json::from_slice(&rx.recv().expect("answer")).expect("json");
    assert_eq!(a["ergebnis"], "gestartet");
    s.schritt(Some(Nachricht::Abweisung("pk.hallo_fehlt".to_owned())));
    let z = o.zeilen();
    assert_eq!(z.len(), 2);
    assert_eq!(z[1]["grund"], "pk.hallo_fehlt");
    // the clock writes nothing while nothing runs out
    s.schritt(None);
    assert_eq!(o.zeilen().len(), 2);
}

#[test]
fn die_schleife_endet_am_halt_vor_dem_naechsten_ereignis() {
    let o = Ordner::neu("halt");
    let stelle = Arc::new(Mutex::new(o.stelle()));
    let halt = Arc::new(AtomicBool::new(false));
    let (tx, rx) = mpsc::channel();
    tx.send(Nachricht::Abweisung("pk.hallo_fehlt".to_owned()))
        .expect("send");
    drop(tx);
    // without the stop the loop serves every message and ends when every sender is gone
    schleife_bis(&stelle, &halt, &rx);
    assert_eq!(o.zeilen().len(), 1);
    // with the stop set no message is served any more and the loop ends at once although a sender is still there; a loop
    // that does not end fails the test after the time limit and does not hold up the whole run
    let (tx, rx) = mpsc::channel();
    tx.send(Nachricht::Abweisung("pk.hallo_fehlt".to_owned()))
        .expect("send");
    halt.store(true, Ordering::SeqCst);
    let (fertig_tx, fertig_rx) = mpsc::channel();
    let faden = {
        let stelle = Arc::clone(&stelle);
        let halt = Arc::clone(&halt);
        std::thread::spawn(move || {
            schleife_bis(&stelle, &halt, &rx);
            let _ = fertig_tx.send(());
        })
    };
    assert!(
        fertig_rx.recv_timeout(Duration::from_secs(5)).is_ok(),
        "the loop under a stop did not end within 5 s"
    );
    faden.join().expect("loop thread");
    assert_eq!(o.zeilen().len(), 1);
    drop(tx);
    // the loop without a stop ends when every sender is gone
    let (tx, rx) = mpsc::channel();
    tx.send(Nachricht::Abweisung("pk.hallo_fehlt".to_owned()))
        .expect("send");
    drop(tx);
    schleife(o.stelle(), &rx);
    assert_eq!(o.zeilen().len(), 2);
}

/// A connection of the tests: reads the given bytes, keeps what is written.
struct Leitung {
    rein: Cursor<Vec<u8>>,
    raus: Arc<Mutex<Vec<u8>>>,
}

impl Read for Leitung {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.rein.read(buf)
    }
}

impl Write for Leitung {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.raus.lock().expect("lock").extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn ein_rahmenfehler_wird_gemeldet_und_beantwortet() {
    let raus = Arc::new(Mutex::new(Vec::new()));
    let leitung = Leitung {
        rein: Cursor::new(b"kein json\n{\"vorgang\":\"mcp.offene\",\"eingabe\":{}}\n".to_vec()),
        raus: Arc::clone(&raus),
    };
    let (tx, rx) = mpsc::channel::<Nachricht>();
    let gemeldet = RefCell::new(Vec::new());
    verbindung_bedienen_mit(leitung, Aufrufer::Mensch, &tx, &|z| {
        gemeldet.borrow_mut().push(z.to_owned());
    });
    assert_eq!(*gemeldet.borrow(), [RAHMEN_ABGEWIESEN]);
    assert_eq!(RAHMEN_ABGEWIESEN, "werkbank-stelle: rahmen abgewiesen");
    assert_eq!(*raus.lock().expect("lock"), rahmenfehler());
    // the connection closed after the frame error: the second frame never reached the loop
    drop(tx);
    assert!(rx.recv().is_err());
    // a good frame goes to the loop with the kind of the channel
    let leitung = Leitung {
        rein: Cursor::new(b"{\"vorgang\":\"mcp.offene\",\"eingabe\":{}}\n".to_vec()),
        raus: Arc::new(Mutex::new(Vec::new())),
    };
    let (tx, rx) = mpsc::channel::<Nachricht>();
    let faden = std::thread::spawn(move || {
        verbindung_bedienen(leitung, Aufrufer::Mensch, &tx);
    });
    let Ok(Nachricht::Anfrage(a)) = rx.recv() else {
        panic!("no request");
    };
    assert_eq!(a.aufrufer, Aufrufer::Mensch);
    a.antwort.send(b"x\n".to_vec()).expect("answer");
    faden.join().expect("thread");
}

#[test]
fn die_zeile_einer_abweisung_nennt_kanal_code_und_grund() {
    assert_eq!(
        abweisung_zeile(
            "stelle-kern",
            "pk.kennung_nicht_erlaubt",
            "pk.eingeschraenkt"
        ),
        "werkbank-stelle: stelle-kern abgewiesen: pk.kennung_nicht_erlaubt pk.eingeschraenkt"
    );
}
