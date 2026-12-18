//! The JSON reader of every file of the transition: a duplicate key in any object is an error (contract, section 2).
//!
//! `serde_json::Value` keeps the last value of a repeated key and so can hide a stricter entry. This reader builds the same
//! `Value`, but an object with a repeated key is an error (fail closed). A BOM, bytes that are no UTF-8 and text after the
//! value are errors too. The small helpers below read the forms the files share; each gives `None` for a wrong form.

use std::collections::BTreeMap;
use std::fmt;

use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Number, Value};

/// A `Value` that was read without a duplicate key.
struct OhneDoppel(Value);

/// Reads the visitor's values; every container recurses through [`OhneDoppel`].
struct Besucher;

impl<'de> Visitor<'de> for Besucher {
    type Value = OhneDoppel;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any JSON value")
    }

    fn visit_bool<E: de::Error>(self, b: bool) -> Result<OhneDoppel, E> {
        Ok(OhneDoppel(Value::Bool(b)))
    }

    fn visit_i64<E: de::Error>(self, n: i64) -> Result<OhneDoppel, E> {
        Ok(OhneDoppel(Value::Number(n.into())))
    }

    fn visit_u64<E: de::Error>(self, n: u64) -> Result<OhneDoppel, E> {
        Ok(OhneDoppel(Value::Number(n.into())))
    }

    fn visit_f64<E: de::Error>(self, n: f64) -> Result<OhneDoppel, E> {
        Number::from_f64(n)
            .map(|n| OhneDoppel(Value::Number(n)))
            .ok_or_else(|| E::custom("number is not finite"))
    }

    fn visit_str<E: de::Error>(self, s: &str) -> Result<OhneDoppel, E> {
        Ok(OhneDoppel(Value::String(s.to_owned())))
    }

    fn visit_unit<E: de::Error>(self) -> Result<OhneDoppel, E> {
        Ok(OhneDoppel(Value::Null))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<OhneDoppel, A::Error> {
        let mut liste = Vec::new();
        while let Some(OhneDoppel(x)) = seq.next_element()? {
            liste.push(x);
        }
        Ok(OhneDoppel(Value::Array(liste)))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<OhneDoppel, A::Error> {
        let mut objekt = Map::new();
        while let Some(schluessel) = map.next_key::<String>()? {
            let OhneDoppel(wert) = map.next_value()?;
            if objekt.contains_key(&schluessel) {
                return Err(de::Error::custom(format!("duplicate key {schluessel:?}")));
            }
            objekt.insert(schluessel, wert);
        }
        Ok(OhneDoppel(Value::Object(objekt)))
    }
}

impl<'de> Deserialize<'de> for OhneDoppel {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_any(Besucher)
    }
}

/// Reads one JSON value from `eingabe`.
///
/// # Errors
///
/// Bad JSON, text after the value, bytes that are no UTF-8, a BOM, a number out of range or a duplicate key in any object.
pub fn lesen(eingabe: &[u8]) -> Result<Value, serde_json::Error> {
    serde_json::from_slice::<OhneDoppel>(eingabe).map(|x| x.0)
}

/// Whether `objekt` has every key of `pflicht` and no key outside `pflicht` and `wahlfrei`.
#[must_use]
pub fn genau(objekt: &Map<String, Value>, pflicht: &[&str], wahlfrei: &[&str]) -> bool {
    pflicht.iter().all(|k| objekt.contains_key(*k))
        && objekt
            .keys()
            .all(|k| pflicht.contains(&k.as_str()) || wahlfrei.contains(&k.as_str()))
}

/// The text of a string value.
#[must_use]
pub fn text(wert: Option<&Value>) -> Option<&str> {
    wert.and_then(Value::as_str)
}

/// The strings of a list value; `None` if it is no list or an item is no string.
#[must_use]
pub fn text_liste(wert: &Value) -> Option<Vec<String>> {
    let Value::Array(liste) = wert else {
        return None;
    };
    liste
        .iter()
        .map(|x| x.as_str().map(str::to_owned))
        .collect()
}

/// An object whose values are all strings.
#[must_use]
pub fn text_karte(wert: &Value) -> Option<BTreeMap<String, String>> {
    let Value::Object(objekt) = wert else {
        return None;
    };
    objekt
        .iter()
        .map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_owned())))
        .collect()
}

/// Whether the value is the whole number 1 (not `true`, not `1.0`).
#[must_use]
pub fn ist_eins(wert: Option<&Value>) -> bool {
    matches!(wert, Some(Value::Number(n)) if n.as_i64() == Some(1))
}

/// Whether `text` is a sha256 in lower case hex.
#[must_use]
pub fn ist_sha256(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}
