//! The running sum of the budgets (contract `kosten-auswertung`, sections 7 and 15.1): one type for the command and for
//! the watch in operation, so there is no second calculation.
//!
//! [`Budgetlauf`] holds per budget and month the running sum in one unit and whether the warning was given. Each step
//! takes one counted line with its amount in that unit and hands back the warnings of this line, in the order of the
//! budgets (project budgets before customer budgets, then by key).

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::aufruf::Monat;
use super::einstellung::{Einstellung, Ziel};
use super::rechnung::{faktor, kunde};
use super::zeile::Satz;

/// One warning: the budget, its limit, the month, the running sum after the line and the place of the line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warnung {
    /// Project or customer.
    pub ziel: Ziel,
    /// The limit in the unit of the run.
    pub grenze: u128,
    /// The month of the line.
    pub monat: Monat,
    /// The running sum of the month after the line, in the unit of the run.
    pub summe: u128,
    /// The file of the line, without folder.
    pub datei: String,
    /// The line inside the file.
    pub zeile: u64,
    /// The field `zeit` of the line.
    pub zeit: String,
}

impl Warnung {
    /// The warning in the form of section 7.
    #[must_use]
    pub fn json(&self) -> Value {
        let (p, k) = ziel_felder(&self.ziel);
        json!({"code": "ka.budget_ueberschritten", "datei": self.datei, "grenze": self.grenze.to_string(),
            "kunde": k, "monat": self.monat.text(), "projekt": p, "summe": self.summe.to_string(),
            "zeile": self.zeile, "zeit": self.zeit})
    }
}

/// The fields `projekt` and `kunde` of a budget: one is set, the other `null`.
#[must_use]
pub fn ziel_felder(ziel: &Ziel) -> (Value, Value) {
    match ziel {
        Ziel::Projekt(p) => (json!(p), Value::Null),
        Ziel::Kunde(k) => (Value::Null, json!(k)),
    }
}

/// The sum of one month of one budget and whether it warned.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Monatsstand {
    summe: u128,
    gewarnt: bool,
}

/// One budget with its limit in the unit of the run.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Eintrag {
    ziel: Ziel,
    grenze: u128,
    monate: BTreeMap<Monat, Monatsstand>,
}

/// The running sums of all budgets of a setting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Budgetlauf {
    eintraege: Vec<Eintrag>,
}

impl Budgetlauf {
    /// The budgets of `einstellung` with their limits lifted into the unit `e`. Without `e` the unit of
    /// `kosten.preise` stays; without that the unit is 0.
    #[must_use]
    pub fn neu(einstellung: &Einstellung, e: Option<u32>) -> Self {
        let preis_e = einstellung.einheit.unwrap_or(0);
        let mut eintraege: Vec<Eintrag> = einstellung
            .budgets
            .iter()
            .map(|b| Eintrag {
                ziel: b.ziel.clone(),
                grenze: u128::from(b.grenze) * faktor(preis_e, e.unwrap_or(preis_e)),
                monate: BTreeMap::new(),
            })
            .collect();
        eintraege.sort_by(|a, b| a.ziel.cmp(&b.ziel));
        Self { eintraege }
    }

    /// Adds the line `satz` with its amount `betrag` (in the unit of the run) to every budget it belongs to and hands
    /// back the warnings of this line. A warning comes at the first line after which the sum of the month is greater
    /// than the limit, once per budget and month; equal to the limit is no excess.
    pub fn schritt(
        &mut self,
        einstellung: &Einstellung,
        satz: &Satz,
        betrag: u128,
    ) -> Vec<Warnung> {
        let projekt = satz.projekt.as_deref();
        let mut warnungen = Vec::new();
        for eintrag in &mut self.eintraege {
            let trifft = match &eintrag.ziel {
                Ziel::Projekt(p) => projekt == Some(p.as_str()),
                Ziel::Kunde(k) => kunde(einstellung, projekt) == Some(k.as_str()),
            };
            if !trifft {
                continue;
            }
            let stand = eintrag.monate.entry(satz.monat).or_default();
            stand.summe += betrag;
            if stand.summe > eintrag.grenze && !stand.gewarnt {
                stand.gewarnt = true;
                warnungen.push(Warnung {
                    ziel: eintrag.ziel.clone(),
                    grenze: eintrag.grenze,
                    monat: satz.monat,
                    summe: stand.summe,
                    datei: satz.datei.clone(),
                    zeile: satz.zeile,
                    zeit: satz.zeit.clone(),
                });
            }
        }
        warnungen
    }

    /// Forgets every month before `von`.
    pub fn vergiss_vor(&mut self, von: Monat) {
        for eintrag in &mut self.eintraege {
            eintrag.monate.retain(|m, _| *m >= von);
        }
    }

    /// The list `budgets` of section 7: every budget for every month from `von` to `bis`, also without a line, sorted
    /// by project budgets before customer budgets, then by key, then by month.
    #[must_use]
    pub fn liste(&self, von: Monat, bis: Monat) -> Value {
        let mut liste = Vec::new();
        for eintrag in &self.eintraege {
            let (p, k) = ziel_felder(&eintrag.ziel);
            let mut monat = von;
            while monat <= bis {
                let summe = eintrag.monate.get(&monat).map_or(0, |s| s.summe);
                liste.push(json!({"grenze": eintrag.grenze.to_string(), "kunde": k, "monat": monat.text(),
                    "projekt": p, "summe": summe.to_string(), "ueberschritten": summe > eintrag.grenze}));
                monat = Monat(monat.0 + 1);
            }
        }
        Value::Array(liste)
    }
}
