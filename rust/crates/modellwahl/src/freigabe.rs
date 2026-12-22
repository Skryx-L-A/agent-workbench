//! The release of models (contract `rust/spec/modellwahl/README.md`, section 13; A196 a): a model is waehlbar only if the
//! admin released it for its provider.
//!
//! The admin sets the release in the key `modellfreigabe` of the levels (contract `regelebenen`, section 15.25). The core service
//! folds the levels with `regelebenen::modellfreigabe::wirksam` and hands the result to this reader, as JSON in the form of
//! that function or as entries ([`Freigaben::aus_eintraegen`]). This crate does not depend on `regelebenen`.
//!
//! - [`Freigaben::freigegeben`]: the entry of the pair of provider and model, else the entry of its provider
//!   (`neue_modelle` `sofort`), else not released (`nach_freigabe`, the default). The same model at another provider is a pair
//!   of its own.
//! - [`nur_freigegebene`]: the list without the models that are not released. [`crate::lage`], [`crate::wahl_der_werkbank`]
//!   and [`crate::tragfaehig`] take this list unchanged, so a model that is not released is in lage 3 (or every model, lage 2),
//!   and no new code comes up.
//!
//! The release does not depend on a measurement: a model that is gone from the latest list is not waehlbar because it is not
//! in the list, and when the same model of the same provider comes back, its entry holds again (section 13, cases
//! `wiederkehr-*`).

use std::collections::BTreeMap;

use einstellungen::json::{Wert, feld};

use crate::Liste;

/// The values of `neue_modelle` (contract `regelebenen`, section 15.25): released at once, or only by an entry of the model.
pub const NEUE_MODELLE: [&str; 2] = ["sofort", "nach_freigabe"];

/// A pair of provider and model; `None` is the entry of the provider for each of its models without an own entry.
type Paar = (String, Option<String>);

/// The effective release per pair of provider and model, as the levels give it. Without an entry nothing is released
/// ([`Freigaben::default`]), and so is every model of a reader that has no valid release (fail closed).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Freigaben {
    /// Per pair of provider and model (`None` for the entry of the provider) the release.
    paare: BTreeMap<Paar, bool>,
}

impl Freigaben {
    /// The release from entries of provider, model (`None` for the entry of the provider) and release. A later entry of the
    /// same pair replaces an earlier one; the fold over the levels gives each pair once.
    #[must_use]
    pub fn aus_eintraegen<I>(eintraege: I) -> Freigaben
    where
        I: IntoIterator<Item = (String, Option<String>, bool)>,
    {
        Freigaben {
            paare: eintraege
                .into_iter()
                .map(|(a, m, frei)| ((a, m), frei))
                .collect(),
        }
    }

    /// Reads the release from a list in the form of `regelebenen::modellfreigabe::wirksam` (contract `regelebenen`, section
    /// 15.25): each entry exactly `{"anbieter", "neue_modelle"}` or `{"anbieter", "modell", "freigegeben"}`, each with or
    /// without `herkunft` (a text). `None` for any other form, also for a pair twice: the caller then releases nothing.
    #[must_use]
    pub fn aus_wert(wert: &Wert) -> Option<Freigaben> {
        let Wert::Liste(liste) = wert else {
            return None;
        };
        let mut paare = BTreeMap::new();
        for x in liste {
            let (paar, frei) = eintrag(x)?;
            if paare.insert(paar, frei).is_some() {
                return None;
            }
        }
        Some(Freigaben { paare })
    }

    /// `true` if `modell` of `anbieter` is released: its own entry, else the entry of its provider (`sofort`), else `false`
    /// (`nach_freigabe`). Names count byte for byte.
    #[must_use]
    pub fn freigegeben(&self, anbieter: &str, modell: &str) -> bool {
        let paar = |m: Option<&str>| (anbieter.to_owned(), m.map(str::to_owned));
        self.paare
            .get(&paar(Some(modell)))
            .or_else(|| self.paare.get(&paar(None)))
            .copied()
            .unwrap_or(false)
    }
}

/// `true` for a provider in identifier form: `^[a-z0-9][a-z0-9._-]{0,63}$` (contract `regelebenen`, section 15.1).
fn kennung_gilt(t: &str) -> bool {
    let b = t.as_bytes();
    (1..=64).contains(&b.len())
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter()
            .all(|x| x.is_ascii_lowercase() || x.is_ascii_digit() || b"._-".contains(x))
}

/// One entry of the list of [`Freigaben::aus_wert`] as its pair and release, `None` for another form.
fn eintrag(x: &Wert) -> Option<(Paar, bool)> {
    let Wert::Objekt(o) = x else {
        return None;
    };
    let text = |name: &str| match feld(o, name) {
        Some(Wert::Text(t)) => Some(t.as_str()),
        _ => None,
    };
    let herkunft = match feld(o, "herkunft") {
        None => 0,
        Some(Wert::Text(_)) => 1,
        Some(_) => return None,
    };
    let anbieter = text("anbieter").filter(|a| kennung_gilt(a))?.to_owned();
    if let Some(n) = feld(o, "neue_modelle") {
        let n = match n {
            Wert::Text(t) if NEUE_MODELLE.contains(&t.as_str()) => t,
            _ => return None,
        };
        return (o.len() == 2 + herkunft).then_some(((anbieter, None), n == "sofort"));
    }
    let modell = text("modell").filter(|m| m.len() <= 128 && name_form(m))?;
    let Some(Wert::Bool(frei)) = feld(o, "freigegeben") else {
        return None;
    };
    (o.len() == 3 + herkunft).then_some(((anbieter, Some(modell.to_owned())), *frei))
}

/// The form of a model name in the key: 1 to 128 bytes of `[A-Za-z0-9._:/@+-]` (contract 1). A name of a list passes
/// [`crate::name_gilt`] as well, which is stricter; a release for another name never meets a model of a list.
fn name_form(m: &str) -> bool {
    !m.is_empty()
        && m.bytes()
            .all(|b| b.is_ascii_alphanumeric() || crate::TRENNER.contains(&b))
}

/// The list without the models that `freigaben` does not release for the provider of the list (section 13). Every other field
/// stays, so the rules of section 4 apply unchanged: a model that is not released is not in the list (lage 3), and a list
/// without a released model that is `ja` is lage 2. A list `nicht_geprueft` stays as it is.
#[must_use]
pub fn nur_freigegebene(liste: &Liste, freigaben: &Freigaben) -> Liste {
    let mut l = liste.clone();
    l.modelle
        .retain(|e| freigaben.freigegeben(&liste.anbieter, &e.modell));
    l
}
