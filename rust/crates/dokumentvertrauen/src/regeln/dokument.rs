//! Dokumente und Chunks aus dem Wertemodell (`zerlegen.Dokument` mit Sidecar).

use std::cmp::Ordering;

use super::datum::{Datum, parse_datum};
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

#[derive(Debug, Clone, PartialEq)]
pub struct Chunk {
    pub chunk_id: String,
    pub datei: String,
    pub index: i64,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct Dokument {
    pub datei: String,
    pub chunks: Vec<Chunk>,
    /// `sidecar["herkunft"] or {}` und `sidecar["konvertierung"] or {}`.
    pub herkunft: Wert,
    pub konvertierung: Wert,
}

/// Wahrheitswert wie in Python (`bool(x)`).
pub fn wahr(wert: &Wert) -> bool {
    match wert {
        Wert::Null => false,
        Wert::Bool(b) => *b,
        Wert::Int(i) => *i != 0,
        Wert::Float(x) => *x != 0.0,
        Wert::Text(t) => !t.is_empty(),
        Wert::Bytes(b) => !b.is_empty(),
        Wert::Liste(l) | Wert::Tupel(l) | Wert::Menge(l) => !l.is_empty(),
        Wert::Abbild(p) => !p.is_empty(),
    }
}

/// `parse_datum(wert)` für einen beliebigen Wert.
pub fn datum_aus_wert(wert: Option<&Wert>) -> Option<Datum> {
    match wert {
        Some(Wert::Text(t)) => parse_datum(t),
        _ => None,
    }
}

fn leer_oder(wert: Option<&Wert>) -> Wert {
    match wert {
        Some(w) if wahr(w) => w.clone(),
        _ => Wert::Abbild(Vec::new()),
    }
}

fn text(wert: &Wert, name: &str) -> Ergebnis<String> {
    wert.feld(name)
        .and_then(Wert::als_text)
        .map(str::to_owned)
        .ok_or_else(|| Fehler::neu(format!("Dokument: Text {name} fehlt")))
}

impl Dokument {
    pub fn aus_wert(wert: &Wert) -> Ergebnis<Dokument> {
        let datei = text(wert, "datei")?;
        let mut chunks = Vec::new();
        for c in wert
            .feld("chunks")
            .and_then(Wert::als_liste)
            .ok_or_else(|| Fehler::neu("Dokument: chunks fehlen"))?
        {
            chunks.push(Chunk {
                chunk_id: text(c, "chunk_id")?,
                datei: text(c, "datei")?,
                index: c
                    .feld("index")
                    .and_then(Wert::als_int)
                    .ok_or_else(|| Fehler::neu("Dokument: index fehlt"))?,
                text: text(c, "text")?,
            });
        }
        let sidecar = wert.feld("sidecar");
        let aus_sidecar = |name: &str| leer_oder(sidecar.and_then(|s| s.feld(name)));
        Ok(Dokument {
            datei,
            chunks,
            herkunft: aus_sidecar("herkunft"),
            konvertierung: aus_sidecar("konvertierung"),
        })
    }

    pub fn h(&self, name: &str) -> Option<&Wert> {
        self.herkunft.feld(name)
    }

    pub fn k(&self, name: &str) -> Option<&Wert> {
        self.konvertierung.feld(name)
    }

    fn generiert(&self) -> Wert {
        leer_oder(self.h("generiert"))
    }

    pub fn ist_generiert(&self) -> bool {
        self.generiert().feld("ist_generiert").is_some_and(wahr)
    }

    /// Bevorzugt bei generierten Texten das fachliche Datum, sonst Änderungsdatum, Erstelldatum und Quell-mtime.
    pub fn datum_von(&self) -> Option<Datum> {
        let erzeugt = self.generiert();
        if erzeugt.feld("ist_generiert").is_some_and(wahr)
            && erzeugt.feld("fachliches_datum").is_some_and(wahr)
        {
            return datum_aus_wert(erzeugt.feld("fachliches_datum"));
        }
        [
            self.h("geaendert_am"),
            self.h("erstellt_am"),
            self.k("quelle_mtime"),
        ]
        .into_iter()
        .find_map(datum_aus_wert)
    }

    /// Datum für den Paarvergleich der Regelurteile: `geaendert_am or erstellt_am`.
    pub fn datum_urteil(&self) -> Option<Datum> {
        let wert = match self.h("geaendert_am") {
            Some(w) if wahr(w) => Some(w),
            _ => self.h("erstellt_am"),
        };
        datum_aus_wert(wert)
    }

    /// Sortiert ältere Fassungen zuerst nach Datum, bei Gleichstand nach Revision.
    pub fn alter_schluessel(&self) -> AlterSchluessel {
        let zeit = self
            .datum_von()
            .map_or(f64::NEG_INFINITY, |d| d.zeitstempel());
        let revision = match self.h("revision_nr") {
            Some(Wert::Int(i)) => *i,
            Some(Wert::Bool(b)) => i64::from(*b),
            _ => -1,
        };
        AlterSchluessel { zeit, revision }
    }
}

/// `(timestamp, revision)` als Tupel-Schlüssel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AlterSchluessel {
    pub zeit: f64,
    pub revision: i64,
}

impl PartialOrd for AlterSchluessel {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(
            self.zeit
                .partial_cmp(&other.zeit)?
                .then(self.revision.cmp(&other.revision)),
        )
    }
}
