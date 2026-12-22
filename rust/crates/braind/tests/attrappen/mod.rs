//! Stand-ins of the parts b and c for the runner of the contract cases (contract `braind`, section 15). One world with the
//! data of a case answers as the four traits `Rechte`, `Schreibweg`, `Suche` and `Chat`. The rule R goes through the real
//! `datentor`; everything else is a small copy of the reference of `rust/spec/braind/bau-faelle.py`. When the real parts
//! exist, `rahmen_bauen` takes them in place of [`Attrappe`].
#![allow(
    clippy::many_single_char_names,
    clippy::too_many_lines,
    reason = "test helpers favour short, explicit code"
)]
#![allow(dead_code, clippy::missing_panics_doc)]

use std::sync::{Arc, Mutex};
use std::time::Instant;

use braind::Sperre;
use braind::typen::{Feldwert, Verweis};
use braind::typen::{Geheim, Schreibart, Treffer, Werkzeug};
use braind::weg::protokoll::{Speicher, Sperrzeile, Zeilenschreiber};
use braind::weg::{Rahmen, formen::schluessel_ok};
use braind::{
    Betrieb, Chat, ChatAnfrage, ChatBilanz, ChatEnde, ChatRoute, Dienst, Einheit, Ereignis,
    Fehlercode, Frage, Freigabestand, Gruppe, Hinweis, Hochgeladen, Hochladen, Konfig, Lage, Notiz,
    PersonSicht, Rechte, Rolle, SchreibAnfrage, Schreibergebnis, Schreibweg, Sitzungsdaten,
    Stufenstand, SuchAntwort, Suche, Urteil, Weise,
};
use datentor::person::{Leseeintrag, Person, PersonEbene, Personen, darf_person, lesen_person};
use datentor::{Art, Kunde as DKunde, Route as DRoute, Vorgabe};
use serde_json::{Map, Value};

/// The origin of the surface in the tests.
pub const URSPRUNG: &str = "https://brain.example.test";

/// The kinds of file of section 6.4 with the first bytes in hex.
const DATEIARTEN: &[(&str, &[&str])] = &[
    ("png", &["89504e470d0a1a0a"]),
    ("jpg", &["ffd8ff"]),
    ("jpeg", &["ffd8ff"]),
    ("gif", &["474946383761", "474946383961"]),
    ("webp", &["52494646"]),
    ("pdf", &["255044462d"]),
    ("mp3", &["494433", "fffb"]),
    ("m4a", &["0000"]),
    ("wav", &["52494646"]),
    ("mp4", &["0000"]),
    ("mov", &["0000"]),
    ("docx", &["504b0304"]),
    ("xlsx", &["504b0304"]),
    ("pptx", &["504b0304"]),
];

/// One note of the world.
#[derive(Clone, Debug)]
pub struct N {
    pub raum: String,
    pub pfad: String,
    pub titel: String,
    pub text: String,
    pub fm: Map<String, Value>,
    pub status: Option<String>,
    pub nach: Vec<(String, String)>,
    /// The whole note as it stands in the case; its fields and its text come from the real reader.
    pub roh: Option<String>,
    /// Whether the note opens a front matter that cannot be read: it is in no corpus and blocks on every way.
    pub unlesbar: bool,
}

impl N {
    /// Takes the fields and the text from the raw note `roh` with the reader of the service.
    fn mit_roh(mut self, roh: Option<&str>) -> Self {
        let Some(roh) = roh else {
            return self;
        };
        let wert = |f: Feldwert| match f {
            Feldwert::Fehlt => Value::Null,
            Feldwert::Text(t) => Value::String(t),
            Feldwert::KeinText => Value::from(0),
        };
        let gelesen = braind::rechte::lesen_notiz(roh.as_bytes());
        self.unlesbar = gelesen.is_none();
        let (klasse, kunde, text) = gelesen.map_or(
            (Feldwert::KeinText, Feldwert::KeinText, String::new()),
            |g| (g.klasse, g.kunde, g.inhalt),
        );
        self.fm.insert("datenklasse".to_string(), wert(klasse));
        self.fm.insert("kunde".to_string(), wert(kunde));
        self.text = text;
        self.roh = Some(roh.to_string());
        self
    }
}

/// An open proposal of the chat.
#[derive(Clone, Debug)]
pub struct Vs {
    pub kennung: String,
    pub person: String,
    pub raum: String,
    pub pfad: String,
    pub klasse: String,
    pub kunde: Option<String>,
    pub grund: Option<String>,
    pub vorher: String,
    pub offen: bool,
}

/// The world of a case.
#[derive(Debug)]
pub struct Welt {
    pub klassen: Vec<String>,
    pub vorgabestufe: String,
    pub routen: Vec<(String, bool, Option<String>)>,
    pub kunden: Vec<(String, Vec<String>)>,
    pub raeume: Vec<(String, Option<String>, Map<String, Value>)>,
    pub notizen: Vec<N>,
    pub registry: Vec<(String, String)>,
    pub plan: Option<Value>,
    pub zweite_person: bool,
    pub stumm: bool,
    pub vorschlaege: Vec<Vs>,
    pub modellaufrufe: u32,
    pub kontext: Vec<String>,
    pub freigaben: u32,
    pub unterhaltungen: u128,
}

fn text(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or_default().to_string()
}

fn feldwert(v: Option<&Value>) -> Feldwert {
    match v {
        None | Some(Value::Null) => Feldwert::Fehlt,
        Some(Value::String(s)) => Feldwert::Text(s.clone()),
        Some(_) => Feldwert::KeinText,
    }
}

impl Welt {
    /// Reads the part `lage` of a case.
    pub fn aus(lage: &Value) -> Self {
        let v = &lage["vorgabe"];
        let strs = |a: &Value| -> Vec<String> {
            a.as_array()
                .map(|l| {
                    l.iter()
                        .map(|x| x.as_str().unwrap_or_default().to_string())
                        .collect()
                })
                .unwrap_or_default()
        };
        Self {
            klassen: strs(&v["klassen"]),
            vorgabestufe: text(v, "vorgabestufe"),
            routen: v["routen"]
                .as_array()
                .map(|l| {
                    l.iter()
                        .map(|r| {
                            (
                                text(r, "schluessel"),
                                r["art"] == "cloud",
                                r["klasse"].as_str().map(str::to_string),
                            )
                        })
                        .collect()
                })
                .unwrap_or_default(),
            kunden: v["kunden"]
                .as_array()
                .map(|l| {
                    l.iter()
                        .map(|k| (text(k, "schluessel"), strs(&k["erlaubt"])))
                        .collect()
                })
                .unwrap_or_default(),
            raeume: lage["raeume"]
                .as_array()
                .map(|l| {
                    l.iter()
                        .map(|r| {
                            (
                                text(r, "raum"),
                                r["ortsklasse"].as_str().map(str::to_string),
                                r["zugriff"].as_object().cloned().unwrap_or_default(),
                            )
                        })
                        .collect()
                })
                .unwrap_or_default(),
            notizen: lage["notizen"]
                .as_array()
                .map(|l| {
                    l.iter()
                        .map(|n| N {
                            raum: text(n, "raum"),
                            pfad: text(n, "pfad"),
                            titel: text(n, "titel"),
                            text: text(n, "text"),
                            fm: n["frontmatter"].as_object().cloned().unwrap_or_default(),
                            status: n["status"].as_str().map(str::to_string),
                            nach: n["abgeloest_durch"]
                                .as_array()
                                .map(|a| {
                                    a.iter()
                                        .map(|x| (text(x, "raum"), text(x, "pfad")))
                                        .collect()
                                })
                                .unwrap_or_default(),
                            roh: None,
                            unlesbar: false,
                        })
                        .zip(l)
                        .map(|(n, w)| n.mit_roh(w["roh"].as_str()))
                        .collect()
                })
                .unwrap_or_default(),
            registry: lage["registry"]
                .as_array()
                .map(|l| {
                    l.iter()
                        .map(|r| (text(r, "route"), text(r, "modell")))
                        .collect()
                })
                .unwrap_or_default(),
            plan: lage["modell"]["vorschlag"]
                .as_object()
                .map(|o| Value::Object(o.clone())),
            zweite_person: lage["stelle"]["senken_zweite_person"] == true,
            stumm: lage["forgejo"] != "erreichbar",
            vorschlaege: Vec::new(),
            modellaufrufe: 0,
            kontext: Vec::new(),
            freigaben: 0,
            unterhaltungen: 0,
        }
    }

    fn hoechste(&self) -> &str {
        self.klassen.last().map_or("", String::as_str)
    }

    fn rang(&self, k: &str) -> Option<usize> {
        self.klassen.iter().position(|c| c == k)
    }

    /// The role of a person in a room, from `permissions` as Forgejo would send it.
    pub fn rolle(&self, kennung: &str, raum: &str) -> Option<Rolle> {
        let r = self.raeume.iter().find(|r| r.0 == raum)?;
        let repo = r.2.get(kennung)?;
        braind::rechte::rolle_aus(repo.get("permissions"))
    }

    fn finde(&self, raum: &str, pfad: &str) -> Option<usize> {
        self.notizen
            .iter()
            .position(|n| n.raum == raum && n.pfad == pfad)
    }

    /// The raw bytes of a note as the runner writes them (contract, section 15).
    pub fn roh(n: &N) -> Vec<u8> {
        if let Some(roh) = &n.roh {
            return roh.clone().into_bytes();
        }
        let mut z = vec!["---".to_string()];
        for (k, v) in &n.fm {
            z.push(format!(
                "{k}: {}",
                serde_json::to_string(v).unwrap_or_default()
            ));
        }
        if let Some(st) = &n.status {
            z.push(format!(
                "status: {}",
                serde_json::to_string(st).unwrap_or_default()
            ));
        }
        if !n.nach.is_empty() {
            let liste: Vec<String> = n
                .nach
                .iter()
                .map(|(r, p)| {
                    format!(
                        "{{\"raum\": {}, \"pfad\": {}}}",
                        serde_json::to_string(r).unwrap_or_default(),
                        serde_json::to_string(p).unwrap_or_default()
                    )
                })
                .collect();
            z.push(format!("abgeloest_durch: [{}]", liste.join(", ")));
        }
        z.push("---".to_string());
        format!("{}\n{}", z.join("\n"), n.text).into_bytes()
    }

    pub fn sha(n: &N) -> String {
        formate::kette::sha256_hex(&Self::roh(n))
    }

    fn einheit(n: &N) -> Einheit {
        Einheit {
            raum: n.raum.clone(),
            pfad: n.pfad.clone(),
            klasse: feldwert(n.fm.get("datenklasse")),
            kunde: feldwert(n.fm.get("kunde")),
        }
    }

    /// The class shown to a person, or `None` when the unit is blocked on every way.
    fn klasse_gezeigt(&self, n: &N) -> Option<String> {
        match n.fm.get("datenklasse") {
            None | Some(Value::Null) => Some(self.vorgabestufe.clone()),
            Some(Value::String(s)) if self.rang(s).is_some() => Some(s.clone()),
            _ => None,
        }
    }

    fn kunde_text(n: &N) -> Option<String> {
        n.fm.get("kunde")
            .and_then(Value::as_str)
            .map(str::to_string)
    }

    /// The group of blocked outputs for `ausgabe.gesperrt`, in the order of the first occurrence.
    fn sperren(&self, indizes: &[usize]) -> Vec<Sperre> {
        let mut aus: Vec<Sperre> = Vec::new();
        for &i in indizes {
            let n = &self.notizen[i];
            let kunde = Self::kunde_text(n);
            let (grund, klasse) = match self.klasse_gezeigt(n) {
                None => ("einheit-ohne-klasse".to_string(), None),
                Some(k) => ("klasse-ueber-person".to_string(), Some(k)),
            };
            match aus
                .iter_mut()
                .find(|x| x.grund == grund && x.klasse == klasse && x.kunde == kunde)
            {
                Some(x) => x.anzahl += 1,
                None => aus.push(Sperre {
                    anzahl: 1,
                    grund,
                    klasse,
                    kunde,
                }),
            }
        }
        aus
    }

    /// The rule R for one unit (contract, section 4.1).
    pub fn urteil(&self, lage: &Lage, person: &PersonSicht, e: &Einheit, weise: &Weise) -> Urteil {
        if self.rolle(&person.kennung, &e.raum).is_none() {
            return Urteil::Unsichtbar;
        }
        if let (
            Weise::Chat {
                kunde: chat_kunde, ..
            },
            Feldwert::Text(k),
        ) = (weise, &e.kunde)
            && chat_kunde.as_deref() != Some(k.as_str())
        {
            return Urteil::Unsichtbar;
        }
        let kunde: Option<&str> = match &e.kunde {
            Feldwert::Fehlt => None,
            Feldwert::Text(k) if schluessel_ok(k) => Some(k.as_str()),
            _ => return Urteil::Gesperrt,
        };
        // reading in gives a unit without a class the vorgabestufe; the gate blocks a unit without a class
        let klasse: Option<&str> = match &e.klasse {
            Feldwert::Fehlt => Some(self.vorgabestufe.as_str()),
            Feldwert::Text(s) => Some(s.as_str()),
            Feldwert::KeinText => Some(""),
        };
        let gruppen: Vec<&str> = person.gruppen.iter().map(String::as_str).collect();
        let p = Person {
            nutzer: Some(person.pseudonym.as_str()),
            gruppen: &gruppen,
        };
        let d = datentor::Einheit { klasse };
        let frei = match weise {
            Weise::Lesen => lesen_person(&lage.vorgabe, &lage.personen, &d, kunde, &p).darf(),
            Weise::Chat { route, .. } => {
                let tor = darf_person(
                    &lage.vorgabe,
                    &lage.personen,
                    &d,
                    Some(route.as_str()),
                    kunde,
                    &p,
                )
                .darf();
                let cloud = self.routen.iter().any(|r| &r.0 == route && r.1);
                let boden = cloud && (kunde.is_some() || klasse == Some(self.hoechste()));
                tor && !boden
            }
        };
        if frei { Urteil::Frei } else { Urteil::Gesperrt }
    }

    /// The units of a search: the indexes of the hits and of the blocked units among the first `k`.
    fn suche_intern(
        &self,
        lage: &Lage,
        person: &PersonSicht,
        frage: &Frage,
        weise: &Weise,
    ) -> (Vec<usize>, Vec<usize>) {
        let q = frage.q.to_lowercase();
        let k = usize::try_from(frage.k).unwrap_or(usize::MAX);
        let mut liste = Vec::new();
        for (i, n) in self.notizen.iter().enumerate() {
            if n.unlesbar {
                continue;
            }
            if !format!("{} {}", n.titel, n.text)
                .to_lowercase()
                .contains(&q)
            {
                continue;
            }
            if !frage.raeume.is_empty() && !frage.raeume.contains(&n.raum) {
                continue;
            }
            let u = self.urteil(lage, person, &Self::einheit(n), weise);
            if u == Urteil::Unsichtbar {
                continue;
            }
            liste.push((i, u == Urteil::Frei));
        }
        let treffer: Vec<usize> = liste
            .iter()
            .filter(|(_, f)| *f)
            .map(|(i, _)| *i)
            .take(k)
            .collect();
        let gesperrt: Vec<usize> = liste
            .iter()
            .take(k)
            .filter(|(_, f)| !*f)
            .map(|(i, _)| *i)
            .collect();
        (treffer, gesperrt)
    }

    fn nachfolger(&self, lage: &Lage, person: &PersonSicht, n: &N) -> Vec<Verweis> {
        n.nach
            .iter()
            .filter(|(r, p)| {
                self.finde(r, p).is_some_and(|i| {
                    let z = &self.notizen[i];
                    self.urteil(lage, person, &Self::einheit(z), &Weise::Lesen) == Urteil::Frei
                })
            })
            .map(|(r, p)| Verweis {
                raum: r.clone(),
                pfad: p.clone(),
            })
            .collect()
    }

    fn auto_klasse(&self, raum: &str) -> String {
        self.raeume
            .iter()
            .find(|r| r.0 == raum)
            .and_then(|r| r.1.clone())
            .unwrap_or_else(|| self.vorgabestufe.clone())
    }

    /// `klasse.setzen` of the reference (contract, section 7).
    #[allow(clippy::too_many_arguments)]
    fn setzen(
        &mut self,
        kennung: &str,
        i: usize,
        klasse: &str,
        kunde: Option<&str>,
        grund: Option<&str>,
        vorher: &str,
    ) -> Result<Schreibergebnis, Fehlercode> {
        let raum = self.notizen[i].raum.clone();
        match self.rolle(kennung, &raum) {
            None => return Err(Fehlercode::NichtGefunden),
            Some(Rolle::Lesen) => return Err(Fehlercode::SchreibrechtFehlt),
            Some(_) => {}
        }
        if vorher != Self::sha(&self.notizen[i]) {
            return Err(Fehlercode::StandVeraltet);
        }
        if self.rang(klasse).is_none()
            || kunde.is_some_and(|k| !self.kunden.iter().any(|x| x.0 == k))
        {
            return Err(Fehlercode::TorKlasseUnbekannt);
        }
        // the own class of the note; the customer does not lift it, and dropping the customer lowers (contract schreibtor,
        // section 2a, addendum of 18.12.2026)
        let alt = self.klasse_gezeigt(&self.notizen[i]);
        let kunde_weg = Self::kunde_text(&self.notizen[i]).is_some() && kunde.is_none();
        let senkt = match (alt.as_deref().and_then(|a| self.rang(a)), self.rang(klasse)) {
            (Some(a), Some(n)) => n < a || kunde_weg,
            _ => false,
        };
        if senkt && grund.is_none() {
            return Err(Fehlercode::TorGrundFehlt);
        }
        if senkt && self.zweite_person {
            self.freigaben += 1;
            return Ok(Schreibergebnis::Offen {
                kennung: format!("mcp-{}", self.freigaben),
            });
        }
        let n = &mut self.notizen[i];
        n.roh = None;
        n.fm.insert("datenklasse".to_string(), Value::String(klasse.to_string()));
        match kunde {
            None => {
                n.fm.remove("kunde");
            }
            Some(k) => {
                n.fm.insert("kunde".to_string(), Value::String(k.to_string()));
            }
        }
        Ok(Schreibergebnis::Geschrieben {
            raum,
            pfad: n.pfad.clone(),
            klasse: klasse.to_string(),
            kunde: kunde.map(str::to_string),
            sha256: Self::sha(n),
        })
    }
}

/// The world as the four parts.
#[derive(Clone)]
pub struct Attrappe(pub Arc<Mutex<Welt>>);

impl Attrappe {
    fn welt(&self) -> std::sync::MutexGuard<'_, Welt> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl Rechte for Attrappe {
    fn anmelden(&self, _l: &Lage, _c: &str, _v: &str) -> Result<Sitzungsdaten, Fehlercode> {
        Err(Fehlercode::Intern)
    }

    fn leseklasse(&self, lage: &Lage, person: &PersonSicht) -> Option<String> {
        let gruppen: Vec<&str> = person.gruppen.iter().map(String::as_str).collect();
        lage.personen
            .leseklasse(&Person {
                nutzer: Some(person.pseudonym.as_str()),
                gruppen: &gruppen,
            })
            .map(str::to_string)
    }

    fn raeume(&self, s: &Sitzungsdaten) -> Result<Vec<(String, Rolle)>, Fehlercode> {
        let w = self.welt();
        if w.stumm {
            return Err(Fehlercode::ForgejoStumm);
        }
        let mut l: Vec<(String, Rolle)> = w
            .raeume
            .iter()
            .filter_map(|r| w.rolle(&s.person.kennung, &r.0).map(|x| (r.0.clone(), x)))
            .collect();
        l.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(l)
    }

    fn rolle(&self, s: &Sitzungsdaten, raum: &str) -> Result<Option<Rolle>, Fehlercode> {
        let w = self.welt();
        if w.stumm {
            return Err(Fehlercode::ForgejoStumm);
        }
        Ok(w.rolle(&s.person.kennung, raum))
    }

    fn pruefe(
        &self,
        lage: &Lage,
        s: &Sitzungsdaten,
        e: &Einheit,
        weise: &Weise,
    ) -> Result<Urteil, Fehlercode> {
        let w = self.welt();
        if w.stumm {
            return Err(Fehlercode::ForgejoStumm);
        }
        Ok(w.urteil(lage, &s.person, e, weise))
    }

    fn sperrgrund(
        &self,
        lage: &Lage,
        s: &Sitzungsdaten,
        e: &Einheit,
        weise: &Weise,
    ) -> Result<Option<String>, Fehlercode> {
        let w = self.welt();
        if w.stumm {
            return Err(Fehlercode::ForgejoStumm);
        }
        Ok(match w.urteil(lage, &s.person, e, weise) {
            Urteil::Frei => None,
            _ => Some(match &e.klasse {
                Feldwert::KeinText => "einheit-ohne-klasse".to_string(),
                _ => "klasse-ueber-person".to_string(),
            }),
        })
    }

    fn datei(
        &self,
        _lage: &Lage,
        s: &Sitzungsdaten,
        raum: &str,
        pfad: &str,
    ) -> Result<Vec<u8>, Fehlercode> {
        let w = self.welt();
        if w.stumm {
            return Err(Fehlercode::ForgejoStumm);
        }
        w.rolle(&s.person.kennung, raum)
            .ok_or(Fehlercode::NichtGefunden)?;
        let i = w.finde(raum, pfad).ok_or(Fehlercode::NichtGefunden)?;
        Ok(Welt::roh(&w.notizen[i]))
    }

    fn notiz(&self, s: &Sitzungsdaten, raum: &str, pfad: &str) -> Result<Notiz, Fehlercode> {
        let w = self.welt();
        if w.stumm {
            return Err(Fehlercode::ForgejoStumm);
        }
        let i = w.finde(raum, pfad).ok_or(Fehlercode::NichtGefunden)?;
        if w.rolle(&s.person.kennung, raum).is_none() {
            return Err(Fehlercode::NichtGefunden);
        }
        let n = &w.notizen[i];
        Ok(Notiz {
            einheit: Welt::einheit(n),
            roh: Welt::roh(n),
            inhalt: n.text.clone(),
            status: n.status.clone().unwrap_or_else(|| "aktiv".to_string()),
            abgeloest_durch: n
                .nach
                .iter()
                .map(|(r, p)| Verweis {
                    raum: r.clone(),
                    pfad: p.clone(),
                })
                .collect(),
        })
    }

    fn raum_vergessen(&self, _raum: &str) {}
}

fn endung(pfad: &str) -> String {
    let name = pfad.rsplit('/').next().unwrap_or_default();
    name.rsplit_once('.')
        .map_or(String::new(), |(_, e)| e.to_ascii_lowercase())
}

fn hex_bytes(h: &str) -> Vec<u8> {
    (0..h.len() / 2)
        .filter_map(|i| u8::from_str_radix(h.get(2 * i..2 * i + 2)?, 16).ok())
        .collect()
}

impl Schreibweg for Attrappe {
    fn schreiben(
        &self,
        _lage: &Lage,
        s: &Sitzungsdaten,
        a: &SchreibAnfrage,
    ) -> Result<Schreibergebnis, Fehlercode> {
        let mut w = self.welt();
        if w.stumm {
            return Err(Fehlercode::ForgejoStumm);
        }
        let kennung = s.person.kennung.clone();
        match a.art {
            Schreibart::Anlegen => {
                match w.rolle(&kennung, &a.raum) {
                    None => return Err(Fehlercode::NichtGefunden),
                    Some(Rolle::Lesen) => return Err(Fehlercode::SchreibrechtFehlt),
                    Some(_) => {}
                }
                if w.finde(&a.raum, &a.pfad).is_some() {
                    return Err(Fehlercode::ZielVorhanden);
                }
                let klasse = match &a.klasse {
                    None => w.auto_klasse(&a.raum),
                    Some(k) if w.rang(k).is_some() => k.clone(),
                    Some(_) => return Err(Fehlercode::TorKlasseUnbekannt),
                };
                let kunde = a.kunde.schluessel().map(str::to_owned);
                if kunde
                    .as_ref()
                    .is_some_and(|k| !w.kunden.iter().any(|x| &x.0 == k))
                {
                    return Err(Fehlercode::TorKlasseUnbekannt);
                }
                let mut fm = Map::new();
                fm.insert("datenklasse".to_string(), Value::String(klasse.clone()));
                if let Some(k) = &kunde {
                    fm.insert("kunde".to_string(), Value::String(k.clone()));
                }
                let name = a.pfad.rsplit('/').next().unwrap_or_default();
                let n = N {
                    raum: a.raum.clone(),
                    pfad: a.pfad.clone(),
                    titel: name.strip_suffix(".md").unwrap_or(name).to_string(),
                    text: a.inhalt.clone().unwrap_or_default(),
                    fm,
                    status: None,
                    nach: Vec::new(),
                    roh: None,
                    unlesbar: false,
                };
                let sha256 = Welt::sha(&n);
                w.notizen.push(n);
                Ok(Schreibergebnis::Geschrieben {
                    raum: a.raum.clone(),
                    pfad: a.pfad.clone(),
                    klasse,
                    kunde,
                    sha256,
                })
            }
            Schreibart::Aendern => {
                match w.rolle(&kennung, &a.raum) {
                    None => return Err(Fehlercode::NichtGefunden),
                    Some(Rolle::Lesen) => return Err(Fehlercode::SchreibrechtFehlt),
                    Some(_) => {}
                }
                let i = w.finde(&a.raum, &a.pfad).ok_or(Fehlercode::NichtGefunden)?;
                if a.vorher_sha256.as_deref() != Some(Welt::sha(&w.notizen[i]).as_str()) {
                    return Err(Fehlercode::StandVeraltet);
                }
                w.notizen[i].text = a.inhalt.clone().unwrap_or_default();
                let n = &w.notizen[i];
                Ok(Schreibergebnis::Geschrieben {
                    raum: n.raum.clone(),
                    pfad: n.pfad.clone(),
                    klasse: w.klasse_gezeigt(n).unwrap_or_default(),
                    kunde: Welt::kunde_text(n),
                    sha256: Welt::sha(n),
                })
            }
            Schreibart::Umklassieren => {
                let i = w.finde(&a.raum, &a.pfad).ok_or(Fehlercode::NichtGefunden)?;
                let klasse = a.klasse.clone().unwrap_or_default();
                let kunde = a.kunde.schluessel().map(str::to_owned);
                let vorher = a.vorher_sha256.clone().unwrap_or_default();
                w.setzen(
                    &kennung,
                    i,
                    &klasse,
                    kunde.as_deref(),
                    a.grund.as_deref(),
                    &vorher,
                )
            }
        }
    }

    fn vorpruefen(
        &self,
        _lage: &Lage,
        _s: &Sitzungsdaten,
        _a: &SchreibAnfrage,
    ) -> Result<(), Fehlercode> {
        // The contract cases check the confirmed write; the gate of a proposal is the one of `schreiben`.
        Ok(())
    }

    fn hochladen(
        &self,
        _lage: &Lage,
        s: &Sitzungsdaten,
        a: &Hochladen,
        koerper: &[u8],
    ) -> Result<Hochgeladen, Fehlercode> {
        let mut w = self.welt();
        if w.stumm {
            return Err(Fehlercode::ForgejoStumm);
        }
        match w.rolle(&s.person.kennung, &a.raum) {
            None => return Err(Fehlercode::NichtGefunden),
            Some(Rolle::Lesen) => return Err(Fehlercode::SchreibrechtFehlt),
            Some(_) => {}
        }
        let arten = DATEIARTEN
            .iter()
            .find(|(e, _)| *e == endung(&a.pfad))
            .ok_or(Fehlercode::Dateiart)?;
        if !braind::weg::formen::pfad_ok(&a.pfad)
            || !arten.1.iter().any(|h| koerper.starts_with(&hex_bytes(h)))
        {
            return Err(Fehlercode::Dateiart);
        }
        let klasse = if a.klasse == "auto" {
            w.auto_klasse(&a.raum)
        } else if w.rang(&a.klasse).is_some() {
            a.klasse.clone()
        } else {
            return Err(Fehlercode::TorKlasseUnbekannt);
        };
        if a.kunde
            .as_ref()
            .is_some_and(|k| !w.kunden.iter().any(|x| &x.0 == k))
        {
            return Err(Fehlercode::TorKlasseUnbekannt);
        }
        let mut fm = Map::new();
        fm.insert("datenklasse".to_string(), Value::String(klasse.clone()));
        if let Some(k) = &a.kunde {
            fm.insert("kunde".to_string(), Value::String(k.clone()));
        }
        let begleit = format!("{}.md", a.pfad);
        w.notizen.push(N {
            raum: a.raum.clone(),
            pfad: begleit.clone(),
            titel: a.pfad.rsplit('/').next().unwrap_or_default().to_string(),
            text: String::new(),
            fm,
            status: None,
            nach: Vec::new(),
            roh: None,
            unlesbar: false,
        });
        Ok(Hochgeladen {
            raum: a.raum.clone(),
            pfad: a.pfad.clone(),
            begleitnotiz: begleit,
            klasse,
            kunde: a.kunde.clone(),
        })
    }

    fn freigabe_stand(&self, _s: &Sitzungsdaten, _k: &str) -> Result<Freigabestand, Fehlercode> {
        Err(Fehlercode::NichtGefunden)
    }

    fn freigabe_einloesen(
        &self,
        _l: &Lage,
        _s: &Sitzungsdaten,
        _k: &str,
    ) -> Result<Schreibergebnis, Fehlercode> {
        Err(Fehlercode::NichtGefunden)
    }
}

impl Suche for Attrappe {
    fn suchen(
        &self,
        lage: &Lage,
        s: &Sitzungsdaten,
        frage: &Frage,
        weise: &Weise,
    ) -> Result<SuchAntwort, Fehlercode> {
        let w = self.welt();
        if w.stumm {
            return Err(Fehlercode::ForgejoStumm);
        }
        let (treffer, gesperrt) = w.suche_intern(lage, &s.person, frage, weise);
        let t = treffer
            .iter()
            .filter_map(|&i| {
                let n = &w.notizen[i];
                Some(Treffer {
                    raum: n.raum.clone(),
                    pfad: n.pfad.clone(),
                    titel: n.titel.clone(),
                    auszug: n.text.chars().take(120).collect(),
                    klasse: w.klasse_gezeigt(n)?,
                    kunde: Welt::kunde_text(n),
                    status: n.status.clone().unwrap_or_else(|| "aktiv".to_string()),
                    abgeloest_durch: w.nachfolger(lage, &s.person, n),
                })
            })
            .collect();
        let mit_kunde = gesperrt
            .iter()
            .filter(|&&i| w.notizen[i].fm.get("kunde").is_some_and(|k| !k.is_null()))
            .count();
        Ok(SuchAntwort {
            treffer: t,
            gesperrt: u32::try_from(gesperrt.len()).unwrap_or(u32::MAX),
            gesperrt_kunde: u32::try_from(mit_kunde).unwrap_or(u32::MAX),
            rueckfall: false,
            sperren: w.sperren(&gesperrt),
            sortierung: None,
        })
    }

    fn stufen(&self) -> Vec<Stufenstand> {
        vec![Stufenstand {
            stufe: "intern".to_string(),
            erreichbar: true,
            rueckfall: 0,
        }]
    }

    fn beenden(&self) {}
}

impl Chat for Attrappe {
    fn routen(&self, _lage: &Lage) -> Vec<ChatRoute> {
        let w = self.welt();
        w.registry
            .iter()
            .filter_map(|(route, modell)| {
                let r = w.routen.iter().find(|r| &r.0 == route)?;
                Some(ChatRoute {
                    route: route.clone(),
                    cloud: r.1,
                    klasse: r.2.clone(),
                    modell: modell.clone(),
                })
            })
            .collect()
    }

    fn fuehren(
        &self,
        lage: &Lage,
        s: &Sitzungsdaten,
        a: &ChatAnfrage,
        senke: &mut dyn FnMut(&Ereignis) -> bool,
    ) -> Result<ChatBilanz, Fehlercode> {
        let mut w = self.welt();
        let modell = w
            .registry
            .iter()
            .find(|r| r.0 == a.route && w.routen.iter().any(|x| x.0 == a.route))
            .map(|r| r.1.clone())
            .ok_or(Fehlercode::RouteUnbekannt)?;
        let route = w
            .routen
            .iter()
            .find(|r| r.0 == a.route)
            .ok_or(Fehlercode::RouteUnbekannt)?;
        if route.2.is_none() {
            return Err(Fehlercode::RouteOhneKlasse);
        }
        if let Some(k) = &a.kunde {
            let erlaubt = w.kunden.iter().any(|x| &x.0 == k && x.1.contains(&a.route));
            if !erlaubt {
                return Err(Fehlercode::NichtGefunden);
            }
        }
        let weise = Weise::Chat {
            route: a.route.clone(),
            kunde: a.kunde.clone(),
        };
        let frage = Frage {
            q: a.nachrichten
                .last()
                .map(|n| n.text.clone())
                .unwrap_or_default(),
            k: 5,
            raeume: Vec::new(),
        };
        let (treffer, gesperrt) = w.suche_intern(lage, &s.person, &frage, &weise);
        w.modellaufrufe += 1;
        w.kontext = treffer
            .iter()
            .map(|&i| format!("{}/{}", w.notizen[i].raum, w.notizen[i].pfad))
            .collect();
        w.unterhaltungen += 1;
        let mut ev = vec![
            Ereignis::Route {
                route: a.route.clone(),
                modell,
                unterhaltung: format!("u-{:032x}", w.unterhaltungen),
            },
            Ereignis::Werkzeug(Werkzeug::Suche),
            Ereignis::Quellen(
                treffer
                    .iter()
                    .map(|&i| {
                        let n = &w.notizen[i];
                        (
                            Verweis {
                                raum: n.raum.clone(),
                                pfad: n.pfad.clone(),
                            },
                            n.titel.clone(),
                        )
                    })
                    .collect(),
            ),
        ];
        let ohne_kunde = gesperrt
            .iter()
            .filter(|&&i| w.notizen[i].fm.get("kunde").is_none_or(Value::is_null))
            .count();
        let zahl = match lage.konfig.hinweis {
            Hinweis::Zahl => gesperrt.len(),
            Hinweis::NieKundendaten => ohne_kunde,
            Hinweis::Aus => 0,
        };
        if zahl > 0 {
            ev.push(Ereignis::Gesperrt(u32::try_from(zahl).unwrap_or(u32::MAX)));
        }
        if let Some(plan) = w.plan.clone() {
            let (raum, pfad) = (text(&plan, "raum"), text(&plan, "pfad"));
            if let Some(i) = w.finde(&raum, &pfad) {
                let n = w.notizen[i].clone();
                // contract 8.4: readable for the person and free in the chat, else no proposal
                let sichtbar = w.urteil(lage, &s.person, &Welt::einheit(&n), &Weise::Lesen)
                    == Urteil::Frei
                    && w.urteil(lage, &s.person, &Welt::einheit(&n), &weise) == Urteil::Frei
                    && matches!(
                        w.rolle(&s.person.kennung, &raum),
                        Some(Rolle::Schreiben | Rolle::Admin)
                    );
                if sichtbar {
                    let kennung = format!("vs-{}", w.vorschlaege.len() + 1);
                    let kunde = plan["kunde"].as_str().map(str::to_string);
                    w.vorschlaege.push(Vs {
                        kennung: kennung.clone(),
                        person: s.person.kennung.clone(),
                        raum: raum.clone(),
                        pfad: pfad.clone(),
                        klasse: text(&plan, "klasse"),
                        kunde: kunde.clone(),
                        grund: plan["grund"].as_str().map(str::to_string),
                        vorher: Welt::sha(&n),
                        offen: true,
                    });
                    ev.push(Ereignis::Vorschlag(braind::typen::Vorschlag {
                        kennung,
                        raum,
                        pfad,
                        klasse: text(&plan, "klasse"),
                        kunde,
                        klasse_alt: w.klasse_gezeigt(&n),
                    }));
                }
            }
        }
        ev.push(Ereignis::Ende(ChatEnde::Fertig));
        for e in &ev {
            if !senke(e) {
                break;
            }
        }
        Ok(ChatBilanz {
            ende: ChatEnde::Fertig,
            anzahl: u32::try_from(treffer.len()).unwrap_or(u32::MAX),
            gesperrt: u32::try_from(gesperrt.len()).unwrap_or(u32::MAX),
            sperren: w.sperren(&gesperrt),
        })
    }

    fn erreichbar(&self, _lage: &Lage, route: &str) -> bool {
        self.welt().registry.iter().any(|r| r.0 == route)
    }

    fn bestaetigen(
        &self,
        _lage: &Lage,
        s: &Sitzungsdaten,
        kennung: &str,
    ) -> Result<Schreibergebnis, Fehlercode> {
        let mut w = self.welt();
        let v = w
            .vorschlaege
            .iter()
            .position(|v| v.kennung == kennung && v.offen)
            .ok_or(Fehlercode::NichtGefunden)?;
        if w.vorschlaege[v].person != s.person.kennung {
            return Err(Fehlercode::NichtGefunden);
        }
        w.vorschlaege[v].offen = false;
        let e = w.vorschlaege[v].clone();
        let i = w.finde(&e.raum, &e.pfad).ok_or(Fehlercode::NichtGefunden)?;
        w.setzen(
            &s.person.kennung,
            i,
            &e.klasse,
            e.kunde.as_deref(),
            e.grund.as_deref(),
            &e.vorher,
        )
    }

    fn verwerfen(&self, s: &Sitzungsdaten, kennung: &str) -> Result<(), Fehlercode> {
        let mut w = self.welt();
        let v = w
            .vorschlaege
            .iter()
            .position(|v| v.kennung == kennung && v.offen && v.person == s.person.kennung)
            .ok_or(Fehlercode::NichtGefunden)?;
        w.vorschlaege[v].offen = false;
        Ok(())
    }
}

/// A writer of lines that the test can still read after the frame took it.
pub struct Geteilt(pub Arc<Speicher>);

impl Zeilenschreiber for Geteilt {
    fn anhaengen(&self, z: &braind::Zugriff) -> Result<(), Fehlercode> {
        self.0.anhaengen(z)
    }

    fn gesperrt(&self, z: &Sperrzeile) -> Result<(), Fehlercode> {
        self.0.gesperrt(z)
    }
}

/// The settings of a case as the service holds them.
pub fn lage_bauen(l: &Value) -> Lage {
    let v = &l["vorgabe"];
    let klassen: Vec<String> = v["klassen"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|x| x.as_str().unwrap_or_default().to_string())
                .collect()
        })
        .unwrap_or_default();
    let routen = v["routen"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|r| DRoute {
                    schluessel: text(r, "schluessel"),
                    art: if r["art"] == "cloud" {
                        Art::Cloud
                    } else {
                        Art::Lokal
                    },
                    klasse: r["klasse"].as_str().map(str::to_string),
                })
                .collect()
        })
        .unwrap_or_default();
    let kunden = v["kunden"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|k| DKunde {
                    schluessel: text(k, "schluessel"),
                    erlaubt: k["erlaubt"]
                        .as_array()
                        .map(|e| {
                            e.iter()
                                .map(|x| x.as_str().unwrap_or_default().to_string())
                                .collect()
                        })
                        .unwrap_or_default(),
                    verboten: Vec::new(),
                })
                .collect()
        })
        .unwrap_or_default();
    let vorgabe = Vorgabe::neu(
        klassen,
        Some(text(v, "vorgabestufe")),
        routen,
        kunden,
        Vec::new(),
    )
    .expect("vorgabe");
    let eintraege = l["leseklassen"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|e| Leseeintrag {
                    ebene: if e["ebene"] == "nutzer" {
                        PersonEbene::Nutzer
                    } else {
                        PersonEbene::Gruppe
                    },
                    wer: text(e, "wer"),
                    klasse: text(e, "klasse"),
                })
                .collect()
        })
        .unwrap_or_default();
    let personen = Personen::neu(&vorgabe, eintraege).expect("personen");
    let hinweis = match l["hinweis_gesperrt"].as_str() {
        Some("nie_kundendaten") => Hinweis::NieKundendaten,
        Some("aus") => Hinweis::Aus,
        _ => Hinweis::Zahl,
    };
    Lage {
        konfig: Konfig {
            betrieb: Betrieb::lesen(l["betrieb"].as_str()),
            ursprung: URSPRUNG.to_string(),
            forgejo_basis: "http://127.0.0.1:3000".to_string(),
            forgejo_oeffentlich: "https://forgejo.example.test".to_string(),
            client_id: "braind".to_string(),
            client_geheimnis_datei: "/nicht/vorhanden/client".into(),
            ereignis_geheimnis_datei: "/nicht/vorhanden/ereignis".into(),
            stelle_kanal: "/nicht/vorhanden/kanal".into(),
            stelle_uid: 0,
            stelle_schluessel_h1_bm: None,
            chat_routen: Vec::new(),
            rangkern: "/nicht/vorhanden/rangkern".into(),
            stufen_ordner: "/nicht/vorhanden/stufen".into(),
            einstellungen: "/nicht/vorhanden/einstellungen".into(),
            protokoll_ordner: "/nicht/vorhanden/protokoll".into(),
            socket_ordner: "/nicht/vorhanden/sockets".into(),
            modellweg: "/nicht/vorhanden/modellweg".into(),
            modellziele: Vec::new(),
            hinweis,
            geschuetzt: Vec::new(),
        },
        vorgabe,
        personen,
        gruppen: l["gruppen"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|g| Gruppe {
                        schluessel: text(g, "schluessel"),
                        mitglieder: g["mitglieder"]
                            .as_array()
                            .map(|m| {
                                m.iter()
                                    .map(|x| x.as_str().unwrap_or_default().to_string())
                                    .collect()
                            })
                            .unwrap_or_default(),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        admins: l["admins"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|x| x.as_str().unwrap_or_default().to_string())
                    .collect()
            })
            .unwrap_or_default(),
        sortierung: None,
        // The cases of the contract carry no block `schreiben` and no places: the block that is missing, no place with a class.
        schreiben: schreibtor::Schreiben::default(),
        orte: Vec::new(),
    }
}

/// The frame with the stand-ins, the lines in memory, and the sessions of the persons of the case.
pub struct Aufbau {
    pub rahmen: Rahmen,
    pub zeilen: Arc<Speicher>,
    pub welt: Arc<Mutex<Welt>>,
    /// Per person key: the cookie and the CSRF value of its session.
    pub sitzungen: Vec<(String, String, String)>,
}

/// Builds the service for the `lage` of a case. `zeilen_fehler` makes every write of a line fail.
pub fn rahmen_bauen(l: &Value, zeilen_fehler: bool) -> Aufbau {
    let lage = lage_bauen(l);
    let welt = Arc::new(Mutex::new(Welt::aus(l)));
    let a = Attrappe(Arc::clone(&welt));
    let speicher = Arc::new(Speicher {
        fehler: zeilen_fehler,
        ..Speicher::default()
    });
    let dienst = Dienst {
        lage: std::sync::RwLock::new(Arc::new(lage.clone())),
        rechte: Arc::new(a.clone()),
        schreibweg: Arc::new(a.clone()),
        suche: Arc::new(a.clone()),
        chat: Arc::new(a),
    };
    let rahmen = Rahmen::neu(
        dienst,
        Box::new(Geteilt(Arc::clone(&speicher))),
        b"ereignis-geheimnis".to_vec(),
    );
    let mut sitzungen = Vec::new();
    for p in l["personen"].as_array().cloned().unwrap_or_default() {
        let (kennung, pseudonym) = (text(&p, "kennung"), text(&p, "pseudonym"));
        let gruppen = lage
            .gruppen
            .iter()
            .filter(|g| g.mitglieder.contains(&pseudonym))
            .map(|g| g.schluessel.clone())
            .collect();
        let daten = Sitzungsdaten {
            person: PersonSicht {
                kennung: kennung.clone(),
                admin: lage.admins.contains(&pseudonym),
                pseudonym,
                gruppen,
            },
            token: Geheim::neu("zugriffstoken".to_string()),
            auffrischen: Geheim::neu("auffrischtoken".to_string()),
        };
        let (cookie, csrf) = rahmen
            .sitzungen
            .oeffnen(daten, Instant::now())
            .expect("random")
            .expect("room");
        sitzungen.push((kennung, cookie, csrf));
    }
    Aufbau {
        rahmen,
        zeilen: speicher,
        welt,
        sitzungen,
    }
}
