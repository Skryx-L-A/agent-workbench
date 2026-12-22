//! The limit per file that the admins set per kind and per location (rule Q23, section 4.7).
//!
//! A file above the limit is left out, never read in part. The admins set the limits; the contract takes them as an input and
//! not from the source file of the person. The effective limit of a source is the one of its location, else the one of its
//! kind, else the default of 1 MiB: the narrower place wins, which is not the rule of the lower limit of a data class (4.5).
//! The upper bound of 16 MiB keeps the memory of one read small enough that a wrong value cannot starve the process, and the
//! lower bound of 1 KiB keeps a wrong value from turning every file away.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::quellen::{Art, Quelle, Zugang, ort_kennung};

/// The limit per file when the admins set none: 1 MiB.
pub const DATEI_MAX_VORGABE: u64 = 1_048_576;
/// The smallest limit that can be set: 1 KiB.
pub const DATEI_MAX_UNTEN: u64 = 1024;
/// The largest limit that can be set: 16 MiB.
pub const DATEI_MAX_OBEN: u64 = 16 * 1_048_576;

/// Why the limits are refused: the stage delivers nothing then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grund {
    /// An unknown kind or access, a missing or unknown key, a value that is no whole number, or a location that stands twice.
    Form,
    /// A value is outside 1024 to 16 MiB.
    Wert,
}

impl Grund {
    /// The code in the output.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Form => "grenzen-form",
            Self::Wert => "grenzen-wert",
        }
    }
}

/// The checked limits: per code of a kind, and per identity of a location.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Inhalt {
    arten: BTreeMap<String, u64>,
    orte: BTreeMap<String, u64>,
}

/// The limits of the admins, or the reason why they were refused. Without limits the default applies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grenzen {
    stand: Result<Inhalt, Grund>,
}

impl Default for Grenzen {
    fn default() -> Self {
        Self::keine()
    }
}

impl Grenzen {
    /// No limit is set: the default applies everywhere.
    #[must_use]
    pub fn keine() -> Self {
        Self {
            stand: Ok(Inhalt::default()),
        }
    }

    /// The limits of a JSON value; `None` is no limit. A wrong form is kept and shows when a limit is asked for.
    #[must_use]
    pub fn aus_json(wert: Option<&Value>) -> Self {
        match wert {
            None | Some(Value::Null) => Self::keine(),
            Some(w) => Self { stand: lesen(w) },
        }
    }

    /// The reason why the limits are refused, if they are.
    ///
    /// # Errors
    ///
    /// The [`Grund`] of the refusal.
    pub fn pruefen(&self) -> Result<(), Grund> {
        self.stand.as_ref().map(|_| ()).map_err(|g| *g)
    }

    /// The effective limit per file for a source: the location, else the kind, else the default.
    ///
    /// # Errors
    ///
    /// The [`Grund`] of the refusal of the limits.
    pub fn datei_max(&self, q: &Quelle) -> Result<u64, Grund> {
        let inhalt = self.stand.as_ref().map_err(|g| *g)?;
        Ok(inhalt
            .orte
            .get(&q.ort_kennung())
            .or_else(|| inhalt.arten.get(q.art.code()))
            .copied()
            .unwrap_or(DATEI_MAX_VORGABE))
    }
}

/// A limit: a whole number in the range of 64 bits with sign (else the form is wrong), from 1 KiB to 16 MiB (else the value).
fn zahl(w: &Value) -> Result<u64, Grund> {
    let n = w.as_i64().ok_or(Grund::Form)?;
    u64::try_from(n)
        .ok()
        .filter(|n| (DATEI_MAX_UNTEN..=DATEI_MAX_OBEN).contains(n))
        .ok_or(Grund::Wert)
}

fn lesen(wert: &Value) -> Result<Inhalt, Grund> {
    let Value::Object(o) = wert else {
        return Err(Grund::Form);
    };
    if !o.keys().all(|k| matches!(k.as_str(), "arten" | "orte")) {
        return Err(Grund::Form);
    }
    let leer = serde_json::Map::new();
    let arten = match o.get("arten") {
        None => &leer,
        Some(Value::Object(a)) => a,
        Some(_) => return Err(Grund::Form),
    };
    let orte: &[Value] = match o.get("orte") {
        None => &[],
        Some(Value::Array(l)) => l,
        Some(_) => return Err(Grund::Form),
    };
    let mut inhalt = Inhalt::default();
    let mut schluessel: Vec<&String> = arten.keys().collect();
    schluessel.sort();
    for art in schluessel {
        let Value::Object(e) = &arten[art] else {
            return Err(Grund::Form);
        };
        if Art::aus_code(art).is_none() || e.len() != 1 {
            return Err(Grund::Form);
        }
        let n = zahl(e.get("datei_max").ok_or(Grund::Form)?)?;
        inhalt.arten.insert(art.clone(), n);
    }
    for e in orte {
        let Value::Object(e) = e else {
            return Err(Grund::Form);
        };
        if e.len() != 3
            || !["zugang", "ort", "datei_max"]
                .iter()
                .all(|f| e.contains_key(*f))
        {
            return Err(Grund::Form);
        }
        let zugang = e
            .get("zugang")
            .and_then(Value::as_str)
            .and_then(Zugang::aus_code)
            .ok_or(Grund::Form)?;
        let ort = e.get("ort").and_then(Value::as_str).ok_or(Grund::Form)?;
        let n = zahl(&e["datei_max"])?;
        if inhalt.orte.insert(ort_kennung(zugang, ort), n).is_some() {
            return Err(Grund::Form);
        }
    }
    Ok(inhalt)
}
