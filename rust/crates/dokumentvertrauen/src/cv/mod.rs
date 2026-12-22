//! CV3-Blätter (Paket G): Familien-Folds und Partition, Familien-Bootstrap mit der Nachbildung von
//! `random.Random`, Makro-F1, das S1-Schwellenraster samt Koordinatenabstieg und der S1-Block (Stufe 2),
//! die Kennzahlen, der ganze Fold-Speicher-Block `v27_cv._messe_speicher` (`block`, Stufe 5) und der ganze
//! integrierte Lauf `v27_cv.messe` (`lauf`, Stufe 6).
//!
//! Die ersten Blätter hängen nur von Gold, Vorhersagen und Zufallszahlen ab, nicht vom Regellauf. Python-Quellen:
//! `evaluation/messung/v25_cv.py` (`familien_folds`), `v27_cv.py` (`_partition`, `_messe_speicher`), `v26_cv.py`
//! (`familien_vergleiche`), `qualitaet.py` (`intervall`, `klassen_kennzahlen`) und `schwellensuche.py`
//! (`katalog`, `optimiere`). Fehlerrückgaben (`Err`) bedeuten: Python würde eine Ausnahme werfen oder die
//! Eingabe liegt außerhalb dessen, was die Nachbildung abdeckt. Die Brücke gibt dann `None` zurück.

pub mod block;
pub mod bootstrap;
pub mod folds;
pub mod kennzahlen;
pub mod lauf;
pub mod makro;
pub mod pruefstand;
pub mod s1;
pub mod s1_lauf;
pub mod zufall;

use crate::vertrag::wert::Wert;

/// Eine Zahl, die Python als `int` oder `float` führt; der Typ bleibt beim Export erhalten.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Zahl {
    Int(i64),
    Float(f64),
}

impl Zahl {
    pub fn als_f64(self) -> f64 {
        match self {
            Zahl::Int(i) => i as f64,
            Zahl::Float(x) => x,
        }
    }

    /// Zahlengleichheit wie in Python (`2 == 2.0`).
    pub fn gleich(self, andere: Zahl) -> bool {
        match (self, andere) {
            (Zahl::Int(a), Zahl::Int(b)) => a == b,
            (a, b) => a.als_f64() == b.als_f64(),
        }
    }

    pub fn als_wert(self) -> Wert {
        match self {
            Zahl::Int(i) => Wert::Int(i),
            Zahl::Float(x) => Wert::Float(x),
        }
    }
}

/// `rm.datei_von(chunk_id)`: alles vor dem letzten `#`.
pub fn datei_von(chunk_id: &str) -> &str {
    chunk_id
        .rsplit_once('#')
        .map_or(chunk_id, |(datei, _)| datei)
}
