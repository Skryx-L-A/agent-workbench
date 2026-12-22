//! Strukturvergleich gegen ein vorhandenes Gegenstück (Hebel K3), wie `processors/vertrauen/struktur.py`.

use std::collections::HashMap;
use std::sync::LazyLock;

use super::schalter::Schalter;
use crate::python::text::{ist_dezimal, strip, teile_leerraum, zeilen};
use crate::text::regex::{Flags, Regex, zeichen};

const ZAHLEN_MIN: f64 = 2.0;
const ZAHLEN_ANTEIL: f64 = 0.2;
const ZELLEN_MIN: f64 = 3.0;
const ZELLEN_VERHAELTNIS: f64 = 0.8;
const ZEILEN_VERHAELTNIS: f64 = 0.5;
const WORT_VERHAELTNIS: f64 = 0.8;
const MIN_ZEILEN: usize = 5;
const MIN_ZELLEN: usize = 6;

static TRENNER: LazyLock<Regex> =
    LazyLock::new(|| Regex::mit_flags(r"^\|[\s:|-]+\|?$", Flags::KEINE).expect("festes Muster"));

/// `Counter(re.findall(r"\d+(?:[.,]\d+)*", text))`.
pub fn zahlen(text: &str) -> HashMap<&str, i64> {
    let mut zaehler = HashMap::new();
    let byte = |i: usize, z: &[(usize, char)]| z.get(i).map_or(text.len(), |p| p.0);
    let z: Vec<(usize, char)> = text.char_indices().collect();
    let mut i = 0;
    while i < z.len() {
        if !ist_dezimal(z[i].1) {
            i += 1;
            continue;
        }
        let start = i;
        while i < z.len() && ist_dezimal(z[i].1) {
            i += 1;
        }
        while i + 1 < z.len() && matches!(z[i].1, '.' | ',') && ist_dezimal(z[i + 1].1) {
            i += 1;
            while i < z.len() && ist_dezimal(z[i].1) {
                i += 1;
            }
        }
        *zaehler
            .entry(&text[byte(start, &z)..byte(i, &z)])
            .or_insert(0) += 1;
    }
    zaehler
}

/// Anzahl nichtleerer Tabellenzellen in Markdown-Tabellenzeilen (Trennzeilen zählen nicht).
fn zellen(text: &str) -> usize {
    let mut n = 0;
    for z in zeilen(text) {
        let z = strip(z);
        if z.starts_with('|') && TRENNER.beginnt_bei(&zeichen(z), 0).is_none() {
            n += z
                .trim_matches('|')
                .split('|')
                .filter(|c| !strip(c).is_empty())
                .count();
        }
    }
    n
}

fn nichtleere_zeilen(text: &str) -> usize {
    zeilen(text)
        .into_iter()
        .filter(|z| !strip(z).is_empty())
        .count()
}

/// `a - b` für Zähler: nur positive Differenzen, summiert.
fn differenz(a: &HashMap<&str, i64>, b: &HashMap<&str, i64>) -> i64 {
    a.iter()
        .map(|(k, n)| n - b.get(k).copied().unwrap_or(0))
        .filter(|d| *d > 0)
        .sum()
}

/// Gründe, warum `text` gegenüber `gegenstueck` strukturell Verlust zeigt (leere Liste: keiner).
pub fn verlust(text: &str, gegenstueck: &str, schalter: &Schalter) -> Vec<&'static str> {
    let s = |name: &str, standard: f64| schalter.schwelle(name, standard);
    let mut gruende = Vec::new();
    let (zt, zg) = (zahlen(text), zahlen(gegenstueck));
    let fehlt = differenz(&zg, &zt);
    let neu = differenz(&zt, &zg);
    let gesamt: i64 = zg.values().sum();
    if neu == 0
        && gesamt != 0
        && fehlt as f64 >= s("K3_ZAHLEN_MIN", ZAHLEN_MIN)
        && fehlt as f64 / gesamt as f64 >= s("K3_ZAHLEN_ANTEIL", ZAHLEN_ANTEIL)
    {
        gruende.push("k3_zahlenverlust");
    }
    let (za, zge) = (zellen(text), zellen(gegenstueck));
    if zge >= MIN_ZELLEN
        && (zge as f64 - za as f64) >= s("K3_ZELLEN_MIN", ZELLEN_MIN)
        && za as f64 <= ZELLEN_VERHAELTNIS * zge as f64
    {
        gruende.push("k3_zellenverlust");
    }
    let (la, lg) = (nichtleere_zeilen(text), nichtleere_zeilen(gegenstueck));
    let (woerter_a, woerter_g) = (
        teile_leerraum(text).count(),
        teile_leerraum(gegenstueck).count(),
    );
    if lg >= MIN_ZEILEN
        && la as f64 <= s("K3_ZEILEN_VERHAELTNIS", ZEILEN_VERHAELTNIS) * lg as f64
        && woerter_a as f64 <= WORT_VERHAELTNIS * woerter_g as f64
    {
        gruende.push("k3_zeilenverlust");
    }
    gruende
}
