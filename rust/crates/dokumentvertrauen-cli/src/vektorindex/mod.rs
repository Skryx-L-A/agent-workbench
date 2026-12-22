//! Blocking HTTP contract of the vector index for the separate rating run-back (`nachlauf`): reads the points of a
//! collection page by page and replaces only the rating in their payload.
//!
//! The key goes only over `https` or to the loopback address of the machine (`127.0.0.1`, `::1`); an address in any other
//! form is refused with a key at hand, before a byte is sent. No answer is followed to another address, and an answer is
//! read only up to [`ANTWORT_MAX`] bytes.

use std::collections::HashSet;
use std::fmt::Write;
use std::time::Duration;

use dokumentvertrauen::vertrag::{Ergebnis, Fehler};
use serde_json::{Value, json};

mod http;

/// Most bytes of the body of one answer. A page of 256 points holds a few megabytes at most; more is refused.
pub const ANTWORT_MAX: usize = 64 * 1024 * 1024;

#[derive(Clone, Debug)]
pub struct Aenderung {
    pub id: Value,
    pub alt_vorhanden: bool,
    pub alt: Value,
    pub neu: Value,
}

pub(crate) fn pruefe_collection(collection: &str) -> Ergebnis<()> {
    if collection.is_empty()
        || matches!(collection, "." | "..")
        || collection.contains(['/', '\\', '\0'])
    {
        Err(Fehler::neu("Ungültige Collection"))
    } else {
        Ok(())
    }
}

fn pruefe_id(id: &Value) -> Ergebnis<()> {
    if id.is_string() || id.as_u64().is_some() {
        Ok(())
    } else {
        Err(Fehler::neu("Ungültige Punkt-ID"))
    }
}

fn kodiere_segment(text: &str) -> String {
    let mut segment = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            segment.push(char::from(b));
        } else {
            let _ = write!(segment, "%{b:02X}");
        }
    }
    segment
}

pub struct Vektorindex {
    adresse: http::Adresse,
    schluessel: Option<String>,
    frist: Duration,
    antwort_max: usize,
}

impl Vektorindex {
    /// Legt den Zugang mit optionalem Schlüssel an. Ein Schlüssel ist nur für `https` oder die Schleifenadresse erlaubt.
    pub fn neu(url: &str, schluessel: Option<&str>, timeout: Duration) -> Ergebnis<Self> {
        let adresse =
            http::Adresse::lesen(url).ok_or_else(|| Fehler::neu("Ungültige Vektorindex-URL"))?;
        let schluessel = schluessel.filter(|s| !s.is_empty());
        if let Some(schluessel) = schluessel {
            if !schluessel.bytes().all(|b| (0x20..0x7f).contains(&b)) {
                return Err(Fehler::neu("Ungültiger Vektorindex-Schlüssel"));
            }
            if !adresse.schluessel_erlaubt() {
                return Err(Fehler::neu(
                    "Vektorindex-Schlüssel nur über https oder die Schleifenadresse",
                ));
            }
        }
        Ok(Self {
            adresse,
            schluessel: schluessel.map(str::to_owned),
            frist: timeout,
            antwort_max: ANTWORT_MAX,
        })
    }

    /// Setzt die Grenze der Antwortgröße (nur für Tests kleiner als [`ANTWORT_MAX`]).
    #[cfg(test)]
    fn mit_antwortgrenze(mut self, grenze: usize) -> Self {
        self.antwort_max = grenze;
        self
    }

    fn post(&self, collection: &str, pfad: &str, daten: &Value) -> Ergebnis<http::Antwort> {
        pruefe_collection(collection)?;
        let ziel = format!(
            "{}/collections/{}/points/{pfad}",
            self.adresse.pfad,
            kodiere_segment(collection)
        );
        let koerper = serde_json::to_vec(daten).map_err(|f| Fehler::neu(f.to_string()))?;
        http::post(
            &self.adresse,
            &ziel,
            self.schluessel.as_deref(),
            &koerper,
            self.frist,
            self.antwort_max,
        )
        .map_err(Fehler::neu)
    }

    fn resultat(antwort: &http::Antwort) -> Ergebnis<Value> {
        if !(200..300).contains(&antwort.status) {
            return Err(Fehler::neu(format!("Vektorindex HTTP {}", antwort.status)));
        }
        serde_json::from_slice::<Value>(&antwort.koerper)
            .map_err(|_| Fehler::neu("Vektorindex-Antwort ist kein JSON"))?
            .get_mut("result")
            .map(std::mem::take)
            .ok_or_else(|| Fehler::neu("Vektorindex-Antwort ohne result"))
    }

    /// Liest alle Seiten, optional eingeschränkt auf eine Quelle.
    pub fn punkte(&self, collection: &str, quelle: Option<&str>) -> Ergebnis<Vec<Value>> {
        let mut daten = json!({"limit": 256, "with_vector": false,
            "with_payload": ["metadata.source", "metadata.file_hash", "metadata.sammlung"]});
        if let Some(quelle) = quelle {
            daten["with_payload"] = Value::Bool(true);
            daten["filter"] =
                json!({"must": [{"key": "metadata.source", "match": {"value": quelle}}]});
        }
        let mut punkte = Vec::new();
        let mut gesehen = HashSet::new();
        loop {
            let antwort = self.post(collection, "scroll", &daten)?;
            if antwort.status == 404 && daten.get("offset").is_none() {
                return Ok(punkte);
            }
            let mut result = Self::resultat(&antwort)?;
            let seite = result
                .get_mut("points")
                .and_then(Value::as_array_mut)
                .ok_or_else(|| Fehler::neu("Vektorindex-Antwort ohne Punkte"))?;
            punkte.append(seite);
            let offset = result
                .get_mut("next_page_offset")
                .map(std::mem::take)
                .unwrap_or_default();
            if offset.is_null() {
                return Ok(punkte);
            }
            pruefe_id(&offset)?;
            if !gesehen.insert(offset.clone()) {
                return Err(Fehler::neu("Wiederholter Seitenoffset des Vektorindex"));
            }
            daten["offset"] = offset;
        }
    }

    /// Ersetzt nur `metadata.bewertung` und verlangt eine Bestätigung für jeden Punkt.
    pub(crate) fn ersetze(&self, collection: &str, aenderungen: &[Aenderung]) -> Ergebnis<()> {
        let operationen: Vec<_> = aenderungen
            .iter()
            .map(|a| {
                json!({
                    "set_payload": {"points": [&a.id], "key": "metadata", "payload": {"bewertung": &a.neu}}
                })
            })
            .collect();
        let antwort = self.post(
            collection,
            "batch?wait=true",
            &json!({"operations": operationen}),
        )?;
        let result = Self::resultat(&antwort)?;
        if !result.as_array().is_some_and(|arr| {
            arr.len() == operationen.len() && arr.iter().all(|a| a["status"] == "completed")
        }) {
            return Err(Fehler::neu(
                "Der Vektorindex hat die Payload-Änderungen nicht bestätigt",
            ));
        }
        Ok(())
    }
}

pub(crate) fn pruefe_aenderungen(aenderungen: &[Aenderung]) -> Ergebnis<()> {
    let mut ids = HashSet::new();
    for a in aenderungen {
        pruefe_id(&a.id)?;
        if !ids.insert(&a.id) {
            return Err(Fehler::neu("Punkt-ID kommt in mehreren Quellen vor"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
