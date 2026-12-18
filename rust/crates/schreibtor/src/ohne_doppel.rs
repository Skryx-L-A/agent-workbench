//! A JSON reader that refuses a duplicate key in any object, on every level (contract, section 7).
//!
//! `serde_json::Value` keeps the last value of a repeated key and so can hide a stricter entry. This reader builds the same
//! `Value`, but an object with a repeated key is an error (fail closed). Keys are compared after decoding: `{"a":1,"a":2}`
//! has a duplicate, and so has `{"a\n":1,"a\u000a":2}`.

use std::fmt;

use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Number, Value};

/// A `Value` that was read without a duplicate key.
struct OhneDoppel(Value);

/// Reads the values; every container recurses through [`OhneDoppel`].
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

/// Reads one JSON value from `eingabe`; trailing text, bad JSON or a duplicate key in any object is an error.
///
/// # Errors
///
/// Returns the error of the reader.
pub fn lesen(eingabe: &[u8]) -> Result<Value, serde_json::Error> {
    serde_json::from_slice::<OhneDoppel>(eingabe).map(|x| x.0)
}
