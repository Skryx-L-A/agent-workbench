//! The cases of the entrance (contract 8, section 17a.3, addendum E1 and point "Schein je Anfrage"): every case of
//! `faelle/eingang.json` on every system, so that Linux and the Mac run them too. The peer is checked on a real connection on
//! the loopback against a stand-in of the platform service (`eingang::verbindung` with a `Pruefer`), as the program does
//! under Windows after readiness; a connection that passes is then served as one request by a service with the certificate
//! of the run, over the pair of the system ([`gemeinsam::anfrage`]), against a scripted target. Under Windows the program
//! itself runs the same steps over its session port (`tests/aussen.rs`, a case of the VM block).

mod gemeinsam;

use std::io::Read;
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use gemeinsam::{
    Antwort, FRIST, SCHEIN, Skript, Wegwerf, anfrage, angemeldet, dienst_mit_schein, fall_datei,
    latin1, post, text, zeilen,
};
use modellweg::eingang::{self, PEER_FRIST, Plattform, Pruefer};
use serde_json::Value;

/// A stand-in of the platform service: the answer to every question `peer`, after a wait; it counts the questions.
struct Attrappe {
    antwort: Option<Vec<u8>>,
    warte: Duration,
    gefragt: AtomicUsize,
}

impl Plattform for Attrappe {
    fn frage(&self, _anfrage: &[u8]) -> Option<Vec<u8>> {
        self.gefragt.fetch_add(1, Ordering::SeqCst);
        std::thread::sleep(self.warte);
        self.antwort.clone()
    }
}

/// The deadline of the check in a case `nach_frist` and the wait of its stand-in: the answer comes well after the deadline.
const KURZE_FRIST: Duration = Duration::from_millis(100);
const SPAET: Duration = Duration::from_millis(400);

/// One connection on the loopback through the check of the entrance: whether it was handed on, the bytes its client got
/// before the end, and the code of a refusal (its line is written through `abweisen`, as in the program).
fn peer_pruefen(
    pruefer: &Pruefer,
    abweisen: impl FnOnce(modellweg::codes::Code),
) -> (bool, Vec<u8>) {
    let horcher = TcpListener::bind("127.0.0.1:0").expect("bind");
    let mut klient = TcpStream::connect(horcher.local_addr().expect("addr")).expect("connect");
    klient.set_read_timeout(Some(FRIST)).expect("timeout");
    let (strom, _) = horcher.accept().expect("accept");
    let mut weiter = false;
    eingang::verbindung(strom, pruefer, |_| weiter = true, abweisen);
    let mut roh = Vec::new();
    let _ = klient.read_to_end(&mut roh);
    (weiter, roh)
}

/// The case `laufend`: that many requests with the certificate wait at a closed target, then `roh` is served; returns its
/// answer and how often it touched the target.
fn neben_laufenden(
    d: &Arc<modellweg::dienst::Dienst>,
    skript: &Skript,
    laufend: usize,
    roh: &[u8],
) -> (Vec<u8>, usize) {
    let faeden: Vec<_> = (0..laufend)
        .map(|_| {
            let d = Arc::clone(d);
            let roh = angemeldet(&post(&gemeinsam::koerper("x"), ""));
            std::thread::spawn(move || anfrage(&d, &roh))
        })
        .collect();
    let ende = Instant::now() + FRIST;
    while skript.verbunden.load(Ordering::SeqCst) < laufend {
        assert!(
            Instant::now() < ende,
            "the requests did not reach the target"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
    let antwort = anfrage(d, roh);
    let beruehrt = skript.verbunden.load(Ordering::SeqCst) - laufend;
    skript.oeffnen();
    for f in faeden {
        assert_eq!(Antwort::lies(&f.join().expect("thread")).status, 200);
    }
    (antwort, beruehrt)
}

#[test]
fn eingang_cases() {
    let datei = fall_datei("eingang.json");
    let faelle = datei["faelle"].as_array().expect("cases");
    assert_eq!(faelle.len(), 17);
    for fall in faelle {
        let name = text(&fall["name"]);
        let lage = &fall["lage"];
        let e = &fall["erwartet"];
        assert_eq!(lage["betriebsart"], "openai-lokal", "{name}");
        assert_eq!(text(&lage["schein"]), SCHEIN, "{name}");
        assert_eq!(text(&lage["sitzung"]), "s-2", "{name}");
        let roh = latin1(text(&fall["anfrage"]));
        let laufend = usize::try_from(lage["laufend"].as_u64().expect("laufend")).expect("small");
        let w = Wegwerf::neu("eingang");
        let skript = if laufend > 0 {
            Skript {
                tor: Some(Arc::new((Mutex::new(false), Condvar::new()))),
                ..Skript::ok()
            }
        } else {
            Skript::ok()
        };
        let d = dienst_mit_schein(
            &w,
            text(&lage["ziel"]),
            text(&lage["modell"]),
            text(&lage["schluessel"]),
            Box::new(skript.clone()),
        );

        let plattform = &lage["plattform"];
        let spaet = plattform["nach_frist"] == true;
        let attrappe = Arc::new(Attrappe {
            antwort: plattform["antwort"].as_str().map(|a| a.as_bytes().to_vec()),
            warte: if spaet { SPAET } else { Duration::ZERO },
            gefragt: AtomicUsize::new(0),
        });
        let frist = if spaet { KURZE_FRIST } else { PEER_FRIST };
        let pruefer = Pruefer::mit_frist(
            Arc::clone(&attrappe) as Arc<dyn Plattform>,
            "s-2".to_owned(),
            frist,
        );
        let (weiter, vor_dem_dienst) = peer_pruefen(&pruefer, |code| d.abweisen(code));
        assert_eq!(attrappe.gefragt.load(Ordering::SeqCst), 1, "{name}");

        if e["antwort"].is_null() {
            assert!(!weiter, "{name}: a refused peer was handed on");
            assert!(
                vor_dem_dienst.is_empty(),
                "{name}: a byte before the refusal"
            );
            assert_eq!(skript.verbunden.load(Ordering::SeqCst), 0, "{name}");
        } else {
            assert!(weiter, "{name}: the peer of the own session was refused");
            bedienen(name, e, &d, &skript, laufend, &roh);
        }
        zeile_pruefen(name, e, &w, laufend);
    }
}

/// A connection that passed the peer: its request is served by `d`, and the answer and the target are as `e` says.
fn bedienen(
    name: &str,
    e: &Value,
    d: &Arc<modellweg::dienst::Dienst>,
    skript: &Skript,
    laufend: usize,
    roh: &[u8],
) {
    let (antwort, beruehrt) = if laufend > 0 {
        neben_laufenden(d, skript, laufend, roh)
    } else {
        let a = anfrage(d, roh);
        (a, skript.verbunden.load(Ordering::SeqCst))
    };
    let antwort = Antwort::lies(&antwort);
    assert_eq!(
        i64::from(antwort.status),
        e["antwort"]["status"].as_i64().expect("status"),
        "{name}"
    );
    assert_eq!(
        antwort.koerper,
        latin1(text(&e["antwort"]["koerper"])),
        "{name}"
    );
    if e["ziel_beruehrt"] == true {
        assert_eq!(beruehrt, 1, "{name}");
        let gesehen = skript.gesehen();
        assert_eq!(gesehen, vec![latin1(text(&e["an_ziel"]))], "{name}");
        assert!(
            !gemeinsam::enthaelt(&gesehen[0], SCHEIN.as_bytes()),
            "{name}"
        );
    } else {
        assert_eq!(beruehrt, 0, "{name}: the target was touched");
    }
}

/// Exactly one line of the case (beside the lines of the requests that ran before in the case `laufend`), with the fields
/// that `e` names; no line carries the certificate.
fn zeile_pruefen(name: &str, e: &Value, w: &Wegwerf, laufend: usize) {
    let alle = zeilen(&w.protokoll());
    let eigene: Vec<&Value> = if laufend > 0 {
        alle.iter()
            .filter(|z| z["ergebnis"] != "weitergereicht")
            .collect()
    } else {
        alle.iter().collect()
    };
    assert_eq!(eigene.len(), 1, "{name}: {alle:?}");
    for feld in ["ergebnis", "grund", "status", "pfad"] {
        assert_eq!(eigene[0][feld], e["zeile"][feld], "{name}: {feld}");
    }
    for z in &alle {
        assert!(
            !z.to_string().contains(SCHEIN),
            "{name}: the certificate in a line"
        );
    }
}

/// The certificate is checked for every request, never once for good: the service with a certificate refuses a request
/// without it, serves one with it, and refuses the next one without it again, each with its own line.
#[test]
fn every_request_is_checked() {
    let w = Wegwerf::neu("eingang-folge");
    let skript = Skript::ok();
    let d = dienst_mit_schein(
        &w,
        "https://modelle.firma.beispiel.invalid/v1",
        gemeinsam::MODELL,
        gemeinsam::SCHLUESSEL,
        Box::new(skript.clone()),
    );
    let ohne = post(&gemeinsam::koerper("x"), "");
    let status: Vec<u16> = [ohne.clone(), angemeldet(&ohne), ohne]
        .iter()
        .map(|roh| Antwort::lies(&anfrage(&d, roh)).status)
        .collect();
    assert_eq!(status, [403, 200, 403]);
    assert_eq!(skript.verbunden.load(Ordering::SeqCst), 1);
    let gruende: Vec<Value> = zeilen(&w.protokoll())
        .iter()
        .map(|z| z["grund"].clone())
        .collect();
    assert_eq!(
        gruende,
        [
            Value::from("mw.schein_falsch"),
            Value::Null,
            Value::from("mw.schein_falsch")
        ]
    );
}
