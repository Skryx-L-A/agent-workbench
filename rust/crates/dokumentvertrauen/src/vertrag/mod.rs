//! Gemeinsame Verträge: Fallformat des Prüfstands, f64 als IEEE-754-Hex und kanonisches JSON.

pub mod f64hex;
pub mod fall;
pub mod json;
pub mod wert;

use std::fmt;

/// Fehler der Verträge und der portierten Einheiten.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fehler(pub String);

impl Fehler {
    pub fn neu(text: impl Into<String>) -> Self {
        Self(text.into())
    }
}

impl fmt::Display for Fehler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Fehler {}

pub type Ergebnis<T> = Result<T, Fehler>;
