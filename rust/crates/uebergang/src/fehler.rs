//! The errors of the program and their exit codes (contract, section 5.5).

use serde_json::{Value, json};

use crate::eingabe::Grund;

/// Every way a command ends without its result object.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fehler {
    /// Exit 2: wrong call (command, option, short form, missing argument, journal or output inside the vault).
    Aufruf(String),
    /// Exit 3: an input is unreadable or has the wrong form; the text names the input, never its content.
    Unlesbar(&'static str),
    /// Exit 3: a write step failed; the run stays `begonnen`.
    SchreibenFehlgeschlagen,
    /// Exit 5: the class file is invalid.
    KlassendateiUngueltig(Grund),
    /// Exit 5: the way back would overwrite a later change.
    GeaendertSeitApply,
    /// Exit 6: the journal is locked or a run is open.
    JournalOffen,
}

impl Fehler {
    /// The exit code of the error.
    #[must_use]
    pub fn code(&self) -> u8 {
        match self {
            Self::Aufruf(_) => 2,
            Self::Unlesbar(_) | Self::SchreibenFehlgeschlagen => 3,
            Self::KlassendateiUngueltig(_) | Self::GeaendertSeitApply => 5,
            Self::JournalOffen => 6,
        }
    }

    /// The JSON line on stdout (`fehler_ausgabe` of the schema); `None` for exit 2, whose stdout stays empty.
    #[must_use]
    pub fn als_json(&self) -> Option<Value> {
        match self {
            Self::Aufruf(_) => None,
            Self::Unlesbar(_) => Some(json!({"fehler": "unlesbar"})),
            Self::SchreibenFehlgeschlagen => Some(json!({"fehler": "schreiben-fehlgeschlagen"})),
            Self::KlassendateiUngueltig(grund) => {
                Some(json!({"fehler": "klassendatei-ungueltig", "grund": grund.code()}))
            }
            Self::GeaendertSeitApply => Some(json!({"fehler": "geaendert-seit-apply"})),
            Self::JournalOffen => Some(json!({"fehler": "journal-offen"})),
        }
    }
}
