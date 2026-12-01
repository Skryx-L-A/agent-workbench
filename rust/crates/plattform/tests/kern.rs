//! The cases of the form `steuer` of the stages 9 to 13 and the valid cases of `projekt_neu` and the runs, through the core of
//! the service with a dummy of the system part. Each case of `rust/spec/windows-einschluss/faelle/` that needs the service
//! gets its situation (`lage`) here as a world of processes, tokens and listeners ([`welt`], [`lage`]); the line of the case
//! goes through the stages 1 to 8 and then to the core, and the answer must be the expected one.
//!
//! Also here: the counter checks of the core, each with the weakness it shows (`regel4_ohne_job`, `breakaway_erlaubt`,
//! `leer_ohne_bestaetigung`, `aufraeumen_haengt_an_pruefung`, `rechte_mit_vm_read`).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use plattform::kern::{
    ANGEHALTEN_WARTEN, Eintrag, Hoerer, JOB_GRENZEN, JOB_VERBOTEN, Kern, Prozessdaten,
    RECHTE_AGENT, RECHTE_AUFRUFER, RECHTE_VERBOTEN, System, Token, ZUSTAND_WARTEN,
};
use plattform::steuerpipe::{Aufrufer, Bediener};
use plattform::tabelle::{HALTEFRIST, Uhr};
use plattform::{Antwort, Code, Zustand, anfrage};
use serde_json::{Value, json};

const ICH: &str = "S-1-5-21-1-2-3-1001";
const FREMD: &str = "S-1-5-21-1-2-3-1002";
const PROJEKT: &str = "S-1-15-2-1-2-3-4-5-6-7";
const ANDERES: &str = "S-1-15-2-9-9-9-9-9-9-9";
/// The SID of the capability `werkbankEinschluss` in the dummy, and another capability.
const FAEHIG: &str = "S-1-15-3-1024-1-2-3-4-5-6-7-8";
const FREMD_FAEHIG: &str = "S-1-15-3-1024-9-9-9-9-9-9-9-9";
const O: &str = "3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f";

/// "Lauf starten", the caller (starter of the form `geerbt`), the agent and the forwarders.
const LAUF: u32 = 50;
const STARTER: u32 = 100;
const AGENT: u32 = 4242;

/// A clock that moves only when the test says so.
#[derive(Clone)]
struct Testuhr(Arc<Mutex<Instant>>);

impl Testuhr {
    fn weiter(&self, d: Duration) {
        let mut t = self.0.lock().expect("Uhr");
        *t += d;
    }
}

impl Uhr for Testuhr {
    fn jetzt(&self) -> Instant {
        *self.0.lock().expect("Uhr")
    }
}

/// What the dummy knows of an openable process: its token and its handle data.
#[derive(Clone)]
struct Bild {
    nutzer: String,
    appcontainer: Option<String>,
    start: u64,
    im_job: bool,
    /// Whether the token can be opened (the access list of the token allows the service).
    token_offen: bool,
    faehigkeiten: Vec<String>,
}

/// The dummy of the system part.
#[derive(Default)]
struct Probe {
    liste: Vec<Eintrag>,
    token: BTreeMap<u32, Bild>,
    hoerer: BTreeMap<u16, Hoerer>,
    aktive: Mutex<Option<u32>>,
    rechte: Mutex<Vec<(u32, u32)>>,
    jobs: Mutex<Vec<(u64, u32, u32)>>,
    /// Processes that each new job holds besides the agent (children of the agent).
    im_job: Vec<u32>,
    beendet: Mutex<Vec<u64>>,
    schlaf: Mutex<Duration>,
    /// So many reads of the list show the agent in `vorher` (a state before its suspension) instead of suspended.
    vorlauf: Mutex<(usize, bool)>,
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
        self.token.get(&pid).map(|t| {
            (
                pid,
                Prozessdaten {
                    start: t.start,
                    im_job: t.im_job,
                },
            )
        })
    }

    fn token(&self, griff: &u32) -> Option<Token> {
        self.token
            .get(griff)
            .filter(|t| t.token_offen)
            .map(|t| Token {
                nutzer: t.nutzer.clone(),
                appcontainer: t.appcontainer.clone(),
                faehigkeiten: t.faehigkeiten.clone(),
            })
    }

    fn faehigkeit_sid(&self) -> Option<String> {
        Some(FAEHIG.to_owned())
    }

    fn hoerer(&self, port: u16) -> Option<Hoerer> {
        Some(self.hoerer.get(&port).cloned().unwrap_or_default())
    }

    fn job_pids(&self, job: &Job) -> Option<Vec<u32>> {
        Some(job.pids.clone())
    }

    fn job(&self, agent: u32, aufrufer: u32, id: u64) -> Option<Job> {
        self.jobs
            .lock()
            .expect("jobs")
            .extend([(id, agent, aufrufer)]);
        let mut pids = vec![agent];
        pids.extend(&self.im_job);
        Some(Job { id, pids })
    }

    fn aktive(&self, _job: &Job) -> Option<u32> {
        *self.aktive.lock().expect("aktive")
    }

    fn beenden(&self, job: &Job) {
        self.beendet.lock().expect("beendet").extend([job.id]);
    }

    fn schlafen(&self, dauer: Duration) -> bool {
        *self.schlaf.lock().expect("schlaf") += dauer;
        std::thread::sleep(dauer);
        true
    }
}

fn eintrag(pid: u32, eltern: u32, start: u64, angehalten: bool) -> Eintrag {
    Eintrag {
        pid,
        eltern,
        start,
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
        faehigkeiten: vec![FAEHIG.to_owned()],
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
    p
}

type K = Kern<Probe, Testuhr>;

fn kern(p: Probe) -> (K, Testuhr) {
    let uhr = Testuhr(Arc::new(Mutex::new(Instant::now())));
    (Kern::neu(p, uhr.clone(), true), uhr)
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

fn mit_liste(mut p: Probe, pid: u32, f: impl FnOnce(&mut Eintrag)) -> Probe {
    f(p.liste.iter_mut().find(|e| e.pid == pid).expect("pid"));
    p
}

/// The situation of a case: the world, what happens before the line, and who sends it. `None` for a case whose stage the
/// service does not have yet (14 to 17, `peer`, `projekt_loeschen`).
/// What happens before the line of a case.
type Vorher = Box<dyn Fn(&K, &Testuhr)>;

// one arm per case: the list is the table of the situations
#[allow(clippy::too_many_lines)]
fn lage(name: &str) -> Option<(Probe, Vorher, &'static str)> {
    let nichts: Vorher = Box::new(|_, _| {});
    let projekt: Vorher = Box::new(|k, _| neu(k, ICH));
    let mit_lauf: Vorher = Box::new(|k, _| {
        neu(k, ICH);
        lauf(k);
    });
    let w = welt();
    Some(match name {
        "steuer-projekt-neu"
        | "steuer-projekt-unbekannt"
        | "steuer-sitzung-unbekannt"
        | "steuer-lauf-zustand-unbekannt" => (w, nichts, ICH),
        "steuer-projekt-neu-wiederholt"
        | "steuer-lauf-start"
        | "steuer-lauf-start-geerbt"
        | "steuer-lauf-start-ein-port"
        | "steuer-port-fremd-bruecke"
        | "steuer-port-fremd-dienst"
        | "steuer-port-fremd-kein-hoerer" => (w, projekt, ICH),
        "steuer-lauf-ende" | "steuer-sitzung-besteht" | "steuer-lauf-zustand-offen" => {
            (w, mit_lauf, ICH)
        }
        "steuer-lauf-ende-anderer-lebt" => (
            w,
            Box::new(|k, _| {
                neu(k, ICH);
                lauf(k);
                lauf2(k);
            }),
            ICH,
        ),
        "steuer-port-fremd-anderer-lauf" => (
            w,
            Box::new(|k, _| {
                neu(k, ICH);
                lauf2(k);
            }),
            ICH,
        ),
        "steuer-lauf-zustand-fremde-person" | "steuer-lauf-ende-fremde-person" => {
            (w, mit_lauf, FREMD)
        }
        "steuer-projekt-unbekannt-fremde-person" => (w, Box::new(|k, _| neu(k, FREMD)), ICH),
        "steuer-lauf-zustand-leer" => (
            w,
            Box::new(|k, _| {
                neu(k, ICH);
                lauf(k);
                leeren(k, 1);
            }),
            ICH,
        ),
        // the message of the completion port comes 200 ms after the request (the test sends it, see below)
        "steuer-lauf-zustand-leer-nachricht-spaet" => (
            w,
            Box::new(|k, _| {
                neu(k, ICH);
                lauf(k);
                *k.system().aktive.lock().expect("aktive") = Some(0);
            }),
            ICH,
        ),
        "steuer-lauf-zustand-geschlossen" => (
            w,
            Box::new(|k, _| {
                neu(k, ICH);
                lauf(k);
                k.aufrufer_beendet(1);
            }),
            ICH,
        ),
        "steuer-lauf-zustand-nach-haltefrist" | "steuer-lauf-start-nach-haltefrist" => (
            w,
            Box::new(|k, uhr| {
                neu(k, ICH);
                lauf(k);
                leeren(k, 1);
                uhr.weiter(HALTEFRIST);
            }),
            ICH,
        ),
        "steuer-sitzung-besteht-leer" => (
            w,
            Box::new(|k, uhr| {
                neu(k, ICH);
                lauf(k);
                leeren(k, 1);
                uhr.weiter(Duration::from_secs(59));
            }),
            ICH,
        ),
        "steuer-sitzung-besteht-geschlossen" => (
            w,
            Box::new(|k, uhr| {
                neu(k, ICH);
                lauf(k);
                k.aufrufer_beendet(1);
                uhr.weiter(Duration::from_secs(59));
            }),
            ICH,
        ),
        "steuer-prozess-laeuft" => (mit_liste(w, AGENT, |e| e.angehalten = false), projekt, ICH),
        "steuer-stufe-12-vor-13" => (mit_liste(w, AGENT, |e| e.angehalten = false), projekt, ICH),
        // the run s-1 has the agent 201; the agent 4242 of the line is not suspended
        "steuer-stufe-10-vor-12" => (
            mit_liste(w, AGENT, |e| e.angehalten = false),
            Box::new(|k, _| {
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
        _ => return None,
    })
}

/// The cases that wait for a later step (the stages 14 to 17 and `peer` come with the steps N2 and G4).
const SPAETER: &[&str] = &[
    "steuer-aufrufer-peer-fremd",
    "steuer-ausnahme-bleibt",
    "steuer-helfer-fehlt-neu",
    "steuer-lauf-lebt",
    "steuer-peer-ohne-job",
    "steuer-peer-pid",
    "steuer-peer-tcp",
    "steuer-peer-unbekannt",
    "steuer-projekt-loeschen",
    "steuer-projekt-loeschen-wiederholt",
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
        let Some((probe, vorher, sid)) = lage(name) else {
            assert!(SPAETER.contains(&name.as_str()), "{name}: ohne Lage");
            continue;
        };
        let (k, uhr) = kern(probe);
        vorher(&k, &uhr);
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
        } else if erw["antwort"].is_null() {
            assert_eq!(ist, json!({"ok": true}), "{name}");
        } else {
            assert_eq!(ist, erw["antwort"], "{name}");
        }
        gefahren += 1;
    }
    // 61 cases of the form steuer before the addendum of 30.11.2026 and 15 new; of them 30 fail a stage 1 to 8 and 10 wait
    // for a later step, the other 36 run here
    assert_eq!(namen.len(), 76);
    assert_eq!(gefahren, 36);
}

#[test]
fn der_lauf_traegt_die_rechte_und_den_aufrufer() {
    let (k, _) = kern(welt());
    neu(&k, ICH);
    lauf(&k);
    let rechte = k.system().rechte.lock().expect("rechte").clone();
    assert_eq!(rechte, [(STARTER, RECHTE_AUFRUFER), (AGENT, RECHTE_AGENT)]);
    assert_eq!(
        *k.system().jobs.lock().expect("jobs"),
        [(1, AGENT, STARTER)]
    );
    assert_eq!(
        frage(&k, &wer(ICH), &zustand("s-1")),
        Antwort::Zustand(Zustand::Offen)
    );
}

#[test]
fn lauf_ende_beendet_den_job_und_gibt_die_sitzung_frei() {
    let (k, _) = kern(welt());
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

#[test]
fn ohne_projekt_neu_im_ausgelieferten_bau_kein_lauf() {
    let uhr = Testuhr(Arc::new(Mutex::new(Instant::now())));
    let k = Kern::neu(welt(), uhr, false);
    let z = format!("{{\"op\":\"projekt_neu\",\"ordner\":\"{O}\"}}\n");
    // EP3: the delivered build refuses `projekt_neu` until the network limit exists
    assert_eq!(frage(&k, &wer(ICH), &z), Antwort::Fehler(Code::Intern));
    assert_eq!(
        frage(&k, &wer(ICH), &start("s-1", AGENT, "50101")),
        Antwort::Fehler(Code::ProjektUnbekannt)
    );
    assert!(k.system().jobs.lock().expect("jobs").is_empty());
}

#[test]
fn ohne_job_oder_liste_intern_und_kein_eintrag() {
    // the process list cannot be read
    let (k, _) = kern(Probe::default());
    let z = format!("{{\"op\":\"projekt_neu\",\"ordner\":\"{O}\"}}\n");
    assert!(matches!(frage(&k, &wer(ICH), &z), Antwort::Projekt { .. }));
    let p = |w: Probe| {
        let (k, _) = kern(w);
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
    // never read
    let mut w = welt();
    w.token.get_mut(&AGENT).expect("Agent").token_offen = false;
    assert_eq!(p(w), Antwort::Fehler(Code::ProzessFalsch));
    let mut w = welt();
    w.token.get_mut(&STARTER).expect("Starter").token_offen = false;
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
        let (k, _) = kern(w);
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
    let (k, _) = kern(w);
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
    let (k, _) = kern(welt_63());
    neu(&k, ICH);
    assert_eq!(
        frage(&k, &wer(ICH), &start("s-2", 201, "50103")),
        Antwort::Ok
    );
    // in the job of run s-1 it does not
    let (k, _) = kern(welt_63());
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
    let (k, _) = kern(welt());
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
    let (k, _) = kern(welt());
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
    let (k, _) = kern(welt());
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
/// job ends, its ports are free, and `lauf_zustand` says `geschlossen`. A run that is `leer` stays `leer`.
#[test]
fn aufraeumen_haengt_an_pruefung() {
    let (k, _) = kern(welt());
    neu(&k, ICH);
    lauf(&k);
    k.aufrufer_beendet(1);
    assert_eq!(*k.system().beendet.lock().expect("beendet"), [1]);
    assert_eq!(
        frage(&k, &wer(ICH), &zustand("s-1")),
        Antwort::Zustand(Zustand::Geschlossen)
    );
    // the ports of the run are free for another run
    assert_eq!(
        frage(&k, &wer(ICH), &start("s-2", 201, "50101")),
        Antwort::Ok
    );
    // a run that emptied by itself before its caller ended
    leeren(&k, 2);
    k.aufrufer_beendet(2);
    assert_eq!(*k.system().beendet.lock().expect("beendet"), [1]);
    assert_eq!(
        frage(&k, &wer(ICH), &zustand("s-2")),
        Antwort::Zustand(Zustand::Leer)
    );
    // an unknown run changes nothing
    k.aufrufer_beendet(9);
    assert_eq!(*k.system().beendet.lock().expect("beendet"), [1]);
}

#[test]
fn spaetere_ops_bleiben_fail_closed() {
    let (k, _) = kern(welt());
    for z in [
        format!("{{\"op\":\"projekt_loeschen\",\"ordner\":\"{O}\"}}\n"),
        "{\"op\":\"peer\",\"pid\":4242}\n".to_owned(),
    ] {
        assert_eq!(frage(&k, &wer(ICH), &z), Antwort::Fehler(Code::Intern));
    }
}

/// Counter check `fremde_capability_angenommen`: the agent carries exactly the capability `werkbankEinschluss`; none, another
/// one or one more is refused.
#[test]
fn fremde_capability_angenommen() {
    let p = |faehig: &[&str]| {
        let mut w = welt();
        w.token.get_mut(&AGENT).expect("Agent").faehigkeiten =
            faehig.iter().map(|s| (*s).to_owned()).collect();
        let (k, _) = kern(w);
        neu(&k, ICH);
        frage(&k, &wer(ICH), &start("s-1", AGENT, "50101"))
    };
    let falsch = Antwort::Fehler(Code::ProzessFalsch);
    assert_eq!(p(&[FAEHIG]), Antwort::Ok);
    assert_eq!(p(&[]), falsch);
    assert_eq!(p(&[FREMD_FAEHIG]), falsch);
    assert_eq!(p(&[FAEHIG, FREMD_FAEHIG]), falsch);
    assert_eq!(p(&[FREMD_FAEHIG, FAEHIG]), falsch);
    assert_eq!(p(&[FAEHIG, FAEHIG]), falsch);
    assert_eq!(plattform::kern::FAEHIGKEIT, "werkbankEinschluss");
}

/// The rule for "angehalten" (decision of the orchestrator, 30.11.2026): the check waits only while the thread of the agent stands
/// before its first run, at most 500 ms; any other state is refused at once (counter check `wiederholung_bei_gelaufenem`).
#[test]
fn angehalten_warten_nur_vor_dem_ersten_lauf() {
    let p = |zahl: usize, vor: bool| {
        let w = welt();
        *w.vorlauf.lock().expect("vorlauf") = (zahl, vor);
        let (k, _) = kern(w);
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
    let (k, _) = kern(w);
    neu(&k, ICH);
    assert_eq!(
        frage(&k, &wer(ICH), &start("s-1", AGENT, "50101,50102")),
        Antwort::Fehler(Code::PortFremd)
    );
}
