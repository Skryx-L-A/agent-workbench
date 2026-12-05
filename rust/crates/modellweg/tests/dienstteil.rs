//! The service part of mode 2 under Windows against `rust/spec/modellweg/faelle/dienstteil.json` (contract 8, section 17a.10,
//! point 12): every connection of `faelle` through [`verbindung::bedienen`] with stand-ins of the exit, the holder and the
//! chain; the two sequences of `grenze` through [`Grenze`]; every row of `abbildung` through the mapping of the client; the
//! codes and their reasons. A client of the pipe against a stand-in of the service over the Unix socket of `peerkanal`, with
//! the check of the owner.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::io::{self, Read, Write};
use std::rc::Rc;
use std::time::Duration;

use modellweg::dienstteil::client::{self, Betrieb, Lage, Schreiber, Start};
use modellweg::dienstteil::grenze::{Entscheid, Grenze, Platz};
use modellweg::dienstteil::regeln::Regeln;
use modellweg::dienstteil::verbindung::{
    self, Fristen, HalterLage, Halterweg, Kette, Leitung, Schreibfehler, Umgebung,
};
use modellweg::dienstteil::zeilen::{self, Code, Sitzung, ZeileDienstteil};
use serde_json::{Value, json};

fn faelle() -> Value {
    let pfad = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../spec/modellweg/faelle/dienstteil.json"
    );
    serde_json::from_str(&std::fs::read_to_string(pfad).expect("Datei")).expect("JSON")
}

/// The SID of `NT SERVICE\wb-halter` in the stand-in of the holder; any other is a foreign pipe.
const HALTER_SOLL: &str = "S-1-5-80-1-2-3-4-5";
const HALTER_FREMD: &str = "S-1-5-21-1000000001-1000000002-1000000003-1001";

/// The rules of `halter.json` of the cases: the bound targets of the demonstration list (`vorfuehrung`), `enger` without
/// `POST /agents/sessions` (Aussentest MW-W6).
fn regeln(art: &str) -> Regeln {
    let mut plan = vec![
        "GET /models",
        "GET /responses",
        "POST /auto",
        "POST /models/session",
        "POST /models/session/intent",
        "POST /chat/completions",
        "POST /agents/sessions",
    ];
    match art {
        "vorfuehrung" => {}
        "enger" => plan.retain(|r| *r != "POST /agents/sessions"),
        a => panic!("unbekannte Regeln {a}"),
    }
    let ziele = BTreeMap::from([
        (
            "api.github.com".to_owned(),
            vec![
                "GET /copilot_internal/user".to_owned(),
                "GET /copilot/mcp_registry".to_owned(),
            ],
        ),
        (
            "api.githubcopilot.com".to_owned(),
            vec!["GET /agents/swe/internal/memory/v0/enabled".to_owned()],
        ),
        (
            "api.individual.githubcopilot.com".to_owned(),
            plan.into_iter().map(str::to_owned).collect(),
        ),
    ]);
    Regeln::aus(&ziele, &[])
}

/// The exit: its lines, then the end of the stream; everything the service writes.
struct Ausgang {
    eingang: io::Cursor<Vec<u8>>,
    ausgang: Vec<u8>,
}

impl Read for Ausgang {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        self.eingang.read(b)
    }
}

impl Write for Ausgang {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.ausgang.extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Leitung for Ausgang {
    fn lesefrist(&mut self, _frist: Option<Duration>) {}
}

/// What the holder does in a case.
#[derive(Clone)]
enum HalterArt {
    /// Its lines; with a stream the stand-in then waits until `strom.ende` came.
    Zeilen(Vec<u8>),
    NichtErreichbar,
    Unecht,
    /// Never a line (`mw.halter_frist`).
    Frist,
    /// The case ends after the request: the stand-in stops the service once the request came.
    Keine,
}

struct Halter {
    lage: HalterArt,
    gesendet: Rc<RefCell<Vec<u8>>>,
    halt: Rc<Cell<bool>>,
}

struct HalterLeitung {
    lage: HalterArt,
    gelesen: usize,
    gesendet: Rc<RefCell<Vec<u8>>>,
    halt: Rc<Cell<bool>>,
    gewartet: usize,
}

impl Read for HalterLeitung {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        let warten = Err(io::ErrorKind::TimedOut.into());
        match &self.lage {
            HalterArt::Zeilen(d) if self.gelesen < d.len() => {
                let n = (d.len() - self.gelesen).min(b.len());
                b[..n].copy_from_slice(&d[self.gelesen..self.gelesen + n]);
                self.gelesen += n;
                Ok(n)
            }
            HalterArt::Zeilen(_) => {
                // a stream ends at strom.ende of the exit; a bound guards against a loop of a broken build
                let ende = String::from_utf8_lossy(&self.gesendet.borrow())
                    .contains(r#""op":"strom.ende""#);
                let strom = String::from_utf8_lossy(&self.gesendet.borrow())
                    .contains(r#""op":"modell.strom""#);
                self.gewartet += 1;
                if !strom || ende || self.gewartet > 10_000 {
                    Ok(0)
                } else {
                    warten
                }
            }
            HalterArt::Frist | HalterArt::Keine => {
                self.gewartet += 1;
                if self.gewartet > 10_000 {
                    self.halt.set(true);
                }
                warten
            }
            HalterArt::NichtErreichbar | HalterArt::Unecht => Ok(0),
        }
    }
}

impl Write for HalterLeitung {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.gesendet.borrow_mut().extend_from_slice(b);
        if matches!(self.lage, HalterArt::Keine) {
            self.halt.set(true);
        }
        Ok(b.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Leitung for HalterLeitung {
    fn lesefrist(&mut self, _frist: Option<Duration>) {}
}

impl Halterweg for Halter {
    type Leitung = HalterLeitung;

    fn verbinden(&self) -> Result<(HalterLeitung, Option<String>), HalterLage> {
        let besitzer = match self.lage {
            HalterArt::NichtErreichbar => return Err(HalterLage::Fehlt),
            HalterArt::Unecht => HALTER_FREMD,
            _ => HALTER_SOLL,
        };
        Ok((
            HalterLeitung {
                lage: self.lage.clone(),
                gelesen: 0,
                gesendet: Rc::clone(&self.gesendet),
                halt: Rc::clone(&self.halt),
                gewartet: 0,
            },
            Some(besitzer.to_owned()),
        ))
    }

    fn besitzer_soll(&self) -> &str {
        HALTER_SOLL
    }
}

struct Protokoll {
    besitzer: String,
    zeilen: RefCell<Vec<ZeileDienstteil>>,
}

/// The folder of the case: it belongs to `besitzer`, so it opens only for that SID.
impl Kette for Protokoll {
    type Griff = ();

    fn oeffnen(&self, _ordner: &str, sid: &str) -> Option<()> {
        (self.besitzer == sid).then_some(())
    }
    fn schreiben(
        &self,
        _ordner: &(),
        _s: &Sitzung,
        z: &ZeileDienstteil,
    ) -> Result<(), Schreibfehler> {
        self.zeilen.borrow_mut().push(z.clone());
        Ok(())
    }
}

fn zeilen_von(b: &[u8]) -> Vec<String> {
    String::from_utf8(b.to_vec())
        .expect("UTF-8")
        .lines()
        .map(str::to_owned)
        .collect()
}

fn mit_lf(zeilen: &[Value]) -> Vec<u8> {
    zeilen
        .iter()
        .flat_map(|z| format!("{}\n", z.as_str().expect("Zeile")).into_bytes())
        .collect()
}

fn zeile_json(z: &ZeileDienstteil) -> Value {
    json!({"ergebnis": z.ergebnis, "grund": z.grund, "status": z.status, "ziel": z.ziel, "host": z.host,
        "methode": z.methode, "pfadregel": z.pfadregel, "kopf": z.kopf, "pfad": z.pfad})
}

/// One case through the service; the outcome in the form of `erwartet`.
fn lauf(fall: &Value) -> Value {
    let lage = match &fall["halter"] {
        Value::Null => HalterArt::Keine,
        Value::Array(z) => HalterArt::Zeilen(mit_lf(z)),
        Value::String(s) if s == "nicht_erreichbar" => HalterArt::NichtErreichbar,
        Value::String(s) if s == "unecht" => HalterArt::Unecht,
        Value::String(s) if s == "frist" => HalterArt::Frist,
        h => panic!("unbekannte Lage des Halters {h}"),
    };
    let keine = matches!(lage, HalterArt::Keine);
    let halt = Rc::new(Cell::new(false));
    let halter = Halter {
        lage,
        gesendet: Rc::new(RefCell::new(Vec::new())),
        halt: Rc::clone(&halt),
    };
    let kette = Protokoll {
        besitzer: fall["besitzer_protokoll"]
            .as_str()
            .expect("Besitzer")
            .to_owned(),
        zeilen: RefCell::new(Vec::new()),
    };
    let regeln = regeln(fall["halter_json"].as_str().expect("Regeln"));
    let gestoppt = || halt.get();
    let u = Umgebung {
        regeln: &regeln,
        halter: &halter,
        kette: &kette,
        fristen: Fristen {
            beginn: Duration::ZERO,
            takt: Duration::from_millis(1),
        },
        halt: &gestoppt,
    };
    let mut a = Ausgang {
        eingang: io::Cursor::new(mit_lf(fall["zeilen"].as_array().expect("Zeilen"))),
        ausgang: Vec::new(),
    };
    let ende = verbindung::bedienen(&mut a, fall["sid"].as_str().expect("SID"), &u);
    let geschrieben = kette.zeilen.borrow();
    assert!(geschrieben.len() <= 1, "hoechstens eine Zeile je Anfrage");
    let mut ist = json!({
        "an_ausgang": zeilen_von(&a.ausgang),
        "an_halter": zeilen_von(&halter.gesendet.borrow()),
        "zeile_dienstteil": geschrieben.first().map_or(Value::Null, zeile_json),
    });
    // a case without a holder ends when the stand-in stops the service after the request: that break is the end of the case
    if ende.abriss && !keine {
        ist["abriss"] = json!(true);
    }
    ist
}

#[test]
fn alle_45_verbindungen() {
    let f = faelle();
    let liste = f["faelle"].as_array().expect("faelle");
    assert_eq!(liste.len(), 45);
    let mut rot = Vec::new();
    for fall in liste {
        let ist = lauf(fall);
        if ist != fall["erwartet"] {
            rot.push(format!(
                "{}: ist {ist}\n  soll {}",
                fall["name"], fall["erwartet"]
            ));
        }
    }
    assert!(rot.is_empty(), "{} rot:\n{}", rot.len(), rot.join("\n"));
}

#[test]
fn grenze_je_person_und_instanzen() {
    let f = faelle();
    let instanzen = usize::try_from(f["instanzen"].as_u64().expect("instanzen")).expect("klein");
    let je_sid = usize::try_from(f["je_sid"].as_u64().expect("je_sid")).expect("klein");
    assert_eq!(
        (instanzen, je_sid),
        (usize::from(zeilen::INSTANZEN), zeilen::JE_SID)
    );
    let folgen = f["grenze"].as_array().expect("grenze");
    assert_eq!(folgen.len(), 2);
    for folge in folgen {
        let g = Grenze::neu(instanzen, je_sid);
        let mut plaetze: BTreeMap<String, Vec<Platz>> = BTreeMap::new();
        let ist: Vec<&str> = folge["folge"]
            .as_array()
            .expect("folge")
            .iter()
            .map(|schritt| {
                let sid = schritt[0].as_str().expect("sid");
                if schritt[1] == "zu" {
                    plaetze.get_mut(sid).and_then(Vec::pop).expect("offen");
                    return "zu";
                }
                match g.nehmen(sid) {
                    (Entscheid::Angenommen, Some(p)) => {
                        plaetze.entry(sid.to_owned()).or_default().push(p);
                        "angenommen"
                    }
                    (Entscheid::Geschlossen, None) => "geschlossen",
                    (Entscheid::Besetzt, None) => "besetzt",
                    anders => panic!("{anders:?}"),
                }
            })
            .collect();
        assert_eq!(json!(ist), folge["erwartet"], "{}", folge["name"]);
    }
}

fn lage(name: &str) -> Lage {
    match name {
        "geschlossen_ohne_byte" => Lage::GeschlossenOhneByte,
        "pipe_besetzt" => Lage::PipeBesetzt,
        "pipe_fehlt" => Lage::PipeFehlt,
        "besitzer_falsch" => Lage::BesitzerFalsch,
        "sitzung_abgelehnt" => Lage::SitzungAbgelehnt,
        "protokoll_fremd" => Lage::ProtokollFremd,
        "anfrage_abgelehnt" => Lage::AnfrageAbgelehnt,
        "protokoll_fehlt" => Lage::ProtokollFehlt,
        "halter_code_vor_beginn" => Lage::HalterCodeVorBeginn,
        "halter_code_nach_beginn" => Lage::HalterCodeNachBeginn,
        "halter_fehlt" => Lage::HalterFehlt,
        "halter_unecht" => Lage::HalterUnecht,
        "halter_fehler" => Lage::HalterFehler,
        "halter_frist" => Lage::HalterFrist,
        "frist_ausgang" => Lage::FristAusgang,
        "intern" => Lage::Intern,
        "abriss" => Lage::Abriss,
        n => panic!("unbekannte Lage {n}"),
    }
}

fn schreiber(s: Schreiber) -> &'static str {
    match s {
        Schreiber::Ausgang => "ausgang",
        Schreiber::Dienstteil => "dienstteil",
        Schreiber::Keiner => "keine",
    }
}

#[test]
fn abbildung_im_ausgang() {
    let f = faelle();
    let zeilen = f["abbildung"].as_array().expect("abbildung");
    assert_eq!(zeilen.len(), 17);
    for z in zeilen {
        let l = lage(z["name"].as_str().expect("name"));
        let start = client::beim_start(l).map_or(Value::Null, |s| match s {
            Start::Ende(exit, code) => json!({"exit": exit, "code": code}),
            Start::NachAbschnitt13_5 => json!({"exit": 78, "code": "Abschnitt 13.5, Schritt 3"}),
        });
        let betrieb = client::im_betrieb(l).map_or(Value::Null, |b| match b {
            Betrieb::Antwort(status, code, s) => json!({"status": status, "code": code, "zeile": schreiber(s)}),
            Betrieb::NachAbschnitt5_1(s) => json!({"status": 0, "code": "Abschnitt 5.1", "zeile": schreiber(s)}),
            Betrieb::NachBeginn(s) => {
                json!({"status": 0, "code": "Abschnitt 5.1, Fehler nach beginn", "zeile": schreiber(s)})
            }
        });
        assert_eq!(
            (&start, &betrieb),
            (&z["start"], &z["betrieb"]),
            "{}",
            z["name"]
        );
    }
}

#[test]
fn codes_mit_festem_grund() {
    let f = faelle();
    let codes = f["codes"].as_object().expect("codes");
    assert_eq!(codes.len(), Code::ALLE.len());
    for c in Code::ALLE {
        assert_eq!(codes[c.code()], c.grund(), "{}", c.code());
        // the error line carries exactly code and reason
        let z: Value =
            serde_json::from_str(&zeilen::fehlerzeile(c, Some(&json!(7)))).expect("JSON");
        assert_eq!(
            (z["code"].as_str(), z["grund"].as_str(), &z["id"]),
            (Some(c.code()), Some(c.grund()), &json!(7))
        );
    }
}

/// The client of the pipe (CA3) against a stand-in of the service over the Unix socket of `peerkanal`: the expected owner
/// connects and the bytes go both ways; another expected owner is `Lage::BesitzerFalsch` before any byte; no service is
/// `Lage::PipeFehlt`.
#[cfg(unix)]
#[test]
fn client_gegen_attrappe() {
    use std::os::unix::fs::PermissionsExt;

    use peerkanal::{
        Annahme, ClientVorgabe, Erlaubnis, Erwartet, Kennung, Server, ServerVorgabe, SocketModus,
        UnixOrt,
    };

    let ordner = std::env::temp_dir().join(format!("mw-dienstteil-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&ordner);
    std::fs::create_dir(&ordner).expect("Ordner");
    std::fs::set_permissions(&ordner, std::fs::Permissions::from_mode(0o700)).expect("0700");
    let uid = rustix::process::geteuid().as_raw();
    let name = Kennung::neu("wb-modellweg").expect("Name");
    let vorgabe = |uid: u32| ClientVorgabe {
        name: name.clone(),
        erwartet: Erwartet::Unix { uid },
        frist: Duration::from_secs(2),
        unix_ordner: Some(ordner.clone()),
    };
    assert_eq!(
        client::verbinden_mit(&vorgabe(uid)).err(),
        Some(Lage::PipeFehlt)
    );
    let mut v = ServerVorgabe::neu(name.clone(), vec![Erlaubnis::Unix { uid, gid: None }], 2);
    v.unix = Some(UnixOrt {
        ordner: ordner.clone(),
        modus: SocketModus::M0600,
    });
    let server = Server::anlegen(v).expect("Server");
    let faden = std::thread::spawn(move || {
        // the connection of the client that refused the owner comes first and ends without the hello
        let v = loop {
            if let Ok(Annahme::Vorlaeufig(v)) = server.annehmen() {
                break v;
            }
        };
        let mut c = v.bestaetigen().expect("Hallo");
        let mut b = [0_u8; 6];
        c.read_exact(&mut b).expect("lesen");
        c.write_all(b"antwort\n").expect("schreiben");
        b
    });
    assert_eq!(
        client::verbinden_mit(&vorgabe(uid.wrapping_add(1))).err(),
        Some(Lage::BesitzerFalsch)
    );
    let mut c = client::verbinden_mit(&vorgabe(uid)).expect("verbunden");
    c.write_all(b"zeile\n").expect("senden");
    let mut antwort = String::new();
    c.read_to_string(&mut antwort).expect("Antwort");
    assert_eq!(antwort, "antwort\n");
    assert_eq!(&faden.join().expect("Faden"), b"zeile\n");
    let _ = std::fs::remove_dir_all(&ordner);
}
