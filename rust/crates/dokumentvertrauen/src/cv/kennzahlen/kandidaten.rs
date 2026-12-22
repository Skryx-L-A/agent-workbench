//! `regelmessung.kandidaten_recall(rows, kandidaten)` mit `hybrid_qualitaet.gold_paare`: Anteil der
//! Gold-Paare (verschiedene Dateien), die die Kandidatenbildung geliefert hat.

use std::collections::{BTreeMap, HashMap, HashSet};

use super::{Zeile, anteil, ganz, text};
use crate::cv::datei_von;
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

/// Ein Gold-Paar als sortiertes Paar von Chunk-IDs.
fn sortiert<'a>(a: &'a str, b: &'a str) -> (&'a str, &'a str) {
    if a <= b { (a, b) } else { (b, a) }
}

/// Klasse je Gold-Paar in der Einfügereihenfolge von `gold_paare`; ein wiederholtes Paar behält seine Stelle
/// und bekommt die zuletzt zugewiesene Klasse.
pub fn gold_paare<'a>(zeilen: &[&'a Zeile]) -> Ergebnis<Vec<((&'a str, &'a str), &'a str)>> {
    let ids: HashMap<&str, &Zeile> = zeilen.iter().map(|z| (z.chunk_id.as_str(), *z)).collect();
    let mut gold: Vec<((&str, &str), &str)> = Vec::new();
    let mut stelle: HashMap<(&str, &str), usize> = HashMap::new();
    for w in zeilen {
        if w.rolle == "distraktor" {
            continue;
        }
        for b in &w.bezug {
            if !ids.contains_key(b.as_str()) || datei_von(b) == datei_von(&w.chunk_id) {
                continue;
            }
            let (a, c) = sortiert(&w.chunk_id, b);
            let primaer = if ids[a].rolle == "primaer" {
                Some(a)
            } else if ids[c].rolle == "primaer" {
                Some(c)
            } else {
                None
            };
            let referenz = match primaer {
                Some(p) if !p.is_empty() => ids[p],
                _ => ids[c],
            };
            if !referenz.szenario_vorhanden {
                return Err(Fehler::neu("KeyError: szenario_id"));
            }
            match stelle.get(&(a, c)) {
                Some(&i) => gold[i].1 = referenz.klasse.as_str(),
                None => {
                    stelle.insert((a, c), gold.len());
                    gold.push(((a, c), referenz.klasse.as_str()));
                }
            }
        }
    }
    Ok(gold)
}

/// `kandidaten_recall(rows, kandidaten)`; `kandidaten` sind die Paare `(a, b)` der Kandidatenbildung.
pub fn kandidaten_recall(zeilen: &[&Zeile], kandidaten: &[(&str, &str)]) -> Ergebnis<Wert> {
    let gold = gold_paare(zeilen)?;
    let kand: HashSet<(&str, &str)> = kandidaten.iter().map(|(a, b)| sortiert(a, b)).collect();
    let mut je_klasse: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    let mut gefunden = 0;
    for (paar, klasse) in &gold {
        let eintrag = je_klasse.entry(klasse).or_default();
        eintrag.0 += 1;
        let drin = kand.contains(paar);
        eintrag.1 += usize::from(drin);
        gefunden += usize::from(drin);
    }
    let je = je_klasse
        .into_iter()
        .map(|(k, (a, b))| {
            let d = Wert::abbild([
                ("gold_paare", ganz(a)),
                ("kandidat", ganz(b)),
                ("recall", anteil(b, a)),
            ]);
            (text(k), d)
        })
        .collect();
    Ok(Wert::abbild([
        ("gold_paare", ganz(gold.len())),
        ("kandidat", ganz(gefunden)),
        ("recall", anteil(gefunden, gold.len())),
        ("je_klasse", Wert::Abbild(je)),
    ]))
}

#[cfg(test)]
mod tests {
    use super::super::testdaten::zeile;
    use super::*;

    fn mit_bezug(mut z: Zeile, bezug: &[&str]) -> Zeile {
        z.bezug = bezug.iter().map(|b| (*b).to_owned()).collect();
        z
    }

    #[test]
    fn gold_paare_nur_zwischen_dateien_ohne_distraktoren() {
        let zeilen = [
            mit_bezug(
                zeile("a.md#0", "f", "veraltet", "primaer", None),
                &["b.md#0", "a.md#1", "x"],
            ),
            zeile("a.md#1", "f", "ok", "partner", None),
            mit_bezug(
                zeile("b.md#0", "f", "konflikt", "partner", None),
                &["a.md#0"],
            ),
            mit_bezug(zeile("c.md#0", "f", "ok", "distraktor", None), &["a.md#0"]),
        ];
        let refs: Vec<&Zeile> = zeilen.iter().collect();
        let gold = gold_paare(&refs).unwrap();
        // Das Paar (a#0, b#0) kommt von beiden Seiten vor; die Primärzeile a#0 bestimmt die Klasse.
        assert_eq!(gold, [(("a.md#0", "b.md#0"), "veraltet")]);
        let w = kandidaten_recall(&refs, &[("b.md#0", "a.md#0")]).unwrap();
        assert_eq!(w.feld("gold_paare"), Some(&Wert::Int(1)));
        assert_eq!(w.feld("recall"), Some(&Wert::Float(1.0)));
        let leer = kandidaten_recall(&refs, &[]).unwrap();
        assert_eq!(leer.feld("kandidat"), Some(&Wert::Int(0)));
        assert_eq!(
            leer.feld("je_klasse")
                .and_then(|j| j.feld("veraltet"))
                .and_then(|v| v.feld("recall")),
            Some(&Wert::Float(0.0))
        );
        assert_eq!(
            kandidaten_recall(&[], &[]).unwrap().feld("recall"),
            Some(&Wert::Null)
        );
    }

    #[test]
    fn fehlende_szenario_id_der_referenzzeile_ist_ein_fehler() {
        let mut ohne = zeile("a.md#0", "f", "veraltet", "primaer", None);
        ohne.szenario_vorhanden = false;
        let zeilen = [
            mit_bezug(ohne, &["b.md#0"]),
            zeile("b.md#0", "f", "ok", "partner", None),
        ];
        let refs: Vec<&Zeile> = zeilen.iter().collect();
        assert!(gold_paare(&refs).is_err());
    }

    #[test]
    fn wiederholtes_paar_behaelt_die_stelle_und_die_letzte_klasse() {
        let zeilen = [
            mit_bezug(
                zeile("a.md#0", "f", "veraltet", "partner", None),
                &["b.md#0"],
            ),
            mit_bezug(
                zeile("b.md#0", "f", "konflikt", "partner", None),
                &["a.md#0", "c.md#0"],
            ),
            zeile("c.md#0", "f", "ok", "partner", None),
        ];
        let refs: Vec<&Zeile> = zeilen.iter().collect();
        let gold = gold_paare(&refs).unwrap();
        // Ohne Primärzeile gilt die Klasse der größeren ID (`ids[c]`).
        assert_eq!(gold[0], (("a.md#0", "b.md#0"), "konflikt"));
        assert_eq!(gold[1], (("b.md#0", "c.md#0"), "ok"));
    }
}
