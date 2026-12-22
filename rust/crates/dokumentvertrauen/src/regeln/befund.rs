//! Chunk-Urteil (`regeln.Befund`) mit der Reihenfolge-Aggregation A1.

use std::cmp::Ordering;
use std::fmt::Write;

use super::schalter::Schalter;
use crate::python::gleitkomma::darstellung;
use crate::vertrag::json::{ascii_maskieren, schreibe_text};

/// Die Reihenfolge bestimmt die Hauptklasse bei mehreren Befunden.
pub const PRIORITAET: [&str; 7] = [
    "duplikat",
    "veraltet",
    "konflikt",
    "konvertierung_schlecht",
    "unklar",
    "generiert",
    "ok",
];

/// Kleinerer Rang bedeutet höhere Priorität.
pub fn rang(klasse: &str) -> usize {
    PRIORITAET
        .iter()
        .position(|k| *k == klasse)
        .unwrap_or(PRIORITAET.len())
}

pub type Wahrscheinlichkeiten = Vec<(&'static str, f64)>;

/// Zusatzfelder, die `Befund.setze` per `**rest` setzt (nur die Schlüssel, die der Aufrufer übergibt).
#[derive(Debug, Clone, PartialEq)]
pub struct Rest {
    pub empfehlung: Option<Option<String>>,
    pub latenz_s: f64,
    pub wahrscheinlichkeiten: Wahrscheinlichkeiten,
}

impl Rest {
    /// `json.dumps(rest, sort_keys=True, default=str)` mit den Standardtrennern von Python.
    fn json(&self) -> String {
        let mut aus = String::from("{");
        let text = |s: &str| {
            let mut t = String::new();
            let _ = schreibe_text(&mut t, s);
            ascii_maskieren(&t)
        };
        if let Some(e) = &self.empfehlung {
            let wert = e.as_deref().map_or_else(|| "null".to_owned(), text);
            let _ = write!(aus, "\"empfehlung\": {wert}, ");
        }
        let _ = write!(
            aus,
            "\"latenz_s\": {}, \"wahrscheinlichkeiten\": {{",
            darstellung(self.latenz_s)
        );
        let mut w: Vec<&(&str, f64)> = self.wahrscheinlichkeiten.iter().collect();
        w.sort_by(|a, b| a.0.cmp(b.0));
        let eintraege: Vec<String> = w
            .iter()
            .map(|(k, v)| format!("\"{k}\": {}", darstellung(*v)))
            .collect();
        aus.push_str(&eintraege.join(", "));
        aus.push_str("}}");
        aus
    }
}

/// Ein Urteil gleicher bester Klasse (A1).
#[derive(Debug, Clone, PartialEq)]
pub struct Gleichrang {
    klasse: &'static str,
    konfidenz: f64,
    entschieden_von: String,
    aktion: &'static str,
    bezug: Vec<String>,
    begruendung: Option<String>,
    regel: String,
    rest: Option<Rest>,
}

type A1Schluessel<'a> = (
    f64,
    &'a str,
    &'a str,
    &'a str,
    &'a [String],
    &'a str,
    String,
);

impl Gleichrang {
    /// Totale Ordnung der gleichrangigen Urteile: hohe Konfidenz zuerst, dann stabile Textfelder.
    fn schluessel(&self) -> A1Schluessel<'_> {
        (
            -self.konfidenz,
            &self.entschieden_von,
            &self.regel,
            self.aktion,
            &self.bezug,
            self.begruendung.as_deref().unwrap_or(""),
            self.rest
                .as_ref()
                .map_or_else(|| "{}".to_owned(), Rest::json),
        )
    }
}

fn vergleiche(a: &A1Schluessel<'_>, b: &A1Schluessel<'_>) -> Ordering {
    a.0.partial_cmp(&b.0)
        .unwrap_or(Ordering::Equal)
        .then_with(|| a.1.cmp(b.1))
        .then_with(|| a.2.cmp(b.2))
        .then_with(|| a.3.cmp(b.3))
        .then_with(|| a.4.cmp(b.4))
        .then_with(|| a.5.cmp(b.5))
        .then_with(|| a.6.cmp(&b.6))
}

fn gleich(a: &A1Schluessel<'_>, b: &A1Schluessel<'_>) -> bool {
    vergleiche(a, b) == Ordering::Equal
}

pub type Spur = (String, &'static str, &'static str, bool);

#[derive(Debug, Clone)]
pub struct Befund {
    pub chunk_id: String,
    pub klasse: &'static str,
    pub merkmale: Vec<String>,
    pub konfidenz: f64,
    pub bezug: Vec<String>,
    pub entschieden_von: String,
    pub aktion: &'static str,
    pub begruendung: Option<String>,
    pub empfehlung: Option<String>,
    pub latenz_s: Option<f64>,
    pub wahrscheinlichkeiten: Option<Wahrscheinlichkeiten>,
    pub regel_id: Option<String>,
    pub spur: Vec<Spur>,
    gleichrang: Vec<Gleichrang>,
    aufrufe: Vec<(String, &'static str, &'static str)>,
    /// Nur mit A1: das ok-Urteil mit der kleinsten (Konfidenz, Urteiler, Regel).
    pub ok_wahl: Option<(f64, String, String)>,
}

impl Befund {
    pub fn neu(chunk_id: &str) -> Self {
        Self {
            chunk_id: chunk_id.to_owned(),
            klasse: "ok",
            merkmale: Vec::new(),
            konfidenz: 0.9,
            bezug: Vec::new(),
            entschieden_von: "regel:keine".to_owned(),
            aktion: "keine",
            begruendung: None,
            empfehlung: None,
            latenz_s: None,
            wahrscheinlichkeiten: None,
            regel_id: None,
            spur: Vec::new(),
            gleichrang: Vec::new(),
            aufrufe: Vec::new(),
            ok_wahl: None,
        }
    }

    pub fn merke(&mut self, merkmal: &str) {
        if !self.merkmale.iter().any(|m| m == merkmal) {
            self.merkmale.push(merkmal.to_owned());
        }
    }

    fn uebernimm_rest(&mut self, rest: &Option<Rest>) {
        if let Some(r) = rest {
            if let Some(e) = &r.empfehlung {
                self.empfehlung = e.clone();
            }
            self.latenz_s = Some(r.latenz_s);
            self.wahrscheinlichkeiten = Some(r.wahrscheinlichkeiten.clone());
        }
    }

    /// Übernimmt das Urteil nur, wenn die Klasse mindestens so hohe Priorität hat.
    ///
    /// Jeder Aufruf steht in `spur` (Regel-ID, Klasse, Aktion, übernommen), auch wenn er abgelehnt wird.
    #[allow(clippy::too_many_arguments)]
    pub fn setze(
        &mut self,
        schalter: &Schalter,
        klasse: &'static str,
        konfidenz: f64,
        entschieden_von: &str,
        aktion: &'static str,
        bezug: &[String],
        begruendung: Option<String>,
        regel_id: Option<&str>,
        rest: Option<Rest>,
    ) -> bool {
        let regel = regel_id
            .filter(|r| !r.is_empty())
            .unwrap_or(entschieden_von)
            .to_owned();
        if schalter.aktiv("A1") {
            return self.setze_a1(
                klasse,
                konfidenz,
                entschieden_von,
                aktion,
                bezug,
                begruendung,
                regel,
                rest,
            );
        }
        if rang(klasse) > rang(self.klasse) {
            self.spur.push((regel, klasse, aktion, false));
            return false;
        }
        self.spur.push((regel.clone(), klasse, aktion, true));
        self.klasse = klasse;
        self.konfidenz = konfidenz;
        self.entschieden_von = entschieden_von.to_owned();
        self.aktion = aktion;
        self.bezug = bezug.to_vec();
        self.begruendung = begruendung;
        self.regel_id = Some(regel);
        self.uebernimm_rest(&rest);
        true
    }

    /// A1: Urteile gleicher bester Klasse werden als Menge gesammelt und kanonisch zusammengeführt.
    #[allow(clippy::too_many_arguments)]
    fn setze_a1(
        &mut self,
        klasse: &'static str,
        konfidenz: f64,
        entschieden_von: &str,
        aktion: &'static str,
        bezug: &[String],
        begruendung: Option<String>,
        regel: String,
        rest: Option<Rest>,
    ) -> bool {
        self.aufrufe.push((regel.clone(), klasse, aktion));
        if rang(klasse) > rang(self.klasse) {
            self.spur_a1();
            return false;
        }
        let urteil = Gleichrang {
            klasse,
            konfidenz,
            entschieden_von: entschieden_von.to_owned(),
            aktion,
            bezug: bezug.to_vec(),
            begruendung,
            regel,
            rest,
        };
        if klasse != self.klasse || self.gleichrang.is_empty() {
            self.gleichrang.clear();
        }
        let neu = urteil.schluessel();
        if !self
            .gleichrang
            .iter()
            .any(|u| gleich(&u.schluessel(), &neu))
        {
            self.gleichrang.push(urteil);
        }
        self.fuehre_zusammen();
        self.spur_a1();
        true
    }

    fn fuehre_zusammen(&mut self) {
        let mut urteile: Vec<&Gleichrang> = self.gleichrang.iter().collect();
        urteile.sort_by(|a, b| vergleiche(&a.schluessel(), &b.schluessel()));
        let sieger = urteile[0];
        let aktionen: Vec<&str> = urteile.iter().map(|u| u.aktion).collect();
        let eskaliert = aktionen.iter().any(|a| *a != aktionen[0]);
        let konfidenz = if eskaliert {
            urteile
                .iter()
                .map(|u| u.konfidenz)
                .fold(f64::INFINITY, f64::min)
        } else {
            sieger.konfidenz
        };
        let mut bezug: Vec<String> = urteile
            .iter()
            .flat_map(|u| u.bezug.iter().cloned())
            .collect();
        bezug.sort();
        bezug.dedup();
        let mut empfehlung_teile: Vec<String> = urteile
            .iter()
            .map(|u| format!("{}={}", u.regel, u.aktion))
            .collect();
        empfehlung_teile.sort();
        empfehlung_teile.dedup();
        let (klasse, entschieden_von, begruendung, regel, rest) = (
            sieger.klasse,
            sieger.entschieden_von.clone(),
            sieger.begruendung.clone(),
            sieger.regel.clone(),
            sieger.rest.clone(),
        );
        let sieger_aktion = sieger.aktion;
        self.klasse = klasse;
        self.konfidenz = konfidenz;
        self.entschieden_von = entschieden_von;
        self.aktion = if eskaliert { "mensch" } else { sieger_aktion };
        self.bezug = bezug;
        self.begruendung = begruendung;
        self.regel_id = Some(if eskaliert {
            "A1:eskaliert".to_owned()
        } else {
            regel
        });
        self.uebernimm_rest(&rest);
        if eskaliert {
            self.empfehlung = Some(format!(
                "gleichrangige Befunde widersprechen sich: {}",
                empfehlung_teile.join(", ")
            ));
        }
    }

    pub fn spur_a1(&mut self) {
        let beste = rang(self.klasse);
        let mut spur: Vec<Spur> = self
            .aufrufe
            .iter()
            .map(|(r, k, a)| (r.clone(), *k, *a, rang(k) <= beste))
            .collect();
        spur.sort();
        self.spur = spur;
    }

    /// A1: ein Aufruf, der nur die Spur erweitert (ok-Urteile).
    pub fn rufe_auf_a1(&mut self, regel: &str, klasse: &'static str, aktion: &'static str) {
        self.aufrufe.push((regel.to_owned(), klasse, aktion));
        self.spur_a1();
    }
}
