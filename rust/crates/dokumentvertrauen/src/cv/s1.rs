//! S1-Schwellensuche (`schwellensuche.py`): das Gitter der K1/K2-Schwellen (`katalog`, `_raster`) und der
//! Koordinatenabstieg (`optimiere`). Die Zielfunktion (Regellauf, Makro-F1) liefert der Aufrufer.
//!
//! `v25_cv._s1` behält vom Katalog nur die Einträge `K1_*` und `K2_*`; nur diese sind hier abgebildet. Die
//! übrigen Einträge (Jaccard, Textbefund, Urteile, K3, V1 bis V3b) brauchen Konstanten aus `paare`, `regeln`,
//! `struktur` und `urteiler`, die `_s1` verwirft. Die Typen der Werte (`int` oder `float`) bleiben wie in
//! Python, weil sie im Export sichtbar sind.

use std::collections::HashMap;

use super::Zahl;
use crate::python::gleitkomma::runde;
use crate::vertrag::{Ergebnis, Fehler};

/// Gittereintrag einer Schwelle: Standard und Gitterwerte.
#[derive(Debug, Clone, PartialEq)]
pub struct Eintrag {
    pub standard: Zahl,
    pub gitter: Vec<Zahl>,
}

/// Katalog in Einfügereihenfolge des Python-Dicts.
pub type Katalog = Vec<(String, Eintrag)>;

const FAKTOREN: [f64; 5] = [0.5, 0.75, 1.0, 1.5, 2.0];

/// Standardwerte aus `konvmerkmale.STANDARDS` mit dem Typ, den Python führt.
const K1_STANDARDS: [(&str, Zahl); 8] = [
    ("K1_MOJIBAKE_MIN", Zahl::Int(2)),
    ("K1_STEUERZEICHEN_JE_1000", Zahl::Float(3.0)),
    ("K1_TRENNFRAGMENTE_MIN", Zahl::Int(3)),
    ("K1_KOPFZEILE_WIEDERHOLUNGEN", Zahl::Int(3)),
    ("K1_KOPFZEILE_ANTEIL", Zahl::Float(0.15)),
    ("K1_TABELLE_ABWEICHUNG", Zahl::Float(0.15)),
    ("K1_TABELLE_LEER", Zahl::Float(0.5)),
    ("K1_UNBEKANNT_ANTEIL", Zahl::Float(0.4)),
];
const K2_SIGMA_GITTER: [f64; 5] = [2.0, 2.5, 3.0, 4.0, 5.0];

/// `_raster(standard, ganz, untere, obere)`: Faktoren des Standards, gerundet, gefiltert, sortiert und ohne Dubletten.
fn raster(standard: Zahl, ganz: bool, obere: Option<f64>) -> Vec<Zahl> {
    let mut werte: Vec<Zahl> = Vec::new();
    let mut fuege = |w: Zahl| {
        if !werte.iter().any(|v| v.gleich(w)) {
            werte.push(w);
        }
    };
    for f in FAKTOREN {
        let roh = standard.als_f64() * f;
        let w = if ganz {
            Zahl::Int((roh.round_ties_even() as i64).max(1))
        } else {
            Zahl::Float(runde(roh, 4))
        };
        if w.als_f64() < 0.0 || obere.is_some_and(|o| w.als_f64() > o) {
            continue;
        }
        fuege(w);
    }
    fuege(standard);
    werte.sort_by(|a, b| {
        a.als_f64()
            .partial_cmp(&b.als_f64())
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    werte
}

/// Die `K1_*`- und `K2_*`-Einträge von `schwellensuche.katalog(namen)`; `namen` sind die Schalternamen.
pub fn katalog_k1_k2(namen: &[&str]) -> Katalog {
    let mut aus = Katalog::new();
    if namen.contains(&"K1") {
        for (name, standard) in K1_STANDARDS {
            let ganz = name.ends_with("_MIN") || name.ends_with("_WIEDERHOLUNGEN");
            let begrenzt = ["ANTEIL", "LEER", "ABWEICHUNG"]
                .iter()
                .any(|t| name.contains(t));
            let gitter = raster(standard, ganz, begrenzt.then_some(1.0));
            aus.push((name.to_owned(), Eintrag { standard, gitter }));
        }
    }
    if namen.contains(&"K2") {
        let gitter = K2_SIGMA_GITTER.iter().map(|x| Zahl::Float(*x)).collect();
        aus.push((
            "K2_SIGMA".to_owned(),
            Eintrag {
                standard: Zahl::Float(3.0),
                gitter,
            },
        ));
    }
    aus
}

/// Ergebnis von `optimiere`.
#[derive(Debug, Clone, PartialEq)]
pub struct Abstieg {
    /// Schwellen, die vom Standard abweichen, nach Namen sortiert.
    pub werte: Vec<(String, Zahl)>,
    pub ziel_vorher: Option<f64>,
    pub ziel_nachher: Option<f64>,
    pub auswertungen: usize,
    pub ende: &'static str,
}

/// `optimiere(ziel, kat, durchgaenge, max_auswertungen)` ohne Frist. `ziel` bekommt die vom Standard
/// abweichenden Werte in Katalogreihenfolge und liefert den Zielwert (`None` zählt nie als Verbesserung).
pub fn optimiere(
    mut ziel: impl FnMut(&[(String, Zahl)]) -> Ergebnis<Option<f64>>,
    kat: &Katalog,
    durchgaenge: usize,
    max_auswertungen: Option<usize>,
) -> Ergebnis<Abstieg> {
    if kat.is_empty() {
        return Err(Fehler::neu("leerer Katalog"));
    }
    let mut werte: Vec<Zahl> = kat.iter().map(|(_, e)| e.standard).collect();
    let mut reihenfolge: Vec<usize> = (0..kat.len()).collect();
    reihenfolge.sort_by(|&a, &b| kat[a].0.cmp(&kat[b].0));
    let abweichend = |werte: &[Zahl]| -> Vec<(String, Zahl)> {
        kat.iter()
            .zip(werte)
            .filter(|((_, e), w)| !w.gleich(e.standard))
            .map(|((n, _), w)| (n.clone(), *w))
            .collect()
    };
    let mut zaehler = 1_usize;
    let basis = ziel(&[])?;
    let mut beste = basis;
    let mut ende = "fertig";
    for _ in 0..durchgaenge {
        let mut besser = false;
        for &i in &reihenfolge {
            for &kandidat in &kat[i].1.gitter {
                if kandidat.gleich(werte[i]) {
                    continue;
                }
                if max_auswertungen.is_some_and(|m| zaehler >= m) {
                    ende = "max_auswertungen";
                    break;
                }
                let mut probe = werte.clone();
                probe[i] = kandidat;
                let wert = ziel(&abweichend(&probe))?;
                zaehler += 1;
                if let Some(w) = wert
                    && beste.is_none_or(|b| w > b + 1e-12)
                {
                    beste = Some(w);
                    werte = probe;
                    besser = true;
                }
            }
            if ende != "fertig" {
                break;
            }
        }
        if ende != "fertig" || !besser {
            break;
        }
    }
    let mut werte_aus = abweichend(&werte);
    werte_aus.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(Abstieg {
        werte: werte_aus,
        ziel_vorher: basis,
        ziel_nachher: beste,
        auswertungen: zaehler,
        ende,
    })
}

/// Eine Auswertung im Verlauf: die vom Standard abweichenden Werte in Katalogreihenfolge und der Zielwert.
pub type Auswertung = (Vec<(String, Zahl)>, Option<f64>);

/// Ergebnis von `optimiere_voraus`: der Abstieg und alle Auswertungen in der Reihenfolge der Suche.
#[derive(Debug, Clone, PartialEq)]
pub struct Verlauf {
    pub abstieg: Abstieg,
    pub auswertungen: Vec<Auswertung>,
}

/// Abweichende Koordinaten (Index, Bitmuster) in Katalogreihenfolge; gleiche Schwellen, gleicher Schlüssel.
type Schluessel = Vec<(usize, u64)>;
pub type Ergebnisse = Vec<Ergebnis<Option<f64>>>;

fn bitmuster(z: Zahl) -> u64 {
    let x = z.als_f64();
    (if x == 0.0 { 0.0_f64 } else { x }).to_bits()
}

fn schluessel_von(kat: &Katalog, werte: &[Zahl]) -> Schluessel {
    kat.iter()
        .zip(werte)
        .enumerate()
        .filter(|(_, ((_, e), w))| !w.gleich(e.standard))
        .map(|(i, (_, w))| (i, bitmuster(*w)))
        .collect()
}

fn abweichend_von(kat: &Katalog, werte: &[Zahl]) -> Vec<(String, Zahl)> {
    kat.iter()
        .zip(werte)
        .filter(|((_, e), w)| !w.gleich(e.standard))
        .map(|((n, _), w)| (n.clone(), *w))
        .collect()
}

/// Wertet die nächsten Proben ab `ab` (Position in `reihenfolge`, Index im Gitter) gemeinsam aus und legt
/// sie im Gedächtnis ab. Die Suche nimmt dabei an, dass `werte` sich nicht ändert; bei einer Verbesserung
/// verfallen die weiter hinten liegenden Proben nur als unbenutzte Einträge.
#[allow(clippy::too_many_arguments)]
fn vorwaermen(
    auswerten: &mut impl FnMut(&[Vec<(String, Zahl)>]) -> Ergebnisse,
    gedaechtnis: &mut HashMap<Schluessel, Ergebnis<Option<f64>>>,
    kat: &Katalog,
    reihenfolge: &[usize],
    werte: &[Zahl],
    ab: (usize, usize),
    mit_basis: bool,
    schritte_frei: Option<usize>,
    fenster: usize,
) {
    let mut proben: Vec<(Schluessel, Vec<(String, Zahl)>)> = Vec::new();
    let vormerken = |probe: &[Zahl], proben: &mut Vec<(Schluessel, Vec<(String, Zahl)>)>| {
        let schluessel = schluessel_von(kat, probe);
        if !gedaechtnis.contains_key(&schluessel) && !proben.iter().any(|(k, _)| *k == schluessel) {
            proben.push((schluessel, abweichend_von(kat, probe)));
        }
    };
    if mit_basis {
        vormerken(werte, &mut proben);
    }
    let mut schritte = 0;
    'suche: for (pos, &i) in reihenfolge.iter().enumerate().skip(ab.0) {
        let start = if pos == ab.0 { ab.1 } else { 0 };
        for &kandidat in &kat[i].1.gitter[start..] {
            if kandidat.gleich(werte[i]) {
                continue;
            }
            if schritte_frei.is_some_and(|f| schritte >= f) || proben.len() >= fenster {
                break 'suche;
            }
            schritte += 1;
            let mut probe = werte.to_vec();
            probe[i] = kandidat;
            vormerken(&probe, &mut proben);
        }
    }
    if proben.is_empty() {
        return;
    }
    let liste: Vec<Vec<(String, Zahl)>> = proben.iter().map(|(_, p)| p.clone()).collect();
    let ergebnisse = auswerten(&liste);
    debug_assert_eq!(ergebnisse.len(), liste.len());
    for ((schluessel, _), e) in proben.into_iter().zip(ergebnisse) {
        gedaechtnis.insert(schluessel, e);
    }
}

/// Wie `optimiere`, aber die Zielfunktion bekommt bis zu `fenster` kommende Proben auf einmal (und darf sie
/// nebenläufig rechnen). Die Entscheidungen fallen weiter einzeln in der Reihenfolge von `optimiere`; die
/// Zielfunktion ist rein, deshalb sind Ergebnis und Verlauf für jedes `fenster` gleich. Mit `fenster == 1`
/// wird nichts auf Vorrat gerechnet. Ein Fehler der Zielfunktion zählt erst, wenn die Suche die Probe braucht.
pub fn optimiere_voraus(
    mut auswerten: impl FnMut(&[Vec<(String, Zahl)>]) -> Ergebnisse,
    kat: &Katalog,
    durchgaenge: usize,
    max_auswertungen: Option<usize>,
    fenster: usize,
) -> Ergebnis<Verlauf> {
    if kat.is_empty() {
        return Err(Fehler::neu("leerer Katalog"));
    }
    let fenster = fenster.max(1);
    let mut werte: Vec<Zahl> = kat.iter().map(|(_, e)| e.standard).collect();
    let mut reihenfolge: Vec<usize> = (0..kat.len()).collect();
    reihenfolge.sort_by(|&a, &b| kat[a].0.cmp(&kat[b].0));
    let mut gedaechtnis: HashMap<Schluessel, Ergebnis<Option<f64>>> = HashMap::new();
    let mut verlauf: Vec<Auswertung> = Vec::new();
    vorwaermen(
        &mut auswerten,
        &mut gedaechtnis,
        kat,
        &reihenfolge,
        &werte,
        (0, 0),
        true,
        max_auswertungen.map(|m| m.saturating_sub(1)),
        fenster,
    );
    let basis = gedaechtnis[&Schluessel::new()].clone()?;
    verlauf.push((Vec::new(), basis));
    let mut zaehler = 1_usize;
    let mut beste = basis;
    let mut ende = "fertig";
    for _ in 0..durchgaenge {
        let mut besser = false;
        for (pos, &i) in reihenfolge.iter().enumerate() {
            for (c, &kandidat) in kat[i].1.gitter.iter().enumerate() {
                if kandidat.gleich(werte[i]) {
                    continue;
                }
                if max_auswertungen.is_some_and(|m| zaehler >= m) {
                    ende = "max_auswertungen";
                    break;
                }
                let mut probe = werte.clone();
                probe[i] = kandidat;
                let schluessel = schluessel_von(kat, &probe);
                if !gedaechtnis.contains_key(&schluessel) {
                    vorwaermen(
                        &mut auswerten,
                        &mut gedaechtnis,
                        kat,
                        &reihenfolge,
                        &werte,
                        (pos, c),
                        false,
                        max_auswertungen.map(|m| m - zaehler),
                        fenster,
                    );
                }
                let wert = gedaechtnis[&schluessel].clone()?;
                verlauf.push((abweichend_von(kat, &probe), wert));
                zaehler += 1;
                if let Some(w) = wert
                    && beste.is_none_or(|b| w > b + 1e-12)
                {
                    beste = Some(w);
                    werte = probe;
                    besser = true;
                }
            }
            if ende != "fertig" {
                break;
            }
        }
        if ende != "fertig" || !besser {
            break;
        }
    }
    let mut werte_aus = abweichend_von(kat, &werte);
    werte_aus.sort_by(|a, b| a.0.cmp(&b.0));
    let abstieg = Abstieg {
        werte: werte_aus,
        ziel_vorher: basis,
        ziel_nachher: beste,
        auswertungen: zaehler,
        ende,
    };
    Ok(Verlauf {
        abstieg,
        auswertungen: verlauf,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wert(a: &Abstieg, name: &str) -> Option<Zahl> {
        a.werte.iter().find(|(n, _)| n == name).map(|(_, w)| *w)
    }

    #[test]
    fn katalog_enthaelt_k1_und_k2_mit_python_typen() {
        let k = katalog_k1_k2(&["K1", "K2", "A2"]);
        assert_eq!(k.len(), 9);
        assert_eq!(k[0].0, "K1_MOJIBAKE_MIN");
        assert_eq!(
            k[0].1.gitter,
            [Zahl::Int(1), Zahl::Int(2), Zahl::Int(3), Zahl::Int(4)]
        );
        assert_eq!(k[8].0, "K2_SIGMA");
        assert_eq!(k[4].0, "K1_KOPFZEILE_ANTEIL");
        assert_eq!(
            k[4].1.gitter,
            [0.075, 0.1125, 0.15, 0.225, 0.3].map(Zahl::Float)
        );
        assert_eq!(k[6].1.gitter.last(), Some(&Zahl::Float(1.0)));
        assert_eq!(katalog_k1_k2(&["K2"]).len(), 1);
        assert!(katalog_k1_k2(&["A2"]).is_empty());
    }

    #[test]
    fn abstieg_findet_gitterwerte_und_zaehlt_auswertungen() {
        let kat = katalog_k1_k2(&["K1", "K2"]);
        // Ziel: nahe an K2_SIGMA = 4 und K1_MOJIBAKE_MIN = 3, sonst Standard.
        let ziel = |abw: &[(String, Zahl)]| {
            let hole = |n: &str, std: f64| {
                abw.iter()
                    .find(|(k, _)| k == n)
                    .map_or(std, |(_, w)| w.als_f64())
            };
            let sigma = (hole("K2_SIGMA", 3.0) - 4.0).abs();
            let mojibake = (hole("K1_MOJIBAKE_MIN", 2.0) - 3.0).abs();
            Ok(Some(-(sigma + mojibake)))
        };
        let a = optimiere(ziel, &kat, 1, None).unwrap();
        assert_eq!(wert(&a, "K2_SIGMA"), Some(Zahl::Float(4.0)));
        assert_eq!(wert(&a, "K1_MOJIBAKE_MIN"), Some(Zahl::Int(3)));
        assert_eq!(
            (a.ziel_vorher, a.ziel_nachher, a.ende),
            (Some(-2.0), Some(0.0), "fertig")
        );
        let alle: usize = kat.iter().map(|(_, e)| e.gitter.len() - 1).sum();
        assert_eq!(a.auswertungen, 1 + alle);
        let begrenzt = optimiere(ziel, &kat, 1, Some(4)).unwrap();
        assert_eq!(
            (begrenzt.ende, begrenzt.auswertungen),
            ("max_auswertungen", 4)
        );
    }

    #[test]
    fn gleichstand_und_fehler() {
        let kat = katalog_k1_k2(&["K2"]);
        let a = optimiere(|_| Ok(Some(1.0)), &kat, 3, None).unwrap();
        assert!(a.werte.is_empty());
        assert_eq!(a.ende, "fertig");
        let keine = optimiere(|_| Ok(None), &kat, 1, None).unwrap();
        assert_eq!((keine.ziel_vorher, keine.ziel_nachher), (None, None));
        assert!(optimiere(|_| Ok(Some(0.0)), &Katalog::new(), 1, None).is_err());
        assert!(optimiere(|_| Err(Fehler::neu("x")), &kat, 1, None).is_err());
    }

    fn je_probe(
        ziel: impl Fn(&[(String, Zahl)]) -> Ergebnis<Option<f64>>,
    ) -> impl FnMut(&[Vec<(String, Zahl)>]) -> Ergebnisse {
        move |proben| proben.iter().map(|p| ziel(p)).collect()
    }

    /// Gekoppelte Zielfunktion mit mehreren Verbesserungen über die Schwellen hinweg.
    fn gekoppelt(abw: &[(String, Zahl)]) -> Ergebnis<Option<f64>> {
        let hole = |n: &str, std: f64| {
            abw.iter()
                .find(|(k, _)| k == n)
                .map_or(std, |(_, w)| w.als_f64())
        };
        let summe = hole("K2_SIGMA", 3.0) * 1.7
            + hole("K1_MOJIBAKE_MIN", 2.0) * 0.9
            + hole("K1_KOPFZEILE_ANTEIL", 0.15) * 3.1;
        Ok(Some(
            -(summe - 9.3).powi(2) - 0.01 * hole("K1_TABELLE_LEER", 0.5),
        ))
    }

    #[test]
    fn voraus_suche_gleicht_der_einzelnen_suche_fuer_jedes_fenster() {
        let kat = katalog_k1_k2(&["K1", "K2"]);
        for (durchgaenge, maximum) in [
            (1, None),
            (3, None),
            (2, Some(1)),
            (2, Some(9)),
            (4, Some(40)),
        ] {
            let soll = optimiere(gekoppelt, &kat, durchgaenge, maximum).unwrap();
            for fenster in [1, 2, 5, 16, 100] {
                let v = optimiere_voraus(je_probe(gekoppelt), &kat, durchgaenge, maximum, fenster)
                    .unwrap();
                assert_eq!(v.abstieg, soll, "Fenster {fenster}, Maximum {maximum:?}");
                assert_eq!(v.auswertungen.len(), soll.auswertungen);
                assert_eq!(v.auswertungen[0], (Vec::new(), soll.ziel_vorher));
            }
        }
    }

    #[test]
    fn voraus_suche_meldet_fehler_erst_wenn_die_suche_sie_braucht() {
        let kat = katalog_k1_k2(&["K2"]);
        let schlecht = |abw: &[(String, Zahl)]| {
            if abw.iter().any(|(_, w)| w.gleich(Zahl::Float(5.0))) {
                Err(Fehler::neu("x"))
            } else {
                Ok(Some(1.0))
            }
        };
        assert!(optimiere_voraus(je_probe(schlecht), &kat, 1, None, 8).is_err());
        let begrenzt = optimiere_voraus(je_probe(schlecht), &kat, 1, Some(4), 8).unwrap();
        assert_eq!(
            (begrenzt.abstieg.ende, begrenzt.abstieg.auswertungen),
            ("max_auswertungen", 4)
        );
        assert!(optimiere_voraus(je_probe(schlecht), &Katalog::new(), 1, None, 8).is_err());
    }
}
