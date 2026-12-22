//! Additive lexikalische und aussagenmaskierte Kandidatensuche ohne Embeddings (`v25_kandidaten.kandidaten`).

use std::collections::{BTreeMap, BTreeSet};

use rustc_hash::FxHashMap;

use super::kandidaten::{Bestand, Paar, Sammler, datei_von, gemeinsame_paare, herkunftslinien};
use super::schindeln::{Interner, Menge, jaccard};
use super::zusatz::{PaarId, bm25_kandidaten, entitaets_kandidaten, terme, titel_kandidaten};
use crate::python::gleitkomma::{max2, min2};
use crate::regeln::aussagen::maskiert;
use crate::regeln::dokument::Chunk;
use crate::vertrag::{Ergebnis, Fehler};

pub const PRO_CHUNK: usize = 8;
pub const BUDGET_FAKTOR: usize = 4;
const MAX_DF: usize = 80;

/// Punkte und Gründe der Paare, die zusätzlich zu den Basispaaren infrage kommen.
#[derive(Default)]
struct Vorschlaege {
    punkte: BTreeMap<PaarId, f64>,
    gruende: BTreeMap<PaarId, BTreeSet<&'static str>>,
}

impl Vorschlaege {
    fn add(&mut self, basis: &Sammler, wert: f64, paar: PaarId, grund: &'static str) {
        if basis.enthaelt(&paar) || datei_von(&paar.0) == datei_von(&paar.1) {
            return;
        }
        let punkte = self.punkte.entry(paar.clone()).or_insert(0.0);
        *punkte = max2(*punkte, wert);
        self.gruende.entry(paar).or_default().insert(grund);
    }
}

/// Unigramm-Mengen der aussagenmaskierten Texte, je Chunk in der Reihenfolge des Bestands.
fn maskierte_terme(bestand: &Bestand) -> Vec<Menge> {
    let mut intern = Interner::default();
    (0..bestand.chunks.len())
        .map(|nr| {
            let nummern: Vec<u32> = terme(&maskiert(&bestand.chunk(nr).text))
                .into_iter()
                .map(|t| intern.nummer(t))
                .collect();
            let mut menge = nummern;
            menge.sort_unstable();
            menge.dedup();
            menge
        })
        .collect()
}

/// Paare mit mindestens zwei gemeinsamen Termen und Jaccard ab 0,15, je Chunk die besten `pro_chunk`.
fn aussage_paare(
    bestand: &Bestand,
    terme_je: &[Menge],
    pro_chunk: usize,
    basis: &Sammler,
    vorschlaege: &mut Vorschlaege,
) {
    let mut je_chunk: BTreeMap<usize, Vec<(f64, usize, usize)>> = BTreeMap::new();
    gemeinsame_paare(bestand, terme_je, MAX_DF, |a, b, anzahl| {
        let wert = jaccard(&terme_je[a], &terme_je[b]);
        if anzahl >= 2 && wert >= 0.15 {
            je_chunk.entry(a).or_default().push((wert, a, b));
            je_chunk.entry(b).or_default().push((wert, a, b));
        }
    });
    for liste in je_chunk.values_mut() {
        liste.sort_by(|x, y| {
            let wert = y.0.partial_cmp(&x.0).unwrap_or(std::cmp::Ordering::Equal);
            wert.then((x.1, x.2).cmp(&(y.1, y.2)))
        });
        for &(wert, a, b) in liste.iter().take(pro_chunk) {
            let paar = (bestand.id(a).to_owned(), bestand.id(b).to_owned());
            vorschlaege.add(basis, wert, paar, "v25_aussage");
        }
    }
}

/// Je Chunk die drei ähnlichsten Chunks jeder anderen Fassung derselben Herkunftslinie.
fn linien_paare(
    bestand: &Bestand,
    terme_je: &[Menge],
    basis: &Sammler,
    vorschlaege: &mut Vorschlaege,
) -> Ergebnis<()> {
    let nr = |c: &Chunk| bestand.nach_id[c.chunk_id.as_str()];
    for fassungen in herkunftslinien(bestand)?.values() {
        for (i, da) in fassungen.iter().enumerate() {
            for db in &fassungen[i + 1..] {
                for (eigen, fremd) in [(da, db), (db, da)] {
                    for c in &eigen.chunks {
                        let nahe = |b: &Chunk| jaccard(&terme_je[nr(c)], &terme_je[nr(b)]);
                        let mut partner: Vec<&Chunk> = fremd.chunks.iter().collect();
                        partner.sort_by(|x, y| {
                            nahe(y)
                                .partial_cmp(&nahe(x))
                                .unwrap_or(std::cmp::Ordering::Equal)
                                .then(c.index.abs_diff(x.index).cmp(&c.index.abs_diff(y.index)))
                                .then_with(|| x.chunk_id.cmp(&y.chunk_id))
                        });
                        for b in partner.into_iter().take(3) {
                            let wert = nahe(b);
                            if wert >= 0.1 || c.index == b.index {
                                let (p, q) = if c.chunk_id <= b.chunk_id {
                                    (&c.chunk_id, &b.chunk_id)
                                } else {
                                    (&b.chunk_id, &c.chunk_id)
                                };
                                let paar = (p.clone(), q.clone());
                                vorschlaege.add(basis, max2(wert, 0.5), paar, "v25_linie");
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

/// Bewahrt alle Basispaare und fügt budgetierte Recall-Kandidaten hinzu.
///
/// Der Bestand muss mit `Bestand::sortiert` entstanden sein (Dokumente nach Datei, Chunks nach ID).
pub fn kandidaten_v25(
    bestand: &Bestand,
    basis: Vec<Paar>,
    pro_chunk: usize,
    budget_faktor: usize,
) -> Ergebnis<Vec<Paar>> {
    if pro_chunk < 1 || budget_faktor < 1 {
        return Err(Fehler::neu("ValueError: ungueltiges Kandidatenbudget"));
    }
    let mut sammler = Sammler::default();
    for p in basis {
        sammler.paare.insert((p.a.clone(), p.b.clone()), p);
    }
    let mut vorschlaege = Vorschlaege::default();
    for (wert, paar) in bm25_kandidaten(bestand, pro_chunk, 0.15, MAX_DF) {
        vorschlaege.add(&sammler, wert, paar, "v25_lexikalisch");
    }
    for (wert, paar) in titel_kandidaten(bestand, 0.35)? {
        vorschlaege.add(&sammler, wert, paar, "titel");
    }
    for (wert, paar) in entitaets_kandidaten(bestand, 1, MAX_DF, true) {
        vorschlaege.add(&sammler, min2(1.0, wert / 2.0), paar, "entitaet");
    }
    // Unigramme finden Paraphrasen auch ohne gemeinsame Dreiwort-Shingles.
    let terme_je = maskierte_terme(bestand);
    aussage_paare(bestand, &terme_je, pro_chunk, &sammler, &mut vorschlaege);
    linien_paare(bestand, &terme_je, &sammler, &mut vorschlaege)?;

    let Vorschlaege { punkte, gruende } = vorschlaege;
    let mut reihenfolge: Vec<(usize, f64, &PaarId)> = punkte
        .iter()
        .map(|(paar, &wert)| (gruende[paar].len(), wert, paar))
        .collect();
    reihenfolge.sort_by(|x, y| {
        y.0.cmp(&x.0)
            .then(y.1.partial_cmp(&x.1).unwrap_or(std::cmp::Ordering::Equal))
            .then_with(|| x.2.cmp(y.2))
    });
    let mut zaehler: FxHashMap<&str, usize> = FxHashMap::default();
    let mut budget = budget_faktor * bestand.chunks.len();
    for (_, _, paar) in reihenfolge {
        if budget == 0 {
            break;
        }
        let (a, b) = (paar.0.as_str(), paar.1.as_str());
        if [a, b]
            .iter()
            .any(|c| zaehler.get(c).copied().unwrap_or(0) >= pro_chunk)
        {
            continue;
        }
        let j = bestand.jaccard_ids(a, b);
        for grund in &gruende[paar] {
            sammler.add(a, b, grund, Some(j));
        }
        for c in [a, b] {
            *zaehler.entry(c).or_insert(0) += 1;
        }
        budget -= 1;
    }
    Ok(sammler.paare.into_values().collect())
}

#[cfg(test)]
mod tests {
    use super::super::kandidaten::testdokument;
    use super::*;

    #[test]
    fn umgestellte_woerter_finden_sich_ueber_die_maskierten_terme() {
        let docs = [
            testdokument("a.md", &["Sicherung laeuft taeglich nachts Backup"]),
            testdokument("b.md", &["Backup nachts taeglich laeuft Sicherung"]),
            testdokument("c.md", &["voellig anderer Inhalt hier"]),
        ];
        let (bestand, _) = Bestand::sortiert(&docs).unwrap();
        let basis = vec![Paar {
            a: "a.md#0".to_owned(),
            b: "c.md#0".to_owned(),
            gruende: BTreeSet::from(["hash"]),
            jaccard: 1.0,
            kosinus: Some(0.5),
        }];
        let paare = kandidaten_v25(&bestand, basis, PRO_CHUNK, BUDGET_FAKTOR).unwrap();
        let ids: Vec<_> = paare.iter().map(|p| (p.a.as_str(), p.b.as_str())).collect();
        assert_eq!(ids, [("a.md#0", "b.md#0"), ("a.md#0", "c.md#0")]);
        assert!(paare[0].gruende.contains("v25_aussage"));
        assert_eq!(paare[1].kosinus, Some(0.5));
        assert!(kandidaten_v25(&bestand, Vec::new(), 0, 1).is_err());
    }
}
