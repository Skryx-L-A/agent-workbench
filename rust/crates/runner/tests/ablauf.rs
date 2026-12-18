//! The course of the runner over more than one message: coupling and assignment against the core of the assignment point
//! (crate vergabe, module `stelle`), the end of a session, the abort, the loss of the service, a new start, and the failures
//! of chain, state folder and network. Keys come from fixed seeds; they are invented.

mod hilfe;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use serde_json::{Map, Value, json};
use vergabe::empfang::DienstAntwort;
use vergabe::form::{lies_streng, unterschreiben};
use vergabe::stelle::{Anforderung, Stelle};

use hilfe::Umwelt;
use runner::ablage::Geraeteschluessel;
use runner::ablauf::{Abholung, Ende, Netzfehler, Runner, Transport, Uhr, Welt};
use runner::codes::Code;
use runner::koppeln::{Geraet, koppeln};
use runner::rahmen::Sitzung;
use runner::zustand::{Bestand, Eintrag, Kopplung};

const T0: i64 = 1_765_843_200_000;
const PERSON: &str = "ps_0123456789abcdef0123456789abcdef";

fn start() -> Map<String, Value> {
    let Value::Object(o) = json!({"fassung": 1, "harness": "pi", "modell": "qwen3:8b", "route": "lokal-intern",
        "kunde": null, "arbeitsordner": "/srv/beispiel/projekt"})
    else {
        panic!("kein Objekt");
    };
    o
}

/// Changes an answer of the assignment point on its way to the runner, as anyone who writes the HTTPS answer can.
type Faelscher = Box<dyn FnMut(Value) -> Value>;

/// The core of the assignment point behind the trait of the network, with its key (seed `[1; 32]`, as in [`Lauf`]).
struct AnStelle {
    stelle: Rc<RefCell<Stelle>>,
    uhr: Rc<Cell<i64>>,
    weg: bool,
    schluessel: Geraeteschluessel,
    /// The answer to the next request of this kind is lost after the assignment point handled the request.
    verlieren: Option<&'static str>,
    /// Every answer to a request of this kind is changed on its way.
    faelschen: Option<(&'static str, Faelscher)>,
    /// Every answer of the assignment point with the kind of its request, before any change.
    antworten: Vec<(String, Value)>,
}

impl AnStelle {
    fn neu(stelle: Rc<RefCell<Stelle>>, uhr: Rc<Cell<i64>>) -> AnStelle {
        AnStelle {
            stelle,
            uhr,
            weg: false,
            schluessel: Geraeteschluessel::aus_seed([1; 32]),
            verlieren: None,
            faelschen: None,
            antworten: Vec::new(),
        }
    }

    /// The last true answer to a request of the kind `art`.
    fn zuletzt(&self, art: &str) -> &Value {
        self.antworten
            .iter()
            .rev()
            .find(|(a, _)| a == art)
            .map(|(_, v)| v)
            .expect("eine Antwort")
    }
}

impl Transport for AnStelle {
    fn senden(&mut self, anfrage: &[u8]) -> Result<Vec<u8>, Netzfehler> {
        if self.weg {
            return Err(Netzfehler);
        }
        let art = lies_streng(anfrage)
            .and_then(|a| a.get("art").and_then(Value::as_str).map(str::to_owned))
            .expect("art");
        let antwort = self
            .stelle
            .borrow_mut()
            .anfrage(anfrage, self.uhr.get(), &self.schluessel);
        self.antworten.push((art.clone(), antwort.clone()));
        if self.verlieren.is_some_and(|v| v == art) {
            self.verlieren = None;
            return Err(Netzfehler);
        }
        let antwort = match &mut self.faelschen {
            Some((a, f)) if *a == art => f(antwort),
            _ => antwort,
        };
        Ok(antwort.to_string().into_bytes())
    }
}

/// How an answer of the assignment point is forged on its way (contract vergabe, section 15).
#[derive(Debug, Clone, Copy)]
enum Faelschung {
    /// The form before the decision: no `signatur`, no `geraet`, no `folge`.
    Unsigniert,
    /// Bound as the assignment point binds, but signed by another key.
    FremdeSignatur,
    /// Signed with the key of the assignment point, but for another device.
    FalschesGeraet,
    /// Signed with the key of the assignment point, but for the request before: an old answer again.
    FalscheFolge,
}

const FAELSCHUNGEN: [Faelschung; 4] = [
    Faelschung::Unsigniert,
    Faelschung::FremdeSignatur,
    Faelschung::FalschesGeraet,
    Faelschung::FalscheFolge,
];

fn gefaelscht(f: Faelschung, antwort: Value) -> Value {
    let Value::Object(mut a) = antwort else {
        panic!("kein Objekt");
    };
    a.remove("signatur");
    let seed = match f {
        Faelschung::Unsigniert => {
            a.remove("geraet");
            a.remove("folge");
            return Value::Object(a);
        }
        Faelschung::FremdeSignatur => [9; 32],
        Faelschung::FalschesGeraet => {
            a.insert("geraet".into(), json!("cd".repeat(32)));
            [1; 32]
        }
        Faelschung::FalscheFolge => {
            let folge = a.get("folge").and_then(Value::as_i64).expect("folge");
            a.insert("folge".into(), json!(folge - 1));
            [1; 32]
        }
    };
    let s = Geraeteschluessel::aus_seed(seed);
    Value::Object(unterschreiben(a, &s).expect("signiert"))
}

/// Every answer to a request of the kind `art` forged with `f`.
fn faelscher(art: &'static str, f: Faelschung) -> (&'static str, Faelscher) {
    let faelschen: Faelscher = Box::new(move |a| gefaelscht(f, a));
    (art, faelschen)
}

struct Zeiger(Rc<Cell<i64>>);

impl Uhr for Zeiger {
    fn jetzt_ms(&self) -> i64 {
        self.0.get()
    }
}

/// A coupled runner and the assignment point, coupled through `koppeln` with the confirmation of a human in between.
struct Lauf {
    stelle: Rc<RefCell<Stelle>>,
    server_schluessel: Geraeteschluessel,
    uhr: Rc<Cell<i64>>,
    netz: AnStelle,
    runner: Runner,
    geraet: String,
    u: Umwelt,
    /// What the coupling showed for the human, with the number of waits before it.
    angezeigt: Vec<(String, u32)>,
}

impl Lauf {
    fn gekoppelt() -> Lauf {
        Lauf::koppeln_mit(None).expect("gekoppelt")
    }

    /// The coupling, with the answers to the requests of one kind changed on their way.
    fn koppeln_mit(faelschen: Option<(&'static str, Faelscher)>) -> Result<Lauf, Code> {
        let server_schluessel = Geraeteschluessel::aus_seed([1; 32]);
        let geraet_schluessel = Geraeteschluessel::aus_seed([2; 32]);
        let uhr = Rc::new(Cell::new(T0));
        let stelle = Rc::new(RefCell::new(Stelle::neu(
            T0,
            server_schluessel.oeffentlich(),
        )));
        let praefix = &formate::kette::sha256_hex(&server_schluessel.oeffentlich())[..32];
        let code = format!("kc-abcdefghijklmnopqrstuvwxyz-{praefix}");
        stelle
            .borrow_mut()
            .code_anlegen(&formate::kette::sha256_hex(code.as_bytes()), PERSON, T0)
            .expect("Code");
        let mut netz = AnStelle::neu(Rc::clone(&stelle), Rc::clone(&uhr));
        netz.faelschen = faelschen;
        let s2 = Rc::clone(&stelle);
        let u2 = Rc::clone(&uhr);
        let runden = Cell::new(0_u32);
        let mut angezeigt = Vec::new();
        // The human confirms at the assignment point while the runner waits.
        let mut warten = |_: Duration| {
            runden.set(runden.get() + 1);
            u2.set(u2.get() + 2000);
            if runden.get() == 2 {
                s2.borrow_mut()
                    .kopplung_entscheiden("kp-1", PERSON, true, u2.get(), u2.get() + 1)
                    .expect("bestaetigt");
            }
        };
        let geraet = Geraet {
            oeffentlich: geraet_schluessel.oeffentlich(),
            signierer: &geraet_schluessel,
        };
        let mut anzeigen = |f: &str| angezeigt.push((f.to_owned(), runden.get()));
        let kopplung = koppeln(
            &code,
            &geraet,
            &Zeiger(Rc::clone(&uhr)),
            &mut netz,
            &mut warten,
            &mut anzeigen,
        )?;
        netz.faelschen = None;
        assert_eq!(kopplung.person, PERSON);
        assert_eq!(kopplung.server_schluessel, server_schluessel.oeffentlich());
        let id = kopplung.geraet.clone();
        let runner = Runner::neu(Bestand::neu(kopplung), Box::new(geraet_schluessel));
        Ok(Lauf {
            stelle,
            server_schluessel,
            uhr,
            netz,
            runner,
            geraet: id,
            u: Umwelt::default(),
            angezeigt,
        })
    }

    fn welt(&mut self) -> (Welt<'_>, &mut Runner) {
        self.u.uhr.0.set(self.uhr.get());
        (
            Welt {
                uhr: &self.u.uhr,
                server: &mut self.netz,
                dienst: &mut self.u.dienst,
                ablage: &mut self.u.ordner,
                protokoll: &mut self.u.kette,
            },
            &mut self.runner,
        )
    }

    fn schritt(&mut self) -> Result<Abholung, Ende> {
        self.uhr.set(self.uhr.get() + 1000);
        let (mut w, r) = self.welt();
        r.schritt(&mut w)
    }

    /// Every answer to a request of the kind `art` forged with `f` from now on.
    fn faelschen(&mut self, art: &'static str, f: Faelschung) {
        self.netz.faelschen = Some(faelscher(art, f));
    }

    /// The word of the last true answer to a request of the kind `art`: `ergebnis`, or `code` for a refusal.
    fn zuletzt(&self, art: &str) -> String {
        let a = self.netz.zuletzt(art);
        a.get("ergebnis")
            .or_else(|| a.get("code"))
            .and_then(Value::as_str)
            .expect("Wort")
            .to_owned()
    }

    fn offen(&self) -> usize {
        self.runner.bestand().offen.len()
    }

    fn vergeben(&mut self) -> String {
        let s = start();
        let a = Anforderung {
            person: PERSON,
            geraet: &self.geraet,
            start: &s,
            pfadform: start::Pfadform::Posix,
            gueltig_ms: 60_000,
        };
        let jetzt = self.uhr.get();
        self.stelle
            .borrow_mut()
            .ausstellen(&a, jetzt, &self.server_schluessel)
            .expect("ausgestellt")
    }
}

#[test]
fn coupling_assignment_start_and_end_against_the_assignment_point() {
    let mut l = Lauf::gekoppelt();
    assert_eq!(l.schritt(), Ok(Abholung::Leer));
    let v = l.vergeben();
    assert_eq!(l.schritt(), Ok(Abholung::Nachricht));
    assert_eq!(l.u.dienst.gestartet, vec![start()]);
    // The outcome `gestartet` goes out with the next step; the assignment point takes it.
    assert_eq!(l.schritt(), Ok(Abholung::Leer));
    assert_eq!(l.runner.bestand().offen, [] as [runner::zustand::Offen; 0]);
    l.u.dienst.endet("s-1", Some("0"));
    assert_eq!(l.schritt(), Ok(Abholung::Leer));
    assert_eq!(l.runner.bestand().offen, [] as [runner::zustand::Offen; 0]);
    let jetzt = l.uhr.get();
    // The assignment point knows the end: an abort is refused now.
    assert_eq!(
        l.stelle
            .borrow_mut()
            .abbrechen(PERSON, &v, jetzt, &l.server_schluessel)
            .map_err(vergabe::codes::Code::code),
        Err("vg.bereits_beendet")
    );
    let zeilen: Vec<&str> =
        l.u.kette
            .zeilen
            .iter()
            .filter_map(|z| z["ergebnis"].as_str())
            .collect();
    assert_eq!(zeilen, ["gestartet", "beendet"]);
    // `folge` was written before every request.
    let gesendet = l.u.ordner.folgen.last().copied().expect("gesichert");
    assert_eq!(gesendet, l.runner.bestand().kopplung.folge);
}

#[test]
fn an_abort_of_the_assignment_point_ends_the_session_and_reports_after_the_list() {
    let mut l = Lauf::gekoppelt();
    let v = l.vergeben();
    assert_eq!(l.schritt(), Ok(Abholung::Nachricht));
    assert_eq!(l.schritt(), Ok(Abholung::Leer));
    let jetzt = l.uhr.get();
    l.stelle
        .borrow_mut()
        .abbrechen(PERSON, &v, jetzt, &l.server_schluessel)
        .expect("Abbruch");
    l.schritt().expect("Abbruch abgeholt");
    assert_eq!(l.u.dienst.beendet, ["s-1"]);
    // No outcome before the list shows the end.
    assert_eq!(l.runner.bestand().offen, [] as [runner::zustand::Offen; 0]);
    assert_eq!(l.runner.bestand().vergaben[&v].ende, None);
    l.u.dienst.endet("s-1", Some("129"));
    l.schritt().expect("Ende");
    assert_eq!(l.runner.bestand().vergaben[&v].ende, Some("abgebrochen"));
    assert_eq!(l.runner.bestand().offen, [] as [runner::zustand::Offen; 0]);
}

#[test]
fn a_lost_session_ends_with_dienst_weg() {
    let mut l = Lauf::gekoppelt();
    let v = l.vergeben();
    assert_eq!(l.schritt(), Ok(Abholung::Nachricht));
    l.u.dienst.liste.clear();
    l.netz.weg = true;
    assert_eq!(l.schritt(), Ok(Abholung::Netz));
    let o = &l.runner.bestand().offen;
    assert_eq!(o.len(), 2, "gestartet und beendet warten");
    assert_eq!(o[1].ausgang.code.as_deref(), Some(Code::DienstWeg.code()));
    assert_eq!(o[1].vergabe, v);
    // After the network is back both go out in their order.
    l.netz.weg = false;
    l.schritt().expect("gesendet");
    assert_eq!(l.runner.bestand().offen, [] as [runner::zustand::Offen; 0]);
}

fn einfach() -> (Runner, Umwelt) {
    let k = Kopplung {
        person: PERSON.into(),
        geraet: "ab".repeat(32),
        server_schluessel: [5; 32],
        folge: 3,
    };
    (
        Runner::neu(
            Bestand::neu(k),
            Box::new(Geraeteschluessel::aus_seed([2; 32])),
        ),
        Umwelt::default(),
    )
}

/// Before 17.12.2026 `after_a_crash_an_assignment_without_outcome_and_session_is_aborted`, with `abgebrochen` (review M1).
#[test]
fn after_a_crash_an_assignment_without_outcome_and_session_is_unclear_not_aborted() {
    let (mut r, mut u) = einfach();
    let mut b = r.bestand().clone();
    b.vergaben.insert(
        "vg-1-1".into(),
        Eintrag {
            ablauf_ms: T0,
            ..Eintrag::default()
        },
    );
    r = Runner::neu(b, Box::new(Geraeteschluessel::aus_seed([2; 32])));
    r.liste(&mut u.welt(), &[]).expect("Liste");
    let o = &r.bestand().offen;
    assert_eq!(o.len(), 1);
    assert_eq!(o[0].ausgang.ergebnis, "abgelehnt");
    assert_eq!(o[0].ausgang.code.as_deref(), Some(Code::StartUnklar.code()));
    assert_eq!(o[0].ausgang.sitzung, None);
}

#[test]
fn without_a_line_nothing_starts() {
    let mut l = Lauf::gekoppelt();
    l.u.kette.nicht_bereit = true;
    l.vergeben();
    l.schritt().expect("Schritt");
    assert_eq!(l.u.dienst.gestartet, [] as [Map<String, Value>; 0]);
    let o = &l.runner.bestand().offen;
    assert_eq!(o[0].ausgang.ergebnis, "abgelehnt");
    assert_eq!(o[0].ausgang.code.as_deref(), Some(Code::Protokoll.code()));
}

#[test]
fn a_failed_line_after_the_start_ends_the_session_again() {
    let mut l = Lauf::gekoppelt();
    l.u.kette.kaputt = true;
    let v = l.vergeben();
    l.schritt().expect("Schritt");
    assert_eq!(l.u.dienst.gestartet.len(), 1);
    assert_eq!(l.u.dienst.beendet, ["s-1"]);
    l.u.dienst.endet("s-1", Some("129"));
    l.schritt().expect("Schritt");
    let e = &l.runner.bestand().vergaben[&v];
    assert_eq!(e.ende, Some("abgebrochen"));
    assert_eq!(e.abbruch_code.as_deref(), Some(Code::Protokoll.code()));
}

#[test]
fn a_state_folder_that_cannot_be_written_stops_the_runner_before_a_start() {
    let mut l = Lauf::gekoppelt();
    l.vergeben();
    l.u.ordner.kaputt = true;
    assert_eq!(l.schritt(), Err(Ende::Zustand));
    assert_eq!(l.u.dienst.gestartet, [] as [Map<String, Value>; 0]);
}

#[test]
fn without_the_service_no_assignment_is_fetched() {
    let mut l = Lauf::gekoppelt();
    l.vergeben();
    l.u.dienst.weg = true;
    assert_eq!(l.schritt(), Ok(Abholung::Leer));
    assert!(!l.runner.dienst_verbunden());
    l.u.dienst.weg = false;
    assert_eq!(l.schritt(), Ok(Abholung::Nachricht));
}

/// Before 17.12.2026 `an_unknown_answer_of_the_service_leaves_the_assignment_to_the_next_list`: the fake started no session, and
/// the next list gave `abgebrochen` (review M1).
#[test]
fn an_unknown_answer_of_the_service_gives_no_abort_while_the_session_runs() {
    let mut l = Lauf::gekoppelt();
    l.u.dienst.ohne_antwort = true;
    let v = l.vergeben();
    l.schritt().expect("Schritt");
    // The service started `s-1`; the runner did not learn it.
    assert_eq!(l.u.dienst.liste.len(), 1);
    assert!(l.u.dienst.liste[0].laeuft);
    l.u.dienst.ohne_antwort = false;
    for _ in 0..3 {
        l.schritt().expect("Schritt");
    }
    let e = &l.runner.bestand().vergaben[&v];
    assert_eq!(e.ende, Some("abgelehnt"));
    assert_eq!(e.sitzung, None);
    // One line only: no `gestartet` and no `abgebrochen`.
    assert_eq!(l.u.kette.zeilen.len(), 1);
    assert_eq!(
        letzte_zeile(&l),
        (
            "abgelehnt".to_owned(),
            Some(Code::StartUnklar.code().to_owned())
        )
    );
    // The outcome is taken and nothing waits; no `Beenden` for a session the runner cannot name.
    assert_eq!(l.runner.bestand().offen, [] as [runner::zustand::Offen; 0]);
    assert_eq!(l.u.dienst.beendet, [] as [String; 0]);
    assert!(l.u.dienst.liste[0].laeuft);
}

#[test]
fn a_failed_save_after_started_ends_the_session_and_the_new_start_reports_no_abort() {
    let mut l = Lauf::gekoppelt();
    let v = l.vergeben();
    // In the next step the state is saved for `folge`, for the seen assignment and after `Gestartet`; the third fails.
    l.u.ordner.kaputt_ab = Some(l.u.ordner.folgen.len() + 2);
    assert_eq!(l.schritt(), Err(Ende::Zustand));
    assert_eq!(l.u.dienst.gestartet.len(), 1);
    assert_eq!(l.u.dienst.beendet, ["s-1"]);
    // A new start of the runner with the saved state: the assignment is seen, without outcome and without session.
    let gesichert = l.u.ordner.zuletzt.clone().expect("gesichert");
    assert_eq!(gesichert.vergaben[&v].sitzung, None);
    assert_eq!(gesichert.vergaben[&v].start, None);
    l.runner = Runner::neu(gesichert, Box::new(Geraeteschluessel::aus_seed([2; 32])));
    l.u.ordner.kaputt_ab = None;
    l.schritt().expect("Schritt");
    l.schritt().expect("Schritt");
    let e = &l.runner.bestand().vergaben[&v];
    assert_eq!(e.ende, Some("abgelehnt"));
    assert_eq!(
        letzte_zeile(&l),
        (
            "abgelehnt".to_owned(),
            Some(Code::StartUnklar.code().to_owned())
        )
    );
    assert_eq!(l.runner.bestand().offen, [] as [runner::zustand::Offen; 0]);
}

#[test]
fn a_refusal_of_the_service_goes_on_unchanged() {
    let mut l = Lauf::gekoppelt();
    l.u.dienst.antwort = Some(DienstAntwort::Ablehnung("zu_viele_sitzungen".into()));
    let v = l.vergeben();
    l.schritt().expect("Schritt");
    let e = &l.runner.bestand().vergaben[&v];
    assert_eq!(e.ende, Some("abgelehnt"));
    let z = l.u.kette.zeilen.last().expect("Zeile");
    assert_eq!(z["code"], "zu_viele_sitzungen");
}

#[test]
fn a_revocation_ends_the_loop() {
    let mut l = Lauf::gekoppelt();
    let jetzt = l.uhr.get();
    let id = l.geraet.clone();
    l.stelle
        .borrow_mut()
        .widerrufen(
            &id,
            vergabe::stelle::Wer::Admin,
            jetzt,
            &l.server_schluessel,
        )
        .expect("Widerruf");
    assert_eq!(l.schritt(), Err(Ende::Widerrufen));
}

#[test]
fn a_second_refused_copy_gets_no_second_outcome() {
    let (mut r, mut u) = einfach();
    r.liste(&mut u.welt(), &[]).expect("Liste");
    let fremd = Geraeteschluessel::aus_seed([5; 32]);
    let mut bestand = r.bestand().clone();
    bestand.kopplung.server_schluessel = fremd.oeffentlich();
    r = Runner::neu(bestand, Box::new(Geraeteschluessel::aus_seed([2; 32])));
    r.liste(&mut u.welt(), &[]).expect("Liste");
    u.uhr.0.set(T0);
    let Value::Object(o) = json!({"art": "vergabe", "fassung": 1, "vergabe": "vg-1-1", "geraet": "ab".repeat(32),
        "person": "ps_fedcba9876543210fedcba9876543210", "ausgestellt_ms": T0, "ablauf_ms": T0 + 60_000,
        "start": Value::Object(start())})
    else {
        panic!("kein Objekt");
    };
    let signiert = unterschreiben(o, &fremd).expect("signiert");
    let bytes = formate::kette::kanonisch(&Value::Object(signiert)).expect("kanonisch");
    for _ in 0..2 {
        r.nachricht(&mut u.welt(), bytes.as_bytes())
            .expect("Nachricht");
    }
    assert_eq!(r.bestand().offen.len(), 1);
    assert_eq!(
        r.bestand().offen[0].ausgang.code.as_deref(),
        Some("runner.person_fremd")
    );
    assert_eq!(u.kette.zeilen.len(), 2);
}

#[test]
fn the_coupling_shows_the_fingerprint_of_the_device_key_after_wartet() {
    let l = Lauf::gekoppelt();
    let hex = formate::kette::sha256_hex(&Geraeteschluessel::aus_seed([2; 32]).oeffentlich());
    let erwartet = [&hex[0..4], &hex[4..8], &hex[8..12], &hex[12..16]].join(" ");
    // Once, before the first wait for `kopplung_stand`, as the first 8 bytes of the sha256 of the key in four groups.
    assert_eq!(l.angezeigt, [(erwartet.clone(), 0)]);
    let gruppen: Vec<&str> = erwartet.split(' ').collect();
    assert_eq!(gruppen.len(), 4);
    for g in &gruppen {
        assert_eq!(g.len(), 4);
        assert!(g.chars().all(|c| "0123456789abcdef".contains(c)));
    }
    assert!(l.geraet.starts_with(&erwartet.replace(' ', "")));
}

#[test]
fn a_coupling_refused_at_once_shows_no_fingerprint() {
    let server_schluessel = Geraeteschluessel::aus_seed([1; 32]);
    let uhr = Rc::new(Cell::new(T0));
    let stelle = Rc::new(RefCell::new(Stelle::neu(
        T0,
        server_schluessel.oeffentlich(),
    )));
    // No code was made at the assignment point: `vg.code_ungueltig`.
    let praefix = &formate::kette::sha256_hex(&server_schluessel.oeffentlich())[..32];
    let code = format!("kc-abcdefghijklmnopqrstuvwxyz-{praefix}");
    let mut netz = AnStelle::neu(stelle, Rc::clone(&uhr));
    let g = Geraeteschluessel::aus_seed([2; 32]);
    let geraet = Geraet {
        oeffentlich: g.oeffentlich(),
        signierer: &g,
    };
    let mut angezeigt: Vec<String> = Vec::new();
    let ergebnis = koppeln(
        &code,
        &geraet,
        &Zeiger(uhr),
        &mut netz,
        &mut |_: Duration| {},
        &mut |f: &str| angezeigt.push(f.to_owned()),
    );
    assert_eq!(ergebnis.map(|_| ()), Err(Code::KopplungAbgelehnt));
    assert_eq!(angezeigt, [] as [String; 0]);
}

#[test]
fn a_coupling_with_a_foreign_server_key_is_refused() {
    let server_schluessel = Geraeteschluessel::aus_seed([1; 32]);
    let uhr = Rc::new(Cell::new(T0));
    let stelle = Rc::new(RefCell::new(Stelle::neu(
        T0,
        server_schluessel.oeffentlich(),
    )));
    let code = "kc-abcdefghijklmnopqrstuvwxyz-00000000000000000000000000000000";
    stelle
        .borrow_mut()
        .code_anlegen(&formate::kette::sha256_hex(code.as_bytes()), PERSON, T0)
        .expect("Code");
    let mut netz = AnStelle::neu(Rc::clone(&stelle), Rc::clone(&uhr));
    let g = Geraeteschluessel::aus_seed([2; 32]);
    let s2 = Rc::clone(&stelle);
    let mut anzeigen = |_: &str| {};
    let mut warten = |_: Duration| {
        let _ = s2
            .borrow_mut()
            .kopplung_entscheiden("kp-1", PERSON, true, T0 + 1, T0 + 2);
    };
    let geraet = Geraet {
        oeffentlich: g.oeffentlich(),
        signierer: &g,
    };
    assert_eq!(
        koppeln(
            code,
            &geraet,
            &Zeiger(uhr),
            &mut netz,
            &mut warten,
            &mut anzeigen
        )
        .map(|_| ()),
        Err(Code::ServerSchluessel)
    );
}

#[test]
fn a_coupling_without_confirmation_ends_after_600_s() {
    let server_schluessel = Geraeteschluessel::aus_seed([1; 32]);
    let uhr = Rc::new(Cell::new(T0));
    let stelle = Rc::new(RefCell::new(Stelle::neu(
        T0,
        server_schluessel.oeffentlich(),
    )));
    let praefix = &formate::kette::sha256_hex(&server_schluessel.oeffentlich())[..32];
    let code = format!("kc-abcdefghijklmnopqrstuvwxyz-{praefix}");
    stelle
        .borrow_mut()
        .code_anlegen(&formate::kette::sha256_hex(code.as_bytes()), PERSON, T0)
        .expect("Code");
    let mut netz = AnStelle::neu(Rc::clone(&stelle), Rc::clone(&uhr));
    let g = Geraeteschluessel::aus_seed([2; 32]);
    let u2 = Rc::clone(&uhr);
    let mut warten = |_: Duration| u2.set(u2.get() + 50_000);
    let mut anzeigen = |_: &str| {};
    let geraet = Geraet {
        oeffentlich: g.oeffentlich(),
        signierer: &g,
    };
    assert_eq!(
        koppeln(
            &code,
            &geraet,
            &Zeiger(uhr),
            &mut netz,
            &mut warten,
            &mut anzeigen
        )
        .map(|_| ()),
        Err(Code::KopplungFrist)
    );
}

#[test]
fn the_list_reader_keeps_a_running_session() {
    let (mut r, mut u) = einfach();
    let mut b = r.bestand().clone();
    b.vergaben.insert(
        "vg-1-1".into(),
        Eintrag {
            ablauf_ms: T0,
            sitzung: Some("s-4".into()),
            start: Some("gestartet"),
            ..Eintrag::default()
        },
    );
    r = Runner::neu(b, Box::new(Geraeteschluessel::aus_seed([2; 32])));
    let laeuft = [Sitzung {
        id: "s-4".into(),
        laeuft: true,
        code: None,
    }];
    r.liste(&mut u.welt(), &laeuft).expect("Liste");
    assert_eq!(r.bestand().offen, [] as [runner::zustand::Offen; 0]);
}

const START_1: &str = "0123456789abcdef0123456789abcdef";
const START_2: &str = "fedcba9876543210fedcba9876543210";

/// The last line of the chain: (`ergebnis`, `code`).
fn letzte_zeile(l: &Lauf) -> (String, Option<String>) {
    let z = l.u.kette.zeilen.last().expect("eine Zeile");
    (
        z["ergebnis"].as_str().expect("ergebnis").to_owned(),
        z["code"].as_str().map(str::to_owned),
    )
}

#[test]
fn the_start_identifier_of_the_service_is_kept_with_the_session() {
    let mut l = Lauf::gekoppelt();
    l.u.dienst.start = Some(START_1.to_owned());
    let v = l.vergeben();
    assert_eq!(l.schritt(), Ok(Abholung::Nachricht));
    assert_eq!(
        l.runner.bestand().dienst_start.get(&v).map(String::as_str),
        Some(START_1)
    );
    // The same start of the service in every later list: the session stays, the service gets no `Beenden`.
    for _ in 0..3 {
        l.schritt().expect("Schritt");
    }
    assert_eq!(l.runner.bestand().vergaben[&v].ende, None);
    assert_eq!(l.u.dienst.beendet, [] as [String; 0]);
}

#[test]
fn a_session_of_another_start_of_the_service_is_foreign() {
    let mut l = Lauf::gekoppelt();
    l.u.dienst.start = Some(START_1.to_owned());
    let v = l.vergeben();
    assert_eq!(l.schritt(), Ok(Abholung::Nachricht));
    // The service starts anew and gives the identifier `s-1` to a session of its own: the identifier of the start differs.
    l.u.dienst.start = Some(START_2.to_owned());
    l.schritt().expect("Schritt");
    assert_eq!(l.runner.bestand().vergaben[&v].ende, Some("beendet"));
    assert_eq!(
        letzte_zeile(&l),
        (
            "beendet".to_owned(),
            Some(Code::DienstWeg.code().to_owned())
        )
    );
    // The runner does not end the session of the other start.
    assert_eq!(l.u.dienst.beendet, [] as [String; 0]);
}

#[test]
fn a_list_without_the_identifier_after_a_start_with_it_is_foreign() {
    let mut l = Lauf::gekoppelt();
    l.u.dienst.start = Some(START_1.to_owned());
    let v = l.vergeben();
    assert_eq!(l.schritt(), Ok(Abholung::Nachricht));
    l.u.dienst.start = None;
    l.schritt().expect("Schritt");
    assert_eq!(l.runner.bestand().vergaben[&v].ende, Some("beendet"));
    assert_eq!(letzte_zeile(&l).1.as_deref(), Some(Code::DienstWeg.code()));
}

#[test]
fn a_disconnect_does_not_touch_a_session_with_the_same_identifier() {
    let mut l = Lauf::gekoppelt();
    l.u.dienst.start = Some(START_1.to_owned());
    let v = l.vergeben();
    assert_eq!(l.schritt(), Ok(Abholung::Nachricht));
    l.u.dienst.weg = true;
    assert_eq!(l.schritt(), Ok(Abholung::Leer));
    l.u.dienst.weg = false;
    l.schritt().expect("Schritt");
    assert_eq!(l.runner.bestand().vergaben[&v].ende, None);
}

#[test]
fn without_an_identifier_a_session_is_foreign_after_a_disconnect_from_the_service() {
    let mut l = Lauf::gekoppelt();
    let v = l.vergeben();
    assert_eq!(l.schritt(), Ok(Abholung::Nachricht));
    assert!(l.runner.bestand().dienst_start.is_empty());
    l.u.dienst.weg = true;
    assert_eq!(l.schritt(), Ok(Abholung::Leer));
    assert_eq!(l.runner.bestand().vergaben[&v].ende, None);
    // The service is back and lists `s-1` as running, but nothing says that it is still the same start.
    l.u.dienst.weg = false;
    l.schritt().expect("Schritt");
    assert_eq!(l.runner.bestand().vergaben[&v].ende, Some("beendet"));
    assert_eq!(letzte_zeile(&l).1.as_deref(), Some(Code::DienstWeg.code()));
}

#[test]
fn without_an_identifier_and_without_a_disconnect_a_session_stays() {
    let mut l = Lauf::gekoppelt();
    let v = l.vergeben();
    assert_eq!(l.schritt(), Ok(Abholung::Nachricht));
    for _ in 0..3 {
        l.schritt().expect("Schritt");
    }
    assert_eq!(l.runner.bestand().vergaben[&v].ende, None);
    assert_eq!(l.u.dienst.beendet, [] as [String; 0]);
}

#[test]
fn a_foreign_session_is_not_ended_by_an_abort_of_the_assignment_point() {
    let mut l = Lauf::gekoppelt();
    l.u.dienst.start = Some(START_1.to_owned());
    let v = l.vergeben();
    assert_eq!(l.schritt(), Ok(Abholung::Nachricht));
    assert_eq!(l.schritt(), Ok(Abholung::Leer));
    l.u.dienst.start = Some(START_2.to_owned());
    let jetzt = l.uhr.get();
    l.stelle
        .borrow_mut()
        .abbrechen(PERSON, &v, jetzt, &l.server_schluessel)
        .expect("Abbruch");
    l.schritt().expect("Abbruch abgeholt");
    assert_eq!(l.u.dienst.beendet, [] as [String; 0]);
    assert_eq!(l.runner.bestand().vergaben[&v].ende, Some("beendet"));
}

// Answers of the assignment point (contract vergabe, section 15): each kind of answer with each forgery has no effect, and
// the true answer has its effect afterwards.

#[test]
fn a_forged_answer_to_abholen_starts_nothing_and_the_true_one_does() {
    for f in FAELSCHUNGEN {
        let mut l = Lauf::gekoppelt();
        // Counter check: the true `leer`.
        assert_eq!(l.schritt(), Ok(Abholung::Leer), "{f:?}");
        l.faelschen("abholen", f);
        assert_eq!(l.schritt(), Ok(Abholung::Antwort), "{f:?}");
        assert_eq!(l.zuletzt("abholen"), "leer");
        let v = l.vergeben();
        assert_eq!(l.schritt(), Ok(Abholung::Antwort), "{f:?}");
        assert_eq!(l.zuletzt("abholen"), "nachricht");
        assert_eq!(l.u.dienst.gestartet, [] as [Map<String, Value>; 0], "{f:?}");
        assert!(l.runner.bestand().vergaben.is_empty(), "{f:?}");
        assert_eq!(l.u.kette.zeilen, [] as [Value; 0], "{f:?}");
        // The assignment point offers the message again; the true answer starts it.
        l.netz.faelschen = None;
        assert_eq!(l.schritt(), Ok(Abholung::Nachricht), "{f:?}");
        assert_eq!(l.u.dienst.gestartet, vec![start()]);
        assert!(l.runner.bestand().vergaben.contains_key(&v));
    }
}

#[test]
fn a_forged_revocation_removes_nothing_and_the_true_one_ends_the_loop() {
    for f in FAELSCHUNGEN {
        let mut l = Lauf::gekoppelt();
        let (jetzt, id) = (l.uhr.get(), l.geraet.clone());
        l.stelle
            .borrow_mut()
            .widerrufen(
                &id,
                vergabe::stelle::Wer::Admin,
                jetzt,
                &l.server_schluessel,
            )
            .expect("Widerruf");
        l.faelschen("abholen", f);
        assert_eq!(l.schritt(), Ok(Abholung::Antwort), "{f:?}");
        assert_eq!(l.zuletzt("abholen"), "vg.widerrufen");
        l.netz.faelschen = None;
        assert_eq!(l.schritt(), Err(Ende::Widerrufen), "{f:?}");
    }
}

#[test]
fn a_forged_revocation_on_an_outcome_keeps_the_outcome() {
    for f in FAELSCHUNGEN {
        let mut l = Lauf::gekoppelt();
        let v = l.vergeben();
        assert_eq!(l.schritt(), Ok(Abholung::Nachricht));
        assert_eq!(l.offen(), 1);
        let (jetzt, id) = (l.uhr.get(), l.geraet.clone());
        l.stelle
            .borrow_mut()
            .widerrufen(
                &id,
                vergabe::stelle::Wer::Admin,
                jetzt,
                &l.server_schluessel,
            )
            .expect("Widerruf");
        // The revocation waits for the end outcome at most 600 s; after that every request gets `vg.widerrufen`.
        l.uhr.set(jetzt + 600_000);
        l.faelschen("ausgang", f);
        assert_eq!(l.schritt(), Ok(Abholung::Antwort), "{f:?}");
        assert_eq!(l.zuletzt("ausgang"), "vg.widerrufen");
        assert_eq!(l.offen(), 1, "{f:?}");
        assert_eq!(l.runner.bestand().offen[0].vergabe, v);
        l.netz.faelschen = None;
        assert_eq!(l.schritt(), Err(Ende::Widerrufen), "{f:?}");
    }
}

#[test]
fn a_forged_angenommen_strikes_no_outcome_and_the_true_one_does() {
    for f in FAELSCHUNGEN {
        let mut l = Lauf::gekoppelt();
        l.vergeben();
        assert_eq!(l.schritt(), Ok(Abholung::Nachricht));
        assert_eq!(l.offen(), 1);
        l.faelschen("ausgang", f);
        assert_eq!(l.schritt(), Ok(Abholung::Antwort), "{f:?}");
        assert_eq!(l.zuletzt("ausgang"), "angenommen");
        assert_eq!(l.offen(), 1, "{f:?}");
        // The true answer to the same outcome again strikes it.
        l.netz.faelschen = None;
        assert_eq!(l.schritt(), Ok(Abholung::Leer), "{f:?}");
        assert_eq!(l.zuletzt("ausgang"), "bekannt");
        assert_eq!(l.offen(), 0, "{f:?}");
    }
}

#[test]
fn a_forged_bekannt_strikes_no_outcome_and_the_true_one_does() {
    for f in FAELSCHUNGEN {
        let mut l = Lauf::gekoppelt();
        l.vergeben();
        assert_eq!(l.schritt(), Ok(Abholung::Nachricht));
        // The assignment point takes the outcome, but its answer is lost.
        l.netz.verlieren = Some("ausgang");
        assert_eq!(l.schritt(), Ok(Abholung::Netz));
        assert_eq!(l.zuletzt("ausgang"), "angenommen");
        assert_eq!(l.offen(), 1);
        l.faelschen("ausgang", f);
        assert_eq!(l.schritt(), Ok(Abholung::Antwort), "{f:?}");
        assert_eq!(l.zuletzt("ausgang"), "bekannt");
        assert_eq!(l.offen(), 1, "{f:?}");
        l.netz.faelschen = None;
        assert_eq!(l.schritt(), Ok(Abholung::Leer), "{f:?}");
        assert_eq!(l.zuletzt("ausgang"), "bekannt");
        assert_eq!(l.offen(), 0, "{f:?}");
    }
}

#[test]
fn a_forged_refusal_of_an_outcome_strikes_nothing() {
    let mut l = Lauf::gekoppelt();
    l.vergeben();
    assert_eq!(l.schritt(), Ok(Abholung::Nachricht));
    // Before the decision every refusal but `vg.zeit` and `vg.folge` struck the outcome.
    let widerspruch = json!({"ok": false, "code": "vg.ausgang_widerspruch", "grund": "x"});
    let falsch: Faelscher = Box::new(move |_| widerspruch.clone());
    l.netz.faelschen = Some(("ausgang", falsch));
    assert_eq!(l.schritt(), Ok(Abholung::Antwort));
    assert_eq!(l.offen(), 1);
}

#[test]
fn an_old_answer_of_the_assignment_point_again_strikes_no_outcome() {
    let mut l = Lauf::gekoppelt();
    l.vergeben();
    assert_eq!(l.schritt(), Ok(Abholung::Nachricht));
    assert_eq!(l.schritt(), Ok(Abholung::Leer));
    assert_eq!(l.offen(), 0);
    // The true, signed `angenommen` for the first outcome, bound to an earlier `folge`.
    let alt = l.netz.zuletzt("ausgang").clone();
    assert_eq!(alt["ergebnis"], "angenommen");
    let v = l.vergeben();
    assert_eq!(l.schritt(), Ok(Abholung::Nachricht));
    let alt_wieder: Faelscher = Box::new(move |_| alt.clone());
    l.netz.faelschen = Some(("ausgang", alt_wieder));
    assert_eq!(l.schritt(), Ok(Abholung::Antwort));
    assert_eq!(l.offen(), 1);
    assert_eq!(l.runner.bestand().offen[0].vergabe, v);
    l.netz.faelschen = None;
    assert_eq!(l.schritt(), Ok(Abholung::Leer));
    assert_eq!(l.offen(), 0);
}

#[test]
fn a_forged_answer_gekoppelt_stores_no_coupling() {
    for f in FAELSCHUNGEN {
        assert_eq!(
            Lauf::koppeln_mit(Some(faelscher("kopplung_stand", f))).map(|_| ()),
            Err(Code::Antwort),
            "{f:?}"
        );
    }
    // The answers before `gekoppelt` are not checked: the runner has no key of the assignment point yet.
    for f in FAELSCHUNGEN {
        assert!(
            Lauf::koppeln_mit(Some(faelscher("kopplung", f))).is_ok(),
            "{f:?}"
        );
    }
}
