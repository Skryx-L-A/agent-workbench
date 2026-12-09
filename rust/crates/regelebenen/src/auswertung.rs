//! The cost evaluation and the budgets (contract `rust/spec/regelebenen/README.md`, section 15.18; A86): what the evaluation command
//! reads from the levels. The command runs offline, reads the cost lines and calls [`kosten`] with the state of the levels.
//!
//! A pure function: it takes the state and hands back the switch, the budgets, the customer of each project and the currency and unit
//! of `kosten.preise` (section 15.16). It opens no file and reads no cost line. The period of a budget is the calendar month in UTC
//! (contract `rust/spec/kosten-auswertung/README.md`); the settings carry no period.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use crate::Stand;
use crate::katalog::{
    self, Budgetart, KOSTEN_AUSWERTUNG, KOSTEN_BUDGETS, KOSTEN_KUNDEN, KOSTEN_PREISE,
};

/// One budget of `kosten.budgets`: for a project or a customer, with its limit in units of 10^-einheit of `kosten.preise`. The
/// warning comes when the costs exceed the limit; there is no threshold of its own (15.18).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Budget {
    /// Project or customer.
    pub art: Budgetart,
    /// The identifier of the project or the customer.
    pub kennung: String,
    /// The limit, an integer from 1 to 10^15.
    pub grenze: i64,
}

/// What the evaluation command reads (15.18).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Kosten {
    /// `kosten.auswertung` of the company; `false` without a value (the default "aus").
    pub an: bool,
    /// `kosten.budgets` of the company, sorted by kind (`kunde` before `projekt`, the texts in byte order) and then by identifier
    /// byte for byte; no kind and identifier twice.
    pub budgets: Vec<Budget>,
    /// `kosten.kunden` of the company: project to customer, sorted by project byte for byte.
    pub kunden: BTreeMap<String, String>,
    /// `waehrung` of `kosten.preise` of the company (ISO 4217); `None` while `kosten.preise` is not set. The limits of `budgets`
    /// count in this currency. Without it the command ends with `ka.budget_ohne_preise` when there is a budget; this function gives
    /// no error for it.
    pub waehrung: Option<String>,
    /// `einheit` of `kosten.preise` of the company (0 to 9): limits count in 10^-einheit of the currency; `None` as `waehrung`.
    pub einheit: Option<u8>,
}

impl Kosten {
    /// The result as JSON, as the cases of `faelle-kosten/` expect it: `{"an", "budgets": [{"art", "kennung", "grenze"}…], "kunden":
    /// {"<projekt>": "<kunde>"…}, "waehrung", "einheit"}`, the last two `null` without `kosten.preise`.
    #[must_use]
    pub fn als_wert(&self) -> Value {
        let budgets: Vec<Value> = self
            .budgets
            .iter()
            .map(|b| json!({"art": b.art.text(), "kennung": b.kennung, "grenze": b.grenze}))
            .collect();
        let kunden: Map<String, Value> = self
            .kunden
            .iter()
            .map(|(p, k)| (p.clone(), Value::from(k.as_str())))
            .collect();
        json!({"an": self.an, "budgets": budgets, "kunden": kunden, "waehrung": self.waehrung, "einheit": self.einheit})
    }
}

/// Why [`kosten`] gives no result. The command then evaluates nothing (fail closed).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kostenfehler {
    /// A value of the level `firma` fails its line of the catalogue (stage 7 of 15.4) or is `null`; the key.
    Wert(&'static str),
}

impl Kostenfehler {
    /// The fixed code of the error (15.18).
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Kostenfehler::Wert(_) => "ebenen.wert_ungueltig",
        }
    }
}

/// The value of `schluessel` on the level `firma`, `None` without one. A value outside its line of the catalogue is an error;
/// `null` is one too, since no line takes it.
fn firmenwert<'a>(
    stand: &'a Stand,
    schluessel: &'static str,
) -> Result<Option<&'a Value>, Kostenfehler> {
    let Some(wert) = stand.werte.firma.get(schluessel) else {
        return Ok(None);
    };
    if katalog::eintrag(schluessel)
        .is_some_and(|e| katalog::wert_gueltig(e, wert, &stand.klassen, &stand.gruppen))
    {
        Ok(Some(wert))
    } else {
        Err(Kostenfehler::Wert(schluessel))
    }
}

/// The cost evaluation of the company (15.18): `an` from `kosten.auswertung`, `budgets` from `kosten.budgets`, `kunden` from
/// `kosten.kunden`, `waehrung` and `einheit` from `kosten.preise` (15.16), each from the level `firma` (direction `nur_firma`). A
/// value on a group or a person does not count, nor an invalid one. Without values: `an` `false`, both lists empty, no currency
/// and no unit; `kosten.preise` `{}` (no price) gives no currency and no unit as well.
///
/// The function hands back the budgets and customers also with `an` `false`; the command evaluates nothing then (15.18).
///
/// # Errors
/// [`Kostenfehler::Wert`] for a value of the level `firma` outside its line of the catalogue, in the order `kosten.auswertung`,
/// `kosten.budgets`, `kosten.kunden`, `kosten.preise`.
pub fn kosten(stand: &Stand) -> Result<Kosten, Kostenfehler> {
    let an = firmenwert(stand, KOSTEN_AUSWERTUNG)?.and_then(Value::as_bool) == Some(true);
    let mut budgets: Vec<Budget> = firmenwert(stand, KOSTEN_BUDGETS)?
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(katalog::budget)
        .map(|(art, kennung, grenze)| Budget {
            art,
            kennung: kennung.to_owned(),
            grenze,
        })
        .collect();
    budgets.sort_unstable();
    let kunden = firmenwert(stand, KOSTEN_KUNDEN)?
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(p, k)| Some((p.clone(), k.as_str()?.to_owned())))
        .collect();
    // The value passed its line of the catalogue: `{}` or `waehrung` and `einheit` (0 to 9) are there.
    let preise = firmenwert(stand, KOSTEN_PREISE)?;
    let waehrung = preise
        .and_then(|p| p.get("waehrung"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    let einheit = preise
        .and_then(|p| p.get("einheit"))
        .and_then(Value::as_u64)
        .and_then(|e| u8::try_from(e).ok());
    Ok(Kosten {
        an,
        budgets,
        kunden,
        waehrung,
        einheit,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{Budget, Kosten, Kostenfehler, kosten};
    use crate::Stand;
    use crate::katalog::{
        Budgetart, GRENZE_MAX, KOSTEN_AUSWERTUNG, KOSTEN_BUDGETS, KOSTEN_KUNDEN, KOSTEN_PREISE,
    };

    const U: &str = "ps_00000000000000000000000000000c01";

    #[allow(clippy::needless_pass_by_value)]
    fn stand(firma: Value, gruppen: Value, nutzer: Value) -> Stand {
        Stand::aus_wert(&json!({
            "klassen": ["oeffentlich", "intern"], "admins": [],
            "gruppen": {"g-eins": [U]},
            "werte": {"firma": firma, "gruppen": gruppen, "nutzer": nutzer}
        }))
        .expect("state")
    }

    #[test]
    fn without_values_off_and_empty() {
        let k = kosten(&stand(json!({}), json!({}), json!({}))).expect("result");
        assert_eq!(k, Kosten::default());
        assert_eq!(
            k.als_wert(),
            json!({"an": false, "budgets": [], "kunden": {}, "waehrung": null, "einheit": null})
        );
        // a budget without `kosten.preise` is no error here; the command reports `ka.budget_ohne_preise`
        let s = stand(
            json!({KOSTEN_BUDGETS: [{"kunde": "k", "grenze": 1}]}),
            json!({}),
            json!({}),
        );
        let k = kosten(&s).expect("result");
        assert_eq!((k.waehrung.as_deref(), k.einheit), (None, None));
        // the form with currency and unit, as it comes from `kosten.preise`
        let mit = Kosten {
            waehrung: Some("EUR".to_owned()),
            einheit: Some(9),
            ..Kosten::default()
        };
        assert_eq!(
            mit.als_wert(),
            json!({"an": false, "budgets": [], "kunden": {}, "waehrung": "EUR", "einheit": 9})
        );
    }

    #[test]
    fn values_of_the_company_sorted() {
        let s = stand(
            json!({
                KOSTEN_AUSWERTUNG: true,
                KOSTEN_BUDGETS: [
                    {"projekt": "p-b", "grenze": 20},
                    {"kunde": "k-a", "grenze": GRENZE_MAX},
                    {"projekt": "p-a", "grenze": 1},
                    {"kunde": "p-a", "grenze": 5}
                ],
                KOSTEN_KUNDEN: {"p-b": "k-a", "p-a": "k-b"}
            }),
            json!({}),
            json!({}),
        );
        let k = kosten(&s).expect("result");
        assert!(k.an);
        let b = |art, kennung: &str, grenze| Budget {
            art,
            kennung: kennung.to_owned(),
            grenze,
        };
        assert_eq!(
            k.budgets,
            [
                b(Budgetart::Kunde, "k-a", GRENZE_MAX),
                b(Budgetart::Kunde, "p-a", 5),
                b(Budgetart::Projekt, "p-a", 1),
                b(Budgetart::Projekt, "p-b", 20),
            ]
        );
        let kunden: Vec<(&str, &str)> = k
            .kunden
            .iter()
            .map(|(p, c)| (p.as_str(), c.as_str()))
            .collect();
        assert_eq!(kunden, [("p-a", "k-b"), ("p-b", "k-a")]);
        assert_eq!(
            serde_json::to_string(&k.als_wert()).expect("text"),
            "{\"an\":true,\"budgets\":[{\"art\":\"kunde\",\"grenze\":1000000000000000,\"kennung\":\"k-a\"},\
             {\"art\":\"kunde\",\"grenze\":5,\"kennung\":\"p-a\"},{\"art\":\"projekt\",\"grenze\":1,\"kennung\":\"p-a\"},\
             {\"art\":\"projekt\",\"grenze\":20,\"kennung\":\"p-b\"}],\"einheit\":null,\"kunden\":{\"p-a\":\"k-b\",\"p-b\":\"k-a\"},\"waehrung\":null}"
        );
        // the switch alone; false stays false
        let aus = stand(json!({KOSTEN_AUSWERTUNG: false}), json!({}), json!({}));
        assert!(!kosten(&aus).expect("result").an);
    }

    #[test]
    fn currency_and_unit_from_the_prices() {
        let preise = json!({"waehrung": "EUR", "einheit": 9, "routen": {"r": [{"modell": "m", "preis_ein": 1, "preis_aus": 2}]}});
        let s = stand(
            json!({KOSTEN_BUDGETS: [{"kunde": "k", "grenze": 1}], KOSTEN_PREISE: preise}),
            json!({}),
            json!({}),
        );
        let k = kosten(&s).expect("result");
        assert_eq!((k.waehrung.as_deref(), k.einheit), (Some("EUR"), Some(9)));
        let s = stand(
            json!({KOSTEN_PREISE: {"waehrung": "USD", "einheit": 0, "routen": {}}}),
            json!({}),
            json!({}),
        );
        let k = kosten(&s).expect("result");
        assert_eq!((k.waehrung.as_deref(), k.einheit), (Some("USD"), Some(0)));
        // `{}` is no price, so no currency and no unit
        let s = stand(json!({KOSTEN_PREISE: {}}), json!({}), json!({}));
        let k = kosten(&s).expect("result");
        assert_eq!((k.waehrung, k.einheit), (None, None));
        // a price on a group does not count
        let s = stand(
            json!({}),
            json!({"g-eins": {KOSTEN_PREISE: {"waehrung": "EUR", "einheit": 2, "routen": {}}}}),
            json!({}),
        );
        assert_eq!(kosten(&s).expect("result").waehrung, None);
        // an invalid price of the company is an error, after the three keys of 15.18
        for preise in [
            json!({"waehrung": "eur", "einheit": 9, "routen": {}}),
            json!(null),
        ] {
            let s = stand(json!({KOSTEN_PREISE: preise}), json!({}), json!({}));
            assert_eq!(kosten(&s), Err(Kostenfehler::Wert(KOSTEN_PREISE)));
        }
        let s = stand(
            json!({KOSTEN_KUNDEN: [], KOSTEN_PREISE: null}),
            json!({}),
            json!({}),
        );
        assert_eq!(kosten(&s), Err(Kostenfehler::Wert(KOSTEN_KUNDEN)));
    }

    #[test]
    fn only_the_company_counts() {
        let s = stand(
            json!({KOSTEN_BUDGETS: [{"projekt": "p", "grenze": 3}]}),
            json!({"g-eins": {KOSTEN_AUSWERTUNG: true, KOSTEN_BUDGETS: "x", KOSTEN_KUNDEN: {"p": "k"}}}),
            json!({U: {KOSTEN_AUSWERTUNG: true, KOSTEN_KUNDEN: null}}),
        );
        let k = kosten(&s).expect("result");
        assert!(!k.an);
        assert_eq!(k.budgets.len(), 1);
        assert!(k.kunden.is_empty());
    }

    #[test]
    fn an_invalid_value_of_the_company_is_an_error() {
        for (firma, schluessel) in [
            (json!({KOSTEN_AUSWERTUNG: "an"}), KOSTEN_AUSWERTUNG),
            (json!({KOSTEN_AUSWERTUNG: null}), KOSTEN_AUSWERTUNG),
            (
                json!({KOSTEN_BUDGETS: [{"projekt": "p", "grenze": 0}]}),
                KOSTEN_BUDGETS,
            ),
            (
                json!({KOSTEN_BUDGETS: [{"projekt": "p", "grenze": 1}, {"projekt": "p", "grenze": 2}]}),
                KOSTEN_BUDGETS,
            ),
            (json!({KOSTEN_BUDGETS: null}), KOSTEN_BUDGETS),
            (json!({KOSTEN_KUNDEN: {"p": "K"}}), KOSTEN_KUNDEN),
            (json!({KOSTEN_KUNDEN: null}), KOSTEN_KUNDEN),
            // the order of the keys: the switch first
            (
                json!({KOSTEN_AUSWERTUNG: 1, KOSTEN_KUNDEN: []}),
                KOSTEN_AUSWERTUNG,
            ),
            (
                json!({KOSTEN_BUDGETS: {}, KOSTEN_KUNDEN: []}),
                KOSTEN_BUDGETS,
            ),
        ] {
            let f = kosten(&stand(firma.clone(), json!({}), json!({}))).expect_err("error");
            assert_eq!(f, Kostenfehler::Wert(schluessel), "{firma}");
            assert_eq!(f.code(), "ebenen.wert_ungueltig");
        }
    }
}
