//! `qualitaet.aktions_kennzahlen(vorh, rows)`: Zähler und Anteile der vorhergesagten und erwarteten Aktionen.

use std::collections::BTreeMap;

use super::{ENTFERNEND, Vorhersagen, Zeile, anteil, ganz, text, texte};
use crate::vertrag::wert::Wert;

/// Ergebnis von `aktions_kennzahlen` (Zähler; die Anteile bildet `als_wert`).
#[derive(Debug, Clone, PartialEq)]
pub struct Aktionen {
    pub n: usize,
    pub entfernt: usize,
    pub entfernt_falsch: usize,
    pub gold_entfernen: usize,
    pub gold_entfernen_getroffen: usize,
    pub mensch_vorhergesagt: usize,
    pub gold_mensch: usize,
    pub gold_mensch_getroffen: usize,
    pub falsche_eskalation: usize,
    pub gleich: usize,
    pub n_mit_erwartung: usize,
    /// `(erwartet, vorhergesagt)` mit Anzahl, nach Paar sortiert; fehlende Vorhersage heißt `fehlend`.
    pub matrix: Vec<((String, String), usize)>,
    /// Chunk-IDs der falschen Entfernungen, sortiert.
    pub falsch_entfernt_ids: Vec<String>,
}

fn entfernend(aktion: Option<&str>) -> bool {
    aktion.is_some_and(|a| ENTFERNEND.contains(&a))
}

/// Setzt eindeutige Chunk-IDs voraus (`pruefe_eindeutig`).
pub fn aktions_kennzahlen(zeilen: &[&Zeile], vorh: &Vorhersagen) -> Aktionen {
    let mut a = Aktionen {
        n: zeilen.len(),
        entfernt: 0,
        entfernt_falsch: 0,
        gold_entfernen: 0,
        gold_entfernen_getroffen: 0,
        mensch_vorhergesagt: 0,
        gold_mensch: 0,
        gold_mensch_getroffen: 0,
        falsche_eskalation: 0,
        gleich: 0,
        n_mit_erwartung: 0,
        matrix: Vec::new(),
        falsch_entfernt_ids: Vec::new(),
    };
    let mut matrix: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    for z in zeilen {
        let erwartet = z.aktion_erwartet.as_deref();
        let aktion = vorh.get(&z.chunk_id).map(|v| v.aktion.as_str());
        let ent = entfernend(aktion);
        let gold_ent = entfernend(erwartet);
        let mensch = aktion == Some("mensch");
        let gold_mensch = erwartet == Some("mensch");
        a.entfernt += usize::from(ent);
        if ent && !gold_ent {
            a.entfernt_falsch += 1;
            a.falsch_entfernt_ids.push(z.chunk_id.clone());
        }
        a.gold_entfernen += usize::from(gold_ent);
        a.gold_entfernen_getroffen += usize::from(gold_ent && ent);
        a.mensch_vorhergesagt += usize::from(mensch);
        a.gold_mensch += usize::from(gold_mensch);
        a.gold_mensch_getroffen += usize::from(gold_mensch && mensch);
        a.falsche_eskalation += usize::from(mensch && !gold_mensch);
        if let Some(e) = erwartet {
            a.n_mit_erwartung += 1;
            a.gleich += usize::from(aktion == Some(e));
            *matrix.entry((e, aktion.unwrap_or("fehlend"))).or_default() += 1;
        }
    }
    a.matrix = matrix
        .into_iter()
        .map(|((e, v), n)| ((e.to_owned(), v.to_owned()), n))
        .collect();
    a.falsch_entfernt_ids.sort();
    a
}

impl Aktionen {
    pub fn mensch_recall(&self) -> Option<f64> {
        (self.gold_mensch != 0).then(|| self.gold_mensch_getroffen as f64 / self.gold_mensch as f64)
    }

    pub fn aktion_uebereinstimmung(&self) -> Option<f64> {
        (self.n_mit_erwartung != 0).then(|| self.gleich as f64 / self.n_mit_erwartung as f64)
    }

    /// Das dict von Python in dessen Schlüsselreihenfolge; `falsch_entfernt_ids` nur mit `mit_ids`
    /// (die Aufrufer in `v25_cv` und `v26_cv` entfernen den Schlüssel).
    pub fn als_wert(&self, mit_ids: bool) -> Wert {
        let optional = |x: Option<f64>| x.map_or(Wert::Null, Wert::Float);
        let matrix = self
            .matrix
            .iter()
            .map(|((e, v), n)| (text(&format!("{e} → {v}")), ganz(*n)))
            .collect();
        let mut paare = vec![
            ("n", ganz(self.n)),
            ("entfernt", ganz(self.entfernt)),
            ("entfernt_falsch", ganz(self.entfernt_falsch)),
            (
                "fehlerquote_entfernen",
                anteil(self.entfernt_falsch, self.entfernt),
            ),
            ("falsch_je_zeile", anteil(self.entfernt_falsch, self.n)),
            ("gold_entfernen", ganz(self.gold_entfernen)),
            (
                "recall_entfernen",
                anteil(self.gold_entfernen_getroffen, self.gold_entfernen),
            ),
            ("mensch_vorhergesagt", ganz(self.mensch_vorhergesagt)),
            ("mensch_rate", anteil(self.mensch_vorhergesagt, self.n)),
            ("gold_mensch", ganz(self.gold_mensch)),
            ("mensch_recall", optional(self.mensch_recall())),
            ("falsche_eskalation", ganz(self.falsche_eskalation)),
            (
                "aktion_uebereinstimmung",
                optional(self.aktion_uebereinstimmung()),
            ),
            ("n_mit_erwartung", ganz(self.n_mit_erwartung)),
            ("matrix", Wert::Abbild(matrix)),
        ];
        if mit_ids {
            paare.push(("falsch_entfernt_ids", texte(&self.falsch_entfernt_ids)));
        }
        Wert::Abbild(paare.into_iter().map(|(k, v)| (text(k), v)).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::super::testdaten::satz;
    use super::*;

    #[test]
    fn zaehler_anteile_und_matrix_folgen_python() {
        let (zeilen, vorh, _) = satz();
        let refs: Vec<&Zeile> = zeilen.iter().collect();
        let a = aktions_kennzahlen(&refs, &vorh);
        // Entfernt: b (richtig) und d (falsch: erwartet keine). Eskalation: c#0 richtig, c#1 falsch.
        assert_eq!((a.n, a.entfernt, a.entfernt_falsch), (6, 2, 1));
        assert_eq!((a.gold_entfernen, a.gold_entfernen_getroffen), (1, 1));
        assert_eq!(
            (a.mensch_vorhergesagt, a.gold_mensch, a.falsche_eskalation),
            (2, 1, 1)
        );
        assert_eq!((a.gleich, a.n_mit_erwartung), (3, 5));
        assert_eq!(a.falsch_entfernt_ids, ["d.md#0"]);
        assert_eq!(a.matrix[0].0, ("abwerten".to_owned(), "keine".to_owned()));
        let wert = a.als_wert(false);
        assert_eq!(wert.feld("fehlerquote_entfernen"), Some(&Wert::Float(0.5)));
        assert_eq!(
            wert.feld("aktion_uebereinstimmung"),
            Some(&Wert::Float(0.6))
        );
        assert_eq!(
            wert.feld("matrix").and_then(|m| m.feld("abwerten → keine")),
            Some(&Wert::Int(1))
        );
        assert!(wert.feld("falsch_entfernt_ids").is_none());
        assert!(a.als_wert(true).feld("falsch_entfernt_ids").is_some());
    }

    #[test]
    fn leere_und_fehlende_vorhersagen_geben_none_und_fehlend() {
        let a = aktions_kennzahlen(&[], &Vorhersagen::new());
        let w = a.als_wert(false);
        for schluessel in [
            "fehlerquote_entfernen",
            "falsch_je_zeile",
            "mensch_rate",
            "mensch_recall",
        ] {
            assert_eq!(w.feld(schluessel), Some(&Wert::Null), "{schluessel}");
        }
        let (zeilen, _, _) = satz();
        let refs: Vec<&Zeile> = zeilen.iter().collect();
        let a = aktions_kennzahlen(&refs, &Vorhersagen::new());
        assert_eq!((a.entfernt, a.gleich), (0, 0));
        let fehlend = a
            .matrix
            .iter()
            .find(|((e, v), _)| e == "keine" && v == "fehlend");
        assert_eq!(fehlend.map(|(_, n)| *n), Some(2));
    }
}
