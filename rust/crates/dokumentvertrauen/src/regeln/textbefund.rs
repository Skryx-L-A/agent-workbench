//! Textbefund ohne Herkunftsmetadaten: unlesbare Zeichen, kaputte Tabellen und Wortsalat.
//!
//! Bildet `textbefund` und seine Hilfsfunktionen aus `processors/vertrauen/regeln.py` nach.

use std::sync::LazyLock;

use crate::python::text::{ist_dezimal, ist_leerraum, strip, strip_zeichen, zeilen};
use crate::text::klassen::{
    ist_alpha, ist_nicht_zugewiesen, ist_privat, ist_steuer, text_ist_gross, text_ist_ziffer,
};
use crate::text::pymenge;
use crate::text::regex::{Flags, Regex, zeichen};

pub const UNLESBAR_SCHWELLE: f64 = 0.05;
pub const TABELLE_SCHWELLE: f64 = 0.3;
pub const WORTSALAT_SCHWELLE: f64 = 0.35;
pub const MIN_WOERTER: usize = 20;

static CID: LazyLock<Regex> =
    LazyLock::new(|| Regex::mit_flags(r"\(cid:\d+\)", Flags::KEINE).expect("festes Muster"));

/// Schwellen für `textbefund` (Standardwerte oder die über S1 geladenen).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Schwellen {
    pub unlesbar: f64,
    pub tabelle: f64,
    pub wortsalat: f64,
}

impl Default for Schwellen {
    fn default() -> Self {
        Self {
            unlesbar: UNLESBAR_SCHWELLE,
            tabelle: TABELLE_SCHWELLE,
            wortsalat: WORTSALAT_SCHWELLE,
        }
    }
}

/// Anteil unlesbarer Zeichen (Ersatzzeichen, private/ungültige und Steuerzeichen, `(cid:N)` zählt sechsfach).
pub fn unlesbar_anteil(text: &str) -> f64 {
    let mut anzahl = 0usize;
    let mut schlecht = 0usize;
    for z in text.chars() {
        anzahl += 1;
        let steuer = ist_steuer(z) && !matches!(z, '\n' | '\r' | '\t');
        if z == '\u{fffd}' || ist_privat(z) || ist_nicht_zugewiesen(z) || steuer {
            schlecht += 1;
        }
    }
    if anzahl == 0 {
        return 0.0;
    }
    schlecht += 6 * CID.alle(&zeichen(text)).len();
    schlecht as f64 / anzahl as f64
}

/// Misst abweichende Spaltenzahlen und überwiegend leere Tabellenblöcke.
pub fn tabelle_kaputt(text: &str) -> f64 {
    let mut bloecke: Vec<Vec<&str>> = Vec::new();
    let mut block: Vec<&str> = Vec::new();
    for zeile in zeilen(text) {
        let z = strip(zeile);
        if z.starts_with('|') {
            block.push(z);
        } else if !block.is_empty() {
            bloecke.push(std::mem::take(&mut block));
        }
    }
    if !block.is_empty() {
        bloecke.push(block);
    }
    let (mut anzahl_zeilen, mut abweichend) = (0usize, 0usize);
    for b in &bloecke {
        if b.len() < 2 {
            continue;
        }
        let spalten: Vec<u64> = b
            .iter()
            .map(|z| strip_zeichen(z, "|").matches('|').count() as u64 + 1)
            .collect();
        let haeufig = pymenge::haeufigster(&spalten).unwrap_or_default();
        anzahl_zeilen += b.len();
        abweichend += spalten.iter().filter(|&&s| s != haeufig).count();
        let leer = b
            .iter()
            .flat_map(|z| strip_zeichen(z, "|").split('|'))
            .filter(|zelle| strip(zelle).is_empty())
            .count();
        let gesamt: u64 = spalten.iter().sum();
        if gesamt > 0 && leer as f64 / gesamt as f64 > 0.6 {
            abweichend += b.len();
        }
    }
    if anzahl_zeilen == 0 {
        0.0
    } else {
        (abweichend as f64 / anzahl_zeilen as f64).min(1.0)
    }
}

const VOKALE: &str = "aeiouyäöüAEIOUYÄÖÜ";

/// `re.fullmatch(r"[\d.,:%/€$-]+", w)`.
fn nur_zahlzeichen(w: &str) -> bool {
    !w.is_empty()
        && w.chars()
            .all(|z| ist_dezimal(z) || matches!(z, '.' | ',' | ':' | '%' | '/' | '€' | '$' | '-'))
}

/// `re.search(r"[a-zA-Z]\d|\d[a-zA-Z]", w)`.
fn buchstabe_ziffer_nachbarn(w: &str) -> bool {
    let z: Vec<char> = w.chars().collect();
    z.windows(2).any(|p| {
        (p[0].is_ascii_alphabetic() && ist_dezimal(p[1]))
            || (ist_dezimal(p[0]) && p[1].is_ascii_alphabetic())
    })
}

/// Misst auffällige Wörter ohne Vokale, mit Überlänge, Ziffernmischung oder nur einem Zeichen.
pub fn wortsalat_anteil(text: &str) -> f64 {
    const RAND: &str = ".,;:!?()[]\"'*_#";
    let woerter: Vec<&str> = text
        .split(|z: char| ist_leerraum(z) || z == '|')
        .filter(|w| !w.is_empty())
        .map(|w| strip_zeichen(w, RAND))
        .filter(|w| !w.is_empty())
        .collect();
    if woerter.len() < MIN_WOERTER {
        return 0.0;
    }
    let mut auffaellig = 0usize;
    for w in &woerter {
        let laenge = w.chars().count();
        let buchstaben: Vec<char> = w.chars().filter(|&z| ist_alpha(z)).collect();
        if text_ist_ziffer(w) || nur_zahlzeichen(w) {
            continue;
        }
        let gross = text_ist_gross(w);
        // Die Zweige der Referenz zählen jeweils einen Treffer; zusammen genügt eine Bedingung.
        let ohne_vokal = buchstaben.len() >= 3
            && !buchstaben.iter().any(|z| VOKALE.contains(*z))
            && !(gross && laenge <= 6);
        if laenge > 30
            || (buchstaben.len() == 1 && laenge == 1 && !"aAI".contains(*w))
            || ohne_vokal
            || (buchstabe_ziffer_nachbarn(w) && laenge > 3 && !gross)
        {
            auffaellig += 1;
        }
    }
    auffaellig as f64 / woerter.len() as f64
}

/// Hinweise auf schlechte Konvertierung ohne Herkunftsmetadaten.
pub fn textbefund(text: &str, schwellen: &Schwellen) -> Vec<&'static str> {
    let mut gruende = Vec::new();
    if unlesbar_anteil(text) > schwellen.unlesbar {
        gruende.push("unlesbare_zeichen");
    }
    if tabelle_kaputt(text) > schwellen.tabelle {
        gruende.push("tabelle_kaputt");
    }
    if wortsalat_anteil(text) > schwellen.wortsalat {
        gruende.push("wortsalat");
    }
    gruende
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unlesbare_zeichen_zaehlen_mit_cid() {
        assert_eq!(unlesbar_anteil(""), 0.0);
        assert_eq!(unlesbar_anteil("ab\u{fffd}d"), 0.25);
        assert_eq!(unlesbar_anteil("x\ty\n"), 0.0);
        assert_eq!(unlesbar_anteil("(cid:12)"), 6.0 / 8.0);
    }

    #[test]
    fn tabellen_mit_abweichenden_spalten() {
        assert_eq!(tabelle_kaputt("kein Block"), 0.0);
        assert_eq!(tabelle_kaputt("| a | b |\n| c | d |"), 0.0);
        assert!(tabelle_kaputt("| a | b |\n| c |\n| d | e |") > 0.0);
    }
}
