//! Kandidatenpaare über Hash, Textähnlichkeit und Herkunftslinie (`paare.kandidaten` ohne Embedding-Quelle).
//!
//! Die zusätzlichen Quellen V3 und V3b stehen in `zusatz`, die Erweiterung V25 in `v25`.

use std::collections::{BTreeMap, BTreeSet};

use rustc_hash::FxHashMap;

use super::normalisierung::norm_hash;
use super::schindeln::{Interner, Menge, SHINGLE_WOERTER, jaccard, shingles};
use super::zusatz::{paare_zusaetzlich, paare_zusaetzlich_b};
use crate::regeln::dokument::{Chunk, Dokument, wahr};
use crate::regeln::schalter::Schalter;
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

pub const JACCARD_SCHWELLE: f64 = 0.3;
pub const MAX_DOKUMENTFREQUENZ: usize = 50;

/// Alle Gründe, die ein Kandidatenpaar tragen kann (`paare.Sammler.add`, `v25_kandidaten`).
pub const GRUENDE: [&str; 11] = [
    "hash",
    "jaccard",
    "linie",
    "bm25",
    "titel",
    "entitaet",
    "v3b",
    "embedding",
    "v25_lexikalisch",
    "v25_aussage",
    "v25_linie",
];

#[derive(Debug, Clone, PartialEq)]
pub struct Paar {
    pub a: String,
    pub b: String,
    pub gruende: BTreeSet<&'static str>,
    pub jaccard: f64,
    pub kosinus: Option<f64>,
}

impl Paar {
    /// Aus `asdict(Paar)`: `a`, `b`, `gruende` (Menge), `jaccard`, `kosinus`.
    pub fn aus_wert(w: &Wert) -> Ergebnis<Paar> {
        let fehler = |t: &str| Fehler::neu(format!("Paar: {t}"));
        let text = |n: &str| {
            w.feld(n)
                .and_then(Wert::als_text)
                .map(str::to_owned)
                .ok_or_else(|| fehler(n))
        };
        let gruende = match w.feld("gruende") {
            Some(Wert::Menge(l) | Wert::Liste(l) | Wert::Tupel(l)) => l
                .iter()
                .map(|g| {
                    g.als_text()
                        .and_then(|t| GRUENDE.iter().find(|n| **n == t).copied())
                        .ok_or_else(|| fehler("Grund"))
                })
                .collect::<Ergebnis<BTreeSet<_>>>()?,
            _ => return Err(fehler("gruende")),
        };
        let zahl = |x: &Wert| match x {
            Wert::Float(f) => Some(*f),
            Wert::Int(i) => Some(*i as f64),
            _ => None,
        };
        Ok(Paar {
            a: text("a")?,
            b: text("b")?,
            gruende,
            jaccard: w
                .feld("jaccard")
                .and_then(zahl)
                .ok_or_else(|| fehler("jaccard"))?,
            kosinus: w.feld("kosinus").and_then(zahl),
        })
    }
    /// Wie `asdict(Paar)` im Wertemodell des Prüfstands.
    pub fn als_wert(&self) -> Wert {
        let gruende = self
            .gruende
            .iter()
            .map(|g| Wert::Text((*g).to_owned()))
            .collect();
        Wert::abbild([
            ("a", Wert::Text(self.a.clone())),
            ("b", Wert::Text(self.b.clone())),
            ("gruende", Wert::Menge(gruende)),
            ("jaccard", Wert::Float(self.jaccard)),
            ("kosinus", self.kosinus.map_or(Wert::Null, Wert::Float)),
        ])
    }
}

/// `chunk_id.rsplit("#", 1)[0]`.
pub fn datei_von(chunk_id: &str) -> &str {
    chunk_id
        .rsplit_once('#')
        .map_or(chunk_id, |(datei, _)| datei)
}

/// Chunks aller Dokumente in der Reihenfolge der Auswahl samt Shingles.
pub struct Bestand<'a> {
    pub dokumente: Vec<&'a Dokument>,
    pub chunks: Vec<(&'a Dokument, usize)>,
    pub mengen: Vec<Menge>,
    pub nach_id: FxHashMap<&'a str, usize>,
}

impl<'a> Bestand<'a> {
    /// Dokumente und Chunks in der gegebenen Reihenfolge.
    /// Liefert zugleich den Interner, den spätere Shingles (maskierte Texte) mitbenutzen müssen.
    pub fn neu(dokumente: &'a [Dokument]) -> Ergebnis<(Self, Interner)> {
        Self::aus_dokumenten(dokumente.iter().collect(), false)
    }

    /// Dokumente nach Dateiname und Chunks nach Chunk-ID sortiert (`v25_kandidaten.kandidaten`).
    pub fn sortiert(dokumente: &'a [Dokument]) -> Ergebnis<(Self, Interner)> {
        let mut dokumente: Vec<&Dokument> = dokumente.iter().collect();
        dokumente.sort_by(|a, b| a.datei.cmp(&b.datei));
        Self::aus_dokumenten(dokumente, true)
    }

    fn aus_dokumenten(
        dokumente: Vec<&'a Dokument>,
        nach_chunk_id: bool,
    ) -> Ergebnis<(Self, Interner)> {
        let mut chunks: Vec<(&Dokument, usize)> = dokumente
            .iter()
            .flat_map(|d| (0..d.chunks.len()).map(move |i| (*d, i)))
            .collect();
        if nach_chunk_id {
            chunks.sort_by(|x, y| x.0.chunks[x.1].chunk_id.cmp(&y.0.chunks[y.1].chunk_id));
        }
        let mut nach_id = FxHashMap::default();
        let mut intern = Interner::default();
        let mut mengen = Vec::with_capacity(chunks.len());
        for (nr, (d, i)) in chunks.iter().enumerate() {
            let c = &d.chunks[*i];
            if nach_id.insert(c.chunk_id.as_str(), nr).is_some() {
                return Err(Fehler::neu("doppelte chunk_id"));
            }
            mengen.push(shingles(&c.text, SHINGLE_WOERTER, &mut intern));
        }
        Ok((
            Self {
                dokumente,
                chunks,
                mengen,
                nach_id,
            },
            intern,
        ))
    }

    pub fn chunk(&self, nr: usize) -> &'a Chunk {
        let (d, i) = self.chunks[nr];
        &d.chunks[i]
    }

    pub fn id(&self, nr: usize) -> &'a str {
        &self.chunk(nr).chunk_id
    }

    pub(super) fn jaccard_ids(&self, a: &str, b: &str) -> f64 {
        jaccard(&self.mengen[self.nach_id[a]], &self.mengen[self.nach_id[b]])
    }
}

#[derive(Default)]
pub(super) struct Sammler {
    pub(super) paare: BTreeMap<(String, String), Paar>,
}

impl Sammler {
    pub(super) fn add(&mut self, a: &str, b: &str, grund: &'static str, jaccard: Option<f64>) {
        if a == b {
            return;
        }
        let (a, b) = if a <= b { (a, b) } else { (b, a) };
        let p = self
            .paare
            .entry((a.to_owned(), b.to_owned()))
            .or_insert_with(|| Paar {
                a: a.to_owned(),
                b: b.to_owned(),
                gruende: BTreeSet::new(),
                jaccard: 0.0,
                kosinus: None,
            });
        p.gruende.insert(grund);
        if let Some(j) = jaccard {
            p.jaccard = j;
        }
    }

    pub(super) fn enthaelt(&self, paar: &(String, String)) -> bool {
        self.paare.contains_key(paar)
    }
}

pub(super) fn sortiert<'a>(a: &'a str, b: &'a str) -> (&'a str, &'a str) {
    if a <= b { (a, b) } else { (b, a) }
}
fn paare_hash(bestand: &Bestand, sammler: &mut Sammler, sicher: bool) {
    let mut gruppen: FxHashMap<String, Vec<usize>> = FxHashMap::default();
    for nr in 0..bestand.chunks.len() {
        gruppen
            .entry(norm_hash(&bestand.chunk(nr).text, sicher))
            .or_default()
            .push(nr);
    }
    for ids in gruppen.values() {
        for (i, &a) in ids.iter().enumerate() {
            for &b in &ids[i + 1..] {
                let (ida, idb) = (bestand.id(a), bestand.id(b));
                if datei_von(ida) != datei_von(idb) {
                    sammler.add(ida, idb, "hash", Some(1.0));
                }
            }
        }
    }
}

/// Nummer der Datei je Chunk (gleiche Datei, gleiche Nummer).
fn datei_nummern(bestand: &Bestand) -> Vec<u32> {
    let mut nummern: FxHashMap<&str, u32> = FxHashMap::default();
    (0..bestand.chunks.len())
        .map(|nr| {
            let neu = nummern.len() as u32;
            *nummern.entry(datei_von(bestand.id(nr))).or_insert(neu)
        })
        .collect()
}

/// Ruft `je_paar(a, b, anzahl)` für jedes Chunk-Paar `a < b` aus verschiedenen Dateien, das mindestens einen
/// Eintrag der Mengen teilt; `anzahl` ist die Zahl der gemeinsamen Einträge. Einträge, die in mehr als
/// `max_df` Chunks vorkommen, zählen nicht.
pub(super) fn gemeinsame_paare(
    bestand: &Bestand,
    mengen: &[Menge],
    max_df: usize,
    mut je_paar: impl FnMut(usize, usize, usize),
) {
    let groesse = mengen
        .iter()
        .filter_map(|m| m.last())
        .max()
        .map_or(0, |m| *m as usize + 1);
    let mut index: Vec<Vec<usize>> = vec![Vec::new(); groesse];
    for (nr, menge) in mengen.iter().enumerate() {
        for &eintrag in menge {
            index[eintrag as usize].push(nr);
        }
    }
    let dateien = datei_nummern(bestand);
    let mut zaehler = vec![0usize; mengen.len()];
    let mut beruehrt: Vec<usize> = Vec::new();
    for (a, menge) in mengen.iter().enumerate() {
        for &eintrag in menge {
            let ids = &index[eintrag as usize];
            if ids.len() > max_df {
                continue;
            }
            for &b in &ids[ids.partition_point(|&x| x <= a)..] {
                if dateien[a] != dateien[b] {
                    if zaehler[b] == 0 {
                        beruehrt.push(b);
                    }
                    zaehler[b] += 1;
                }
            }
        }
        for b in beruehrt.drain(..) {
            je_paar(a, b, std::mem::take(&mut zaehler[b]));
        }
    }
}

fn paare_jaccard(bestand: &Bestand, sammler: &mut Sammler, schwelle: f64) {
    gemeinsame_paare(bestand, &bestand.mengen, MAX_DOKUMENTFREQUENZ, |a, b, _| {
        let j = jaccard(&bestand.mengen[a], &bestand.mengen[b]);
        if j >= schwelle {
            sammler.add(bestand.id(a), bestand.id(b), "jaccard", Some(j));
        }
    });
}

/// Dokumente je belegter Quellen-ID, nach Quellen-ID sortiert; eine Quellen-ID muss Text sein.
pub(super) fn herkunftslinien<'a>(
    bestand: &Bestand<'a>,
) -> Ergebnis<BTreeMap<&'a str, Vec<&'a Dokument>>> {
    let mut linien: BTreeMap<&str, Vec<&Dokument>> = BTreeMap::new();
    for d in &bestand.dokumente {
        match d.h("quelle_id") {
            Some(Wert::Text(q)) if !q.is_empty() => linien.entry(q).or_default().push(d),
            Some(w) if wahr(w) => return Err(Fehler::neu("TypeError: quelle_id muss Text sein")),
            _ => {}
        }
    }
    Ok(linien)
}

/// Findet je Chunk das ähnlichste Gegenstück in jeder anderen Fassung derselben Herkunftslinie.
fn paare_linie(bestand: &Bestand, sammler: &mut Sammler) -> Ergebnis<()> {
    for fassungen in herkunftslinien(bestand)?.values() {
        if fassungen.len() < 2 {
            continue;
        }
        for (i, d1) in fassungen.iter().enumerate() {
            for d2 in &fassungen[i + 1..] {
                for c in &d1.chunks {
                    let mut bester: Option<(&str, f64)> = None;
                    for x in &d2.chunks {
                        let j = bestand.jaccard_ids(&c.chunk_id, &x.chunk_id);
                        if bester.is_none_or(|(_, bj)| j > bj) {
                            bester = Some((&x.chunk_id, j));
                        }
                    }
                    let Some((mut id, j)) = bester else { continue };
                    if j == 0.0 {
                        let n = d2.chunks.len() as i64;
                        if c.index < n {
                            let idx = if c.index < 0 { c.index + n } else { c.index };
                            id = &d2
                                .chunks
                                .get(usize::try_from(idx).map_err(|_| Fehler::neu("IndexError"))?)
                                .ok_or_else(|| Fehler::neu("IndexError"))?
                                .chunk_id;
                        }
                    }
                    sammler.add(&c.chunk_id, id, "linie", Some(j));
                }
            }
        }
    }
    Ok(())
}

/// Wie `paare.kandidaten(dokumente, jaccard_schwelle=...)` ohne Embedding-Quelle; sortiert nach (a, b).
///
/// Ohne `jaccard_schwelle` gilt `JACCARD_SCHWELLE` aus dem Schalterrahmen.
pub fn kandidaten(
    bestand: &Bestand,
    schalter: &Schalter,
    jaccard_schwelle: Option<f64>,
) -> Ergebnis<Vec<Paar>> {
    let schwelle =
        jaccard_schwelle.unwrap_or_else(|| schalter.schwelle("JACCARD_SCHWELLE", JACCARD_SCHWELLE));
    let sicher = schalter.aktiv("D27");
    let mut sammler = Sammler::default();
    paare_hash(bestand, &mut sammler, sicher);
    paare_jaccard(bestand, &mut sammler, schwelle);
    paare_linie(bestand, &mut sammler)?;
    if schalter.aktiv("V3b") {
        paare_zusaetzlich_b(bestand, &mut sammler, schalter)?;
    } else if schalter.aktiv("V3") {
        paare_zusaetzlich(bestand, &mut sammler, schalter)?;
    }
    Ok(sammler.paare.into_values().collect())
}

#[cfg(test)]
pub(super) fn testdokument(datei: &str, texte: &[&str]) -> Dokument {
    let chunks = texte
        .iter()
        .enumerate()
        .map(|(i, text)| Chunk {
            chunk_id: format!("{datei}#{i}"),
            datei: datei.to_owned(),
            index: i as i64,
            text: (*text).to_owned(),
        })
        .collect();
    Dokument {
        datei: datei.to_owned(),
        chunks,
        herkunft: Wert::Abbild(Vec::new()),
        konvertierung: Wert::Abbild(Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paare_gibt_es_nur_zwischen_verschiedenen_dateien() {
        let gleich = "eins zwei drei vier fuenf sechs";
        let docs = [
            testdokument("a.md", &[gleich, gleich]),
            testdokument("b.md", &[gleich]),
            testdokument("c.md", &["ganz anderer Text ohne Bezug"]),
        ];
        let (bestand, _) = Bestand::neu(&docs).unwrap();
        let paare = kandidaten(&bestand, &Schalter::default(), None).unwrap();
        let ids: Vec<_> = paare.iter().map(|p| (p.a.as_str(), p.b.as_str())).collect();
        assert_eq!(ids, [("a.md#0", "b.md#0"), ("a.md#1", "b.md#0")]);
        assert_eq!(paare[0].gruende, BTreeSet::from(["hash", "jaccard"]));
        assert_eq!(paare[0].jaccard, 1.0);
    }

    #[test]
    fn doppelte_chunk_id_wird_abgelehnt() {
        let docs = [
            testdokument("a.md", &["x y z"]),
            testdokument("a.md", &["x y z"]),
        ];
        assert!(Bestand::neu(&docs).is_err());
    }

    #[test]
    fn gemeinsame_paare_zaehlt_und_ueberspringt_haeufige_eintraege() {
        let docs = [
            testdokument("a.md", &["a", "b"]),
            testdokument("b.md", &["c"]),
            testdokument("c.md", &["d"]),
        ];
        let (bestand, _) = Bestand::neu(&docs).unwrap();
        // Eintrag 0 steht in allen vier Chunks, Eintrag 1 nur in Chunks derselben Datei.
        let mengen: Vec<Menge> = vec![vec![0, 1], vec![0, 1, 2], vec![0, 2], vec![0]];
        let sammle = |max_df| {
            let mut gefunden = Vec::new();
            gemeinsame_paare(&bestand, &mengen, max_df, |a, b, n| {
                gefunden.push((a, b, n))
            });
            gefunden.sort_unstable();
            gefunden
        };
        assert_eq!(sammle(3), [(1, 2, 1)]);
        assert_eq!(
            sammle(4),
            [(0, 2, 1), (0, 3, 1), (1, 2, 2), (1, 3, 1), (2, 3, 1)]
        );
    }
}
