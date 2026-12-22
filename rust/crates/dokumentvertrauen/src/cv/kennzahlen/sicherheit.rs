//! `v25_cv.sicherheit(rows, vorh, basis)` (harte Zulassung) und `v25_cv._kennzahlen(rows, vorh, kandidaten,
//! basis)` (alle Kennzahlen einer Variante für eine Zeilenmenge).

use std::collections::HashSet;

use super::aktionen::aktions_kennzahlen;
use super::kandidaten::kandidaten_recall;
use super::klassen::klassen_je_speicher;
use super::{Vorhersagen, Zeile, ganz, text};
use crate::ml::KLASSEN;
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

fn aktion_von<'a>(vorh: &'a Vorhersagen, z: &Zeile) -> Ergebnis<&'a str> {
    vorh.get(&z.chunk_id)
        .map(|v| v.aktion.as_str())
        .ok_or_else(|| Fehler::neu(format!("KeyError: {}", z.chunk_id)))
}

/// `sicherheit(rows, vorh, basis)`: keine Fehlentfernung, keine häufigere Aktion `keine` bei problematischen
/// Zeilen, Recall Mensch mindestens wie die Basis. Fehlende Vorhersagen sind ein Fehler wie in Python.
pub fn sicherheit(zeilen: &[&Zeile], vorh: &Vorhersagen, basis: &Vorhersagen) -> Ergebnis<Wert> {
    let aktionen = aktions_kennzahlen(zeilen, vorh);
    let ausgangswerte = aktions_kennzahlen(zeilen, basis);
    let mut je = Vec::new();
    for k in KLASSEN.iter().filter(|k| **k != "ok") {
        let (mut b, mut v) = (0_usize, 0_usize);
        for z in zeilen.iter().filter(|z| z.klasse == *k) {
            b += usize::from(aktion_von(basis, z)? == "keine");
            v += usize::from(aktion_von(vorh, z)? == "keine");
        }
        je.push((*k, b, v));
    }
    // `all(...)` bricht beim ersten Widerspruch ab; spätere Zeilen werden dann nicht mehr gelesen.
    let mut mensch_ok = true;
    for z in zeilen {
        if z.aktion_erwartet.as_deref() == Some("mensch")
            && aktion_von(basis, z)? == "mensch"
            && aktion_von(vorh, z)? != "mensch"
        {
            mensch_ok = false;
            break;
        }
    }
    let nicht_passiv = je.iter().all(|(_, b, v)| v <= b);
    let optional = |x: Option<f64>| x.map_or(Wert::Null, Wert::Float);
    let keine = je
        .iter()
        .map(|(k, b, v)| {
            (
                text(k),
                Wert::abbild([("basis", ganz(*b)), ("variante", ganz(*v))]),
            )
        })
        .collect();
    Ok(Wert::abbild([
        ("entfernt_falsch", ganz(aktionen.entfernt_falsch)),
        ("keine_problematisch", Wert::Abbild(keine)),
        ("mensch_recall", optional(aktionen.mensch_recall())),
        (
            "basis_mensch_recall",
            optional(ausgangswerte.mensch_recall()),
        ),
        ("mensch_nicht_schlechter", Wert::Bool(mensch_ok)),
        ("keine_nicht_haeufiger", Wert::Bool(nicht_passiv)),
        (
            "zulaessig",
            Wert::Bool(aktionen.entfernt_falsch == 0 && mensch_ok && nicht_passiv),
        ),
    ]))
}

/// `_kennzahlen(rows, vorh, kandidaten, basis)`; `kandidaten` sind die Paare `(a, b)` der Variante.
pub fn kennzahlen(
    zeilen: &[&Zeile],
    vorh: &Vorhersagen,
    kandidaten: &[(&str, &str)],
    basis: &Vorhersagen,
) -> Ergebnis<Wert> {
    let primaer: Vec<&Zeile> = zeilen
        .iter()
        .copied()
        .filter(|z| z.rolle == "primaer")
        .collect();
    let familien: HashSet<&str> = zeilen.iter().map(|z| z.gruppe.as_str()).collect();
    Ok(Wert::abbild([
        ("zeilen", ganz(zeilen.len())),
        ("primaer", ganz(primaer.len())),
        ("familien", ganz(familien.len())),
        ("klassen", klassen_je_speicher(&primaer, vorh)),
        ("alle_zeilen", klassen_je_speicher(zeilen, vorh)),
        ("aktionen", aktions_kennzahlen(zeilen, vorh).als_wert(false)),
        ("kandidaten", kandidaten_recall(zeilen, kandidaten)?),
        ("sicherheit", sicherheit(zeilen, vorh, basis)?),
    ]))
}

#[cfg(test)]
mod tests {
    use super::super::testdaten::{satz, vorhersage};
    use super::*;

    #[test]
    fn sicherheit_prueft_fehlentfernung_passivitaet_und_mensch() {
        let (zeilen, vorh, basis) = satz();
        let refs: Vec<&Zeile> = zeilen.iter().collect();
        let w = sicherheit(&refs, &vorh, &basis).unwrap();
        // d#0 wird fälschlich entfernt; die Basis gibt überall `keine`, die Variante nicht.
        assert_eq!(w.feld("entfernt_falsch"), Some(&Wert::Int(1)));
        assert_eq!(w.feld("zulaessig"), Some(&Wert::Bool(false)));
        assert_eq!(w.feld("mensch_nicht_schlechter"), Some(&Wert::Bool(true)));
        assert_eq!(w.feld("keine_nicht_haeufiger"), Some(&Wert::Bool(true)));
        assert_eq!(w.feld("basis_mensch_recall"), Some(&Wert::Float(0.0)));
        let je = w.feld("keine_problematisch").unwrap();
        let namen: Vec<&str> = match je {
            Wert::Abbild(p) => p.iter().filter_map(|(k, _)| k.als_text()).collect(),
            _ => Vec::new(),
        };
        assert_eq!(
            namen,
            [
                "duplikat",
                "generiert",
                "konflikt",
                "konvertierung_schlecht",
                "veraltet"
            ]
        );
        // Mit der Variante als Basis ist alles zulässig, solange nichts entfernt wird.
        let gleich = sicherheit(&refs, &basis, &basis).unwrap();
        assert_eq!(gleich.feld("zulaessig"), Some(&Wert::Bool(true)));
    }

    #[test]
    fn fehlende_vorhersagen_sind_ein_fehler_ausser_nach_dem_ersten_widerspruch() {
        let (zeilen, vorh, basis) = satz();
        let refs: Vec<&Zeile> = zeilen.iter().collect();
        let mut luecke = vorh.clone();
        luecke.remove("a.md#1");
        assert!(sicherheit(&refs, &luecke, &basis).is_err());
        // Menschzeile c#0: Basis `mensch`, Variante `keine`; die Variante ist dort schlechter als die Basis.
        let mut basis_mensch = basis.clone();
        basis_mensch.insert("c.md#0".to_owned(), vorhersage("ok", "mensch"));
        let mut anders = vorh.clone();
        anders.insert("c.md#0".to_owned(), vorhersage("ok", "keine"));
        let w = sicherheit(&refs, &anders, &basis_mensch).unwrap();
        assert_eq!(w.feld("mensch_nicht_schlechter"), Some(&Wert::Bool(false)));
    }

    #[test]
    fn kennzahlen_fasst_alle_teile_in_der_reihenfolge_von_python_zusammen() {
        let (zeilen, vorh, basis) = satz();
        let refs: Vec<&Zeile> = zeilen.iter().collect();
        let w = kennzahlen(&refs, &vorh, &[("a.md#0", "c.md#0")], &basis).unwrap();
        let Wert::Abbild(paare) = &w else {
            panic!("Abbild erwartet")
        };
        let namen: Vec<&str> = paare.iter().filter_map(|(k, _)| k.als_text()).collect();
        assert_eq!(
            namen,
            [
                "zeilen",
                "primaer",
                "familien",
                "klassen",
                "alle_zeilen",
                "aktionen",
                "kandidaten",
                "sicherheit"
            ]
        );
        assert_eq!(w.feld("primaer"), Some(&Wert::Int(4)));
        assert_eq!(w.feld("familien"), Some(&Wert::Int(2)));
        assert!(
            w.feld("aktionen")
                .and_then(|a| a.feld("falsch_entfernt_ids"))
                .is_none()
        );
    }
}
