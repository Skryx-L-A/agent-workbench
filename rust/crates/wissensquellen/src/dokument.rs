//! The check of a prepared document at the hand-over (rule Q9, section 7.1): Markdown with a flat YAML head.
//!
//! A head with a data class or a customer is refused: data class and customer of a piece come only from the source file. The tool adds
//! the hashes `roh_sha256` and `inhalt_sha256`.

use std::collections::BTreeMap;

use formate::kette::sha256_hex;
use notiz_kern::text::strip;

use crate::form::zeit_form;
use crate::quellen::Quellendatei;

/// The fields that must be there and known.
pub const PFLICHT: [&str; 5] = [
    "source_key",
    "source_system",
    "source_id",
    "source_revision",
    "converter",
];

/// The fields that must be a text when they are known.
const TEXT: [&str; 20] = [
    "source_key",
    "source_system",
    "source_id",
    "source_revision",
    "converter",
    "converter_version",
    "source",
    "format",
    "source_url",
    "source_title",
    "source_path",
    "source_area",
    "source_author",
    "source_creator",
    "source_editor",
    "source_owner",
    "generator",
    "conversion_status",
    "conversion_grade",
    "language",
];

/// The fields that must be a point in time when they are known.
pub const ZEIT: [&str; 5] = [
    "source_modified",
    "converted_at",
    "source_changed_at",
    "source_created_at",
    "source_data_modified",
];

/// The fields that never stand in the head: a data class or a customer.
pub const VERBOTEN: [&str; 6] = [
    "klasse",
    "datenklasse",
    "data_class",
    "classification",
    "kunde",
    "customer",
];

/// A scalar of the head.
#[derive(Clone, Debug, PartialEq)]
pub enum Skalar {
    /// Empty, `null` or `~`: unknown.
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// A whole number.
    Ganz(i64),
    /// A number with a fraction.
    Bruch(f64),
    /// A text.
    Text(String),
}

/// Why a document is refused, in the order of section 7.1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grund {
    /// There is no head.
    KeinKopf,
    /// A line of the head is not flat.
    NichtFlach,
    /// A field is there twice.
    Doppelt,
    /// A data class or a customer in the head.
    DatenklasseImDokument,
    /// A mandatory field is missing or unknown.
    PflichtFehlt,
    /// A field has the wrong type.
    Typ,
    /// A point in time has the wrong form.
    DatumForm,
    /// `source_key` is not a source of the file.
    QuelleUnbekannt,
    /// `source_system` is not the kind of the source.
    QuelleAbweichend,
}

impl Grund {
    /// The code in the output.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::KeinKopf => "kein-kopf",
            Self::NichtFlach => "nicht-flach",
            Self::Doppelt => "doppelt",
            Self::DatenklasseImDokument => "datenklasse-im-dokument",
            Self::PflichtFehlt => "pflicht-fehlt",
            Self::Typ => "typ",
            Self::DatumForm => "datum-form",
            Self::QuelleUnbekannt => "quelle-unbekannt",
            Self::QuelleAbweichend => "quelle-abweichend",
        }
    }
}

/// An accepted document.
#[derive(Clone, Debug, PartialEq)]
pub struct Dokument {
    /// The fields of the head by name.
    pub kopf: BTreeMap<String, Skalar>,
    /// The sha256 of all bytes.
    pub roh_sha256: String,
    /// The sha256 of the text after the head, without the line breaks that follow the head.
    pub inhalt_sha256: String,
}

/// A whole number: `-?(0|[1-9][0-9]*)`.
fn ist_ganz(t: &str) -> bool {
    let z = t.strip_prefix('-').unwrap_or(t);
    !z.is_empty() && z.bytes().all(|b| b.is_ascii_digit()) && (z == "0" || !z.starts_with('0'))
}

/// A number with a fraction: `-?(0|[1-9][0-9]*)\.[0-9]+`.
fn ist_bruch(t: &str) -> bool {
    t.split_once('.').is_some_and(|(vor, nach)| {
        ist_ganz(vor) && !nach.is_empty() && nach.bytes().all(|b| b.is_ascii_digit())
    })
}

/// One value of the head.
fn skalar(roh: &str) -> Result<Skalar, Grund> {
    let roh = strip(roh);
    if matches!(roh, "" | "null" | "~") {
        return Ok(Skalar::Null);
    }
    if roh == "true" || roh == "false" {
        return Ok(Skalar::Bool(roh == "true"));
    }
    if ist_ganz(roh) {
        // A whole number beyond 64 bits is not a value of this head: fail closed.
        return roh.parse().map(Skalar::Ganz).map_err(|_| Grund::NichtFlach);
    }
    if ist_bruch(roh) {
        return roh
            .parse()
            .map(Skalar::Bruch)
            .map_err(|_| Grund::NichtFlach);
    }
    if roh.starts_with('"') {
        if roh.len() < 2 || !roh.ends_with('"') {
            return Err(Grund::NichtFlach);
        }
        return serde_json::from_str::<String>(roh)
            .map(Skalar::Text)
            .map_err(|_| Grund::NichtFlach);
    }
    if let Some(rest) = roh.strip_prefix('\'') {
        return match rest.strip_suffix('\'') {
            Some(inner) => Ok(Skalar::Text(inner.replace("''", "'"))),
            None => Err(Grund::NichtFlach),
        };
    }
    if roh.starts_with(['[', '{', '|', '>', '&', '*', '!', '-']) || roh.contains(": ") {
        return Err(Grund::NichtFlach);
    }
    Ok(Skalar::Text(roh.to_owned()))
}

/// One line `key: value` of the head: the key and the rest.
fn zeile(z: &str) -> Option<(&str, &str)> {
    let ende = z
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(z.len());
    let schluessel = &z[..ende];
    let erstes = schluessel.chars().next()?;
    if erstes.is_ascii_digit() {
        return None;
    }
    let rest = z[ende..].strip_prefix(':')?;
    if rest.is_empty() {
        return Some((schluessel, ""));
    }
    rest.strip_prefix(' ').map(|w| (schluessel, w))
}

/// The head and the text after it.
fn kopf_lesen(text: &str) -> Result<(BTreeMap<String, Skalar>, String), Grund> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let zeilen: Vec<&str> = text.split('\n').collect();
    if zeilen.first().map(|z| z.trim_end_matches('\r')) != Some("---") {
        return Err(Grund::KeinKopf);
    }
    let mut felder = BTreeMap::new();
    for (i, roh) in zeilen.iter().enumerate().skip(1) {
        let z = roh.trim_end_matches('\r');
        if z == "---" {
            let inhalt = zeilen[i + 1..].join("\n");
            return Ok((felder, inhalt.trim_start_matches(['\r', '\n']).to_owned()));
        }
        if strip(z).is_empty() || z.starts_with('#') {
            continue;
        }
        let (name, wert) = zeile(z).ok_or(Grund::NichtFlach)?;
        if felder.contains_key(name) {
            return Err(Grund::Doppelt);
        }
        felder.insert(name.to_owned(), skalar(wert)?);
    }
    Err(Grund::KeinKopf)
}

/// Whether the head of a text sets `is_generated: true`; a text without a readable head, an empty value, `null` and `~` mean no.
#[must_use]
pub fn generiert_kennzeichen(text: &str) -> bool {
    kopf_lesen(text)
        .is_ok_and(|(felder, _)| bekannt(&felder, "is_generated") == Some(&Skalar::Bool(true)))
}

fn bekannt<'a>(felder: &'a BTreeMap<String, Skalar>, name: &str) -> Option<&'a Skalar> {
    felder.get(name).filter(|w| **w != Skalar::Null)
}

/// Checks a prepared document against the source file.
///
/// # Errors
///
/// The first [`Grund`] of section 7.1.
pub fn pruefen(quellen: &Quellendatei, text: &str) -> Result<Dokument, Grund> {
    let (felder, inhalt) = kopf_lesen(text)?;
    if VERBOTEN.iter().any(|k| felder.contains_key(*k)) {
        return Err(Grund::DatenklasseImDokument);
    }
    if PFLICHT.iter().any(|k| bekannt(&felder, k).is_none()) {
        return Err(Grund::PflichtFehlt);
    }
    let kein_text = |k: &&str| bekannt(&felder, k).is_some_and(|w| !matches!(w, Skalar::Text(_)));
    if TEXT.iter().chain(&ZEIT).any(kein_text) {
        return Err(Grund::Typ);
    }
    let falsch = match bekannt(&felder, "source_revision_number") {
        Some(Skalar::Ganz(_)) | None => false,
        Some(_) => true,
    } || match bekannt(&felder, "is_generated") {
        Some(Skalar::Bool(_)) | None => false,
        Some(_) => true,
    } || match bekannt(&felder, "conversion_confidence") {
        Some(Skalar::Ganz(n)) => !(0..=1).contains(n),
        Some(Skalar::Bruch(b)) => !(0.0..=1.0).contains(b),
        Some(_) => true,
        None => false,
    };
    if falsch {
        return Err(Grund::Typ);
    }
    let zeit_falsch = ZEIT
        .iter()
        .any(|k| matches!(bekannt(&felder, k), Some(Skalar::Text(t)) if !zeit_form(t)));
    if zeit_falsch {
        return Err(Grund::DatumForm);
    }
    let text_von = |k: &str| match bekannt(&felder, k) {
        Some(Skalar::Text(t)) => t.clone(),
        _ => String::new(),
    };
    let Some(quelle) = quellen.quellen.get(&text_von("source_key")) else {
        return Err(Grund::QuelleUnbekannt);
    };
    if text_von("source_system") != quelle.art.code() {
        return Err(Grund::QuelleAbweichend);
    }
    Ok(Dokument {
        kopf: felder,
        roh_sha256: sha256_hex(text.as_bytes()),
        inhalt_sha256: sha256_hex(inhalt.as_bytes()),
    })
}
