//! The pure core of the platform service under Windows (contract `rust/spec/windows-einschluss/README.md`, section
//! "Steuer-Pipe des Plattformdienstes").
//!
//! The service answers one request per line on the pipe `\\.\pipe\wb-plattform`. This crate holds the parts that need
//! neither Windows nor a process: the line ([`zeile`], stage 1), the form of a request ([`form`], stages 2 to 8), the
//! table of the runs with the states `offen`, `leer` and `geschlossen`, kept until `lauf_ende` or the end of the caller
//! ([`tabelle`]), and the answers and codes as values ([`antwort`]). Which protocol line a refusal gives, and the flood brake, stand in
//! [`ereignis`]. The stages 9 to 15 stand in [`kern`], which decides over
//! facts its system part gathers (processes, tokens, listeners, connections, jobs); the stages of the helper (16, 17) come
//! with a later step and answer `dienst.intern` until then.
//!
//! The control pipe itself ([`steuerpipe`]: name, access list, instances, the course of one connection) is pure as well. The
//! service frame and the pipe under Windows stand in [`sys`], whose submodule `windows` is the only place of the crate with
//! `unsafe`; under other systems the program `wb-plattform` ends with exit code 69.

#[cfg(test)]
mod allein;
pub mod antwort;
pub mod einrichten;
pub mod ereignis;
pub mod form;
pub mod helfer_pruefen;
pub mod kern;
pub mod ladepfad;
// The messages of the source `wb-plattform`, the same file the build script writes into the resource; the setup takes the line
// of its event from it (`einrichten::ereignis_zeile`).
#[path = "../meldungen/tabelle.rs"]
mod meldungen;
pub mod steuerpipe;
pub mod sys;
pub mod systemdaten;
pub mod tabelle;
// The decisions of the filter engine, pure and built on every system (contract addendum "Netzgrenze je AppContainer-SID",
// point 12); the Win32 calls stand in `sys/wfp_windows.rs`.
pub mod wfp;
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

/// The exit code of an unknown call (`EX_USAGE`).
pub const AUFRUF: u8 = 64;

/// The program `wb-plattform`: without an argument the service ([`sys::starten`]); `--einrichten [--erst]` and
/// `--entfernen [--rollback]` the setup by the installer ([`einrichten::programm`]); any other call is a usage error (64).
/// alt: every argument was a usage error.
#[must_use]
pub fn programm(argumente: impl Iterator<Item = OsString>) -> ExitCode {
    let argumente: Vec<OsString> = argumente.collect();
    match einrichten::aufruf(&argumente) {
        einrichten::Aufruf::Dienst => sys::starten(),
        einrichten::Aufruf::Einrichtung(modus) => einrichten::programm(modus),
        einrichten::Aufruf::Falsch => {
            let _ = writeln!(std::io::stderr(), "{}", einrichten::FALSCH_ZEILE);
            ExitCode::from(AUFRUF)
        }
    }
}
