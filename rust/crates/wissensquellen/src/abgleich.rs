//! The same content in two sources (rule Q18, section 7.6).
//!
//! A text that lies word for word in two sources has the same `inhalt_sha256`. The comparison only reports it: the piece in the
//! source with the later key gets the finding `duplikat` with the action `abwerten`, and a note for the admins names the
//! pieces with their data classes. The data class and the customer of a piece never change here (section 7.5): every piece
//! is graded as before, and what a person sees is decided by the gate alone.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use uebergang::klassen::Klassen;

use crate::einstufen::{self, Anfrage, Einheit, Regeldateien, einstufen};
use crate::form::sha_form;
use crate::quellen::Quellendatei;
use crate::untergrenze::Untergrenzen;

/// Why the comparison delivers nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grund {
    /// The pieces are no list, or a piece has not exactly `quelle`, `anfrage` and `inhalt_sha256` of the right form.
    StueckForm,
    /// A piece cannot be graded; the reason of section 6.1.
    Einstufen(einstufen::Grund),
}

impl Grund {
    /// The code in the output.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::StueckForm => "stueck-form",
            Self::Einstufen(g) => g.code(),
        }
    }
}

/// One piece after the comparison.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Beurteilt {
    /// The place of the piece in the list.
    pub stueck: usize,
    /// The key of the source.
    pub quelle: String,
    /// The unit as the grading gives it.
    pub einheit: Einheit,
    /// The piece has the finding `duplikat` (action `abwerten`).
    pub duplikat: bool,
}

/// A note for the admins: pieces of different sources with the same content.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hinweis {
    /// The shared hash.
    pub inhalt_sha256: String,
    /// The pieces of the group: place, source and data class, in the byte order of the source keys.
    pub stuecke: Vec<(usize, String, String)>,
}

/// The result of the comparison.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Abgleich {
    /// All pieces in the order of the list.
    pub stuecke: Vec<Beurteilt>,
    /// The notes, in the order of the hashes.
    pub hinweise: Vec<Hinweis>,
}

/// Compares the pieces. A piece is a JSON object `{"quelle", "anfrage", "inhalt_sha256"}`; `anfrage` is the request for the
/// grading of section 6.1. The pieces are checked in order: the form of a piece, then its grading.
///
/// # Errors
///
/// [`Grund::StueckForm`] or the reason of the grading of the first piece that fails.
pub fn abgleichen(
    klassen: &Klassen,
    quellen: &Quellendatei,
    regeln: &Regeldateien,
    untergrenzen: &Untergrenzen,
    stuecke: &Value,
) -> Result<Abgleich, Grund> {
    let Value::Array(liste) = stuecke else {
        return Err(Grund::StueckForm);
    };
    let mut roh: Vec<(&str, &str, Einheit)> = Vec::new();
    for st in liste {
        let Value::Object(o) = st else {
            return Err(Grund::StueckForm);
        };
        let (Some(Value::String(quelle)), Some(anfrage), Some(Value::String(hash)), 3) = (
            o.get("quelle"),
            o.get("anfrage"),
            o.get("inhalt_sha256"),
            o.len(),
        ) else {
            return Err(Grund::StueckForm);
        };
        if !sha_form(hash) {
            return Err(Grund::StueckForm);
        }
        let e = einstufen(
            klassen,
            quellen,
            regeln,
            quelle,
            &Anfrage::aus_json(anfrage),
            untergrenzen,
        )
        .map_err(Grund::Einstufen)?;
        roh.push((quelle, hash, e.einheit));
    }
    let mut gruppen: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, (_, hash, _)) in roh.iter().enumerate() {
        gruppen.entry(hash).or_default().push(i);
    }
    let mut duplikate = vec![false; roh.len()];
    let mut hinweise = Vec::new();
    for (hash, idx) in &gruppen {
        let Some(erste) = idx.iter().map(|&i| roh[i].0).min() else {
            continue;
        };
        if idx.iter().all(|&i| roh[i].0 == erste) {
            continue;
        }
        for &i in idx {
            duplikate[i] = roh[i].0 != erste;
        }
        let mut alle = idx.clone();
        alle.sort_by(|&a, &b| roh[a].0.cmp(roh[b].0).then(a.cmp(&b)));
        hinweise.push(Hinweis {
            inhalt_sha256: (*hash).to_owned(),
            stuecke: alle
                .into_iter()
                .map(|i| (i, roh[i].0.to_owned(), roh[i].2.datenklasse.clone()))
                .collect(),
        });
    }
    let stuecke = roh
        .into_iter()
        .enumerate()
        .map(|(i, (quelle, _, einheit))| Beurteilt {
            stueck: i,
            quelle: quelle.to_owned(),
            einheit,
            duplikat: duplikate[i],
        })
        .collect();
    Ok(Abgleich { stuecke, hinweise })
}

impl Abgleich {
    /// The result as JSON, as the cases of the contract write it.
    #[must_use]
    pub fn als_json(&self) -> Value {
        let stuecke: Vec<Value> = self
            .stuecke
            .iter()
            .map(|b| {
                json!({
                    "stueck": b.stueck,
                    "quelle": b.quelle,
                    "einheit": {"datenklasse": b.einheit.datenklasse, "kunde": b.einheit.kunde},
                    "qualitaet": if b.duplikat {
                        json!({"klasse": "duplikat", "befunde": ["duplikat"]})
                    } else {
                        Value::Null
                    },
                    "aktion": if b.duplikat { json!("abwerten") } else { Value::Null },
                })
            })
            .collect();
        let hinweise: Vec<Value> = self
            .hinweise
            .iter()
            .map(|h| {
                let stuecke: Vec<Value> = h
                    .stuecke
                    .iter()
                    .map(|(i, q, k)| json!({"stueck": i, "quelle": q, "datenklasse": k}))
                    .collect();
                json!({"hinweis": "duplikat", "inhalt_sha256": h.inhalt_sha256, "stuecke": stuecke})
            })
            .collect();
        json!({"ok": true, "stuecke": stuecke, "hinweise": hinweise})
    }
}
