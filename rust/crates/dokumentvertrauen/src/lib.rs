//! Core of the document trust rating: a pure Rust library, no process, no network.
//!
//! Every unit reproduces a Python model bit for bit (CPython 3.14, the libm of the machine), so the numbers of a
//! rating do not depend on the language that computes them. The crate reads and computes; it deletes, merges and
//! writes nothing in a knowledge store. An action such as `loeschen` is only a label of a verdict, never an
//! operation: the stage that executes it decides, and a model text or a document text never sets one.
//!
//! Terms: the rating of a document is its **Qualitaetsklasse** (`ok`, `veraltet`, `konflikt`, `konvertierung_schlecht`,
//! `unklar`, `generiert`, `duplikat`, in the key `klasse` of a verdict, as the cases of the Python model write it).
//! The **Datenklasse** and the customer of a source belong to the gate `datentor`; this crate carries them through
//! (`produkt::daten::chunk_payload`), never derives them and never changes them (a rating never changes a Datenklasse).

#![allow(
    missing_docs,
    unused_qualifications,
    clippy::pedantic,
    clippy::unwrap_used,
    reason = "the code is a port of a Python model and keeps its names and its order of operations; the tests unwrap"
)]

pub mod cv;
pub mod k1;
pub mod k2;
pub mod merkmale;
pub mod ml;
pub mod paare;
pub mod produkt;
pub mod pruefstand;
pub mod python;
pub mod regeln;
pub mod text;
pub mod verfahren;
pub mod vertrag;
