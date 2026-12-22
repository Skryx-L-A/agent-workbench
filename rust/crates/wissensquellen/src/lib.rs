//! Existing knowledge stores of a person, several and of different kinds (contract `rust/spec/wissensquellen/README.md`).
//!
//! The crate does five things and nothing else: it checks the source file of a person, it gives every piece the data class and
//! the customer of its source (the unit for the decision `darf` of `datentor`), it reads the handovers to the stages behind (a
//! prepared document, the separate rating `wb-bewertung/1` with its quality classes, a hit with its origin), it has the
//! adapters of several kinds of source (a Markdown vault in git, the text files of a git repository, a wiki behind a call path),
//! and it says when a read is not complete. It has no search, no index, no preparation and no rating of its own, no network and
//! no unsafe code. Everything that comes from a source file or a document is foreign input and is limited in size.
//!
//! **Locked for other crates.** Until the open points 10 to 12 of section 12 of the contract are closed, no other crate uses the
//! ways that read or grade: [`quellen`], [`vault`], [`git`], [`git_repo`], [`wiki`], [`einstufen`], [`untergrenze`], [`treffer`].
//! Allowed are [`bewertung`], [`dokument::generiert_kennzeichen`] and [`form::ueberschriftenpfad`]. `tests/sperre.rs` checks it.
//!
//! - [`form`]: the forms of keys, paths, places and times, and the heading path of a unit (rule Q24).
//! - [`abgleich`]: the same content in two sources (rule Q18).
//! - [`grenzen`]: the limit per file that the admins set (rule Q23).
//! - [`lesestand`]: the result of reading one source, complete or not (rule Q21).
//! - [`quellen`]: the source file and its check (rules Q1 to Q7, Q15, Q17, Q19).
//! - [`einstufen`]: data class, customer and origin of a piece (rules Q3, Q4, Q7, Q8).
//! - [`untergrenze`]: the lower limit of the admins per kind and location (rule Q14).
//! - [`verbindung`]: the state of the connection of each source (rules Q13, Q20, Q21).
//! - [`dokument`]: the check of a prepared document (rule Q9).
//! - [`bewertung`]: the reader of the rating, the quality of a document (rule Q10, and Q16 for its separation from the data
//!   class).
//! - [`treffer`]: the check of a hit before the gate (rule Q11).
//! - [`vault`] and [`git`]: the adapter for a Markdown vault in git (rule Q12).
//! - [`git_repo`]: the adapter for the text files of a git repository (rule Q23).
//! - [`wiki`]: the adapter for a wiki behind a call path that only reads (section 8.4 of the contract).
//! - [`ausgabe`]: the JSON forms of the results.

pub mod abgleich;
pub mod ausgabe;
pub mod bewertung;
pub mod dokument;
pub mod einstufen;
pub mod form;
pub mod git;
/// The adapter for the text files of a git repository at one commit, read only (kind `git-repo`).
pub mod git_repo;
pub mod grenzen;
pub mod lesestand;
pub mod quellen;
pub mod treffer;
pub mod untergrenze;
pub mod vault;
pub mod verbindung;
/// The adapter of the kind `wiki` (access `mcp`): the call path as a trait and the read with limits.
pub mod wiki;

pub use einstufen::{Anfrage, Einheit, Einstufung, RegelStand, Regeldateien};
pub use quellen::{Fehler, Quellendatei, Zustand};
pub use untergrenze::Untergrenzen;
