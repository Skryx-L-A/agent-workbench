//! The write gate: every write into the knowledge store goes through one decision.
//!
//! The gate decides on a request to write and says with which class and which customer the write happens. It reads no file,
//! writes none, knows no clock and no randomness. Writing, the log line and the question to the decision point are the
//! caller's (contract `schreibtor`, section 1). The gate keeps no copy of a duty of the decision point: it only names the
//! tool a write is and checks, at the second call, what the decision point answered (addendum E7).
//!
//! - [`entscheide`] is the decision, the rules S1 to S18 and the class of section 5. It takes the settings of the gate
//!   (`datentor::Vorgabe` and [`Schreiben`]), the [`Kontext`] the calling program measured, the [`Anfrage`] of the writer and
//!   the [`Lage`] the caller read, and returns an [`Antwort`].
//! - [`json`] reads one case of the contract as JSON and writes the answers; the program `schreibtor` is a thin shell around
//!   it. The decision itself has no JSON.
//!
//! The classes, their order and the rule of what a route may read come from the crate `datentor` (`darf`, `wirksam`, rank);
//! the gate has no list of classes of its own.

pub mod form;
pub mod json;
mod ohne_doppel;
mod tor;
mod typen;

pub use tor::entscheide;
pub use typen::{
    Ablehnung, Anfrage, Antwort, Bestand, Erbe, Ergebnis, Erkannt, Felder, Freigabe, Herkunft,
    Kontext, Lage, Regel, Roh, Schreiben, Vorbelegung, Werkzeug, Ziel,
};
