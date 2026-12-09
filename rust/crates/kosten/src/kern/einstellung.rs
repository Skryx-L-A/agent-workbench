//! The setting of the evaluation (contract `kosten-auswertung`, section 3.1).

use std::collections::{BTreeMap, BTreeSet};

use super::zeile::{kennung_ok, waehrung_ok};

/// The highest limit of a budget.
pub const GRENZE_MAX: u64 = 1_000_000_000_000_000;

/// The most budgets and the most entries of `kosten.kunden`.
pub const EINTRAEGE_MAX: usize = 256;

/// What a budget counts.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ziel {
    /// The lines of one project.
    Projekt(String),
    /// The lines of the projects that `kosten.kunden` gives to one customer.
    Kunde(String),
}

/// One entry of `kosten.budgets`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Budget {
    /// Project or customer.
    pub ziel: Ziel,
    /// The limit, 1 to [`GRENZE_MAX`], in 10^-`einheit` of the currency of `kosten.preise`.
    pub grenze: u64,
}

/// The fields the program reads: `kosten.auswertung`, `kosten.budgets`, `kosten.kunden` and the currency and unit of
/// `kosten.preise` (`None` when the value is `{}`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Einstellung {
    /// `kosten.auswertung`.
    pub an: bool,
    /// `kosten.budgets`.
    pub budgets: Vec<Budget>,
    /// `kosten.kunden`: project to customer.
    pub kunden: BTreeMap<String, String>,
    /// `waehrung` of `kosten.preise`.
    pub waehrung: Option<String>,
    /// `einheit` of `kosten.preise`.
    pub einheit: Option<u32>,
}

impl Einstellung {
    /// True when the setting keeps the bounds of the contract: currency and unit both set or both `None`, the unit at
    /// most 9, every key in key form, every limit from 1 to [`GRENZE_MAX`], at most [`EINTRAEGE_MAX`] budgets and
    /// customer entries, no budget twice. The loader checks the same; the program does not trust a second place.
    #[must_use]
    pub fn gueltig(&self) -> bool {
        let preise = match (&self.waehrung, self.einheit) {
            (None, None) => true,
            (Some(w), Some(e)) => waehrung_ok(w) && e <= 9,
            _ => false,
        };
        let ziele: BTreeSet<&Ziel> = self.budgets.iter().map(|b| &b.ziel).collect();
        preise
            && self.budgets.len() <= EINTRAEGE_MAX
            && ziele.len() == self.budgets.len()
            && self.budgets.iter().all(|b| {
                let (Ziel::Projekt(k) | Ziel::Kunde(k)) = &b.ziel;
                kennung_ok(k) && (1..=GRENZE_MAX).contains(&b.grenze)
            })
            && self.kunden.len() <= EINTRAEGE_MAX
            && self
                .kunden
                .iter()
                .all(|(p, k)| kennung_ok(p) && kennung_ok(k))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{Budget, EINTRAEGE_MAX, Einstellung, GRENZE_MAX, Ziel};

    fn grund() -> Einstellung {
        Einstellung {
            an: true,
            budgets: vec![Budget {
                ziel: Ziel::Projekt("p".to_owned()),
                grenze: 1,
            }],
            kunden: BTreeMap::from([("p".to_owned(), "k".to_owned())]),
            waehrung: Some("EUR".to_owned()),
            einheit: Some(9),
        }
    }

    #[test]
    fn gueltig_und_grenzen() {
        assert!(grund().gueltig());
        let mut e = grund();
        e.budgets[0].grenze = GRENZE_MAX;
        assert!(e.gueltig());
        e.budgets[0].grenze = GRENZE_MAX + 1;
        assert!(!e.gueltig());
        e.budgets[0].grenze = 0;
        assert!(!e.gueltig());
        let mut e = grund();
        e.einheit = Some(10);
        assert!(!e.gueltig());
        e.einheit = Some(0);
        assert!(e.gueltig());
        e.einheit = None;
        assert!(!e.gueltig());
        e.waehrung = None;
        assert!(e.gueltig());
        let mut e = grund();
        e.waehrung = Some("eur".to_owned());
        assert!(!e.gueltig());
        let mut e = grund();
        e.budgets[0].ziel = Ziel::Kunde("K".to_owned());
        assert!(!e.gueltig());
        let mut e = grund();
        e.budgets.push(e.budgets[0].clone());
        assert!(!e.gueltig());
        let mut e = grund();
        e.budgets.push(Budget {
            ziel: Ziel::Kunde("p".to_owned()),
            grenze: 1,
        });
        assert!(e.gueltig());
        let mut e = grund();
        e.kunden.insert("q".to_owned(), "ps_1".to_owned());
        assert!(!e.gueltig());
        let mut e = grund();
        e.kunden.insert("Q".to_owned(), "k".to_owned());
        assert!(!e.gueltig());
    }

    #[test]
    fn hoechstens_256() {
        let mut e = grund();
        e.budgets = (0..EINTRAEGE_MAX)
            .map(|n| Budget {
                ziel: Ziel::Projekt(format!("p{n}")),
                grenze: 1,
            })
            .collect();
        e.kunden = (0..EINTRAEGE_MAX)
            .map(|n| (format!("p{n}"), "k".to_owned()))
            .collect();
        assert!(e.gueltig());
        let mut mehr = e.clone();
        mehr.budgets.push(Budget {
            ziel: Ziel::Projekt("x".to_owned()),
            grenze: 1,
        });
        assert!(!mehr.gueltig());
        e.kunden.insert("x".to_owned(), "k".to_owned());
        assert!(!e.gueltig());
    }
}
