//! The pure core of the platform service under Windows (contract `rust/spec/windows-einschluss/README.md`, section
//! "Steuer-Pipe des Plattformdienstes").
//!
//! The service answers one request per line on the pipe `\\.\pipe\wb-plattform`. This crate holds the parts that need
//! neither Windows nor a process: the line ([`zeile`], stage 1), the form of a request ([`form`], stages 2 to 8), the
//! table of the runs with the states `offen`, `leer` and `geschlossen` and the hold time of 60 s ([`tabelle`]), and the
//! answers and codes as values ([`antwort`]). The stages 9 to 18 need the service; they come with its system part.
//!
//! The crate has no `unsafe` and no call of the system; it builds and tests on every system.

pub mod antwort;
pub mod form;
pub mod tabelle;
pub mod zeile;

pub use antwort::{Antwort, Code, Zustand};
pub use form::{Anfrage, Ordner, Peer, Sitzung};

/// Stages 1 to 8 of the complete bytes of one connection.
///
/// `None` means no answer: the bytes hold no LF yet and are not too long (the service waits up to its read limit of 3 s and
/// then closes without an answer). Otherwise the request or the code of the first stage it violates.
#[must_use]
pub fn anfrage(roh: &[u8]) -> Option<Result<Anfrage, Code>> {
    match zeile::zeile(roh) {
        zeile::Zeile::Ganz(z) => Some(form::pruefen(z)),
        zeile::Zeile::Unvollstaendig => None,
        zeile::Zeile::Fehler(code) => Some(Err(code)),
    }
}
