//! Einheiten `regeln.regex`, `regeln.text` und `regeln.lauf` für den nativen Prüfstand.

use std::collections::BTreeMap;

use super::aussagen;
use super::lauf::regellauf;
use super::regelwerk::Modelle;
use super::schalter::Schalter;
use super::textbefund;
use crate::pruefstand::Vorrat;
use crate::text::regex::zeichen;
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

/// Einheiten dieses Pakets.
pub const EINHEITEN: [&str; 3] = ["regeln.regex", "regeln.text", "regeln.lauf"];

pub fn ist_einheit(einheit: &str) -> bool {
    EINHEITEN.contains(&einheit)
}

/// Welche Assets die gewählten Einheiten brauchen (`gewaehlt` fragt nach der Einheit).
/// Die Modelle für K1 und K2 liegen im gemeinsamen Asset `k1_k2`.
pub fn braucht_asset(name: &str, gewaehlt: &impl Fn(&str) -> bool) -> bool {
    matches!(name, "dokumente" | "zuordnung") && gewaehlt("regeln.lauf")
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

pub fn regex_einheit(text: &str) -> Ergebnis<Wert> {
    let z = zeichen(text);
    let werte = aussagen::werte(&z)?
        .into_iter()
        .map(|(einheit, zahlen)| (Wert::Text(einheit.to_owned()), menge(zahlen)))
        .collect();
    Ok(Wert::abbild([
        ("werte", Wert::Abbild(werte)),
        ("zahlen", menge(aussagen::zahlen_ohne_einheit(&z))),
        ("maskiert", Wert::Text(aussagen::maskiert(text))),
        ("daten", menge(aussagen::daten(&z))),
        ("geltung", menge(aussagen::geltung(&z))),
        (
            "saetze",
            Wert::Liste(
                aussagen::saetze_teilen(&z)
                    .into_iter()
                    .map(Wert::Text)
                    .collect(),
            ),
        ),
    ]))
}

pub fn text_einheit(text: &str) -> Wert {
    let gruende = textbefund::textbefund(text, &textbefund::Schwellen::default());
    Wert::Liste(
        gruende
            .into_iter()
            .map(|g| Wert::Text(g.to_owned()))
            .collect(),
    )
}

fn lauf(eingabe: &Wert, vorrat: &Vorrat, modelle: &Modelle) -> Ergebnis<Wert> {
    let profil: Vec<&str> = eingabe
        .feld("profil")
        .and_then(Wert::als_liste)
        .ok_or_else(|| Fehler::neu("Eingabe: profil fehlt"))?
        .iter()
        .map(|p| {
            p.als_text()
                .ok_or_else(|| Fehler::neu("profil: Text erwartet"))
        })
        .collect::<Ergebnis<_>>()?;
    let schalter = Schalter::neu(profil)?;
    let Wert::Abbild(paare) = vorrat.wert("zuordnung")? else {
        return Err(Fehler::neu("Asset zuordnung: Abbild erwartet"));
    };
    let mut zuordnung = BTreeMap::new();
    for (k, v) in paare {
        let name = k
            .als_text()
            .ok_or_else(|| Fehler::neu("zuordnung: Text erwartet"))?;
        zuordnung.insert(name.to_owned(), v.clone());
    }
    let dokumente = vorrat.dokumente(eingabe_text(eingabe, "docs")?)?;
    Ok(regellauf(dokumente, &zuordnung, &schalter, modelle)?.als_wert())
}

/// Führt eine Einheit dieses Pakets aus; `regeln.lauf` braucht die Modelle von K1 und K2.
pub fn fuehre_aus(
    einheit: &str,
    eingabe: &Wert,
    vorrat: &Vorrat,
    modelle: &Modelle,
) -> Ergebnis<Wert> {
    match einheit {
        "regeln.regex" => regex_einheit(eingabe_text(eingabe, "text")?),
        "regeln.text" => Ok(text_einheit(eingabe_text(eingabe, "text")?)),
        "regeln.lauf" => lauf(eingabe, vorrat, modelle),
        andere => Err(Fehler::neu(format!("Unbekannte Einheit: {andere}"))),
    }
}
