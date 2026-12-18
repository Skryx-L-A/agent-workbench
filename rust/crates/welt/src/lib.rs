//! Core of the agent carrier: worlds, agents, tickets, questions and messages.
//!
//! The library holds the logic only. It reads no file, starts no process, opens no socket and asks for neither
//! the time nor a random number: the caller gives every identifier and every time. One action goes in through
//! [`Welt::anwenden`], its effects come out; a refused action changes nothing. The contract is
//! `rust/spec/welt/README.md`; the security rules of its section 4.5 are named in the comments as `R-WELT-...`.

mod austausch;
mod daten;
mod fehler;
mod kern;
mod tickets;

#[cfg(test)]
mod tests;

pub use crate::daten::{
    Abnahme, AbnahmeGrund, AbnahmeRolle, Agent, AgentZustand, Akteur, Anlass, Art, Ergebnis, Frage,
    FrageStand, Handlung, Nachricht, Neu, Parken, Pruefung, Risiko, RisikoAbnahme, Stand, Stufe,
    Ticket, Urteil, Weckbedingung, WeltZustand, Wirkung, Ziel,
};
pub use crate::fehler::{Ablehnung, Code};
pub use crate::kern::{BEMERKUNG_MAX, KENNUNG_MAX, TEXT_MAX, TITEL_MAX, Welt, kennung_gueltig};
