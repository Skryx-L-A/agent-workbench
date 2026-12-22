//! Multinomiales Gradient-Boosting mit gemeinsamen Stumps und vektoriellen Logit-Blättern.

use std::cmp::Ordering;

use super::KLASSEN_ANZAHL;
use super::daten::Matrix;
use super::lr::max_merkmale;
use super::modell::{Klassifikator, Parameter, Stump, Zahl, Zustand, softmax};
use super::vorbereitung::{Vorbereitet, ueberlauf, vorbereiten};
use crate::python::gleitkomma::{log, summe, teile};
use crate::vertrag::{Ergebnis, Fehler};

const K: usize = KLASSEN_ANZAHL;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoostingParameter {
    pub runden: i64,
    pub rate: Zahl,
    pub l2: Zahl,
    pub min_blatt: i64,
    pub max_merkmale: i64,
    pub max_schnitte: i64,
}

impl Default for BoostingParameter {
    fn default() -> Self {
        Self {
            runden: 32,
            rate: Zahl::Float(0.2),
            l2: Zahl::Float(1.0),
            min_blatt: 2,
            max_merkmale: 32,
            max_schnitte: 16,
        }
    }
}

impl BoostingParameter {
    fn pruefe(&self) -> Ergebnis<()> {
        let (rate, l2) = (self.rate.als_f64(), self.l2.als_f64());
        if self.runden < 1
            || !rate.is_finite()
            || rate <= 0.0
            || !l2.is_finite()
            || l2 < 0.0
            || self.min_blatt < 1
            || self.max_schnitte < 1
        {
            return Err(Fehler::neu("ungueltige Boosting-Parameter"));
        }
        Ok(())
    }
}

/// Zeilen eines Merkmals in aufsteigender Reihenfolge und die erlaubten Schnittpositionen.
struct Schnitte {
    idx: Vec<usize>,
    erlaubt: Vec<bool>,
}

/// `_schnitte`: je Merkmal sortierte Zeilen und höchstens `maximum` gleichmäßig gewählte Grenzen.
fn schnitte(v: &Vorbereitet, maximum: i64) -> Ergebnis<Vec<Schnitte>> {
    let (n, d) = (v.n, v.d);
    let mut aus = Vec::with_capacity(d);
    for j in 0..d {
        let wert = |i: usize| v.x[i * d + j];
        let mut idx: Vec<usize> = (0..n).collect();
        idx.sort_by(|&a, &b| {
            wert(a)
                .partial_cmp(&wert(b))
                .unwrap_or(Ordering::Equal)
                .then(a.cmp(&b))
        });
        let mut grenzen: Vec<usize> = (1..n)
            .filter(|&i| wert(idx[i - 1]) < wert(idx[i]))
            .collect();
        if grenzen.len() as i64 > maximum {
            let anzahl = grenzen.len();
            let maximum = maximum as usize;
            if (maximum - 1) * anzahl >= 1 << 53 {
                return Err(ueberlauf());
            }
            grenzen = (0..maximum)
                .map(|i| grenzen[((i * anzahl) as f64 / maximum as f64) as usize])
                .collect();
        }
        let mut erlaubt = vec![false; n + 1];
        for g in grenzen {
            erlaubt[g] = true;
        }
        aus.push(Schnitte { idx, erlaubt });
    }
    Ok(aus)
}

struct Beste {
    gewinn: f64,
    merkmal: usize,
    schnitt: f64,
    links: [f64; K],
    rechts: [f64; K],
}

/// `trainiere_boosting`: `labels` sind Klassenpositionen in `KLASSEN`.
pub fn trainiere_boosting(
    matrix: &Matrix,
    labels: &[usize],
    parameter: &BoostingParameter,
) -> Ergebnis<Klassifikator> {
    parameter.pruefe()?;
    let v = vorbereiten(matrix, labels, max_merkmale(parameter.max_merkmale))?;
    let (n, d) = (v.n, v.d);
    let (rate, l2) = (parameter.rate.als_f64(), parameter.l2.als_f64());
    let mut prior = [0.0_f64; K];
    for (j, p) in prior.iter_mut().enumerate() {
        let masse = summe(
            v.y.iter()
                .zip(&v.gewichte)
                .filter(|(c, _)| **c == j)
                .map(|(_, g)| *g),
        );
        *p = masse + 1.0;
    }
    let summe_prior = summe(prior);
    let mut initial = [0.0_f64; K];
    for (a, p) in initial.iter_mut().zip(prior) {
        *a = log(p / summe_prior).ok_or_else(ueberlauf)?;
    }
    let mut logits: Vec<f64> = (0..n).flat_map(|_| initial).collect();
    let vorberechnet = schnitte(&v, parameter.max_schnitte)?;
    let gewicht_gesamt = summe(v.gewichte.iter().copied());
    let mut residuen = vec![0.0_f64; n * K];
    let mut stumps: Vec<Stump> = Vec::with_capacity(parameter.runden.min(1 << 16) as usize);
    for _ in 0..parameter.runden {
        for i in 0..n {
            let z: [f64; K] = logits[i * K..(i + 1) * K]
                .try_into()
                .map_err(|_| ueberlauf())?;
            let p = softmax(&z)?;
            for (c, pc) in p.iter().enumerate() {
                let ziel = if c == v.y[i] { 1.0 } else { 0.0 };
                residuen[i * K + c] = v.gewichte[i] * (ziel - pc);
            }
        }
        let mut gesamt = [0.0_f64; K];
        for (c, g) in gesamt.iter_mut().enumerate() {
            *g = summe((0..n).map(|i| residuen[i * K + c]));
        }
        let mut beste: Option<Beste> = None;
        for (j, s) in vorberechnet.iter().enumerate() {
            let mut links = [0.0_f64; K];
            let mut wl = 0.0_f64;
            for pos in 1..n {
                let i = s.idx[pos - 1];
                wl += v.gewichte[i];
                for (l, r) in links.iter_mut().zip(&residuen[i * K..(i + 1) * K]) {
                    *l += r;
                }
                if !s.erlaubt[pos]
                    || (pos as i64) < parameter.min_blatt
                    || ((n - pos) as i64) < parameter.min_blatt
                {
                    continue;
                }
                let wr = gewicht_gesamt - wl;
                let (nenner_links, nenner_rechts) = (wl + l2, wr + l2);
                if nenner_links == 0.0 || nenner_rechts == 0.0 {
                    return Err(ueberlauf());
                }
                let mut rechts = [0.0_f64; K];
                for ((r, g), l) in rechts.iter_mut().zip(gesamt).zip(links) {
                    *r = g - l;
                }
                let gewinn = summe(links.iter().map(|x| x * x / nenner_links))
                    + summe(rechts.iter().map(|x| x * x / nenner_rechts));
                if beste.as_ref().is_none_or(|b| gewinn > b.gewinn + 1e-12) {
                    beste = Some(Beste {
                        gewinn,
                        merkmal: j,
                        schnitt: (v.x[s.idx[pos - 1] * d + j] + v.x[s.idx[pos] * d + j]) / 2.0,
                        links: links.map(|x| x / nenner_links),
                        rechts: rechts.map(|x| x / nenner_rechts),
                    });
                }
            }
        }
        let stump = match beste {
            None => {
                let nenner = gewicht_gesamt + l2;
                let mut blatt = [0.0_f64; K];
                for (b, g) in blatt.iter_mut().zip(gesamt) {
                    *b = teile(g, nenner).ok_or_else(ueberlauf)?;
                }
                Stump {
                    merkmal: None,
                    schnitt: 0.0,
                    links: blatt.to_vec(),
                    rechts: blatt.to_vec(),
                }
            }
            Some(b) => Stump {
                merkmal: Some(b.merkmal),
                schnitt: b.schnitt,
                links: b.links.to_vec(),
                rechts: b.rechts.to_vec(),
            },
        };
        for i in 0..n {
            let links = stump
                .merkmal
                .is_none_or(|m| v.x[i * d + m] <= stump.schnitt);
            let blatt = if links { &stump.links } else { &stump.rechts };
            for (l, b) in logits[i * K..(i + 1) * K].iter_mut().zip(blatt) {
                *l += rate * b;
            }
        }
        stumps.push(stump);
    }
    Klassifikator::neu(
        v.namen,
        v.mittel,
        v.skalen,
        Parameter::Boosting {
            runden: parameter.runden,
            rate: parameter.rate,
            l2: parameter.l2,
            min_blatt: parameter.min_blatt,
            max_merkmale: parameter.max_merkmale,
            max_schnitte: parameter.max_schnitte,
        },
        Zustand::Boosting {
            initial: initial.to_vec(),
            stumps,
        },
        n as i64,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ml::daten::Zeilen;

    fn spielzeug(n: usize) -> (Matrix, Vec<usize>) {
        let mut zeilen = Zeilen::neu();
        let mut labels = Vec::new();
        for i in 0..n {
            let klasse = i % 6;
            let x = klasse as f64 + (i % 4) as f64 * 0.05;
            zeilen.fuege([("x", x), ("y", (i % 5) as f64)]).unwrap();
            labels.push(klasse);
        }
        (zeilen.dicht(None).unwrap(), labels)
    }

    #[test]
    fn boosting_lernt_sechs_klassen_und_ist_deterministisch() {
        let (matrix, labels) = spielzeug(48);
        let p = BoostingParameter {
            runden: 48,
            ..Default::default()
        };
        let modell = trainiere_boosting(&matrix, &labels, &p).unwrap();
        assert_eq!(modell, trainiere_boosting(&matrix, &labels, &p).unwrap());
        for (i, &ziel) in labels.iter().enumerate() {
            let zeile = |name: &str| Ok(matrix.werte[i * 2 + usize::from(name == "y")]);
            let wahr = modell.wahrscheinlichkeiten(zeile).unwrap();
            let beste = (0..6).max_by(|&a, &b| wahr[a].total_cmp(&wahr[b])).unwrap();
            assert_eq!(beste, ziel);
        }
    }

    #[test]
    fn ohne_zulaessigen_schnitt_bleibt_ein_stump_ohne_merkmal() {
        let (matrix, labels) = spielzeug(12);
        let p = BoostingParameter {
            runden: 2,
            min_blatt: 100,
            ..Default::default()
        };
        let modell = trainiere_boosting(&matrix, &labels, &p).unwrap();
        let Zustand::Boosting { stumps, .. } = &modell.zustand else {
            panic!("Boosting erwartet")
        };
        assert!(
            stumps
                .iter()
                .all(|s| s.merkmal.is_none() && s.schnitt == 0.0 && s.links == s.rechts)
        );
    }

    #[test]
    fn ungueltige_parameter_scheitern() {
        let (matrix, labels) = spielzeug(12);
        let schlecht = |p: BoostingParameter| trainiere_boosting(&matrix, &labels, &p).is_err();
        assert!(schlecht(BoostingParameter {
            runden: 0,
            ..Default::default()
        }));
        assert!(schlecht(BoostingParameter {
            min_blatt: 0,
            ..Default::default()
        }));
        assert!(schlecht(BoostingParameter {
            max_schnitte: 0,
            ..Default::default()
        }));
        assert!(schlecht(BoostingParameter {
            l2: Zahl::Float(-0.1),
            ..Default::default()
        }));
        assert!(schlecht(BoostingParameter {
            rate: Zahl::Int(0),
            ..Default::default()
        }));
    }
}
