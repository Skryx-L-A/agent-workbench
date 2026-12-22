//! A hit of the search behind the contract: check before it goes to the gate (rule Q11, section 7.3).
//!
//! The data class of a hit is calculated again from the place of discovery (section 6.1); the hit may be higher, never lower.
//! The data class and the quality of a hit are separate fields (`datenklasse` and `qualitaet`). The quality (section 7.2)
//! never changes the data class, the customer or the decision of the gate, and it is never derived from the data class; it may
//! only influence the order of the hits. The gate decides on the data class alone, before any ranking (section 7.5).

use std::collections::{BTreeMap, BTreeSet};

use datentor::Vorgabe;
use serde_json::{Map, Value};
use uebergang::klassen::Klassen;

use crate::bewertung::{Kennzeichen, Qualitaet, qualitaet_pruefen};
use crate::einstufen::{Anfrage, Einheit, Regeldateien, einstufen};
use crate::form::{adresse_form, commit_form, ort_norm, pfad_form, zeit_form};
use crate::quellen::{Art, Bereichsart, Quellendatei};
use crate::untergrenze::Untergrenzen;

/// The name of the data class in the JSON form of a hit.
pub const FELD_DATENKLASSE: &str = "datenklasse";
/// The name of the quality in the JSON form of a hit.
pub const FELD_QUALITAET: &str = "qualitaet";

/// One value of a place of discovery.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fund {
    /// A text without a control character, not empty.
    Text(String),
    /// Two whole numbers `[from, to]` with `1 <= from <= to`.
    Zeilen(i64, i64),
}

/// The place of discovery of a hit: field to value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fundstelle(pub BTreeMap<String, Fund>);

impl Fundstelle {
    /// The place of a JSON value; `None` when it is no object or a value has the wrong form.
    #[must_use]
    pub fn aus_json(wert: &Value) -> Option<Self> {
        let Value::Object(o) = wert else {
            return None;
        };
        let mut karte = BTreeMap::new();
        for (k, v) in o {
            let fund = if k == "zeilen" {
                let Value::Array(z) = v else {
                    return None;
                };
                let (von, bis) = match z.as_slice() {
                    [a, b] => (a.as_i64()?, b.as_i64()?),
                    _ => return None,
                };
                (1..=bis).contains(&von).then_some(Fund::Zeilen(von, bis))?
            } else {
                let t = v
                    .as_str()
                    .filter(|t| !t.is_empty() && !t.chars().any(char::is_control))?;
                Fund::Text(t.to_owned())
            };
            karte.insert(k.clone(), fund);
        }
        Some(Self(karte))
    }

    /// The JSON form.
    #[must_use]
    pub fn als_json(&self) -> Value {
        let o: Map<String, Value> = self
            .0
            .iter()
            .map(|(k, v)| {
                let w = match v {
                    Fund::Text(t) => Value::String(t.clone()),
                    Fund::Zeilen(a, b) => Value::Array(vec![(*a).into(), (*b).into()]),
                };
                (k.clone(), w)
            })
            .collect();
        Value::Object(o)
    }

    fn text(&self, name: &str) -> Option<&str> {
        match self.0.get(name) {
            Some(Fund::Text(t)) => Some(t),
            _ => None,
        }
    }

    /// Whether the fields are those of the kind and the special fields have their form.
    fn gut(&self, art: Art) -> bool {
        let (pflicht, wahl) = art.fundstelle();
        let schluessel: BTreeSet<&str> = self.0.keys().map(String::as_str).collect();
        pflicht.iter().all(|p| schluessel.contains(p))
            && schluessel
                .iter()
                .all(|k| pflicht.contains(k) || wahl.contains(k))
            && self.text("pfad").is_none_or(pfad_form)
            && self.text("commit").is_none_or(commit_form)
            && self.text("url").is_none_or(adresse_form)
            && self.text("stand").is_none_or(zeit_form)
    }
}

/// A hit as the search behind the contract hands it over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Treffer {
    /// The key of the source.
    pub quelle: String,
    /// The kind of the source, as a text.
    pub art: String,
    /// The area.
    pub bereich: Option<String>,
    /// The data class; `None` when the value was no text.
    pub datenklasse: Option<String>,
    /// The customer.
    pub kunde: Option<String>,
    /// The place of discovery; `None` when it has a wrong form.
    pub fundstelle: Option<Fundstelle>,
    /// The text of the hit.
    pub text: String,
    /// The quality: `None` (no rating or an invalid one) or the value as it came; checked when the hit is graded.
    pub qualitaet: Option<Value>,
}

impl Treffer {
    /// The hit of a JSON value.
    ///
    /// # Errors
    ///
    /// `Err(())`: the value is no object with exactly the eight fields, or a field has the wrong type (reason `form`).
    #[allow(
        clippy::result_unit_err,
        reason = "the one failure is the reason `form`"
    )]
    pub fn aus_json(wert: &Value) -> Result<Self, ()> {
        let Value::Object(o) = wert else {
            return Err(());
        };
        let felder = [
            "quelle",
            "art",
            "bereich",
            FELD_DATENKLASSE,
            "kunde",
            "fundstelle",
            "text",
            FELD_QUALITAET,
        ];
        if o.len() != felder.len() || !felder.iter().all(|f| o.contains_key(*f)) {
            return Err(());
        }
        let text = |name: &str| o.get(name).and_then(Value::as_str).map(str::to_owned);
        let oder_null = |name: &str| match o.get(name) {
            Some(Value::Null) => Ok(None),
            Some(Value::String(t)) => Ok(Some(t.clone())),
            _ => Err(()),
        };
        Ok(Self {
            quelle: text("quelle").ok_or(())?,
            art: text("art").ok_or(())?,
            bereich: oder_null("bereich")?,
            datenklasse: oder_null(FELD_DATENKLASSE)?,
            kunde: oder_null("kunde")?,
            fundstelle: o.get("fundstelle").and_then(Fundstelle::aus_json),
            text: text("text").ok_or(())?,
            qualitaet: o.get(FELD_QUALITAET).filter(|q| !q.is_null()).cloned(),
        })
    }
}

/// Why a hit is blocked: the first reason of section 7.3.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grund {
    /// The form of the hit.
    Form,
    /// The quality has a wrong form.
    QualitaetForm,
    /// A reason of the quality: `befunde-form`, `qualitaetsklasse-unbekannt` or `hauptklasse-falsch`.
    Qualitaet(&'static str),
    /// The source is not in the file.
    QuelleUnbekannt,
    /// The kind of the hit is not the kind of the source.
    ArtAbweichend,
    /// The place of discovery has a wrong form.
    FundstelleForm,
    /// The repository of the place is not the one of the source.
    FundstelleFremd,
    /// A reason of section 6.1.
    Einstufen(crate::einstufen::Grund),
    /// The data class of the hit is not in the settings.
    DatenklasseUnbekannt,
    /// The data class of the hit lies below the calculated one.
    DatenklasseZuNiedrig,
    /// The customer of the hit is not the customer of the source.
    KundeAbweichend,
}

impl Grund {
    /// The code in the output.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Form => "form",
            Self::QualitaetForm => "qualitaet-form",
            Self::Qualitaet(g) => g,
            Self::QuelleUnbekannt => "quelle-unbekannt",
            Self::ArtAbweichend => "art-abweichend",
            Self::FundstelleForm => "fundstelle-form",
            Self::FundstelleFremd => "fundstelle-fremd",
            Self::Einstufen(g) => g.code(),
            Self::DatenklasseUnbekannt => "datenklasse-unbekannt",
            Self::DatenklasseZuNiedrig => "datenklasse-zu-niedrig",
            Self::KundeAbweichend => "kunde-abweichend",
        }
    }
}

/// A hit that passed: unit, origin and quality.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Angenommen {
    /// The unit for the gate: the data class of the hit and the customer.
    pub einheit: Einheit,
    /// The key of the source.
    pub quelle: String,
    /// The kind of the source.
    pub art: Art,
    /// The area: for a kind with paths the area of the grading, else the one of the hit.
    pub bereich: Option<String>,
    /// The place of discovery.
    pub fundstelle: Fundstelle,
    /// The quality; `None` for none. It takes no part in the decision of the gate.
    pub qualitaet: Option<Qualitaet>,
}

impl Angenommen {
    /// The decision of the gate for this hit on the route of the session. Only the unit goes in, the data class and the
    /// customer; the quality takes no part, so the gate decides before and apart from any ranking (section 7.5).
    #[must_use]
    pub fn darf(&self, vorgabe: &Vorgabe, route: Option<&str>) -> datentor::Antwort {
        let einheit = datentor::Einheit {
            klasse: Some(self.einheit.datenklasse.as_str()),
        };
        datentor::darf(vorgabe, &einheit, route, self.einheit.kunde.as_deref())
    }
}

/// The quality of a hit: `None` is none; else exactly `klasse` and `befunde`, checked as in a rating (section 7.3).
fn qualitaet_von(wert: Option<&Value>) -> Result<Option<Qualitaet>, Grund> {
    let Some(wert) = wert else {
        return Ok(None);
    };
    let Value::Object(o) = wert else {
        return Err(Grund::QualitaetForm);
    };
    if o.len() != 2 || !o.contains_key("klasse") || !o.contains_key("befunde") {
        return Err(Grund::QualitaetForm);
    }
    qualitaet_pruefen(o.get("klasse"), o.get("befunde"), None, Kennzeichen::Frei)
        .map(Some)
        .map_err(Grund::Qualitaet)
}

/// Checks a hit.
///
/// # Errors
///
/// The first [`Grund`] of section 7.3.
pub fn pruefen(
    klassen: &Klassen,
    quellen: &Quellendatei,
    regeln: &Regeldateien,
    untergrenzen: &Untergrenzen,
    t: &Treffer,
) -> Result<Angenommen, Grund> {
    let qualitaet = qualitaet_von(t.qualitaet.as_ref())?;
    let q = quellen
        .quellen
        .get(&t.quelle)
        .ok_or(Grund::QuelleUnbekannt)?;
    if t.art != q.art.code() {
        return Err(Grund::ArtAbweichend);
    }
    let f = t
        .fundstelle
        .as_ref()
        .filter(|f| f.gut(q.art))
        .ok_or(Grund::FundstelleForm)?;
    if q.art == Art::Vektorindex && t.bereich.as_deref() != f.text("sammlung") {
        return Err(Grund::FundstelleForm);
    }
    if q.art.zugang() == crate::quellen::Zugang::Git
        && ort_norm(f.text("repo").unwrap_or_default()) != ort_norm(q.ort_feld("repo"))
    {
        return Err(Grund::FundstelleFremd);
    }
    let bart = q.art.bereichsart();
    let anfrage = match bart {
        Bereichsart::Pfad => Anfrage::pfad(f.text("pfad").unwrap_or_default()),
        Bereichsart::Kennung => Anfrage::bereich(t.bereich.as_deref()),
        Bereichsart::Keine => Anfrage::leer(),
    };
    let e = einstufen(klassen, quellen, regeln, &t.quelle, &anfrage, untergrenzen)
        .map_err(Grund::Einstufen)?;
    // The decision takes the data class alone; the quality takes no part in this comparison (section 7.5).
    let klasse = t
        .datenklasse
        .as_deref()
        .filter(|k| klassen.rang(k).is_some())
        .ok_or(Grund::DatenklasseUnbekannt)?;
    if klassen.rang_streng(klasse) < klassen.rang_streng(&e.einheit.datenklasse) {
        return Err(Grund::DatenklasseZuNiedrig);
    }
    if e.einheit.kunde.is_some() && t.kunde != e.einheit.kunde {
        return Err(Grund::KundeAbweichend);
    }
    Ok(Angenommen {
        einheit: Einheit {
            datenklasse: klasse.to_owned(),
            kunde: e.einheit.kunde.or_else(|| t.kunde.clone()),
        },
        quelle: t.quelle.clone(),
        art: q.art,
        bereich: if bart == Bereichsart::Pfad {
            e.bereich
        } else {
            t.bereich.clone()
        },
        fundstelle: f.clone(),
        qualitaet,
    })
}
