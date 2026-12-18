//! Rule levels, version 2 (contract `rust/spec/regelebenen/README.md`, section 15): settings at run time.
//!
//! A pure library. It opens no file, uses no network, reads no clock, draws no random number and starts no process.
//! The caller hands in bytes and the results of `fstat`; the library hands back values and fixed codes.
//!
//! - [`ansicht::wirksam`] and [`ansicht::pruefen`]: the view per person, window, browser or both, from the field `ansicht` of the
//!   company default (15.21, A162).
//! - [`vorgabe`]: the company default. [`vorgabe::laden`] reads its bytes (stage H4), [`vorgabe::h3`] checks file, folder
//!   and parents from the data of `fstat` (stage H3), [`vorgabe::Firmenvorgabe::stand`] builds the [`Stand`] with the
//!   mapping of accounts to pseudonyms that the caller owns (15.2, DI-L11).
//! - [`setzen`] and [`sicht`] (15.4 to 15.6 and 15.11) over the catalogue [`katalog`] (15.1).
//! - [`frist::wirksam`]: the effective deadline of a release for each MCP server (15.1.2).
//! - [`einstellungsdatei::schreiben`]: the loader writes the block `effort` and the options of the pilot of the level `firma`
//!   into the settings file of contract 2 (15.14).
//! - [`gate::regeldatei`]: the loader builds the rule file of the gate (contract `gate`, section 5.4) from the levels (15.15).
//! - [`kosten::preis`]: the start of a run reads the price per route and model from the level `firma` (15.16, A85).
//! - [`modellklassen::wirksam`]: the data gate reads the classes per provider and model over the levels (15.20, A194).
//! - [`auswertung::kosten`]: the evaluation command reads the switch, the budgets and the customer of each project of the level
//!   `firma` for the cost evaluation (15.18, A86).
//! - [`pflichten::datei`]: the loader builds the duty file of the operator (A77, A78) from the level `firma` and the settings
//!   file (15.19.2).
//! - [`inventar::inventar`]: the inventory of routes, models, harnesses and MCP servers with its export (A94, 15.19.3).
//! - [`json::streng_lesen`]: the strict reader that refuses a duplicate key.

pub mod ansicht;
pub mod auswertung;
pub mod einstellung;
pub mod einstellungsdatei;
pub mod frist;
pub mod gate;
pub mod inventar;
pub mod json;
pub mod katalog;
pub mod kosten;
pub mod modellklassen;
pub mod pflichten;
pub mod vorgabe;

pub use einstellung::{
    Code, Einstellungen, Grund, Pruefung, Sichteintrag, Stand, Werte, Zeile, setzen, sicht,
};
