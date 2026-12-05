//! The price per route and model (contract `rust/spec/regelebenen/README.md`, section 15.16; A85): the start of a run (contract 1)
//! reads the price of the route and the model of a session from the level `firma` and hands it to the model path as options.
//!
//! A pure function: it takes the state of the levels, the route and the model and hands back the price or none. It opens no file
//! and asks no service. The model path reads no file of its own.

use serde_json::{Map, Value};

use crate::Stand;
use crate::katalog::{self, KOSTEN_MITSCHREIBEN, KOSTEN_PREISE};

/// The price of one call of a route and a model, as the start of a run hands it to the model path (15.16, answer Q2):
/// `{"einheit":9,"preis_aus":15000,"preis_ein":3000,"waehrung":"EUR"}`. The limits are those of the line `kosten.preise`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preis {
    /// The currency, three capital letters (ISO 4217).
    pub waehrung: String,
    /// The prices count in 10^-`einheit` of the currency; 0 to 9.
    pub einheit: i64,
    /// The price per input token, 0 to 1 000 000.
    pub preis_ein: i64,
    /// The price per output token, 0 to 1 000 000.
    pub preis_aus: i64,
}

impl Preis {
    /// The price as a JSON object with exactly the four fields `waehrung`, `einheit`, `preis_ein` and `preis_aus`, for the options
    /// of the model path.
    #[must_use]
    pub fn wert(&self) -> Value {
        let mut o = Map::new();
        o.insert("waehrung".to_owned(), Value::from(self.waehrung.as_str()));
        o.insert("einheit".to_owned(), Value::from(self.einheit));
        o.insert("preis_ein".to_owned(), Value::from(self.preis_ein));
        o.insert("preis_aus".to_owned(), Value::from(self.preis_aus));
        Value::Object(o)
    }

    /// The bytes of [`Preis::wert`] in RFC 8785, without a line feed:
    /// `{"einheit":9,"preis_aus":15000,"preis_ein":3000,"waehrung":"EUR"}`.
    #[must_use]
    pub fn bytes(&self) -> Vec<u8> {
        // A JSON value of one text and three whole numbers holds no number that is not finite, so `kanonisch` cannot fail here.
        formate::kette::kanonisch(&self.wert())
            .unwrap_or_default()
            .into_bytes()
    }
}

/// Why there is no answer. The start of a run writes no costs in money then.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kostenfehler {
    /// A value of `kosten.preise` or `kosten.mitschreiben` on the level `firma` fails its line of the catalogue (stage 7 of 15.4)
    /// or is `null`; the key.
    Wert(&'static str),
}

impl Kostenfehler {
    /// The fixed code of the error (15.16).
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Kostenfehler::Wert(_) => "ebenen.wert_ungueltig",
        }
    }
}

/// The value of `schluessel` on the level `firma`, `None` without a value; a value outside its line of the catalogue is an error.
fn von_der_firma<'s>(
    stand: &'s Stand,
    schluessel: &'static str,
) -> Result<Option<&'s Value>, Kostenfehler> {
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

/// The price of `modell` on `route` from the level `firma` (15.16). Both keys have the direction `nur_firma`; a value on a group
/// or a person does not count, not even an invalid one.
///
/// - `None` if `kosten.mitschreiben` is `false`, if `kosten.preise` has no entry for `route`, or if the entry of `route` does not
///   list `modell` (byte for byte). A route that the settings file of the person does not know gives `None` as well: the level
///   `firma` checks no reference (answer Q4).
/// - Without a value `kosten.mitschreiben` is `true` and `kosten.preise` is `{}` (no price).
///
/// # Errors
/// [`Kostenfehler::Wert`] if a value of either key on the level `firma` fails its line of the catalogue or is `null`. Both are
/// checked on every call, also when the switch is off.
pub fn preis(stand: &Stand, route: &str, modell: &str) -> Result<Option<Preis>, Kostenfehler> {
    let mitschreiben = von_der_firma(stand, KOSTEN_MITSCHREIBEN)?;
    let preise = von_der_firma(stand, KOSTEN_PREISE)?;
    if mitschreiben == Some(&Value::Bool(false)) {
        return Ok(None);
    }
    let Some(preise) = preise else {
        return Ok(None);
    };
    let eintrag = preise
        .get("routen")
        .and_then(|r| r.get(route))
        .and_then(Value::as_array)
        .and_then(|l| {
            l.iter()
                .find(|m| m.get("modell").and_then(Value::as_str) == Some(modell))
        });
    // The value passed its line of the catalogue: the four fields are there and in their limits.
    Ok(eintrag.map(|m| Preis {
        waehrung: preise["waehrung"].as_str().unwrap_or_default().to_owned(),
        einheit: preise["einheit"].as_i64().unwrap_or_default(),
        preis_ein: m["preis_ein"].as_i64().unwrap_or_default(),
        preis_aus: m["preis_aus"].as_i64().unwrap_or_default(),
    }))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{Kostenfehler, Preis, preis};
    use crate::Stand;
    use crate::katalog::{KOSTEN_MITSCHREIBEN, KOSTEN_PREISE};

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

    fn preise() -> Value {
        json!({"waehrung": "EUR", "einheit": 9, "routen": {
            "cloud-a": [{"modell": "cloud-a/modell-a", "preis_ein": 3000, "preis_aus": 15000},
                        {"modell": "cloud-a/modell-b", "preis_ein": 1, "preis_aus": 2}],
            "lokal": [{"modell": "lokal/modell-a", "preis_ein": 0, "preis_aus": 0}]}})
    }

    #[allow(clippy::needless_pass_by_value)]
    fn firma(p: Value) -> Stand {
        stand(json!({ KOSTEN_PREISE: p }), json!({}), json!({}))
    }

    fn text(s: &Stand, route: &str, modell: &str) -> Option<String> {
        preis(s, route, modell)
            .expect("no error")
            .map(|p| String::from_utf8(p.bytes()).expect("utf-8"))
    }

    #[test]
    fn a_hit_gives_the_four_fields_of_q2() {
        let s = firma(preise());
        let p = preis(&s, "cloud-a", "cloud-a/modell-a")
            .expect("no error")
            .expect("price");
        assert_eq!(
            p,
            Preis {
                waehrung: "EUR".to_owned(),
                einheit: 9,
                preis_ein: 3000,
                preis_aus: 15000
            }
        );
        assert_eq!(
            p.wert(),
            json!({"waehrung": "EUR", "einheit": 9, "preis_ein": 3000, "preis_aus": 15000})
        );
        // RFC 8785: the keys sorted, no white space, no line feed
        assert_eq!(
            p.bytes(),
            b"{\"einheit\":9,\"preis_aus\":15000,\"preis_ein\":3000,\"waehrung\":\"EUR\"}"
        );
        assert_eq!(
            text(&s, "cloud-a", "cloud-a/modell-b").as_deref(),
            Some("{\"einheit\":9,\"preis_aus\":2,\"preis_ein\":1,\"waehrung\":\"EUR\"}")
        );
    }

    #[test]
    fn prices_of_zero_are_a_price() {
        let s = firma(preise());
        assert_eq!(
            text(&s, "lokal", "lokal/modell-a").as_deref(),
            Some("{\"einheit\":9,\"preis_aus\":0,\"preis_ein\":0,\"waehrung\":\"EUR\"}")
        );
        let s = firma(
            json!({"waehrung": "USD", "einheit": 0, "routen": {"r": [{"modell": "m", "preis_ein": 0, "preis_aus": 1_000_000}]}}),
        );
        assert_eq!(
            text(&s, "r", "m").as_deref(),
            Some("{\"einheit\":0,\"preis_aus\":1000000,\"preis_ein\":0,\"waehrung\":\"USD\"}")
        );
    }

    #[test]
    fn no_entry_gives_no_price() {
        let s = firma(preise());
        // the route is known, the model is not; the model of another route; byte for byte
        assert_eq!(text(&s, "cloud-a", "lokal/modell-a"), None);
        assert_eq!(text(&s, "cloud-a", "cloud-a/modell-A"), None);
        assert_eq!(text(&s, "cloud-a", ""), None);
        // the route is unknown
        assert_eq!(text(&s, "cloud-b", "cloud-a/modell-a"), None);
        assert_eq!(text(&s, "", "cloud-a/modell-a"), None);
        assert_eq!(text(&s, "waehrung", "cloud-a/modell-a"), None);
        // the default and a form without routes
        assert_eq!(text(&firma(json!({})), "cloud-a", "cloud-a/modell-a"), None);
        assert_eq!(
            text(
                &firma(json!({"waehrung": "EUR", "einheit": 9, "routen": {}})),
                "cloud-a",
                "cloud-a/modell-a"
            ),
            None
        );
    }

    #[test]
    fn nothing_set_gives_no_price_and_the_switch_is_on() {
        let s = stand(json!({}), json!({}), json!({}));
        assert_eq!(text(&s, "cloud-a", "cloud-a/modell-a"), None);
        let e = crate::sicht(&s, U);
        assert_eq!(
            e.eintrag(KOSTEN_MITSCHREIBEN).expect("entry").wert,
            json!(true)
        );
        assert_eq!(e.eintrag(KOSTEN_PREISE).expect("entry").wert, json!({}));
    }

    #[test]
    fn the_switch_decides() {
        let aus = stand(
            json!({ KOSTEN_PREISE: preise(), KOSTEN_MITSCHREIBEN: false }),
            json!({}),
            json!({}),
        );
        assert_eq!(text(&aus, "cloud-a", "cloud-a/modell-a"), None);
        let an = stand(
            json!({ KOSTEN_PREISE: preise(), KOSTEN_MITSCHREIBEN: true }),
            json!({}),
            json!({}),
        );
        assert!(text(&an, "cloud-a", "cloud-a/modell-a").is_some());
    }

    #[test]
    fn only_the_company_counts() {
        // values below the company do not count, not even invalid ones
        let s = stand(
            json!({ KOSTEN_PREISE: preise() }),
            json!({"g-eins": {KOSTEN_MITSCHREIBEN: false, KOSTEN_PREISE: "x"}}),
            json!({U: {KOSTEN_MITSCHREIBEN: "aus", KOSTEN_PREISE: {}}}),
        );
        assert!(text(&s, "cloud-a", "cloud-a/modell-a").is_some());
        let s = stand(
            json!({}),
            json!({"g-eins": {KOSTEN_PREISE: preise()}}),
            json!({U: {KOSTEN_PREISE: preise()}}),
        );
        assert_eq!(text(&s, "cloud-a", "cloud-a/modell-a"), None);
    }

    #[test]
    fn an_invalid_value_is_an_error() {
        for (werte, schluessel) in [
            (json!({ KOSTEN_PREISE: null }), KOSTEN_PREISE),
            (
                json!({ KOSTEN_PREISE: {"waehrung": "eur", "einheit": 9, "routen": {}} }),
                KOSTEN_PREISE,
            ),
            (
                json!({ KOSTEN_PREISE: {"waehrung": "EUR", "einheit": 10, "routen": {}} }),
                KOSTEN_PREISE,
            ),
            (json!({ KOSTEN_MITSCHREIBEN: null }), KOSTEN_MITSCHREIBEN),
            (json!({ KOSTEN_MITSCHREIBEN: "an" }), KOSTEN_MITSCHREIBEN),
            // checked also when the switch is off, and the switch before the prices
            (
                json!({ KOSTEN_MITSCHREIBEN: false, KOSTEN_PREISE: [] }),
                KOSTEN_PREISE,
            ),
            (
                json!({ KOSTEN_MITSCHREIBEN: 0, KOSTEN_PREISE: [] }),
                KOSTEN_MITSCHREIBEN,
            ),
        ] {
            let s = stand(werte, json!({}), json!({}));
            let f = preis(&s, "cloud-a", "cloud-a/modell-a").expect_err("error");
            assert_eq!(f, Kostenfehler::Wert(schluessel));
            assert_eq!(f.code(), "ebenen.wert_ungueltig");
        }
    }
}
