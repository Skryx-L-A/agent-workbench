//! Aggregation der CV3-Zeilen auf Werten des Fallformats: `v26_cv._zulaessig`, `v27_cv._erlaubt`,
//! `v27_cv.auswahl` und `v27_cv.schuetze`.
//!
//! Die Zeilen sind verschachtelte Abbilder aus Zählern und Anteilen. Die Funktionen lesen sie wie Python:
//! Ein fehlender Schlüssel oder ein falscher Typ ist ein Fehler, und `and`, `or` und `all` werten träge aus,
//! sodass spätere Felder nur gelesen werden, wenn Python sie auch lesen würde.

use crate::python::gleitkomma::{maximum, summe};
use crate::regeln::dokument::wahr;
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

/// `v27_cv.NAMEN`: der feste Variantenkatalog der CV3.
pub const NAMEN: [&str; 5] = ["basis", "P+S1", "R_safe", "H1_safe", "H2_safe"];
/// `v27_cv.REFERENZEN`.
pub const REFERENZEN: [&str; 3] = ["basis", "P+S1", "R_safe"];
pub const SPEICHER: [&str; 3] = ["rag", "vault", "alle"];

fn fehler(text: &str) -> Fehler {
    Fehler::neu(text.to_owned())
}

/// `d[name]` für ein Abbild mit Text-Schlüsseln; sonst `KeyError` oder `TypeError`.
pub fn schluessel<'a>(d: &'a Wert, name: &str) -> Ergebnis<&'a Wert> {
    match d {
        Wert::Abbild(_) => d
            .feld(name)
            .ok_or_else(|| Fehler::neu(format!("KeyError: {name}"))),
        _ => Err(fehler("TypeError: kein Abbild")),
    }
}

pub fn pfad<'a>(d: &'a Wert, namen: &[&str]) -> Ergebnis<&'a Wert> {
    namen.iter().try_fold(d, |w, n| schluessel(w, n))
}

fn liste(w: &Wert) -> Ergebnis<&[Wert]> {
    match w {
        Wert::Liste(l) => Ok(l),
        _ => Err(fehler("TypeError: keine Liste")),
    }
}

/// Zahl im Sinn von `type(w) in (int, float)` (kein `bool`).
fn zahl_ohne_bool(w: &Wert) -> Option<f64> {
    match w {
        Wert::Int(i) => Some(*i as f64),
        Wert::Float(x) => Some(*x),
        _ => None,
    }
}

/// Zahl für Vergleiche (`bool` zählt wie in Python als `int`).
fn zahl(w: &Wert) -> Ergebnis<f64> {
    match w {
        Wert::Bool(b) => Ok(f64::from(u8::from(*b))),
        w => zahl_ohne_bool(w).ok_or_else(|| fehler("TypeError: Zahl erwartet")),
    }
}

/// `w == 0` in Python.
fn ist_null(w: &Wert) -> bool {
    match w {
        Wert::Int(i) => *i == 0,
        Wert::Float(x) => *x == 0.0,
        Wert::Bool(b) => !*b,
        _ => false,
    }
}

/// `cv2._zulaessig(kennzahlen)`: wahr, wenn die Sicherheitswerte der Zeile die Tore bestehen.
pub fn zulaessig(kennzahlen: &Wert) -> Ergebnis<bool> {
    let sicher = schluessel(kennzahlen, "sicherheit")?;
    let recall = schluessel(sicher, "mensch_recall")?;
    let basis = schluessel(sicher, "basis_mensch_recall")?;
    if !wahr(schluessel(sicher, "zulaessig")?) || !ist_null(schluessel(sicher, "entfernt_falsch")?)
    {
        return Ok(false);
    }
    if matches!(basis, Wert::Null) {
        return Ok(true);
    }
    if matches!(recall, Wert::Null) {
        return Ok(false);
    }
    Ok(zahl(recall)? >= zahl(basis)?)
}

/// `v27_cv._erlaubt(z)`: alle Tore in beiden Speichern, gepoolt und je Fold.
pub fn erlaubt(z: &Wert) -> Ergebnis<bool> {
    for sp in ["rag", "vault"] {
        if !zulaessig(pfad(z, &["kennzahlen", sp])?)? {
            return Ok(false);
        }
        for f in liste(schluessel(z, "fold_ergebnisse")?)? {
            if !zulaessig(pfad(f, &["speicher", sp])?)? {
                return Ok(false);
            }
        }
        if !wahr(pfad(
            z,
            &[
                "dokument_sicherheit",
                sp,
                "gepoolt",
                "keine_nicht_haeufiger",
            ],
        )?) {
            return Ok(false);
        }
        for f in liste(pfad(z, &["dokument_sicherheit", sp, "je_fold"])?)? {
            if !wahr(schluessel(f, "keine_nicht_haeufiger")?) {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

/// `mittel(z, teil, metrik)` aus `auswahl`: Mittel über `rag` und `vault`, `None` bei einem Nicht-Zahlenwert.
fn mittel(z: &Wert, teil: &str, metrik: &str) -> Ergebnis<Option<f64>> {
    let mut werte = [None, None];
    for (i, sp) in ["rag", "vault"].into_iter().enumerate() {
        werte[i] = zahl_ohne_bool(pfad(z, &["kennzahlen", sp, teil, metrik])?);
    }
    Ok(match werte {
        [Some(a), Some(b)] => Some(summe([a, b]) / 2.0),
        _ => None,
    })
}

fn variante_von(z: &Wert) -> Ergebnis<&str> {
    schluessel(z, "variante")?
        .als_text()
        .ok_or_else(|| fehler("Variante ist kein Text"))
}

/// `v27_cv.auswahl(zeilen)`: der gewählte Variantenname oder `None`. `R_safe` ist ein zwingendes Tor;
/// Hybride dürfen die mittlere Aktionsqualität nicht verschlechtern. Ein unvollständiger Katalog ist ein Fehler.
pub fn auswahl(zeilen: &[Wert]) -> Ergebnis<Option<String>> {
    let mut nach: Vec<(&str, &Wert)> = Vec::with_capacity(zeilen.len());
    for z in zeilen {
        let name = variante_von(z)?;
        match nach.iter_mut().find(|(n, _)| *n == name) {
            Some(eintrag) => eintrag.1 = z,
            None => nach.push((name, z)),
        }
    }
    if nach.len() != NAMEN.len()
        || zeilen.len() != NAMEN.len()
        || !NAMEN.iter().all(|n| nach.iter().any(|(m, _)| m == n))
    {
        return Err(fehler("unvollstaendiger CV3-Katalog"));
    }
    let r_safe = nach
        .iter()
        .find(|(n, _)| *n == "R_safe")
        .map(|(_, z)| *z)
        .ok_or_else(|| fehler("R_safe"))?;
    if !erlaubt(r_safe)? {
        return Ok(None);
    }
    let r_aktion = mittel(r_safe, "aktionen", "aktion_uebereinstimmung")?;
    let mut zugelassen: Vec<(&Wert, f64, f64)> = Vec::new();
    for z in zeilen {
        if !erlaubt(z)? {
            continue;
        }
        let Some(makro) = mittel(z, "alle_zeilen", "makro_f1_fest6")? else {
            continue;
        };
        let Some(aktion) = mittel(z, "aktionen", "aktion_uebereinstimmung")? else {
            continue;
        };
        let hybrid = matches!(variante_von(z)?, "H1_safe" | "H2_safe");
        if hybrid && !r_aktion.is_some_and(|r| aktion >= r) {
            continue;
        }
        zugelassen.push((z, makro, aktion));
    }
    let Some(maximum) = maximum(&zugelassen.iter().map(|(_, m, _)| *m).collect::<Vec<_>>()) else {
        return Ok(None);
    };
    let mut beste: Option<(f64, usize, &Wert)> = None;
    for (z, makro, aktion) in &zugelassen {
        if *makro < maximum - 0.005 - 1e-12 {
            continue;
        }
        let name = variante_von(z)?;
        let index = NAMEN
            .iter()
            .position(|n| *n == name)
            .ok_or_else(|| fehler("Variante"))?;
        let schluessel = (-*aktion, index);
        let besser = beste
            .as_ref()
            .is_none_or(|(a, i, _)| schluessel.0 < *a || (schluessel.0 == *a && schluessel.1 < *i));
        if besser {
            beste = Some((schluessel.0, schluessel.1, z));
        }
    }
    beste
        .map(|(_, _, z)| variante_von(z).map(str::to_owned))
        .transpose()
}

/// `v27_cv.schuetze(d)`: unterdrückt kleine Zähler (`int` unter 5) und ihre direkten Ableitungen (Floats und
/// `intervall95` im selben Abbild); Tupel werden zu Listen, feste Kontrollwerte bleiben unberührt.
pub fn schuetze(d: &Wert) -> Wert {
    let klein = |w: &Wert| matches!(w, Wert::Int(i) if *i < 5);
    match d {
        Wert::Abbild(paare) => {
            let klein_da = paare
                .iter()
                .any(|(k, v)| k.als_text() != Some("fold") && klein(v));
            let mut aus: Vec<(Wert, Wert)> = paare
                .iter()
                .map(|(k, v)| (k.clone(), schuetze(v)))
                .collect();
            if klein_da {
                for ((k, original), (_, ziel)) in paare.iter().zip(aus.iter_mut()) {
                    if matches!(original, Wert::Float(_)) || k.als_text() == Some("intervall95") {
                        *ziel = Wert::Text("<5".to_owned());
                    }
                }
            }
            for ((k, original), (_, ziel)) in paare.iter().zip(aus.iter_mut()) {
                if matches!(
                    k.als_text(),
                    Some("fold" | "folds" | "seed" | "bootstrap_seed")
                ) {
                    *ziel = original.clone();
                }
            }
            Wert::Abbild(aus)
        }
        Wert::Liste(l) | Wert::Tupel(l) => Wert::Liste(l.iter().map(schuetze).collect()),
        w if klein(w) => Wert::Text("<5".to_owned()),
        w => w.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sicher(zulaessig: bool, falsch: i64, recall: Wert, basis: Wert) -> Wert {
        Wert::abbild([(
            "sicherheit",
            Wert::abbild([
                ("entfernt_falsch", Wert::Int(falsch)),
                ("mensch_recall", recall),
                ("basis_mensch_recall", basis),
                ("zulaessig", Wert::Bool(zulaessig)),
            ]),
        )])
    }

    fn kennzahlen(makro: f64, aktion: Wert, ok: bool) -> Wert {
        let teil = || {
            Wert::abbild([
                (
                    "alle_zeilen",
                    Wert::abbild([("makro_f1_fest6", Wert::Float(makro))]),
                ),
                (
                    "aktionen",
                    Wert::abbild([("aktion_uebereinstimmung", aktion.clone())]),
                ),
                (
                    "sicherheit",
                    sicher(ok, 0, Wert::Null, Wert::Null)
                        .feld("sicherheit")
                        .unwrap()
                        .clone(),
                ),
            ])
        };
        Wert::abbild([("rag", teil()), ("vault", teil())])
    }

    fn zeile(name: &str, makro: f64, aktion: f64, ok: bool) -> Wert {
        let tor = || Wert::abbild([("keine_nicht_haeufiger", Wert::Bool(true))]);
        let fold = || {
            Wert::abbild([(
                "speicher",
                Wert::abbild([
                    ("rag", sicher(ok, 0, Wert::Null, Wert::Null)),
                    ("vault", sicher(ok, 0, Wert::Null, Wert::Null)),
                ]),
            )])
        };
        let doc = || {
            Wert::abbild([
                ("gepoolt", tor()),
                ("je_fold", Wert::Liste(vec![tor(), tor()])),
            ])
        };
        Wert::abbild([
            ("variante", Wert::Text(name.to_owned())),
            ("kennzahlen", kennzahlen(makro, Wert::Float(aktion), ok)),
            ("fold_ergebnisse", Wert::Liste(vec![fold(), fold()])),
            (
                "dokument_sicherheit",
                Wert::abbild([("rag", doc()), ("vault", doc())]),
            ),
        ])
    }

    fn katalog(werte: [(f64, f64); 5]) -> Vec<Wert> {
        NAMEN
            .iter()
            .zip(werte)
            .map(|(n, (m, a))| zeile(n, m, a, true))
            .collect()
    }

    #[test]
    fn zulaessig_folgt_den_tor_regeln() {
        let w = |z, f, r, b| zulaessig(&sicher(z, f, r, b)).unwrap();
        assert!(w(true, 0, Wert::Null, Wert::Null));
        assert!(w(true, 0, Wert::Float(0.5), Wert::Float(0.5)));
        assert!(!w(true, 0, Wert::Float(0.4), Wert::Float(0.5)));
        assert!(!w(true, 0, Wert::Null, Wert::Float(0.5)));
        assert!(!w(true, 1, Wert::Null, Wert::Null));
        assert!(!w(false, 0, Wert::Null, Wert::Null));
        assert!(w(true, 0, Wert::Int(1), Wert::Float(0.5)));
        assert!(zulaessig(&Wert::Int(1)).is_err());
        assert!(
            zulaessig(&sicher(
                true,
                0,
                Wert::Text("x".to_owned()),
                Wert::Float(0.5)
            ))
            .is_err()
        );
    }

    #[test]
    fn auswahl_nimmt_das_beste_makro_und_bei_gleichstand_die_aktion_und_den_rang() {
        // Reihenfolge: basis, P+S1, R_safe, H1_safe, H2_safe.
        let z = katalog([
            (0.60, 0.5),
            (0.62, 0.5),
            (0.70, 0.6),
            (0.80, 0.7),
            (0.78, 0.9),
        ]);
        assert_eq!(auswahl(&z).unwrap().as_deref(), Some("H1_safe"));
        // H1 und H2 innerhalb von 0,5 Pp: die höhere Aktionsübereinstimmung (H2) gewinnt.
        let z = katalog([
            (0.60, 0.5),
            (0.62, 0.5),
            (0.70, 0.6),
            (0.800, 0.7),
            (0.797, 0.9),
        ]);
        assert_eq!(auswahl(&z).unwrap().as_deref(), Some("H2_safe"));
        // Hybride unter der Aktionsübereinstimmung von R_safe fallen heraus.
        let z = katalog([
            (0.60, 0.5),
            (0.62, 0.5),
            (0.70, 0.6),
            (0.80, 0.5),
            (0.78, 0.55),
        ]);
        assert_eq!(auswahl(&z).unwrap().as_deref(), Some("R_safe"));
        // Gleichstand in Makro und Aktion: der kleinere Katalograng.
        let z = katalog([
            (0.70, 0.6),
            (0.70, 0.6),
            (0.70, 0.6),
            (0.50, 0.9),
            (0.50, 0.9),
        ]);
        assert_eq!(auswahl(&z).unwrap().as_deref(), Some("basis"));
    }

    #[test]
    fn auswahl_ohne_zulaessiges_r_safe_oder_mit_unvollstaendigem_katalog() {
        let mut z = katalog([(0.6, 0.5), (0.6, 0.5), (0.7, 0.6), (0.8, 0.7), (0.8, 0.7)]);
        z[2] = zeile("R_safe", 0.7, 0.6, false);
        assert_eq!(auswahl(&z).unwrap(), None);
        let mut kurz = katalog([(0.6, 0.5); 5]);
        kurz.pop();
        assert!(auswahl(&kurz).is_err());
        let mut doppelt = katalog([(0.6, 0.5); 5]);
        doppelt[4] = zeile("basis", 0.6, 0.5, true);
        assert!(auswahl(&doppelt).is_err());
    }

    #[test]
    fn auswahl_ueberspringt_zeilen_ohne_zahlenwert() {
        let mut z = katalog([
            (0.6, 0.5),
            (0.62, 0.5),
            (0.70, 0.6),
            (0.8, 0.7),
            (0.78, 0.9),
        ]);
        let Wert::Abbild(paare) = &mut z[3] else {
            panic!("Abbild erwartet")
        };
        paare[1].1 = kennzahlen(0.8, Wert::Null, true);
        assert_eq!(auswahl(&z).unwrap().as_deref(), Some("H2_safe"));
    }

    #[test]
    fn schuetze_ersetzt_kleine_zaehler_und_ihre_ableitungen() {
        let d = Wert::abbild([
            ("a", Wert::Int(3)),
            ("b", Wert::Float(0.5)),
            ("c", Wert::Int(7)),
            ("fold", Wert::Int(2)),
            (
                "intervall95",
                Wert::Liste(vec![Wert::Float(0.1), Wert::Float(0.2)]),
            ),
            ("t", Wert::Bool(true)),
        ]);
        let s = schuetze(&d);
        let lt = || Wert::Text("<5".to_owned());
        assert_eq!(s.feld("a"), Some(&lt()));
        assert_eq!(s.feld("b"), Some(&lt()));
        assert_eq!(s.feld("c"), Some(&Wert::Int(7)));
        assert_eq!(s.feld("fold"), Some(&Wert::Int(2)));
        assert_eq!(s.feld("intervall95"), Some(&lt()));
        assert_eq!(s.feld("t"), Some(&Wert::Bool(true)));
        // Ohne kleinen Zähler bleibt alles; ein `fold` unter 5 zählt nicht als klein.
        let ruhig = Wert::abbild([
            ("fold", Wert::Int(1)),
            ("x", Wert::Float(0.5)),
            ("n", Wert::Int(9)),
        ]);
        assert_eq!(schuetze(&ruhig), ruhig);
        let liste = Wert::Tupel(vec![
            Wert::Int(4),
            Wert::Int(5),
            Wert::Tupel(vec![Wert::Int(-1)]),
        ]);
        assert_eq!(
            schuetze(&liste),
            Wert::Liste(vec![lt(), Wert::Int(5), Wert::Liste(vec![lt()])])
        );
        let seed = Wert::abbild([
            ("seed", Wert::Int(3)),
            ("k", Wert::Int(1)),
            ("f", Wert::Float(2.0)),
        ]);
        let s = schuetze(&seed);
        assert_eq!(
            (s.feld("seed"), s.feld("k"), s.feld("f")),
            (Some(&Wert::Int(3)), Some(&lt()), Some(&lt()))
        );
    }
}
