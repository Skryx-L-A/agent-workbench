//! `v26_cv._klassenaktionen(rows, vorhersagen)` und `v26_cv.quellenkonfusion(rows, vorhersagen, gewaehlt,
//! zuordnung, referenz)` mit `v26_diagnose.zelle`.

use std::collections::HashMap;

use super::aktionen::aktions_kennzahlen;
use super::{Varianten, Vorhersagen, Zeile, ganz, text, variante};
use crate::cv::datei_von;
use crate::cv::folds::Zuordnung;
use crate::ml::KLASSEN;
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

/// `v26_diagnose.QUELLEN`: `sorted(QUELLEN_SOLL)` der Testsuite.
pub const QUELLEN: [&str; 4] = ["fiktiv", "intern", "bench", "wiki"];
/// `v26_diagnose.ROLLEN`.
pub const ROLLEN: [&str; 2] = ["primaer", "nicht_primaer"];
/// `v26_diagnose.VORHERSAGEN`: `KLASSEN + ("unklar",)`.
pub const VORHERSAGEN: [&str; 7] = [
    "duplikat",
    "generiert",
    "konflikt",
    "konvertierung_schlecht",
    "ok",
    "veraltet",
    "unklar",
];
/// `v26_diagnose.MIN_ZELLE`.
pub const MIN_ZELLE: usize = 5;

/// `_klassenaktionen(rows, vorhersagen)`: Aktionskennzahlen je Klasse für alle Zeilen und für Primärzeilen.
pub fn klassenaktionen(zeilen: &[&Zeile], vorh: &Vorhersagen) -> Wert {
    let mut aus = Vec::with_capacity(2);
    for bereich in ["alle_zeilen", "primaer"] {
        let mut je = Vec::with_capacity(KLASSEN.len());
        for klasse in KLASSEN {
            let auswahl: Vec<&Zeile> = zeilen
                .iter()
                .copied()
                .filter(|w| {
                    w.klasse == klasse && (bereich == "alle_zeilen" || w.rolle == "primaer")
                })
                .collect();
            je.push((
                text(klasse),
                aktions_kennzahlen(&auswahl, vorh).als_wert(false),
            ));
        }
        aus.push((text(bereich), Wert::Abbild(je)));
    }
    Wert::Abbild(aus)
}

/// `diag.zelle(n)`: kleine Zellen nur geschützt.
fn zelle(n: usize) -> Wert {
    if n >= MIN_ZELLE { ganz(n) } else { text("<5") }
}

/// `quellenkonfusion(rows, vorhersagen, gewaehlt, zuordnung, referenz=...)`; `gewaehlt` ist `None`,
/// wenn keine Variante gewählt wurde.
pub fn quellenkonfusion(
    zeilen: &[&Zeile],
    vorhersagen: &Varianten,
    gewaehlt: Option<&str>,
    zuordnung: &Zuordnung,
    referenz: &str,
) -> Ergebnis<Wert> {
    let namen: Vec<&str> = match gewaehlt {
        None => vec![referenz],
        Some(g) if g == referenz => vec![referenz],
        Some(g) => vec![referenz, g],
    };
    type Schluessel<'a> = (&'a str, &'a str, &'static str, &'a str, &'a str, &'a str);
    let mut zaehler: HashMap<Schluessel<'_>, usize> = HashMap::new();
    for w in zeilen {
        let quelle = w
            .quelle
            .as_deref()
            .ok_or_else(|| Fehler::neu("KeyError: quelle"))?;
        if !QUELLEN.contains(&quelle) {
            return Err(Fehler::neu("unbekannte Diagnosequelle"));
        }
        let speicher = zuordnung
            .get(datei_von(&w.chunk_id))
            .ok_or_else(|| Fehler::neu("KeyError: Speicherzuordnung"))?;
        let rolle = if w.rolle == "primaer" {
            "primaer"
        } else {
            "nicht_primaer"
        };
        for name in &namen {
            let v = variante(vorhersagen, name)?
                .get(&w.chunk_id)
                .ok_or_else(|| Fehler::neu("KeyError: Vorhersage"))?;
            *zaehler
                .entry((
                    name,
                    speicher,
                    rolle,
                    quelle,
                    w.klasse.as_str(),
                    v.klasse.as_str(),
                ))
                .or_default() += 1;
        }
    }
    let mut aus = Vec::new();
    for name in &namen {
        for speicher in ["rag", "vault"] {
            for rolle in ROLLEN {
                for quelle in QUELLEN {
                    let mut matrix = Vec::with_capacity(KLASSEN.len());
                    for a in KLASSEN {
                        let zeile = VORHERSAGEN
                            .iter()
                            .map(|b| {
                                let n = zaehler
                                    .get(&(*name, speicher, rolle, quelle, a, *b))
                                    .copied()
                                    .unwrap_or(0);
                                (text(b), zelle(n))
                            })
                            .collect();
                        matrix.push((text(a), Wert::Abbild(zeile)));
                    }
                    aus.push(Wert::abbild([
                        ("variante", text(name)),
                        ("speicher", text(speicher)),
                        ("rolle", text(rolle)),
                        ("quelle", text(quelle)),
                        ("matrix", Wert::Abbild(matrix)),
                    ]));
                }
            }
        }
    }
    Ok(Wert::Liste(aus))
}

#[cfg(test)]
mod tests {
    use super::super::testdaten::{satz, vorhersage};
    use super::*;

    #[test]
    fn klassenaktionen_nennt_beide_bereiche_und_alle_klassen() {
        let (zeilen, vorh, _) = satz();
        let refs: Vec<&Zeile> = zeilen.iter().collect();
        let w = klassenaktionen(&refs, &vorh);
        let primaer = w.feld("primaer").unwrap();
        let ok = primaer.feld("ok").unwrap();
        assert_eq!(ok.feld("n"), Some(&Wert::Int(2)));
        assert!(ok.feld("falsch_entfernt_ids").is_none());
        assert_eq!(
            w.feld("alle_zeilen")
                .and_then(|a| a.feld("generiert"))
                .and_then(|g| g.feld("n")),
            Some(&Wert::Int(1))
        );
        assert_eq!(
            primaer.feld("generiert").and_then(|g| g.feld("n")),
            Some(&Wert::Int(0))
        );
    }

    #[test]
    fn quellenkonfusion_schuetzt_kleine_zellen_und_prueft_quellen() {
        let (zeilen, vorh, basis) = satz();
        let refs: Vec<&Zeile> = zeilen.iter().collect();
        let zuordnung: Zuordnung = ["a.md", "b.md", "c.md", "d.md"]
            .iter()
            .map(|d| ((*d).to_owned(), "rag".to_owned()))
            .collect();
        let varianten: Varianten = vec![("R".to_owned(), vorh), ("basis".to_owned(), basis)];
        let w = quellenkonfusion(&refs, &varianten, Some("basis"), &zuordnung, "R").unwrap();
        let Wert::Liste(eintraege) = &w else {
            panic!("Liste erwartet")
        };
        // Zwei Varianten, zwei Speicher, zwei Rollen, vier Quellen.
        assert_eq!(eintraege.len(), 2 * 2 * 2 * 4);
        let erster = &eintraege[0];
        assert_eq!(erster.feld("variante"), Some(&text("R")));
        let ok_ok = erster
            .feld("matrix")
            .and_then(|m| m.feld("ok"))
            .and_then(|z| z.feld("ok"));
        assert_eq!(ok_ok, Some(&text("<5")));
        let nur = quellenkonfusion(&refs, &varianten, Some("R"), &zuordnung, "R").unwrap();
        assert!(matches!(nur, Wert::Liste(l) if l.len() == 2 * 2 * 4));
        let mut fremd = refs[0].clone();
        fremd.quelle = Some("xyz".to_owned());
        assert!(quellenkonfusion(&[&fremd], &varianten, None, &zuordnung, "R").is_err());
        let mut ohne = refs[0].clone();
        ohne.quelle = None;
        assert!(quellenkonfusion(&[&ohne], &varianten, None, &zuordnung, "R").is_err());
        assert!(quellenkonfusion(&refs, &varianten, Some("fehlt"), &zuordnung, "R").is_err());
        let mut lueckig = varianten.clone();
        lueckig[0]
            .1
            .insert("neu".to_owned(), vorhersage("ok", "keine"));
        assert!(quellenkonfusion(&refs, &lueckig, None, &Zuordnung::new(), "R").is_err());
    }

    #[test]
    fn grosse_zellen_zeigen_die_anzahl() {
        let zeilen: Vec<Zeile> = (0..7)
            .map(|i| {
                super::super::testdaten::zeile(&format!("a.md#{i}"), "f", "ok", "primaer", None)
            })
            .collect();
        let refs: Vec<&Zeile> = zeilen.iter().collect();
        let vorh: Vorhersagen = zeilen
            .iter()
            .map(|z| (z.chunk_id.clone(), vorhersage("ok", "keine")))
            .collect();
        let zuordnung: Zuordnung = [("a.md".to_owned(), "vault".to_owned())]
            .into_iter()
            .collect();
        let w =
            quellenkonfusion(&refs, &vec![("R".to_owned(), vorh)], None, &zuordnung, "R").unwrap();
        let Wert::Liste(l) = &w else {
            panic!("Liste erwartet")
        };
        let eintrag = l
            .iter()
            .find(|e| {
                e.feld("speicher") == Some(&text("vault"))
                    && e.feld("rolle") == Some(&text("primaer"))
                    && e.feld("quelle") == Some(&text("fiktiv"))
            })
            .unwrap();
        assert_eq!(
            eintrag
                .feld("matrix")
                .and_then(|m| m.feld("ok"))
                .and_then(|z| z.feld("ok")),
            Some(&Wert::Int(7))
        );
    }
}
