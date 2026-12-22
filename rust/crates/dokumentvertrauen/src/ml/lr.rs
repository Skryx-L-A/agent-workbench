//! Multinomiale logistische Regression mit L2: `trainiere_lr` (V25) und `trainiere_n` (V26, gewichtet).

use super::KLASSEN_ANZAHL;
use super::daten::Matrix;
use super::modell::{Klassifikator, Parameter, Zahl, Zustand, softmax};
use super::vorbereitung::{Vorbereitet, ueberlauf, vorbereiten, vorbereiten_n};
use crate::python::gleitkomma::summe;
use crate::vertrag::{Ergebnis, Fehler};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LrParameter {
    pub epochen: i64,
    pub rate: Zahl,
    pub l2: Zahl,
    pub max_merkmale: i64,
}

impl Default for LrParameter {
    fn default() -> Self {
        Self {
            epochen: 100,
            rate: Zahl::Float(0.25),
            l2: Zahl::Float(0.002),
            max_merkmale: 64,
        }
    }
}

impl LrParameter {
    fn pruefe(&self) -> Ergebnis<()> {
        let (rate, l2) = (self.rate.als_f64(), self.l2.als_f64());
        if self.epochen < 1
            || self.max_merkmale < 1
            || !rate.is_finite()
            || rate <= 0.0
            || !l2.is_finite()
            || l2 < 0.0
        {
            return Err(Fehler::neu("ungueltige LR-Parameter"));
        }
        Ok(())
    }

    fn zu_parameter(self) -> Parameter {
        Parameter::Lr {
            epochen: self.epochen,
            rate: self.rate,
            l2: self.l2,
            max_merkmale: self.max_merkmale,
        }
    }
}

pub(super) fn max_merkmale(wert: i64) -> usize {
    usize::try_from(wert).unwrap_or(usize::MAX)
}

/// Batch-Gradientenabstieg über `epochen` Epochen; Rechenreihenfolge wie in Python.
fn lauf(v: &Vorbereitet, parameter: &LrParameter) -> Ergebnis<Vec<Vec<f64>>> {
    let (n, d) = (v.n, v.d);
    let breite = d + 1;
    let (rate, l2) = (parameter.rate.als_f64(), parameter.l2.als_f64());
    let norm = summe(v.gewichte.iter().copied());
    if norm == 0.0 {
        return Err(ueberlauf());
    }
    let mut w = vec![0.0_f64; KLASSEN_ANZAHL * breite];
    let mut grad = vec![0.0_f64; KLASSEN_ANZAHL * breite];
    for _ in 0..parameter.epochen {
        grad.fill(0.0);
        for i in 0..n {
            let z = &v.x[i * d..(i + 1) * d];
            let mut logits = [0.0_f64; KLASSEN_ANZAHL];
            for (c, logit) in logits.iter_mut().enumerate() {
                let wc = &w[c * breite..(c + 1) * breite];
                *logit = wc[d] + summe(wc[..d].iter().zip(z).map(|(a, b)| a * b));
            }
            let p = softmax(&logits)?;
            for (c, pc) in p.iter().enumerate() {
                let ziel = if c == v.y[i] { 1.0 } else { 0.0 };
                let fehler = v.gewichte[i] * (pc - ziel);
                let gc = &mut grad[c * breite..(c + 1) * breite];
                for (g, wert) in gc[..d].iter_mut().zip(z) {
                    *g += fehler * wert;
                }
                gc[d] += fehler;
            }
        }
        for c in 0..KLASSEN_ANZAHL {
            for j in 0..breite {
                let i = c * breite + j;
                let regularisierung = if j < d { l2 * w[i] } else { 0.0 };
                w[i] -= rate * (grad[i] / norm + regularisierung);
            }
        }
    }
    Ok(w.chunks(breite).map(<[f64]>::to_vec).collect())
}

fn packe(
    v: Vorbereitet,
    parameter: &LrParameter,
    gewichte: Vec<Vec<f64>>,
) -> Ergebnis<Klassifikator> {
    Klassifikator::neu(
        v.namen,
        v.mittel,
        v.skalen,
        parameter.zu_parameter(),
        Zustand::Lr { gewichte },
        v.n as i64,
    )
}

/// `trainiere_lr`: `labels` sind Klassenpositionen in `KLASSEN`, die Zeilen die Matrix aus `Zeilen::dicht`.
pub fn trainiere_lr(
    matrix: &Matrix,
    labels: &[usize],
    parameter: &LrParameter,
) -> Ergebnis<Klassifikator> {
    parameter.pruefe()?;
    let v = vorbereiten(matrix, labels, max_merkmale(parameter.max_merkmale))?;
    let gewichte = lauf(&v, parameter)?;
    packe(v, parameter, gewichte)
}

/// `trainiere_n` aus V26: wie `trainiere_lr`, aber Statistik und Verlust mit Klassen- und Rollengewichten.
/// `primaer[i]` ist wahr, wenn die Rolle der Zeile `primaer` ist (`partner` und `distraktor` zählen gleich).
pub fn trainiere_n(
    matrix: &Matrix,
    labels: &[usize],
    primaer: &[bool],
    parameter: &LrParameter,
) -> Ergebnis<Klassifikator> {
    parameter.pruefe()?;
    let v = vorbereiten_n(
        matrix,
        labels,
        primaer,
        max_merkmale(parameter.max_merkmale),
    )?;
    let gewichte = lauf(&v, parameter)?;
    packe(v, parameter, gewichte)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ml::daten::Zeilen;

    fn spielzeug(n: usize) -> (Matrix, Vec<usize>) {
        const EINS: [&str; 6] = ["k0", "k1", "k2", "k3", "k4", "k5"];
        let mut zeilen = Zeilen::neu();
        let mut labels = Vec::new();
        for i in 0..n {
            let klasse = i % 6;
            zeilen
                .fuege([("x", klasse as f64), (EINS[klasse], 1.0)])
                .unwrap();
            labels.push(klasse);
        }
        (zeilen.dicht(None).unwrap(), labels)
    }

    #[test]
    fn lr_lernt_sechs_klassen_und_ist_deterministisch() {
        let (matrix, labels) = spielzeug(48);
        let p = LrParameter {
            epochen: 120,
            ..Default::default()
        };
        let modell = trainiere_lr(&matrix, &labels, &p).unwrap();
        assert_eq!(modell, trainiere_lr(&matrix, &labels, &p).unwrap());
        for (i, &ziel) in labels.iter().enumerate() {
            let zeile = |name: &str| {
                let j = matrix.namen.iter().position(|n| n == name).unwrap();
                Ok(matrix.werte[i * matrix.spalten + j])
            };
            let wahr = modell.wahrscheinlichkeiten(zeile).unwrap();
            let beste = (0..6).max_by(|&a, &b| wahr[a].total_cmp(&wahr[b])).unwrap();
            assert_eq!(beste, ziel);
        }
    }

    #[test]
    fn ungueltige_parameter_und_trainingsdaten_scheitern() {
        let (matrix, labels) = spielzeug(12);
        let schlecht = |p: LrParameter| trainiere_lr(&matrix, &labels, &p).is_err();
        assert!(schlecht(LrParameter {
            epochen: 0,
            ..Default::default()
        }));
        assert!(schlecht(LrParameter {
            rate: Zahl::Float(-1.0),
            ..Default::default()
        }));
        assert!(schlecht(LrParameter {
            rate: Zahl::Float(f64::NAN),
            ..Default::default()
        }));
        assert!(schlecht(LrParameter {
            l2: Zahl::Int(-1),
            ..Default::default()
        }));
        assert!(schlecht(LrParameter {
            max_merkmale: 0,
            ..Default::default()
        }));
        assert!(trainiere_lr(&matrix, &labels[..3], &LrParameter::default()).is_err());
        assert!(trainiere_n(&matrix, &labels, &[true; 3], &LrParameter::default()).is_err());
    }

    #[test]
    fn rate_und_l2_bleiben_ganze_zahlen_im_modell() {
        let (matrix, labels) = spielzeug(18);
        let p = LrParameter {
            epochen: 2,
            rate: Zahl::Int(1),
            l2: Zahl::Int(0),
            max_merkmale: 8,
        };
        let modell = trainiere_lr(&matrix, &labels, &p).unwrap();
        let json = modell.kanonisch(false).unwrap();
        assert!(json.contains("\"l2\":0,\"max_merkmale\":8,\"rate\":1}"));
    }
}
