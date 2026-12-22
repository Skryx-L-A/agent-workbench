//! Wort-Shingles und Jaccard-Ähnlichkeit (`paare.shingles`, `paare.jaccard`) über internierte Mengen.

use std::collections::BTreeSet;

use rustc_hash::FxHashMap;

use crate::python::text::casefold;
use crate::text::klassen::ist_wort;

pub const SHINGLE_WOERTER: usize = 3;

/// Weist jedem verschiedenen Shingle eine Nummer zu; Mengen sind sortierte Nummernlisten.
#[derive(Default)]
pub struct Interner {
    nummern: FxHashMap<String, u32>,
}

impl Interner {
    pub fn nummer(&mut self, text: String) -> u32 {
        let n = self.nummern.len() as u32;
        *self.nummern.entry(text).or_insert(n)
    }
}

pub type Menge = Vec<u32>;

/// `_WORT.findall(text)` mit `\w+` auf bereits gefaltetem Text.
pub fn woerter(text: &str) -> Vec<&str> {
    let mut treffer = Vec::new();
    let mut start: Option<usize> = None;
    for (i, z) in text.char_indices() {
        match (ist_wort(z), start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                treffer.push(&text[s..i]);
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        treffer.push(&text[s..]);
    }
    treffer
}

fn menge(nummern: Vec<u32>) -> Menge {
    let mut m = nummern;
    m.sort_unstable();
    m.dedup();
    m
}

/// Die k-Wort-Fenster des gefalteten Textes als Texte (bei weniger Wörtern ein einziges Fenster).
fn fenster(text: &str, k: usize) -> Vec<String> {
    let gefaltet = casefold(text);
    let w = woerter(&gefaltet);
    if w.len() < k {
        return if w.is_empty() {
            Vec::new()
        } else {
            vec![w.join(" ")]
        };
    }
    w.windows(k).map(|f| f.join(" ")).collect()
}

fn nummern(fenster: Vec<String>, intern: &mut Interner) -> Menge {
    menge(fenster.into_iter().map(|f| intern.nummer(f)).collect())
}

/// `shingles(text, k)`: Menge der k-Wort-Fenster als Nummern.
pub fn shingles(text: &str, k: usize, intern: &mut Interner) -> Menge {
    nummern(fenster(text, k), intern)
}

/// `shingles(text, k)` als Mengen von Texten.
pub fn shingle_texte(text: &str, k: usize) -> BTreeSet<String> {
    fenster(text, k).into_iter().collect()
}

/// Die Shingles beider Texte als Texte und ihre Jaccard-Ähnlichkeit, wie sie der Regellauf rechnet.
pub fn shingles_und_jaccard(a: &str, b: &str) -> (BTreeSet<String>, BTreeSet<String>, f64) {
    let (fa, fb) = (fenster(a, SHINGLE_WOERTER), fenster(b, SHINGLE_WOERTER));
    let mut intern = Interner::default();
    let na = nummern(fa.clone(), &mut intern);
    let nb = nummern(fb.clone(), &mut intern);
    (
        fa.into_iter().collect(),
        fb.into_iter().collect(),
        jaccard(&na, &nb),
    )
}

fn schnitt_groesse(a: &[u32], b: &[u32]) -> usize {
    let (mut i, mut j, mut n) = (0, 0, 0);
    while i < a.len() && j < b.len() {
        match a[i].cmp(&b[j]) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => {
                n += 1;
                i += 1;
                j += 1;
            }
        }
    }
    n
}

/// `jaccard(s1, s2)`: Schnitt durch Vereinigung, 0 bei einer leeren Menge.
pub fn jaccard(a: &[u32], b: &[u32]) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let schnitt = schnitt_groesse(a, b);
    schnitt as f64 / (a.len() + b.len() - schnitt) as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shingles_und_jaccard() {
        let mut i = Interner::default();
        let a = shingles("Das ist ein kleiner Text", 3, &mut i);
        let b = shingles("das ist ein anderer Text", 3, &mut i);
        assert_eq!((a.len(), b.len()), (3, 3));
        assert_eq!(jaccard(&a, &b), 1.0 / 5.0);
        assert_eq!(shingles("ab cd", 3, &mut i).len(), 1);
        assert!(shingles("  ", 3, &mut i).is_empty());
        assert_eq!(jaccard(&[], &a), 0.0);
    }
}
