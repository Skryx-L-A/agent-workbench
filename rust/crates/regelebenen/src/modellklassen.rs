//! The data classes per provider and model (contract `rust/spec/regelebenen/README.md`, section 15.20; A194, A196 b): the key
//! `modellklassen` over the levels `firma`, the group and the person, and the effective selection that the data gate reads.
//!
//! A pure function: it takes the state of the levels and the pseudonym of the person and hands back values. It opens no file and
//! asks no service. The safe default for a pair without an entry of the company (a cloud model sees every class except the highest,
//! a local model every class) is set by the data gate (contract `datentor`, addendum A194, point 3), not here: the levels do not
//! know whether a provider is a cloud or a local one.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};

use crate::Stand;
use crate::katalog::{self, MODELLKLASSEN};

/// A pair of provider and model; `None` is the entry of the provider for each of its models without an own entry.
type Paar = (String, Option<String>);

/// The selection of one pair while the levels are folded.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Auswahl {
    /// Positions in `klassen`.
    klassen: BTreeSet<usize>,
    /// The lowest level that changed the selection.
    herkunft: String,
    /// `true` if the company has no entry for the pair: the gate intersects with its safe default.
    sicher: bool,
}

type Falte = BTreeMap<Paar, Auswahl>;

/// One entry of a value as [`katalog::modellklasse`] reads it: provider, model and the positions of its classes.
type Gelesen<'a> = (&'a str, Option<&'a str>, Vec<usize>);

/// One entry of the form of the key as texts: the pair of provider and model and its classes.
type Paarklassen<'a> = ((&'a str, Option<&'a str>), Vec<&'a str>);

/// The entries of one value; `None` if it is not the form of 15.20.
fn lesen<'a>(wert: &'a Value, klassen: &[String]) -> Option<Vec<Gelesen<'a>>> {
    wert.as_array()?
        .iter()
        .map(|x| katalog::modellklasse(x, klassen))
        .collect()
}

/// The selection of the company: each entry as it stands. A value that is not the form gives no entry; `setzen` never stores one,
/// and [`wirksam`] refuses it before.
fn firma(wert: &Value, klassen: &[String]) -> Falte {
    lesen(wert, klassen)
        .unwrap_or_default()
        .into_iter()
        .map(|(a, m, k)| {
            (
                (a.to_owned(), m.map(str::to_owned)),
                Auswahl {
                    klassen: k.into_iter().collect(),
                    herkunft: "firma".to_owned(),
                    sicher: false,
                },
            )
        })
        .collect()
}

/// One lower level `name` with the value `neu` narrows `falte` (section 5.2, direction `schnitt`; decision on A194, 04.12.2026):
///
/// - An entry with a model intersects the selection that holds above for the pair: its own entry, else the entry of its provider.
///   Without either it takes its own selection and stays `sicher`.
/// - An entry without a model intersects every pair of its provider, also those with an own entry above, and the entry of the
///   provider itself; without one above it becomes that entry and stays `sicher`.
///
/// A value that is not the form narrows every pair to nothing (fail closed); `setzen` never stores one.
fn schritt(falte: &mut Falte, neu: &Value, name: &str, klassen: &[String]) {
    let Some(eintraege) = lesen(neu, klassen) else {
        for a in falte.values_mut() {
            if !a.klassen.is_empty() {
                a.klassen.clear();
                name.clone_into(&mut a.herkunft);
            }
        }
        return;
    };
    for (anbieter, modell, lagen) in &eintraege {
        let Some(modell) = modell else {
            continue;
        };
        let lagen: BTreeSet<usize> = lagen.iter().copied().collect();
        let paar = ((*anbieter).to_owned(), Some((*modell).to_owned()));
        let oben = falte
            .get(&paar)
            .or_else(|| falte.get(&((*anbieter).to_owned(), None)))
            .cloned();
        let neu = match oben {
            Some(o) => {
                let schnitt: BTreeSet<usize> = o.klassen.intersection(&lagen).copied().collect();
                Auswahl {
                    herkunft: if schnitt == o.klassen {
                        o.herkunft
                    } else {
                        name.to_owned()
                    },
                    klassen: schnitt,
                    sicher: o.sicher,
                }
            }
            None => Auswahl {
                klassen: lagen,
                herkunft: name.to_owned(),
                sicher: true,
            },
        };
        falte.insert(paar, neu);
    }
    for (anbieter, modell, lagen) in &eintraege {
        if modell.is_some() {
            continue;
        }
        for (paar, a) in falte.iter_mut() {
            if paar.0 == *anbieter {
                let vorher = a.klassen.len();
                a.klassen.retain(|k| lagen.contains(k));
                if a.klassen.len() != vorher {
                    name.clone_into(&mut a.herkunft);
                }
            }
        }
        falte
            .entry(((*anbieter).to_owned(), None))
            .or_insert_with(|| Auswahl {
                klassen: lagen.iter().copied().collect(),
                herkunft: name.to_owned(),
                sicher: true,
            });
    }
}

/// The selection as a list in the form of the key: sorted by provider and model byte for byte (the entry of the provider first),
/// the classes in the order of `klassen`.
fn als_liste(falte: &Falte, klassen: &[String]) -> Value {
    Value::Array(
        falte
            .iter()
            .map(|((anbieter, modell), a)| {
                let mut o = Map::new();
                o.insert("anbieter".to_owned(), Value::from(anbieter.as_str()));
                if let Some(m) = modell {
                    o.insert("modell".to_owned(), Value::from(m.as_str()));
                }
                o.insert(
                    "klassen".to_owned(),
                    Value::from(
                        a.klassen
                            .iter()
                            .filter_map(|k| klassen.get(*k).cloned())
                            .collect::<Vec<_>>(),
                    ),
                );
                Value::Object(o)
            })
            .collect(),
    )
}

/// The pairs and their classes alone, to see whether a level changed the value.
fn kern(falte: &Falte) -> BTreeMap<Paar, BTreeSet<usize>> {
    falte
        .iter()
        .map(|(p, a)| (p.clone(), a.klassen.clone()))
        .collect()
}

/// The effective value of `modellklassen` and its origin over `kette` (the company first) for `sicht` and the check of a loosening
/// (15.5, 15.4 stage 8): the list of [`als_liste`]. The origin is the lowest level that changed the list; the default `[]` counts as
/// `firma`.
pub(crate) fn zusammen(
    kette: &[(String, Option<&Map<String, Value>>)],
    klassen: &[String],
) -> (Value, String) {
    let mut falte = Falte::new();
    let mut herkunft = "firma".to_owned();
    for (name, werte) in kette {
        let Some(neu) = werte.and_then(|w| w.get(MODELLKLASSEN)) else {
            continue;
        };
        if name == "firma" {
            falte = firma(neu, klassen);
            continue;
        }
        let vorher = kern(&falte);
        schritt(&mut falte, neu, name, klassen);
        if kern(&falte) != vorher {
            herkunft.clone_from(name);
        }
    }
    (als_liste(&falte, klassen), herkunft)
}

/// The pair of an entry of the form of the key, with its classes as texts; `None` for anything else.
fn paar_von(x: &Value) -> Option<Paarklassen<'_>> {
    let anbieter = x.get("anbieter")?.as_str()?;
    let modell = x.get("modell").and_then(Value::as_str);
    let klassen = x
        .get("klassen")?
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    Some(((anbieter, modell), klassen))
}

/// `true` if `neu` of a lower level names a class that the selection above (`oben`, the list of [`zusammen`]) does not hold for the
/// same pair; for an entry with a model without its own entry above, the entry of its provider above counts. A pair with no entry
/// above is no loosening: the gate intersects it with its safe default (15.20).
pub(crate) fn ist_lockerung(oben: &Value, neu: &Value) -> bool {
    let oben: Vec<Paarklassen<'_>> = oben
        .as_array()
        .map(|l| l.iter().filter_map(paar_von).collect())
        .unwrap_or_default();
    let finde = |paar: (&str, Option<&str>)| oben.iter().find(|(p, _)| *p == paar).map(|(_, k)| k);
    neu.as_array().is_some_and(|l| {
        l.iter()
            .filter_map(paar_von)
            .any(|((anbieter, modell), klassen)| {
                let grenze = finde((anbieter, modell))
                    .or_else(|| modell.and_then(|_| finde((anbieter, None))));
                grenze.is_some_and(|g| klassen.iter().any(|k| !g.contains(k)))
            })
    })
}

/// Why there is no effective selection. Every error is fail closed: the caller builds no gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modellfehler {
    /// A value of `modellklassen` on a level that counts fails its line of the catalogue (stage 7 of 15.4) or is `null`.
    Wert,
}

impl Modellfehler {
    /// The fixed code of the error (15.20).
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Modellfehler::Wert => "ebenen.wert_ungueltig",
        }
    }
}

/// The effective selection of one pair (15.20).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Modellklasse {
    /// The provider.
    pub anbieter: String,
    /// The model; `None` for the entry of the provider, which holds for each of its models without an own entry (A196 b).
    pub modell: Option<String>,
    /// The classes the model may see, in the order of `klassen`; empty: it sees nothing.
    pub klassen: Vec<String>,
    /// `firma`, `gruppe <schluessel>` or `nutzer`: the lowest level that changed the selection.
    pub herkunft: String,
    /// `true` if the company has no entry for the pair (neither for the model nor for its provider): the gate intersects `klassen`
    /// with its safe default, so a lower level can only narrow it.
    pub sichere_vorgabe: bool,
}

impl Modellklasse {
    /// The selection as JSON: `anbieter`, `modell` only with a model, `klassen`, `herkunft` and `sichere_vorgabe`.
    #[must_use]
    pub fn als_wert(&self) -> Value {
        let mut o = Map::new();
        o.insert("anbieter".to_owned(), Value::from(self.anbieter.as_str()));
        if let Some(m) = &self.modell {
            o.insert("modell".to_owned(), Value::from(m.as_str()));
        }
        o.insert("klassen".to_owned(), Value::from(self.klassen.clone()));
        o.insert("herkunft".to_owned(), Value::from(self.herkunft.as_str()));
        o.insert(
            "sichere_vorgabe".to_owned(),
            Value::Bool(self.sichere_vorgabe),
        );
        Value::Object(o)
    }
}

/// The levels that count for `wer`: the company, every group that lists `wer` (in the order of the company file) and the level of
/// `wer`. Without a person only the company. A person in more than one group gets the intersection of all of them (stricter).
/// The release of models (`modellfreigabe`, 15.25) folds over the same levels.
pub(crate) fn ebenen<'s>(
    stand: &'s Stand,
    wer: Option<&str>,
) -> Vec<(String, Option<&'s Map<String, Value>>)> {
    let w = &stand.werte;
    let mut ebenen = vec![("firma".to_owned(), Some(&w.firma))];
    if let Some(wer) = wer {
        ebenen.extend(
            stand
                .gruppen
                .iter()
                .filter(|(_, m)| m.iter().any(|x| x == wer))
                .map(|(g, _)| (format!("gruppe {g}"), w.gruppen.get(g))),
        );
        ebenen.push(("nutzer".to_owned(), w.nutzer.get(wer)));
    }
    ebenen
}

/// The effective selection per pair of provider and model for the person `wer` (a pseudonym, 15.2) or, without a person, for the
/// level `firma` alone (15.20). The data gate reads it.
///
/// - Each pair that a level names stands once, sorted by provider and then model byte for byte, the entry of the provider (without
///   a model) first. A pair that no level names is not in the list: "no entry". The gate then takes the entry of its provider from
///   the list, else its safe default (contract `datentor`, addendum A194, point 3).
/// - The company sets the selection, also looser than the safe default (A194). A group and the person only narrow it: the
///   intersection with the selection above, also an entry of a provider below for a model with its own entry above (decision on
///   A194, 04.12.2026).
/// - `sichere_vorgabe` says that the company has no entry for the pair; the gate intersects with its safe default.
///
/// # Errors
/// [`Modellfehler::Wert`] if a value of `modellklassen` on a level that counts is not its form, or `null`.
pub fn wirksam(stand: &Stand, wer: Option<&str>) -> Result<Vec<Modellklasse>, Modellfehler> {
    let e = katalog::eintrag(MODELLKLASSEN).ok_or(Modellfehler::Wert)?;
    let mut falte = Falte::new();
    for (name, werte) in ebenen(stand, wer) {
        let Some(neu) = werte.and_then(|w| w.get(MODELLKLASSEN)) else {
            continue;
        };
        if !katalog::wert_gueltig(e, neu, &stand.klassen, &stand.gruppen) {
            return Err(Modellfehler::Wert);
        }
        if name == "firma" {
            falte = firma(neu, &stand.klassen);
        } else {
            schritt(&mut falte, neu, &name, &stand.klassen);
        }
    }
    Ok(falte
        .into_iter()
        .map(|((anbieter, modell), a)| Modellklasse {
            anbieter,
            modell,
            klassen: a
                .klassen
                .iter()
                .filter_map(|k| stand.klassen.get(*k).cloned())
                .collect(),
            herkunft: a.herkunft,
            sichere_vorgabe: a.sicher,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{Modellfehler, ist_lockerung, wirksam};
    use crate::Stand;

    const U: &str = "ps_00000000000000000000000000000c01";

    #[allow(clippy::needless_pass_by_value)]
    fn stand(firma: Value, gruppe: Value, nutzer: Value) -> Stand {
        Stand::aus_wert(&json!({
            "klassen": ["oeffentlich", "intern", "kundendaten"], "admins": [],
            "gruppen": {"g-eins": [U]},
            "werte": {"firma": {"modellklassen": firma}, "gruppen": {"g-eins": {"modellklassen": gruppe}},
                      "nutzer": {U: {"modellklassen": nutzer}}}
        }))
        .expect("state")
    }

    fn werte(s: &Stand, wer: Option<&str>) -> Value {
        Value::from(
            wirksam(s, wer)
                .expect("selection")
                .iter()
                .map(super::Modellklasse::als_wert)
                .collect::<Vec<_>>(),
        )
    }

    #[test]
    fn without_entries_nothing() {
        let s = stand(json!([]), json!([]), json!([]));
        assert_eq!(werte(&s, Some(U)), json!([]));
    }

    #[test]
    fn the_company_loosens_and_sorts() {
        let s = stand(
            json!([{"anbieter": "b", "klassen": ["kundendaten", "oeffentlich"]},
                   {"anbieter": "a", "modell": "m", "klassen": ["intern"]},
                   {"anbieter": "a", "klassen": ["oeffentlich", "intern", "kundendaten"]}]),
            json!([]),
            json!([]),
        );
        assert_eq!(
            werte(&s, None),
            json!([
                {"anbieter": "a", "klassen": ["oeffentlich", "intern", "kundendaten"], "herkunft": "firma", "sichere_vorgabe": false},
                {"anbieter": "a", "modell": "m", "klassen": ["intern"], "herkunft": "firma", "sichere_vorgabe": false},
                {"anbieter": "b", "klassen": ["oeffentlich", "kundendaten"], "herkunft": "firma", "sichere_vorgabe": false}
            ])
        );
    }

    #[test]
    fn a_provider_below_narrows_a_model_above() {
        let s = stand(
            json!([{"anbieter": "a", "modell": "m", "klassen": ["oeffentlich", "intern", "kundendaten"]}]),
            json!([{"anbieter": "a", "klassen": ["oeffentlich"]}]),
            json!([{"anbieter": "c", "modell": "x", "klassen": ["intern"]}]),
        );
        assert_eq!(
            werte(&s, Some(U)),
            json!([
                {"anbieter": "a", "klassen": ["oeffentlich"], "herkunft": "gruppe g-eins", "sichere_vorgabe": true},
                {"anbieter": "a", "modell": "m", "klassen": ["oeffentlich"], "herkunft": "gruppe g-eins", "sichere_vorgabe": false},
                {"anbieter": "c", "modell": "x", "klassen": ["intern"], "herkunft": "nutzer", "sichere_vorgabe": true}
            ])
        );
        // without the person only the company counts
        assert_eq!(werte(&s, None).as_array().map(Vec::len), Some(1));
    }

    #[test]
    fn a_model_below_takes_its_provider_above() {
        let s = stand(
            json!([{"anbieter": "a", "klassen": ["oeffentlich", "intern"]}]),
            json!([{"anbieter": "a", "modell": "m", "klassen": ["oeffentlich", "intern", "kundendaten"]}]),
            json!([{"anbieter": "a", "modell": "n", "klassen": ["intern"]}]),
        );
        assert_eq!(
            werte(&s, Some(U)),
            json!([
                {"anbieter": "a", "klassen": ["oeffentlich", "intern"], "herkunft": "firma", "sichere_vorgabe": false},
                {"anbieter": "a", "modell": "m", "klassen": ["oeffentlich", "intern"], "herkunft": "firma", "sichere_vorgabe": false},
                {"anbieter": "a", "modell": "n", "klassen": ["intern"], "herkunft": "nutzer", "sichere_vorgabe": false}
            ])
        );
    }

    #[test]
    fn an_invalid_value_is_an_error() {
        for (f, g, n) in [
            (
                json!([{"anbieter": "a", "klassen": ["geheim"]}]),
                json!([]),
                json!([]),
            ),
            (json!([]), json!(null), json!([])),
            (
                json!([]),
                json!([]),
                json!([{"anbieter": "a", "klassen": []}, {"anbieter": "a", "klassen": []}]),
            ),
        ] {
            let s = stand(f, g, n);
            assert_eq!(wirksam(&s, Some(U)), Err(Modellfehler::Wert));
            assert_eq!(Modellfehler::Wert.code(), "ebenen.wert_ungueltig");
        }
    }

    #[test]
    fn an_invalid_value_below_narrows_every_pair_to_nothing() {
        let firma = json!({"modellklassen": [{"anbieter": "a", "klassen": ["oeffentlich"]},
                                             {"anbieter": "b", "klassen": []}]});
        let gruppe = json!({"modellklassen": "kaputt"});
        let (firma, gruppe) = (firma.as_object().cloned(), gruppe.as_object().cloned());
        let kette = [
            ("firma".to_owned(), firma.as_ref()),
            ("gruppe g-eins".to_owned(), gruppe.as_ref()),
        ];
        let klassen = ["oeffentlich".to_owned(), "intern".to_owned()];
        assert_eq!(
            super::zusammen(&kette, &klassen),
            (
                json!([{"anbieter": "a", "klassen": []}, {"anbieter": "b", "klassen": []}]),
                "gruppe g-eins".to_owned()
            )
        );
        // an empty selection keeps its origin: nothing changed for it
        let leer = json!({"modellklassen": [{"anbieter": "b", "klassen": []}]});
        let leer = leer.as_object().cloned();
        let kette = [
            ("firma".to_owned(), leer.as_ref()),
            ("gruppe g-eins".to_owned(), gruppe.as_ref()),
        ];
        assert_eq!(
            super::zusammen(&kette, &klassen),
            (
                json!([{"anbieter": "b", "klassen": []}]),
                "firma".to_owned()
            )
        );
    }

    #[test]
    fn loosening_against_the_pair_above() {
        let oben = json!([{"anbieter": "a", "klassen": ["oeffentlich"]},
                          {"anbieter": "a", "modell": "m", "klassen": ["oeffentlich", "intern"]}]);
        assert!(ist_lockerung(
            &oben,
            &json!([{"anbieter": "a", "klassen": ["intern"]}])
        ));
        assert!(ist_lockerung(
            &oben,
            &json!([{"anbieter": "a", "modell": "n", "klassen": ["intern"]}])
        ));
        assert!(!ist_lockerung(
            &oben,
            &json!([{"anbieter": "a", "modell": "m", "klassen": ["intern"]}])
        ));
        assert!(!ist_lockerung(
            &oben,
            &json!([{"anbieter": "b", "klassen": ["kundendaten"]}])
        ));
        assert!(!ist_lockerung(&oben, &json!([])));
    }
}
