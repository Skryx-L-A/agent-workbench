//! S1 vollständig im Kern (Paket G, zweite Stufe): der Block `v25_cv._s1` mit der Zielfunktion aus
//! `regeln::lauf::regellauf` und Makro-F1, dem Abstieg aus `s1` und der Schwellendatei samt Prüfsumme
//! (`schalter.baue_schwellen`, `schalter.schwellen_hash`).
//!
//! Die Dokumente der Kalibrierungspartition liegen einmal vor (ein Satz `Dokument` je Partition) und
//! dienen allen Auswertungen. Die Zielfunktion ist rein; der Abstieg rechnet deshalb die kommenden
//! Proben nebenläufig voraus (`optimiere_voraus`) und trifft die Entscheidungen weiter einzeln in der
//! Reihenfolge von Python. Die Threadzahl ist ausdrücklich: Parameter oder `VERTRAUEN_CV_THREADS`.

use std::collections::{BTreeMap, HashMap, HashSet};

use formate::kette::sha256_hex;
use rayon::prelude::*;

use super::Zahl;
use super::bootstrap::mit_threads;
use super::folds::{Datei, Zeile, Zuordnung, faltung, familien_folds, partition, speicher_teile};
use super::makro::makro_f1_fest;
use super::s1::{Verlauf, katalog_k1_k2, optimiere_voraus};
use crate::k1;
use crate::k2::{self, NGRAMM_MIN_HAEUFIGKEIT, NGRAMM_ORDNUNGEN, modell::Modelldatei};
use crate::python::gleitkomma::darstellung;
use crate::regeln::dokument::Dokument;
use crate::regeln::lauf::regellauf;
use crate::regeln::regelwerk::Modelle;
use crate::regeln::schalter::Schalter;
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

pub const SCHWELLEN_SCHEMA: &str = "v24-schwellen/1";
/// Version der Schwellendatei des inneren Folds (`v25_cv._s1`).
pub const VERSION_INNEN: &str = "v25-inner-1";
/// Version der Referenzmodelle (`v25_cv._modelle`).
pub const VERSION_MODELLE: &str = "v25-fit-1";
/// Umgebungsvariable mit der Threadzahl der CV-Rechnungen.
pub const THREADS_VARIABLE: &str = "VERTRAUEN_CV_THREADS";

/// Threadzahl aus `VERTRAUEN_CV_THREADS`; leer oder ungültig heißt: der globale Pool.
pub fn threads_aus_umgebung() -> Option<usize> {
    std::env::var(THREADS_VARIABLE)
        .ok()?
        .trim()
        .parse::<usize>()
        .ok()
        .filter(|n| *n > 0)
}

/// JSON-Text eines Strings wie `json.dumps(..., ensure_ascii=False)`.
fn json_text(text: &str) -> String {
    let mut aus = String::with_capacity(text.len() + 2);
    aus.push('"');
    for z in text.chars() {
        match z {
            '"' => aus.push_str("\\\""),
            '\\' => aus.push_str("\\\\"),
            '\n' => aus.push_str("\\n"),
            '\r' => aus.push_str("\\r"),
            '\t' => aus.push_str("\\t"),
            '\u{8}' => aus.push_str("\\b"),
            '\u{c}' => aus.push_str("\\f"),
            z if (z as u32) < 0x20 => aus.push_str(&format!("\\u{:04x}", z as u32)),
            z => aus.push(z),
        }
    }
    aus.push('"');
    aus
}

fn json_zahl(z: Zahl) -> Ergebnis<String> {
    match z {
        Zahl::Int(i) => Ok(i.to_string()),
        Zahl::Float(x) if x.is_finite() => Ok(darstellung(x)),
        Zahl::Float(_) => Err(Fehler::neu("Schwelle ist nicht endlich")),
    }
}

/// `schalter.schwellen_hash(werte, version)`: SHA-256 über das kanonische JSON von Schema, Version, Werten.
pub fn schwellen_hash(werte: &[(String, Zahl)], version: &str) -> Ergebnis<String> {
    let mut sortiert: Vec<&(String, Zahl)> = werte.iter().collect();
    sortiert.sort_by(|a, b| a.0.cmp(&b.0));
    let mut teile = Vec::with_capacity(sortiert.len());
    for (name, wert) in sortiert {
        teile.push(format!("{}:{}", json_text(name), json_zahl(*wert)?));
    }
    let rumpf = format!(
        "{{\"schema\":{},\"version\":{},\"werte\":{{{}}}}}",
        json_text(SCHWELLEN_SCHEMA),
        json_text(version),
        teile.join(",")
    );
    Ok(sha256_hex(rumpf.as_bytes()))
}

/// Inhalt einer Schwellendatei (`schalter.baue_schwellen(werte, version, "kalibrierung")`).
#[derive(Debug, Clone, PartialEq)]
pub struct Schwellendatei {
    pub version: String,
    pub werte: Vec<(String, Zahl)>,
    pub sha256: String,
}

impl Schwellendatei {
    pub fn neu(werte: Vec<(String, Zahl)>, version: &str) -> Ergebnis<Self> {
        if version.is_empty() {
            return Err(Fehler::neu("Schwellendatei: Schema oder Version"));
        }
        let sha256 = schwellen_hash(&werte, version)?;
        Ok(Self {
            version: version.to_owned(),
            werte,
            sha256,
        })
    }

    /// Das dict von `baue_schwellen` in dessen Schlüsselreihenfolge.
    pub fn als_wert(&self) -> Wert {
        let text = |s: &str| Wert::Text(s.to_owned());
        let werte = self
            .werte
            .iter()
            .map(|(n, w)| (text(n), w.als_wert()))
            .collect();
        Wert::abbild([
            ("schema", text(SCHWELLEN_SCHEMA)),
            ("version", text(&self.version)),
            ("herkunft", text("kalibrierung")),
            ("werte", Wert::Abbild(werte)),
            ("sha256", text(&self.sha256)),
        ])
    }
}

/// Eingaben der Zielfunktion und des Abstiegs eines S1-Blocks.
pub struct S1Eingabe<'a> {
    /// Dokumente der Kalibrierungspartition (ein Satz je Partition, für alle Auswertungen).
    pub dokumente: &'a [Dokument],
    /// Primärzeilen des Kalibrierungsteils im Speicher: Chunk-ID und Goldklasse.
    pub primaer: &'a [(&'a str, &'a str)],
    pub zuordnung: &'a BTreeMap<String, Wert>,
    pub modelle: &'a Modelle<'a>,
    /// Schalter des Profils (ohne `S1`, das kommt je Auswertung dazu).
    pub profil: &'a [&'a str],
}

/// Die Zielfunktion von `_s1`: Regellauf mit den abweichenden Schwellen, dann Makro-F1 der Primärzeilen.
pub fn ziel(eingabe: &S1Eingabe<'_>, werte: &[(String, Zahl)]) -> Ergebnis<Option<f64>> {
    let schwellen: BTreeMap<String, f64> = werte
        .iter()
        .map(|(n, z)| (n.clone(), z.als_f64()))
        .collect();
    let schalter =
        Schalter::neu(eingabe.profil.iter().copied().chain(["S1"]))?.mit_schwellen(schwellen);
    let lauf = regellauf(
        eingabe.dokumente,
        eingabe.zuordnung,
        &schalter,
        eingabe.modelle,
    )?;
    let klasse: HashMap<&str, &str> = lauf
        .urteile
        .iter()
        .map(|z| (z.chunk_id.as_str(), z.klasse))
        .collect();
    let paare = eingabe
        .primaer
        .iter()
        .map(|(id, gold)| (*gold, klasse.get(id).copied()));
    Ok(Some(makro_f1_fest(paare)))
}

/// Ergebnis eines S1-Blocks: die Schwellendatei und der Verlauf der Suche.
#[derive(Debug, Clone, PartialEq)]
pub struct S1Ergebnis {
    pub datei: Schwellendatei,
    pub verlauf: Verlauf,
}

/// `v25_cv._s1(dokumente, rows, zuordnung, modelle)` mit dem Profil `profil`.
pub fn s1(eingabe: &S1Eingabe<'_>, threads: Option<usize>) -> Ergebnis<S1Ergebnis> {
    let kat = katalog_k1_k2(eingabe.profil);
    let verlauf = mit_threads(threads, || {
        let fenster = rayon::current_num_threads();
        optimiere_voraus(
            |proben| proben.par_iter().map(|p| ziel(eingabe, p)).collect(),
            &kat,
            1,
            None,
            fenster,
        )
    })??;
    let datei = Schwellendatei::neu(verlauf.abstieg.werte.clone(), VERSION_INNEN)?;
    Ok(S1Ergebnis { datei, verlauf })
}

/// Referenzmodelle aus den `ok`-Zeilen des Fit-Teils (`v25_cv._modelle`): Wortliste und n-Gramm-Modell.
pub fn baue_modelle(
    fit_dokumente: &[&Dokument],
    ok_ids: &HashSet<&str>,
) -> Ergebnis<(k1::Wortliste, Modelldatei)> {
    let texte: Vec<&str> = fit_dokumente
        .iter()
        .flat_map(|d| d.chunks.iter())
        .filter(|c| ok_ids.contains(c.chunk_id.as_str()))
        .map(|c| c.text.as_str())
        .collect();
    if texte.is_empty() {
        return Err(Fehler::neu("keine ok-Trainingszeilen fuer K1/K2"));
    }
    let gebaut = k2::baue_ngramm(&texte, &NGRAMM_ORDNUNGEN, NGRAMM_MIN_HAEUFIGKEIT)?;
    let ngramm = Modelldatei::neu(gebaut.modell, VERSION_MODELLE.to_owned(), gebaut.referenz)?;
    Ok((k1::baue_wortliste(&texte, 1), ngramm))
}

/// Ein Fold-Speicher-Block aus den Rohdaten: Partition, Referenzmodelle aus `fit` und S1 auf `kal`
/// (`v27_cv._partition`, `_messe_speicher` bis `_s1`).
pub struct BlockEingabe<'a> {
    pub dokumente: &'a [Dokument],
    pub zeilen: &'a [Zeile],
    pub zuordnung: &'a Zuordnung,
    pub zuordnung_wert: &'a BTreeMap<String, Wert>,
    pub fold: i64,
    pub speicher: &'a str,
    pub seed: i64,
    pub profil: &'a [&'a str],
    pub threads: Option<usize>,
}

pub fn s1_block(b: &BlockEingabe<'_>) -> Ergebnis<S1Ergebnis> {
    let bestand: Vec<Datei> = b.dokumente.iter().map(Datei::aus_dokument).collect();
    let folds = faltung(&familien_folds(b.zeilen, &bestand, b.seed)?);
    let teile = partition(b.fold, &folds, b.zeilen, &bestand)?;
    let je_speicher = speicher_teile(b.zeilen, &teile, b.zuordnung, b.speicher)?;
    let ok_ids: HashSet<&str> = je_speicher[0]
        .iter()
        .map(|&i| &b.zeilen[i])
        .filter(|z| z.klasse == "ok")
        .map(|z| z.chunk_id.as_str())
        .collect();
    let fit: Vec<&Dokument> = teile[0]
        .dokumente
        .iter()
        .map(|&i| &b.dokumente[i])
        .collect();
    let (wortliste, ngramm) = baue_modelle(&fit, &ok_ids)?;
    let modelle = Modelle {
        wortliste: Some(&wortliste),
        ngramm: Some(&ngramm),
    };
    let kal: Vec<Dokument> = teile[1]
        .dokumente
        .iter()
        .map(|&i| b.dokumente[i].clone())
        .collect();
    let primaer: Vec<(&str, &str)> = je_speicher[1]
        .iter()
        .map(|&i| &b.zeilen[i])
        .filter(|z| z.rolle == "primaer")
        .map(|z| (z.chunk_id.as_str(), z.klasse.as_str()))
        .collect();
    let eingabe = S1Eingabe {
        dokumente: &kal,
        primaer: &primaer,
        zuordnung: b.zuordnung_wert,
        modelle: &modelle,
        profil: b.profil,
    };
    s1(&eingabe, b.threads)
}

fn ergebnis_als_wert(e: &S1Ergebnis) -> Wert {
    let optional = |x: Option<f64>| x.map_or(Wert::Null, Wert::Float);
    let a = &e.verlauf.abstieg;
    let abstieg = Wert::abbild([
        (
            "werte",
            Wert::Abbild(
                a.werte
                    .iter()
                    .map(|(n, w)| (Wert::Text(n.clone()), w.als_wert()))
                    .collect(),
            ),
        ),
        ("ziel_vorher", optional(a.ziel_vorher)),
        ("ziel_nachher", optional(a.ziel_nachher)),
        ("auswertungen", Wert::Int(a.auswertungen as i64)),
        ("ende", Wert::Text(a.ende.to_owned())),
    ]);
    let verlauf = e
        .verlauf
        .auswertungen
        .iter()
        .map(|(werte, ziel)| {
            let paare = werte
                .iter()
                .map(|(n, w)| Wert::Tupel(vec![Wert::Text(n.clone()), w.als_wert()]))
                .collect();
            Wert::Tupel(vec![Wert::Tupel(paare), optional(*ziel)])
        })
        .collect();
    Wert::abbild([
        ("schwellen", e.datei.als_wert()),
        ("abstieg", abstieg),
        ("verlauf", Wert::Liste(verlauf)),
    ])
}

impl S1Ergebnis {
    /// `{"schwellen": ..., "abstieg": ..., "verlauf": [...]}` im Wertemodell des Prüfstands.
    pub fn als_wert(&self) -> Wert {
        ergebnis_als_wert(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_folgt_dem_kanonischen_json_von_python() {
        // Erwartung aus `hashlib.sha256(json.dumps({"schema": "v24-schwellen/1", "version": "v25-inner-1",
        // "werte": {"K1_B": 0.075, "K1_A": 2, "K2_SIGMA": 4.0}}, sort_keys=True, ensure_ascii=False,
        // separators=(",", ":")).encode()).hexdigest()`
        let werte = vec![
            ("K1_B".to_owned(), Zahl::Float(0.075)),
            ("K1_A".to_owned(), Zahl::Int(2)),
            ("K2_SIGMA".to_owned(), Zahl::Float(4.0)),
        ];
        let rumpf = "{\"schema\":\"v24-schwellen/1\",\"version\":\"v25-inner-1\",\"werte\":\
                     {\"K1_A\":2,\"K1_B\":0.075,\"K2_SIGMA\":4.0}}";
        let soll = sha256_hex(rumpf.as_bytes());
        assert_eq!(schwellen_hash(&werte, VERSION_INNEN).unwrap(), soll);
        assert_eq!(schwellen_hash(&[], "v").unwrap().len(), 64);
        assert!(schwellen_hash(&[("A".to_owned(), Zahl::Float(f64::NAN))], "v").is_err());
    }

    #[test]
    fn json_text_maskiert_wie_python_ohne_ascii_zwang() {
        assert_eq!(json_text("a\"b\\c\n\u{1}é"), "\"a\\\"b\\\\c\\n\\u0001é\"");
    }

    #[test]
    fn schwellendatei_hat_die_schluesselreihenfolge_von_baue_schwellen() {
        let d = Schwellendatei::neu(vec![("K2_SIGMA".to_owned(), Zahl::Float(4.0))], "v").unwrap();
        let Wert::Abbild(paare) = d.als_wert() else {
            panic!("Abbild erwartet")
        };
        let namen: Vec<&str> = paare.iter().filter_map(|(k, _)| k.als_text()).collect();
        assert_eq!(namen, ["schema", "version", "herkunft", "werte", "sha256"]);
        assert!(Schwellendatei::neu(Vec::new(), "").is_err());
    }

    #[test]
    fn threads_aus_der_umgebung_kennt_nur_positive_zahlen() {
        // Der Test ändert die Umgebung nicht; er prüft nur das Lesen eines gesetzten oder fehlenden Werts.
        let gesetzt = std::env::var(THREADS_VARIABLE).ok();
        let erwartet = gesetzt
            .and_then(|s| s.trim().parse::<usize>().ok())
            .filter(|n| *n > 0);
        assert_eq!(threads_aus_umgebung(), erwartet);
    }
}
