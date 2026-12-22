//! Datenverträge des Produkts ohne Regeln und Modelle.
//!
//! Der Sidecar (`<datei>.md.json`, Schema `wb-sidecar/1`) ist das ältere Format und keine Bewertungsdatei: Die
//! Bewertungsdatei neben einem Dokument heißt `<name>.bewertung.json` und trägt die Kennung `wb-bewertung/1`. Sie
//! liest und schreibt das Modul `bewertungsdatei`; seinen Leser stellt allein das Crate `wissensquellen`, und ein
//! Sidecar ersetzt die Bewertungsdatei nie.

use formate::kette::sha256_hex;

use crate::python::text::ist_leerraum;
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

pub mod aufbereitung;
pub mod bewertungsdatei;
pub mod daten;
pub mod frontmatter;
pub mod projektion;
pub mod pruefstand;
pub mod sidecar;
pub mod sidecar_schema;

fn sha(bytes: &[u8]) -> String {
    sha256_hex(bytes)
}

fn trim(text: &str) -> &str {
    text.trim_matches(ist_leerraum)
}

fn text(t: impl Into<String>) -> Wert {
    Wert::Text(t.into())
}

fn liste(werte: impl IntoIterator<Item = Wert>) -> Wert {
    Wert::Liste(werte.into_iter().collect())
}

fn feld<'a>(wert: &'a Wert, name: &str) -> Ergebnis<&'a Wert> {
    wert.feld(name)
        .ok_or_else(|| Fehler::neu(format!("Feld {name} fehlt")))
}

fn str_feld<'a>(wert: &'a Wert, name: &str) -> Ergebnis<&'a str> {
    feld(wert, name)?
        .als_text()
        .ok_or_else(|| Fehler::neu(format!("Text {name} erwartet")))
}

fn int_feld(wert: &Wert, name: &str) -> Ergebnis<i64> {
    feld(wert, name)?
        .als_int()
        .ok_or_else(|| Fehler::neu(format!("Ganzzahl {name} erwartet")))
}

fn array(wert: &Wert) -> Ergebnis<&[Wert]> {
    wert.als_liste()
        .ok_or_else(|| Fehler::neu("Liste erwartet"))
}

fn paare(wert: &Wert) -> Ergebnis<&[(Wert, Wert)]> {
    match wert {
        Wert::Abbild(p) => Ok(p),
        _ => Err(Fehler::neu("Objekt erwartet")),
    }
}

fn setze(paare: &mut Vec<(Wert, Wert)>, k: Wert, v: Wert) {
    if let Some((_, alt)) = paare.iter_mut().find(|(name, _)| name == &k) {
        *alt = v;
    } else {
        paare.push((k, v));
    }
}
