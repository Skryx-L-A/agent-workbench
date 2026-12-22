//! Schalterrahmen V24: benannte Regelschalter und Schwellen wie `processors/vertrauen/schalter.py`.

use std::collections::BTreeMap;

use crate::vertrag::{Ergebnis, Fehler};

pub const NAMEN: [&str; 13] = [
    "K1", "K2", "K3", "V1", "V2", "V3", "A1", "A2", "S1", "V1b", "V2b", "V3b", "D27",
];

/// Eingeschaltete Schalter und die über S1 geladenen Schwellen (je Lauf unveränderlich).
#[derive(Debug, Clone, Default)]
pub struct Schalter {
    an: Vec<&'static str>,
    schwellen: BTreeMap<String, f64>,
}

impl Schalter {
    /// Schaltet genau die genannten Schalter ein; unbekannte Namen sind ein Fehler.
    pub fn neu<'a>(namen: impl IntoIterator<Item = &'a str>) -> Ergebnis<Self> {
        let mut an = Vec::new();
        for name in namen {
            let bekannt = NAMEN
                .iter()
                .find(|n| **n == name)
                .ok_or_else(|| Fehler::neu(format!("Unbekannter Schalter: {name:?}")))?;
            an.push(*bekannt);
        }
        Ok(Self {
            an,
            schwellen: BTreeMap::new(),
        })
    }

    /// Setzt die Schwellen einer geprüften Schwellendatei (wirken nur mit S1).
    pub fn mit_schwellen(mut self, schwellen: BTreeMap<String, f64>) -> Self {
        self.schwellen = schwellen;
        self
    }

    pub fn aktiv(&self, name: &str) -> bool {
        self.an.contains(&name)
    }

    /// Liefert den Standardwert; mit S1 und geladener Schwellendatei den dort bestimmten Wert.
    pub fn schwelle(&self, name: &str, standard: f64) -> f64 {
        if self.aktiv("S1")
            && let Some(wert) = self.schwellen.get(name)
        {
            return *wert;
        }
        standard
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schwellen_wirken_nur_mit_s1() {
        let werte = BTreeMap::from([("A".to_owned(), 2.0)]);
        let ohne = Schalter::neu(["K1"]).unwrap().mit_schwellen(werte.clone());
        let mit = Schalter::neu(["S1"]).unwrap().mit_schwellen(werte);
        assert_eq!(
            (
                ohne.schwelle("A", 1.0),
                mit.schwelle("A", 1.0),
                mit.schwelle("B", 1.0)
            ),
            (1.0, 2.0, 1.0)
        );
        assert!(Schalter::neu(["X"]).is_err());
    }
}
