//! `v27_cv.dokument_sicherheit`, `fehlerarten` und `ansichten`: Kennzahlen je Dokument und Familie.

use std::collections::HashMap;

use super::aktionen::aktions_kennzahlen;
use super::klassen::makro_f1;
use super::{Vorhersagen, Zeile, ganz, text};
use crate::cv::datei_von;
use crate::python::gleitkomma::summe;
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

/// `v27_cv.FEHLER`.
pub const FEHLER: [&str; 3] = [
    "falsche_eskalation",
    "unnoetige_neukonvertierung",
    "problematisch_keine",
];

fn aktion_von<'a>(vorh: &'a Vorhersagen, z: &Zeile) -> Ergebnis<&'a str> {
    vorh.get(&z.chunk_id)
        .map(|v| v.aktion.as_str())
        .ok_or_else(|| Fehler::neu(format!("KeyError: {}", z.chunk_id)))
}

/// Alle Zeilen tragen `keine`; wie `all(...)` bricht der Lauf beim ersten Widerspruch ab.
fn alle_keine(zeilen: &[&Zeile], vorh: &Vorhersagen) -> Ergebnis<bool> {
    for z in zeilen {
        if aktion_von(vorh, z)? != "keine" {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Zeilen je Schlüssel in der Reihenfolge des ersten Auftretens (Einfügereihenfolge eines Python-Dicts).
fn gruppiere<'a>(zeilen: &[&'a Zeile], schluessel: impl Fn(&Zeile) -> &str) -> Vec<Vec<&'a Zeile>> {
    let mut stelle: HashMap<String, usize> = HashMap::new();
    let mut gruppen: Vec<Vec<&Zeile>> = Vec::new();
    for z in zeilen {
        let s = schluessel(z);
        match stelle.get(s) {
            Some(&i) => gruppen[i].push(z),
            None => {
                stelle.insert(s.to_owned(), gruppen.len());
                gruppen.push(vec![z]);
            }
        }
    }
    gruppen
}

/// `dokument_sicherheit(rows, vs, basis)`: Ein problematisches Dokument ist passiv, wenn alle seine Chunks
/// die Aktion `keine` tragen.
pub fn dokument_sicherheit(
    zeilen: &[&Zeile],
    vs: &Vorhersagen,
    basis: &Vorhersagen,
) -> Ergebnis<Wert> {
    let dokumente = gruppiere(zeilen, |z| datei_von(&z.chunk_id));
    let problematisch: Vec<&Vec<&Zeile>> = dokumente
        .iter()
        .filter(|rs| rs.iter().any(|w| w.klasse != "ok"))
        .collect();
    let (mut a, mut b) = (0_usize, 0_usize);
    for rs in &problematisch {
        a += usize::from(alle_keine(rs, basis)?);
    }
    for rs in &problematisch {
        b += usize::from(alle_keine(rs, vs)?);
    }
    Ok(Wert::abbild([
        ("basis", ganz(a)),
        ("variante", ganz(b)),
        ("dokumente", ganz(problematisch.len())),
        ("keine_nicht_haeufiger", Wert::Bool(b <= a)),
    ]))
}

/// `fehlerarten(rows, vs)`: Fehlerzähler beziehen sich auf alle Zeilen.
pub fn fehlerarten(zeilen: &[&Zeile], vs: &Vorhersagen) -> Ergebnis<Wert> {
    let mut zaehler = [0_usize; 3];
    for w in zeilen {
        let aktion = aktion_von(vs, w)?;
        let erwartet = w.aktion_erwartet.as_deref();
        zaehler[0] += usize::from(aktion == "mensch" && erwartet != Some("mensch"));
        zaehler[1] +=
            usize::from(aktion == "neu_konvertieren" && erwartet != Some("neu_konvertieren"));
        zaehler[2] += usize::from(aktion == "keine" && w.klasse != "ok");
    }
    let nenner = zeilen.len();
    let eintraege = FEHLER
        .iter()
        .zip(zaehler)
        .map(|(k, n)| {
            let anteil = if nenner != 0 {
                Wert::Float(n as f64 / nenner as f64)
            } else {
                Wert::Null
            };
            let d = Wert::abbild([
                ("anzahl", ganz(n)),
                ("nenner", ganz(nenner)),
                ("anteil", anteil),
            ]);
            (text(k), d)
        })
        .collect();
    Ok(Wert::Abbild(eintraege))
}

/// `ansichten(rows, vs)`: gleichgewichtete Dokument- und Familienmittel.
pub fn ansichten(zeilen: &[&Zeile], vs: &Vorhersagen) -> Wert {
    let mut ergebnis = Vec::with_capacity(2);
    let ansichten: [(&str, Vec<Vec<&Zeile>>); 2] = [
        ("dokument", gruppiere(zeilen, |z| datei_von(&z.chunk_id))),
        ("familie", gruppiere(zeilen, |z| z.gruppe.as_str())),
    ];
    for (name, gruppen) in ansichten {
        let metriken: Vec<f64> = gruppen.iter().map(|rs| makro_f1(rs, vs)).collect();
        let definiert: Vec<f64> = gruppen
            .iter()
            .filter_map(|rs| aktions_kennzahlen(rs, vs).aktion_uebereinstimmung())
            .collect();
        let mittel = |werte: &[f64]| {
            if werte.is_empty() {
                Wert::Null
            } else {
                Wert::Float(summe(werte.iter().copied()) / werte.len() as f64)
            }
        };
        ergebnis.push((
            text(name),
            Wert::abbild([
                ("einheiten", ganz(gruppen.len())),
                ("makro_f1", mittel(&metriken)),
                ("aktion_nenner", ganz(definiert.len())),
                ("aktion_uebereinstimmung", mittel(&definiert)),
            ]),
        ));
    }
    Wert::Abbild(ergebnis)
}

#[cfg(test)]
mod tests {
    use super::super::testdaten::{satz, vorhersage};
    use super::*;

    #[test]
    fn dokument_sicherheit_zaehlt_passive_problematische_dokumente() {
        let (zeilen, vorh, basis) = satz();
        let refs: Vec<&Zeile> = zeilen.iter().collect();
        // Problematisch: a (veraltet), b (duplikat), c (konflikt, generiert); d ist ok. Basis: alle `keine`.
        let w = dokument_sicherheit(&refs, &vorh, &basis).unwrap();
        assert_eq!(w.feld("dokumente"), Some(&Wert::Int(3)));
        assert_eq!(w.feld("basis"), Some(&Wert::Int(3)));
        // Variante: a#1 trägt `keine`, a#0 ebenfalls; also ist a passiv.
        assert_eq!(w.feld("variante"), Some(&Wert::Int(1)));
        assert_eq!(w.feld("keine_nicht_haeufiger"), Some(&Wert::Bool(true)));
        let umgekehrt = dokument_sicherheit(&refs, &basis, &vorh).unwrap();
        assert_eq!(
            umgekehrt.feld("keine_nicht_haeufiger"),
            Some(&Wert::Bool(false))
        );
        let mut luecke = vorh.clone();
        luecke.remove("b.md#0");
        assert!(dokument_sicherheit(&refs, &luecke, &basis).is_err());
        // Nach dem ersten Widerspruch eines Dokuments wird die Lücke nicht mehr gelesen.
        let mut spaeter = vorh.clone();
        spaeter.insert("c.md#0".to_owned(), vorhersage("ok", "loeschen"));
        spaeter.remove("c.md#1");
        assert!(dokument_sicherheit(&refs, &spaeter, &basis).is_ok());
    }

    #[test]
    fn fehlerarten_zaehlt_ueber_alle_zeilen() {
        let (zeilen, vorh, _) = satz();
        let refs: Vec<&Zeile> = zeilen.iter().collect();
        let w = fehlerarten(&refs, &vorh).unwrap();
        // Eskalation: c#1 (kein `mensch` erwartet). Problematisch ohne Aktion: a#1 (veraltet, `keine`).
        let zahl = |name: &str, feld: &str| w.feld(name).and_then(|d| d.feld(feld)).cloned();
        assert_eq!(zahl("falsche_eskalation", "anzahl"), Some(Wert::Int(1)));
        assert_eq!(
            zahl("unnoetige_neukonvertierung", "anzahl"),
            Some(Wert::Int(0))
        );
        assert_eq!(zahl("problematisch_keine", "anzahl"), Some(Wert::Int(1)));
        assert_eq!(
            zahl("problematisch_keine", "anteil"),
            Some(Wert::Float(1.0 / 6.0))
        );
        let leer = fehlerarten(&[], &vorh).unwrap();
        assert_eq!(
            leer.feld("falsche_eskalation")
                .and_then(|d| d.feld("anteil")),
            Some(&Wert::Null)
        );
        let mut luecke = vorh.clone();
        luecke.remove("a.md#0");
        assert!(fehlerarten(&refs, &luecke).is_err());
    }

    #[test]
    fn ansichten_mitteln_je_dokument_und_familie() {
        let (zeilen, vorh, _) = satz();
        let refs: Vec<&Zeile> = zeilen.iter().collect();
        let w = ansichten(&refs, &vorh);
        assert_eq!(
            w.feld("dokument").and_then(|d| d.feld("einheiten")),
            Some(&Wert::Int(4))
        );
        assert_eq!(
            w.feld("familie").and_then(|d| d.feld("einheiten")),
            Some(&Wert::Int(2))
        );
        // In jedem der vier Dokumente gibt es mindestens eine erwartete Aktion.
        assert_eq!(
            w.feld("dokument").and_then(|d| d.feld("aktion_nenner")),
            Some(&Wert::Int(4))
        );
        let leer = ansichten(&[], &vorh);
        assert_eq!(
            leer.feld("familie").and_then(|d| d.feld("makro_f1")),
            Some(&Wert::Null)
        );
        assert_eq!(
            leer.feld("familie").and_then(|d| d.feld("aktion_nenner")),
            Some(&Wert::Int(0))
        );
    }
}
