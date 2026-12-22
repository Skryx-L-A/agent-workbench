//! Modelle der V25-Klassifikatoren: multinomiale LR, Gradient-Boosting-Stumps und N1 (V26),
//! bitgleich zu `v25_ml.py` und `trainiere_n` aus `v26_verfahren.py`.
//!
//! Jede Fehlerrückgabe der Trainingsfunktionen bedeutet: Python würde hier eine Ausnahme werfen oder
//! die Zahlen laufen in einen Bereich, den die Nachbildung nicht deckt (Überlauf, NaN). Die
//! Python-Brücke rechnet dann mit dem Python-Original weiter, damit Ausnahmen gleich bleiben.

pub mod boosting;
pub mod daten;
pub mod lr;
pub mod modell;
pub mod parallel;
pub mod pruefstand;
pub mod skalierung;
mod vorbereitung;

/// Klassen in der Reihenfolge von `v25_ml.KLASSEN` (zugleich sortiert).
pub const KLASSEN: [&str; 6] = [
    "duplikat",
    "generiert",
    "konflikt",
    "konvertierung_schlecht",
    "ok",
    "veraltet",
];
pub const KLASSEN_ANZAHL: usize = KLASSEN.len();
pub const SCHEMA: &str = "v25-klassifikator-1";

/// Position einer Klasse in `KLASSEN`.
pub fn klasse_index(name: &str) -> Option<usize> {
    KLASSEN.iter().position(|k| *k == name)
}
