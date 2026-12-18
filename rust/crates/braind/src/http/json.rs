//! Part a: a strict JSON reader for request bodies (contract `braind`, section 2.2): UTF-8 only, at most 64 levels of depth,
//! no duplicate key in an object, nothing after the value.

use serde_json::{Map, Number, Value};

use crate::typen::grenzen;

/// Reads `bytes` as one JSON value. `None` means the body breaks a rule of section 2.2 (the caller answers 400).
#[must_use]
pub fn lesen(bytes: &[u8]) -> Option<Value> {
    let text = std::str::from_utf8(bytes).ok()?;
    let mut leser = Leser {
        b: text.as_bytes(),
        t: text,
        p: 0,
    };
    leser.leer();
    let wert = leser.wert(0)?;
    leser.leer();
    (leser.p == leser.b.len()).then_some(wert)
}

struct Leser<'a> {
    b: &'a [u8],
    t: &'a str,
    p: usize,
}

impl Leser<'_> {
    fn leer(&mut self) {
        while matches!(self.b.get(self.p), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.p += 1;
        }
    }

    fn naechstes(&self) -> Option<u8> {
        self.b.get(self.p).copied()
    }

    fn wort(&mut self, literal: &str, wert: Value) -> Option<Value> {
        if self.b.get(self.p..)?.starts_with(literal.as_bytes()) {
            self.p += literal.len();
            Some(wert)
        } else {
            None
        }
    }

    fn wert(&mut self, tiefe: usize) -> Option<Value> {
        if tiefe >= grenzen::TIEFE {
            return None;
        }
        match self.naechstes()? {
            b'{' => self.objekt(tiefe),
            b'[' => self.liste(tiefe),
            b'"' => self.text().map(Value::String),
            b't' => self.wort("true", Value::Bool(true)),
            b'f' => self.wort("false", Value::Bool(false)),
            b'n' => self.wort("null", Value::Null),
            b'-' | b'0'..=b'9' => self.zahl(),
            _ => None,
        }
    }

    fn objekt(&mut self, tiefe: usize) -> Option<Value> {
        self.p += 1;
        let mut karte = Map::new();
        self.leer();
        if self.naechstes()? == b'}' {
            self.p += 1;
            return Some(Value::Object(karte));
        }
        loop {
            self.leer();
            if self.naechstes()? != b'"' {
                return None;
            }
            let name = self.text()?;
            self.leer();
            if self.naechstes()? != b':' {
                return None;
            }
            self.p += 1;
            self.leer();
            let wert = self.wert(tiefe + 1)?;
            if karte.insert(name, wert).is_some() {
                return None;
            }
            self.leer();
            match self.naechstes()? {
                b',' => self.p += 1,
                b'}' => {
                    self.p += 1;
                    return Some(Value::Object(karte));
                }
                _ => return None,
            }
        }
    }

    fn liste(&mut self, tiefe: usize) -> Option<Value> {
        self.p += 1;
        let mut liste = Vec::new();
        self.leer();
        if self.naechstes()? == b']' {
            self.p += 1;
            return Some(Value::Array(liste));
        }
        loop {
            self.leer();
            liste.push(self.wert(tiefe + 1)?);
            self.leer();
            match self.naechstes()? {
                b',' => self.p += 1,
                b']' => {
                    self.p += 1;
                    return Some(Value::Array(liste));
                }
                _ => return None,
            }
        }
    }

    /// A string: the end is found by hand (escapes skipped), the content is decoded by `serde_json`.
    fn text(&mut self) -> Option<String> {
        let anfang = self.p;
        self.p += 1;
        loop {
            match self.naechstes()? {
                b'"' => {
                    self.p += 1;
                    break;
                }
                b'\\' => self.p += 2,
                _ => self.p += 1,
            }
        }
        serde_json::from_str::<String>(self.t.get(anfang..self.p)?).ok()
    }

    fn zahl(&mut self) -> Option<Value> {
        let anfang = self.p;
        while matches!(
            self.naechstes(),
            Some(b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9')
        ) {
            self.p += 1;
        }
        serde_json::from_str::<Number>(self.t.get(anfang..self.p)?)
            .ok()
            .map(Value::Number)
    }
}

#[cfg(test)]
mod tests {
    use super::lesen;
    use serde_json::json;

    #[test]
    fn reads_plain_values() {
        assert_eq!(
            lesen(b" {\"a\": [1, 2.5, \"x\\n\", null, true]} "),
            Some(json!({"a": [1, 2.5, "x\n", null, true]}))
        );
        assert_eq!(lesen(b"\"\\u00e4\""), Some(json!("\u{e4}")));
        assert_eq!(lesen(b"{}"), Some(json!({})));
        assert_eq!(lesen(b"[]"), Some(json!([])));
    }

    #[test]
    fn refuses_duplicate_keys_trailing_text_and_bad_utf8() {
        assert_eq!(lesen(b"{\"a\":1,\"a\":2}"), None);
        assert_eq!(lesen(b"{\"a\":{\"b\":1,\"b\":1}}"), None);
        assert_eq!(lesen(b"{} x"), None);
        assert_eq!(lesen(b"{\"a\":1,}"), None);
        assert_eq!(lesen(b"[1,]"), None);
        assert_eq!(lesen(&[b'"', 0xff, b'"']), None);
        assert_eq!(lesen(b""), None);
        assert_eq!(lesen(b"{\"a\" 1}"), None);
        assert_eq!(lesen(b"tru"), None);
        assert_eq!(lesen(b"\"offen"), None);
        assert_eq!(lesen(b"01x"), None);
    }

    #[test]
    fn depth_is_limited_to_64_levels() {
        let tief = |n: usize| format!("{}{}", "[".repeat(n), "]".repeat(n));
        assert!(lesen(tief(64).as_bytes()).is_some());
        assert!(lesen(tief(65).as_bytes()).is_none());
        assert!(lesen(tief(10_000).as_bytes()).is_none());
    }
}
