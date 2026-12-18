//! The cost options of the model path (contract 8, section 8a; contract 1, sections "Feld `projekt`" and "Modellweg je Sitzung"):
//! from the price of the route and model and the project of the start, the options that step 7a hands to the model path of mode
//! `openai-lokal`. Mode `kopf-einsetzen` takes none of them: it ends with `mw.aufruf` on any of them (contract 8, section 4).
//!
//! The price is the answer of `regelebenen::kosten::preis(stand, route, modell)` mapped onto [`Preis`]: `None` when
//! `kosten.mitschreiben` is `false`, when the level `firma` has no entry for the route and the model, or when no model is known.

/// The price of one call of a route and a model, as the level `firma` holds it (contract `regelebenen`, section 15.16).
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

/// The highest price per token that the model path takes (contract 8, section 4, `--kosten-preis-ein` and `--kosten-preis-aus`).
const PREIS_MAX: i64 = 1_000_000;

impl Preis {
    /// Whether the model path takes the four values: a price of 0 to 1 000 000 each, a currency of three capital letters and a
    /// unit of 0 to 9. The loader of the level `firma` checks the same limits; a value outside them never reaches the model path,
    /// so a start writes no costs rather than ending in `mw.aufruf` (fail closed for the costs, not for the run).
    fn gut(&self) -> bool {
        (0..=PREIS_MAX).contains(&self.preis_ein)
            && (0..=PREIS_MAX).contains(&self.preis_aus)
            && (0..=9).contains(&self.einheit)
            && self.waehrung.len() == 3
            && self.waehrung.bytes().all(|c| c.is_ascii_uppercase())
    }
}

/// The options for the model path of mode `openai-lokal`, in this order: `--kosten-preis-ein`, `--kosten-preis-aus`,
/// `--kosten-waehrung` and `--kosten-einheit` with a price, then `--projekt` with a project. Without a price (switch off, no entry,
/// no model, or a value outside the limits) the four price options are missing; without a project `--projekt` is missing. The
/// project stands without a price as well: the line then carries the project and its cost fields are `null` (section 8a).
#[must_use]
pub fn optionen(preis: Option<&Preis>, projekt: Option<&str>) -> Vec<String> {
    let mut a = Vec::new();
    if let Some(p) = preis.filter(|p| p.gut()) {
        a.extend([
            "--kosten-preis-ein".to_owned(),
            p.preis_ein.to_string(),
            "--kosten-preis-aus".to_owned(),
            p.preis_aus.to_string(),
            "--kosten-waehrung".to_owned(),
            p.waehrung.clone(),
            "--kosten-einheit".to_owned(),
            p.einheit.to_string(),
        ]);
    }
    if let Some(projekt) = projekt {
        a.extend(["--projekt".to_owned(), projekt.to_owned()]);
    }
    a
}

/// The price of `modell` on `route` from the level `firma` of `stand` (`regelebenen::kosten::preis`, section 15.16), mapped onto
/// [`Preis`]. An error of the level (a value of `kosten.preise` or `kosten.mitschreiben` outside its line of the catalogue) gives
/// no price, like the switch off or a missing entry: the run starts without costs in money (fail closed for the costs, not for
/// the run).
#[must_use]
pub fn preis_der_firma(stand: &regelebenen::Stand, route: &str, modell: &str) -> Option<Preis> {
    regelebenen::kosten::preis(stand, route, modell)
        .ok()
        .flatten()
        .map(|p| Preis {
            waehrung: p.waehrung,
            einheit: p.einheit,
            preis_ein: p.preis_ein,
            preis_aus: p.preis_aus,
        })
}

/// The cost options of a start from the state of the level `firma` (if there is one), the route and the model that the model
/// path takes, and the project of the start: [`preis_der_firma`], then [`optionen`]. The one place both systems use (step 7a
/// under Linux, step 7b under Windows), so they hand over the same options in the same cases: without a state of the firm
/// (no company default, or one that is unsafe or invalid) there is no price.
#[must_use]
pub fn optionen_der_firma(
    firma: Option<&regelebenen::Stand>,
    route: &str,
    modell: &str,
    projekt: Option<&str>,
) -> Vec<String> {
    let preis = firma.and_then(|stand| preis_der_firma(stand, route, modell));
    optionen(preis.as_ref(), projekt)
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{Preis, optionen, optionen_der_firma, preis_der_firma};

    #[allow(clippy::needless_pass_by_value)]
    fn stand(firma: Value) -> regelebenen::Stand {
        regelebenen::Stand::aus_wert(&json!({
            "klassen": ["oeffentlich", "intern"], "admins": [], "gruppen": {},
            "werte": {"firma": firma, "gruppen": {}, "nutzer": {}}
        }))
        .expect("state")
    }

    fn preise() -> Value {
        json!({"waehrung": "EUR", "einheit": 9, "routen": {
            "lokal-beispiel": [{"modell": "qwen3:8b", "preis_ein": 3000, "preis_aus": 15000}]}})
    }

    /// From the state of the level `firma` to the options of the model path: a hit gives the four price options before the
    /// project; the switch off, a route or model without an entry and an invalid value give the project alone.
    #[test]
    fn the_price_of_the_firm_goes_from_the_state_to_the_options() {
        let s = stand(json!({ "kosten.preise": preise() }));
        let p = preis_der_firma(&s, "lokal-beispiel", "qwen3:8b");
        assert_eq!(p, Some(preis(3000, 15000, "EUR", 9)));
        assert_eq!(
            texte(&optionen(p.as_ref(), Some("p-1"))),
            [
                "--kosten-preis-ein",
                "3000",
                "--kosten-preis-aus",
                "15000",
                "--kosten-waehrung",
                "EUR",
                "--kosten-einheit",
                "9",
                "--projekt",
                "p-1"
            ]
        );
        let ohne = |s: &regelebenen::Stand, route: &str, modell: &str| {
            let p = preis_der_firma(s, route, modell);
            assert_eq!(p, None, "{route} {modell}");
            assert_eq!(
                texte(&optionen(p.as_ref(), Some("p-1"))),
                ["--projekt", "p-1"]
            );
        };
        ohne(&s, "lokal-beispiel", "qwen3:14b");
        ohne(&s, "lokal-anders", "qwen3:8b");
        ohne(
            &stand(json!({ "kosten.preise": preise(), "kosten.mitschreiben": false })),
            "lokal-beispiel",
            "qwen3:8b",
        );
        ohne(&stand(json!({})), "lokal-beispiel", "qwen3:8b");
        // an error of the level: `kosten::preis` answers `Err`, the run gets no price
        let falsch = stand(json!({ "kosten.preise": preise(), "kosten.mitschreiben": "ja" }));
        assert!(regelebenen::kosten::preis(&falsch, "lokal-beispiel", "qwen3:8b").is_err());
        ohne(&falsch, "lokal-beispiel", "qwen3:8b");
    }

    /// The one function of both systems: the options of a start from the state of the firm, the route, the model and the
    /// project. No state, the switch off, a missing entry or model, or an error of the level give the project alone.
    #[test]
    fn the_options_of_the_firm_are_the_price_options_and_the_project_or_the_project_alone() {
        let s = stand(json!({ "kosten.preise": preise() }));
        assert_eq!(
            texte(&optionen_der_firma(
                Some(&s),
                "lokal-beispiel",
                "qwen3:8b",
                Some("p-1")
            )),
            [
                "--kosten-preis-ein",
                "3000",
                "--kosten-preis-aus",
                "15000",
                "--kosten-waehrung",
                "EUR",
                "--kosten-einheit",
                "9",
                "--projekt",
                "p-1"
            ]
        );
        // without a project the four price options stand alone
        assert_eq!(
            optionen_der_firma(Some(&s), "lokal-beispiel", "qwen3:8b", None).len(),
            8
        );
        let nur_projekt = |firma: Option<&regelebenen::Stand>, route: &str, modell: &str| {
            assert_eq!(
                texte(&optionen_der_firma(firma, route, modell, Some("p-1"))),
                ["--projekt", "p-1"],
                "{route} {modell}"
            );
        };
        nur_projekt(None, "lokal-beispiel", "qwen3:8b");
        nur_projekt(Some(&s), "lokal-beispiel", "qwen3:14b");
        nur_projekt(Some(&s), "lokal-anders", "qwen3:8b");
        nur_projekt(Some(&s), "lokal-beispiel", "");
        nur_projekt(
            Some(&stand(
                json!({ "kosten.preise": preise(), "kosten.mitschreiben": false }),
            )),
            "lokal-beispiel",
            "qwen3:8b",
        );
        nur_projekt(
            Some(&stand(
                json!({ "kosten.preise": preise(), "kosten.mitschreiben": "ja" }),
            )),
            "lokal-beispiel",
            "qwen3:8b",
        );
        // nothing at all without a project and without a price
        assert_eq!(
            optionen_der_firma(None, "lokal-beispiel", "qwen3:8b", None),
            Vec::<String>::new()
        );
    }

    fn preis(ein: i64, aus: i64, waehrung: &str, einheit: i64) -> Preis {
        Preis {
            waehrung: waehrung.to_owned(),
            einheit,
            preis_ein: ein,
            preis_aus: aus,
        }
    }

    fn texte(a: &[String]) -> Vec<&str> {
        a.iter().map(String::as_str).collect()
    }

    #[test]
    fn a_price_and_a_project_give_the_five_options_in_their_order() {
        let p = preis(3000, 15000, "EUR", 9);
        assert_eq!(
            texte(&optionen(Some(&p), Some("p-1"))),
            [
                "--kosten-preis-ein",
                "3000",
                "--kosten-preis-aus",
                "15000",
                "--kosten-waehrung",
                "EUR",
                "--kosten-einheit",
                "9",
                "--projekt",
                "p-1"
            ]
        );
    }

    #[test]
    fn without_a_price_only_the_project_and_without_both_nothing() {
        // switch off, no entry for the route and model, or no model: `kosten::preis` answers `None`
        assert_eq!(texte(&optionen(None, Some("p-1"))), ["--projekt", "p-1"]);
        assert_eq!(optionen(None, None), Vec::<String>::new());
        let p = preis(0, 0, "USD", 0);
        assert_eq!(
            texte(&optionen(Some(&p), None)),
            [
                "--kosten-preis-ein",
                "0",
                "--kosten-preis-aus",
                "0",
                "--kosten-waehrung",
                "USD",
                "--kosten-einheit",
                "0"
            ]
        );
    }

    #[test]
    fn a_price_outside_the_limits_of_the_model_path_gives_no_price_options() {
        let grenze = preis(1_000_000, 1_000_000, "EUR", 9);
        assert_eq!(optionen(Some(&grenze), None).len(), 8);
        for falsch in [
            preis(1_000_001, 0, "EUR", 9),
            preis(0, 1_000_001, "EUR", 9),
            preis(-1, 0, "EUR", 9),
            preis(0, -1, "EUR", 9),
            preis(0, 0, "EUR", 10),
            preis(0, 0, "EUR", -1),
            preis(0, 0, "eur", 9),
            preis(0, 0, "EU", 9),
            preis(0, 0, "EURO", 9),
            preis(0, 0, "E1R", 9),
        ] {
            assert_eq!(
                texte(&optionen(Some(&falsch), Some("p-1"))),
                ["--projekt", "p-1"],
                "{falsch:?}"
            );
        }
    }
}
