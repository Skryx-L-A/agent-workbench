//! Urteil-Dicts als Ansicht plus Änderungsliste und die V25-Entscheidung für `{"aktion": "keine"}`.

use crate::ml::{KLASSEN, KLASSEN_ANZAHL};
use crate::python::gleitkomma::summe;
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

/// Klasse, für die das V28-Tor die Modellentscheidung zulässt.
pub const KONV: &str = "konvertierung_schlecht";

/// Reihenfolge wie `v25_entscheidung.AKTIONEN`, je Klasse aus `ml::KLASSEN`.
const AKTIONEN: [&str; KLASSEN_ANZAHL] = [
    "mensch",
    "keine",
    "abwerten",
    "neu_konvertieren",
    "keine",
    "abwerten",
];

/// Zuweisungen `kopie[schluessel] = wert` in Reihenfolge auf eine Kopie des Python-Dicts.
pub type Aenderungen = Vec<(&'static str, Wert)>;

/// Klassenwahrscheinlichkeiten in der Reihenfolge des Python-Dicts.
pub type Wahrscheinlichkeiten = Vec<(String, f64)>;

pub fn ist_text(wert: &Wert, soll: &str) -> bool {
    matches!(wert, Wert::Text(t) if t == soll)
}

/// Die Schlüssel eines Urteil-Dicts, die Routing und Guards lesen; `None` heißt: Schlüssel fehlt.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Ansicht {
    pub aktion: Option<Wert>,
    pub klasse: Option<Wert>,
    pub bezug: Option<Wert>,
}

impl Ansicht {
    /// Aus einem Abbild; alles andere wirft in Python schon beim Kopieren oder Lesen.
    pub fn aus_wert(wert: &Wert) -> Ergebnis<Self> {
        if !matches!(wert, Wert::Abbild(_)) {
            return Err(Fehler::neu("TypeError: Abbild erwartet"));
        }
        Ok(Self {
            aktion: wert.feld("aktion").cloned(),
            klasse: wert.feld("klasse").cloned(),
            bezug: wert.feld("bezug").cloned(),
        })
    }

    pub fn aktion(&self) -> Ergebnis<&Wert> {
        self.aktion
            .as_ref()
            .ok_or_else(|| Fehler::neu("KeyError: aktion"))
    }

    pub fn klasse(&self) -> Ergebnis<&Wert> {
        self.klasse
            .as_ref()
            .ok_or_else(|| Fehler::neu("KeyError: klasse"))
    }

    /// `list(v.get("bezug", []))` für Listen und Tupel aus Text; andere Elemente und Typen
    /// rechnet Python (Ausnahme oder Zeichen-, Schlüssel- und Mengenreihenfolge).
    pub fn bezug_texte(&self) -> Ergebnis<Vec<&str>> {
        match &self.bezug {
            None => Ok(Vec::new()),
            Some(Wert::Liste(l) | Wert::Tupel(l)) => l
                .iter()
                .map(|e| {
                    e.als_text()
                        .ok_or_else(|| Fehler::neu("Abgelehnt: bezug ohne Text"))
                })
                .collect(),
            Some(Wert::Null | Wert::Bool(_) | Wert::Int(_) | Wert::Float(_)) => {
                Err(Fehler::neu("TypeError: bezug nicht iterierbar"))
            }
            Some(_) => Err(Fehler::neu("Abgelehnt: bezug")),
        }
    }
}

/// Ein Urteil im Lauf: die gelesenen Schlüssel nach den bisherigen Änderungen und die Änderungen selbst.
#[derive(Debug, Clone)]
pub struct Urteil {
    ansicht: Ansicht,
    aenderungen: Aenderungen,
}

impl Urteil {
    pub fn neu(ansicht: &Ansicht) -> Self {
        Self {
            ansicht: ansicht.clone(),
            aenderungen: Vec::new(),
        }
    }

    pub fn ansicht(&self) -> &Ansicht {
        &self.ansicht
    }

    /// `urteil[schluessel] = wert`.
    pub fn setze(&mut self, schluessel: &'static str, wert: Wert) {
        match schluessel {
            "aktion" => self.ansicht.aktion = Some(wert.clone()),
            "klasse" => self.ansicht.klasse = Some(wert.clone()),
            "bezug" => self.ansicht.bezug = Some(wert.clone()),
            _ => {}
        }
        self.aenderungen.push((schluessel, wert));
    }

    /// `urteil.update(andere)` in der Reihenfolge von `andere`.
    pub fn ueberlagere(&mut self, andere: Aenderungen) {
        for (schluessel, wert) in andere {
            self.setze(schluessel, wert);
        }
    }

    pub fn aenderungen(self) -> Aenderungen {
        self.aenderungen
    }
}

/// Wendet die Änderungen auf eine Kopie des Abbilds an: vorhandene Schlüssel behalten ihre Stelle,
/// neue kommen hinten an.
pub fn wende_an(original: &Wert, aenderungen: &Aenderungen) -> Ergebnis<Wert> {
    let Wert::Abbild(paare) = original else {
        return Err(Fehler::neu("Abbild erwartet"));
    };
    let mut paare = paare.clone();
    for (schluessel, wert) in aenderungen {
        match paare
            .iter_mut()
            .find(|(k, _)| k.als_text() == Some(schluessel))
        {
            Some((_, alt)) => *alt = wert.clone(),
            None => paare.push((Wert::Text((*schluessel).to_owned()), wert.clone())),
        }
    }
    Ok(Wert::Abbild(paare))
}

/// `{klasse: p}` aus einem Abbild mit Text-Schlüsseln und Float-Werten; Ganzzahlen und fremde Typen
/// rechnet Python (die Summe mischt dort `int` und `float`).
pub fn wahrscheinlichkeiten_aus_wert(wert: &Wert) -> Ergebnis<Wahrscheinlichkeiten> {
    let Wert::Abbild(paare) = wert else {
        return Err(Fehler::neu("Abgelehnt: Wahrscheinlichkeiten ohne Abbild"));
    };
    paare
        .iter()
        .map(|(k, v)| match (k, v) {
            (Wert::Text(k), Wert::Float(p)) => Ok((k.clone(), *p)),
            _ => Err(Fehler::neu("Abgelehnt: Wahrscheinlichkeiten")),
        })
        .collect()
}

pub fn wahrscheinlichkeiten_als_wert(w: &[(String, f64)]) -> Wert {
    Wert::Abbild(
        w.iter()
            .map(|(k, p)| (Wert::Text(k.clone()), Wert::Float(*p)))
            .collect(),
    )
}

/// Das Ergebnis von `v25_entscheidung.entscheide({"aktion": "keine"}, w)`.
#[derive(Debug, Clone)]
pub struct MlUrteil {
    pub klasse: &'static str,
    /// Die Einträge des Ergebnis-Dicts in dessen Reihenfolge.
    pub eintraege: Aenderungen,
}

/// `v25_entscheidung.entscheide({"aktion": "keine"}, w)` mit Abstention 0.0 und ohne Duplikatbeleg.
///
/// Ungültige Wahrscheinlichkeiten werfen in Python `ValueError`; hier ein Fehler.
pub fn v25_keine(w: &[(String, f64)]) -> Ergebnis<MlUrteil> {
    let ungueltig = || Fehler::neu("ValueError: ungueltige Klassenwahrscheinlichkeiten");
    if w.len() != KLASSEN_ANZAHL || !KLASSEN.iter().all(|k| w.iter().any(|(n, _)| n == k)) {
        return Err(ungueltig());
    }
    if w.iter()
        .any(|(_, p)| !p.is_finite() || *p < 0.0 || *p > 1.0)
    {
        return Err(ungueltig());
    }
    if (summe(w.iter().map(|(_, p)| *p)) - 1.0).abs() > 1e-8 {
        return Err(ungueltig());
    }
    let von = |klasse: &str| w.iter().find(|(n, _)| n == klasse).map_or(0.0, |(_, p)| *p);
    let mut bester = 0;
    for (i, k) in KLASSEN.iter().enumerate() {
        if von(k) > von(KLASSEN[bester]) {
            bester = i;
        }
    }
    let klasse = KLASSEN[bester];
    // Mit der Basis `{"aktion": "keine"}` greift weder der Basisguard noch die Abstention.
    let eintraege = vec![
        ("aktion", Wert::Text(AKTIONEN[bester].to_owned())),
        ("klasse", Wert::Text(klasse.to_owned())),
        ("konfidenz", Wert::Float(von(klasse))),
        ("entschieden_von", Wert::Text("v25:ml".to_owned())),
        ("regel_id", Wert::Text("v25:ml".to_owned())),
        ("bezug", Wert::Liste(Vec::new())),
        ("regel_spur", Wert::Liste(Vec::new())),
        ("merkmale", Wert::Liste(Vec::new())),
        ("wahrscheinlichkeiten", wahrscheinlichkeiten_als_wert(w)),
        ("abstention", Wert::Bool(false)),
        ("sicherheitsguard", Wert::Bool(false)),
    ];
    Ok(MlUrteil { klasse, eintraege })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gleichverteilt() -> Wahrscheinlichkeiten {
        KLASSEN
            .iter()
            .map(|k| ((*k).to_owned(), 1.0 / 6.0))
            .collect()
    }

    #[test]
    fn gleichstand_nimmt_die_erste_klasse() {
        let ml = v25_keine(&gleichverteilt()).unwrap();
        assert_eq!(ml.klasse, "duplikat");
        assert_eq!(ml.eintraege[0], ("aktion", Wert::Text("mensch".to_owned())));
    }

    #[test]
    fn ungueltige_wahrscheinlichkeiten_werfen() {
        let mut w = gleichverteilt();
        w[0].1 = 0.5;
        assert!(v25_keine(&w).is_err());
        let mut w = gleichverteilt();
        w[1].1 = f64::NAN;
        assert!(v25_keine(&w).is_err());
        let mut w = gleichverteilt();
        w[2].0 = "unbekannt".to_owned();
        assert!(v25_keine(&w).is_err());
        assert!(v25_keine(&gleichverteilt()[1..]).is_err());
    }

    #[test]
    fn aenderungen_behalten_die_stelle_vorhandener_schluessel() {
        let original = Wert::abbild([("b", Wert::Int(1)), ("a", Wert::Int(2))]);
        let neu = wende_an(
            &original,
            &vec![
                ("a", Wert::Int(3)),
                ("c", Wert::Int(4)),
                ("b", Wert::Int(5)),
            ],
        )
        .unwrap();
        let soll = Wert::abbild([
            ("b", Wert::Int(5)),
            ("a", Wert::Int(3)),
            ("c", Wert::Int(4)),
        ]);
        assert_eq!(neu, soll);
    }

    #[test]
    fn bezug_nach_python_regeln() {
        let mit = |bezug: Option<Wert>| Ansicht {
            bezug,
            ..Ansicht::default()
        };
        assert_eq!(mit(None).bezug_texte().unwrap(), Vec::<&str>::new());
        let liste = Wert::Liste(vec![Wert::Text("x".to_owned())]);
        assert_eq!(mit(Some(liste)).bezug_texte().unwrap(), vec!["x"]);
        let nicht_iterierbar = mit(Some(Wert::Null)).bezug_texte().unwrap_err();
        assert!(nicht_iterierbar.0.starts_with("TypeError"));
        assert!(
            mit(Some(Wert::Text("ab".to_owned())))
                .bezug_texte()
                .is_err()
        );
    }
}
