//! Wortliste für kalibrierungsgebundene K1-Merkmale.

use formate::kette::sha256_hex;
use rustc_hash::{FxHashMap, FxHashSet};

use super::text::woerter;
use crate::k2::modell::MODELL_SCHEMA;
use crate::python::text::casefold;
use crate::vertrag::json::kanonisch;
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

const ART: &str = "wortliste";

/// Menge bekannter Wörter. Prüft auch zweiteilige Komposita mit optionalem Fugen-s.
pub struct Wortliste(FxHashSet<String>);

impl Wortliste {
    pub fn neu(woerter: impl IntoIterator<Item = String>) -> Self {
        Self(woerter.into_iter().collect())
    }

    pub fn bekannt(&self, wort: &str) -> bool {
        let w = casefold(wort);
        if self.0.contains(w.as_str()) {
            return true;
        }
        let laenge = w.chars().count();
        if laenge < 8 {
            return false;
        }
        w.char_indices().skip(3).take(laenge - 5).any(|(i, _)| {
            let (vorn, hinten) = w.split_at(i);
            let vorn_bekannt = || {
                self.0.contains(vorn) || vorn.strip_suffix('s').is_some_and(|v| self.0.contains(v))
            };
            self.0.contains(hinten) && vorn_bekannt()
        })
    }

    pub fn sortierte_woerter(&self) -> Vec<&str> {
        let mut woerter: Vec<_> = self.0.iter().map(String::as_str).collect();
        woerter.sort_unstable();
        woerter
    }

    fn inhalt(&self) -> Wert {
        Wert::Liste(
            self.sortierte_woerter()
                .into_iter()
                .map(|w| Wert::Text(w.to_owned()))
                .collect(),
        )
    }

    /// Lädt die Wortliste und prüft die Prüfsumme über den unveränderten Dateiinhalt.
    pub fn aus_wert(daten: &Wert) -> Ergebnis<Self> {
        let feld = |name| {
            daten
                .feld(name)
                .ok_or_else(|| Fehler::neu(format!("Wortliste: {name} fehlt")))
        };
        if feld("schema")?.als_text() != Some(MODELL_SCHEMA)
            || feld("art")?.als_text() != Some(ART)
            || feld("herkunft")?.als_text() != Some("kalibrierung")
        {
            return Err(Fehler::neu("Wortliste: Schema, Art oder Herkunft"));
        }
        let version = feld("version")?;
        let inhalt = feld("inhalt")?;
        if feld("sha256")?.als_text() != Some(&pruefsumme(version, inhalt)?) {
            return Err(Fehler::neu("Wortliste: Prüfsumme"));
        }
        let woerter = inhalt
            .als_liste()
            .ok_or_else(|| Fehler::neu("Wortliste: Wortliste erwartet"))?
            .iter()
            .map(|w| {
                w.als_text()
                    .map(str::to_owned)
                    .ok_or_else(|| Fehler::neu("Wortliste: Text erwartet"))
            })
            .collect::<Ergebnis<Vec<_>>>()?;
        Ok(Self::neu(woerter))
    }

    /// Gibt die Modelldatei in der Schlüsselreihenfolge der Python-Referenz aus.
    pub fn als_wert(&self, version: &str) -> Ergebnis<Wert> {
        let inhalt = self.inhalt();
        let version = Wert::Text(version.to_owned());
        let sha = Wert::Text(pruefsumme(&version, &inhalt)?);
        Ok(Wert::abbild([
            ("schema", Wert::Text(MODELL_SCHEMA.to_owned())),
            ("art", Wert::Text(ART.to_owned())),
            ("version", version),
            ("herkunft", Wert::Text("kalibrierung".to_owned())),
            ("inhalt", inhalt),
            ("sha256", sha),
        ]))
    }
}

fn pruefsumme(version: &Wert, inhalt: &Wert) -> Ergebnis<String> {
    let rumpf = Wert::abbild([
        ("schema", Wert::Text(MODELL_SCHEMA.to_owned())),
        ("art", Wert::Text(ART.to_owned())),
        ("version", version.clone()),
        ("inhalt", inhalt.clone()),
    ]);
    Ok(sha256_hex(kanonisch(&rumpf)?.as_bytes()))
}

/// Baut die Liste aus allen Wörtern ab drei Codepunkten in den Kalibrierungstexten.
pub fn baue_wortliste(texte: &[&str], min_haeufigkeit: usize) -> Wortliste {
    let alle = || texte.iter().flat_map(|text| woerter(text, 3)).map(casefold);
    if min_haeufigkeit <= 1 {
        return Wortliste::neu(alle());
    }
    let mut haeufigkeiten = FxHashMap::<String, usize>::default();
    for wort in alle() {
        *haeufigkeiten.entry(wort).or_default() += 1;
    }
    let haeufig = haeufigkeiten
        .into_iter()
        .filter_map(|(w, n)| (n >= min_haeufigkeit).then_some(w));
    Wortliste::neu(haeufig)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wortliste_faltet_zaehlt_und_erkennt_komposita() {
        let texte = ["größen STRASSE ١Archiv x_Archiv²", "GRÖSSEN Straße Archiv"];
        let liste = baue_wortliste(&texte, 2);
        assert_eq!(liste.sortierte_woerter(), ["archiv", "grössen", "strasse"]);
        assert!(liste.bekannt("Straße"));
        assert!(liste.bekannt("GrößenArchiv"));
        assert!(liste.bekannt("ArchivSstraße"));
        assert!(!liste.bekannt("Archiv²"));
    }
}
