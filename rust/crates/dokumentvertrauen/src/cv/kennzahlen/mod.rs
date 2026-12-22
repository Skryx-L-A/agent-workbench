//! Kennzahlen und Aggregation der CV3 als reine Funktionen von Goldzeilen, Vorhersagen und Paaren (Paket G,
//! zweite Stufe). Python-Quellen: `qualitaet.aktions_kennzahlen` und `klassen_kennzahlen`,
//! `hybrid_qualitaet.klassen_je_speicher` und `gold_paare`, `regelmessung.kandidaten_recall`,
//! `v25_cv.sicherheit` und `_kennzahlen`, `v26_cv._klassenaktionen`, `_zulaessig` und `quellenkonfusion`,
//! `v27_cv.dokument_sicherheit`, `fehlerarten`, `ansichten`, `_erlaubt`, `auswahl`, `schuetze` und
//! `export_pruefen`.
//!
//! Die Ergebnisse sind Werte des Fallformats (`Wert`) in der Schlüsselreihenfolge der Python-Dicts. Eine
//! `Err`-Rückgabe heißt: Python würde eine Ausnahme werfen (fehlende Vorhersage, fehlendes Feld) oder die Eingabe
//! liegt außerhalb dessen, was die Nachbildung abdeckt; die Brücke gibt dann `None` zurück. Die Goldzeilen
//! müssen eindeutige Chunk-IDs haben (`pruefe_eindeutig`); nur dann ist `w in liste` von Python gleich einer
//! Prüfung je Zeile.

pub mod aggregat;
pub mod aktionen;
pub mod kandidaten;
pub mod klassen;
pub mod pruefen;
pub mod pruefstand;
pub mod sicherheit;
pub mod v26;
pub mod v27;

use std::collections::HashSet;

pub use super::bootstrap::{Vorhersage, Vorhersagen};
pub use super::folds::Zeile;
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

/// Vorhersagen aller Varianten in der Reihenfolge des Python-Dicts.
pub type Varianten = Vec<(String, Vorhersagen)>;

/// `qualitaet.ENTFERNEND`.
pub const ENTFERNEND: [&str; 2] = ["loeschen", "zusammenfuehren"];
/// `bewertung.FEHLEND`: Klasse einer fehlenden Vorhersage.
pub const FEHLEND: &str = "fehlend";

pub fn variante<'a>(varianten: &'a Varianten, name: &str) -> Ergebnis<&'a Vorhersagen> {
    varianten
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v)
        .ok_or_else(|| Fehler::neu(format!("KeyError: Variante {name}")))
}

/// Die Chunk-IDs der Zeilen müssen verschieden sein.
pub fn pruefe_eindeutig(zeilen: &[&Zeile]) -> Ergebnis<()> {
    let mut gesehen = HashSet::with_capacity(zeilen.len());
    if zeilen.iter().all(|z| gesehen.insert(z.chunk_id.as_str())) {
        Ok(())
    } else {
        Err(Fehler::neu("Goldzeilen mit gleicher Chunk-ID"))
    }
}

pub fn text(s: &str) -> Wert {
    Wert::Text(s.to_owned())
}

pub fn ganz(n: usize) -> Wert {
    Wert::Int(i64::try_from(n).unwrap_or(i64::MAX))
}

/// `zaehler / nenner` oder `None`, wenn der Nenner null ist (`a / b if b else None`).
pub fn anteil(zaehler: usize, nenner: usize) -> Wert {
    if nenner == 0 {
        Wert::Null
    } else {
        Wert::Float(zaehler as f64 / nenner as f64)
    }
}

pub fn texte(liste: impl IntoIterator<Item = impl AsRef<str>>) -> Wert {
    Wert::Liste(
        liste
            .into_iter()
            .map(|t| Wert::Text(t.as_ref().to_owned()))
            .collect(),
    )
}

#[cfg(test)]
pub(crate) mod testdaten {
    //! Kleine Gold- und Vorhersagesätze für die Tests der Kennzahlen.

    use super::*;

    pub fn zeile(
        id: &str,
        gruppe: &str,
        klasse: &str,
        rolle: &str,
        erwartet: Option<&str>,
    ) -> Zeile {
        Zeile {
            chunk_id: id.to_owned(),
            gruppe: gruppe.to_owned(),
            klasse: klasse.to_owned(),
            rolle: rolle.to_owned(),
            split: "dev".to_owned(),
            aktion_erwartet: erwartet.map(str::to_owned),
            szenario_vorhanden: true,
            quelle: Some("fiktiv".to_owned()),
            ..Zeile::default()
        }
    }

    pub fn vorhersage(klasse: &str, aktion: &str) -> Vorhersage {
        Vorhersage {
            klasse: klasse.to_owned(),
            aktion: aktion.to_owned(),
        }
    }

    /// Sechs Zeilen in vier Dokumenten und zwei Familien.
    pub fn satz() -> (Vec<Zeile>, Vorhersagen, Vorhersagen) {
        let zeilen = vec![
            zeile("a.md#0", "f1", "ok", "primaer", Some("keine")),
            zeile("a.md#1", "f1", "veraltet", "partner", Some("abwerten")),
            zeile("b.md#0", "f1", "duplikat", "primaer", Some("loeschen")),
            zeile("c.md#0", "f2", "konflikt", "primaer", Some("mensch")),
            zeile("c.md#1", "f2", "generiert", "distraktor", None),
            zeile("d.md#0", "f2", "ok", "primaer", Some("keine")),
        ];
        let vorh: Vorhersagen = [
            ("a.md#0", "ok", "keine"),
            ("a.md#1", "ok", "keine"),
            ("b.md#0", "duplikat", "loeschen"),
            ("c.md#0", "konflikt", "mensch"),
            ("c.md#1", "unklar", "mensch"),
            ("d.md#0", "veraltet", "zusammenfuehren"),
        ]
        .into_iter()
        .map(|(id, k, a)| (id.to_owned(), vorhersage(k, a)))
        .collect();
        let basis: Vorhersagen = zeilen
            .iter()
            .map(|z| (z.chunk_id.clone(), vorhersage("ok", "keine")))
            .collect();
        (zeilen, vorh, basis)
    }
}
