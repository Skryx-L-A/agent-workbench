//! The classes of the settings as the transition needs them (contract, section 3.1).
//!
//! `datentor::Vorgabe` keeps its fields private. The transition takes the class list, the default class and the customer
//! keys through its three read accessors `klassen()`, `vorgabestufe()` and `kunden()`.

use std::collections::BTreeSet;

/// The classes, the lowest first, the default class and the known customers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Klassen {
    /// The class keys, the lowest first; never empty. The last one is the highest class.
    pub liste: Vec<String>,
    /// The default class of the settings (`vorgabestufe`; without it the highest class).
    pub stufe: String,
    /// The customer keys of the settings.
    pub kunden: BTreeSet<String>,
}

impl Klassen {
    /// Takes the three parts from checked settings.
    #[must_use]
    pub fn aus_vorgabe(vorgabe: &datentor::Vorgabe) -> Self {
        Self {
            liste: vorgabe.klassen().to_vec(),
            stufe: vorgabe.vorgabestufe().to_owned(),
            kunden: vorgabe
                .kunden()
                .iter()
                .map(|k| k.schluessel.clone())
                .collect(),
        }
    }

    /// The position of a class, the lowest at 0; `None` if the settings do not know it.
    #[must_use]
    pub fn rang(&self, klasse: &str) -> Option<usize> {
        self.liste.iter().position(|k| k == klasse)
    }

    /// The position of a class for a comparison; a class the settings do not know ranks above the highest class (fail closed).
    #[must_use]
    pub fn rang_streng(&self, klasse: &str) -> usize {
        self.rang(klasse).unwrap_or(self.liste.len())
    }

    /// The highest class.
    #[must_use]
    pub fn hoechste(&self) -> &str {
        self.liste.last().map_or("", String::as_str)
    }
}
