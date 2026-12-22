//! Makro-F1 über die vorab festgelegten sechs Klassen, wie `qualitaet.klassen_kennzahlen(...)["makro_f1"]`.
//!
//! Das ist das Ziel der S1-Schwellensuche: es hängt nur von Gold und vorhergesagten Klassen ab.

use crate::python::gleitkomma::summe;

/// `qualitaet.KLASSEN_FEST` in dieser Reihenfolge; sie bestimmt die Summationsreihenfolge.
pub const KLASSEN_FEST: [&str; 6] = [
    "ok",
    "veraltet",
    "konflikt",
    "konvertierung_schlecht",
    "generiert",
    "duplikat",
];

fn fest_index(klasse: &str) -> Option<usize> {
    KLASSEN_FEST.iter().position(|k| *k == klasse)
}

/// Makro-F1 über `KLASSEN_FEST` für Paare aus Goldklasse und Vorhersage (`None` heißt: keine Vorhersage).
pub fn makro_f1_fest<'a>(paare: impl IntoIterator<Item = (&'a str, Option<&'a str>)>) -> f64 {
    let mut tp = [0_i64; 6];
    let mut fp = [0_i64; 6];
    let mut fn_ = [0_i64; 6];
    for (gold, vorhersage) in paare {
        let g = fest_index(gold);
        let v = vorhersage.and_then(fest_index);
        for k in 0..6 {
            match (g == Some(k), v == Some(k)) {
                (true, true) => tp[k] += 1,
                (false, true) => fp[k] += 1,
                (true, false) => fn_[k] += 1,
                (false, false) => {}
            }
        }
    }
    let f1: Vec<f64> = (0..6)
        .map(|k| {
            let p = if tp[k] + fp[k] != 0 {
                tp[k] as f64 / (tp[k] + fp[k]) as f64
            } else {
                0.0
            };
            let r = if tp[k] + fn_[k] != 0 {
                tp[k] as f64 / (tp[k] + fn_[k]) as f64
            } else {
                0.0
            };
            if p + r != 0.0 {
                2.0 * p * r / (p + r)
            } else {
                0.0
            }
        })
        .collect();
    summe(f1) / KLASSEN_FEST.len() as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makro_f1_zaehlt_fehlende_und_fremde_klassen_als_fehler() {
        let perfekt = KLASSEN_FEST.iter().map(|k| (*k, Some(*k)));
        assert_eq!(makro_f1_fest(perfekt), 1.0);
        assert_eq!(makro_f1_fest(std::iter::empty()), 0.0);
        let paare = [
            ("ok", Some("ok")),
            ("ok", None),
            ("veraltet", Some("unklar")),
            ("x", Some("ok")),
        ];
        // ok: tp 1, fp 1, fn 1 -> p = r = 0.5, f1 = 0.5; veraltet: fn 1 -> 0; Rest 0.
        assert_eq!(makro_f1_fest(paare), 0.5 / 6.0);
    }
}
