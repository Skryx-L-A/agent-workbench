//! Sums, budgets, warnings and the export (contract `kosten-auswertung`, sections 4, 5, 7 and 8).
//!
//! Money is `u128` in 10^-E of the currency; E is the largest unit of the counted lines and `kosten.preise`. An amount
//! of unit e is multiplied by 10^(E-e); nothing is divided and nothing is rounded. In the output an amount is a text of
//! digits.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde_json::{Value, json};

use super::aufruf::{Aufruf, Monat};
use super::einstellung::{Einstellung, Ziel};
use super::zeile::Satz;

/// Further key fields of a list entry, from its key.
type Zusatz<'a> = dyn Fn(Option<&str>) -> Vec<(&'static str, Value)> + 'a;

/// The counts and sums of one group (section 5).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Gruppe {
    /// Lines with `startlast` false.
    pub aufrufe: u64,
    /// Lines with `startlast` true.
    pub startlaeufe: u64,
    /// Lines without an amount.
    pub ohne_preis: u64,
    /// The sum of the lines with `startlast` false.
    pub aufrufkosten: u128,
    /// The sum of the lines with `startlast` true.
    pub startlast: u128,
}

impl Gruppe {
    /// Adds one line with its amount in the unit of the evaluation.
    pub fn dazu(&mut self, satz: &Satz, betrag: u128) {
        if satz.startlast {
            self.startlaeufe += 1;
            self.startlast += betrag;
        } else {
            self.aufrufe += 1;
            self.aufrufkosten += betrag;
        }
        if satz.kosten.is_none() {
            self.ohne_preis += 1;
        }
    }

    /// The sum of both kinds.
    #[must_use]
    pub fn summe(&self) -> u128 {
        self.aufrufkosten + self.startlast
    }

    /// The group as an object, with the key fields of the list in front.
    fn json(&self, schluessel: Vec<(&str, Value)>) -> Value {
        let mut objekt = serde_json::Map::new();
        for (feld, wert) in schluessel {
            objekt.insert(feld.to_owned(), wert);
        }
        objekt.insert("aufrufe".to_owned(), json!(self.aufrufe));
        objekt.insert("startlaeufe".to_owned(), json!(self.startlaeufe));
        objekt.insert("ohne_preis".to_owned(), json!(self.ohne_preis));
        objekt.insert(
            "aufrufkosten".to_owned(),
            json!(self.aufrufkosten.to_string()),
        );
        objekt.insert("startlast".to_owned(), json!(self.startlast.to_string()));
        objekt.insert("summe".to_owned(), json!(self.summe().to_string()));
        Value::Object(objekt)
    }
}

/// Groups by key, the keys in byte order and `null` last.
#[derive(Debug, Default)]
struct Liste {
    werte: BTreeMap<String, Gruppe>,
    ohne: Option<Gruppe>,
}

impl Liste {
    fn dazu(&mut self, schluessel: Option<&str>, satz: &Satz, betrag: u128) {
        let gruppe = match schluessel {
            Some(k) => self.werte.entry(k.to_owned()).or_default(),
            None => self.ohne.get_or_insert_with(Gruppe::default),
        };
        gruppe.dazu(satz, betrag);
    }

    /// The list as objects; `feld` names the key, `mehr` gives further key fields for a key.
    fn json(&self, feld: &str, mehr: &Zusatz<'_>) -> Value {
        let mut liste: Vec<Value> = self
            .werte
            .iter()
            .map(|(k, g)| {
                let mut s = vec![(feld, json!(k))];
                s.extend(mehr(Some(k)));
                g.json(s)
            })
            .collect();
        if let Some(g) = &self.ohne {
            let mut s = vec![(feld, Value::Null)];
            s.extend(mehr(None));
            liste.push(g.json(s));
        }
        Value::Array(liste)
    }
}

/// 10^(nach - von); `nach` is never below `von`.
fn faktor(von: u32, nach: u32) -> u128 {
    10_u128.pow(nach.saturating_sub(von))
}

/// The unit E of the evaluation: the largest of `kosten.preise` and the counted lines with an amount.
#[must_use]
pub fn einheit(einstellung: &Einstellung, saetze: &[Satz]) -> Option<u32> {
    saetze
        .iter()
        .filter_map(|s| s.kosten.as_ref().map(|b| b.einheit))
        .chain(einstellung.einheit)
        .max()
}

/// The amount of a line in unit E; 0 without amount.
fn betrag(satz: &Satz, e: Option<u32>) -> u128 {
    match (&satz.kosten, e) {
        (Some(b), Some(e)) => u128::from(b.wert) * faktor(b.einheit, e),
        _ => 0,
    }
}

/// An amount as a decimal text: the digits, filled with zeros on the left to at least `einheit` + 1 digits, with a
/// point before the last `einheit` digits; without a point for the unit 0 or no unit.
#[must_use]
pub fn dezimal(summe: u128, einheit: Option<u32>) -> String {
    let ziffern = summe.to_string();
    let Some(stellen) = einheit
        .and_then(|e| usize::try_from(e).ok())
        .filter(|e| *e > 0)
    else {
        return ziffern;
    };
    let voll = format!("{ziffern:0>breite$}", breite = stellen + 1);
    let (vorn, hinten) = voll.split_at(voll.len() - stellen);
    format!("{vorn}.{hinten}")
}

/// The customer of a project from `kosten.kunden`.
fn kunde<'a>(einstellung: &'a Einstellung, projekt: Option<&str>) -> Option<&'a str> {
    projekt
        .and_then(|p| einstellung.kunden.get(p))
        .map(String::as_str)
}

/// The result of `auswertung` before the export: the object of section 6.1 without `export`, the export text and its
/// number of data rows.
#[derive(Debug, Clone, PartialEq)]
pub struct Auswertung {
    /// The output of section 6.1; the program sets `export`.
    pub ausgabe: Value,
    /// The CSV text of section 8.
    pub csv: String,
    /// The data rows of the CSV text.
    pub csv_zeilen: u64,
}

/// One budget with its limit in unit E, its sums per month and whether it warned.
struct Lauf {
    ziel: Ziel,
    grenze: u128,
    summen: Vec<u128>,
    gewarnt: Vec<bool>,
}

/// Budgets and warnings in the order of the chain (section 7).
fn budgets(
    einstellung: &Einstellung,
    aufruf: &Aufruf,
    saetze: &[Satz],
    e: Option<u32>,
) -> (Value, Value) {
    let monate = usize::try_from(aufruf.bis.0 - aufruf.von.0 + 1).unwrap_or(0);
    let preis_e = einstellung.einheit.unwrap_or(0);
    let mut laeufe: Vec<Lauf> = einstellung
        .budgets
        .iter()
        .map(|b| Lauf {
            ziel: b.ziel.clone(),
            grenze: u128::from(b.grenze) * faktor(preis_e, e.unwrap_or(preis_e)),
            summen: vec![0; monate],
            gewarnt: vec![false; monate],
        })
        .collect();
    laeufe.sort_by(|a, b| a.ziel.cmp(&b.ziel));
    let mut warnungen = Vec::new();
    for satz in saetze {
        let Ok(stelle) = usize::try_from(satz.monat.0 - aufruf.von.0) else {
            continue;
        };
        let projekt = satz.projekt.as_deref();
        for lauf in &mut laeufe {
            let trifft = match &lauf.ziel {
                Ziel::Projekt(p) => projekt == Some(p.as_str()),
                Ziel::Kunde(k) => kunde(einstellung, projekt) == Some(k.as_str()),
            };
            let (Some(summe), Some(gewarnt)) =
                (lauf.summen.get_mut(stelle), lauf.gewarnt.get_mut(stelle))
            else {
                continue;
            };
            if !trifft {
                continue;
            }
            *summe += betrag(satz, e);
            if *summe > lauf.grenze && !*gewarnt {
                *gewarnt = true;
                let (p, k) = ziel_felder(&lauf.ziel);
                warnungen.push(json!({"code": "ka.budget_ueberschritten", "datei": satz.datei,
                    "grenze": lauf.grenze.to_string(), "kunde": k, "monat": satz.monat.text(), "projekt": p,
                    "summe": summe.to_string(), "zeile": satz.zeile, "zeit": satz.zeit}));
            }
        }
    }
    let mut liste = Vec::new();
    for lauf in &laeufe {
        let (p, k) = ziel_felder(&lauf.ziel);
        for (stelle, summe) in lauf.summen.iter().enumerate() {
            let monat = Monat(aufruf.von.0 + i64::try_from(stelle).unwrap_or(0));
            liste.push(json!({"grenze": lauf.grenze.to_string(), "kunde": k, "monat": monat.text(), "projekt": p,
                "summe": summe.to_string(), "ueberschritten": *summe > lauf.grenze}));
        }
    }
    (Value::Array(liste), Value::Array(warnungen))
}

/// The fields `projekt` and `kunde` of a budget: one is set, the other `null`.
fn ziel_felder(ziel: &Ziel) -> (Value, Value) {
    match ziel {
        Ziel::Projekt(p) => (json!(p), Value::Null),
        Ziel::Kunde(k) => (Value::Null, json!(k)),
    }
}

/// The evaluation of section 6.1 and the export of section 8. `waehrung` is the currency of the evaluation.
#[must_use]
pub fn auswertung(
    einstellung: &Einstellung,
    aufruf: &Aufruf,
    saetze: &[Satz],
    waehrung: Option<&str>,
) -> Auswertung {
    let e = einheit(einstellung, saetze);
    let mut gesamt = Gruppe::default();
    let mut je_monat = Liste::default();
    let mut je_projekt = Liste::default();
    let mut je_kunde = Liste::default();
    let mut je_worker = Liste::default();
    let mut je_route = Liste::default();
    let mut export: BTreeMap<(Monat, bool, String, bool), Gruppe> = BTreeMap::new();
    for satz in saetze {
        let b = betrag(satz, e);
        let projekt = satz.projekt.as_deref();
        gesamt.dazu(satz, b);
        je_monat.dazu(Some(satz.monat.text().as_str()), satz, b);
        je_projekt.dazu(projekt, satz, b);
        je_kunde.dazu(kunde(einstellung, projekt), satz, b);
        je_worker.dazu(Some(satz.sitzung.as_str()), satz, b);
        je_route.dazu(Some(satz.route.as_str()), satz, b);
        let schluessel = (
            satz.monat,
            projekt.is_none(),
            projekt.unwrap_or("").to_owned(),
            satz.startlast,
        );
        export.entry(schluessel).or_default().dazu(satz, b);
    }
    let (budgets, warnungen) = budgets(einstellung, aufruf, saetze, e);
    let ohne = |_: Option<&str>| -> Vec<(&'static str, Value)> { Vec::new() };
    let mit_kunde = |p: Option<&str>| -> Vec<(&'static str, Value)> {
        vec![("kunde", json!(kunde(einstellung, p)))]
    };
    let ausgabe = json!({
        "bis": aufruf.bis.text(),
        "budgets": budgets,
        "einheit": e,
        "export": null,
        "gesamt": gesamt.json(Vec::new()),
        "je_kunde": je_kunde.json("kunde", &ohne),
        "je_monat": je_monat.json("monat", &ohne),
        "je_projekt": je_projekt.json("projekt", &mit_kunde),
        "je_route": je_route.json("route", &ohne),
        "je_worker": je_worker.json("sitzung", &ohne),
        "kostenzeilen": saetze.len(),
        "ok": true,
        "von": aufruf.von.text(),
        "waehrung": waehrung,
        "warnungen": warnungen,
    });
    let einheit_text = e.map_or_else(String::new, |e| e.to_string());
    let mut csv =
        String::from("monat;projekt;kunde;art;anzahl;ohne_preis;waehrung;einheit;summe;betrag\r\n");
    for ((monat, _, projekt, startlast), g) in &export {
        let projekt = (!projekt.is_empty()).then_some(projekt.as_str());
        let art = if *startlast { "startlast" } else { "aufruf" };
        let _ = write!(
            csv,
            "{};{};{};{};{};{};{};{};{};{}\r\n",
            monat.text(),
            projekt.unwrap_or(""),
            kunde(einstellung, projekt).unwrap_or(""),
            art,
            g.aufrufe + g.startlaeufe,
            g.ohne_preis,
            waehrung.unwrap_or(""),
            einheit_text,
            g.summe(),
            dezimal(g.summe(), e),
        );
    }
    Auswertung {
        ausgabe,
        csv,
        csv_zeilen: u64::try_from(export.len()).unwrap_or(u64::MAX),
    }
}

/// The lines of `aufrufe` (section 6.3), each without line feed, in the order of the chain.
#[must_use]
pub fn aufrufe(einstellung: &Einstellung, saetze: &[Satz], waehrung: Option<&str>) -> Vec<Value> {
    let e = einheit(einstellung, saetze);
    saetze
        .iter()
        .map(|s| {
            let projekt = s.projekt.as_deref();
            json!({"art": if s.startlast { "startlast" } else { "aufruf" }, "datei": s.datei, "einheit": e,
                "kosten": s.kosten.as_ref().map(|_| betrag(s, e).to_string()), "kunde": kunde(einstellung, projekt),
                "monat": s.monat.text(), "projekt": projekt, "route": s.route, "sitzung": s.sitzung,
                "waehrung": waehrung, "zeile": s.zeile, "zeit": s.zeit})
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{dezimal, faktor};

    #[test]
    fn dezimaltext() {
        assert_eq!(dezimal(3, Some(9)), "0.000000003");
        assert_eq!(dezimal(100, Some(9)), "0.000000100");
        assert_eq!(dezimal(12345, Some(2)), "123.45");
        assert_eq!(dezimal(7, Some(2)), "0.07");
        assert_eq!(dezimal(100, Some(2)), "1.00");
        assert_eq!(dezimal(5, Some(1)), "0.5");
        assert_eq!(dezimal(50, Some(1)), "5.0");
        assert_eq!(dezimal(7, Some(0)), "7");
        assert_eq!(dezimal(0, None), "0");
        assert_eq!(dezimal(0, Some(3)), "0.000");
    }

    #[test]
    fn faktoren() {
        assert_eq!(faktor(6, 9), 1000);
        assert_eq!(faktor(9, 9), 1);
        assert_eq!(faktor(0, 9), 1_000_000_000);
    }
}
