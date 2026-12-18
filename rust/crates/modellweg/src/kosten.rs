//! Money costs of mode 1 (contract 8, section 8a): the price of the route and model from the call, the cost of one call
//! as an exact integer, and the rule for the start load.
//!
//! The price is an integer per token in 10^-`einheit` of the currency, the tokens are integers, so the cost is exact:
//! no float, no rounding. With tokens up to 4294967295 and prices up to 1000000 the cost stays at most
//! [`KOSTEN_MAX`], below 2^53; the sum is computed with checked arithmetic and never overflows.

use std::collections::BTreeMap;

/// The four cost options: all four or none (section 8a, item 1).
pub const OPTIONEN: [&str; 4] = [
    "--kosten-preis-ein",
    "--kosten-preis-aus",
    "--kosten-waehrung",
    "--kosten-einheit",
];

/// The option of the project identifier (section 8a, item 3).
pub const PROJEKT: &str = "--projekt";

/// The largest price per token.
pub const PREIS_MAX: u64 = 1_000_000;

/// The largest token count of a line.
pub const TOKEN_MAX: u64 = 4_294_967_295;

/// The largest cost of one call: `TOKEN_MAX * PREIS_MAX * 2`.
pub const KOSTEN_MAX: u64 = 8_589_934_590_000_000;

/// The price of the route and model of the session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preis {
    /// Price per input token in 10^-`einheit` of the currency (0 to 1000000).
    pub preis_ein: u64,
    /// Price per output token in 10^-`einheit` of the currency (0 to 1000000).
    pub preis_aus: u64,
    /// The currency `^[A-Z]{3}$` (ISO 4217).
    pub waehrung: String,
    /// The unit: costs count in 10^-`einheit` of the currency (0 to 9).
    pub einheit: u64,
}

impl Preis {
    /// Every value of the price has its form: both prices 0 to 1000000, the currency three capitals, the unit 0 to 9.
    #[must_use]
    pub fn gut(&self) -> bool {
        self.preis_ein <= PREIS_MAX
            && self.preis_aus <= PREIS_MAX
            && waehrung_ok(&self.waehrung)
            && self.einheit <= 9
    }

    /// The cost of a call with these tokens: `token_ein * preis_ein + token_aus * preis_aus`, exact. `None` if a value is
    /// out of its range (never a wrapped or rounded number).
    #[must_use]
    pub fn kosten(&self, token_ein: u64, token_aus: u64) -> Option<u64> {
        if !self.gut() || token_ein > TOKEN_MAX || token_aus > TOKEN_MAX {
            return None;
        }
        let ein = token_ein.checked_mul(self.preis_ein)?;
        let aus = token_aus.checked_mul(self.preis_aus)?;
        ein.checked_add(aus).filter(|k| *k <= KOSTEN_MAX)
    }
}

/// The cost options of a call of mode 1: the price (or none) and the project identifier (or none).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Kosten {
    /// The price of the route and model; `None` without the four cost options.
    pub preis: Option<Preis>,
    /// The project identifier from `--projekt`; `None` without the option.
    pub projekt: Option<String>,
}

/// Takes the cost options and `--projekt` out of `werte` (section 8a, item 1). Without cost options the price is
/// `None`; `Err(())` if only some of the four are given or one has a wrong form (`mw.aufruf`).
pub(crate) fn lies(werte: &mut BTreeMap<String, String>) -> Result<Kosten, ()> {
    let projekt = match werte.remove(PROJEKT) {
        None => None,
        Some(p) if crate::aufruf::kennung_ok(&p) => Some(p),
        Some(_) => return Err(()),
    };
    let preis = match OPTIONEN.map(|name| werte.remove(name)) {
        [None, None, None, None] => None,
        [Some(ein), Some(aus), Some(waehrung), Some(einheit)] => {
            let preis = Preis {
                preis_ein: ganzzahl(&ein, 7).ok_or(())?,
                preis_aus: ganzzahl(&aus, 7).ok_or(())?,
                waehrung,
                einheit: ganzzahl(&einheit, 1).ok_or(())?,
            };
            if !preis.gut() {
                return Err(());
            }
            Some(preis)
        }
        _ => return Err(()),
    };
    Ok(Kosten { preis, projekt })
}

/// A decimal integer of at most `stellen` ASCII digits without sign and without a leading zero (`0` itself is taken).
fn ganzzahl(text: &str, stellen: usize) -> Option<u64> {
    let ziffern =
        !text.is_empty() && text.len() <= stellen && text.bytes().all(|c| c.is_ascii_digit());
    if !ziffern || (text.len() > 1 && text.starts_with('0')) {
        return None;
    }
    text.parse().ok()
}

/// A currency `^[A-Z]{3}$`.
#[must_use]
pub fn waehrung_ok(text: &str) -> bool {
    text.len() == 3 && text.bytes().all(|c| c.is_ascii_uppercase())
}

/// The line is the start load (section 8a, item 4): the first line of the process with `weitergereicht`, a status 200
/// to 299 and a request that carried tools (`mit_werkzeugen`). `offen` says whether the process has not written such a
/// line yet.
#[must_use]
pub fn ist_startlast(offen: bool, ergebnis: &str, status: u32, mit_werkzeugen: bool) -> bool {
    offen && mit_werkzeugen && ergebnis == "weitergereicht" && (200..=299).contains(&status)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{
        KOSTEN_MAX, Kosten, OPTIONEN, PROJEKT, Preis, ganzzahl, ist_startlast, lies, waehrung_ok,
    };

    fn preis(ein: u64, aus: u64) -> Preis {
        Preis {
            preis_ein: ein,
            preis_aus: aus,
            waehrung: "EUR".to_owned(),
            einheit: 9,
        }
    }

    fn werte(paare: &[(&str, &str)]) -> BTreeMap<String, String> {
        paare
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    #[test]
    fn the_cost_is_exact_and_never_overflows() {
        assert_eq!(preis(3000, 15000).kosten(1200, 300), Some(8_100_000));
        assert_eq!(preis(3000, 15000).kosten(100_000, 0), Some(300_000_000));
        assert_eq!(preis(0, 0).kosten(4_294_967_295, 4_294_967_295), Some(0));
        assert_eq!(preis(1, 0).kosten(7, 9), Some(7));
        assert_eq!(preis(0, 1).kosten(7, 9), Some(9));
        assert_eq!(
            preis(1_000_000, 1_000_000).kosten(4_294_967_295, 4_294_967_295),
            Some(KOSTEN_MAX)
        );
        const { assert!(KOSTEN_MAX < 1 << 53) };
        // Out of range: no number at all, never a wrapped one.
        assert_eq!(preis(1_000_001, 0).kosten(1, 0), None);
        assert_eq!(preis(0, 1_000_001).kosten(0, 1), None);
        assert_eq!(preis(1, 1).kosten(4_294_967_296, 0), None);
        assert_eq!(preis(1, 1).kosten(0, 4_294_967_296), None);
        assert_eq!(preis(1, 1).kosten(u64::MAX, u64::MAX), None);
        let mut falsch = preis(1, 1);
        falsch.einheit = 10;
        assert_eq!(falsch.kosten(1, 1), None);
        falsch.einheit = 9;
        falsch.waehrung = "eur".to_owned();
        assert_eq!(falsch.kosten(1, 1), None);
    }

    #[test]
    fn a_number_has_digits_only() {
        assert_eq!(ganzzahl("0", 7), Some(0));
        assert_eq!(ganzzahl("1000000", 7), Some(1_000_000));
        assert_eq!(ganzzahl("9", 1), Some(9));
        for falsch in [
            "", "01", "+1", "-1", "1.5", "1e3", " 1", "1 ", "\u{663}", "10000000",
        ] {
            assert_eq!(ganzzahl(falsch, 7), None, "{falsch:?}");
        }
        assert_eq!(ganzzahl("10", 1), None);
    }

    #[test]
    fn a_currency_has_three_capitals() {
        assert!(waehrung_ok("EUR"));
        for falsch in ["eur", "EURO", "EU", "", "E1R", "\u{20ac}"] {
            assert!(!waehrung_ok(falsch), "{falsch:?}");
        }
    }

    #[test]
    fn the_cost_options_are_all_four_or_none() {
        let alle = [
            (OPTIONEN[0], "3000"),
            (OPTIONEN[1], "15000"),
            (OPTIONEN[2], "EUR"),
            (OPTIONEN[3], "9"),
        ];
        let mut w = werte(&alle);
        assert_eq!(
            lies(&mut w),
            Ok(Kosten {
                preis: Some(preis(3000, 15000)),
                projekt: None
            })
        );
        assert!(w.is_empty());
        assert_eq!(lies(&mut BTreeMap::new()), Ok(Kosten::default()));
        let mut mit = werte(&[(PROJEKT, "p-1")]);
        assert_eq!(
            lies(&mut mit),
            Ok(Kosten {
                preis: None,
                projekt: Some("p-1".to_owned())
            })
        );
        for n in 1..4 {
            assert_eq!(lies(&mut werte(&alle[..n])), Err(()), "{n}");
        }
        for (i, falsch) in [(0, "1000001"), (1, "-1"), (2, "eur"), (3, "10"), (3, "09")] {
            let mut a = alle;
            a[i].1 = falsch;
            assert_eq!(lies(&mut werte(&a)), Err(()), "{falsch}");
        }
        assert_eq!(lies(&mut werte(&[(PROJEKT, "P-1")])), Err(()));
    }

    #[test]
    fn only_the_first_success_is_the_start_load() {
        assert!(ist_startlast(true, "weitergereicht", 200, true));
        assert!(ist_startlast(true, "weitergereicht", 299, true));
        assert!(!ist_startlast(false, "weitergereicht", 200, true));
        assert!(!ist_startlast(true, "weitergereicht", 199, true));
        assert!(!ist_startlast(true, "weitergereicht", 300, true));
        assert!(!ist_startlast(true, "weitergereicht", 401, true));
        assert!(!ist_startlast(true, "abgelehnt", 200, true));
    }

    #[test]
    fn a_request_without_tools_is_never_the_start_load() {
        assert!(!ist_startlast(true, "weitergereicht", 200, false));
        assert!(!ist_startlast(true, "weitergereicht", 299, false));
    }
}
