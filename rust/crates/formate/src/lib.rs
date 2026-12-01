//! Formats of the new interface. The module [`kette`] holds the audit line `ausgabe.gesperrt`, the hash
//! chain over lines, the writing over months with anchors and the check of a chain; the contract is
//! `rust/spec/protokollzeile/README.md`. The program `kette` (`src/main.rs`) is the commands `kette pruefe` and
//! `kette pruefe-quelle`. The module [`leckformen`] holds the forms of a secret that the leak locks of the holder and of
//! the model path look for.

pub mod kette;
pub mod leckformen;
