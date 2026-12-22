//! Wertemodell des Fallformats mit geordneten Maps, Tupeln, Mengen, Bytes und exakten Floats.

use serde_json::{Value, json};

use super::f64hex;
use super::json::ascii_maskieren;
use super::{Ergebnis, Fehler};

#[derive(Debug, Clone, PartialEq)]
pub enum Wert {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
    Bytes(Vec<u8>),
    Liste(Vec<Wert>),
    Tupel(Vec<Wert>),
    Menge(Vec<Wert>),
    /// Geordnete Schlüssel-Wert-Paare wie ein Python-Dict.
    Abbild(Vec<(Wert, Wert)>),
}

fn hex_zu_bytes(hex: &str) -> Ergebnis<Vec<u8>> {
    if !hex.len().is_multiple_of(2) || !hex.is_ascii() {
        return Err(Fehler::neu("Ungültiges bytes-Hex"));
    }
    (0..hex.len() / 2)
        .map(|i| {
            u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).map_err(|e| Fehler::neu(e.to_string()))
        })
        .collect()
}

fn bytes_zu_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn liste(wert: &Value) -> Ergebnis<Vec<Wert>> {
    wert.as_array()
        .ok_or_else(|| Fehler::neu("Liste erwartet"))?
        .iter()
        .map(Wert::aus_json)
        .collect()
}

impl Wert {
    pub fn aus_json(wert: &Value) -> Ergebnis<Wert> {
        Ok(match wert {
            Value::Null => Wert::Null,
            Value::Bool(b) => Wert::Bool(*b),
            Value::Number(zahl) => Wert::Int(
                zahl.as_i64()
                    .ok_or_else(|| Fehler::neu("Nur ganze Zahlen (i64) gehören zum Format"))?,
            ),
            Value::String(text) => Wert::Text(text.clone()),
            Value::Array(_) => Wert::Liste(liste(wert)?),
            Value::Object(objekt) => {
                let mut eintraege = objekt.iter();
                let (Some((art, daten)), None) = (eintraege.next(), eintraege.next()) else {
                    return Err(Fehler::neu("Format-Tag erwartet"));
                };
                match art.as_str() {
                    "f64" => Wert::Float(f64hex::aus_hex(daten.as_str().unwrap_or_default())?),
                    "bytes" => Wert::Bytes(hex_zu_bytes(daten.as_str().unwrap_or_default())?),
                    "tuple" => Wert::Tupel(liste(daten)?),
                    "set" => Wert::Menge(liste(daten)?),
                    "map" => Wert::Abbild(
                        daten
                            .as_array()
                            .ok_or_else(|| Fehler::neu("map erwartet Paare"))?
                            .iter()
                            .map(|paar| match paar.as_array().map(Vec::as_slice) {
                                Some([k, v]) => Ok((Wert::aus_json(k)?, Wert::aus_json(v)?)),
                                _ => Err(Fehler::neu("map erwartet Paare")),
                            })
                            .collect::<Ergebnis<_>>()?,
                    ),
                    andere => return Err(Fehler::neu(format!("Unbekannter Typ: {andere}"))),
                }
            }
        })
    }

    pub fn zu_json(&self) -> Value {
        match self {
            Wert::Null => Value::Null,
            Wert::Bool(b) => Value::Bool(*b),
            Wert::Int(i) => json!(i),
            Wert::Float(x) => json!({ "f64": f64hex::zu_hex(*x) }),
            Wert::Text(t) => Value::String(t.clone()),
            Wert::Bytes(b) => json!({ "bytes": bytes_zu_hex(b) }),
            Wert::Liste(l) => Value::Array(l.iter().map(Wert::zu_json).collect()),
            Wert::Tupel(l) => json!({ "tuple": l.iter().map(Wert::zu_json).collect::<Vec<_>>() }),
            Wert::Menge(l) => {
                let mut elemente: Vec<(String, Value)> = l
                    .iter()
                    .map(Wert::zu_json)
                    .map(|v| (ascii_maskieren(&v.to_string()), v))
                    .collect();
                elemente.sort_by(|a, b| a.0.cmp(&b.0));
                json!({ "set": elemente.into_iter().map(|(_, v)| v).collect::<Vec<_>>() })
            }
            Wert::Abbild(paare) => {
                let paare: Vec<Value> = paare
                    .iter()
                    .map(|(k, v)| json!([k.zu_json(), v.zu_json()]))
                    .collect();
                json!({ "map": paare })
            }
        }
    }

    pub fn als_text(&self) -> Option<&str> {
        match self {
            Wert::Text(t) => Some(t),
            _ => None,
        }
    }

    pub fn als_liste(&self) -> Option<&[Wert]> {
        match self {
            Wert::Liste(l) | Wert::Tupel(l) => Some(l),
            _ => None,
        }
    }

    pub fn als_int(&self) -> Option<i64> {
        match self {
            Wert::Int(i) => Some(*i),
            _ => None,
        }
    }

    /// Wert zu einem Text-Schlüssel eines Abbilds.
    pub fn feld(&self, name: &str) -> Option<&Wert> {
        match self {
            Wert::Abbild(paare) => paare
                .iter()
                .find(|(k, _)| k.als_text() == Some(name))
                .map(|(_, v)| v),
            _ => None,
        }
    }

    /// Abbild mit Text-Schlüsseln aus Paaren in Reihenfolge.
    pub fn abbild<const N: usize>(paare: [(&str, Wert); N]) -> Wert {
        Wert::Abbild(
            paare
                .into_iter()
                .map(|(k, v)| (Wert::Text(k.to_owned()), v))
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rundreise_erhaelt_floats_maps_und_mengen() {
        let wert = Wert::abbild([
            ("z", Wert::Float(-0.0)),
            (
                "a",
                Wert::Tupel(vec![Wert::Int(3), Wert::Null, Wert::Bytes(vec![0, 0xc3])]),
            ),
            ("m", Wert::Menge(vec![Wert::Int(3), Wert::Int(1)])),
        ]);
        let json = wert.zu_json();
        assert_eq!(Wert::aus_json(&json).unwrap().zu_json(), json);
        assert_eq!(json["map"][0][1]["f64"], "8000000000000000");
        assert_eq!(json["map"][2][1]["set"], serde_json::json!([1, 3]));
    }

    #[test]
    fn unbekannte_tags_scheitern() {
        assert!(Wert::aus_json(&serde_json::json!({"x": 1})).is_err());
        assert!(Wert::aus_json(&serde_json::json!(1.5)).is_err());
    }
}
