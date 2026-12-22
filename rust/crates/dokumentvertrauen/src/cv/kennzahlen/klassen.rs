//! `hybrid_qualitaet.klassen_je_speicher(vorh, rows)` mit `qualitaet.klassen_kennzahlen` und
//! `bewertung.makro_f1`: Zähler, Precision, Recall und F1 über die festen sechs Klassen.

use std::collections::BTreeMap;

use super::{FEHLEND, Vorhersagen, Zeile, anteil, ganz, text, texte};
use crate::cv::makro::KLASSEN_FEST;
use crate::python::gleitkomma::summe;
use crate::vertrag::wert::Wert;

/// `klassen_je_speicher(vorh, rows)` im Wertemodell. Fehlende Vorhersagen zählen als `fehlend`.
pub fn klassen_je_speicher(zeilen: &[&Zeile], vorh: &Vorhersagen) -> Wert {
    let gold: Vec<&str> = zeilen.iter().map(|z| z.klasse.as_str()).collect();
    let pred: Vec<&str> = zeilen
        .iter()
        .map(|z| vorh.get(&z.chunk_id).map_or(FEHLEND, |v| v.klasse.as_str()))
        .collect();
    let n = zeilen.len();
    let fehlend = pred.iter().filter(|p| **p == FEHLEND).count();
    let ausserhalb = pred
        .iter()
        .filter(|p| **p != FEHLEND && !KLASSEN_FEST.contains(p))
        .count();
    let richtig = gold.iter().zip(&pred).filter(|(g, p)| g == p).count();

    let mut f1_alle = [0.0_f64; 6];
    let mut definiert = Vec::new();
    let mut ohne_support = Vec::new();
    let mut ohne_vorhersage = Vec::new();
    let mut je_klasse = Vec::with_capacity(6);
    for (i, k) in KLASSEN_FEST.iter().enumerate() {
        let (mut tp, mut fp, mut fn_) = (0_usize, 0_usize, 0_usize);
        for (g, p) in gold.iter().zip(&pred) {
            tp += usize::from(g == k && p == k);
            fp += usize::from(g != k && p == k);
            fn_ += usize::from(g == k && p != k);
        }
        let (support, vorhergesagt) = (tp + fn_, tp + fp);
        let p = if vorhergesagt != 0 {
            tp as f64 / vorhergesagt as f64
        } else {
            0.0
        };
        let r = if support != 0 {
            tp as f64 / support as f64
        } else {
            0.0
        };
        f1_alle[i] = if p + r != 0.0 {
            2.0 * p * r / (p + r)
        } else {
            0.0
        };
        let f1 = (support != 0 || vorhergesagt != 0).then_some(f1_alle[i]);
        definiert.extend(f1);
        if support == 0 {
            ohne_support.push(*k);
        }
        if vorhergesagt == 0 {
            ohne_vorhersage.push(*k);
        }
        let optional = |x: Option<f64>| x.map_or(Wert::Null, Wert::Float);
        let precision = (vorhergesagt != 0).then(|| tp as f64 / vorhergesagt as f64);
        let recall = (support != 0).then(|| tp as f64 / support as f64);
        je_klasse.push((
            text(k),
            Wert::abbild([
                ("support", ganz(support)),
                ("vorhergesagt", ganz(vorhergesagt)),
                ("tp", ganz(tp)),
                ("fp", ganz(fp)),
                ("fn", ganz(fn_)),
                ("precision", optional(precision)),
                ("recall", optional(recall)),
                ("f1", optional(f1)),
            ]),
        ));
    }
    let makro = summe(f1_alle) / KLASSEN_FEST.len() as f64;
    let makro_definiert = if definiert.is_empty() {
        Wert::Null
    } else {
        Wert::Float(summe(definiert.iter().copied()) / definiert.len() as f64)
    };
    let mut konfusion = Vec::new();
    for k in KLASSEN_FEST {
        if !gold.contains(&k) {
            continue;
        }
        let mut zaehler: BTreeMap<&str, usize> = BTreeMap::new();
        for (g, p) in gold.iter().zip(&pred) {
            if *g == k {
                *zaehler.entry(p).or_default() += 1;
            }
        }
        let zeile = zaehler
            .into_iter()
            .map(|(p, c)| (text(p), ganz(c)))
            .collect();
        konfusion.push((text(k), Wert::Abbild(zeile)));
    }
    Wert::abbild([
        ("n", ganz(n)),
        ("fehlend", ganz(fehlend)),
        ("ausserhalb_klassenmenge", ganz(ausserhalb)),
        ("abdeckung", anteil(n - fehlend, n)),
        ("genauigkeit", anteil(richtig, n)),
        ("makro_f1_fest6", Wert::Float(makro)),
        ("makro_f1_definiert", makro_definiert),
        ("klassen_definiert", ganz(definiert.len())),
        ("klassen_ohne_support", texte(ohne_support)),
        ("klassen_ohne_vorhersage", texte(ohne_vorhersage)),
        ("je_klasse", Wert::Abbild(je_klasse)),
        ("konfusion", Wert::Abbild(konfusion)),
    ])
}

/// Makro-F1 über die festen sechs Klassen (`klassen_kennzahlen(...)["makro_f1"]`) für eine Zeilenmenge.
pub fn makro_f1(zeilen: &[&Zeile], vorh: &Vorhersagen) -> f64 {
    crate::cv::makro::makro_f1_fest(zeilen.iter().map(|z| {
        (
            z.klasse.as_str(),
            vorh.get(&z.chunk_id).map(|v| v.klasse.as_str()),
        )
    }))
}

#[cfg(test)]
mod tests {
    use super::super::testdaten::satz;
    use super::*;

    #[test]
    fn zaehler_und_nicht_definierte_werte() {
        let (zeilen, vorh, _) = satz();
        let refs: Vec<&Zeile> = zeilen.iter().collect();
        let w = klassen_je_speicher(&refs, &vorh);
        assert_eq!(w.feld("n"), Some(&Wert::Int(6)));
        assert_eq!(w.feld("ausserhalb_klassenmenge"), Some(&Wert::Int(1)));
        assert_eq!(w.feld("abdeckung"), Some(&Wert::Float(1.0)));
        // Richtig: a#0, b#0, c#0; genauigkeit 3 von 6.
        assert_eq!(w.feld("genauigkeit"), Some(&Wert::Float(0.5)));
        let je = w.feld("je_klasse").unwrap();
        let generiert = je.feld("generiert").unwrap();
        // Goldklasse generiert, vorhergesagt unklar: Support 1, nichts vorhergesagt.
        assert_eq!(generiert.feld("precision"), Some(&Wert::Null));
        assert_eq!(generiert.feld("recall"), Some(&Wert::Float(0.0)));
        assert_eq!(generiert.feld("f1"), Some(&Wert::Float(0.0)));
        assert_eq!(
            w.feld("klassen_ohne_vorhersage"),
            Some(&texte(["konvertierung_schlecht", "generiert"]))
        );
        assert_eq!(
            w.feld("klassen_ohne_support"),
            Some(&texte(["konvertierung_schlecht"]))
        );
        assert_eq!(w.feld("klassen_definiert"), Some(&Wert::Int(5)));
        let leer = klassen_je_speicher(&[], &vorh);
        assert_eq!(leer.feld("makro_f1_definiert"), Some(&Wert::Null));
        assert_eq!(leer.feld("genauigkeit"), Some(&Wert::Null));
        assert_eq!(leer.feld("makro_f1_fest6"), Some(&Wert::Float(0.0)));
    }

    #[test]
    fn konfusion_nennt_nur_vorkommende_goldklassen_mit_sortierten_vorhersagen() {
        let (zeilen, vorh, _) = satz();
        let refs: Vec<&Zeile> = zeilen.iter().collect();
        let w = klassen_je_speicher(&refs, &vorh);
        let konfusion = w.feld("konfusion").unwrap();
        let Wert::Abbild(paare) = konfusion else {
            panic!("Abbild erwartet")
        };
        let namen: Vec<&str> = paare.iter().filter_map(|(k, _)| k.als_text()).collect();
        assert_eq!(
            namen,
            ["ok", "veraltet", "konflikt", "generiert", "duplikat"]
        );
        assert_eq!(
            konfusion.feld("ok"),
            Some(&Wert::abbild([
                ("ok", Wert::Int(1)),
                ("veraltet", Wert::Int(1))
            ]))
        );
        let ohne = klassen_je_speicher(&refs, &Vorhersagen::new());
        assert_eq!(ohne.feld("fehlend"), Some(&Wert::Int(6)));
        assert_eq!(ohne.feld("abdeckung"), Some(&Wert::Float(0.0)));
    }

    #[test]
    fn makro_stimmt_mit_dem_s1_ziel_ueberein() {
        let (zeilen, vorh, _) = satz();
        let refs: Vec<&Zeile> = zeilen.iter().collect();
        let w = klassen_je_speicher(&refs, &vorh);
        assert_eq!(
            w.feld("makro_f1_fest6"),
            Some(&Wert::Float(makro_f1(&refs, &vorh)))
        );
    }
}
