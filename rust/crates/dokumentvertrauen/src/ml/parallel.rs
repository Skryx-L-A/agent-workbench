//! Unabhängige Fits seriell oder gleichzeitig auf mehreren Kernen (rayon).
//!
//! Jeder Fit ist eine reine Funktion seiner Eingaben und rechnet auf einem Thread von Anfang bis Ende.
//! Die Threads verteilen nur ganze Fits; die Ergebnisse sind daher Bit für Bit gleich zum seriellen Lauf,
//! unabhängig von Threadzahl und Planung, und kommen in der Reihenfolge der Aufträge zurück.

use std::sync::Arc;

use rayon::prelude::*;

use super::boosting::{BoostingParameter, trainiere_boosting};
use super::daten::Zeilen;
use super::lr::{LrParameter, trainiere_lr, trainiere_n};
use super::modell::Klassifikator;
use crate::vertrag::{Ergebnis, Fehler};

#[derive(Debug, Clone, PartialEq)]
pub enum Verfahren {
    Lr(LrParameter),
    Boosting(BoostingParameter),
    /// N1 aus V26; `primaer[i]` ist wahr, wenn die Rolle der gewählten Zeile `primaer` ist.
    N {
        parameter: LrParameter,
        primaer: Vec<bool>,
    },
}

/// Ein Fit: gemeinsame Zeilen, die gewählten Zeilen (`None` = alle), ihre Klassen und das Verfahren.
#[derive(Debug, Clone)]
pub struct Fit {
    pub zeilen: Arc<Zeilen>,
    pub auswahl: Option<Vec<usize>>,
    pub labels: Vec<usize>,
    pub verfahren: Verfahren,
}

impl Fit {
    pub fn trainiere(&self) -> Ergebnis<Klassifikator> {
        let matrix = self.zeilen.dicht(self.auswahl.as_deref())?;
        match &self.verfahren {
            Verfahren::Lr(p) => trainiere_lr(&matrix, &self.labels, p),
            Verfahren::Boosting(p) => trainiere_boosting(&matrix, &self.labels, p),
            Verfahren::N { parameter, primaer } => {
                trainiere_n(&matrix, &self.labels, primaer, parameter)
            }
        }
    }
}

/// Alle Fits nacheinander auf dem aufrufenden Thread.
pub fn trainiere_seriell(fits: &[Fit]) -> Vec<Ergebnis<Klassifikator>> {
    fits.iter().map(Fit::trainiere).collect()
}

/// Alle Fits auf einem eigenen Pool mit `threads` Threads; ein Fit bleibt auf einem Thread.
pub fn trainiere_parallel(fits: &[Fit], threads: usize) -> Ergebnis<Vec<Ergebnis<Klassifikator>>> {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads.max(1))
        .build()
        .map_err(|e| Fehler::neu(format!("Threadpool: {e}")))?;
    Ok(pool.install(|| {
        fits.par_iter()
            .with_max_len(1)
            .map(Fit::trainiere)
            .collect()
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ml::{KLASSEN, klasse_index};

    fn beispiel(anzahl: usize) -> (Arc<Zeilen>, Vec<usize>) {
        let mut zeilen = Zeilen::neu();
        let mut labels = Vec::new();
        for i in 0..anzahl {
            let klasse = i % 6;
            let x = klasse as f64 + (i % 7) as f64 * 0.1;
            zeilen
                .fuege([
                    ("x", x),
                    ("y", (i % 5) as f64),
                    ("k", if i % 3 == 0 { 1.0 } else { 0.0 }),
                ])
                .unwrap();
            labels.push(klasse_index(KLASSEN[klasse]).unwrap());
        }
        (Arc::new(zeilen), labels)
    }

    #[test]
    fn parallel_ist_bitgleich_zum_seriellen_lauf() {
        let (zeilen, labels) = beispiel(60);
        let lr = LrParameter {
            epochen: 8,
            ..LrParameter::default()
        };
        let mut fits = Vec::new();
        for i in 0..10 {
            let auswahl: Vec<usize> = (0..60).filter(|z| z % 10 != i).collect();
            let labels: Vec<usize> = auswahl.iter().map(|&z| labels[z]).collect();
            let verfahren = match i % 3 {
                0 => Verfahren::Lr(lr),
                1 => Verfahren::Boosting(BoostingParameter {
                    runden: 6,
                    ..Default::default()
                }),
                _ => {
                    let primaer = auswahl.iter().map(|z| z % 4 == 0).collect();
                    Verfahren::N {
                        parameter: lr,
                        primaer,
                    }
                }
            };
            fits.push(Fit {
                zeilen: zeilen.clone(),
                auswahl: Some(auswahl),
                labels,
                verfahren,
            });
        }
        let seriell = trainiere_seriell(&fits);
        assert!(seriell.iter().all(Result::is_ok));
        for threads in [1, 2, 4, 7] {
            assert_eq!(
                trainiere_parallel(&fits, threads).unwrap(),
                seriell,
                "{threads} Threads"
            );
        }
    }
}
