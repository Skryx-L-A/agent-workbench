//! The choice of a model inside a stage (contract `modellwahl`, section 12; requirements A29 and A87; decision of the orchestrator,
//! 17.12.2026).
//!
//! A stage is a named list of pairs of a route and a model. The company sets the stages (`modellwahl.stufen`); the program holds no
//! stage name and no model name (A29). [`waehlen`] is a pure function: it takes the name of one stage, the stages, the switch
//! `modellwahl.nach_preis`, the prices of `kosten.preise` and the rule "waehlbar" as functions, and gives back one pair or an error.
//!
//! - The price chooses only inside the stage, never one stage lower (A87): only the entries of the named stage are looked at.
//! - A stage without a waehlbar pair is [`StufenFehler::Leer`]; the next stage is never tried.
//! - With the switch off the first waehlbar pair of the list wins. With it on a free pair goes first, then the smallest sum of the
//!   two prices; a tie goes to the earlier pair of the list; a pair without a price comes after every pair with one.

/// The prefix of a model field that names a stage instead of a model (`stufe:<name>`).
pub const VORSATZ: &str = "stufe:";
/// Code of a name that is no stage of the company.
pub const CODE_STUFE_UNBEKANNT: &str = "modellwahl.stufe_unbekannt";
/// Code of a stage without a waehlbar pair.
pub const CODE_STUFE_LEER: &str = "modellwahl.stufe_leer";

/// One stage: its name and its pairs of a route and a model in the order of the company (the first pair is the first choice).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stufe {
    /// The name of the stage (`^[a-z0-9][a-z0-9._-]{0,63}$` in the catalogue).
    pub name: String,
    /// The pairs `(route, modell)` in the order of the list.
    pub eintraege: Vec<(String, String)>,
}

/// The price of a pair per token, in the unit of `kosten.preise` (whole numbers from 0, the limit of the catalogue is 1 000 000).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preis {
    /// The price per input token.
    pub ein: u32,
    /// The price per output token.
    pub aus: u32,
}

/// Why no pair comes back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StufenFehler {
    /// No stage of this name.
    Unbekannt,
    /// The stage has no waehlbar pair.
    Leer,
}

impl StufenFehler {
    /// [`CODE_STUFE_UNBEKANNT`] or [`CODE_STUFE_LEER`].
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            StufenFehler::Unbekannt => CODE_STUFE_UNBEKANNT,
            StufenFehler::Leer => CODE_STUFE_LEER,
        }
    }
}

/// The name of the stage that `modell` names (`stufe:<name>`), or `None` for a model without the prefix.
#[must_use]
pub fn stufenname(modell: &str) -> Option<&str> {
    modell.strip_prefix(VORSATZ)
}

/// The rank of a pair under the switch `nach_preis`: a price sorts by the sum of its two prices (a free pair has the sum 0, the
/// smallest), and a pair without a price after all of them.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Rang {
    Summe(u64),
    Unbekannt,
}

/// The pair of the stage `stufe` that the choice takes (A87). `preise` gives the price of a route and a model, `None` without one;
/// `waehlbar` says whether a route and a model may be started (the rule "waehlbar" of section 4 and what the caller can start).
///
/// # Errors
///
/// [`StufenFehler::Unbekannt`] if `stufen` has no stage of the name `stufe`; [`StufenFehler::Leer`] if no pair of that stage is
/// waehlbar. The pairs of another stage are never looked at.
pub fn waehlen<'a>(
    stufe: &str,
    stufen: &'a [Stufe],
    nach_preis: bool,
    preise: impl Fn(&str, &str) -> Option<Preis>,
    waehlbar: impl Fn(&str, &str) -> bool,
) -> Result<(&'a str, &'a str), StufenFehler> {
    let stufe = stufen
        .iter()
        .find(|s| s.name == stufe)
        .ok_or(StufenFehler::Unbekannt)?;
    let mut kandidaten = stufe
        .eintraege
        .iter()
        .map(|(r, m)| (r.as_str(), m.as_str()))
        .filter(|(r, m)| waehlbar(r, m));
    let gewaehlt = if nach_preis {
        // `min_by_key` gives the first of equal ranks, so a tie goes to the earlier pair of the list
        kandidaten.min_by_key(|(r, m)| {
            preise(r, m).map_or(Rang::Unbekannt, |p| {
                Rang::Summe(u64::from(p.ein) + u64::from(p.aus))
            })
        })
    } else {
        kandidaten.next()
    };
    gewaehlt.ok_or(StufenFehler::Leer)
}
