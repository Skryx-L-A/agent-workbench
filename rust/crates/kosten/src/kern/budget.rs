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
use super::zeile::{Luecke, Satz};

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

/// The status of one budget in one month (section 7a): exactly one of three.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Every line has use and price, and the sum is not above the limit.
    NichtUeberschritten,
    /// Use or price values are missing and the known sum is not above the limit: no all-clear.
    StandUnvollstaendig,
    /// The known sum is above the limit, also when values are missing.
    Ueberschritten,
}

impl Status {
    /// The machine-readable value of the field `status`.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Self::NichtUeberschritten => "nicht_ueberschritten",
            Self::StandUnvollstaendig => "stand_unvollstaendig",
            Self::Ueberschritten => "ueberschritten",
        }
    }
}

/// The status from the known sum, the limit and the numbers of lines without use and without price. The known sum is a
/// lower bound of the true cost, so an excess stays an excess whatever is missing; a gap only counts below the limit.
#[must_use]
pub fn status(summe: u128, grenze: u128, verbrauch_fehlt: u64, preis_fehlt: u64) -> Status {
    if summe > grenze {
        Status::Ueberschritten
    } else if verbrauch_fehlt > 0 || preis_fehlt > 0 {
        Status::StandUnvollstaendig
    } else {
        Status::NichtUeberschritten
    }
}

/// The sum of one month of one budget, the lines without use and without price, and whether it warned.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Monatsstand {
    summe: u128,
    verbrauch_fehlt: u64,
    preis_fehlt: u64,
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
            match satz.luecke() {
                Some(Luecke::Verbrauch) => stand.verbrauch_fehlt += 1,
                Some(Luecke::Preis) => stand.preis_fehlt += 1,
                None => {}
            }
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

    /// The list `budgets` of sections 7 and 7a: every budget for every month from `von` to `bis`, also without a line,
    /// sorted by project budgets before customer budgets, then by key, then by month.
    #[must_use]
    pub fn liste(&self, von: Monat, bis: Monat) -> Value {
        let mut liste = Vec::new();
        for eintrag in &self.eintraege {
            let (p, k) = ziel_felder(&eintrag.ziel);
            let mut monat = von;
            while monat <= bis {
                let stand = eintrag.monate.get(&monat).copied().unwrap_or_default();
                let summe = stand.summe;
                let status = status(
                    summe,
                    eintrag.grenze,
                    stand.verbrauch_fehlt,
                    stand.preis_fehlt,
                );
                liste.push(
                    json!({"grenze": eintrag.grenze.to_string(), "kunde": k, "monat": monat.text(),
                    "preis_fehlt": stand.preis_fehlt, "projekt": p, "status": status.text(),
                    "summe": summe.to_string(), "ueberschritten": summe > eintrag.grenze,
                    "untergrenze": summe.to_string(), "verbrauch_fehlt": stand.verbrauch_fehlt}),
                );
                monat = Monat(monat.0 + 1);
            }
        }
        Value::Array(liste)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde_json::{Value, json};

    use super::{Budgetlauf, Status, status};
    use crate::kern::aufruf::Monat;
    use crate::kern::einstellung::{Budget, Einstellung, Ziel};
    use crate::kern::zeile::{Betrag, Satz};

    #[test]
    fn status_aus_summe_grenze_und_luecken() {
        use Status::{NichtUeberschritten, StandUnvollstaendig, Ueberschritten};
        assert_eq!(status(80, 100, 0, 0), NichtUeberschritten);
        assert_eq!(status(100, 100, 0, 0), NichtUeberschritten);
        assert_eq!(status(0, 100, 0, 0), NichtUeberschritten);
        assert_eq!(status(80, 100, 0, 1), StandUnvollstaendig);
        assert_eq!(status(80, 100, 1, 0), StandUnvollstaendig);
        assert_eq!(status(80, 100, 2, 3), StandUnvollstaendig);
        assert_eq!(status(100, 100, 1, 0), StandUnvollstaendig);
        assert_eq!(status(101, 100, 0, 1), Ueberschritten);
        assert_eq!(status(101, 100, 1, 0), Ueberschritten);
        assert_eq!(status(101, 100, 0, 0), Ueberschritten);
        assert_eq!(NichtUeberschritten.text(), "nicht_ueberschritten");
        assert_eq!(StandUnvollstaendig.text(), "stand_unvollstaendig");
        assert_eq!(Ueberschritten.text(), "ueberschritten");
    }

    fn einstellung() -> Einstellung {
        Einstellung {
            an: true,
            budgets: vec![Budget {
                ziel: Ziel::Projekt("p-eins".to_owned()),
                grenze: 100,
            }],
            kunden: BTreeMap::new(),
            waehrung: Some("EUR".to_owned()),
            einheit: Some(9),
        }
    }

    fn satz(projekt: &str, kosten: Option<u64>, verbrauch: bool) -> Satz {
        Satz {
            datei: "gateway-2026-12.jsonl".to_owned(),
            zeile: 1,
            zeit: "2026-12-01T00:00:01.000Z".to_owned(),
            monat: Monat::lesen("2026-12").expect("Monat"),
            startlast: false,
            sitzung: "s-1".to_owned(),
            projekt: Some(projekt.to_owned()),
            route: "lokal-beispiel".to_owned(),
            kosten: kosten.map(|wert| Betrag {
                wert,
                waehrung: "EUR".to_owned(),
                einheit: 9,
            }),
            verbrauch,
        }
    }

    fn eintrag(lauf: &Budgetlauf) -> Value {
        let m = Monat::lesen("2026-12").expect("Monat");
        lauf.liste(m, m)[0].clone()
    }

    #[test]
    fn die_liste_zaehlt_luecken_getrennt_und_nur_im_eigenen_budget() {
        let e = einstellung();
        let mut lauf = Budgetlauf::neu(&e, Some(9));
        lauf.schritt(&e, &satz("p-eins", Some(80), true), 80);
        assert_eq!(eintrag(&lauf)["status"], "nicht_ueberschritten");
        // no use known: the use is missing
        lauf.schritt(&e, &satz("p-eins", None, false), 0);
        let a = eintrag(&lauf);
        assert_eq!(a["status"], "stand_unvollstaendig");
        assert_eq!(
            (&a["verbrauch_fehlt"], &a["preis_fehlt"]),
            (&json!(1), &json!(0))
        );
        // use known, no price: the price is missing
        lauf.schritt(&e, &satz("p-eins", None, true), 0);
        lauf.schritt(&e, &satz("p-eins", None, true), 0);
        // a line of another project does not count for this budget
        lauf.schritt(&e, &satz("p-zwei", None, false), 0);
        let a = eintrag(&lauf);
        assert_eq!(
            (&a["verbrauch_fehlt"], &a["preis_fehlt"]),
            (&json!(1), &json!(2))
        );
        assert_eq!(
            (&a["summe"], &a["untergrenze"]),
            (&json!("80"), &json!("80"))
        );
        assert_eq!(a["ueberschritten"], false);
        // the known sum alone decides an excess
        lauf.schritt(&e, &satz("p-eins", Some(21), true), 21);
        let a = eintrag(&lauf);
        assert_eq!(a["status"], "ueberschritten");
        assert_eq!(a["untergrenze"], "101");
        assert_eq!(a["ueberschritten"], true);
    }
}
