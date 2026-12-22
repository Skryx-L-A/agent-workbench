//! The result of reading one source: complete or not (rule Q21, section 6.2).
//!
//! A read of a source that stops half way (the paging breaks off, a deadline passes, the rate limit answers, a limit of the run
//! is reached, the hub blocks the tool) must not look like a complete read: the search names such a source as incomplete
//! instead of delivering less without a word. The pieces that were read still go one by one through the gate. This module
//! checks the result an adapter hands in and lists the incomplete sources.

use serde_json::Value;

use crate::quellen::Quellendatei;

/// Why a read is not complete.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeseGrund {
    /// The paging or the connection broke off.
    Abbruch,
    /// The deadline of the whole read passed.
    Frist,
    /// The source answered with a rate limit.
    Ratenbegrenzung,
    /// A limit of the run (pieces, bytes) was reached.
    Grenze,
    /// The hub blocked a tool that the read needs.
    WerkzeugGesperrt,
    /// A list changed while it was read (an identifier came twice), so an entry may be missing.
    ListeVeraendert,
}

impl LeseGrund {
    /// The code in the files.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Abbruch => "abbruch",
            Self::Frist => "frist",
            Self::Ratenbegrenzung => "ratenbegrenzung",
            Self::Grenze => "grenze",
            Self::WerkzeugGesperrt => "werkzeug-gesperrt",
            Self::ListeVeraendert => "liste-veraendert",
        }
    }

    /// The reason of a code; `None` for any other text.
    #[must_use]
    pub fn aus_code(code: &str) -> Option<Self> {
        [
            Self::Abbruch,
            Self::Frist,
            Self::Ratenbegrenzung,
            Self::Grenze,
            Self::WerkzeugGesperrt,
            Self::ListeVeraendert,
        ]
        .into_iter()
        .find(|g| g.code() == code)
    }
}

/// The result of reading one source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lesestand {
    /// Everything that the source offers in the selection was read.
    pub vollstaendig: bool,
    /// The number of pieces that were read.
    pub gelesen: u64,
    /// Why the read is not complete; `None` exactly when it is complete.
    pub grund: Option<LeseGrund>,
}

/// Why a result is refused; checked in this order for every source in the byte order of the keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grund {
    /// The source is not in the source file.
    QuelleUnbekannt,
    /// The source is off.
    QuelleAus,
    /// The results are no object, or a result has not exactly its three fields of the right types.
    ErgebnisForm,
    /// A complete read with a reason.
    GrundUnerwartet,
    /// An incomplete read without a reason.
    GrundFehlt,
    /// A reason that is none of the six.
    GrundUnbekannt,
}

impl Grund {
    /// The code in the output.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::QuelleUnbekannt => "quelle-unbekannt",
            Self::QuelleAus => "quelle-aus",
            Self::ErgebnisForm => "ergebnis-form",
            Self::GrundUnerwartet => "grund-unerwartet",
            Self::GrundFehlt => "grund-fehlt",
            Self::GrundUnbekannt => "grund-unbekannt",
        }
    }
}

/// A source that was not read completely.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unvollstaendig {
    /// The key of the source.
    pub quelle: String,
    /// The number of pieces that were read.
    pub gelesen: u64,
    /// Why the read stopped.
    pub grund: LeseGrund,
}

impl Lesestand {
    /// A complete read of `gelesen` pieces.
    #[must_use]
    pub fn vollstaendig(gelesen: u64) -> Self {
        Self {
            vollstaendig: true,
            gelesen,
            grund: None,
        }
    }

    /// A read of `gelesen` pieces that stopped for `grund`.
    #[must_use]
    pub fn abgebrochen(gelesen: u64, grund: LeseGrund) -> Self {
        Self {
            vollstaendig: false,
            gelesen,
            grund: Some(grund),
        }
    }

    /// The result as JSON, as the contract writes it.
    #[must_use]
    pub fn als_json(&self) -> Value {
        serde_json::json!({
            "vollstaendig": self.vollstaendig,
            "gelesen": self.gelesen,
            "grund": self.grund.map(LeseGrund::code),
        })
    }

    /// The result of a JSON value: exactly the fields `vollstaendig` (a truth value), `gelesen` (a whole number from 0 to
    /// 2^63 - 1) and `grund` (a text or `null`).
    ///
    /// # Errors
    ///
    /// [`Grund::ErgebnisForm`], [`Grund::GrundUnerwartet`], [`Grund::GrundFehlt`] or [`Grund::GrundUnbekannt`], the first that
    /// applies.
    pub fn aus_json(wert: &Value) -> Result<Self, Grund> {
        let Value::Object(o) = wert else {
            return Err(Grund::ErgebnisForm);
        };
        if o.len() != 3 {
            return Err(Grund::ErgebnisForm);
        }
        let (Some(Value::Bool(vollstaendig)), Some(gelesen), Some(grund)) =
            (o.get("vollstaendig"), o.get("gelesen"), o.get("grund"))
        else {
            return Err(Grund::ErgebnisForm);
        };
        let gelesen = gelesen
            .as_u64()
            .filter(|n| i64::try_from(*n).is_ok())
            .ok_or(Grund::ErgebnisForm)?;
        let grund = match grund {
            Value::Null => None,
            Value::String(t) => Some(t.as_str()),
            _ => return Err(Grund::ErgebnisForm),
        };
        match (*vollstaendig, grund) {
            (true, None) => Ok(Self::vollstaendig(gelesen)),
            (true, Some(_)) => Err(Grund::GrundUnerwartet),
            (false, None) => Err(Grund::GrundFehlt),
            (false, Some(t)) => LeseGrund::aus_code(t)
                .map(|g| Self::abgebrochen(gelesen, g))
                .ok_or(Grund::GrundUnbekannt),
        }
    }
}

/// Checks the results of the sources and names the incomplete ones, in the byte order of the keys.
///
/// # Errors
///
/// The first [`Grund`], source by source in the byte order of the keys.
pub fn pruefen(quellen: &Quellendatei, ergebnisse: &Value) -> Result<Vec<Unvollstaendig>, Grund> {
    let Value::Object(o) = ergebnisse else {
        return Err(Grund::ErgebnisForm);
    };
    let mut schluessel: Vec<&String> = o.keys().collect();
    schluessel.sort();
    let mut aus = Vec::new();
    for s in schluessel {
        let q = quellen.quellen.get(s).ok_or(Grund::QuelleUnbekannt)?;
        if !q.an {
            return Err(Grund::QuelleAus);
        }
        let stand = Lesestand::aus_json(&o[s])?;
        if let Some(grund) = stand.grund {
            aus.push(Unvollstaendig {
                quelle: s.clone(),
                gelesen: stand.gelesen,
                grund,
            });
        }
    }
    Ok(aus)
}
