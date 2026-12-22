//! The reader of the rating that lies beside a prepared document (rule Q10, section 7.2).
//!
//! The rating is a separate file `<name>.bewertung.json`; the format identifier is exactly `wb-bewertung/1`. The rating gives
//! the quality classes of the document (`duplikat`, `veraltet`, `konflikt`, `konvertierung_schlecht`, `unklar`, `generiert`,
//! `ok`), a main class and an action. It never changes the data class or the customer of a piece and no decision of the
//! gate; it may only influence the order of hits (section 7.5). The quality classes, the actions and the name of the file
//! are fixed here in one place each ([`QUALITAETSKLASSEN`], [`AKTIONEN`], [`dateiname`]).

use std::collections::BTreeMap;

use formate::kette::sha256_hex;
use serde_json::{Map, Value};
use uebergang::json;

use crate::dokument::generiert_kennzeichen;
use crate::form::kennung_form;

/// The only format identifier that the reader takes.
pub const KENNUNG: &str = "wb-bewertung/1";

/// The quality classes of a rating, the order is the priority from the highest down (section 7.2). The main class is the
/// first class of the findings in this order.
pub const QUALITAETSKLASSEN: [&str; 7] = [
    "duplikat",
    "veraltet",
    "konflikt",
    "konvertierung_schlecht",
    "unklar",
    "generiert",
    "ok",
];

/// The actions of a rating; the rating performs none of them.
pub const AKTIONEN: [&str; 6] = [
    "keine",
    "loeschen",
    "zusammenfuehren",
    "abwerten",
    "neu_konvertieren",
    "mensch",
];

/// The most bytes of a rating file.
pub const BEWERTUNG_MAX: usize = 1_048_576;

/// The status for the toolbench: a quality class or one of the three states that never count as `ok`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bewertung {
    /// A class of [`QUALITAETSKLASSEN`], or `fehlt`, `ungueltig` or `nicht-passend`.
    pub status: &'static str,
    /// The reason; `None` for a quality class.
    pub grund: Option<&'static str>,
}

impl Bewertung {
    /// A state that never counts as `ok`: `fehlt`, `ungueltig` and `nicht-passend`.
    #[must_use]
    pub fn fehlt() -> Self {
        Self {
            status: "fehlt",
            grund: Some("fehlt"),
        }
    }

    /// Whether the status is a quality class.
    #[must_use]
    pub fn ist_qualitaetsklasse(&self) -> bool {
        QUALITAETSKLASSEN.contains(&self.status)
    }
}

/// The quality of a piece: the main class and all findings, in the order of the priority.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Qualitaet {
    /// The main class: the finding that stands first in [`QUALITAETSKLASSEN`].
    pub klasse: &'static str,
    /// All findings.
    pub befunde: Vec<&'static str>,
}

/// What the entry may carry about the binding to `is_generated` of the document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kennzeichen {
    /// A rating of a document: `is_generated` of the head is true or not.
    Dokument(bool),
    /// A unit of an area: it never carries `generiert`, the mark belongs to the document.
    Einheit,
    /// A hit: the binding is not checked.
    Frei,
}

/// The quality class of a text, as it stands in [`QUALITAETSKLASSEN`].
fn klasse_von(text: &str) -> Option<&'static str> {
    QUALITAETSKLASSEN.iter().copied().find(|k| *k == text)
}

/// The main class of findings: the one that stands first in the priority.
fn hauptklasse(befunde: &[&'static str]) -> Option<&'static str> {
    QUALITAETSKLASSEN.into_iter().find(|k| befunde.contains(k))
}

/// Checks the findings and the main class of an entry (section 7.2); the order of the checks is fixed.
///
/// `klasse` and `befunde` are the values of the fields, `aktion` the value of the action or `None` when it is not checked.
///
/// # Errors
///
/// The reason: `befunde-form`, `qualitaetsklasse-unbekannt`, `hauptklasse-falsch`, `aktion-unbekannt`, or one of the three
/// bindings to `is_generated`.
pub fn qualitaet_pruefen(
    klasse: Option<&Value>,
    befunde: Option<&Value>,
    aktion: Option<&Value>,
    kennzeichen: Kennzeichen,
) -> Result<Qualitaet, &'static str> {
    let Some(Value::Array(liste)) = befunde else {
        return Err("befunde-form");
    };
    let texte: Option<Vec<&str>> = liste.iter().map(Value::as_str).collect();
    let Some(texte) = texte.filter(|t| !t.is_empty()) else {
        return Err("befunde-form");
    };
    if (1..texte.len()).any(|i| texte[..i].contains(&texte[i])) {
        return Err("befunde-form");
    }
    let bekannt: Option<Vec<&'static str>> = texte.iter().map(|t| klasse_von(t)).collect();
    let (Some(bekannt), Some(klasse)) =
        (bekannt, klasse.and_then(Value::as_str).and_then(klasse_von))
    else {
        return Err("qualitaetsklasse-unbekannt");
    };
    if hauptklasse(&bekannt) != Some(klasse) {
        return Err("hauptklasse-falsch");
    }
    if let Some(a) = aktion
        && !a.as_str().is_some_and(|a| AKTIONEN.contains(&a))
    {
        return Err("aktion-unbekannt");
    }
    match (bekannt.contains(&"generiert"), kennzeichen) {
        (true, Kennzeichen::Einheit) => return Err("generiert-nur-dokument"),
        (true, Kennzeichen::Dokument(false)) => return Err("generiert-ohne-kennzeichen"),
        (false, Kennzeichen::Dokument(true)) => return Err("generiert-ohne-befund"),
        _ => {}
    }
    Ok(Qualitaet {
        klasse,
        befunde: bekannt,
    })
}

/// The name of the rating of a document `<name>.md`: `<name>.bewertung.json`; `None` for a name that does not end in `.md`.
#[must_use]
pub fn dateiname(dokument: &str) -> Option<String> {
    dokument
        .strip_suffix(".md")
        .map(|stamm| format!("{stamm}.bewertung.json"))
}

fn ungueltig(grund: &'static str) -> Bewertung {
    Bewertung {
        status: "ungueltig",
        grund: Some(grund),
    }
}

/// An entry with exactly the given fields, or the reason `form`.
fn eintrag<'a>(
    wert: Option<&'a Value>,
    felder: &[&str],
) -> Result<&'a Map<String, Value>, &'static str> {
    match wert {
        Some(Value::Object(o))
            if o.len() == felder.len() && felder.iter().all(|f| o.contains_key(*f)) =>
        {
            Ok(o)
        }
        _ => Err("form"),
    }
}

/// The checked values of one entry of a rating: the main class, all findings and the action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Einzel {
    /// The main class: the finding that stands first in [`QUALITAETSKLASSEN`].
    pub klasse: &'static str,
    /// All findings, in the order of the priority.
    pub befunde: Vec<&'static str>,
    /// The action, one of [`AKTIONEN`]; the rating performs none of them.
    pub aktion: &'static str,
}

/// The rating of one area of a document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Einheitswert {
    /// The name of the area, checked with [`kennung_form`].
    pub bereich: String,
    /// The checked values of the area.
    pub einzel: Einzel,
}

/// A rating that passed every check: the rating of the document and the ratings of its areas.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gelesen {
    /// The rating of the document; its main class is the status of the rating.
    pub dokument: Einzel,
    /// The ratings of the areas, in the order of the file.
    pub einheiten: Vec<Einheitswert>,
}

/// The checked values of an entry whose fields are already checked in form.
fn einzel(o: &Map<String, Value>, kennzeichen: Kennzeichen) -> Result<Einzel, &'static str> {
    let q = qualitaet_pruefen(
        o.get("klasse"),
        o.get("befunde"),
        o.get("aktion"),
        kennzeichen,
    )?;
    let aktion = o
        .get("aktion")
        .and_then(Value::as_str)
        .and_then(|a| AKTIONEN.iter().copied().find(|k| *k == a))
        .ok_or("aktion-unbekannt")?;
    Ok(Einzel {
        klasse: q.klasse,
        befunde: q.befunde,
        aktion,
    })
}

fn eintraege_pruefen(b: &Map<String, Value>, dokument: &[u8]) -> Result<Gelesen, &'static str> {
    let kennzeichen = std::str::from_utf8(dokument).is_ok_and(generiert_kennzeichen);
    let d = eintrag(b.get("dokumentbewertung"), &["klasse", "befunde", "aktion"])?;
    let haupt = einzel(d, Kennzeichen::Dokument(kennzeichen))?;
    let einheiten: &[Value] = match b.get("einheiten") {
        None => &[],
        Some(Value::Array(l)) => l,
        Some(_) => return Err("form"),
    };
    let mut gelesen: Vec<Einheitswert> = Vec::new();
    for e in einheiten {
        let bereich = e
            .as_object()
            .and_then(|o| o.get("bereich"))
            .and_then(Value::as_str)
            .filter(|b| kennung_form(b))
            .ok_or("bereich-form")?;
        if gelesen.iter().any(|g| g.bereich == bereich) {
            return Err("doppelt");
        }
        let o = eintrag(Some(e), &["bereich", "klasse", "befunde", "aktion"])?;
        gelesen.push(Einheitswert {
            bereich: bereich.to_owned(),
            einzel: einzel(o, Kennzeichen::Einheit)?,
        });
    }
    Ok(Gelesen {
        dokument: haupt,
        einheiten: gelesen,
    })
}

/// Reads the rating of a document from its bytes with every value that the file carries; `None` is no file under the name.
///
/// The checks and their order are those of [`lesen`], which is made from this function.
///
/// # Errors
///
/// The status for the toolbench: `fehlt`, `ungueltig` (with its reason) or `nicht-passend`.
pub fn lesen_voll(dokument: &[u8], bewertung: Option<&[u8]>) -> Result<Gelesen, Bewertung> {
    let Some(bytes) = bewertung else {
        return Err(Bewertung::fehlt());
    };
    if bytes.len() > BEWERTUNG_MAX {
        return Err(ungueltig("unlesbar"));
    }
    let Ok(Value::Object(b)) = json::lesen(bytes) else {
        return Err(ungueltig("unlesbar"));
    };
    if b.get("schema").and_then(Value::as_str) != Some(KENNUNG) {
        return Err(ungueltig("kennung-unbekannt"));
    }
    let roh = b
        .get("dokument")
        .and_then(|d| d.get("roh_sha256"))
        .and_then(Value::as_str);
    if roh != Some(sha256_hex(dokument).as_str()) {
        return Err(Bewertung {
            status: "nicht-passend",
            grund: Some("bindung"),
        });
    }
    eintraege_pruefen(&b, dokument).map_err(ungueltig)
}

/// Reads the rating of a document from its bytes; `None` is no file under the name.
#[must_use]
pub fn lesen(dokument: &[u8], bewertung: Option<&[u8]>) -> Bewertung {
    match lesen_voll(dokument, bewertung) {
        Ok(g) => Bewertung {
            status: g.dokument.klasse,
            grund: None,
        },
        Err(b) => b,
    }
}

/// Reads the rating of a document out of the files of a folder (name to bytes).
///
/// # Errors
///
/// `Err(())` when the document name does not end in `.md` or the document is not among the files.
#[allow(
    clippy::result_unit_err,
    reason = "the one failure is the wrong request, `anfrage-form`"
)]
pub fn aus_dateien(dokument: &str, dateien: &BTreeMap<String, Vec<u8>>) -> Result<Bewertung, ()> {
    let name = dateiname(dokument).ok_or(())?;
    let inhalt = dateien.get(dokument).ok_or(())?;
    Ok(lesen(inhalt, dateien.get(&name).map(Vec::as_slice)))
}
