//! Fakes of network, clock, service, state folder and chain for the tests of the runner. Nothing here opens a file or a socket.

#![allow(dead_code, reason = "each test file uses its own part of the fakes")]

use std::cell::Cell;
use std::collections::VecDeque;

use serde_json::{Map, Value, json};
use vergabe::empfang::DienstAntwort;
use vergabe::form::{antwort_binden, lies_streng};

use runner::ablage::Geraeteschluessel;
use runner::ablauf::{
    Ablage, Ablagefehler, DienstKanal, KanalFehler, Netzfehler, Protokoll, Transport, Uhr, Welt,
};
use runner::rahmen::Sitzung;
use runner::zustand::Bestand;

/// A clock that moves only when the test moves it.
#[derive(Debug, Default)]
pub struct Uhrwerk(pub Cell<i64>);

impl Uhr for Uhrwerk {
    fn jetzt_ms(&self) -> i64 {
        self.0.get()
    }
}

/// The assignment point as a list of answers; every request is kept as JSON. Without a listed answer it answers `angenommen`,
/// bound to the request and signed with the server key of the cases (contract vergabe, section 15).
#[derive(Debug, Default)]
pub struct Server {
    pub gesendet: Vec<Value>,
    pub antworten: VecDeque<Result<Vec<u8>, Netzfehler>>,
}

impl Transport for Server {
    fn senden(&mut self, anfrage: &[u8]) -> Result<Vec<u8>, Netzfehler> {
        let a = lies_streng(anfrage).expect("Anfrage streng lesbar");
        self.gesendet.push(a.clone());
        self.antworten
            .pop_front()
            .unwrap_or_else(|| Ok(angenommen(&a)))
    }
}

/// `{"ok":true,"ergebnis":"angenommen"}` bound to `anfrage` and signed with the server key of the cases (seed `server`).
pub fn angenommen(anfrage: &Value) -> Vec<u8> {
    let Value::Object(a) = json!({"ok": true, "ergebnis": "angenommen"}) else {
        panic!("kein Objekt");
    };
    let geraet = anfrage["geraet"].as_str().expect("geraet");
    let folge = anfrage["folge"].as_i64().expect("folge");
    let server = Geraeteschluessel::aus_seed(seed("server"));
    let gebunden = antwort_binden(a, geraet, folge, &server).expect("signiert");
    formate::kette::kanonisch(&Value::Object(gebunden))
        .expect("kanonisch")
        .into_bytes()
}

impl Server {
    /// The requests of one kind.
    pub fn arten(&self, art: &str) -> Vec<&Value> {
        self.gesendet
            .iter()
            .filter(|v| v.get("art").and_then(Value::as_str) == Some(art))
            .collect()
    }
}

/// The core service.
#[derive(Debug, Default)]
pub struct Dienst {
    pub weg: bool,
    /// `Starten` reaches the service and the session starts, but the answer is lost (`KanalFehler::OhneAntwort`).
    pub ohne_antwort: bool,
    pub antwort: Option<DienstAntwort>,
    pub gestartet: Vec<Map<String, Value>>,
    pub beendet: Vec<String>,
    pub liste: Vec<Sitzung>,
    /// The start identifier the fake service carries in its list and in `Gestartet` (`None`: it carries none).
    pub start: Option<String>,
}

impl DienstKanal for Dienst {
    fn start_kennung(&self) -> Option<String> {
        self.start.clone()
    }

    fn starten(&mut self, start: &Map<String, Value>) -> Result<DienstAntwort, KanalFehler> {
        if self.weg {
            return Err(KanalFehler::NichtErreicht);
        }
        self.gestartet.push(start.clone());
        let a = self
            .antwort
            .clone()
            .unwrap_or_else(|| DienstAntwort::Gestartet(format!("s-{}", self.gestartet.len())));
        if let DienstAntwort::Gestartet(s) = &a {
            self.liste.push(Sitzung {
                id: s.clone(),
                laeuft: true,
                code: None,
            });
        }
        // The session is in the list, but the runner does not learn its identifier.
        if self.ohne_antwort {
            return Err(KanalFehler::OhneAntwort);
        }
        Ok(a)
    }

    fn beenden(&mut self, sitzung: &str) -> Result<(), KanalFehler> {
        if self.weg {
            return Err(KanalFehler::NichtErreicht);
        }
        self.beendet.push(sitzung.to_owned());
        Ok(())
    }

    fn liste(&mut self) -> Result<Vec<Sitzung>, KanalFehler> {
        if self.weg {
            return Err(KanalFehler::NichtErreicht);
        }
        Ok(self.liste.clone())
    }
}

impl Dienst {
    /// The session ends with `code`.
    pub fn endet(&mut self, sitzung: &str, code: Option<&str>) {
        for s in &mut self.liste {
            if s.id == sitzung {
                s.laeuft = false;
                s.code = code.map(str::to_owned);
            }
        }
    }
}

/// The state folder: keeps the last state; `kaputt` refuses every write, `kaputt_ab` every write once that many writes went well.
#[derive(Debug, Default)]
pub struct Ordner {
    pub kaputt: bool,
    pub kaputt_ab: Option<usize>,
    pub folgen: Vec<i64>,
    pub zuletzt: Option<Bestand>,
}

impl Ablage for Ordner {
    fn sichern(&mut self, bestand: &Bestand) -> Result<(), Ablagefehler> {
        if self.kaputt || self.kaputt_ab.is_some_and(|n| self.folgen.len() >= n) {
            return Err(Ablagefehler);
        }
        self.folgen.push(bestand.kopplung.folge);
        self.zuletzt = Some(bestand.clone());
        Ok(())
    }
}

/// The chain: keeps every line; `nicht_bereit` and `kaputt` as the two failures.
#[derive(Debug, Default)]
pub struct Kette {
    pub zeilen: Vec<Value>,
    pub nicht_bereit: bool,
    pub kaputt: bool,
}

impl Protokoll for Kette {
    fn bereit(&mut self, _zeit_ms: i64) -> bool {
        !self.nicht_bereit
    }

    fn zeile(&mut self, zeile: &Value, _zeit_ms: i64) -> Result<(), Ablagefehler> {
        if self.kaputt {
            return Err(Ablagefehler);
        }
        self.zeilen.push(zeile.clone());
        Ok(())
    }
}

/// All fakes of one test.
#[derive(Debug, Default)]
pub struct Umwelt {
    pub uhr: Uhrwerk,
    pub server: Server,
    pub dienst: Dienst,
    pub ordner: Ordner,
    pub kette: Kette,
}

impl Umwelt {
    /// The collaborators of one step.
    pub fn welt(&mut self) -> Welt<'_> {
        Welt {
            uhr: &self.uhr,
            server: &mut self.server,
            dienst: &mut self.dienst,
            ablage: &mut self.ordner,
            protokoll: &mut self.kette,
        }
    }
}

/// The 32 bytes of a sha256 in hex.
pub fn hex32(hex: &str) -> [u8; 32] {
    let mut aus = [0u8; 32];
    for (i, b) in aus.iter_mut().enumerate() {
        *b = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).expect("hex");
    }
    aus
}

/// The seed of a key of the cases: sha256 of `runner-faelle <name>` (`rust/spec/runner/bau-faelle.py`).
pub fn seed(name: &str) -> [u8; 32] {
    hex32(&formate::kette::sha256_hex(
        format!("runner-faelle {name}").as_bytes(),
    ))
}
