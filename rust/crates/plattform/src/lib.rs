//! The pure core of the platform service under Windows (contract `rust/spec/windows-einschluss/README.md`, section
//! "Steuer-Pipe des Plattformdienstes").
//!
//! The service answers one request per line on the pipe `\\.\pipe\wb-plattform`. This crate holds the parts that need
//! neither Windows nor a process: the line ([`zeile`], stage 1), the form of a request ([`form`], stages 2 to 8), the
//! table of the runs with the states `offen`, `leer` and `geschlossen`, kept until `lauf_ende` or the end of the caller
//! ([`tabelle`]), and the answers and codes as values ([`antwort`]). The stages 9 to 15 stand in [`kern`], which decides over
//! facts its system part gathers (processes, tokens, listeners, connections, jobs); the stages of the helper (16, 17) come
//! with a later step and answer `dienst.intern` until then.
//!
//! The control pipe itself ([`steuerpipe`]: name, access list, instances, the course of one connection) is pure as well. The
//! service frame and the pipe under Windows stand in [`sys`], whose submodule `windows` is the only place of the crate with
//! `unsafe`; under other systems the program `wb-plattform` ends with exit code 69.

pub mod antwort;
pub mod form;
pub mod kern;
pub mod ladepfad;
pub mod steuerpipe;
pub mod sys;
pub mod systemdaten;
pub mod tabelle;
pub mod zeile;

use std::ffi::OsString;
use std::io::Write as _;
use std::process::ExitCode;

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

/// The exit code of a call with an argument (`EX_USAGE`).
pub const AUFRUF: u8 = 64;

/// The program `wb-plattform`: without an argument the service ([`sys::starten`]); any argument is a usage error (64), since the
/// service control manager starts the program without one.
#[must_use]
pub fn programm(mut argumente: impl Iterator<Item = OsString>) -> ExitCode {
    if argumente.next().is_some() {
        let _ = writeln!(
            std::io::stderr(),
            "wb-plattform: kein Argument erlaubt; der Dienststeuerungs-Manager startet das Programm ohne Argumente"
        );
        return ExitCode::from(AUFRUF);
    }
    sys::starten()
}
