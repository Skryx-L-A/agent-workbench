//! Einheiten `cv.kennzahlen.*` für den nativen Prüfstand. Die Einheiten mit Daten wählen Gold, Vorhersagen
//! und Kandidatenpaare aus Assets (`satz` `echt` oder `synth`, `speicher`, `fold`, `ids`); `erlaubt`,
//! `auswahl`, `schuetze` und `export_pruefen` arbeiten auf den Werten der Eingabe.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::aggregat::{auswahl, erlaubt, schuetze};
use super::aktionen::aktions_kennzahlen;
use super::kandidaten::kandidaten_recall;
use super::klassen::klassen_je_speicher;
use super::pruefen::export_pruefen;
use super::sicherheit::{kennzahlen, sicherheit};
use super::v26::{klassenaktionen, quellenkonfusion};
use super::v27::{ansichten, dokument_sicherheit, fehlerarten};
use super::{Varianten, Zeile, pruefe_eindeutig, variante};
use crate::cv::datei_von;
use crate::cv::folds::{Zuordnung, zuordnung_aus_wert};
use crate::cv::pruefstand::{
    fehler, feld, int_optional, text_feld, texte_feld, vorhersagen_aus_wert,
};
use crate::pruefstand::Vorrat;
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

/// Einheiten dieses Pakets.
pub const EINHEITEN: [&str; 14] = [
    "cv.kennzahlen.aktionen",
    "cv.kennzahlen.klassen",
    "cv.kennzahlen.kandidaten",
    "cv.kennzahlen.sicherheit",
    "cv.kennzahlen.kennzahlen",
    "cv.kennzahlen.klassenaktionen",
    "cv.kennzahlen.quellenkonfusion",
    "cv.kennzahlen.dokument_sicherheit",
    "cv.kennzahlen.fehlerarten",
    "cv.kennzahlen.ansichten",
    "cv.kennzahlen.erlaubt",
    "cv.kennzahlen.auswahl",
    "cv.kennzahlen.schuetze",
    "cv.kennzahlen.export_pruefen",
];

/// Einheiten, die Gold und Vorhersagen aus Assets lesen.
const MIT_DATEN: [&str; 10] = [
    "cv.kennzahlen.aktionen",
    "cv.kennzahlen.klassen",
    "cv.kennzahlen.kandidaten",
    "cv.kennzahlen.sicherheit",
    "cv.kennzahlen.kennzahlen",
    "cv.kennzahlen.klassenaktionen",
    "cv.kennzahlen.quellenkonfusion",
    "cv.kennzahlen.dokument_sicherheit",
    "cv.kennzahlen.fehlerarten",
    "cv.kennzahlen.ansichten",
];

/// Assets je Satz: Gold, Zuordnung, Vorhersagen, Paare je Fold, Folds.
const SAETZE: [(&str, [&str; 5]); 2] = [
    (
        "echt",
        ["wahrheit", "zuordnung", "cv_oof", "cv_paare", "cv_folds"],
    ),
    (
        "synth",
        [
            "cv_synth_wahrheit",
            "cv_synth_zuordnung",
            "cv_synth_oof",
            "cv_synth_paare",
            "cv_synth_folds",
        ],
    ),
];

pub fn ist_einheit(einheit: &str) -> bool {
    EINHEITEN.contains(&einheit)
}

/// Welche Assets die gewählten Einheiten brauchen (`gewaehlt` fragt nach der Einheit).
pub fn braucht_asset(name: &str, gewaehlt: &impl Fn(&str) -> bool) -> bool {
    SAETZE.iter().any(|(_, assets)| assets.contains(&name)) && MIT_DATEN.iter().any(|e| gewaehlt(e))
}

/// Kandidatenpaare je Variante, je Fold eine Liste.
type Paare = Vec<(String, Vec<Vec<(String, String)>>)>;

fn paare_aus_wert(wert: &Wert) -> Ergebnis<Paare> {
    let Wert::Abbild(varianten) = wert else {
        return Err(fehler("cv_paare: Abbild erwartet"));
    };
    let mut aus = Vec::with_capacity(varianten.len());
    for (name, je_fold) in varianten {
        let name = name.as_text_oder()?;
        let folds = je_fold
            .als_liste()
            .ok_or_else(|| fehler("cv_paare: Liste je Fold erwartet"))?;
        let mut liste = Vec::with_capacity(folds.len());
        for f in folds {
            let paare = f
                .als_liste()
                .ok_or_else(|| fehler("cv_paare: Paarliste erwartet"))?;
            let mut eintraege = Vec::with_capacity(paare.len());
            for p in paare {
                match p.als_liste() {
                    Some([a, b]) => match (a.als_text(), b.als_text()) {
                        (Some(a), Some(b)) => eintraege.push((a.to_owned(), b.to_owned())),
                        _ => return Err(fehler("cv_paare: Text erwartet")),
                    },
                    _ => return Err(fehler("cv_paare: Paar erwartet")),
                }
            }
            liste.push(eintraege);
        }
        aus.push((name.to_owned(), liste));
    }
    Ok(aus)
}

trait TextOder {
    fn as_text_oder(&self) -> Ergebnis<&str>;
}

impl TextOder for Wert {
    fn as_text_oder(&self) -> Ergebnis<&str> {
        self.als_text().ok_or_else(|| fehler("Text erwartet"))
    }
}

fn folds_aus_wert(wert: &Wert) -> Ergebnis<HashMap<String, usize>> {
    let Wert::Abbild(paare) = wert else {
        return Err(fehler("cv_folds: Abbild erwartet"));
    };
    paare
        .iter()
        .map(|(g, f)| match (g.als_text(), f.als_int()) {
            (Some(g), Some(f)) if f >= 0 => Ok((g.to_owned(), f as usize)),
            _ => Err(fehler("cv_folds: Familie und Fold erwartet")),
        })
        .collect()
}

/// Gold, Zuordnung, Vorhersagen, Paare und Folds der Assets, je Asset einmal übernommen.
#[derive(Default)]
pub struct Zustand {
    zeilen: RefCell<HashMap<String, Rc<Vec<Zeile>>>>,
    zuordnung: RefCell<HashMap<String, Rc<Zuordnung>>>,
    oof: RefCell<HashMap<String, Rc<Varianten>>>,
    paare: RefCell<HashMap<String, Rc<Paare>>>,
    folds: RefCell<HashMap<String, Rc<HashMap<String, usize>>>>,
}

fn gemerkt<T>(
    speicher: &RefCell<HashMap<String, Rc<T>>>,
    name: &str,
    lade: impl FnOnce() -> Ergebnis<T>,
) -> Ergebnis<Rc<T>> {
    if let Some(w) = speicher.borrow().get(name) {
        return Ok(Rc::clone(w));
    }
    let wert = Rc::new(lade()?);
    speicher
        .borrow_mut()
        .insert(name.to_owned(), Rc::clone(&wert));
    Ok(wert)
}

/// Auswahl der Zeilen wie `Cv2Referenz.zeilen(satz, speicher, fold, ids)`; die Reihenfolge des Golds bleibt.
fn waehle<'a>(
    alle: &'a [Zeile],
    zuordnung: &Zuordnung,
    folds: &HashMap<String, usize>,
    speicher: Option<&str>,
    fold: Option<i64>,
    ids: Option<&HashSet<String>>,
) -> Ergebnis<Vec<&'a Zeile>> {
    let mut aus = Vec::new();
    for w in alle {
        if let Some(sp) = speicher.filter(|s| *s != "alle") {
            let eigener = zuordnung
                .get(datei_von(&w.chunk_id))
                .ok_or_else(|| Fehler::neu("KeyError: Speicherzuordnung"))?;
            if eigener != sp {
                continue;
            }
        }
        if let Some(f) = fold {
            let eigener = folds
                .get(&w.gruppe)
                .ok_or_else(|| Fehler::neu("KeyError: Familie"))?;
            if *eigener as i64 != f {
                continue;
            }
        }
        if ids.is_some_and(|i| !i.contains(&w.chunk_id)) {
            continue;
        }
        aus.push(w);
    }
    Ok(aus)
}

fn text_optional<'a>(eingabe: &'a Wert, name: &str) -> Ergebnis<Option<&'a str>> {
    match eingabe.feld(name) {
        None | Some(Wert::Null) => Ok(None),
        Some(Wert::Text(t)) => Ok(Some(t)),
        Some(_) => Err(fehler("Eingabe: Text erwartet")),
    }
}

impl Zustand {
    fn datenlauf(&self, einheit: &str, eingabe: &Wert, vorrat: &Vorrat) -> Ergebnis<Wert> {
        let satz = text_optional(eingabe, "satz")?.unwrap_or("echt");
        let [gold, zu, oof, paare, folds] = SAETZE
            .iter()
            .find(|(n, _)| *n == satz)
            .map(|(_, a)| *a)
            .ok_or_else(|| fehler("Satz unbekannt"))?;
        let alle = gemerkt(&self.zeilen, gold, || {
            Zeile::liste_aus_wert(vorrat.wert(gold)?)
        })?;
        let zuordnung = gemerkt(&self.zuordnung, zu, || zuordnung_aus_wert(vorrat.wert(zu)?))?;
        let vorhersagen = gemerkt(&self.oof, oof, || vorhersagen_aus_wert(vorrat.wert(oof)?))?;
        let fold = int_optional(eingabe, "fold")?;
        let ids: Option<HashSet<String>> = match eingabe.feld("ids") {
            None | Some(Wert::Null) => None,
            Some(_) => Some(texte_feld(eingabe, "ids")?.into_iter().collect()),
        };
        let folds_karte = if fold.is_some() {
            gemerkt(&self.folds, folds, || folds_aus_wert(vorrat.wert(folds)?))?
        } else {
            Rc::new(HashMap::new())
        };
        let zeilen = waehle(
            &alle,
            &zuordnung,
            &folds_karte,
            text_optional(eingabe, "speicher")?,
            fold,
            ids.as_ref(),
        )?;
        pruefe_eindeutig(&zeilen)?;
        let name = || text_feld(eingabe, "name");
        let vorh = || variante(&vorhersagen, name()?);
        let basis = || {
            variante(
                &vorhersagen,
                text_optional(eingabe, "basis")?.unwrap_or("basis"),
            )
        };
        let kandidaten = || -> Ergebnis<Vec<(String, String)>> {
            let alle_paare = gemerkt(&self.paare, paare, || paare_aus_wert(vorrat.wert(paare)?))?;
            let gesucht = name()?;
            let je_fold = &alle_paare
                .iter()
                .find(|(n, _)| n == gesucht)
                .ok_or_else(|| fehler("KeyError: Variante"))?
                .1;
            Ok(match fold {
                None => je_fold.iter().flatten().cloned().collect(),
                Some(f) => je_fold
                    .get(usize::try_from(f).map_err(|_| fehler("IndexError: Fold"))?)
                    .ok_or_else(|| fehler("IndexError: Fold"))?
                    .clone(),
            })
        };
        match einheit {
            "cv.kennzahlen.aktionen" => Ok(aktions_kennzahlen(&zeilen, vorh()?).als_wert(true)),
            "cv.kennzahlen.klassen" => Ok(klassen_je_speicher(&zeilen, vorh()?)),
            "cv.kennzahlen.kandidaten" => {
                let k = kandidaten()?;
                let refs: Vec<(&str, &str)> =
                    k.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
                kandidaten_recall(&zeilen, &refs)
            }
            "cv.kennzahlen.sicherheit" => sicherheit(&zeilen, vorh()?, basis()?),
            "cv.kennzahlen.kennzahlen" => {
                let k = kandidaten()?;
                let refs: Vec<(&str, &str)> =
                    k.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
                kennzahlen(&zeilen, vorh()?, &refs, basis()?)
            }
            "cv.kennzahlen.klassenaktionen" => Ok(klassenaktionen(&zeilen, vorh()?)),
            "cv.kennzahlen.quellenkonfusion" => quellenkonfusion(
                &zeilen,
                &vorhersagen,
                text_optional(eingabe, "gewaehlt")?,
                &zuordnung,
                text_feld(eingabe, "referenz")?,
            ),
            "cv.kennzahlen.dokument_sicherheit" => dokument_sicherheit(&zeilen, vorh()?, basis()?),
            "cv.kennzahlen.fehlerarten" => fehlerarten(&zeilen, vorh()?),
            "cv.kennzahlen.ansichten" => Ok(ansichten(&zeilen, vorh()?)),
            andere => Err(Fehler::neu(format!("Unbekannte Einheit: {andere}"))),
        }
    }

    /// Führt eine Einheit dieses Pakets aus.
    pub fn fuehre_aus(&self, einheit: &str, eingabe: &Wert, vorrat: &Vorrat) -> Ergebnis<Wert> {
        match einheit {
            "cv.kennzahlen.erlaubt" => Ok(Wert::Bool(erlaubt(feld(eingabe, "zeile")?)?)),
            "cv.kennzahlen.auswahl" => {
                let zeilen = feld(eingabe, "zeilen")?
                    .als_liste()
                    .ok_or_else(|| fehler("Eingabe: Liste zeilen erwartet"))?;
                Ok(auswahl(zeilen)?.map_or(Wert::Null, Wert::Text))
            }
            "cv.kennzahlen.schuetze" => Ok(schuetze(feld(eingabe, "wert")?)),
            "cv.kennzahlen.export_pruefen" => {
                Ok(Wert::Bool(export_pruefen(feld(eingabe, "aggregat")?)?))
            }
            e if MIT_DATEN.contains(&e) => self.datenlauf(e, eingabe, vorrat),
            andere => Err(Fehler::neu(format!("Unbekannte Einheit: {andere}"))),
        }
    }
}
