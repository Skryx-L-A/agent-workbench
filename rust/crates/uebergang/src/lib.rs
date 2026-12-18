//! Transition of a vault in schema 4 into the new format (contract `rust/spec/uebergang/README.md`).
//!
//! The new format is the vault unchanged, byte for byte, plus two files outside it: the rule file (folder to class) and the
//! class stamps (one stamp per unit). No function of this crate writes into the vault. Module boundaries:
//!
//! - [`klassen`]: the classes, the default class and the customers of the settings (contract 3), read only.
//! - [`eingabe`]: the class file of the admins and the export of the old stack, with their checks (rule U1, section 3.3).
//! - [`rechnung`]: the pure calculation of folder classes, stamps, findings and rule file (rules U2 to U8).
//! - [`pruefung`]: the pure comparison of the check command (rule U9).
//! - [`vault`]: the read-only walk through the vault: units, heads and the manifest.
//! - [`journal`]: lock, stack of runs, bytes before each write, report and log line (rules U10, U11, U13).
//! - [`json`]: the reader of every JSON file, which refuses a duplicate key.
//! - [`ausgabe`]: the JSON forms of the outputs, the report and the log line.
//! - [`cli`]: the four commands and the exit codes.
//!
//! Only [`vault`] and [`journal`] touch the file system; everything else is a pure function.

pub mod ausgabe;
pub mod cli;
pub mod eingabe;
pub mod fehler;
pub mod journal;
pub mod json;
pub mod klassen;
pub mod pruefung;
pub mod rechnung;
pub mod vault;

pub use fehler::Fehler;

#[cfg(test)]
mod tests;
