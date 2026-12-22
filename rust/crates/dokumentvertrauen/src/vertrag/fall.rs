//! Liest das JSONL-Fallformat `vertrauen-rust-faelle/1` des Prüfstands.

use std::collections::BTreeMap;
use std::io::BufRead;

use serde_json::Value;

use super::wert::Wert;
use super::{Ergebnis, Fehler};

pub const SCHEMA: &str = "vertrauen-rust-faelle/1";

#[derive(Debug, Clone, PartialEq)]
pub struct Fall {
    pub einheit: String,
    pub id: u64,
    pub eingabe: Wert,
    /// Aufgezeichnete Ausgabe in Fallformat-Darstellung (Floats als Hex-Tag).
    pub ausgabe: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Zeile {
    Asset { name: String, wert: Wert },
    Fall(Fall),
}

/// Liest zeilenweise, überspringt fremde Einheiten ohne Parsen und prüft Fall-IDs und Fallzahlen.
pub struct Leser<R> {
    quelle: R,
    nr: usize,
    gezaehlt: BTreeMap<String, u64>,
    ende: Option<BTreeMap<String, u64>>,
}

fn zwischen<'a>(zeile: &'a str, anfang: &str) -> Option<&'a str> {
    let rest = zeile.strip_prefix(anfang)?;
    rest.split_once('"').map(|(name, _)| name)
}

/// Einheit und Fall-ID aus den hinteren Schlüsseln einer Fallzeile (Schlüssel sind sortiert).
fn fallkopf(zeile: &str) -> Option<(&str, u64)> {
    let pos = zeile.rfind(",\"einheit\":\"")?;
    let rest = &zeile[pos + ",\"einheit\":\"".len()..];
    let (einheit, rest) = rest.split_once('"')?;
    let id = rest.strip_prefix(",\"id\":")?.strip_suffix('}')?.trim_end();
    Some((einheit, id.parse().ok()?))
}

impl<R: BufRead> Leser<R> {
    pub fn neu(mut quelle: R) -> Ergebnis<Self> {
        let mut kopf = String::new();
        quelle
            .read_line(&mut kopf)
            .map_err(|e| Fehler::neu(e.to_string()))?;
        let kopf: Value =
            serde_json::from_str(&kopf).map_err(|_| Fehler::neu("Fallkopf ist kein JSON"))?;
        if kopf.get("schema").and_then(Value::as_str) != Some(SCHEMA) {
            return Err(Fehler::neu("Unbekanntes Fall-Schema"));
        }
        Ok(Self {
            quelle,
            nr: 1,
            gezaehlt: BTreeMap::new(),
            ende: None,
        })
    }

    /// Anzahl der bisher gelesenen Fälle je Einheit, auch der übersprungenen.
    pub fn gezaehlt(&self) -> &BTreeMap<String, u64> {
        &self.gezaehlt
    }

    /// Nächstes gewünschtes Asset oder nächster Fall; `None` nach dem geprüften Abschluss.
    pub fn weiter(
        &mut self,
        asset_gewuenscht: impl Fn(&str) -> bool,
        einheit_gewuenscht: impl Fn(&str) -> bool,
    ) -> Ergebnis<Option<Zeile>> {
        let mut zeile = String::new();
        loop {
            zeile.clear();
            let n = self
                .quelle
                .read_line(&mut zeile)
                .map_err(|e| Fehler::neu(e.to_string()))?;
            if n == 0 {
                return match &self.ende {
                    Some(ende) if *ende == self.gezaehlt => Ok(None),
                    _ => Err(Fehler::neu("Fallzahlen fehlen oder stimmen nicht")),
                };
            }
            self.nr += 1;
            let nr = self.nr;
            let zeile = zeile.trim_end_matches('\n');
            if self.ende.is_some() {
                return Err(Fehler::neu(format!("Zeile {nr}: Daten nach dem Abschluss")));
            }
            if let Some(name) = zwischen(zeile, "{\"asset\":\"") {
                if !asset_gewuenscht(name) {
                    continue;
                }
                let objekt = parse(zeile, nr)?;
                let wert = Wert::aus_json(&objekt["wert"])?;
                return Ok(Some(Zeile::Asset {
                    name: name.to_owned(),
                    wert,
                }));
            }
            if zeile.starts_with("{\"ende\":") {
                let objekt = parse(zeile, nr)?;
                let ende = objekt["ende"]
                    .as_object()
                    .ok_or_else(|| Fehler::neu("Abschluss ohne Fallzahlen"))?
                    .iter()
                    .map(|(k, v)| v.as_u64().map(|n| (k.clone(), n)))
                    .collect::<Option<BTreeMap<_, _>>>()
                    .ok_or_else(|| Fehler::neu("Abschluss mit ungültiger Fallzahl"))?;
                self.ende = Some(ende);
                continue;
            }
            if let Some((einheit, id)) = fallkopf(zeile)
                && !einheit_gewuenscht(einheit)
            {
                self.zaehle(einheit.to_owned(), Some(id), nr)?;
                continue;
            }
            let objekt = parse(zeile, nr)?;
            let einheit = objekt["einheit"]
                .as_str()
                .ok_or_else(|| Fehler::neu(format!("Zeile {nr}: Einheit fehlt")))?
                .to_owned();
            let id = objekt["id"].as_u64();
            self.zaehle(einheit.clone(), id, nr)?;
            if !einheit_gewuenscht(&einheit) {
                continue;
            }
            return Ok(Some(Zeile::Fall(Fall {
                id: id.unwrap_or_default(),
                eingabe: Wert::aus_json(&objekt["eingabe"])?,
                ausgabe: objekt["ausgabe"].clone(),
                einheit,
            })));
        }
    }

    fn zaehle(&mut self, einheit: String, id: Option<u64>, nr: usize) -> Ergebnis<()> {
        let zaehler = self.gezaehlt.entry(einheit).or_insert(0);
        *zaehler += 1;
        if id != Some(*zaehler) {
            return Err(Fehler::neu(format!("Zeile {nr}: ungültige Fall-ID")));
        }
        Ok(())
    }
}

fn parse(zeile: &str, nr: usize) -> Ergebnis<Value> {
    serde_json::from_str(zeile).map_err(|e| Fehler::neu(format!("Zeile {nr}: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn datei(zeilen: &[&str]) -> Vec<u8> {
        zeilen.join("\n").into_bytes()
    }

    #[test]
    fn liest_ueberspringt_und_prueft_abschluss() {
        let roh = datei(&[
            r#"{"schema":"vertrauen-rust-faelle/1"}"#,
            r#"{"asset":"a","wert":{"f64":"3ff0000000000000"}}"#,
            r#"{"ausgabe":"x","eingabe":{"map":[["text","t"]]},"einheit":"k2.bits","id":1}"#,
            r#"{"ausgabe":"y","eingabe":{"map":[]},"einheit":"k2.p","id":1}"#,
            r#"{"ende":{"k2.bits":1,"k2.p":1}}"#,
        ]);
        let mut leser = Leser::neu(&roh[..]).unwrap();
        let wunsch = |e: &str| e == "k2.p";
        let Zeile::Asset { name, wert } = leser.weiter(|_| true, wunsch).unwrap().unwrap() else {
            panic!("Asset erwartet")
        };
        assert_eq!((name.as_str(), wert), ("a", Wert::Float(1.0)));
        let Zeile::Fall(fall) = leser.weiter(|_| true, wunsch).unwrap().unwrap() else {
            panic!("Fall erwartet")
        };
        assert_eq!((fall.einheit.as_str(), fall.id), ("k2.p", 1));
        assert_eq!(leser.weiter(|_| true, wunsch).unwrap(), None);
    }

    #[test]
    fn abgeschnittene_datei_gilt_nicht_als_erfolg() {
        let roh = datei(&[r#"{"schema":"vertrauen-rust-faelle/1"}"#]);
        let mut leser = Leser::neu(&roh[..]).unwrap();
        assert!(leser.weiter(|_| true, |_| true).is_err());
        assert!(Leser::neu(&b"{\"schema\":\"x\"}"[..]).is_err());
    }
}
