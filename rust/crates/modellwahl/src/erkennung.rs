//! When the model lists are measured, and which models are gone since the last measurement (contract
//! `rust/spec/modellwahl/README.md`, section 13; A196).
//!
//! - [`faellig`]: the rule of the measurement for the holder (part 2 of A196): at the start of the service, daily
//!   ([`TAKT_MS`]) and at once on request („Jetzt prüfen“ in the admin area).
//! - [`entfallen`]: per provider the models of the old lists that the new lists no longer name, with the fixed form of the note
//!   for the admin area ([`Wegfall::als_wert`]; part 3 of A196). A model that is gone is not waehlbar at once, because it is not
//!   in the list (section 4, rule 3); its settings stay in the levels and hold again when it comes back.

use std::collections::BTreeSet;

use einstellungen::json::Wert;

use crate::{Liste, Stand};

/// The daily measurement is due this long after the last one: 23 h, one hour below the longest age of a list
/// ([`crate::HOECHSTDAUER_MS`], 24 h), so a list measured each day never ages out between two measurements.
pub const TAKT_MS: i64 = 82_800_000;

/// The code of the note on models that are gone (section 13).
pub const CODE_ENTFALLEN: &str = "modellwahl.modell_entfallen";

/// The fixed text of the note on models that are gone (section 13).
pub const TEXT_ENTFALLEN: &str = "Diese Modelle bietet der Anbieter nicht mehr an. Sie sind nicht mehr wählbar. Ihre \
     Einstellungen bleiben gespeichert und gelten wieder, sobald der Anbieter das Modell wieder anbietet.";

/// Why the holder would measure (section 13).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anlass {
    /// `start`: the service starts.
    Start,
    /// `takt`: the daily check.
    Takt,
    /// `anfrage`: an admin asks with „Jetzt prüfen“.
    Anfrage,
}

impl Anlass {
    /// The word of the cases (`start`, `takt`, `anfrage`), `None` for another word.
    #[must_use]
    pub fn aus_wort(wort: &str) -> Option<Anlass> {
        match wort {
            "start" => Some(Anlass::Start),
            "takt" => Some(Anlass::Takt),
            "anfrage" => Some(Anlass::Anfrage),
            _ => None,
        }
    }
}

/// `true` if a measurement of one target is due for `anlass` at `jetzt_ms`; `letzte_ms` is the time of its last measurement,
/// `None` without one. The start of the service and a request are always due. The daily check is due without a measurement,
/// [`TAKT_MS`] or more after it, and when the last time lies after `jetzt_ms` (the clock went back).
#[must_use]
pub fn faellig(anlass: Anlass, letzte_ms: Option<i64>, jetzt_ms: i64) -> bool {
    match anlass {
        Anlass::Start | Anlass::Anfrage => true,
        Anlass::Takt => letzte_ms.is_none_or(|t| {
            t > jetzt_ms || jetzt_ms.checked_sub(t).is_none_or(|alter| alter >= TAKT_MS)
        }),
    }
}

/// The models of one provider that are gone (section 13).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wegfall {
    /// The provider, as `anbieter` of its lists.
    pub anbieter: String,
    /// The names that are gone, sorted byte for byte, each once.
    pub modelle: Vec<String>,
    /// The latest `gemessen_ms` of the new lists of the provider.
    pub gemessen_ms: i64,
}

impl Wegfall {
    /// The note in its fixed form, an object with the fields in this order (section 13): `code` ([`CODE_ENTFALLEN`]),
    /// `anbieter`, `modelle`, `gemessen_ms` and `text` ([`TEXT_ENTFALLEN`]).
    #[must_use]
    pub fn als_wert(&self) -> Wert {
        Wert::Objekt(vec![
            ("code".to_owned(), Wert::Text(CODE_ENTFALLEN.to_owned())),
            ("anbieter".to_owned(), Wert::Text(self.anbieter.clone())),
            (
                "modelle".to_owned(),
                Wert::Liste(self.modelle.iter().cloned().map(Wert::Text).collect()),
            ),
            (
                "gemessen_ms".to_owned(),
                Wert::Ganzzahl(self.gemessen_ms.to_string()),
            ),
            ("text".to_owned(), Wert::Text(TEXT_ENTFALLEN.to_owned())),
        ])
    }
}

/// Per provider the models that a list `gemessen` of `alt` names and no list of `neu` names, sorted by provider and then by
/// name byte for byte (section 13). A provider is judged only if `neu` has a list of it for each harness of its old lists and
/// every new list of it is `gemessen` and not `abgeschnitten`: a failed or cut measurement proves nothing. A provider without a
/// model that is gone gives no note.
#[must_use]
pub fn entfallen(alt: &[Liste], neu: &[Liste]) -> Vec<Wegfall> {
    let gemessen = |l: &&Liste| l.stand == Stand::Gemessen;
    let anbieter: BTreeSet<&str> = alt
        .iter()
        .filter(gemessen)
        .map(|l| l.anbieter.as_str())
        .collect();
    let mut aus = Vec::new();
    for a in anbieter {
        let alte: Vec<&Liste> = alt
            .iter()
            .filter(gemessen)
            .filter(|l| l.anbieter == a)
            .collect();
        let neue: Vec<&Liste> = neu.iter().filter(|l| l.anbieter == a).collect();
        let vollstaendig = neue.iter().all(|l| gemessen(l) && !l.abgeschnitten)
            && alte
                .iter()
                .all(|l| neue.iter().any(|n| n.harness == l.harness));
        let Some(gemessen_ms) = neue.iter().filter_map(|l| l.gemessen_ms).max() else {
            continue;
        };
        if !vollstaendig {
            continue;
        }
        let da: BTreeSet<&str> = neue
            .iter()
            .flat_map(|l| l.modelle.iter().map(|e| e.modell.as_str()))
            .collect();
        let weg: BTreeSet<&str> = alte
            .iter()
            .flat_map(|l| l.modelle.iter().map(|e| e.modell.as_str()))
            .filter(|m| !da.contains(m))
            .collect();
        if !weg.is_empty() {
            aus.push(Wegfall {
                anbieter: a.to_owned(),
                modelle: weg.into_iter().map(str::to_owned).collect(),
                gemessen_ms,
            });
        }
    }
    aus
}
