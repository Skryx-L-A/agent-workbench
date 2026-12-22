//! The mock-up of the local path to the service (gap L11) behind [`Weg`].
//!
//! It sends the frames of the stream of the bridge: raster frames made with `rasterauszug` (the encoder of the
//! service) and the messages as JSON. Two forms:
//! - [`Form::Heute`]: only the messages and fields of today's contract `dienst` (no gap closed).
//! - [`Form::Ziel`]: the target state with the proposed messages and fields of section 4 (L1 to L10), for the
//!   pictures with the caption "Attrappe, Zielzustand" (OF8 point 3).
//!
//! The names and fields of the target state are the proposal of the contract `seite`, section 4. The contracts
//! `zustandskern` and `dienst` fix them; until then they may change.

// The mock-up answers every event in one place, so its two functions are long.
#![allow(clippy::too_many_lines)]

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use rasterauszug::Verbindung;
use serde_json::{Value, json};

use crate::bedienwege::Luecken;
use crate::weg::{Rahmen, Weg};

/// Frame kinds (contract `dienst`, section 5).
const RASTER: u8 = 5;
const NACHRICHT: u8 = 6;
const ABLEHNUNG: u8 = 7;
const FEHLER: u8 = 8;

/// Which messages the mock-up sends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// Today's messages and fields only.
    Heute,
    /// The target state of section 4.
    Ziel,
}

/// One session of the mock-up.
#[derive(Clone, Debug)]
struct Sitzung {
    id: String,
    name: String,
    projekt: String,
    ordner: String,
    harness: String,
    modell: String,
    route: String,
    laeuft: bool,
    code: i64,
    nr: u8,
    /// The field `modellwahl` of the list (contract `dienst`, addendum „Modellwahl beim Start“, point 5); `None`: no field.
    modellwahl: Option<Value>,
    /// The state of rest, `pausiert` or `aus` (contract `dienst`, DI-R1); `None`: running or ended after `laeuft`.
    ruhe: Option<&'static str>,
    /// The waiting messages (DI-R7); 0: no field.
    eingang: u32,
    /// The field `fortsetzung_von` of the list.
    fortsetzung_von: Option<String>,
    /// The field `zone` of the list (`{name, praefix}`, gap L14, A129); `None`: no field.
    zone: Option<Value>,
}

/// One worker of the mock-up (L1).
#[derive(Clone, Debug)]
struct Arbeiter {
    id: String,
    sitzung: String,
    rolle: String,
    modell: String,
    zustand: String,
    nr: u8,
}

/// The state of the mock-up; the runner of the window reads the events and starts situations through [`Griff`].
pub struct Stand {
    form: Form,
    sitzungen: Vec<Sitzung>,
    arbeiter: Vec<Arbeiter>,
    anfragen: Vec<Value>,
    verlauf: Vec<Value>,
    texte: Vec<(u8, Vec<String>)>,
    ausgang: VecDeque<Rahmen>,
    offen: bool,
    verbindung: Verbindung,
    groesse: Vec<(u8, (usize, usize))>,
    /// Every event the window sent, in order.
    pub ereignisse: Vec<Value>,
    admin: bool,
    /// Key, value, origin, and for a user who is no admin: whether it may be changed and the reason of a lock.
    einstellungen: Vec<(String, Value, String, bool, Option<String>)>,
    /// The routes of `Startwahl` set by a situation, sent as they are; `None`: the two routes of the mock-up.
    routen: Option<Value>,
    /// Whether `Starten` stays without an answer, as when the answer is lost on the way.
    start_ohne_antwort: bool,
    /// The refusal of a start over a route (gap L14, A46, A129): route and payload of the frame `Ablehnung`, as the service
    /// would send it.
    route_ablehnungen: Vec<(String, Value)>,
}

/// A handle on the state of a mock-up (for the runner and the pictures).
pub type Griff = Rc<RefCell<Stand>>;

/// The mock-up.
pub struct Attrappe {
    stand: Griff,
}

fn sitzung(
    id: &str,
    name: &str,
    projekt: &str,
    teile: (&str, &str, &str),
    laeuft: bool,
    code: i64,
    nr: u8,
) -> Sitzung {
    Sitzung {
        id: id.to_owned(),
        name: name.to_owned(),
        projekt: projekt.to_owned(),
        ordner: format!("~/AI/{projekt}"),
        harness: teile.0.to_owned(),
        modell: teile.1.to_owned(),
        route: teile.2.to_owned(),
        laeuft,
        code,
        nr,
        modellwahl: None,
        ruhe: None,
        eingang: 0,
        fortsetzung_von: None,
        zone: None,
    }
}

fn arbeiter(id: &str, sitzung: &str, rolle: &str, modell: &str, zustand: &str, nr: u8) -> Arbeiter {
    Arbeiter {
        id: id.to_owned(),
        sitzung: sitzung.to_owned(),
        rolle: rolle.to_owned(),
        modell: modell.to_owned(),
        zustand: zustand.to_owned(),
        nr,
    }
}

/// The text of the terminal of the orchestrator in the mock-up: plain lines in the line form of `rasterauszug`.
pub(crate) fn orchestrator_text() -> Vec<String> {
    [
        "\u{1b}[1mcopilot\u{1b}[0m · opus · ~/AI/werkbank",
        "",
        "> Plane den Pilot des App-Fensters und verteile die Arbeit.",
        "",
        "\u{1b}[32m●\u{1b}[0m Ich lese OBERFLAECHE.md, Abschnitt 2, und teile die Bedienwege auf.",
        "  └  46 Bedienwege mit Umfang Pilot, 18 danach, 4 entfallen",
        "",
        "\u{1b}[32m●\u{1b}[0m Worker 1 baut die Leiste, Worker 2 das Terminal, Worker 3 den Inspektor.",
        "",
        "┌──────────────────────────────────────────────┐",
        "│ Grüße aus dem Terminal: äöü ÄÖÜ ß € – „“ … ✓ │",
        "└──────────────────────────────────────────────┘",
        "",
        "\u{1b}[2m? für Hilfe\u{1b}[0m",
        "> ",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect()
}

fn worker_text(rolle: &str, n: usize) -> Vec<String> {
    vec![
        format!("\u{1b}[1m{rolle}\u{1b}[0m"),
        String::new(),
        format!("\u{1b}[32m●\u{1b}[0m Schritt {n}: lese Auftrag und Ordner"),
        "  └  cargo build -p fenster".to_owned(),
        "\u{1b}[33m●\u{1b}[0m wartet auf Freigabe".to_owned(),
        "> ".to_owned(),
    ]
}

impl Attrappe {
    /// A new mock-up of the given form and a handle on its state. The first frames (session list, start choice, and in
    /// the target state the workers, requests and settings) wait for the first [`Weg::abholen`].
    #[must_use]
    pub fn neu(form: Form) -> (Attrappe, Griff) {
        let mut sitzungen = vec![
            sitzung(
                "s-1",
                "Planung Pilot",
                "werkbank",
                ("copilot", "opus", "cloud"),
                true,
                0,
                1,
            ),
            sitzung(
                "s-2",
                "Abnahme Fenster",
                "werkbank",
                ("copilot", "sonnet", "cloud"),
                true,
                0,
                2,
            ),
            sitzung(
                "s-3",
                "Datenabgleich",
                "kunde-nord",
                ("pi", "qwen3-coder", "lokal"),
                false,
                0,
                3,
            ),
            sitzung(
                "s-4",
                "Import Altbestand",
                "kunde-nord",
                ("opencode", "qwen3-coder", "lokal"),
                false,
                137,
                4,
            ),
        ];
        if form == Form::Heute {
            sitzungen.truncate(2);
        }
        let rollen = [
            ("w-1", "Leiste", "sonnet", "laeuft"),
            ("w-2", "Terminal", "opus", "laeuft"),
            ("w-3", "Inspektor", "sonnet", "wartet"),
            ("w-4", "Tests", "haiku", "laeuft"),
            ("w-5", "Bilder", "sonnet", "laeuft"),
            ("w-6", "Tastatur", "sonnet", "fertig"),
            ("w-7", "Merken", "haiku", "laeuft"),
            ("w-8", "Review", "opus", "laeuft"),
        ];
        let mut arbeiter_liste: Vec<Arbeiter> = rollen
            .iter()
            .zip(10_u8..)
            .map(|((id, rolle, modell, zustand), nr)| {
                arbeiter(id, "s-1", rolle, modell, zustand, nr)
            })
            .collect();
        arbeiter_liste.push(arbeiter("w-9", "s-2", "Prüfung", "sonnet", "laeuft", 20));
        let mut texte = vec![(1, orchestrator_text()), (2, worker_text("Abnahme", 1))];
        for (i, a) in arbeiter_liste.iter().enumerate() {
            texte.push((a.nr, worker_text(&a.rolle, i + 1)));
        }
        // the view `sicht` of `regelebenen` 15.5 for a user who is no admin: value, origin, whether it may be changed, the
        // reason of a lock; an admin may change every key except a fixed one (rule 0 and 1)
        let e = |k: &str, w: Value, h: &str, aenderbar: bool, grund: Option<&str>| {
            (
                k.to_owned(),
                w,
                h.to_owned(),
                aenderbar,
                grund.map(str::to_owned),
            )
        };
        let einstellungen = vec![
            e("aussehen.thema", json!("system"), "nutzer", true, None),
            e("aussehen.farbsatz", json!("grau"), "firma", true, None),
            e("aussehen.terminal", json!("dunkel"), "firma", true, None),
            e(
                crate::einstellungstexte::SCHLUESSEL_SCHRIFTGROESSE,
                json!(13),
                "firma",
                true,
                None,
            ),
            e(
                "sitzung.harness",
                json!("copilot"),
                "gruppe Entwicklung",
                true,
                None,
            ),
            e("sitzung.modell", json!("sonnet"), "nutzer", true, None),
            e("sitzung.effort", json!("medium"), "nutzer", true, None),
            e(
                "harnesses",
                json!({"intern": ["copilot", "pi", "opencode"], "kundendaten": ["pi"]}),
                "firma",
                true,
                Some("nur_strenger"),
            ),
            e(
                "modelle",
                json!({"intern": ["sonnet", "opus"], "kundendaten": ["sonnet"]}),
                "firma",
                true,
                Some("nur_strenger"),
            ),
            e(
                "effort.grenzen",
                json!([{"harness": "copilot", "erlaubt": ["none", "low", "medium"]},
                       {"harness": "pi", "klasse": "kundendaten", "erlaubt": ["off", "low"]}]),
                "firma",
                false,
                Some("nur_admin"),
            ),
            e(
                "optionen.copilot_ohne_rueckfrage",
                json!(false),
                "firma",
                false,
                Some("nur_admin"),
            ),
            e(
                "optionen.copilot_telemetrie",
                json!(false),
                "firma",
                false,
                Some("nur_admin"),
            ),
            e(
                "optionen.copilot_eingeschraenktes_token",
                json!(false),
                "firma",
                false,
                Some("nur_admin"),
            ),
            e(
                "optionen.lokale_ca",
                json!(false),
                "firma",
                false,
                Some("nur_admin"),
            ),
            e(
                "optionen.herstellerzugang",
                json!(false),
                "firma",
                false,
                Some("fest"),
            ),
            // the deadlines of a release (`regelebenen` 15.1.2): only the company sets them; 120 s is the catalogue of the
            // case of the decision (`frist-wirksam-server-strenger`)
            e(
                "aufsicht.freigabefrist_ms",
                json!(120_000),
                "firma",
                false,
                Some("nur_admin"),
            ),
            e(
                "aufsicht.einloesefrist_ms",
                json!(300_000),
                "firma",
                false,
                Some("nur_admin"),
            ),
        ];
        let stand = Stand {
            form,
            sitzungen,
            arbeiter: if form == Form::Ziel {
                arbeiter_liste
            } else {
                Vec::new()
            },
            // requests are a message of today (`Anfragen`); the worker of a request is a field of L1
            anfragen: {
                let mut a = vec![
                    json!({"id": "a-1", "sitzung": "s-1", "werkzeug": "Bash", "vorschau": "cargo test -p fenster --locked", "worker": "w-3"}),
                    json!({"id": "a-2", "sitzung": "s-1", "werkzeug": "Write", "vorschau": "rust/crates/fenster/src/gestalt.rs", "worker": "w-5"}),
                ];
                if form == Form::Heute {
                    for x in &mut a {
                        if let Some(o) = x.as_object_mut() {
                            o.remove("worker");
                        }
                    }
                }
                a
            },
            verlauf: vec![
                json!({"text": "Bash: cargo fmt --check", "erteilt": true, "worker": "w-1"}),
                json!({"text": "WebFetch: example.org", "erteilt": false, "begruendung": "Netz gesperrt", "worker": "w-2"}),
            ],
            texte,
            ausgang: VecDeque::new(),
            offen: true,
            verbindung: Verbindung::neu(false),
            groesse: Vec::new(),
            ereignisse: Vec::new(),
            admin: false,
            einstellungen,
            routen: None,
            start_ohne_antwort: false,
            route_ablehnungen: Vec::new(),
        };
        let griff = Rc::new(RefCell::new(stand));
        {
            let mut s = griff.borrow_mut();
            s.liste();
            s.startwahl();
            s.anfragen_senden();
            if form == Form::Ziel {
                s.agenten();
                s.einstellungen_senden();
                s.schutzstand_senden();
                s.fristen_senden();
            }
        }
        (
            Attrappe {
                stand: Rc::clone(&griff),
            },
            griff,
        )
    }
}

impl Stand {
    fn nachricht(&mut self, n: &Value) {
        self.ausgang.push_back(Rahmen {
            art: NACHRICHT,
            nutz: n.to_string().into_bytes(),
        });
    }

    fn ablehnen(&mut self, grund: &str) {
        self.ausgang.push_back(Rahmen {
            art: ABLEHNUNG,
            nutz: json!({"grund": grund}).to_string().into_bytes(),
        });
    }

    fn liste(&mut self) {
        let ziel = self.form == Form::Ziel;
        let sitzungen: Vec<Value> = self
            .sitzungen
            .iter()
            .map(|s| {
                let zustand = match s.ruhe {
                    Some(r) => r,
                    None if s.laeuft => "laeuft",
                    None => "beendet",
                };
                let mut x = json!({"id": s.id, "harness": s.harness, "modell": s.modell, "route": s.route, "kunde": "",
                    "zustand": zustand, "nr": s.nr});
                // a resting session carries no code (DI-R8 point 1)
                if !s.laeuft && s.ruhe.is_none() {
                    x["code"] = json!(s.code);
                }
                // a field of today's contract `dienst` (addendum „Modellwahl beim Start“, point 5), in both forms
                if let Some(m) = &s.modellwahl {
                    x["modellwahl"] = m.clone();
                }
                // the zone of the route (contract `dienst`, Nachtrag "Routenlage"), in both forms
                if let Some(z) = &s.zone {
                    x["zone"] = z.clone();
                }
                if ziel {
                    x["name"] = json!(s.name);
                    x["ordner"] = json!(s.ordner);
                    x["projekt"] = json!(s.projekt);
                    if s.eingang > 0 {
                        x["eingang"] = json!(s.eingang);
                    }
                    if let Some(v) = &s.fortsetzung_von {
                        x["fortsetzung_von"] = json!(v);
                    }
                }
                x
            })
            .collect();
        self.nachricht(&json!({"art": "Sitzungsliste", "sitzungen": sitzungen}));
    }

    fn startwahl(&mut self) {
        let mut n = json!({"art": "Startwahl", "fassung": 1,
            "harness": [{"name": "copilot"}, {"name": "pi"}, {"name": "opencode"}],
            "routen": [{"schluessel": "cloud", "art": "cloud", "klasse": "intern", "modell": "sonnet"},
                       {"schluessel": "lokal", "art": "lokal", "klasse": "vertraulich", "modell": "qwen3-coder"}],
            "kunden": ["kunde-nord", null]});
        if self.form == Form::Ziel {
            // L10: the allowed efforts per route and model and the default of the person
            n["efforts"] = json!({"cloud": ["low", "medium", "high"], "lokal": ["medium"]});
            n["effort_vorgabe"] = json!("medium");
            // version 2 (contract `start`): the efforts of each route per program, as the service takes them from
            // `effort.grenzen` of the settings (contract 2, block `effort`); the page "Sitzung" offers them as the thinking
            // level
            n["fassung"] = json!(2);
            let e = |harness: &str, modell: &str, erlaubt: &[&str]| {
                json!({"harness": harness, "modell": modell, "erlaubt": erlaubt,
                       "vorgabe": if erlaubt.contains(&"medium") { json!("medium") } else { Value::Null }})
            };
            n["routen"][0]["efforts"] = json!([
                e("copilot", "sonnet", &["none", "low", "medium"]),
                e("pi", "sonnet", &[]),
                e("opencode", "sonnet", &[]),
            ]);
            n["routen"][1]["efforts"] = json!([
                e("copilot", "qwen3-coder", &["none", "low", "medium"]),
                e("pi", "qwen3-coder", &[]),
                e("opencode", "qwen3-coder", &[]),
            ]);
        }
        // the routes of a situation replace those of the mock-up as they are, efforts included
        if let Some(r) = &self.routen {
            n["routen"] = r.clone();
        }
        self.nachricht(&n);
    }

    fn agenten(&mut self) {
        let agenten: Vec<Value> = self
            .arbeiter
            .iter()
            .map(|a| json!({"worker": a.id, "zustand": a.zustand, "sitzung": a.sitzung, "rolle": a.rolle, "modell": a.modell, "nr": a.nr}))
            .collect();
        self.nachricht(&json!({"art": "Agenten", "agenten": agenten}));
    }

    fn anfragen_senden(&mut self) {
        let a = self.anfragen.clone();
        self.nachricht(&json!({"art": "Anfragen", "anfragen": a}));
        // the guard history is a message of L6
        if self.form == Form::Ziel {
            let v = self.verlauf.clone();
            self.nachricht(&json!({"art": "Guardverlauf", "eintraege": v}));
        }
    }

    fn einstellungen_senden(&mut self) {
        let eintraege: Vec<Value> = self
            .einstellungen
            .iter()
            .map(|(k, w, h, nutzer, grund)| {
                let bereich = if k.starts_with("aussehen.") {
                    "nutzer"
                } else {
                    ansicht::ziel::KATALOG
                        .iter()
                        .find(|(x, ..)| x == k)
                        .map_or("admin", |(_, b, _)| *b)
                };
                let fest = grund.as_deref() == Some("fest");
                let (aenderbar, grund) = if self.admin && !fest {
                    (true, None)
                } else {
                    (*nutzer, grund.clone())
                };
                json!({"schluessel": k, "wert": w, "herkunft": h, "bereich": bereich, "aenderbar": aenderbar, "grund": grund})
            })
            .collect();
        self.nachricht(&json!({"art": "Einstellungen", "admin": self.admin, "eintraege": eintraege, "werte": {}}));
    }

    /// The measured state of the protection layers, read only (decision of the orchestrator, 27.11.2026): dates of the
    /// installation, the last start (a neutral example time) and the network targets per origin. No message of the
    /// service carries it yet; the name and the fields are the proposal of the window.
    fn schutzstand_senden(&mut self) {
        self.nachricht(&json!({"art": "Schutzstand",
            "einschluss": {"probelauf": "2026-11-27"},
            "halter": {"eingerichtet": "2026-11-27"},
            "letzter_start": {"zeit": 1_000_000_000_000_u64, "ergebnis": "gestartet"},
            "netzziele": [{"herkunft": "firma", "anzahl": 3}, {"herkunft": "nutzer", "anzahl": 2}]}));
    }

    /// The effective deadline of a release for each MCP server, read only (`regelebenen` 15.1.2, decision of the orchestrator,
    /// 27.11.2026), as `regelebenen::frist::wirksam` computes it. Catalogue 120 s and 5 min; the server `tickets` sets 30 s
    /// and 1 h, the server `wiki` only 1 min to redeem. No message of the service carries it yet; the name and the fields
    /// are the proposal of the window.
    fn fristen_senden(&mut self) {
        let f = |schluessel: &str, server: &str, wert: u64, herkunft: &str| json!({"schluessel": schluessel, "server": server, "wert": wert, "herkunft": herkunft});
        let (e, l) = ("aufsicht.freigabefrist_ms", "aufsicht.einloesefrist_ms");
        self.nachricht(&json!({"art": "Fristen", "fristen": [
            f(e, "tickets", 30_000, "firmendatei"),
            f(e, "wiki", 120_000, "katalog"),
            f(l, "tickets", 300_000, "katalog"),
            f(l, "wiki", 60_000, "firmendatei"),
        ]}));
    }

    /// The picture of raster `nr` at the size the window asked for, as a frame.
    fn bild(&mut self, sitzung: &str, nr: u8, groesse: (usize, usize)) {
        let texte = self
            .texte
            .iter()
            .find(|(n, _)| *n == nr)
            .map(|(_, t)| t.clone())
            .unwrap_or_default();
        let (spalten, zeilen) = (groesse.0.clamp(2, 1000), groesse.1.clamp(1, 1000));
        let mut z: Vec<String> = texte.iter().take(zeilen).cloned().collect();
        z.resize(zeilen, String::new());
        let cursor_zeile = texte.len().min(zeilen).saturating_sub(1);
        let cursor_spalte = texte
            .get(cursor_zeile)
            .map_or(0, |t| t.chars().count())
            .min(spalten - 1);
        let stand = self.ereignisse.len() as u64 + 1;
        let msg = json!({"art": "Abzug", "sitzung": sitzung, "stand": stand, "groesse": [spalten, zeilen],
            "invers": false, "zeilen": z, "cursor": [cursor_zeile, cursor_spalte, true]});
        if let Ok(Some(nutz)) = self.verbindung.nimm(nr, &msg) {
            self.ausgang.push_back(Rahmen { art: RASTER, nutz });
        }
    }

    fn nr_von(&self, sitzung: &str, nr: Option<u8>) -> Option<u8> {
        nr.or_else(|| {
            self.sitzungen
                .iter()
                .find(|s| s.id == sitzung)
                .map(|s| s.nr)
        })
    }

    fn tippen(&mut self, sitzung: &str, was: &str) {
        let Some(nr) = self.nr_von(sitzung, None) else {
            return;
        };
        if let Some((_, t)) = self.texte.iter_mut().find(|(n, _)| *n == nr) {
            if was == "\n" {
                let zeile = t.last().cloned().unwrap_or_default();
                t.push(format!("EMPFANGEN {}", zeile.trim_start_matches("> ")));
                t.push("> ".to_owned());
            } else if let Some(letzte) = t.last_mut() {
                letzte.push_str(was);
            }
        }
        let g = self
            .groesse
            .iter()
            .find(|(n, _)| *n == nr)
            .map_or((80, 24), |(_, g)| *g);
        let id = sitzung.to_owned();
        self.bild(&id, nr, g);
    }

    fn sitzung_mut(&mut self, id: &str) -> Option<&mut Sitzung> {
        self.sitzungen.iter_mut().find(|s| s.id == id)
    }

    fn ereignis(&mut self, e: &Value) {
        self.ereignisse.push(e.clone());
        let art = e.get("art").and_then(Value::as_str).unwrap_or("");
        let s = e
            .get("sitzung")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let ziel = self.form == Form::Ziel;
        let zahl = |k: &str| {
            e.get(k)
                .and_then(Value::as_u64)
                .and_then(|n| usize::try_from(n).ok())
        };
        match art {
            "Abo" => {
                if e.get("an") == Some(&Value::Bool(false)) {
                    return;
                }
                let nr = e
                    .get("nr")
                    .and_then(Value::as_u64)
                    .and_then(|n| u8::try_from(n).ok());
                let Some(nr) = self.nr_von(&s, nr) else {
                    return self.ablehnen("sitzung_unbekannt");
                };
                let g = (zahl("spalten").unwrap_or(80), zahl("zeilen").unwrap_or(24));
                self.groesse.retain(|(n, _)| *n != nr);
                self.groesse.push((nr, g));
                self.verbindung.vergessen(nr);
                self.bild(&s, nr, g);
            }
            "Groesse" => {
                let nr = e
                    .get("nr")
                    .and_then(Value::as_u64)
                    .and_then(|n| u8::try_from(n).ok());
                if let Some(nr) = self.nr_von(&s, nr) {
                    let g = (zahl("spalten").unwrap_or(80), zahl("zeilen").unwrap_or(24));
                    self.groesse.retain(|(n, _)| *n != nr);
                    self.groesse.push((nr, g));
                    self.verbindung.vergessen(nr);
                    self.bild(&s, nr, g);
                }
            }
            "Text" | "Einfuegen" => {
                let t = e
                    .get("text")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                self.tippen(&s, &t);
            }
            "Taste" => {
                if e.get("taste").and_then(Value::as_str) == Some("Enter") {
                    self.tippen(&s, "\n");
                }
            }
            "Beenden" => {
                if let Some(x) = self.sitzung_mut(&s) {
                    x.laeuft = false;
                    x.code = 0;
                    // a resting session ends, its waiting messages go (DI-R6 point 1)
                    x.ruhe = None;
                    x.eingang = 0;
                }
                self.liste();
            }
            "Pausieren" | "Abschalten" if ziel => {
                let neu = if art == "Pausieren" {
                    "pausiert"
                } else {
                    "aus"
                };
                match self.sitzungen.iter_mut().find(|x| x.id == s) {
                    None => self.ablehnen("sitzung_unbekannt"),
                    Some(x) if x.ruhe == Some(neu) => {
                        let grund = if neu == "pausiert" {
                            "schon_pausiert"
                        } else {
                            "schon_aus"
                        };
                        self.ablehnen(grund);
                    }
                    Some(x) if x.ruhe == Some("aus") => self.ablehnen("sitzung_aus"),
                    Some(x) if !x.laeuft && x.ruhe.is_none() => self.ablehnen("sitzung_beendet"),
                    Some(x) => {
                        x.laeuft = false;
                        x.ruhe = Some(neu);
                        self.liste();
                    }
                }
            }
            "Wecken" if ziel => match self.sitzungen.iter().find(|x| x.id == s).map(|x| x.ruhe) {
                None => self.ablehnen("sitzung_unbekannt"),
                Some(Some("pausiert")) => self.aufwecken(&s),
                Some(Some(_)) => self.ablehnen("sitzung_aus"),
                Some(None) => {}
            },
            "Fortsetzen"
                if ziel && self.sitzungen.iter().any(|x| x.id == s && x.ruhe.is_some()) =>
            {
                self.aufwecken(&s);
            }
            "Starten" if self.start_ohne_antwort => {}
            "Starten" => {
                let n = self.sitzungen.len() + 1;
                let id = format!("s-{n}");
                // the form of the service (contract `dienst`, `starten_form`): the start structure under `start`, the identifier
                // beside `art`, no other key on the top level; a flat start is refused with `start_form`
                let erlaubt = [
                    "art",
                    "start",
                    "t",
                    "betrachter",
                    "orchestrator",
                    "rolle",
                    "kennung",
                ];
                let start = e.get("start").filter(|v| v.is_object());
                let form_gut = start.is_some()
                    && e.as_object()
                        .is_some_and(|o| o.keys().all(|k| erlaubt.contains(&k.as_str())));
                if !form_gut {
                    self.ausgang.push_back(Rahmen {
                        art: ABLEHNUNG,
                        nutz: json!({"code": "start_form", "text": "Start hat falsche Form"})
                            .to_string()
                            .into_bytes(),
                    });
                    return;
                }
                let feld = |k: &str| {
                    start
                        .and_then(|s| s.get(k))
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_owned()
                };
                // without `kennung` the service refuses before every stage (contract `dienst`, Nachtrag "Die Start-Kennung ist
                // Pflicht", points 1 and 2)
                if e.get("kennung").and_then(Value::as_str).is_none() {
                    self.ausgang.push_back(Rahmen {
                        art: ABLEHNUNG,
                        nutz: json!({"code": "kennung_fehlt", "text": "Start ohne Kennung"})
                            .to_string()
                            .into_bytes(),
                    });
                    return;
                }
                let ordner = feld("arbeitsordner");
                if ordner.is_empty() {
                    self.ausgang.push_back(Rahmen {
                        art: ABLEHNUNG,
                        nutz: json!({"code": "start.arbeitsordner_fehlt", "text": "Der Arbeitsordner fehlt"})
                            .to_string()
                            .into_bytes(),
                    });
                    return;
                }
                // A46, A129: a start over a route the situation refuses gets the refusal of the service, and nothing starts
                let route = feld("route");
                if let Some((_, nutz)) = self.route_ablehnungen.iter().find(|(r, _)| *r == route) {
                    self.ausgang.push_back(Rahmen {
                        art: ABLEHNUNG,
                        nutz: nutz.to_string().into_bytes(),
                    });
                    return;
                }
                let zone = self
                    .routen
                    .as_ref()
                    .and_then(Value::as_array)
                    .and_then(|l| l.iter().find(|x| x["schluessel"] == route.as_str()))
                    .and_then(|x| x.get("zone"))
                    .filter(|z| !z.is_null())
                    .cloned();
                let projekt = ordner.rsplit('/').next().unwrap_or("").to_owned();
                let mut neu = sitzung(
                    &id,
                    &feld("name"),
                    &projekt,
                    (&feld("harness"), &feld("modell"), &feld("route")),
                    true,
                    0,
                    30,
                );
                neu.ordner = ordner;
                neu.zone = zone;
                self.sitzungen.push(neu);
                self.liste();
                self.nachricht(&json!({"art": "Gestartet", "sitzung": id}));
            }
            "Antwort" => {
                let d = e.get("dialog").cloned().unwrap_or(Value::Null);
                self.nachricht(&json!({"art": "DialogEnde", "sitzung": s, "id": d}));
            }
            "Fortsetzen" | "Wiederbeleben" if ziel => {
                if let Some(x) = self.sitzung_mut(&s) {
                    x.laeuft = true;
                }
                self.liste();
            }
            "Loeschen" if ziel => {
                self.sitzungen.retain(|x| x.id != s);
                self.liste();
            }
            "Umbenennen" if ziel => {
                let name = e
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                if let Some(x) = self.sitzung_mut(&s) {
                    x.name = name;
                }
                self.liste();
            }
            "Freigabe" if ziel => {
                // the form of the view core (R-L6 point 1): one id in `anfragen`; without `entscheidung` nothing is released
                let id = e
                    .get("anfragen")
                    .and_then(Value::as_array)
                    .and_then(|l| l.first())
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let erteilt = match e.get("entscheidung") {
                    None | Some(Value::Null) => return self.ablehnen("entscheidung_fehlt"),
                    Some(w) if *w == "erteilen" => true,
                    Some(w) if *w == "ablehnen" => false,
                    Some(_) => return self.ablehnen("ereignis_ungueltig"),
                };
                if let Some(pos) = self
                    .anfragen
                    .iter()
                    .position(|a| a.get("id").and_then(Value::as_str) == Some(id))
                {
                    let a = self.anfragen.remove(pos);
                    let text = format!(
                        "{}: {}",
                        a.get("werkzeug").and_then(Value::as_str).unwrap_or(""),
                        a.get("vorschau").and_then(Value::as_str).unwrap_or("")
                    );
                    self.verlauf.insert(
                        0,
                        json!({"text": text, "erteilt": erteilt, "begruendung": e.get("begruendung").cloned().unwrap_or(Value::Null)}),
                    );
                }
                self.anfragen_senden();
            }
            "EinstellungSetzen" if ziel => {
                let k = e
                    .get("schluessel")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                let w = e.get("wert").cloned().unwrap_or(Value::Null);
                let admin = self.admin;
                match self.einstellungen.iter_mut().find(|(x, ..)| *x == k) {
                    Some(eintrag)
                        if (eintrag.3 || admin) && eintrag.4.as_deref() != Some("fest") =>
                    {
                        eintrag.1 = w;
                        let ebene = e.get("ebene").and_then(Value::as_str).unwrap_or("nutzer");
                        ebene.clone_into(&mut eintrag.2);
                        self.einstellungen_senden();
                    }
                    _ => self.ablehnen("einstellung_gesperrt"),
                }
            }
            "OrdnerLesen" if ziel => {
                let pfad = e
                    .get("pfad")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                let ordner = self
                    .sitzungen
                    .iter()
                    .find(|x| x.id == s)
                    .map(|x| x.ordner.clone())
                    .unwrap_or_default();
                self.nachricht(&json!({"art": "Ordnerinhalt", "sitzung": s, "pfad": if pfad.is_empty() { ordner } else { pfad },
                    "eintraege": [{"name": "rust", "ordner": true}, {"name": "spec", "ordner": true}, {"name": "README.md", "ordner": false},
                                  {"name": "SESSION-STATE.md", "ordner": false}, {"name": "Cargo.toml", "ordner": false}]}));
            }
            "InhaltSuchen" if ziel => {
                let muster = e
                    .get("muster")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                self.nachricht(&json!({"art": "Suchtreffer", "sitzung": s, "muster": muster,
                    "treffer": [{"pfad": "rust/crates/fenster/src/gestalt.rs", "zeile": 12, "text": format!("… {muster} …")}]}));
            }
            _ => self.ablehnen("art_nicht_erlaubt"),
        }
    }

    /// Wakes the resting session `alt` and folds it at once (DI-R5): a new id at the same place, with name, picture and
    /// workers of the predecessor; the predecessor leaves the list.
    fn aufwecken(&mut self, alt: &str) {
        let neu = format!("s-{}", self.sitzungen.len() + 10);
        if let Some(x) = self.sitzungen.iter_mut().find(|x| x.id == alt) {
            x.id.clone_from(&neu);
            x.laeuft = true;
            x.ruhe = None;
            x.eingang = 0;
            x.fortsetzung_von = Some(alt.to_owned());
        }
        for a in &mut self.arbeiter {
            if a.sitzung == alt {
                a.sitzung.clone_from(&neu);
            }
        }
        self.liste();
        self.agenten();
    }

    // ------------------------------------------------------------------ situations for the runner and the pictures

    /// Adds a paused session with two waiting messages (s-5) and a switched off session (s-6) to the list (E10, E11).
    pub fn ruhende(&mut self) {
        if self.sitzungen.iter().any(|x| x.ruhe.is_some()) {
            return;
        }
        let mut p = sitzung(
            "s-5",
            "Recherche Ablage",
            "werkbank",
            ("copilot", "sonnet", "cloud"),
            false,
            0,
            5,
        );
        p.ruhe = Some("pausiert");
        p.eingang = 2;
        let mut a = sitzung(
            "s-6",
            "Nachtlauf Prüfung",
            "kunde-nord",
            ("pi", "qwen3-coder", "lokal"),
            false,
            0,
            6,
        );
        a.ruhe = Some("aus");
        self.sitzungen.push(p);
        self.sitzungen.push(a);
        self.liste();
    }

    /// Ends the stream (B05).
    pub fn trennen(&mut self) {
        self.offen = false;
    }

    /// Whether `Starten` stays without an answer from now on (no `Gestartet`, no `Ablehnung`), as when the answer of the
    /// service is lost on the way; the event is still recorded.
    pub fn start_ohne_antwort(&mut self, ja: bool) {
        self.start_ohne_antwort = ja;
    }

    /// Sends the frame 0x08 `Fehler` with the code `code` (contract `dienst`, section 5: `{"fehler": "<code>"}`). The service
    /// ends the connection after it; here [`Stand::trennen`] does that, so the frame still goes out.
    pub fn fehler(&mut self, code: &str) {
        self.ausgang.push_back(Rahmen {
            art: FEHLER,
            nutz: json!({ "fehler": code }).to_string().into_bytes(),
        });
    }

    /// Opens a dialog of a harness in session `sitzung` (B42).
    pub fn dialog(&mut self, sitzung: &str) {
        self.nachricht(
            &json!({"art": "Dialog", "sitzung": sitzung, "id": "d-1", "dialog_art": "auswahl",
            "optionen": ["Ja, weiter", "Nein, abbrechen"]}),
        );
    }

    /// Sends a note (B67) for session `sitzung`.
    pub fn hinweis(&mut self, sitzung: &str) {
        self.nachricht(
            &json!({"art": "Hinweis", "sitzung": sitzung, "hinweis": "osc52_geschrieben"}),
        );
    }

    /// Makes the viewer an admin (L4, B78) and sends the settings again.
    pub fn admin_setzen(&mut self, admin: bool) {
        self.admin = admin;
        if self.form == Form::Ziel {
            self.einstellungen_senden();
        }
    }

    /// Gives session `sitzung` the field `modellwahl` of the list (contract `dienst`, addendum „Modellwahl beim Start“,
    /// point 5), as it is, and sends the list again; `Value::Null` takes the field away.
    pub fn modellwahl(&mut self, sitzung: &str, feld: Value) {
        if let Some(x) = self.sitzung_mut(sitzung) {
            x.modellwahl = (!feld.is_null()).then_some(feld);
        }
        self.liste();
    }

    /// Sends `Startwahl` again with these routes in place of the two of the mock-up (each with `schluessel`, `art`,
    /// `klasse`, `modell` and, for version 2, `efforts`), for the start of a route without a model.
    pub fn startwahl_routen(&mut self, routen: Value) {
        self.routen = Some(routen);
        self.startwahl();
    }

    /// Routes and zones (gap L14, A46, A129): `Startwahl` carries these routes with `status`, `grund`, `zone` and
    /// `waehlbar` as they are; a start over a route of `ablehnungen` gets that payload of `Ablehnung`; the sessions of `zonen`
    /// get the field `zone` in the list.
    pub fn routenlage(
        &mut self,
        routen: Value,
        ablehnungen: Vec<(String, Value)>,
        zonen: &[(&str, Value)],
    ) {
        self.route_ablehnungen = ablehnungen;
        for (id, z) in zonen {
            if let Some(x) = self.sitzung_mut(id) {
                x.zone = Some(z.clone());
            }
        }
        self.liste();
        self.startwahl_routen(routen);
    }

    /// Ends every session (B34 after a new list).
    pub fn alle_beenden(&mut self) {
        for s in &mut self.sitzungen {
            s.laeuft = false;
        }
        self.liste();
    }

    /// Before the first frame: no session runs, so the window chooses none (SE2 point 1, B34).
    pub fn nur_beendete(&mut self) {
        for s in &mut self.sitzungen {
            s.laeuft = false;
        }
        self.ausgang.clear();
        self.liste();
        self.startwahl();
        self.anfragen_senden();
        if self.form == Form::Ziel {
            self.agenten();
            self.einstellungen_senden();
            self.schutzstand_senden();
            self.fristen_senden();
        }
    }
}

impl Weg for Attrappe {
    fn senden(&mut self, ereignis: &Value) {
        self.stand.borrow_mut().ereignis(ereignis);
    }

    fn abholen(&mut self) -> Vec<Rahmen> {
        let mut s = self.stand.borrow_mut();
        if !s.offen {
            return Vec::new();
        }
        s.ausgang.drain(..).collect()
    }

    fn offen(&self) -> bool {
        self.stand.borrow().offen
    }

    fn geschlossen(&self) -> Luecken {
        match self.stand.borrow().form {
            Form::Heute => Luecken::KEINE,
            Form::Ziel => Luecken::ALLE,
        }
    }

    fn ist_attrappe(&self) -> bool {
        true
    }

    fn ruhende_zeigen(&mut self) {
        self.stand.borrow_mut().ruhende();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The messages of the mock-up after its first frames, by kind.
    fn nachrichten(form: Form) -> Vec<Value> {
        let (mut a, _griff) = Attrappe::neu(form);
        let mut aus = Vec::new();
        for _ in 0..4 {
            for r in a.abholen() {
                if r.art == NACHRICHT {
                    aus.push(serde_json::from_slice(&r.nutz).expect("json"));
                }
            }
        }
        aus
    }

    #[test]
    fn the_programs_of_the_mock_up_are_those_of_the_pilot() {
        let pilot = ["copilot", "pi", "opencode"];
        let n = nachrichten(Form::Ziel);
        let wahl = n
            .iter()
            .find(|m| m["art"] == "Startwahl")
            .expect("Startwahl");
        let namen: Vec<&str> = wahl["harness"]
            .as_array()
            .expect("harness")
            .iter()
            .filter_map(|h| h["name"].as_str())
            .collect();
        assert_eq!(namen, pilot);
        let liste = n
            .iter()
            .find(|m| m["art"] == "Sitzungsliste")
            .expect("Sitzungsliste");
        for s in liste["sitzungen"].as_array().expect("sitzungen") {
            let h = s["harness"].as_str().expect("harness");
            assert!(pilot.contains(&h), "{h}");
        }
        let einstellungen = n
            .iter()
            .find(|m| m["art"] == "Einstellungen")
            .expect("Einstellungen");
        let text = einstellungen.to_string();
        assert!(!text.contains("claude"), "{text}");
        assert!(text.contains("opencode"), "{text}");
    }

    fn ablehnungen(a: &mut Attrappe) -> Vec<String> {
        a.abholen()
            .into_iter()
            .filter(|r| r.art == ABLEHNUNG)
            .map(|r| String::from_utf8_lossy(&r.nutz).into_owned())
            .collect()
    }

    /// Contract `dienst`, Nachtrag "Die Start-Kennung ist Pflicht", points 1 and 2: a start without `kennung` is refused with
    /// `kennung_fehlt` before the folder is looked at, and no session comes; with `kennung` the folder rule follows as before.
    #[test]
    fn a_start_without_identifier_is_refused() {
        let (mut a, _griff) = Attrappe::neu(Form::Ziel);
        a.abholen();
        let vorher = a.stand.borrow().sitzungen.len();
        a.senden(&json!({"art": "Starten", "start": {"arbeitsordner": "/heim/beispiel/eins"}}));
        let ohne = ablehnungen(&mut a);
        assert_eq!(ohne.len(), 1, "{ohne:?}");
        let j: Value = serde_json::from_str(&ohne[0]).expect("json");
        assert_eq!(
            j,
            json!({"code": "kennung_fehlt", "text": "Start ohne Kennung"})
        );
        assert_eq!(a.stand.borrow().sitzungen.len(), vorher, "keine Sitzung");
        a.senden(&json!({"art": "Starten", "start": {"arbeitsordner": ""}, "kennung": "0123456789abcdef0123456789abcdef"}));
        let leer = ablehnungen(&mut a);
        assert_eq!(leer.len(), 1, "{leer:?}");
        assert!(leer[0].contains("start.arbeitsordner_fehlt"), "{leer:?}");
    }

    /// Contract `dienst`, `starten_form`: the start structure goes under `start`; a flat start (the structure beside `art` and
    /// `kennung`) is refused with `start_form` and no session comes.
    #[test]
    fn a_flat_start_is_refused_with_the_form_error() {
        let (mut a, _griff) = Attrappe::neu(Form::Ziel);
        a.abholen();
        let vorher = a.stand.borrow().sitzungen.len();
        a.senden(&json!({"art": "Starten", "arbeitsordner": "/heim/beispiel/eins", "kennung": "0123456789abcdef0123456789abcdef"}));
        let flach = ablehnungen(&mut a);
        assert_eq!(flach.len(), 1, "{flach:?}");
        let j: Value = serde_json::from_str(&flach[0]).expect("json");
        assert_eq!(
            j,
            json!({"code": "start_form", "text": "Start hat falsche Form"})
        );
        assert_eq!(a.stand.borrow().sitzungen.len(), vorher, "keine Sitzung");
    }

    /// R-L6 point 1: without `entscheidung` nothing is released; with it the request leaves the list and enters the history.
    #[test]
    fn freigabe_nur_mit_entscheidung() {
        let (mut a, griff) = Attrappe::neu(Form::Ziel);
        a.abholen();
        a.senden(&json!({"art": "Freigabe", "anfragen": ["a-1"]}));
        a.senden(&json!({"art": "Freigabe", "anfragen": ["a-1"], "entscheidung": null}));
        a.senden(&json!({"art": "Freigabe", "anfragen": ["a-1"], "entscheidung": "vielleicht"}));
        assert_eq!(
            ablehnungen(&mut a),
            [
                r#"{"grund":"entscheidung_fehlt"}"#,
                r#"{"grund":"entscheidung_fehlt"}"#,
                r#"{"grund":"ereignis_ungueltig"}"#
            ]
        );
        assert_eq!(griff.borrow().anfragen.len(), 2);
        let verlauf = griff.borrow().verlauf.len();
        a.senden(&json!({"art": "Freigabe", "anfragen": ["a-1"], "entscheidung": "erteilen"}));
        a.senden(
            &json!({"art": "Freigabe", "anfragen": ["a-2"], "entscheidung": "ablehnen", "begruendung": "nein"}),
        );
        assert_eq!(ablehnungen(&mut a), Vec::<String>::new());
        let s = griff.borrow();
        assert_eq!(s.anfragen.len(), 0);
        assert_eq!(s.verlauf.len(), verlauf + 2);
        assert_eq!(s.verlauf[1]["erteilt"], json!(true));
        assert_eq!(s.verlauf[0]["erteilt"], json!(false));
        assert_eq!(s.verlauf[0]["begruendung"], json!("nein"));
    }

    /// The form of the view core reaches the mock-up: the sender of the inspector and `ansicht::ziel::freigabe` agree.
    #[test]
    fn form_der_ansicht() {
        let (mut a, griff) = Attrappe::neu(Form::Ziel);
        a.abholen();
        a.senden(&ansicht::ziel::freigabe("a-2", true, ""));
        assert_eq!(ablehnungen(&mut a), Vec::<String>::new());
        assert_eq!(griff.borrow().anfragen.len(), 1);
        a.senden(&json!({"art": "Freigabe", "anfragen": ["a-1"], "entscheidung": "erteilen"}));
        assert_eq!(griff.borrow().anfragen.len(), 0);
    }

    /// The last list of sessions and the refusals among the frames waiting now.
    fn liste_und_ablehnungen(a: &mut Attrappe) -> (Option<Vec<Value>>, Vec<String>) {
        let mut liste = None;
        let mut nein = Vec::new();
        for r in a.abholen() {
            if r.art == ABLEHNUNG {
                nein.push(String::from_utf8_lossy(&r.nutz).into_owned());
            } else if r.art == NACHRICHT {
                let n: Value = serde_json::from_slice(&r.nutz).expect("json");
                if n["art"] == "Sitzungsliste" {
                    liste = Some(n["sitzungen"].as_array().expect("sitzungen").clone());
                }
            }
        }
        (liste, nein)
    }

    /// State, code and waiting messages of the entry `id` in a list of sessions.
    fn felder(liste: &[Value], id: &str) -> (Value, Option<Value>, Option<Value>) {
        let x = liste.iter().find(|x| x["id"] == id).expect(id);
        (
            x["zustand"].clone(),
            x.get("code").cloned(),
            x.get("eingang").cloned(),
        )
    }

    /// E10 and E11 in the target form as in the contract `dienst` (DI-R2, DI-R5, DI-R6, DI-R8): the fields of a resting
    /// session in the list, the refusals of a second rest and of an ended session, the fold of `Fortsetzen` that only a
    /// resting session takes, and the end of a paused session.
    #[test]
    fn the_mock_up_lets_sessions_rest_as_the_service_does() {
        let (mut a, griff) = Attrappe::neu(Form::Ziel);
        a.abholen();
        a.ruhende_zeigen();
        let (liste, nein) = liste_und_ablehnungen(&mut a);
        assert_eq!(nein, Vec::<String>::new());
        let liste = liste.expect("Sitzungsliste");
        assert_eq!(felder(&liste, "s-1"), (json!("laeuft"), None, None));
        assert_eq!(
            felder(&liste, "s-4"),
            (json!("beendet"), Some(json!(137)), None)
        );
        assert_eq!(
            felder(&liste, "s-5"),
            (json!("pausiert"), None, Some(json!(2)))
        );
        assert_eq!(felder(&liste, "s-6"), (json!("aus"), None, None));

        for (art, id, grund) in [
            ("Pausieren", "s-5", "schon_pausiert"),
            ("Abschalten", "s-6", "schon_aus"),
            ("Pausieren", "s-6", "sitzung_aus"),
            ("Wecken", "s-6", "sitzung_aus"),
            ("Pausieren", "s-3", "sitzung_beendet"),
            ("Abschalten", "s-3", "sitzung_beendet"),
            ("Pausieren", "s-9", "sitzung_unbekannt"),
        ] {
            a.senden(&json!({"art": art, "sitzung": id}));
            assert_eq!(
                liste_und_ablehnungen(&mut a),
                (None, vec![format!(r#"{{"grund":"{grund}"}}"#)]),
                "{art} {id}"
            );
        }

        // an ended session keeps its id when it goes on; a switched off one folds into a successor
        a.senden(&json!({"art": "Fortsetzen", "sitzung": "s-3"}));
        let (liste, nein) = liste_und_ablehnungen(&mut a);
        assert_eq!(nein, Vec::<String>::new());
        let liste = liste.expect("Sitzungsliste");
        assert_eq!(felder(&liste, "s-3").0, json!("laeuft"));
        a.senden(&json!({"art": "Fortsetzen", "sitzung": "s-6"}));
        let (liste, nein) = liste_und_ablehnungen(&mut a);
        assert_eq!(nein, Vec::<String>::new());
        let liste = liste.expect("Sitzungsliste");
        assert!(liste.iter().all(|x| x["id"] != "s-6"), "{liste:?}");
        let neu = liste
            .iter()
            .find(|x| x["fortsetzung_von"] == "s-6")
            .expect("Nachfolger");
        assert_eq!(neu["zustand"], "laeuft");

        a.senden(&json!({"art": "Beenden", "sitzung": "s-5"}));
        let (liste, nein) = liste_und_ablehnungen(&mut a);
        assert_eq!(nein, Vec::<String>::new());
        let liste = liste.expect("Sitzungsliste");
        assert_eq!(
            felder(&liste, "s-5"),
            (json!("beendet"), Some(json!(0)), None)
        );

        // a paused session wakes into a successor, and only its own workers follow it
        a.senden(&json!({"art": "Pausieren", "sitzung": "s-2"}));
        let (liste, nein) = liste_und_ablehnungen(&mut a);
        assert_eq!(nein, Vec::<String>::new());
        assert_eq!(
            felder(&liste.expect("Sitzungsliste"), "s-2"),
            (json!("pausiert"), None, None)
        );
        a.senden(&json!({"art": "Wecken", "sitzung": "s-2"}));
        let (liste, nein) = liste_und_ablehnungen(&mut a);
        assert_eq!(nein, Vec::<String>::new());
        let liste = liste.expect("Sitzungsliste");
        let neu = liste
            .iter()
            .find(|x| x["fortsetzung_von"] == "s-2")
            .expect("Nachfolger");
        assert_eq!(neu["zustand"], "laeuft");
        let neu = neu["id"].as_str().expect("id");
        let s = griff.borrow();
        let sitzung_von = |w: &str| {
            s.arbeiter
                .iter()
                .find(|x| x.id == w)
                .map(|x| x.sitzung.clone())
        };
        assert_eq!(sitzung_von("w-9").as_deref(), Some(neu));
        assert_eq!(sitzung_von("w-1").as_deref(), Some("s-1"));
    }

    /// In the base form the mock-up knows no rest: today's contract has none of its events.
    #[test]
    fn heute_ohne_ruhe() {
        let (mut a, _griff) = Attrappe::neu(Form::Heute);
        a.abholen();
        for art in ["Pausieren", "Abschalten", "Wecken", "Fortsetzen"] {
            a.senden(&json!({"art": art, "sitzung": "s-1"}));
            assert_eq!(
                ablehnungen(&mut a),
                [r#"{"grund":"art_nicht_erlaubt"}"#],
                "{art}"
            );
        }
    }

    /// In the base form the mock-up decides nothing.
    #[test]
    fn heute_ohne_freigabe() {
        let (mut a, griff) = Attrappe::neu(Form::Heute);
        let vorher = griff.borrow().anfragen.len();
        a.senden(&json!({"art": "Freigabe", "anfragen": ["a-1"], "entscheidung": "erteilen"}));
        assert_eq!(griff.borrow().anfragen.len(), vorher);
    }
}
