//! Verfahren und Guards (Paket F, zweite Stufe): Routing, V27/V28-Entscheidung, Duplikatbeleg,
//! abschließende Aktionsguards und das H3b-Tor.
//!
//! Die Entscheidungen sind kleine Dicts. Der Kern liest davon nur `aktion`, `klasse` und `bezug`
//! und liefert eine geordnete Änderungsliste. Wer sie auf eine Kopie des Regelurteils anwendet,
//! erhält dasselbe Dict wie Python, einschließlich der Schlüsselreihenfolge.

pub mod belege;
pub mod entscheidung;
pub mod pruefstand;
pub mod v27;
pub mod v28;
