//! K2: Zeichen-n-Gramm-Modell der Konvertierungsmerkmale (Normalisierung, `_p`, Bits, Bau).

pub mod bau;
pub mod modell;
pub mod normalisierung;

pub use bau::{Gebaut, baue_ngramm};
pub use modell::{Ngramm, Referenz, k2_auffaellig, ngramm_schwelle};
pub use normalisierung::normalisiere_zeichen;

pub const NGRAMM_ORDNUNGEN: [usize; 3] = [3, 4, 5];
pub const NGRAMM_MAX_ZEICHEN: usize = 1500;
pub const NGRAMM_MIN_ZEICHEN: usize = 200;
pub const NGRAMM_MIN_HAEUFIGKEIT: u64 = 2;
/// Abstand der Auffälligkeitsgrenze vom Mittel in Streuungen.
pub const NGRAMM_SIGMA: f64 = 3.0;
/// Grenze in Bit je Zeichen, solange das Modell keine Referenz trägt.
pub const NGRAMM_STANDARD_BITS: f64 = 4.5;
/// Auffüllzeichen vor dem Text (`\x02`).
pub const START: char = '\u{2}';
