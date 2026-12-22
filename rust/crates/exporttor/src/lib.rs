//! The export and push gate (contract `rust/spec/export-tor/README.md`): the program `wb-export-tor` and the library behind it.
//!
//! [`entscheid::entscheide`] is the core: one function over an input, the options, the duty file and the used approvals, without
//! file, clock or environment, so the stages of contract section 8 give the same decision on every system. Around it,
//! [`programm`] reads the call, the files and stdin and writes the answer of [`ausgabe`]; the hook `pre-push` and the start check
//! go through the interface [`programm::Anschluss`], built in [`hook`]; the hook `pre-commit` checks A77 before a commit. [`kennzeichnung`] is the one function behind the marking of AI content
//! (A77) and the draft marking (A78) that the gate uses before a commit as well.
//! The crate has no `unsafe` and no network; a finding names a place and a rule, never a value.

pub mod agenten;
pub mod aufruf;
pub mod ausgabe;
pub mod code;
pub mod eingabe;
pub mod entscheid;
mod form;
mod frage;
pub mod fund;
mod geheimnis;
pub mod hook;
mod identitaet;
mod json;
pub mod kennzeichnung;
mod mensch;
pub mod optionen;
pub mod pflichten;
pub mod programm;
pub mod protokoll;
mod repopruefung;
mod server;
mod sperrliste;
/// The Windows side of the rights of the hook folder; never compiled elsewhere.
mod sys {
    #[cfg(windows)]
    pub(crate) mod windows;
}
mod text;
mod umstellen;
mod vorcommit;
pub mod zielrepo;

#[cfg(any(test, feature = "pruefbau"))]
pub use umstellen::umstellen_mit;
