//! Schwellen der K1-Merkmale und die Gründe, die sie auslösen (`konvmerkmale.k1_gruende`).

use super::Wortliste;
use super::merkmale::{KOPFZEILE_WIEDERHOLUNGEN, merkmale};

pub const MOJIBAKE_MIN: f64 = 2.0;
pub const STEUERZEICHEN_JE_1000: f64 = 3.0;
pub const TRENNFRAGMENTE_MIN: f64 = 3.0;
pub const KOPFZEILE_ANTEIL: f64 = 0.15;
pub const TABELLE_ABWEICHUNG: f64 = 0.15;
pub const TABELLE_LEER: f64 = 0.5;
pub const UNBEKANNT_ANTEIL: f64 = 0.4;
pub const UNBEKANNT_MIN_WOERTER: usize = 20;

/// Namen der überschrittenen Schwellen (alle beginnen mit `k1_`), in fester Reihenfolge.
///
/// `schwelle(name, standard)` liefert den Standard oder den über S1 geladenen Wert.
pub fn k1_gruende(
    text: &str,
    wortliste: Option<&Wortliste>,
    schwelle: impl Fn(&str, f64) -> f64,
) -> Vec<&'static str> {
    let wiederholungen = schwelle(
        "K1_KOPFZEILE_WIEDERHOLUNGEN",
        KOPFZEILE_WIEDERHOLUNGEN as f64,
    )
    .trunc()
    .max(0.0);
    let m = merkmale(text, wortliste, wiederholungen as usize);
    let mut gruende = Vec::new();
    if m.mojibake as f64 >= schwelle("K1_MOJIBAKE_MIN", MOJIBAKE_MIN) {
        gruende.push("k1_mojibake");
    }
    if m.steuerzeichen_je_1000 >= schwelle("K1_STEUERZEICHEN_JE_1000", STEUERZEICHEN_JE_1000) {
        gruende.push("k1_steuerzeichen");
    }
    if m.trennfragmente as f64 >= schwelle("K1_TRENNFRAGMENTE_MIN", TRENNFRAGMENTE_MIN) {
        gruende.push("k1_trennfragmente");
    }
    if m.kopfzeile_anteil >= schwelle("K1_KOPFZEILE_ANTEIL", KOPFZEILE_ANTEIL) {
        gruende.push("k1_kopfzeile");
    }
    if m.tabelle_abweichung > schwelle("K1_TABELLE_ABWEICHUNG", TABELLE_ABWEICHUNG)
        || m.tabelle_leer > schwelle("K1_TABELLE_LEER", TABELLE_LEER)
    {
        gruende.push("k1_tabelle");
    }
    if let Some((anteil, n)) = m.unbekannt
        && n >= UNBEKANNT_MIN_WOERTER
        && anteil > schwelle("K1_UNBEKANNT_ANTEIL", UNBEKANNT_ANTEIL)
    {
        gruende.push("k1_unbekannte_woerter");
    }
    gruende
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schwellen_loesen_gruende_in_fester_reihenfolge_aus() {
        let text = "Ã©Ã¶ ab-\ncd\n";
        let standard = |_: &str, s: f64| s;
        assert_eq!(k1_gruende(text, None, standard), ["k1_mojibake"]);
        let streng = |name: &str, s: f64| if name == "K1_MOJIBAKE_MIN" { 3.0 } else { s };
        assert!(k1_gruende(text, None, streng).is_empty());
    }
}
