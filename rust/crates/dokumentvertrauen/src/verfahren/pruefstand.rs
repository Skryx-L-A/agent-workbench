//! Einheiten `verfahren.*` für den nativen Prüfstand.
//!
//! Wo Python eine Ausnahme wirft (oder der Kern ablehnt), steht in der Ausgabe `{"ausnahme": true}`.

use super::belege::belege;
use super::entscheidung::{
    Aenderungen, Ansicht, Wahrscheinlichkeiten, wahrscheinlichkeiten_aus_wert, wende_an,
};
use super::v27::{self, Duplikatbeleg};
use super::v28;
use crate::pruefstand::Vorrat;
use crate::regeln::dokument::Dokument;
use crate::regeln::schalter::Schalter;
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

pub const EINHEITEN: [&str; 5] = [
    "verfahren.v27",
    "verfahren.v28",
    "verfahren.guards",
    "verfahren.h3b_tor",
    "verfahren.belege",
];

pub fn ist_einheit(einheit: &str) -> bool {
    EINHEITEN.contains(&einheit)
}

/// `verfahren.belege` liest die Dokumente des Assets `dokumente`.
pub fn braucht_asset(name: &str, gewaehlt: &impl Fn(&str) -> bool) -> bool {
    name == "dokumente" && gewaehlt("verfahren.belege")
}

fn feld<'a>(eingabe: &'a Wert, name: &str) -> Ergebnis<&'a Wert> {
    eingabe
        .feld(name)
        .ok_or_else(|| Fehler::neu(format!("Eingabe: {name} fehlt")))
}

fn wahrheitswert(eingabe: &Wert, name: &str) -> Ergebnis<bool> {
    match feld(eingabe, name)? {
        Wert::Bool(b) => Ok(*b),
        _ => Err(Fehler::neu(format!(
            "Eingabe: Wahrheitswert {name} erwartet"
        ))),
    }
}

fn ausnahme() -> Wert {
    Wert::abbild([("ausnahme", Wert::Bool(true))])
}

/// Ein Kernfehler entspricht einer Python-Ausnahme.
fn gekapselt(ergebnis: Ergebnis<Wert>) -> Wert {
    ergebnis.unwrap_or_else(|_| ausnahme())
}

fn scores(wert: &Wert) -> Ergebnis<Option<Wahrscheinlichkeiten>> {
    match wert {
        Wert::Null => Ok(None),
        w => wahrscheinlichkeiten_aus_wert(w).map(Some),
    }
}

fn beleg(wert: &Wert) -> Ergebnis<Option<Duplikatbeleg>> {
    match wert {
        Wert::Null => Ok(None),
        d => Duplikatbeleg::aus_wert(d).map(Some),
    }
}

/// Entscheidung auf einer Kopie des Regelurteils.
fn urteil(regel: &Wert, aenderungen: &Ergebnis<Aenderungen>) -> Ergebnis<Wert> {
    match aenderungen {
        Ok(a) => wende_an(regel, a),
        Err(f) => Err(f.clone()),
    }
}

fn entscheidung(einheit: &str, e: &Wert) -> Ergebnis<Wert> {
    let (basis, regel) = (feld(e, "basis")?, feld(e, "regel")?);
    let (w, duplikat) = (feld(e, "scores")?, feld(e, "duplikat")?);
    let ist_v27 = einheit == "verfahren.v27";
    let schalter = wahrheitswert(e, if ist_v27 { "hybrid" } else { "neu_geroutet" })?;
    let kern = || -> Ergebnis<Wert> {
        let (b, r) = (Ansicht::aus_wert(basis)?, Ansicht::aus_wert(regel)?);
        let (w, d) = (scores(w)?, beleg(duplikat)?);
        let a = if ist_v27 {
            v27::entscheide(&b, &r, w.as_ref(), d.as_ref(), schalter)
        } else {
            v28::entscheide(&b, &r, w.as_ref(), d.as_ref(), schalter)
        };
        urteil(regel, &a)
    };
    Ok(gekapselt(kern()))
}

fn guards(e: &Wert) -> Ergebnis<Wert> {
    let (basis, regel, duplikat) = (feld(e, "basis")?, feld(e, "urteil")?, feld(e, "duplikat")?);
    let kern = || -> Ergebnis<Wert> {
        let (b, r) = (Ansicht::aus_wert(basis)?, Ansicht::aus_wert(regel)?);
        let d = beleg(duplikat)?;
        urteil(regel, &v27::guards(&b, &r, d.as_ref()))
    };
    Ok(gekapselt(kern()))
}

fn h3b_tor(e: &Wert) -> Ergebnis<Wert> {
    let (basis, regel) = (feld(e, "basis")?, feld(e, "regel")?);
    let (w, duplikat, merkmale) = (
        feld(e, "scores")?,
        feld(e, "duplikat")?,
        feld(e, "merkmale")?,
    );
    let kern = || -> Ergebnis<Wert> {
        let (b, r) = (Ansicht::aus_wert(basis)?, Ansicht::aus_wert(regel)?);
        let neu = v28::neu_geroutet(&r, merkmale)?;
        // Wie `v28_cv.vorhersagen`: Scores gibt es nur für geroutete Zeilen.
        let w = if v27::route(&r)? || neu {
            scores(w)?
        } else {
            None
        };
        let d = beleg(duplikat)?;
        let a = v28::entscheide(&b, &r, w.as_ref(), d.as_ref(), neu);
        Ok(Wert::abbild([
            ("neu_geroutet", Wert::Bool(neu)),
            ("urteil", urteil(regel, &a)?),
        ]))
    };
    Ok(gekapselt(kern()))
}

fn belege_einheit(e: &Wert, vorrat: &Vorrat) -> Ergebnis<Wert> {
    let name = feld(e, "docs")?
        .als_text()
        .ok_or_else(|| Fehler::neu("Eingabe: docs ist Text"))?;
    let alle = vorrat.dokumente(name)?;
    let auswahl = match feld(e, "auswahl")? {
        Wert::Null => None,
        liste => Some(
            liste
                .als_liste()
                .ok_or_else(|| Fehler::neu("Eingabe: auswahl ist eine Liste"))?
                .iter()
                .map(|d| {
                    d.als_text()
                        .ok_or_else(|| Fehler::neu("Eingabe: auswahl enthält Text"))
                })
                .collect::<Ergebnis<Vec<_>>>()?,
        ),
    };
    let profil = feld(e, "profil")?
        .als_liste()
        .ok_or_else(|| Fehler::neu("Eingabe: profil ist eine Liste"))?
        .iter()
        .map(|p| {
            p.als_text()
                .ok_or_else(|| Fehler::neu("Eingabe: profil enthält Text"))
        })
        .collect::<Ergebnis<Vec<_>>>()?;
    let docs: Vec<Dokument> = alle
        .iter()
        .filter(|d| {
            auswahl
                .as_ref()
                .is_none_or(|a| a.contains(&d.datei.as_str()))
        })
        .cloned()
        .collect();
    let kern = || -> Ergebnis<Wert> {
        let eintraege = belege(&docs, &Schalter::neu(profil.iter().copied())?)?;
        Ok(Wert::Abbild(
            eintraege
                .into_iter()
                .map(|b| {
                    let inhalt = Wert::abbild([
                        ("partner", Wert::Text(b.partner)),
                        ("konfidenz", b.konfidenz),
                    ]);
                    (Wert::Text(b.chunk_id), inhalt)
                })
                .collect(),
        ))
    };
    Ok(gekapselt(kern()))
}

/// Führt eine Einheit dieses Pakets aus.
pub fn fuehre_aus(einheit: &str, eingabe: &Wert, vorrat: &Vorrat) -> Ergebnis<Wert> {
    match einheit {
        "verfahren.v27" | "verfahren.v28" => entscheidung(einheit, eingabe),
        "verfahren.guards" => guards(eingabe),
        "verfahren.h3b_tor" => h3b_tor(eingabe),
        "verfahren.belege" => belege_einheit(eingabe, vorrat),
        andere => Err(Fehler::neu(format!("Unbekannte Einheit: {andere}"))),
    }
}
