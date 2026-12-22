//! Einheiten `paare.jaccard`, `paare.kandidaten` und `kandidaten.v25` für den nativen Prüfstand.

use super::kandidaten::{Bestand, Paar, kandidaten};
use super::schindeln::shingles_und_jaccard;
use super::v25::{BUDGET_FAKTOR, PRO_CHUNK, kandidaten_v25};
use crate::pruefstand::Vorrat;
use crate::regeln::schalter::Schalter;
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

/// Einheiten dieses Pakets.
pub const EINHEITEN: [&str; 3] = ["paare.jaccard", "paare.kandidaten", "kandidaten.v25"];

pub fn ist_einheit(einheit: &str) -> bool {
    EINHEITEN.contains(&einheit)
}

/// Welche Assets die gewählten Einheiten brauchen (`gewaehlt` fragt nach der Einheit).
pub fn braucht_asset(name: &str, gewaehlt: &impl Fn(&str) -> bool) -> bool {
    match name {
        "dokumente" => gewaehlt("paare.kandidaten") || gewaehlt("kandidaten.v25"),
        "basispaare" => gewaehlt("kandidaten.v25"),
        _ => false,
    }
}

fn eingabe_text<'a>(eingabe: &'a Wert, name: &str) -> Ergebnis<&'a str> {
    eingabe
        .feld(name)
        .and_then(Wert::als_text)
        .ok_or_else(|| Fehler::neu(format!("Eingabe: Text {name} fehlt")))
}

fn menge(texte: impl IntoIterator<Item = String>) -> Wert {
    Wert::Menge(texte.into_iter().map(Wert::Text).collect())
}

fn jaccard_einheit(eingabe: &Wert) -> Ergebnis<Wert> {
    let (a, b) = (eingabe_text(eingabe, "a")?, eingabe_text(eingabe, "b")?);
    let (sa, sb, j) = shingles_und_jaccard(a, b);
    Ok(Wert::abbild([
        ("a", menge(sa)),
        ("b", menge(sb)),
        ("jaccard", Wert::Float(j)),
    ]))
}

fn liste(paare: Vec<Paar>) -> Wert {
    Wert::Liste(paare.iter().map(Paar::als_wert).collect())
}

fn docs_name(eingabe: &Wert) -> Ergebnis<&str> {
    eingabe_text(eingabe, "docs")
}

fn kandidaten_einheit(eingabe: &Wert, vorrat: &Vorrat) -> Ergebnis<Wert> {
    let profil = eingabe
        .feld("profil")
        .and_then(Wert::als_liste)
        .ok_or_else(|| Fehler::neu("Eingabe: profil fehlt"))?
        .iter()
        .map(|p| {
            p.als_text()
                .ok_or_else(|| Fehler::neu("profil: Text erwartet"))
        })
        .collect::<Ergebnis<Vec<_>>>()?;
    let schalter = Schalter::neu(profil)?;
    let (bestand, _) = Bestand::neu(vorrat.dokumente(docs_name(eingabe)?)?)?;
    Ok(liste(kandidaten(&bestand, &schalter, None)?))
}

fn v25_einheit(eingabe: &Wert, vorrat: &Vorrat) -> Ergebnis<Wert> {
    let basis = vorrat
        .wert(eingabe_text(eingabe, "basis")?)?
        .als_liste()
        .ok_or_else(|| Fehler::neu("Asset basispaare: Liste erwartet"))?
        .iter()
        .map(Paar::aus_wert)
        .collect::<Ergebnis<Vec<_>>>()?;
    let (bestand, _) = Bestand::sortiert(vorrat.dokumente(docs_name(eingabe)?)?)?;
    Ok(liste(kandidaten_v25(
        &bestand,
        basis,
        PRO_CHUNK,
        BUDGET_FAKTOR,
    )?))
}

/// Führt eine Einheit dieses Pakets aus.
pub fn fuehre_aus(einheit: &str, eingabe: &Wert, vorrat: &Vorrat) -> Ergebnis<Wert> {
    match einheit {
        "paare.jaccard" => jaccard_einheit(eingabe),
        "paare.kandidaten" => kandidaten_einheit(eingabe, vorrat),
        "kandidaten.v25" => v25_einheit(eingabe, vorrat),
        andere => Err(Fehler::neu(format!("Unbekannte Einheit: {andere}"))),
    }
}
