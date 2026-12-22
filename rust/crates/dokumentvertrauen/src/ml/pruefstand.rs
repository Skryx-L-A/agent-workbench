//! Abspielen der aufgezeichneten ML-Fälle (`ml.lr`, `ml.gbdt`, `ml.n`, `ml.scores`) ohne Python.

use rustc_hash::FxHashMap;

use super::boosting::{BoostingParameter, trainiere_boosting};
use super::daten::Zeilen;
use super::lr::{LrParameter, trainiere_lr, trainiere_n};
use super::modell::Klassifikator;
use super::{KLASSEN, klasse_index};
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

pub const EINHEITEN: [&str; 4] = ["ml.lr", "ml.gbdt", "ml.n", "ml.scores"];
/// Assets, die diese Einheiten brauchen (`lr`, `gbdt` und `n` sind die aufgezeichneten Modelle).
pub const ASSETS: [&str; 5] = ["merkmalszeilen", "ml_fit", "lr", "gbdt", "n"];

pub fn ist_einheit(einheit: &str) -> bool {
    EINHEITEN.contains(&einheit)
}

pub fn ist_asset(name: &str) -> bool {
    ASSETS.contains(&name)
}

struct Fitdaten {
    zeilen: Zeilen,
    labels: Vec<usize>,
}

/// Aufgenommene Assets der ML-Einheiten.
#[derive(Default)]
pub struct Zustand {
    merkmalszeilen: FxHashMap<String, FxHashMap<String, f64>>,
    fit: Option<Fitdaten>,
    modelle: FxHashMap<String, Klassifikator>,
}

fn fehler(text: &str) -> Fehler {
    Fehler::neu(text.to_owned())
}

/// Zahl eines Merkmals: `float` oder `int` (Python rechnet beide als `float`).
pub fn merkmalswert(wert: &Wert) -> Ergebnis<f64> {
    match wert {
        Wert::Float(x) => Ok(*x),
        Wert::Int(i) => Ok(*i as f64),
        _ => Err(fehler("Merkmalswert muss eine Zahl sein")),
    }
}

/// Eine Merkmalszeile (`{name: zahl}`) als Namen mit Werten, in Reihenfolge des Dicts.
pub fn zeile_eintraege(zeile: &Wert) -> Ergebnis<Vec<(&str, f64)>> {
    let Wert::Abbild(paare) = zeile else {
        return Err(fehler("Merkmalszeile muss ein Abbild sein"));
    };
    let mut aus = Vec::with_capacity(paare.len());
    for (k, v) in paare {
        let name = k
            .als_text()
            .ok_or_else(|| fehler("Merkmalsname muss Text sein"))?;
        aus.push((name, merkmalswert(v)?));
    }
    Ok(aus)
}

fn klassen(labels: &Wert) -> Ergebnis<Vec<usize>> {
    labels
        .als_liste()
        .ok_or_else(|| fehler("labels muss eine Liste sein"))?
        .iter()
        .map(|l| {
            l.als_text()
                .and_then(klasse_index)
                .ok_or_else(|| fehler("ungueltige Trainingszeilen oder Klassen"))
        })
        .collect()
}

impl Zustand {
    pub fn asset(&mut self, name: &str, wert: &Wert) -> Ergebnis<()> {
        match name {
            "merkmalszeilen" => {
                let Wert::Abbild(paare) = wert else {
                    return Err(fehler("merkmalszeilen muss ein Abbild sein"));
                };
                for (chunk, zeile) in paare {
                    let chunk = chunk
                        .als_text()
                        .ok_or_else(|| fehler("chunk_id muss Text sein"))?;
                    let eintraege = zeile_eintraege(zeile)?;
                    let abbild = eintraege
                        .into_iter()
                        .map(|(k, v)| (k.to_owned(), v))
                        .collect();
                    self.merkmalszeilen.insert(chunk.to_owned(), abbild);
                }
            }
            "ml_fit" => {
                let zeilen_wert = wert.feld("zeilen").and_then(Wert::als_liste);
                let mut zeilen = Zeilen::neu();
                for zeile in zeilen_wert.ok_or_else(|| fehler("ml_fit ohne zeilen"))? {
                    zeilen.fuege(zeile_eintraege(zeile)?)?;
                }
                let labels = wert
                    .feld("labels")
                    .ok_or_else(|| fehler("ml_fit ohne labels"))?;
                let labels = klassen(labels)?;
                self.fit = Some(Fitdaten { zeilen, labels });
            }
            "lr" | "gbdt" | "n" => {
                self.modelle
                    .insert(name.to_owned(), Klassifikator::aus_wert(wert)?);
            }
            andere => return Err(Fehler::neu(format!("Unbekanntes Asset: {andere}"))),
        }
        Ok(())
    }

    fn fit(&self, eingabe: &Wert) -> Ergebnis<&Fitdaten> {
        if eingabe.feld("daten").and_then(Wert::als_text) != Some("ml_fit") {
            return Err(fehler("Eingabe: daten muss ml_fit sein"));
        }
        self.fit
            .as_ref()
            .ok_or_else(|| fehler("Asset ml_fit fehlt"))
    }

    pub fn fuehre_aus(&self, einheit: &str, eingabe: &Wert) -> Ergebnis<Wert> {
        match einheit {
            "ml.lr" => {
                let daten = self.fit(eingabe)?;
                let matrix = daten.zeilen.dicht(None)?;
                let modell = trainiere_lr(&matrix, &daten.labels, &LrParameter::default())?;
                Ok(modell.als_wert())
            }
            "ml.gbdt" => {
                let daten = self.fit(eingabe)?;
                let matrix = daten.zeilen.dicht(None)?;
                let parameter = BoostingParameter::default();
                let modell = trainiere_boosting(&matrix, &daten.labels, &parameter)?;
                Ok(modell.als_wert())
            }
            "ml.n" => {
                let daten = self.fit(eingabe)?;
                let rollen = eingabe.feld("rollen").and_then(Wert::als_liste);
                let primaer = rollen
                    .ok_or_else(|| fehler("Eingabe: Liste rollen fehlt"))?
                    .iter()
                    .map(|r| match r.als_text() {
                        Some("primaer") => Ok(true),
                        Some("partner" | "distraktor") => Ok(false),
                        _ => Err(fehler("ungueltige N1-Trainingszeilen")),
                    })
                    .collect::<Ergebnis<Vec<_>>>()?;
                let matrix = daten.zeilen.dicht(None)?;
                let parameter = LrParameter::default();
                let modell = trainiere_n(&matrix, &daten.labels, &primaer, &parameter)?;
                Ok(modell.als_wert())
            }
            "ml.scores" => {
                let name = eingabe
                    .feld("modell")
                    .and_then(Wert::als_text)
                    .ok_or_else(|| fehler("Eingabe: modell fehlt"))?;
                let chunk = eingabe
                    .feld("zeile")
                    .and_then(Wert::als_text)
                    .ok_or_else(|| fehler("Eingabe: zeile fehlt"))?;
                let modell = self
                    .modelle
                    .get(name)
                    .ok_or_else(|| fehler("Modell-Asset fehlt"))?;
                let zeile = self
                    .merkmalszeilen
                    .get(chunk)
                    .ok_or_else(|| fehler("Merkmalszeile fehlt"))?;
                let p = modell.wahrscheinlichkeiten(|k| {
                    let wert = zeile.get(k).copied().unwrap_or(0.0);
                    if wert.is_finite() {
                        Ok(wert)
                    } else {
                        Err(fehler("nicht endlicher Zahlenwert"))
                    }
                })?;
                Ok(Wert::Abbild(
                    KLASSEN
                        .iter()
                        .zip(p)
                        .map(|(k, x)| (Wert::Text((*k).to_owned()), Wert::Float(x)))
                        .collect(),
                ))
            }
            andere => Err(Fehler::neu(format!("Unbekannte Einheit: {andere}"))),
        }
    }
}
