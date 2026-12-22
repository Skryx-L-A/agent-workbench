//! The release of models per provider and model (contract `rust/spec/regelebenen/README.md`, section 15.25; A196 a): the key
//! `modellfreigabe` over the levels `firma`, the group and the person, and the effective release that the reader of the model
//! list reads (contract `rust/spec/modellwahl/README.md`, section 13).
//!
//! A pure function: it takes the state of the levels and the pseudonym of the person and hands back values. It opens no file and
//! asks no service, and it reads no list of a measurement: an entry stands whether its model is measured or not, so the setting
//! of a model that is gone holds again when the same model of the same provider comes back (A196).
//!
//! The default without an entry is `nach_freigabe`: only an entry releases a model. Unlike `modellklassen` the levels know this
//! default, so a lower level that releases what the levels above do not release is a loosening (stage 8 of 15.4), also for a pair
//! that has no entry above.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::Stand;
use crate::katalog::{self, Freigabeteil, MODELLFREIGABE};
use crate::modellklassen::ebenen;

/// A pair of provider and model; `None` is the entry of the provider for each of its models without an own entry.
type Paar = (String, Option<String>);

/// The release of one pair while the levels are folded.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Stelle {
    /// Released: `freigegeben: true`, for the entry of a provider `sofort`.
    frei: bool,
    /// The lowest level that changed the release; the default counts as `firma`.
    herkunft: String,
}

type Falte = BTreeMap<Paar, Stelle>;

/// The statement of one level for `paar`: the entry of the pair, else for a model the entry of its provider; `None` without
/// either (the level says nothing).
fn aussage(eintraege: &[Freigabeteil<'_>], paar: &Paar) -> Option<bool> {
    let (anbieter, modell) = (paar.0.as_str(), paar.1.as_deref());
    let finde = |m: Option<&str>| {
        eintraege
            .iter()
            .find(|(a, x, _)| *a == anbieter && *x == m)
            .map(|(_, _, f)| *f)
    };
    finde(modell).or_else(|| modell.and_then(|_| finde(None)))
}

/// The company sets the release, also for a pair it releases at once (A196 a). A value that is not the form gives no entry;
/// `setzen` never stores one, and [`wirksam`] refuses it before.
fn firma(wert: &Value) -> Falte {
    katalog::freigabeliste(wert)
        .unwrap_or_default()
        .into_iter()
        .map(|(a, m, frei)| {
            (
                (a.to_owned(), m.map(str::to_owned)),
                Stelle {
                    frei,
                    herkunft: "firma".to_owned(),
                },
            )
        })
        .collect()
}

/// One lower level `name` with the value `neu` folds into `falte` (section 5.2, direction `schnitt`):
///
/// - A pair that this level names first takes the release above: for a model the entry of its provider in `falte`, else the
///   default `nach_freigabe` with the origin `firma`.
/// - Then each pair keeps its release only if this level does not withdraw it: the entry of the pair on this level, else for a
///   model the entry of its provider on this level. So an entry of a provider below narrows every model of that provider, also
///   one with an entry of its own above, as in `modellklassen` (decision on A194, 04.12.2026).
///
/// A value that is not the form withdraws every release (fail closed); `setzen` never stores one.
fn schritt(falte: &mut Falte, neu: &Value, name: &str) {
    let Some(eintraege) = katalog::freigabeliste(neu) else {
        for s in falte.values_mut() {
            if s.frei {
                s.frei = false;
                name.clone_into(&mut s.herkunft);
            }
        }
        return;
    };
    let erste: Vec<(Paar, Stelle)> = eintraege
        .iter()
        .map(|(a, m, _)| ((*a).to_owned(), m.map(str::to_owned)))
        .filter(|p| !falte.contains_key(p))
        .map(|p| {
            let oben =
                p.1.as_ref()
                    .and_then(|_| falte.get(&(p.0.clone(), None)))
                    .cloned()
                    .unwrap_or_else(|| Stelle {
                        frei: false,
                        herkunft: "firma".to_owned(),
                    });
            (p, oben)
        })
        .collect();
    falte.extend(erste);
    for (paar, s) in &mut *falte {
        if s.frei && aussage(&eintraege, paar) == Some(false) {
            s.frei = false;
            name.clone_into(&mut s.herkunft);
        }
    }
}

/// The value of one pair in the form of the key: `{"anbieter", "neue_modelle"}` for a provider, `{"anbieter", "modell",
/// "freigegeben"}` for a pair.
fn eintrag_als_wert(anbieter: &str, modell: Option<&str>, frei: bool) -> Map<String, Value> {
    let mut o = Map::new();
    o.insert("anbieter".to_owned(), Value::from(anbieter));
    match modell {
        Some(m) => {
            o.insert("modell".to_owned(), Value::from(m));
            o.insert("freigegeben".to_owned(), Value::Bool(frei));
        }
        None => {
            o.insert(
                "neue_modelle".to_owned(),
                Value::from(katalog::NEUE_MODELLE[usize::from(!frei)]),
            );
        }
    }
    o
}

/// The release as a list in the form of the key, sorted by provider and model byte for byte (the entry of the provider first).
fn als_liste(falte: &Falte) -> Value {
    Value::Array(
        falte
            .iter()
            .map(|((a, m), s)| Value::Object(eintrag_als_wert(a, m.as_deref(), s.frei)))
            .collect(),
    )
}

/// The effective value of `modellfreigabe` and its origin over `kette` (the company first) for `sicht` and the check of a
/// loosening (15.5, 15.4 stage 8): the list of [`als_liste`]. The origin is the lowest level that changed the list; the default
/// `[]` counts as `firma`.
pub(crate) fn zusammen(kette: &[(String, Option<&Map<String, Value>>)]) -> (Value, String) {
    let mut falte = Falte::new();
    let mut herkunft = "firma".to_owned();
    for (name, werte) in kette {
        let Some(neu) = werte.and_then(|w| w.get(MODELLFREIGABE)) else {
            continue;
        };
        if name == "firma" {
            falte = firma(neu);
            continue;
        }
        let vorher = als_liste(&falte);
        schritt(&mut falte, neu, name);
        if als_liste(&falte) != vorher {
            herkunft.clone_from(name);
        }
    }
    (als_liste(&falte), herkunft)
}

/// `true` if `neu` of a lower level releases a pair or a provider that the release above (`oben`, the list of [`zusammen`]) does
/// not release, after [`katalog::freigegeben_in`]: the entry of the same pair above, else for a model the entry of its provider
/// above, else `nach_freigabe`. Unlike `modellklassen` a pair without an entry above is no exception: the default is known here.
pub(crate) fn ist_lockerung(oben: &Value, neu: &Value) -> bool {
    let oben = katalog::freigabeliste(oben).unwrap_or_default();
    katalog::freigabeliste(neu).is_some_and(|l| {
        l.iter()
            .any(|(a, m, frei)| *frei && !katalog::freigegeben_in(&oben, a, *m))
    })
}

/// Why there is no effective release. Every error is fail closed: the caller releases no model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Freigabefehler {
    /// A value of `modellfreigabe` on a level that counts fails its line of the catalogue (stage 7 of 15.4) or is `null`.
    Wert,
}

impl Freigabefehler {
    /// The fixed code of the error (15.25).
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Freigabefehler::Wert => "ebenen.wert_ungueltig",
        }
    }
}

/// The effective release of one pair (15.25).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Modellfreigabe {
    /// The provider, the same name as `anbieter` of the list of the model choice (contract `modellwahl`, section 1).
    pub anbieter: String,
    /// The model; `None` for the entry of the provider, which holds for each of its models without an own entry (A196 a).
    pub modell: Option<String>,
    /// Released: for a pair `freigegeben`, for a provider `neue_modelle` `sofort`.
    pub freigegeben: bool,
    /// `firma`, `gruppe <schluessel>` or `nutzer`: the lowest level that changed the release.
    pub herkunft: String,
}

impl Modellfreigabe {
    /// The release as JSON: the form of the key (`neue_modelle` for a provider, `modell` and `freigegeben` for a pair) and
    /// `herkunft`. The reader of the model list reads exactly this form (`modellwahl::freigabe::Freigaben::aus_wert`).
    #[must_use]
    pub fn als_wert(&self) -> Value {
        let mut o = eintrag_als_wert(&self.anbieter, self.modell.as_deref(), self.freigegeben);
        o.insert("herkunft".to_owned(), Value::from(self.herkunft.as_str()));
        Value::Object(o)
    }
}

/// The effective release per pair of provider and model for the person `wer` (a pseudonym, 15.2) or, without a person, for the
/// level `firma` alone (15.25). The reader of the model list reads it (contract `modellwahl`, section 13).
///
/// - Each pair that a level names stands once, sorted by provider and then model byte for byte, the entry of the provider first.
///   A pair that no level names is not in the list: its model takes the entry of its provider, else `nach_freigabe`.
/// - The company releases, also at once for every new model of a provider (`sofort`). A group and the person only withdraw: a
///   release holds only if no level below withdraws it, also by an entry of the provider below for a model with an entry of its
///   own above.
///
/// # Errors
/// [`Freigabefehler::Wert`] if a value of `modellfreigabe` on a level that counts is not its form, or `null`.
pub fn wirksam(stand: &Stand, wer: Option<&str>) -> Result<Vec<Modellfreigabe>, Freigabefehler> {
    let e = katalog::eintrag(MODELLFREIGABE).ok_or(Freigabefehler::Wert)?;
    let mut falte = Falte::new();
    for (name, werte) in ebenen(stand, wer) {
        let Some(neu) = werte.and_then(|w| w.get(MODELLFREIGABE)) else {
            continue;
        };
        if !katalog::wert_gueltig(e, neu, &stand.klassen, &stand.gruppen) {
            return Err(Freigabefehler::Wert);
        }
        if name == "firma" {
            falte = firma(neu);
        } else {
            schritt(&mut falte, neu, &name);
        }
    }
    Ok(falte
        .into_iter()
        .map(|((anbieter, modell), s)| Modellfreigabe {
            anbieter,
            modell,
            freigegeben: s.frei,
            herkunft: s.herkunft,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{Freigabefehler, ist_lockerung, wirksam, zusammen};
    use crate::Stand;

    const U: &str = "ps_00000000000000000000000000000c01";

    #[allow(clippy::needless_pass_by_value)]
    fn stand(firma: Value, gruppe: Value, nutzer: Value) -> Stand {
        Stand::aus_wert(&json!({
            "klassen": ["oeffentlich", "intern", "kundendaten"], "admins": [],
            "gruppen": {"g-eins": [U]},
            "werte": {"firma": {"modellfreigabe": firma}, "gruppen": {"g-eins": {"modellfreigabe": gruppe}},
                      "nutzer": {U: {"modellfreigabe": nutzer}}}
        }))
        .expect("state")
    }

    fn werte(s: &Stand, wer: Option<&str>) -> Value {
        Value::from(
            wirksam(s, wer)
                .expect("release")
                .iter()
                .map(super::Modellfreigabe::als_wert)
                .collect::<Vec<_>>(),
        )
    }

    #[test]
    fn without_entries_nothing_is_released() {
        let s = stand(json!([]), json!([]), json!([]));
        assert_eq!(werte(&s, Some(U)), json!([]));
    }

    #[test]
    fn the_company_releases_and_sorts() {
        let s = stand(
            json!([{"anbieter": "b", "neue_modelle": "nach_freigabe"},
                   {"anbieter": "a", "modell": "m", "freigegeben": false},
                   {"anbieter": "a", "neue_modelle": "sofort"},
                   {"anbieter": "b", "modell": "n", "freigegeben": true}]),
            json!([]),
            json!([]),
        );
        assert_eq!(
            werte(&s, None),
            json!([
                {"anbieter": "a", "neue_modelle": "sofort", "herkunft": "firma"},
                {"anbieter": "a", "modell": "m", "freigegeben": false, "herkunft": "firma"},
                {"anbieter": "b", "neue_modelle": "nach_freigabe", "herkunft": "firma"},
                {"anbieter": "b", "modell": "n", "freigegeben": true, "herkunft": "firma"}
            ])
        );
    }

    #[test]
    fn a_provider_below_withdraws_a_model_above() {
        let s = stand(
            json!([{"anbieter": "a", "modell": "m", "freigegeben": true},
                   {"anbieter": "c", "neue_modelle": "sofort"}]),
            json!([{"anbieter": "a", "neue_modelle": "nach_freigabe"}]),
            json!([{"anbieter": "c", "modell": "x", "freigegeben": true}]),
        );
        assert_eq!(
            werte(&s, Some(U)),
            json!([
                {"anbieter": "a", "neue_modelle": "nach_freigabe", "herkunft": "firma"},
                {"anbieter": "a", "modell": "m", "freigegeben": false, "herkunft": "gruppe g-eins"},
                {"anbieter": "c", "neue_modelle": "sofort", "herkunft": "firma"},
                {"anbieter": "c", "modell": "x", "freigegeben": true, "herkunft": "firma"}
            ])
        );
        // without the person only the company counts
        assert_eq!(werte(&s, None).as_array().map(Vec::len), Some(2));
    }

    #[test]
    fn a_lower_level_never_releases() {
        let s = stand(
            json!([{"anbieter": "a", "neue_modelle": "nach_freigabe"}]),
            json!([{"anbieter": "a", "neue_modelle": "sofort"}, {"anbieter": "b", "modell": "n", "freigegeben": true}]),
            json!([{"anbieter": "a", "modell": "m", "freigegeben": true}]),
        );
        assert_eq!(
            werte(&s, Some(U)),
            json!([
                {"anbieter": "a", "neue_modelle": "nach_freigabe", "herkunft": "firma"},
                {"anbieter": "a", "modell": "m", "freigegeben": false, "herkunft": "firma"},
                {"anbieter": "b", "modell": "n", "freigegeben": false, "herkunft": "firma"}
            ])
        );
    }

    #[test]
    fn an_invalid_value_is_an_error() {
        for (f, g, n) in [
            (
                json!([{"anbieter": "a", "neue_modelle": "immer"}]),
                json!([]),
                json!([]),
            ),
            (json!([]), json!(null), json!([])),
            (
                json!([]),
                json!([]),
                json!([{"anbieter": "a", "modell": "m", "freigegeben": true},
                       {"anbieter": "a", "modell": "m", "freigegeben": false}]),
            ),
        ] {
            let s = stand(f, g, n);
            assert_eq!(wirksam(&s, Some(U)), Err(Freigabefehler::Wert));
            assert_eq!(Freigabefehler::Wert.code(), "ebenen.wert_ungueltig");
        }
    }

    #[test]
    fn an_invalid_value_below_withdraws_every_release() {
        let firma = json!({"modellfreigabe": [{"anbieter": "a", "neue_modelle": "sofort"},
                                              {"anbieter": "b", "modell": "n", "freigegeben": false}]});
        let gruppe = json!({"modellfreigabe": "kaputt"});
        let (firma, gruppe) = (firma.as_object().cloned(), gruppe.as_object().cloned());
        let kette = [
            ("firma".to_owned(), firma.as_ref()),
            ("gruppe g-eins".to_owned(), gruppe.as_ref()),
        ];
        assert_eq!(
            zusammen(&kette),
            (
                json!([{"anbieter": "a", "neue_modelle": "nach_freigabe"},
                       {"anbieter": "b", "modell": "n", "freigegeben": false}]),
                "gruppe g-eins".to_owned()
            )
        );
    }

    #[test]
    fn loosening_against_the_release_above() {
        let oben = json!([{"anbieter": "a", "neue_modelle": "sofort"},
                          {"anbieter": "a", "modell": "m", "freigegeben": false},
                          {"anbieter": "b", "modell": "n", "freigegeben": true}]);
        let lockert = |neu: Value| ist_lockerung(&oben, &neu);
        assert!(lockert(
            json!([{"anbieter": "a", "modell": "m", "freigegeben": true}])
        ));
        assert!(lockert(
            json!([{"anbieter": "b", "neue_modelle": "sofort"}])
        ));
        assert!(
            lockert(json!([{"anbieter": "c", "modell": "x", "freigegeben": true}])),
            "a pair without an entry above: nach_freigabe"
        );
        assert!(!lockert(
            json!([{"anbieter": "a", "modell": "x", "freigegeben": true}])
        ));
        assert!(!lockert(
            json!([{"anbieter": "a", "neue_modelle": "sofort"}])
        ));
        assert!(!lockert(
            json!([{"anbieter": "b", "modell": "n", "freigegeben": true}])
        ));
        assert!(!lockert(
            json!([{"anbieter": "a", "neue_modelle": "nach_freigabe"},
                                 {"anbieter": "c", "modell": "x", "freigegeben": false}])
        ));
        assert!(!lockert(json!([])));
    }
}
