//! The duty file (contract, sections 5 and 10.1): the duties of A77 and A78 in RFC 8785 with exactly four fields. A file that is
//! missing, unreadable, not canonical or not in this form is `et.pflichten_ungueltig` while the gate is on (fail closed): a
//! missing field never means "duty off".

use std::collections::BTreeMap;

use crate::code::Code;
use crate::form::{objekt, ohne_steuerzeichen, schluessel_gueltig};
use crate::json;

/// Where the marking of AI content must stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ort {
    /// Documentation files (`.md`, `.txt`, …).
    Doku,
    /// Source files (`.rs`, `.py`, …).
    Quelltext,
}

/// The rule of one customer (A77).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Regel {
    /// The switch.
    pub an: bool,
    /// The text that must stand in every file of the places.
    pub text: String,
    /// The places; not empty when `an` is true.
    pub orte: Vec<Ort>,
}

/// The duty file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pflichten {
    /// A draft that is not accepted locks the target repository (E7).
    pub entwurf_sperrt: bool,
    /// Results carry the draft marking until a human accepts them (A78).
    pub entwurfsmarkierung: bool,
    /// The marking rules by customer key (A77).
    pub ki_kennzeichnung: BTreeMap<String, Regel>,
}

fn bool_feld(wert: &serde_json::Value) -> Result<bool, Code> {
    wert.as_bool().ok_or(Code::PflichtenUngueltig)
}

impl Regel {
    /// Reads one rule from its JSON object (`an`, `text`, `orte`, no other field).
    ///
    /// # Errors
    /// `et.pflichten_ungueltig` for a wrong form.
    pub fn aus_json(wert: &serde_json::Value) -> Result<Self, Code> {
        let o = objekt(wert, &["an", "text", "orte"], &[]).ok_or(Code::PflichtenUngueltig)?;
        let an = bool_feld(&o["an"])?;
        let text = o["text"].as_str().ok_or(Code::PflichtenUngueltig)?;
        if text.is_empty() || text.len() > 512 || !ohne_steuerzeichen(text) {
            return Err(Code::PflichtenUngueltig);
        }
        let mut orte = Vec::new();
        for w in o["orte"].as_array().ok_or(Code::PflichtenUngueltig)? {
            let ort = match w.as_str() {
                Some("doku") => Ort::Doku,
                Some("quelltext") => Ort::Quelltext,
                _ => return Err(Code::PflichtenUngueltig),
            };
            if orte.contains(&ort) {
                return Err(Code::PflichtenUngueltig);
            }
            orte.push(ort);
        }
        if an && orte.is_empty() {
            return Err(Code::PflichtenUngueltig);
        }
        Ok(Self {
            an,
            text: text.to_owned(),
            orte,
        })
    }
}

impl Pflichten {
    /// Reads the duty file: strict JSON, RFC 8785 byte for byte, exactly the fields `entwurf_sperrt`, `entwurfsmarkierung`,
    /// `fassung` (1) and `ki_kennzeichnung`.
    ///
    /// # Errors
    /// `et.pflichten_ungueltig` for everything else.
    pub fn laden(roh: &[u8]) -> Result<Self, Code> {
        let wert = json::lesen(roh).map_err(|_| Code::PflichtenUngueltig)?;
        let o = objekt(
            &wert,
            &[
                "entwurf_sperrt",
                "entwurfsmarkierung",
                "fassung",
                "ki_kennzeichnung",
            ],
            &[],
        )
        .ok_or(Code::PflichtenUngueltig)?;
        if o["fassung"].as_u64() != Some(1) {
            return Err(Code::PflichtenUngueltig);
        }
        let entwurf_sperrt = bool_feld(&o["entwurf_sperrt"])?;
        let entwurfsmarkierung = bool_feld(&o["entwurfsmarkierung"])?;
        let kunden = o["ki_kennzeichnung"]
            .as_object()
            .ok_or(Code::PflichtenUngueltig)?;
        let mut ki_kennzeichnung = BTreeMap::new();
        for (kunde, regel) in kunden {
            if !schluessel_gueltig(kunde) {
                return Err(Code::PflichtenUngueltig);
            }
            ki_kennzeichnung.insert(kunde.clone(), Regel::aus_json(regel)?);
        }
        if json::kanonisch(&wert).as_deref().map(str::as_bytes) != Some(roh) {
            return Err(Code::PflichtenUngueltig);
        }
        Ok(Self {
            entwurf_sperrt,
            entwurfsmarkierung,
            ki_kennzeichnung,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn gut() -> Value {
        json!({"entwurf_sperrt": true, "entwurfsmarkierung": true, "fassung": 1,
               "ki_kennzeichnung": {"k-beispiel": {"an": true, "text": "Wurde unter Verwendung von KI erstellt.", "orte": ["doku", "quelltext"]}}})
    }

    fn laden(w: &Value) -> Result<Pflichten, Code> {
        Pflichten::laden(json::kanonisch(w).expect("canonical").as_bytes())
    }

    fn ungueltig(w: &Value) {
        assert_eq!(laden(w), Err(Code::PflichtenUngueltig), "{w}");
    }

    #[test]
    fn eine_gueltige_datei() {
        let p = laden(&gut()).expect("valid");
        assert!(p.entwurf_sperrt && p.entwurfsmarkierung);
        let r = &p.ki_kennzeichnung["k-beispiel"];
        assert!(r.an);
        assert_eq!(r.text, "Wurde unter Verwendung von KI erstellt.");
        assert_eq!(r.orte, [Ort::Doku, Ort::Quelltext]);
        let p = laden(&json!({"entwurf_sperrt": false, "entwurfsmarkierung": false, "fassung": 1, "ki_kennzeichnung": {}})).expect("valid");
        assert!(!p.entwurf_sperrt && !p.entwurfsmarkierung && p.ki_kennzeichnung.is_empty());
        let p = laden(
            &json!({"entwurf_sperrt": true, "entwurfsmarkierung": false, "fassung": 1,
                              "ki_kennzeichnung": {"a": {"an": false, "text": "x", "orte": []}}}),
        )
        .expect("valid");
        assert!(!p.ki_kennzeichnung["a"].an && p.ki_kennzeichnung["a"].orte.is_empty());
    }

    #[test]
    fn nur_die_kanonische_form() {
        let kanonisch = json::kanonisch(&gut()).expect("canonical");
        assert!(Pflichten::laden(kanonisch.as_bytes()).is_ok());
        for roh in [
            format!("{kanonisch}\n"),
            format!(" {kanonisch}"),
            kanonisch.replace(',', ", "),
            kanonisch.replace(":{", ": {"),
            "{\"fassung\":1,\"entwurf_sperrt\":true,\"entwurfsmarkierung\":true,\"ki_kennzeichnung\":{}}".to_owned(),
            "{ \"entwurf_sperrt\": true, \"fassung\": 1, \"entwurfsmarkierung\": false, \"ki_kennzeichnung\": {} }".to_owned(),
        ] {
            assert_eq!(Pflichten::laden(roh.as_bytes()), Err(Code::PflichtenUngueltig), "{roh}");
        }
        for roh in [
            &b""[..],
            b"{",
            b"[]",
            b"\xff",
            b"null",
            b"{\"fassung\":1,\"fassung\":1}",
        ] {
            assert_eq!(Pflichten::laden(roh), Err(Code::PflichtenUngueltig));
        }
        let mit_escape = kanonisch.replace("KI", "K\\u0049");
        assert_eq!(
            Pflichten::laden(mit_escape.as_bytes()),
            Err(Code::PflichtenUngueltig)
        );
    }

    #[test]
    fn die_vier_felder() {
        for k in [
            "entwurf_sperrt",
            "entwurfsmarkierung",
            "fassung",
            "ki_kennzeichnung",
        ] {
            let mut w = gut();
            w.as_object_mut().expect("object").remove(k);
            ungueltig(&w);
        }
        let mut w = gut();
        w["kunden"] = json!([]);
        ungueltig(&w);
        for f in [json!(2), json!(0), json!("1"), json!(null), json!(1.5)] {
            let mut w = gut();
            w["fassung"] = f;
            assert_eq!(
                Pflichten::laden(w.to_string().as_bytes()),
                Err(Code::PflichtenUngueltig)
            );
        }
        for k in ["entwurf_sperrt", "entwurfsmarkierung"] {
            for f in [json!("an"), json!(1), json!(null)] {
                let mut w = gut();
                w[k] = f;
                ungueltig(&w);
            }
        }
        let mut w = gut();
        w["ki_kennzeichnung"] = json!([]);
        ungueltig(&w);
    }

    #[test]
    fn die_regel_eines_kunden() {
        let regel = |r: Value| {
            let mut w = gut();
            w["ki_kennzeichnung"] = json!({"k-beispiel": r});
            w
        };
        ungueltig(&{
            let mut w = gut();
            w["ki_kennzeichnung"] =
                json!({"K-Beispiel": {"an": true, "text": "x", "orte": ["doku"]}});
            w
        });
        ungueltig(&regel(json!({"an": true, "text": "KI", "orte": []})));
        ungueltig(&regel(
            json!({"an": true, "text": "KI", "orte": ["bilder"]}),
        ));
        ungueltig(&regel(
            json!({"an": true, "text": "KI", "orte": ["doku", "doku"]}),
        ));
        ungueltig(&regel(json!({"an": true, "text": "KI", "orte": "doku"})));
        ungueltig(&regel(json!({"an": true, "text": "KI", "orte": [5]})));
        ungueltig(&regel(json!({"an": "ja", "text": "KI", "orte": ["doku"]})));
        ungueltig(&regel(json!({"an": true, "text": "", "orte": ["doku"]})));
        ungueltig(&regel(json!({"an": true, "text": 5, "orte": ["doku"]})));
        ungueltig(&regel(
            json!({"an": true, "text": "KI\nerstellt", "orte": ["doku"]}),
        ));
        ungueltig(&regel(
            json!({"an": true, "text": "KI\u{7f}", "orte": ["doku"]}),
        ));
        ungueltig(&regel(
            json!({"an": true, "text": "k".repeat(513), "orte": ["doku"]}),
        ));
        ungueltig(&regel(
            json!({"an": true, "text": "KI", "orte": ["doku"], "x": 1}),
        ));
        ungueltig(&regel(json!({"an": true, "orte": ["doku"]})));
        ungueltig(&regel(json!({"an": true, "text": "KI"})));
        ungueltig(&regel(json!({"text": "KI", "orte": ["doku"]})));
        ungueltig(&regel(json!("x")));
        assert!(
            laden(&regel(
                json!({"an": true, "text": "k".repeat(512), "orte": ["quelltext"]})
            ))
            .is_ok()
        );
        assert!(
            laden(&regel(
                json!({"an": true, "text": "ä".repeat(256), "orte": ["quelltext"]})
            ))
            .is_ok()
        );
        ungueltig(&regel(
            json!({"an": true, "text": "ä".repeat(257), "orte": ["quelltext"]}),
        ));
        let r = laden(&regel(
            json!({"an": false, "text": "KI", "orte": ["quelltext", "doku"]}),
        ))
        .expect("valid");
        assert_eq!(
            r.ki_kennzeichnung["k-beispiel"].orte,
            [Ort::Quelltext, Ort::Doku]
        );
    }
}
