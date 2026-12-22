//! Familien-Folds (`v25_cv.familien_folds`), Partition (`v27_cv._partition`) und die Speicherzeilen aus
//! `v27_cv._messe_speicher`.

use std::collections::{BTreeSet, HashMap, HashSet};

use super::datei_von;
use super::zufall::Zufall;
use crate::ml::klasse_index;
use crate::regeln::dokument::Dokument;
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

pub const FOLDS: usize = 5;
pub const SEED: i64 = 20_261_124;
pub const BOOTSTRAP_SEED: i64 = 20_261_125;
pub const SPLITS: [&str; 3] = ["kalibrierung", "dev", "test"];
/// Namen der drei Teile einer Partition in der Reihenfolge von `_partition`.
pub const TEILE: [&str; 3] = ["fit", "kal", "test"];

/// Eine Goldzeile (`wahrheit.jsonl`) mit den Feldern, die die CV-Blätter lesen.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Zeile {
    pub chunk_id: String,
    pub gruppe: String,
    pub klasse: String,
    pub rolle: String,
    pub split: String,
    pub bezug: Vec<String>,
    pub aktion_erwartet: Option<String>,
    /// Das Feld `szenario_id` ist vorhanden (`hybrid_qualitaet.gold_paare` liest es mit `[]`).
    pub szenario_vorhanden: bool,
    /// Generatorquelle (`v26_cv.quellenkonfusion`); fehlt das Feld oder ist es kein Text, bleibt es leer.
    pub quelle: Option<String>,
}

/// Ein Dokument des Bestands mit seinen Chunk-IDs.
#[derive(Debug, Clone, PartialEq)]
pub struct Datei {
    pub name: String,
    pub chunk_ids: Vec<String>,
}

fn text(wert: &Wert, name: &str) -> Ergebnis<String> {
    wert.feld(name)
        .and_then(Wert::als_text)
        .map(str::to_owned)
        .ok_or_else(|| Fehler::neu(format!("Goldzeile: Text {name} fehlt")))
}

impl Zeile {
    pub fn aus_wert(wert: &Wert) -> Ergebnis<Zeile> {
        let bezug = match wert.feld("bezug") {
            None => Vec::new(),
            Some(liste) => liste
                .als_liste()
                .ok_or_else(|| Fehler::neu("Goldzeile: bezug muss eine Liste sein"))?
                .iter()
                .map(|b| {
                    b.als_text()
                        .map(str::to_owned)
                        .ok_or_else(|| Fehler::neu("Goldzeile: bezug enthält Nicht-Text"))
                })
                .collect::<Ergebnis<_>>()?,
        };
        let aktion_erwartet = match wert.feld("aktion_erwartet") {
            None | Some(Wert::Null) => None,
            Some(Wert::Text(t)) => Some(t.clone()),
            Some(_) => return Err(Fehler::neu("Goldzeile: aktion_erwartet muss Text sein")),
        };
        Ok(Zeile {
            chunk_id: text(wert, "chunk_id")?,
            gruppe: text(wert, "gruppe")?,
            klasse: text(wert, "klasse")?,
            rolle: text(wert, "rolle")?,
            split: text(wert, "split")?,
            bezug,
            aktion_erwartet,
            szenario_vorhanden: wert.feld("szenario_id").is_some(),
            quelle: wert
                .feld("quelle")
                .and_then(Wert::als_text)
                .map(str::to_owned),
        })
    }

    pub fn liste_aus_wert(wert: &Wert) -> Ergebnis<Vec<Zeile>> {
        wert.als_liste()
            .ok_or_else(|| Fehler::neu("wahrheit muss eine Liste sein"))?
            .iter()
            .map(Zeile::aus_wert)
            .collect()
    }
}

impl Datei {
    /// `{"datei": name, "chunks": [chunk_id, ...]}`; die Chunks dürfen auch Abbilder mit `chunk_id` sein.
    pub fn aus_wert(wert: &Wert) -> Ergebnis<Datei> {
        let chunks = wert
            .feld("chunks")
            .and_then(Wert::als_liste)
            .ok_or_else(|| Fehler::neu("Bestand: chunks fehlen"))?;
        let chunk_ids = chunks
            .iter()
            .map(|c| match c {
                Wert::Text(t) => Ok(t.clone()),
                abbild => text(abbild, "chunk_id"),
            })
            .collect::<Ergebnis<_>>()?;
        Ok(Datei {
            name: text(wert, "datei")?,
            chunk_ids,
        })
    }

    pub fn liste_aus_wert(wert: &Wert) -> Ergebnis<Vec<Datei>> {
        wert.als_liste()
            .ok_or_else(|| Fehler::neu("Bestand muss eine Liste sein"))?
            .iter()
            .map(Datei::aus_wert)
            .collect()
    }

    pub fn aus_dokument(dokument: &Dokument) -> Datei {
        Datei {
            name: dokument.datei.clone(),
            chunk_ids: dokument.chunks.iter().map(|c| c.chunk_id.clone()).collect(),
        }
    }
}

/// Zuordnung `datei -> "rag" | "vault"` aus dem Asset `zuordnung`.
pub type Zuordnung = HashMap<String, String>;

pub fn zuordnung_aus_wert(wert: &Wert) -> Ergebnis<Zuordnung> {
    let Wert::Abbild(paare) = wert else {
        return Err(Fehler::neu("zuordnung muss ein Abbild sein"));
    };
    paare
        .iter()
        .map(|(k, v)| match (k.als_text(), v.als_text()) {
            (Some(k), Some(v)) => Ok((k.to_owned(), v.to_owned())),
            _ => Err(Fehler::neu("zuordnung: Text erwartet")),
        })
        .collect()
}

/// `familien_folds(rows, dokumente, seed)`: Familie und Fold in der gemischten Reihenfolge von Python.
pub fn familien_folds(
    zeilen: &[Zeile],
    bestand: &[Datei],
    seed: i64,
) -> Ergebnis<Vec<(String, usize)>> {
    let ids: Vec<&str> = zeilen.iter().map(|z| z.chunk_id.as_str()).collect();
    let id_menge: HashSet<&str> = ids.iter().copied().collect();
    let chunks: HashSet<&str> = bestand
        .iter()
        .flat_map(|d| d.chunk_ids.iter().map(String::as_str))
        .collect();
    if id_menge.len() != ids.len() || id_menge != chunks {
        return Err(Fehler::neu("Gold und Bestand passen nicht eins zu eins"));
    }
    let gruppe: HashMap<&str, &str> = zeilen
        .iter()
        .map(|z| (z.chunk_id.as_str(), z.gruppe.as_str()))
        .collect();
    let mut dateien: HashMap<&str, BTreeSet<&str>> = HashMap::new();
    for w in zeilen {
        if !SPLITS.contains(&w.split.as_str()) || klasse_index(&w.klasse).is_none() {
            return Err(Fehler::neu("ungueltiger Entwicklungsbestand"));
        }
        dateien
            .entry(datei_von(&w.chunk_id))
            .or_default()
            .insert(&w.gruppe);
        if w.bezug
            .iter()
            .any(|b| gruppe.get(b.as_str()) != Some(&w.gruppe.as_str()))
        {
            return Err(Fehler::neu(
                "Goldbeziehung ueberschreitet Familie oder Bestand",
            ));
        }
    }
    if dateien.values().any(|gs| gs.len() != 1) {
        return Err(Fehler::neu("Dokument gehoert mehreren Familien"));
    }
    let mut familien: Vec<&str> = gruppe
        .values()
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if familien.len() < FOLDS {
        return Err(Fehler::neu("weniger als fuenf Familien"));
    }
    Zufall::aus_int(seed).shuffle(&mut familien);
    Ok(familien
        .into_iter()
        .enumerate()
        .map(|(i, g)| (g.to_owned(), i % FOLDS))
        .collect())
}

/// Fold je Familie als Nachschlagetabelle.
pub fn faltung(folds: &[(String, usize)]) -> HashMap<String, usize> {
    folds.iter().cloned().collect()
}

/// Ein Teil der Partition: Positionen in `zeilen` und in `bestand`, jeweils in der Reihenfolge der Quelle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Teil {
    pub zeilen: Vec<usize>,
    pub dokumente: Vec<usize>,
}

/// `_partition(fold, folds, wahrheit, dokumente)`: `fit`, `kal` und `test`.
pub fn partition(
    fold: i64,
    folds: &HashMap<String, usize>,
    zeilen: &[Zeile],
    bestand: &[Datei],
) -> Ergebnis<[Teil; 3]> {
    let kal = (fold + 1).rem_euclid(FOLDS as i64);
    let bedingungen: [&dyn Fn(i64) -> bool; 3] =
        [&|f| f != fold && f != kal, &|f| f == kal, &|f| f == fold];
    let mut faelle = Vec::with_capacity(zeilen.len());
    for w in zeilen {
        let f = folds
            .get(&w.gruppe)
            .ok_or_else(|| Fehler::neu("Familie ohne Fold"))?;
        faelle.push(*f as i64);
    }
    let teil = |bedingung: &dyn Fn(i64) -> bool| {
        let zeilen_idx: Vec<usize> = (0..zeilen.len())
            .filter(|&i| bedingung(faelle[i]))
            .collect();
        let dateien: HashSet<&str> = zeilen_idx
            .iter()
            .map(|&i| datei_von(&zeilen[i].chunk_id))
            .collect();
        let dokumente = (0..bestand.len())
            .filter(|&i| dateien.contains(bestand[i].name.as_str()))
            .collect();
        Teil {
            zeilen: zeilen_idx,
            dokumente,
        }
    };
    Ok([
        teil(bedingungen[0]),
        teil(bedingungen[1]),
        teil(bedingungen[2]),
    ])
}

/// Die Zeilen eines Teils, die zum Speicher `speicher` gehören (`zuordnung[datei] == speicher`).
pub fn speicher_zeilen(
    zeilen: &[Zeile],
    auswahl: &[usize],
    zuordnung: &Zuordnung,
    speicher: &str,
) -> Ergebnis<Vec<usize>> {
    let mut aus = Vec::new();
    for &i in auswahl {
        let datei = datei_von(&zeilen[i].chunk_id);
        let sp = zuordnung
            .get(datei)
            .ok_or_else(|| Fehler::neu("Datei ohne Speicherzuordnung"))?;
        if sp == speicher {
            aus.push(i);
        }
    }
    Ok(aus)
}

/// Die Speicherzeilen aller drei Teile; ein leerer Teil oder einer ohne Primärzeile ist wie in Python ein Fehler.
pub fn speicher_teile(
    zeilen: &[Zeile],
    teile: &[Teil; 3],
    zuordnung: &Zuordnung,
    speicher: &str,
) -> Ergebnis<[Vec<usize>; 3]> {
    let mut aus: [Vec<usize>; 3] = Default::default();
    for (ziel, teil) in aus.iter_mut().zip(teile) {
        *ziel = speicher_zeilen(zeilen, &teil.zeilen, zuordnung, speicher)?;
    }
    if aus
        .iter()
        .any(|rs| rs.is_empty() || !rs.iter().any(|&i| zeilen[i].rolle == "primaer"))
    {
        return Err(Fehler::neu("Fold ohne Primaerfaelle"));
    }
    Ok(aus)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zeile(id: &str, gruppe: &str) -> Zeile {
        Zeile {
            chunk_id: id.to_owned(),
            gruppe: gruppe.to_owned(),
            klasse: "ok".to_owned(),
            rolle: "primaer".to_owned(),
            split: "dev".to_owned(),
            ..Zeile::default()
        }
    }

    fn bestand(zeilen: &[Zeile]) -> Vec<Datei> {
        zeilen
            .iter()
            .map(|z| Datei {
                name: datei_von(&z.chunk_id).to_owned(),
                chunk_ids: vec![z.chunk_id.clone()],
            })
            .collect()
    }

    fn zwoelf() -> Vec<Zeile> {
        (0..12)
            .map(|i| zeile(&format!("d{i}.md#0"), &format!("g{:02}", i / 2)))
            .collect()
    }

    #[test]
    fn folds_verteilen_familien_reihum_und_sind_deterministisch() {
        let zeilen = zwoelf();
        let b = bestand(&zeilen);
        let a = familien_folds(&zeilen, &b, SEED).unwrap();
        assert_eq!(a.len(), 6);
        assert_eq!(a, familien_folds(&zeilen, &b, SEED).unwrap());
        assert_eq!(
            a.iter().map(|(_, f)| *f).collect::<Vec<_>>(),
            [0, 1, 2, 3, 4, 0]
        );
        let namen: BTreeSet<&str> = a.iter().map(|(g, _)| g.as_str()).collect();
        assert_eq!(namen.len(), 6);
    }

    #[test]
    fn ungueltige_bestaende_scheitern() {
        let mut zeilen = zwoelf();
        let b = bestand(&zeilen);
        assert!(familien_folds(&zeilen[..11], &b, 1).is_err());
        zeilen[0].split = "x".to_owned();
        assert!(familien_folds(&zeilen, &b, 1).is_err());
        let mut zeilen = zwoelf();
        zeilen[0].bezug = vec!["d9.md#0".to_owned()];
        assert!(familien_folds(&zeilen, &b, 1).is_err());
        let wenige: Vec<Zeile> = (0..4)
            .map(|i| zeile(&format!("d{i}.md#0"), &format!("g{i}")))
            .collect();
        assert!(familien_folds(&wenige, &bestand(&wenige), 1).is_err());
    }

    #[test]
    fn partition_trennt_fit_kalibrierung_und_test() {
        let zeilen = zwoelf();
        let b = bestand(&zeilen);
        let folds = faltung(&familien_folds(&zeilen, &b, SEED).unwrap());
        for fold in 0..FOLDS as i64 {
            let [fit, kal, test] = partition(fold, &folds, &zeilen, &b).unwrap();
            let alle = fit.zeilen.len() + kal.zeilen.len() + test.zeilen.len();
            assert_eq!(alle, zeilen.len());
            for &i in &test.zeilen {
                assert_eq!(folds[&zeilen[i].gruppe] as i64, fold);
            }
            for &i in &kal.zeilen {
                assert_eq!(folds[&zeilen[i].gruppe] as i64, (fold + 1) % 5);
            }
            assert_eq!(test.dokumente.len(), test.zeilen.len());
        }
        let mut folds = folds;
        folds.remove("g00");
        assert!(partition(0, &folds, &zeilen, &b).is_err());
    }

    #[test]
    fn speicherzeilen_pruefen_zuordnung_und_primaerfaelle() {
        let zeilen = zwoelf();
        let b = bestand(&zeilen);
        let folds = faltung(&familien_folds(&zeilen, &b, SEED).unwrap());
        let teile = partition(0, &folds, &zeilen, &b).unwrap();
        let zuordnung: Zuordnung = b
            .iter()
            .map(|d| (d.name.clone(), "rag".to_owned()))
            .collect();
        let [fit, kal, test] = speicher_teile(&zeilen, &teile, &zuordnung, "rag").unwrap();
        assert_eq!(fit.len() + kal.len() + test.len(), 12);
        assert!(speicher_teile(&zeilen, &teile, &zuordnung, "vault").is_err());
        assert!(speicher_teile(&zeilen, &teile, &Zuordnung::new(), "rag").is_err());
    }
}
