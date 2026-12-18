//! The mark "attestiert" per endpoint and the target of the embedding (contract `rust/spec/modellwahl`, section 11,
//! addendum A159).
//!
//! An endpoint is a provider of the registry of the gateway (contract 7, section 3, `anbieter[]`). [`endpunkt`] reads
//! from one entry only the key, the kind and the optional mark `attestiert` (default: not attested); the form of the whole
//! entry is checked by contract 7. The mark is display and an aid to choose. It never changes a class: the data gate does
//! not read it, and only the admin grants classes per provider and model (contract 3, addendum A194).
//!
//! [`einbettung`] chooses the target of the embedding: local unless the admin names an endpoint of the registry. A name
//! that is no endpoint keeps the embedding local and gives a hint.

use einstellungen::json::{Wert, feld};

use crate::anbieter_gilt;

/// The code of the hint when the admin names an endpoint that the registry does not have.
pub const CODE_EINBETTUNG_UNBEKANNT: &str = "modellwahl.einbettung_unbekannt";

/// The display of an attested cloud endpoint.
pub const GRENZE_ATTESTIERT: &str = "Cloud, attestiert laut Admin: Anfrage und Antwort sind für den Betreiber des Dienstes verschlüsselt. Sichtbar bleiben ihm Metadaten wie Modell, Zeit, Menge und Adresse. Die Werkbank prüft die Attestierung nicht selbst.";

/// The display of a cloud endpoint without the mark.
pub const GRENZE_CLOUD: &str = "Cloud: Der Anbieter sieht Anfrage und Antwort.";

/// The display of a local endpoint.
pub const GRENZE_LOKAL: &str = "Lokal: Anfrage und Antwort bleiben beim eigenen Server.";

/// Where an endpoint runs, after `art` of the registry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standort {
    /// `art: "lokal"`.
    Lokal,
    /// `art: "cloud"`.
    Cloud,
}

/// One endpoint as this contract reads it from the registry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Endpunkt {
    /// The key of the provider (`schluessel` of the registry, `anbieter` of the list).
    pub anbieter: String,
    /// Where the endpoint runs.
    pub standort: Standort,
    /// The mark of the admin; `false` without the field.
    pub attestiert: bool,
}

impl Endpunkt {
    /// The mark as a short word for the list: `attestiert`, `nicht attestiert` or `lokal`.
    #[must_use]
    pub fn merkmal(&self) -> &'static str {
        match (self.standort, self.attestiert) {
            (Standort::Lokal, _) => "lokal",
            (Standort::Cloud, true) => "attestiert",
            (Standort::Cloud, false) => "nicht attestiert",
        }
    }

    /// The sentence that says what this endpoint does not protect (`privatemode.md`, point 2).
    #[must_use]
    pub fn grenze(&self) -> &'static str {
        match (self.standort, self.attestiert) {
            (Standort::Lokal, _) => GRENZE_LOKAL,
            (Standort::Cloud, true) => GRENZE_ATTESTIERT,
            (Standort::Cloud, false) => GRENZE_CLOUD,
        }
    }
}

/// Reads the endpoint of one entry of `anbieter[]` of the registry: `schluessel` in key form, `art` `cloud` or `lokal`,
/// and `attestiert`, a truth value that may be missing. `None` (fail closed: the endpoint is not shown and not chosen) for
/// a value that is no object, a missing or wrong key or kind, an `attestiert` that is no truth value, and
/// `attestiert: true` on a local endpoint. Other fields of the entry are not read here.
#[must_use]
pub fn endpunkt(wert: &Wert) -> Option<Endpunkt> {
    let Wert::Objekt(f) = wert else {
        return None;
    };
    let Wert::Text(anbieter) = feld(f, "schluessel")? else {
        return None;
    };
    if !anbieter_gilt(anbieter) {
        return None;
    }
    let standort = match feld(f, "art")? {
        Wert::Text(t) if t == "cloud" => Standort::Cloud,
        Wert::Text(t) if t == "lokal" => Standort::Lokal,
        _ => return None,
    };
    let attestiert = match feld(f, "attestiert") {
        None => false,
        Some(Wert::Bool(b)) => *b,
        Some(_) => return None,
    };
    if attestiert && standort == Standort::Lokal {
        return None;
    }
    Some(Endpunkt {
        anbieter: anbieter.clone(),
        standort,
        attestiert,
    })
}

/// The target of the embedding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Einbettung<'a> {
    /// The local embedding of the installation (the default).
    Lokal,
    /// The endpoint the admin named.
    Endpunkt(&'a Endpunkt),
}

/// The choice of [`einbettung`]: the target and, if the setting of the admin could not be followed, the code of the hint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EinbettungsWahl<'a> {
    /// The target.
    pub ziel: Einbettung<'a>,
    /// [`CODE_EINBETTUNG_UNBEKANNT`] if the admin named an endpoint the registry does not have; else `None`.
    pub hinweis: Option<&'static str>,
}

/// The target of the embedding after the setting of the admin (`einbettung.anbieter`, contract section 11): `None` is
/// local. A key of an endpoint of `endpunkte` is that endpoint, byte for byte, attested or not. Any other value keeps the
/// embedding local and gives the hint [`CODE_EINBETTUNG_UNBEKANNT`]. Every unit that goes to an endpoint still passes the
/// data gate with that provider as recipient; this choice does not replace the gate.
#[must_use]
pub fn einbettung<'a>(admin: Option<&str>, endpunkte: &'a [Endpunkt]) -> EinbettungsWahl<'a> {
    let Some(schluessel) = admin else {
        return EinbettungsWahl {
            ziel: Einbettung::Lokal,
            hinweis: None,
        };
    };
    match endpunkte.iter().find(|e| e.anbieter == schluessel) {
        Some(e) => EinbettungsWahl {
            ziel: Einbettung::Endpunkt(e),
            hinweis: None,
        },
        None => EinbettungsWahl {
            ziel: Einbettung::Lokal,
            hinweis: Some(CODE_EINBETTUNG_UNBEKANNT),
        },
    }
}
