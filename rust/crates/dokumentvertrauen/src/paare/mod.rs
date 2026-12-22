//! Kandidatenpaare der Vertrauensbewertung (Paket D): Normalisierung, Shingles, Jaccard, Hash-, Text-, Linien-
//! und Zusatzquellen (V3, V3b) sowie die V25-Erweiterung.

pub mod kandidaten;
pub mod normalisierung;
pub mod pruefstand;
pub mod schindeln;
pub mod v25;
mod zusatz;

pub(crate) use zusatz::terme;
