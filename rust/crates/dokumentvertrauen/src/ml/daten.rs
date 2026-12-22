//! Merkmalszeilen: dünne Ablage, dichte Matrix mit sortierten Namen und Zeilenwahl für Fits.

use rustc_hash::FxHashMap;

use crate::vertrag::{Ergebnis, Fehler};

/// Merkmalszeilen als `(Namensnummer, Wert)`; jeder Name liegt nur einmal vor.
#[derive(Debug, Default, Clone)]
pub struct Zeilen {
    namen: Vec<String>,
    index: FxHashMap<String, usize>,
    zeilen: Vec<Vec<(usize, f64)>>,
}

/// Dichte Matrix (Zeile für Zeile) mit den sortierten Namen; fehlende Werte sind `0.0` wie `z.get(k, 0.0)`.
#[derive(Debug, Clone)]
pub struct Matrix {
    pub namen: Vec<String>,
    pub zeilen: usize,
    pub spalten: usize,
    pub werte: Vec<f64>,
}

impl Zeilen {
    pub fn neu() -> Self {
        Self::default()
    }

    pub fn anzahl(&self) -> usize {
        self.zeilen.len()
    }

    /// Hängt eine Zeile an. Ein nicht endlicher Wert entspricht `_endlich` (Python: `ValueError`).
    pub fn fuege<'a>(
        &mut self,
        eintraege: impl IntoIterator<Item = (&'a str, f64)>,
    ) -> Ergebnis<()> {
        let mut zeile: Vec<(usize, f64)> = Vec::new();
        for (name, wert) in eintraege {
            if !wert.is_finite() {
                return Err(Fehler::neu("nicht endlicher Zahlenwert"));
            }
            let id = match self.index.get(name) {
                Some(&id) => id,
                None => {
                    let id = self.namen.len();
                    self.namen.push(name.to_owned());
                    self.index.insert(name.to_owned(), id);
                    id
                }
            };
            zeile.push((id, wert));
        }
        let mut nummern: Vec<usize> = zeile.iter().map(|(id, _)| *id).collect();
        nummern.sort_unstable();
        if nummern.windows(2).any(|w| w[0] == w[1]) {
            return Err(Fehler::neu("doppelter Merkmalsname in einer Zeile"));
        }
        self.zeilen.push(zeile);
        Ok(())
    }

    /// Dichte Matrix über die gewählten Zeilen (`None` = alle). Die Namen sind die Vereinigung der
    /// Schlüssel dieser Zeilen, sortiert nach Codepunkten wie `sorted({k for z in zeilen for k in z})`.
    pub fn dicht(&self, auswahl: Option<&[usize]>) -> Ergebnis<Matrix> {
        let alle: Vec<usize>;
        let auswahl = match auswahl {
            Some(a) => a,
            None => {
                alle = (0..self.zeilen.len()).collect();
                &alle
            }
        };
        if auswahl.iter().any(|&i| i >= self.zeilen.len()) {
            return Err(Fehler::neu("Zeilenwahl außerhalb der Zeilen"));
        }
        let mut benutzt = vec![false; self.namen.len()];
        for &i in auswahl {
            for (id, _) in &self.zeilen[i] {
                benutzt[*id] = true;
            }
        }
        let mut spalten: Vec<usize> = (0..self.namen.len()).filter(|&i| benutzt[i]).collect();
        spalten.sort_by(|a, b| self.namen[*a].cmp(&self.namen[*b]));
        let mut position = vec![usize::MAX; self.namen.len()];
        for (p, id) in spalten.iter().enumerate() {
            position[*id] = p;
        }
        let m = spalten.len();
        let mut werte = vec![0.0; auswahl.len() * m];
        for (z, &i) in auswahl.iter().enumerate() {
            for (id, wert) in &self.zeilen[i] {
                werte[z * m + position[*id]] = *wert;
            }
        }
        Ok(Matrix {
            namen: spalten.iter().map(|&i| self.namen[i].clone()).collect(),
            zeilen: auswahl.len(),
            spalten: m,
            werte,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dicht_sortiert_namen_und_fuellt_nullen() {
        let mut z = Zeilen::neu();
        z.fuege([("b", 2.0), ("a", -0.0)]).unwrap();
        z.fuege([("c", 3.0)]).unwrap();
        let m = z.dicht(None).unwrap();
        assert_eq!(m.namen, ["a", "b", "c"]);
        assert_eq!(m.werte, [-0.0, 2.0, 0.0, 0.0, 0.0, 3.0]);
        assert!(m.werte[0].is_sign_negative());
        let nur_zweite = z.dicht(Some(&[1])).unwrap();
        assert_eq!(nur_zweite.namen, ["c"]);
    }

    #[test]
    fn nicht_endliche_und_doppelte_werte_scheitern() {
        let mut z = Zeilen::neu();
        assert!(z.fuege([("a", f64::NAN)]).is_err());
        assert!(z.fuege([("a", f64::INFINITY)]).is_err());
        assert!(z.fuege([("a", 1.0), ("a", 2.0)]).is_err());
        assert_eq!(z.anzahl(), 0);
    }
}
