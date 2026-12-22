//! Vorbereitung der Trainingszeilen: Merkmalsauswahl, Standardisierung und Klassengewichte
//! (`_vorbereiten`, `_vektor` und `rollengewichte`/`trainiere_n`-Kopf).

use super::KLASSEN_ANZAHL;
use super::daten::Matrix;
use crate::python::gleitkomma::{max2, min2, quadrat_geprueft, summe, teile, wurzel};
use crate::vertrag::{Ergebnis, Fehler};

/// Standardisierte Trainingsdaten (Zeile für Zeile) samt gewählten Merkmalen.
pub struct Vorbereitet {
    pub namen: Vec<String>,
    pub mittel: Vec<f64>,
    pub skalen: Vec<f64>,
    pub x: Vec<f64>,
    pub n: usize,
    pub d: usize,
    pub y: Vec<usize>,
    pub gewichte: Vec<f64>,
}

struct Statistik {
    spalte: usize,
    trennung: f64,
    mittel: f64,
    skala: f64,
}

pub fn ueberlauf() -> Fehler {
    Fehler::neu("Zahlenbereich der Nachbildung verlassen (Überlauf oder Division durch 0)")
}

fn spalte(m: &Matrix, k: usize) -> Vec<f64> {
    (0..m.zeilen).map(|i| m.werte[i * m.spalten + k]).collect()
}

fn quadrate(werte: &[f64], mittel: f64, gewichte: Option<&[f64]>) -> Ergebnis<Vec<f64>> {
    let mut aus = Vec::with_capacity(werte.len());
    for (i, v) in werte.iter().enumerate() {
        let q = quadrat_geprueft(v - mittel).ok_or_else(ueberlauf)?;
        aus.push(gewichte.map_or(q, |g| g[i] * q));
    }
    Ok(aus)
}

/// Auswahl der besten Merkmale nach `(-trennung, name)` und Standardisierung der Zeilen.
fn waehle(m: &Matrix, statistik: &[Statistik], max_merkmale: usize) -> (Vec<usize>, Vec<f64>) {
    let mut rang: Vec<&Statistik> = statistik.iter().collect();
    rang.sort_by(|a, b| {
        (-a.trennung)
            .partial_cmp(&(-b.trennung))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| m.namen[a.spalte].cmp(&m.namen[b.spalte]))
    });
    rang.truncate(max_merkmale);
    rang.sort_by(|a, b| m.namen[a.spalte].cmp(&m.namen[b.spalte]));
    let d = rang.len();
    let mut x = Vec::with_capacity(m.zeilen * d);
    for i in 0..m.zeilen {
        for s in &rang {
            let v = m.werte[i * m.spalten + s.spalte];
            x.push(max2(-8.0, min2(8.0, (v - s.mittel) / s.skala)));
        }
    }
    (rang.iter().map(|s| s.spalte).collect(), x)
}

fn ergebnis(
    m: &Matrix,
    statistik: &[Statistik],
    max_merkmale: usize,
    y: Vec<usize>,
    gewichte: Vec<f64>,
) -> Vorbereitet {
    let (spalten, x) = waehle(m, statistik, max_merkmale);
    let nach_spalte = |s: usize| statistik.iter().find(|t| t.spalte == s);
    let gewaehlt: Vec<&Statistik> = spalten.iter().filter_map(|&s| nach_spalte(s)).collect();
    let mittel = gewaehlt.iter().map(|t| t.mittel).collect();
    let skalen = gewaehlt.iter().map(|t| t.skala).collect();
    Vorbereitet {
        namen: spalten.iter().map(|&s| m.namen[s].clone()).collect(),
        mittel,
        skalen,
        x,
        n: m.zeilen,
        d: spalten.len(),
        y,
        gewichte,
    }
}

fn endlich(statistik: &Statistik) -> bool {
    statistik.trennung.is_finite() && statistik.mittel.is_finite() && statistik.skala.is_finite()
}

/// `_vorbereiten`: ungewichtete Statistik, Klassen-Trennung und balancierte Klassengewichte.
pub fn vorbereiten(m: &Matrix, labels: &[usize], max_merkmale: usize) -> Ergebnis<Vorbereitet> {
    let n = m.zeilen;
    if n == 0 || labels.len() != n || labels.iter().any(|&c| c >= KLASSEN_ANZAHL) {
        return Err(Fehler::neu("ungueltige Trainingszeilen oder Klassen"));
    }
    if m.spalten == 0 {
        return Err(Fehler::neu("Merkmalsnamen fehlen"));
    }
    let nf = n as f64;
    let mut je_klasse: Vec<Vec<usize>> = vec![Vec::new(); KLASSEN_ANZAHL];
    for (i, &c) in labels.iter().enumerate() {
        je_klasse[c].push(i);
    }
    let mut statistik = Vec::new();
    for k in 0..m.spalten {
        let werte = spalte(m, k);
        let mittel = summe(werte.iter().copied()) / nf;
        let var = summe(quadrate(&werte, mittel, None)?) / nf;
        if var <= 1e-12 {
            continue;
        }
        let mut terme = Vec::new();
        for zeilen in je_klasse.iter().filter(|z| !z.is_empty()) {
            let anzahl = zeilen.len() as f64;
            let klassenmittel = summe(zeilen.iter().map(|&i| werte[i])) / anzahl;
            terme.push(anzahl * quadrat_geprueft(klassenmittel - mittel).ok_or_else(ueberlauf)?);
        }
        let trennung = summe(terme) / (nf * var);
        let skala = wurzel(var).ok_or_else(ueberlauf)?;
        let s = Statistik {
            spalte: k,
            trennung,
            mittel,
            skala,
        };
        if !endlich(&s) {
            return Err(ueberlauf());
        }
        statistik.push(s);
    }
    let mut haeufig = [0usize; KLASSEN_ANZAHL];
    for &c in labels {
        haeufig[c] += 1;
    }
    let verschieden = haeufig.iter().filter(|&&h| h > 0).count();
    let gewichte = labels
        .iter()
        .map(|&c| nf / (verschieden * haeufig[c]) as f64)
        .collect();
    Ok(ergebnis(
        m,
        &statistik,
        max_merkmale,
        labels.to_vec(),
        gewichte,
    ))
}

/// `rollengewichte`: jede Klasse wiegt gleich, darin teilen sich Primär- und Nebenzeilen die Masse.
pub fn rollengewichte(labels: &[usize], primaer: &[bool]) -> Ergebnis<Vec<f64>> {
    let unpassend = labels.len() != primaer.len() || labels.iter().any(|&c| c >= KLASSEN_ANZAHL);
    if labels.is_empty() || unpassend {
        return Err(Fehler::neu("ungueltige N1-Trainingszeilen"));
    }
    let mut zaehler = [[0usize; 2]; KLASSEN_ANZAHL];
    for (&c, &p) in labels.iter().zip(primaer) {
        zaehler[c][usize::from(p)] += 1;
    }
    let je_klasse: Vec<usize> = zaehler
        .iter()
        .map(|z| z.iter().filter(|&&a| a > 0).count())
        .collect();
    let klassen = je_klasse.iter().filter(|&&a| a > 0).count();
    let gesamt = labels.len() as f64;
    Ok(labels
        .iter()
        .zip(primaer)
        .map(|(&c, &p)| gesamt / (klassen * je_klasse[c] * zaehler[c][usize::from(p)]) as f64)
        .collect())
}

/// Kopf von `trainiere_n`: mit Zeilengewichten gewichtete Statistik, Auswahl und Standardisierung.
pub fn vorbereiten_n(
    m: &Matrix,
    labels: &[usize],
    primaer: &[bool],
    max_merkmale: usize,
) -> Ergebnis<Vorbereitet> {
    if labels.len() != m.zeilen {
        return Err(Fehler::neu("ungueltige N1-Parameter"));
    }
    let gewichte = rollengewichte(labels, primaer)?;
    let norm = summe(gewichte.iter().copied());
    if m.spalten == 0 {
        return Err(Fehler::neu("Merkmalsnamen fehlen"));
    }
    let mut statistik = Vec::new();
    for k in 0..m.spalten {
        let werte = spalte(m, k);
        let mittel = teile(summe(werte.iter().zip(&gewichte).map(|(v, g)| v * g)), norm)
            .ok_or_else(ueberlauf)?;
        let var =
            teile(summe(quadrate(&werte, mittel, Some(&gewichte))?), norm).ok_or_else(ueberlauf)?;
        if var <= 1e-12 {
            continue;
        }
        // Klassen in der Reihenfolge ihres ersten Auftretens, wie das defaultdict in Python.
        let mut je: Vec<(usize, f64, f64)> = Vec::new();
        for ((v, g), &c) in werte.iter().zip(&gewichte).zip(labels) {
            let eintrag = match je.iter().position(|e| e.0 == c) {
                Some(p) => p,
                None => {
                    je.push((c, 0.0, 0.0));
                    je.len() - 1
                }
            };
            je[eintrag].1 += v * g;
            je[eintrag].2 += g;
        }
        let mut terme = Vec::new();
        for &(_, s, g) in &je {
            let abstand = teile(s, g).ok_or_else(ueberlauf)? - mittel;
            terme.push(g * quadrat_geprueft(abstand).ok_or_else(ueberlauf)?);
        }
        let trennung = teile(summe(terme), norm * var).ok_or_else(ueberlauf)?;
        let skala = wurzel(var).ok_or_else(ueberlauf)?;
        let s = Statistik {
            spalte: k,
            trennung,
            mittel,
            skala,
        };
        if !endlich(&s) {
            return Err(ueberlauf());
        }
        statistik.push(s);
    }
    Ok(ergebnis(
        m,
        &statistik,
        max_merkmale,
        labels.to_vec(),
        gewichte,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ml::daten::Zeilen;

    #[test]
    fn rollengewichte_balancieren_klassen_und_rollen() {
        let mut labels = vec![4; 102];
        labels.extend([2; 3]);
        let mut primaer = vec![true; 2];
        primaer.extend([false; 100]);
        primaer.extend([true, false, false]);
        let g = rollengewichte(&labels, &primaer).unwrap();
        let teil = |a: usize, b: usize| g[a..b].iter().sum::<f64>();
        assert!((teil(0, 102) - teil(102, 105)).abs() < 1e-9);
        assert!((teil(0, 2) - teil(2, 102)).abs() < 1e-9);
        assert!((g[102] - teil(103, 105)).abs() < 1e-9);
        assert!(rollengewichte(&[], &[]).is_err());
        assert!(rollengewichte(&[0], &[]).is_err());
        assert!(rollengewichte(&[9], &[true]).is_err());
    }

    #[test]
    fn auswahl_nimmt_trennende_merkmale_und_standardisiert_begrenzt() {
        let mut zeilen = Zeilen::neu();
        let mut labels = Vec::new();
        for i in 0..12 {
            let klasse = i % 2;
            let (a, b) = (klasse as f64 * 10.0, (i % 3) as f64);
            zeilen
                .fuege([("a", a), ("b", b), ("konstant", 7.0)])
                .unwrap();
            labels.push(klasse);
        }
        zeilen
            .fuege([("a", 1e6), ("b", 0.0), ("konstant", 7.0)])
            .unwrap();
        labels.push(0);
        let v = vorbereiten(&zeilen.dicht(None).unwrap(), &labels, 1).unwrap();
        assert_eq!(v.namen, ["a"]);
        assert!(v.x.iter().all(|x| (-8.0..=8.0).contains(x)));
        let alle = vorbereiten(&zeilen.dicht(None).unwrap(), &labels, 64).unwrap();
        assert_eq!(alle.namen, ["a", "b"], "konstante Merkmale entfallen");
    }

    #[test]
    fn leere_oder_unpassende_eingaben_scheitern() {
        let mut zeilen = Zeilen::neu();
        zeilen.fuege([]).unwrap();
        let m = zeilen.dicht(None).unwrap();
        assert!(vorbereiten(&m, &[0], 4).is_err(), "keine Merkmalsnamen");
        zeilen.fuege([("a", 1.0)]).unwrap();
        let m = zeilen.dicht(None).unwrap();
        assert!(
            vorbereiten(&m, &[0], 4).is_err(),
            "Zeilen und Klassen verschieden lang"
        );
        assert!(vorbereiten(&m, &[0, 6], 4).is_err(), "unbekannte Klasse");
    }
}
