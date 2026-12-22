//! The MCP hub of a session (contract `mcp-hub`, `rust/spec/mcp-hub/README.md`), library part: the names and the view of
//! the tools at the harness (section 3), the fingerprint of a list and its comparison with the stored one (section 4).
//!
//! The hub never decides a class: the decision point says it (contract 6, section 19). This part is pure: no file, no
//! socket, no clock. The process lives in [`hub`] (core), [`start`] (start file), `klient` (clients under Unix) and the
//! binary `werkbank-mcp-hub`.

#[cfg(target_os = "linux")]
pub mod einschraenkung;
pub mod hub;
#[cfg(unix)]
pub mod klient;
pub mod start;

use std::collections::{BTreeMap, BTreeSet};

use formate::kette::{kanonisch, sha256_hex};
use serde_json::{Map, Value, json};

/// The separator between server and tool in a name at the harness (section 3).
pub const TRENNER: &str = "__";

/// Longest name at the harness (section 3).
pub const NAME_MAX: usize = 128;

/// The fields of a tool that the harness sees, unchanged (section 3); `annotations`, `_meta` and `execution` stay out.
pub const SICHTBAR: [&str; 5] = [
    "name",
    "title",
    "description",
    "inputSchema",
    "outputSchema",
];

/// One tool of a list: its name, its input schema and the whole object.
#[derive(Debug, Clone, PartialEq)]
pub struct Werkzeug {
    /// The name at the server.
    pub name: String,
    /// The input schema, unchanged.
    pub schema: Value,
    /// The whole object as the server sent it.
    pub roh: Map<String, Value>,
}

/// The list of one server is not a list of tools (`hub.liste_fehler`, section 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListeFehler;

/// Reads the tools of one answer of `tools/list`: either the whole JSON-RPC answer, its `result`, or the list `werkzeuge` of
/// the op `mcp.liste` of the key holder. Each entry is an object with a text `name` and an object `inputSchema`; a name twice
/// is an error.
///
/// # Errors
/// [`ListeFehler`] for any other form.
pub fn liste_lesen(antwort: &Value) -> Result<Vec<Werkzeug>, ListeFehler> {
    let tools = if let Some(a) = antwort.as_array() {
        a
    } else {
        let o = antwort.get("result").unwrap_or(antwort);
        o.get("tools")
            .and_then(Value::as_array)
            .ok_or(ListeFehler)?
    };
    let mut namen = BTreeSet::new();
    let mut aus = Vec::with_capacity(tools.len());
    for t in tools {
        let roh = t.as_object().ok_or(ListeFehler)?;
        let name = roh.get("name").and_then(Value::as_str).ok_or(ListeFehler)?;
        let schema = roh
            .get("inputSchema")
            .filter(|s| s.is_object())
            .ok_or(ListeFehler)?;
        if name.is_empty() || !namen.insert(name.to_owned()) {
            return Err(ListeFehler);
        }
        aus.push(Werkzeug {
            name: name.to_owned(),
            schema: schema.clone(),
            roh: roh.clone(),
        });
    }
    Ok(aus)
}

/// The definition of a tool that is pinned (section 4, point 2): its fields of [`SICHTBAR`] as the server sent them; the
/// hints (`annotations`, `_meta`, `execution`) stay out.
#[must_use]
pub fn definition(w: &Werkzeug) -> Value {
    let mut o = Map::new();
    for feld in SICHTBAR {
        if let Some(v) = w.roh.get(feld) {
            o.insert(feld.to_owned(), v.clone());
        }
    }
    Value::Object(o)
}

/// The fingerprint of a list (section 4, point 2): SHA-256 (lower hex) over RFC 8785 of the list of the definitions
/// ([`definition`]: name, title, description, input and output schema), sorted by name byte for byte. Hints do not count.
///
/// # Errors
/// [`ListeFehler`] if a definition has no canonical form (a number outside of the range of RFC 8785).
pub fn fingerabdruck(werkzeuge: &[Werkzeug]) -> Result<String, ListeFehler> {
    let mut sortiert: Vec<&Werkzeug> = werkzeuge.iter().collect();
    sortiert.sort_by(|a, b| a.name.as_bytes().cmp(b.name.as_bytes()));
    let liste: Vec<Value> = sortiert.into_iter().map(definition).collect();
    let text = kanonisch(&Value::Array(liste)).map_err(|_| ListeFehler)?;
    Ok(sha256_hex(text.as_bytes()))
}

/// The stored state of one server (section 4, point 3): `<stand>/<server>.liste.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Abgelegt {
    /// The fingerprint of the list.
    pub fingerabdruck: String,
    /// The fingerprint of each tool, by name (SHA-256 over RFC 8785 of its [`definition`]).
    pub schemata: BTreeMap<String, String>,
}

/// The result of the comparison (section 4, point 3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Abgleich {
    /// No stored list.
    Erstmals,
    /// Same fingerprint.
    Gleich,
    /// Another fingerprint, with the names that are new, gone, or have another definition (each sorted).
    Geaendert {
        /// Names that were not in the stored list.
        neu: Vec<String>,
        /// Names of the stored list that are gone.
        entfallen: Vec<String>,
        /// Names in both lists with another definition (title, description, input or output schema).
        schema_geaendert: Vec<String>,
    },
}

/// The state to store for a list.
///
/// # Errors
/// [`ListeFehler`] if a definition has no canonical form.
pub fn ablegen(werkzeuge: &[Werkzeug]) -> Result<Abgelegt, ListeFehler> {
    let mut schemata = BTreeMap::new();
    for w in werkzeuge {
        let text = kanonisch(&definition(w)).map_err(|_| ListeFehler)?;
        schemata.insert(w.name.clone(), sha256_hex(text.as_bytes()));
    }
    Ok(Abgelegt {
        fingerabdruck: fingerabdruck(werkzeuge)?,
        schemata,
    })
}

/// Compares the list read now with the stored state (section 4, point 3).
#[must_use]
pub fn abgleichen(vorher: Option<&Abgelegt>, jetzt: &Abgelegt) -> Abgleich {
    let Some(vorher) = vorher else {
        return Abgleich::Erstmals;
    };
    if vorher.fingerabdruck == jetzt.fingerabdruck {
        return Abgleich::Gleich;
    }
    let neu = jetzt
        .schemata
        .keys()
        .filter(|n| !vorher.schemata.contains_key(*n))
        .cloned()
        .collect();
    let entfallen = vorher
        .schemata
        .keys()
        .filter(|n| !jetzt.schemata.contains_key(*n))
        .cloned()
        .collect();
    let schema_geaendert = jetzt
        .schemata
        .iter()
        .filter(|(n, s)| vorher.schemata.get(*n).is_some_and(|a| a != *s))
        .map(|(n, _)| n.clone())
        .collect();
    Abgleich::Geaendert {
        neu,
        entfallen,
        schema_geaendert,
    }
}

/// The tools the hub never calls (section 4, point 6): with a pinned state, every name that is not pinned or whose
/// definition differs from the pin, until the pin is renewed by a review. Without a pin nothing is locked (the first list
/// becomes the pin).
#[must_use]
pub fn gesperrt(pin: Option<&Abgelegt>, jetzt: &Abgelegt) -> BTreeSet<String> {
    let Some(pin) = pin else {
        return BTreeSet::new();
    };
    jetzt
        .schemata
        .iter()
        .filter(|(n, s)| pin.schemata.get(*n) != Some(*s))
        .map(|(n, _)| n.clone())
        .collect()
}

/// The file `<stand>/<server>.liste.json` of a state (section 4, point 3):
/// `{"fassung":1,"fingerabdruck":…,"namen":[…],"schemata":{<name>:<sha256>}}`.
#[must_use]
pub fn abgelegt_json(a: &Abgelegt) -> Value {
    json!({
        "fassung": 1,
        "fingerabdruck": a.fingerabdruck,
        "namen": a.schemata.keys().collect::<Vec<_>>(),
        "schemata": a.schemata,
    })
}

fn hex64(t: &str) -> bool {
    t.len() == 64 && t.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Reads a file of [`abgelegt_json`]; `None` for any other form (closed form, `namen` equal to the keys of `schemata`).
#[must_use]
pub fn abgelegt_lesen(v: &Value) -> Option<Abgelegt> {
    let o = v.as_object().filter(|o| o.len() == 4)?;
    if o.get("fassung")?.as_u64()? != 1 || !o["fassung"].is_u64() {
        return None;
    }
    let fingerabdruck = o.get("fingerabdruck")?.as_str().filter(|t| hex64(t))?;
    let mut schemata = BTreeMap::new();
    for (n, s) in o.get("schemata")?.as_object()? {
        schemata.insert(n.clone(), s.as_str().filter(|t| hex64(t))?.to_owned());
    }
    let namen: Vec<&str> = o
        .get("namen")?
        .as_array()?
        .iter()
        .map(Value::as_str)
        .collect::<Option<_>>()?;
    if !namen
        .iter()
        .copied()
        .eq(schemata.keys().map(String::as_str))
    {
        return None;
    }
    Some(Abgelegt {
        fingerabdruck: fingerabdruck.to_owned(),
        schemata,
    })
}

fn name_form(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= NAME_MAX
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
}

/// The name at the harness, `<server>__<werkzeug>`, or `None` if it is longer than [`NAME_MAX`] or outside of the form
/// (`hub.name_zu_lang`, section 3).
#[must_use]
pub fn name_am_harness(server: &str, werkzeug: &str) -> Option<String> {
    let name = format!("{server}{TRENNER}{werkzeug}");
    name_form(&name).then_some(name)
}

/// Splits a name at the harness at the first [`TRENNER`] into server and tool (section 3).
#[must_use]
pub fn name_trennen(name: &str) -> Option<(&str, &str)> {
    let (s, w) = name.split_once(TRENNER)?;
    (!s.is_empty() && !w.is_empty() && !s.starts_with('_')).then_some((s, w))
}

/// The tools of one server as the harness sees them (section 3): the name at the harness and only the fields of
/// [`SICHTBAR`]. The names that do not fit go to the second list (`hub.name_zu_lang`).
#[must_use]
pub fn sicht(server: &str, werkzeuge: &[Werkzeug]) -> (Vec<Value>, Vec<String>) {
    let mut sichtbar = Vec::new();
    let mut zu_lang = Vec::new();
    for w in werkzeuge {
        let Some(name) = name_am_harness(server, &w.name) else {
            zu_lang.push(w.name.clone());
            continue;
        };
        let mut o = Map::new();
        for feld in SICHTBAR {
            if let Some(v) = w.roh.get(feld) {
                o.insert(feld.to_owned(), v.clone());
            }
        }
        o.insert("name".to_owned(), Value::String(name));
        sichtbar.push(Value::Object(o));
    }
    (sichtbar, zu_lang)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(name: &str, schema: &Value) -> Werkzeug {
        liste_lesen(&json!([{"name": name, "inputSchema": schema}]))
            .expect("list")
            .remove(0)
    }

    #[test]
    fn the_list_must_be_tools_with_name_and_schema() {
        assert!(liste_lesen(&json!({"tools": []})).is_ok());
        assert!(liste_lesen(&json!({"result": {"tools": []}})).is_ok());
        assert_eq!(liste_lesen(&json!({"result": {}})), Err(ListeFehler));
        assert_eq!(liste_lesen(&json!([{"name": "a"}])), Err(ListeFehler));
        assert_eq!(
            liste_lesen(&json!([{"name": "a", "inputSchema": []}])),
            Err(ListeFehler)
        );
        assert_eq!(
            liste_lesen(&json!([{"name": "", "inputSchema": {}}])),
            Err(ListeFehler)
        );
        assert_eq!(
            liste_lesen(&json!([{"name": 1, "inputSchema": {}}])),
            Err(ListeFehler)
        );
        assert_eq!(
            liste_lesen(
                &json!([{"name": "a", "inputSchema": {}}, {"name": "a", "inputSchema": {}}])
            ),
            Err(ListeFehler)
        );
    }

    #[test]
    fn the_fingerprint_ignores_order_and_hints_but_not_the_definition() {
        let a = w("a", &json!({"type": "object"}));
        let b = w(
            "b",
            &json!({"type": "object", "properties": {"x": {"type": "string"}}}),
        );
        let f = fingerabdruck(&[a.clone(), b.clone()]).expect("fp");
        assert_eq!(f.len(), 64);
        assert_eq!(fingerabdruck(&[b.clone(), a.clone()]), Ok(f.clone()));
        let mut a2 = a.clone();
        a2.roh
            .insert("annotations".into(), json!({"readOnlyHint": true}));
        assert_eq!(fingerabdruck(&[a2.clone(), b.clone()]), Ok(f.clone()));
        // the description, the title and the output schema are pinned
        for (feld, wert) in [
            ("description", json!("anders")),
            ("title", json!("Titel")),
            ("outputSchema", json!({"type": "object"})),
        ] {
            let mut a3 = a.clone();
            a3.roh.insert(feld.into(), wert);
            assert_ne!(fingerabdruck(&[a3, b.clone()]), Ok(f.clone()), "{feld}");
        }
        let b2 = w(
            "b",
            &json!({"type": "object", "properties": {"x": {"type": "number"}}}),
        );
        assert_ne!(fingerabdruck(&[a, b2]), Ok(f));
    }

    #[test]
    fn names_at_the_harness_split_at_the_first_separator() {
        assert_eq!(
            name_am_harness("gateway", "a__b").as_deref(),
            Some("gateway__a__b")
        );
        assert_eq!(name_trennen("gateway__a__b"), Some(("gateway", "a__b")));
        assert_eq!(name_trennen("gateway_a"), None);
        assert_eq!(name_trennen("__a"), None);
        assert_eq!(name_trennen("gateway__"), None);
        assert_eq!(
            name_am_harness("g", &"x".repeat(NAME_MAX - 3))
                .as_deref()
                .map(str::len),
            Some(NAME_MAX)
        );
        assert_eq!(name_am_harness("g", &"x".repeat(NAME_MAX - 2)), None);
        assert_eq!(name_am_harness("g", "a/b"), None);
    }

    #[test]
    fn a_changed_or_new_tool_is_locked_until_the_pin_is_renewed() {
        let a = w("a", &json!({"type": "object"}));
        let b = w("b", &json!({"type": "object"}));
        let pin = ablegen(&[a.clone(), b.clone()]).expect("pin");
        assert!(gesperrt(None, &pin).is_empty());
        assert!(gesperrt(Some(&pin), &pin).is_empty());
        let mut b2 = b.clone();
        b2.roh.insert("description".into(), json!("schreibt jetzt"));
        let c = w("c", &json!({}));
        let jetzt = ablegen(&[a, b2, c]).expect("now");
        let namen: Vec<String> = gesperrt(Some(&pin), &jetzt).into_iter().collect();
        assert_eq!(namen, ["b", "c"]);
    }

    #[test]
    fn the_stored_file_has_a_closed_form() {
        let pin = ablegen(&[w("a", &json!({}))]).expect("pin");
        let v = abgelegt_json(&pin);
        assert_eq!(abgelegt_lesen(&v), Some(pin));
        let mut x = v.clone();
        x["namen"] = json!(["b"]);
        assert_eq!(abgelegt_lesen(&x), None);
        let mut x = v.clone();
        x["fassung"] = json!(2);
        assert_eq!(abgelegt_lesen(&x), None);
        let mut x = v.clone();
        x["extra"] = json!(1);
        assert_eq!(abgelegt_lesen(&x), None);
        let mut x = v;
        x["fingerabdruck"] = json!("ab");
        assert_eq!(abgelegt_lesen(&x), None);
    }
}
