//! Messung der Thread-Skalierung unabhängiger Fits auf den aufgezeichneten Trainingsdaten.
//!
//! Jeder Fit trainiert auf allen Zeilen außer einer Gruppenfalte (wie ein Cross-Validation-Lauf). Der
//! serielle Lauf ist die Referenz: jeder parallele Lauf muss jedes Modell, einschließlich der Prüfsumme,
//! bitgleich liefern.

use std::io::BufRead;
use std::sync::Arc;
use std::time::Instant;

use rustc_hash::FxHashMap;

use super::boosting::BoostingParameter;
use super::daten::Zeilen;
use super::klasse_index;
use super::lr::LrParameter;
use super::parallel::{Fit, Verfahren, trainiere_parallel, trainiere_seriell};
use super::pruefstand::zeile_eintraege;
use crate::vertrag::fall::{Leser, Zeile};
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Umfang {
    /// Die 192 Zeilen des aufgezeichneten Fits (`ml_fit`).
    Klein,
    /// Alle Zeilen der Wahrheit (rund 6000), wie ein CV-Fold.
    Gross,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Art {
    Lr,
    Gbdt,
    N,
    Gemischt,
}

/// Zeilen, Klassen, Rollen und Gruppen, aus denen die Fits Teilmengen bilden.
pub struct Grundlage {
    zeilen: Arc<Zeilen>,
    labels: Vec<usize>,
    primaer: Vec<bool>,
    gruppen: Vec<usize>,
}

fn fehler(text: &str) -> Fehler {
    Fehler::neu(text.to_owned())
}

fn text<'a>(abbild: &'a Wert, name: &str) -> Ergebnis<&'a str> {
    abbild
        .feld(name)
        .and_then(Wert::als_text)
        .ok_or_else(|| fehler("Feld fehlt in der Aufnahme"))
}

fn liste<'a>(abbild: &'a Wert, name: &str) -> Ergebnis<&'a [Wert]> {
    abbild
        .feld(name)
        .and_then(Wert::als_liste)
        .ok_or_else(|| fehler("Liste fehlt in der Aufnahme"))
}

fn klasse(name: &str) -> Ergebnis<usize> {
    klasse_index(name).ok_or_else(|| fehler("ungueltige Klasse"))
}

/// Liest die Trainingsdaten aus der Falldatei (liest bis zum letzten benötigten Asset).
pub fn lade(quelle: impl BufRead, umfang: Umfang) -> Ergebnis<Grundlage> {
    let (assets, faelle): (&[&str], &str) = match umfang {
        Umfang::Klein => (&["ml_fit"], "ml.n"),
        Umfang::Gross => (&["merkmalszeilen", "wahrheit"], ""),
    };
    let mut leser = Leser::neu(quelle)?;
    let mut gefunden: Vec<(String, Wert)> = Vec::new();
    let mut rollen: Option<Wert> = None;
    while let Some(zeile) = leser.weiter(|n| assets.contains(&n), |e| e == faelle)? {
        match zeile {
            Zeile::Asset { name, wert } => gefunden.push((name, wert)),
            Zeile::Fall(fall) => rollen = fall.eingabe.feld("rollen").cloned(),
        }
        let alle_assets = assets.iter().all(|a| gefunden.iter().any(|(n, _)| n == a));
        if alle_assets && (faelle.is_empty() || rollen.is_some()) {
            break;
        }
    }
    let hole = |name: &str| {
        gefunden
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, w)| w)
            .ok_or_else(|| fehler("Asset fehlt in der Aufnahme"))
    };
    let mut zeilen = Zeilen::neu();
    let (mut labels, mut primaer, mut gruppen) = (Vec::new(), Vec::new(), Vec::new());
    match umfang {
        Umfang::Klein => {
            let fit = hole("ml_fit")?;
            for (i, zeile) in liste(fit, "zeilen")?.iter().enumerate() {
                zeilen.fuege(zeile_eintraege(zeile)?)?;
                gruppen.push(i);
            }
            for k in liste(fit, "labels")? {
                labels.push(klasse(k.als_text().unwrap_or_default())?);
            }
            let rollen = rollen.ok_or_else(|| fehler("Fall ml.n fehlt in der Aufnahme"))?;
            for r in rollen
                .als_liste()
                .ok_or_else(|| fehler("rollen muss eine Liste sein"))?
            {
                primaer.push(r.als_text() == Some("primaer"));
            }
        }
        Umfang::Gross => {
            let Wert::Abbild(merkmale) = hole("merkmalszeilen")? else {
                return Err(fehler("merkmalszeilen muss ein Abbild sein"));
            };
            let merkmale: FxHashMap<&str, &Wert> = merkmale
                .iter()
                .filter_map(|(k, z)| Some((k.als_text()?, z)))
                .collect();
            let wahrheit = hole("wahrheit")?
                .als_liste()
                .ok_or_else(|| fehler("wahrheit muss eine Liste sein"))?;
            let mut namen: Vec<&str> = wahrheit
                .iter()
                .map(|w| text(w, "gruppe"))
                .collect::<Ergebnis<_>>()?;
            namen.sort_unstable();
            namen.dedup();
            for w in wahrheit {
                let zeile = merkmale
                    .get(text(w, "chunk_id")?)
                    .ok_or_else(|| fehler("Merkmalszeile fehlt"))?;
                zeilen.fuege(zeile_eintraege(zeile)?)?;
                labels.push(klasse(text(w, "klasse")?)?);
                primaer.push(text(w, "rolle")? == "primaer");
                let gruppe = namen.binary_search(&text(w, "gruppe")?);
                gruppen.push(gruppe.map_err(|_| fehler("Gruppe fehlt"))?);
            }
        }
    }
    if labels.len() != zeilen.anzahl() || primaer.len() != labels.len() {
        return Err(fehler("Zeilen, Klassen und Rollen passen nicht zusammen"));
    }
    Ok(Grundlage {
        zeilen: Arc::new(zeilen),
        labels,
        primaer,
        gruppen,
    })
}

impl Grundlage {
    pub fn anzahl_zeilen(&self) -> usize {
        self.labels.len()
    }

    /// `anzahl` Fits; Fit `i` lässt die Gruppen der Falte `i % folds` weg.
    pub fn fits(&self, art: Art, anzahl: usize, folds: usize) -> Vec<Fit> {
        let folds = folds.max(2);
        (0..anzahl)
            .map(|i| {
                let auswahl: Vec<usize> = (0..self.labels.len())
                    .filter(|&z| self.gruppen[z] % folds != i % folds)
                    .collect();
                let labels = auswahl.iter().map(|&z| self.labels[z]).collect();
                let primaer = auswahl.iter().map(|&z| self.primaer[z]).collect();
                let art = match art {
                    Art::Gemischt => [Art::Lr, Art::Gbdt, Art::N][i % 3],
                    andere => andere,
                };
                let verfahren = match art {
                    Art::Gbdt => Verfahren::Boosting(BoostingParameter::default()),
                    Art::N => Verfahren::N {
                        parameter: LrParameter::default(),
                        primaer,
                    },
                    _ => Verfahren::Lr(LrParameter::default()),
                };
                Fit {
                    zeilen: Arc::clone(&self.zeilen),
                    auswahl: Some(auswahl),
                    labels,
                    verfahren,
                }
            })
            .collect()
    }
}

#[derive(Debug, Clone)]
pub struct Lauf {
    /// 0 steht für den seriellen Lauf auf dem aufrufenden Thread.
    pub threads: usize,
    pub sekunden: f64,
    pub bitgleich: bool,
}

/// Misst den seriellen Lauf und je Threadzahl einen parallelen Lauf (schnellster von `wiederholungen`).
pub fn messe(
    fits: &[Fit],
    threads: &[usize],
    wiederholungen: usize,
    mut meldung: impl FnMut(&str),
) -> Ergebnis<Vec<Lauf>> {
    let mut laeufe = Vec::new();
    let mut referenz = None;
    let mut beste = f64::INFINITY;
    for _ in 0..wiederholungen.max(1) {
        let start = Instant::now();
        let ergebnis = trainiere_seriell(fits);
        beste = beste.min(start.elapsed().as_secs_f64());
        referenz.get_or_insert(ergebnis);
    }
    let referenz = referenz.ok_or_else(|| fehler("kein Lauf"))?;
    if let Some(Err(f)) = referenz.iter().find(|r| r.is_err()) {
        return Err(Fehler::neu(format!("Fit scheitert: {f}")));
    }
    meldung(&format!("seriell: {beste:.3} s"));
    laeufe.push(Lauf {
        threads: 0,
        sekunden: beste,
        bitgleich: true,
    });
    for &t in threads {
        let mut beste = f64::INFINITY;
        let mut gleich = true;
        for _ in 0..wiederholungen.max(1) {
            let start = Instant::now();
            let ergebnis = trainiere_parallel(fits, t)?;
            beste = beste.min(start.elapsed().as_secs_f64());
            gleich &= ergebnis == referenz;
        }
        meldung(&format!(
            "{t} Threads: {beste:.3} s, bitgleich zum seriellen Lauf: {gleich}"
        ));
        laeufe.push(Lauf {
            threads: t,
            sekunden: beste,
            bitgleich: gleich,
        });
    }
    Ok(laeufe)
}
