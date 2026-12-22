//! Referenzfreie K1-Zahlenmerkmale je Chunk.

use rustc_hash::FxHashMap;

use super::Wortliste;
use super::text::{ist_gross, ist_klein, ist_schlecht, ist_titel, ohne_code, woerter, zeilen};
use crate::python::text::{casefold, ist_dezimal, ist_leerraum, leerraum_vereinheitlichen};
use crate::vertrag::wert::Wert;

pub const KOPFZEILE_WIEDERHOLUNGEN: usize = 3;

fn mojibake_anzahl(text: &str) -> usize {
    fn folge(z: char) -> bool {
        matches!(
            z,
            '\u{80}'..='\u{bf}' | 'Œ' | 'œ' | 'Š' | 'š' | 'Ÿ' | 'Ž' | 'ž' | 'ƒ' | 'ˆ' | '˜'
                | '\u{2018}'..='\u{203a}' | '€' | '™'
        )
    }
    let mut count = 0;
    let mut zeichen = text.chars().peekable();
    while let Some(z) = zeichen.next() {
        let getroffen = match z {
            'Ã' => zeichen.next_if(|&z| folge(z)).is_some(),
            'Â' => zeichen
                .next_if(|z| ('\u{a0}'..='\u{bf}').contains(z))
                .is_some(),
            'â' if zeichen.next_if_eq(&'€').is_some() => {
                zeichen.next_if(|&z| folge(z));
                true
            }
            _ => false,
        };
        count += usize::from(getroffen);
    }
    count
}

fn trennfragmente(text: &str) -> usize {
    let klein = |z| matches!(z, 'a'..='z' | 'ä' | 'ö' | 'ü' | 'ß');
    let mut count = 0;
    let mut lauf = 0;
    let mut zeichen = text.chars();
    while let Some(z) = zeichen.next() {
        if klein(z) {
            lauf += 1;
            continue;
        }
        if z == '-' && lauf >= 2 {
            let mut nach = zeichen.clone();
            if nach.by_ref().find(|&z| z != ' ' && z != '\t') == Some('\n')
                && nach
                    .by_ref()
                    .find(|&z| z != ' ' && z != '\t')
                    .is_some_and(klein)
            {
                count += 1;
                zeichen = nach;
            }
        }
        lauf = 0;
    }
    count
}

fn normzeile(zeile: &str) -> String {
    let mut norm = String::with_capacity(zeile.len());
    let mut in_zahl = false;
    for z in leerraum_vereinheitlichen(&casefold(zeile)).chars() {
        if ist_dezimal(z) {
            if !in_zahl {
                norm.push('#');
            }
            in_zahl = true;
        } else {
            norm.push(z);
            in_zahl = false;
        }
    }
    norm
}

#[derive(Default)]
struct Tabellenmass {
    zeilen: usize,
    zellen: usize,
    leer: usize,
    abweichend: usize,
}

#[derive(Default)]
struct Tabelle {
    mass: Tabellenmass,
    spalten: FxHashMap<usize, usize>,
}

impl Tabelle {
    fn zeile(&mut self, z: &str) {
        let mut spalten = 0;
        for zelle in z.trim_matches('|').split('|') {
            spalten += 1;
            self.mass.leer += usize::from(zelle.trim_matches(ist_leerraum).is_empty());
        }
        self.mass.zeilen += 1;
        self.mass.zellen += spalten;
        *self.spalten.entry(spalten).or_default() += 1;
    }

    fn abschliessen(&mut self, gesamt: &mut Tabellenmass) {
        if self.mass.zeilen >= 3 {
            gesamt.zeilen += self.mass.zeilen;
            // Bei Gleichstand der Modi bleibt die Anzahl abweichender Zeilen gleich.
            let modus_anzahl = self.spalten.values().max().copied().unwrap_or(0);
            gesamt.abweichend += self.mass.zeilen - modus_anzahl;
            gesamt.zellen += self.mass.zellen;
            gesamt.leer += self.mass.leer;
        }
        self.spalten.clear();
        self.mass = Tabellenmass::default();
    }
}

fn anteil(anzahl: usize, gesamt: usize) -> f64 {
    if gesamt == 0 {
        0.0
    } else {
        anzahl as f64 / gesamt as f64
    }
}

fn zeilenmerkmale(text: &str, wiederholungen: usize) -> (f64, f64, f64) {
    let mut zeilenanzahl = 0;
    let mut kopfzeilen = FxHashMap::<String, usize>::default();
    let (mut block, mut gesamt) = (Tabelle::default(), Tabellenmass::default());
    for z in zeilen(text).map(|z| z.trim_matches(ist_leerraum)) {
        if !z.is_empty() {
            zeilenanzahl += 1;
            if !z.starts_with(['|', '#', '>'])
                && (8..=80).contains(&z.chars().take(81).count())
                && woerter(z, 3).next().is_some()
            {
                *kopfzeilen.entry(normzeile(z)).or_default() += 1;
            }
        }
        if let Some(rest) = z.strip_prefix('|') {
            let trennzeile = !rest.is_empty()
                && rest
                    .chars()
                    .all(|z| matches!(z, ':' | '|' | '-') || ist_leerraum(z));
            if !trennzeile {
                block.zeile(z);
            }
        } else if block.mass.zeilen != 0 {
            block.abschliessen(&mut gesamt);
        }
    }
    block.abschliessen(&mut gesamt);
    (
        anteil(
            kopfzeilen.values().filter(|&&n| n >= wiederholungen).sum(),
            zeilenanzahl,
        ),
        anteil(gesamt.abweichend, gesamt.zeilen),
        anteil(gesamt.leer, gesamt.zellen),
    )
}

fn pruefwort(wort: &str) -> bool {
    let (mut gross, mut gross_innen, mut klein, mut titel) = (false, false, false, false);
    for (i, z) in wort.chars().enumerate() {
        if ist_gross(z) {
            gross = true;
            gross_innen |= i != 0;
        } else {
            klein |= ist_klein(z);
            titel |= ist_titel(z);
        }
        if gross_innen && klein {
            return false;
        }
    }
    !gross || klein || titel
}

fn unbekannt_ohne_code(text: &str, wortliste: &Wortliste) -> (f64, usize) {
    let (mut unbekannt, mut geprueft) = (0, 0);
    for wort in woerter(text, 4).filter(|w| pruefwort(w)) {
        geprueft += 1;
        unbekannt += usize::from(!wortliste.bekannt(wort));
    }
    (anteil(unbekannt, geprueft), geprueft)
}

/// Anteil unbekannter Wörter und Anzahl der geprüften Wörter ohne Code-Blöcke und Bezeichner.
pub fn unbekannt_anteil(text: &str, wortliste: &Wortliste) -> (f64, usize) {
    unbekannt_ohne_code(&ohne_code(text), wortliste)
}

/// Alle K1-Zahlenmerkmale eines Chunks; `unbekannt` fehlt ohne Wortliste.
#[derive(Debug, Clone, PartialEq)]
pub struct Merkmale {
    pub mojibake: usize,
    pub steuerzeichen_je_1000: f64,
    pub trennfragmente: usize,
    pub kopfzeile_anteil: f64,
    pub tabelle_abweichung: f64,
    pub tabelle_leer: f64,
    /// Anteil unbekannter Wörter und Anzahl der geprüften Wörter.
    pub unbekannt: Option<(f64, usize)>,
}

impl Merkmale {
    /// In der Schlüsselreihenfolge der Python-Referenz.
    pub fn als_wert(&self) -> Wert {
        let mut werte = Vec::from([
            ("mojibake", Wert::Int(self.mojibake as i64)),
            (
                "steuerzeichen_je_1000",
                Wert::Float(self.steuerzeichen_je_1000),
            ),
            ("trennfragmente", Wert::Int(self.trennfragmente as i64)),
            ("kopfzeile_anteil", Wert::Float(self.kopfzeile_anteil)),
            ("tabelle_abweichung", Wert::Float(self.tabelle_abweichung)),
            ("tabelle_leer", Wert::Float(self.tabelle_leer)),
        ]);
        if let Some((anteil, n)) = self.unbekannt {
            werte.extend([
                ("unbekannt_anteil", Wert::Float(anteil)),
                ("unbekannt_woerter", Wert::Int(n as i64)),
            ]);
        }
        let paare = werte
            .into_iter()
            .map(|(name, wert)| (Wert::Text(name.to_owned()), wert));
        Wert::Abbild(paare.collect())
    }
}

/// Berechnet die K1-Merkmale eines Chunks.
pub fn merkmale(text: &str, wortliste: Option<&Wortliste>, wiederholungen: usize) -> Merkmale {
    let roh = ohne_code(text);
    let (mut schlecht, mut anzahl) = (0, 0);
    for z in roh.chars() {
        anzahl += 1;
        schlecht += usize::from(ist_schlecht(z));
    }
    let steuerzeichen = if anzahl == 0 {
        0.0
    } else {
        1000.0 * schlecht as f64 / anzahl as f64
    };
    let (kopfzeile, abweichung, leer) = zeilenmerkmale(&roh, wiederholungen);
    Merkmale {
        mojibake: mojibake_anzahl(text),
        steuerzeichen_je_1000: steuerzeichen,
        trennfragmente: trennfragmente(&roh),
        kopfzeile_anteil: kopfzeile,
        tabelle_abweichung: abweichung,
        tabelle_leer: leer,
        unbekannt: wortliste.map(|liste| unbekannt_ohne_code(&roh, liste)),
    }
}

/// Berechnet K1-Merkmale in der Schlüsselreihenfolge der Python-Referenz.
pub fn k1_merkmale(text: &str, wortliste: Option<&Wortliste>, wiederholungen: usize) -> Wert {
    merkmale(text, wortliste, wiederholungen).als_wert()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_mojibake_und_nicht_ueberlappende_trennung() {
        let text = "```Ã©\u{fffd}```ab-\nxy-\nz\n```Â°";
        let m = k1_merkmale(text, None, 3);
        assert_eq!(m.feld("mojibake"), Some(&Wert::Int(2)));
        assert_eq!(m.feld("steuerzeichen_je_1000"), Some(&Wert::Float(0.0)));
        assert_eq!(m.feld("trennfragmente"), Some(&Wert::Int(1)));
        assert!(m.feld("unbekannt_woerter").is_none());
    }

    #[test]
    fn python_zeilengrenzen_und_tabellengleichstand() {
        let text = "Fuß ١ Header\r\nFUSS ２ HEADER\u{85}Fuss 3 Header\u{2029}\
            |a|\r\n| :-- | |\r\n|b|\r\n|c||d|\r\n|e|f|g|";
        assert_eq!(zeilenmerkmale(text, 3), (3.0 / 8.0, 0.5, 1.0 / 8.0));
        assert_eq!(zeilenmerkmale(text, 4).0, 0.0);
    }

    #[test]
    fn titelbuchstaben_und_nichtdezimale_ziffern_sind_pruefwoerter() {
        let liste = Wortliste::neu(["archiv".to_owned()]);
        assert_eq!(
            unbekannt_anteil("ABCD ABCǅ ArchIv Archiv ab¹c ab٣c", &liste),
            (2.0 / 3.0, 3),
        );
    }

    #[test]
    fn steuerzeichen_unbelegt_und_privat_aber_nicht_formatierend() {
        let text = "\u{378}\u{e000}\u{10ffff}\u{85}\u{200d}\n\r\t";
        let m = k1_merkmale(text, None, 3);
        assert_eq!(m.feld("steuerzeichen_je_1000"), Some(&Wert::Float(500.0)));
    }
}
