//! The hook program `wb-gate` (contract `rust/spec/gate/README.md`).
//!
//! The core [`kern::entscheide`] is a pure function without input, output, clock or panic: the same rules and the same event
//! give the same decision on every platform. Around it, [`programm`] reads the call, the rules file and stdin, holds the
//! limit of 2000 ms and writes the format of the harness; [`pruefen`] is the check command of copilot hook files and of the
//! shells of pi and opencode. The crate has no `unsafe` and no secret and reads no file but the rules file (and, for `pruefen`,
//! the folder, the shell or the configuration of opencode). Its only socket is the client of the report channel with
//! `--melden` ([`melden`], section 15.3).

pub mod aufruf;
pub mod ausgabe;
pub mod code;
pub mod eingabe;
pub mod einrichtung;
mod json;
pub mod kern;
pub mod melden;
pub mod pfad;
pub mod programm;
pub mod pruefen;
pub mod push;
pub mod regeln;
mod sys;
