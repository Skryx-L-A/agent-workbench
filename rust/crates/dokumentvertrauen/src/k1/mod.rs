//! K1: Wortlistenbau und referenzfreie Konvertierungsmerkmale.

mod gruende;
mod merkmale;
mod modell;
mod text;
pub(crate) mod unicode_tabellen;

pub use gruende::k1_gruende;
pub use merkmale::{KOPFZEILE_WIEDERHOLUNGEN, Merkmale, k1_merkmale, merkmale, unbekannt_anteil};
pub use modell::{Wortliste, baue_wortliste};
