//! Spielt aufgezeichnete Fälle gegen die portierten Einheiten ab (nativ, ohne Python).

use std::collections::BTreeMap;
use std::io::BufRead;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::cv;
use crate::k1;
use crate::k2::{self, NGRAMM_MIN_HAEUFIGKEIT, NGRAMM_ORDNUNGEN, modell::Modelldatei};
use crate::merkmale;
use crate::ml;
use crate::paare;
use crate::produkt;
use crate::regeln;
use crate::regeln::dokument::Dokument;
use crate::regeln::regelwerk::Modelle;
use crate::verfahren;
use crate::vertrag::fall::{Fall, Leser, Zeile};
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

/// Version, mit der der Prüfstand die Modelle der Aufnahme baut.
const BAU_VERSION: &str = "rust-p0";
const ASSET_MODELLE: &str = "k1_k2";
const ASSET_DOKUMENTE: &str = "dokumente";

/// Einheiten, die dieses Paket abspielt.
pub const EINHEITEN: [&str; 5] = [
    "k2.normalisierung",
    "k2.p",
    "k2.bits",
    "k1.k2_bau",
    "k1.merkmale",
];

/// Ergebnis je Einheit: gleiche und abweichende Fälle und die reine Rechenzeit der Einheit.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Bilanz {
    pub gleich: u64,
    pub ungleich: u64,
    pub rechenzeit: Duration,
}

fn eingabe_text<'a>(eingabe: &'a Wert, name: &str) -> Ergebnis<&'a str> {
    eingabe
        .feld(name)
        .and_then(Wert::als_text)
        .ok_or_else(|| Fehler::neu(format!("Eingabe: Text {name} fehlt")))
}

fn optional(x: Option<f64>) -> Wert {
    x.map_or(Wert::Null, Wert::Float)
}

/// Führt eine K1/K2-Einheit mit den aufgenommenen Modellen aus.
pub fn fuehre_aus(
    einheit: &str,
    eingabe: &Wert,
    modelle: Option<&Modelldatei>,
    wortliste: Option<&k1::Wortliste>,
) -> Ergebnis<Wert> {
    let modell = || modelle.ok_or_else(|| Fehler::neu("Asset k1_k2 fehlt"));
    match einheit {
        "k2.normalisierung" => {
            let text = eingabe_text(eingabe, "text")?;
            Ok(Wert::Text(k2::normalisiere_zeichen(text)))
        }
        "k2.p" => {
            let kontext = eingabe_text(eingabe, "kontext")?;
            let zeichen = eingabe_text(eingabe, "zeichen")?;
            Ok(Wert::Float(modell()?.ngramm.p(kontext, zeichen)))
        }
        name if produkt::pruefstand::ist_einheit(name) => {
            produkt::pruefstand::fuehre_aus(name, eingabe)
        }
        "k2.bits" => {
            let text = eingabe_text(eingabe, "text")?;
            Ok(optional(modell()?.ngramm.bits_je_zeichen(text)))
        }
        "k1.merkmale" => {
            let text = eingabe_text(eingabe, "text")?;
            let liste = wortliste.ok_or_else(|| Fehler::neu("Asset k1_k2 ohne Wortliste"))?;
            Ok(k1::k1_merkmale(
                text,
                Some(liste),
                k1::KOPFZEILE_WIEDERHOLUNGEN,
            ))
        }
        "k1.k2_bau" => {
            let texte: Vec<&str> = eingabe
                .feld("texte")
                .and_then(Wert::als_liste)
                .ok_or_else(|| Fehler::neu("Eingabe: Liste texte fehlt"))?
                .iter()
                .map(|t| {
                    t.als_text()
                        .ok_or_else(|| Fehler::neu("Eingabe: Text erwartet"))
                })
                .collect::<Ergebnis<_>>()?;
            let gebaut = k2::baue_ngramm(&texte, &NGRAMM_ORDNUNGEN, NGRAMM_MIN_HAEUFIGKEIT)?;
            let datei = Modelldatei::neu(gebaut.modell, BAU_VERSION.to_owned(), gebaut.referenz)?;
            let wortliste = k1::baue_wortliste(&texte, 1).als_wert(BAU_VERSION)?;
            Ok(Wert::abbild([
                ("wortliste", wortliste),
                ("ngramm", datei.als_wert()),
            ]))
        }
        andere => Err(Fehler::neu(format!("Unbekannte Einheit: {andere}"))),
    }
}

/// Erste Abweichung als Text, wie `abspielen.abweichung` in Python.
pub fn abweichung(soll: &Value, ist: &Value, pfad: &str) -> Option<String> {
    match (soll, ist) {
        (Value::Array(a), Value::Array(b)) => {
            if a.len() != b.len() {
                return Some(format!("{pfad}: Länge soll={} ist={}", a.len(), b.len()));
            }
            a.iter()
                .zip(b)
                .enumerate()
                .find_map(|(i, (x, y))| abweichung(x, y, &format!("{pfad}[{i}]")))
        }
        (Value::Object(a), Value::Object(b)) => {
            if a.keys().ne(b.keys()) {
                return Some(format!("{pfad}: unterschiedliche Format-Tags"));
            }
            a.iter().find_map(|(k, x)| {
                if k == "f64" && x != &b[k] {
                    let (soll, ist) = (x.as_str()?, b[k].as_str()?);
                    return Some(format!("{pfad}.f64: soll=0x{soll} ist=0x{ist}"));
                }
                abweichung(x, &b[k], &format!("{pfad}.{k}"))
            })
        }
        (a, b) if std::mem::discriminant(a) != std::mem::discriminant(b) => {
            Some(format!("{pfad}: Typ"))
        }
        (a, b) if a != b => Some(format!("{pfad}: unterschiedliche Werte")),
        _ => None,
    }
}

/// Aufgenommene Assets, die mehrere Einheitengruppen nutzen; die Dokumente werden einmal übernommen.
#[derive(Default)]
pub struct Vorrat {
    dokumente: Option<Vec<Dokument>>,
    werte: BTreeMap<String, Wert>,
}

impl Vorrat {
    pub fn lege_ab(&mut self, name: &str, wert: Wert) -> Ergebnis<()> {
        if name == ASSET_DOKUMENTE {
            let liste = wert
                .als_liste()
                .ok_or_else(|| Fehler::neu("Asset dokumente: Liste erwartet"))?;
            self.dokumente = Some(
                liste
                    .iter()
                    .map(Dokument::aus_wert)
                    .collect::<Ergebnis<_>>()?,
            );
        } else {
            self.werte.insert(name.to_owned(), wert);
        }
        Ok(())
    }

    /// Die Dokumente des Assets `name` (aufgenommen ist nur `dokumente`).
    pub fn dokumente(&self, name: &str) -> Ergebnis<&[Dokument]> {
        match (&self.dokumente, name) {
            (Some(docs), ASSET_DOKUMENTE) => Ok(docs),
            _ => Err(Fehler::neu(format!("Asset {name} fehlt"))),
        }
    }

    pub fn wert(&self, name: &str) -> Ergebnis<&Wert> {
        self.werte
            .get(name)
            .ok_or_else(|| Fehler::neu(format!("Asset {name} fehlt")))
    }
}

/// Aufgenommene Modelle und Assets aller Einheitengruppen für den Lauf.
#[derive(Default)]
struct Zustand {
    modelle: Option<Modelldatei>,
    wortliste: Option<k1::Wortliste>,
    ml: ml::pruefstand::Zustand,
    cv: cv::pruefstand::Zustand,
    vorrat: Vorrat,
}

fn ist_einheit(einheit: &str) -> bool {
    EINHEITEN.contains(&einheit)
        || verfahren::pruefstand::ist_einheit(einheit)
        || ml::pruefstand::ist_einheit(einheit)
        || regeln::pruefstand::ist_einheit(einheit)
        || paare::pruefstand::ist_einheit(einheit)
        || merkmale::pruefstand::ist_einheit(einheit)
        || produkt::pruefstand::ist_einheit(einheit)
        || cv::pruefstand::ist_einheit(einheit)
}

impl Zustand {
    fn asset(&mut self, name: &str, wert: Wert, gewaehlt: &impl Fn(&str) -> bool) -> Ergebnis<()> {
        if ml::pruefstand::ist_asset(name) {
            return self.ml.asset(name, &wert);
        }
        if name == ASSET_MODELLE {
            let ngramm = wert
                .feld("ngramm")
                .ok_or_else(|| Fehler::neu("Asset k1_k2 ohne ngramm"))?;
            self.modelle = Some(Modelldatei::aus_wert(ngramm)?);
            if gewaehlt("k1.merkmale") || gewaehlt("regeln.lauf") || gewaehlt("merkmale.v25") {
                let liste = wert
                    .feld("wortliste")
                    .ok_or_else(|| Fehler::neu("Asset k1_k2 ohne Wortliste"))?;
                self.wortliste = Some(k1::Wortliste::aus_wert(liste)?);
            }
            return Ok(());
        }
        self.vorrat.lege_ab(name, wert)
    }

    fn fuehre_aus(&self, fall: &Fall) -> Ergebnis<Wert> {
        let einheit = fall.einheit.as_str();
        if verfahren::pruefstand::ist_einheit(einheit) {
            return verfahren::pruefstand::fuehre_aus(einheit, &fall.eingabe, &self.vorrat);
        }
        if ml::pruefstand::ist_einheit(einheit) {
            self.ml.fuehre_aus(einheit, &fall.eingabe)
        } else if regeln::pruefstand::ist_einheit(einheit) {
            let (Some(ngramm), Some(wortliste)) = (&self.modelle, &self.wortliste) else {
                if einheit == "regeln.lauf" {
                    return Err(Fehler::neu("Asset k1_k2 fehlt"));
                }
                return regeln::pruefstand::fuehre_aus(
                    einheit,
                    &fall.eingabe,
                    &self.vorrat,
                    &Modelle::default(),
                );
            };
            let modelle = Modelle {
                wortliste: Some(wortliste),
                ngramm: Some(ngramm),
            };
            regeln::pruefstand::fuehre_aus(einheit, &fall.eingabe, &self.vorrat, &modelle)
        } else if paare::pruefstand::ist_einheit(einheit) {
            paare::pruefstand::fuehre_aus(einheit, &fall.eingabe, &self.vorrat)
        } else if cv::pruefstand::ist_einheit(einheit) {
            self.cv.fuehre_aus(einheit, &fall.eingabe, &self.vorrat)
        } else if merkmale::pruefstand::ist_einheit(einheit) {
            let modelle = Modelle {
                wortliste: self.wortliste.as_ref(),
                ngramm: self.modelle.as_ref(),
            };
            merkmale::pruefstand::fuehre_aus(einheit, &fall.eingabe, &self.vorrat, &modelle)
        } else {
            fuehre_aus(
                einheit,
                &fall.eingabe,
                self.modelle.as_ref(),
                self.wortliste.as_ref(),
            )
        }
    }

    /// Spielt einen Fall ab; `None` heißt bitgleich, sonst die erste Abweichung.
    fn pruefe_fall(&self, fall: &Fall, rechenzeit: &mut Duration) -> Option<String> {
        let start = Instant::now();
        let ergebnis = self.fuehre_aus(fall);
        *rechenzeit += start.elapsed();
        match ergebnis {
            Ok(wert) => abweichung(&fall.ausgabe, &wert.zu_json(), "$"),
            Err(fehler) => Some(format!("Fehler: {fehler}")),
        }
    }
}

/// Spielt die gewählten Einheiten (leer = alle portierten Einheiten) aus einer Falldatei ab.
pub fn spiele_ab<R: BufRead>(
    quelle: R,
    einheiten: &[String],
    mut meldung: impl FnMut(&str),
) -> Ergebnis<BTreeMap<String, Bilanz>> {
    let gewaehlt = |e: &str| {
        if einheiten.is_empty() {
            ist_einheit(e)
        } else {
            einheiten.iter().any(|g| g == e)
        }
    };
    for e in einheiten {
        if !ist_einheit(e) {
            return Err(Fehler::neu(format!("Einheit nicht in diesem Paket: {e}")));
        }
    }
    let asset_gewuenscht = |name: &str| {
        name == ASSET_MODELLE
            || verfahren::pruefstand::braucht_asset(name, &gewaehlt)
            || ml::pruefstand::ist_asset(name)
            || regeln::pruefstand::braucht_asset(name, &gewaehlt)
            || paare::pruefstand::braucht_asset(name, &gewaehlt)
            || cv::pruefstand::braucht_asset(name, &gewaehlt)
            || merkmale::pruefstand::braucht_asset(name, &gewaehlt)
    };
    let mut leser = Leser::neu(quelle)?;
    let mut zustand = Zustand::default();
    let mut bilanz: BTreeMap<String, Bilanz> = BTreeMap::new();
    while let Some(zeile) = leser.weiter(asset_gewuenscht, gewaehlt)? {
        match zeile {
            Zeile::Asset { name, wert } => zustand.asset(&name, wert, &gewaehlt)?,
            Zeile::Fall(fall) => {
                let eintrag = bilanz.entry(fall.einheit.clone()).or_default();
                match zustand.pruefe_fall(&fall, &mut eintrag.rechenzeit) {
                    None => eintrag.gleich += 1,
                    Some(text) => {
                        eintrag.ungleich += 1;
                        if eintrag.ungleich <= 5 {
                            meldung(&format!("{}/{}: {text}", fall.einheit, fall.id));
                        }
                    }
                }
            }
        }
    }
    let unbekannt: Vec<&String> = einheiten
        .iter()
        .filter(|e| !leser.gezaehlt().contains_key(*e))
        .collect();
    if !unbekannt.is_empty() {
        return Err(Fehler::neu(format!("Keine Fälle für: {unbekannt:?}")));
    }
    Ok(bilanz)
}
