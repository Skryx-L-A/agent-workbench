//! The duties and the rule file (contract 6, version 2, section 4.5; A09): the point is the only source of the duties, a
//! duty is tightened by one admin and loosened only by two, and every effective change becomes a line `regel.geaendert` and
//! a new rule file.
//!
//! The duties are `vier_augen`, `senken_zweite_person`, `halter_bescheinigung` (block `stelle`) and `mcp.<server>.freigabe`
//! for each server of the block `mcp`. Their values come from the rule file of the level `firma`, which the shell hands to
//! the core with [`Regeldatei::lesen`]. Without a rule file the point knows no duty: every `pflicht.aendern` ends with
//! `stelle.pflicht_unbekannt` and its line (fail closed; nothing changes, nothing is written).

use std::collections::BTreeMap;

use formate::kette::{kanonisch, sha256_hex};
use serde_json::{Map, Value};

use crate::Code;
use crate::einsicht::Antragszustand;

/// The three duties of the block `stelle` with their defaults (version 2, section 2): every default is the safe side.
const STELLE_PFLICHTEN: [(&str, bool); 3] = [
    ("vier_augen", false),
    ("senken_zweite_person", false),
    ("halter_bescheinigung", true),
];

/// Where a duty stands in the rule file.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Ort {
    /// A field of the block `stelle`.
    Stelle(String),
    /// The field `freigabe` of the server of this key in the block `mcp`.
    Server(String),
}

/// The rule file of the level `firma` as the core holds it: the whole file as a JSON value (for the hashes of
/// `regel.geaendert` and the new file), the duties with their values and the lists `zweite_person`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Regeldatei {
    datei: Map<String, Value>,
    pflichten: BTreeMap<String, (Ort, bool)>,
    /// The list `zweite_person` of each server of the block `mcp`, checked when the file is read.
    zweite_person: BTreeMap<String, Vec<String>>,
}

/// `einst.typ_falsch` of contract 2: a duty that is no truth value, or a list of tools that is no list of texts.
fn typ_falsch() -> Code {
    Code::from(::einstellungen::Fehler::TypFalsch)
}

/// A truth value or the default for a missing field; `Err` for any other value.
fn wahrheit(wert: Option<&Value>, vorgabe: bool) -> Result<bool, Code> {
    match wert {
        None => Ok(vorgabe),
        Some(w) => w.as_bool().ok_or_else(typ_falsch),
    }
}

/// A list of tool names, empty for a missing field; `Err` for any other value, also for one entry that is no text.
fn werkzeuge(wert: Option<&Value>) -> Result<Vec<String>, Code> {
    let Some(wert) = wert else {
        return Ok(Vec::new());
    };
    wert.as_array()
        .ok_or_else(typ_falsch)?
        .iter()
        .map(|w| w.as_str().map(str::to_owned).ok_or_else(typ_falsch))
        .collect()
}

impl Regeldatei {
    /// Reads the rule file (the same bytes as the settings file, version 2, section 4.5) strictly, as the point reads every
    /// file, and takes the duties with their defaults. `regel_neu` is the field `neu` of the last line `regel.geaendert` of the
    /// level in the chain, which the shell reads at the start; the file must have exactly this sha256 (RFC 8785).
    ///
    /// # Errors
    /// `stelle.regel_kette_weicht_ab` when the sha256 of the file is not `regel_neu`; `stelle.eingabe_ungueltig` for bytes that
    /// are no strict JSON object; `einst.typ_falsch` for a block, a duty or a list `lesen` or `zweite_person` of another type;
    /// then `einst.mcp_doppelt` for a tool in `lesen` and `zweite_person` of one server.
    pub fn lesen(bytes: &[u8], regel_neu: Option<&str>) -> Result<Self, Code> {
        let datei = crate::form::objekt_lesen(bytes).ok_or(Code::EingabeUngueltig)?;
        let regel = Self {
            pflichten: BTreeMap::new(),
            zweite_person: BTreeMap::new(),
            datei,
        };
        if regel_neu.is_some_and(|neu| regel.sha256() != neu) {
            return Err(Code::REGEL_KETTE_WEICHT_AB);
        }
        regel.mit_pflichten()
    }

    /// The duties of the file and its lists `zweite_person`. The types of the whole file go before the overlap of two lists (order
    /// of the stages of contract 2).
    fn mit_pflichten(mut self) -> Result<Self, Code> {
        let leer = Map::new();
        let stelle = match self.datei.get("stelle") {
            None => &leer,
            Some(w) => w.as_object().ok_or_else(typ_falsch)?,
        };
        let mut pflichten = BTreeMap::new();
        for (name, vorgabe) in STELLE_PFLICHTEN {
            let wert = wahrheit(stelle.get(name), vorgabe)?;
            pflichten.insert(name.to_owned(), (Ort::Stelle(name.to_owned()), wert));
        }
        let mcp = match self.datei.get("mcp") {
            None => &leer,
            Some(w) => w.as_object().ok_or_else(typ_falsch)?,
        };
        let mut listen = BTreeMap::new();
        let mut doppelt = false;
        for (server, eintrag) in mcp {
            let eintrag = eintrag.as_object().ok_or_else(typ_falsch)?;
            let wert = wahrheit(eintrag.get("freigabe"), true)?;
            pflichten.insert(
                format!("mcp.{server}.freigabe"),
                (Ort::Server(server.clone()), wert),
            );
            let lesen = werkzeuge(eintrag.get("lesen"))?;
            let zweite_person = werkzeuge(eintrag.get("zweite_person"))?;
            doppelt |= zweite_person.iter().any(|w| lesen.contains(w));
            listen.insert(server.clone(), zweite_person);
        }
        if doppelt {
            return Err(Code::from(::einstellungen::Fehler::McpDoppelt));
        }
        self.pflichten = pflichten;
        self.zweite_person = listen;
        Ok(self)
    }

    /// sha256 over RFC 8785 of the whole file.
    #[must_use]
    pub fn sha256(&self) -> String {
        sha256_hex(self.text().as_bytes())
    }

    /// The file in RFC 8785: what the shell writes after the line `regel.geaendert` (version 2, section 13).
    #[must_use]
    pub fn text(&self) -> String {
        kanonisch(&Value::Object(self.datei.clone())).unwrap_or_default()
    }

    /// The value of a duty, `None` for a name that is no duty.
    #[must_use]
    pub fn pflicht(&self, name: &str) -> Option<bool> {
        self.pflichten.get(name).map(|(_, w)| *w)
    }

    /// Every duty with its value, by name.
    #[must_use]
    pub fn pflichten(&self) -> BTreeMap<String, bool> {
        self.pflichten
            .iter()
            .map(|(k, (_, w))| (k.clone(), *w))
            .collect()
    }

    /// The list `zweite_person` of a server (version 2, section 4.3): the tools for which only another person than the asking
    /// one releases while `senken_zweite_person` holds. Empty for a server without the list.
    #[must_use]
    pub fn zweite_person(&self, server: &str) -> Vec<String> {
        self.zweite_person.get(server).cloned().unwrap_or_default()
    }

    /// Sets a duty in the file and among the duties. `false` for a name that is no duty; then nothing changes.
    pub(crate) fn setzen(&mut self, name: &str, wert: bool) -> bool {
        let Some((ort, _)) = self.pflichten.get(name) else {
            return false;
        };
        let (block, feld, schluessel) = match ort {
            Ort::Stelle(feld) => ("stelle", feld.clone(), None),
            Ort::Server(server) => ("mcp", "freigabe".to_owned(), Some(server.clone())),
        };
        let mut ziel = self
            .datei
            .entry(block)
            .or_insert_with(|| Value::Object(Map::new()));
        if let Some(server) = schluessel {
            ziel = match ziel.get_mut(&server) {
                Some(s) => s,
                None => return false,
            };
        }
        let Some(o) = ziel.as_object_mut() else {
            return false;
        };
        o.insert(feld, Value::Bool(wert));
        if let Some((_, alt)) = self.pflichten.get_mut(name) {
            *alt = wert;
        }
        true
    }
}

/// A request to loosen a duty (version 2, section 4.5): it waits for a second admin and never changes anything alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PflichtAntrag {
    pub(crate) antragsteller: String,
    pub(crate) pflicht: String,
    pub(crate) wert: bool,
    pub(crate) zweiter: Option<String>,
    /// `offen`, `bestaetigt` (the change holds) or `abgelaufen`.
    pub(crate) zustand: Antragszustand,
    /// The end of the deadline of the confirmation.
    pub(crate) bis: i64,
}

impl PflichtAntrag {
    /// The content that `antrag.offene` shows and the challenge of `antrag.bestaetigen` binds (version 2, sections 4.6 and 5).
    pub(crate) fn inhalt(&self) -> Value {
        serde_json::json!({
            "antragsteller": self.antragsteller, "art": "pflicht", "pflicht": self.pflicht, "wert": self.wert,
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn datei(wert: &Value) -> Vec<u8> {
        wert.to_string().into_bytes()
    }

    #[test]
    fn the_duties_and_their_defaults() {
        let r = Regeldatei::lesen(
            &datei(&json!({"mcp": {"a": {"lesen": []}, "b": {"freigabe": false}}})),
            None,
        )
        .expect("file");
        let soll: BTreeMap<String, bool> = [
            ("halter_bescheinigung", true),
            ("mcp.a.freigabe", true),
            ("mcp.b.freigabe", false),
            ("senken_zweite_person", false),
            ("vier_augen", false),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v))
        .collect();
        assert_eq!(r.pflichten(), soll);
        assert_eq!(r.pflicht("vier_augen"), Some(false));
        assert_eq!(r.pflicht("einsicht"), None);
        let r = Regeldatei::lesen(
            &datei(&json!({"stelle": {"vier_augen": true, "halter_bescheinigung": false}})),
            None,
        )
        .expect("file");
        assert_eq!(r.pflicht("vier_augen"), Some(true));
        assert_eq!(r.pflicht("halter_bescheinigung"), Some(false));
        assert_eq!(r.pflicht("senken_zweite_person"), Some(false));
    }

    #[test]
    fn a_duty_of_another_type_or_a_file_that_is_no_object_is_refused() {
        for schlecht in [
            json!({"stelle": {"vier_augen": "ja"}}),
            json!({"stelle": []}),
            json!({"mcp": {"a": {"freigabe": 1}}}),
            json!({"mcp": {"a": []}}),
            json!({"mcp": []}),
        ] {
            assert_eq!(
                Regeldatei::lesen(&datei(&schlecht), None),
                Err(typ_falsch()),
                "{schlecht}"
            );
        }
        assert_eq!(Regeldatei::lesen(b"[]", None), Err(Code::EingabeUngueltig));
        assert_eq!(
            Regeldatei::lesen(br#"{"a":1,"a":2}"#, None),
            Err(Code::EingabeUngueltig)
        );
    }

    #[test]
    fn the_file_must_match_the_last_line_of_the_chain() {
        let bytes = datei(&json!({"stelle": {}, "mcp": {"a": {"freigabe": true}}}));
        let r = Regeldatei::lesen(&bytes, None).expect("file");
        assert_eq!(r.text(), r#"{"mcp":{"a":{"freigabe":true}},"stelle":{}}"#);
        assert_eq!(r.sha256(), sha256_hex(r.text().as_bytes()));
        assert!(Regeldatei::lesen(&bytes, Some(&r.sha256())).is_ok());
        assert_eq!(
            Regeldatei::lesen(&bytes, Some(&"0".repeat(64))),
            Err(Code::REGEL_KETTE_WEICHT_AB)
        );
    }

    #[test]
    fn setting_a_duty_changes_the_file_and_the_value() {
        let mut r =
            Regeldatei::lesen(&datei(&json!({"mcp": {"a": {"lesen": []}}})), None).expect("file");
        let alt = r.sha256();
        assert!(r.setzen("vier_augen", true));
        assert!(r.setzen("mcp.a.freigabe", false));
        assert!(!r.setzen("unbekannt", true));
        assert_eq!(
            r.text(),
            r#"{"mcp":{"a":{"freigabe":false,"lesen":[]}},"stelle":{"vier_augen":true}}"#
        );
        assert_ne!(r.sha256(), alt);
        assert_eq!(r.pflicht("vier_augen"), Some(true));
        assert_eq!(r.pflicht("mcp.a.freigabe"), Some(false));
    }

    #[test]
    fn the_list_of_a_second_person() {
        let r = Regeldatei::lesen(
            &datei(&json!({"mcp": {"brain": {"zweite_person": ["brain_senken"]}, "a": {}}})),
            None,
        )
        .expect("file");
        assert_eq!(r.zweite_person("brain"), ["brain_senken"]);
        assert_eq!(r.zweite_person("a"), Vec::<String>::new());
        assert_eq!(r.zweite_person("fehlt"), Vec::<String>::new());
    }

    /// Orchestrator decision of 22.12.2026: a list `zweite_person` of another form is refused, never read as an empty list.
    #[test]
    fn a_list_of_a_second_person_of_another_form_is_refused() {
        for schlecht in [
            json!({"zweite_person": "brain_senken"}),
            json!({"zweite_person": null}),
            json!({"zweite_person": {"brain_senken": true}}),
            json!({"zweite_person": ["brain_senken", 7]}),
            json!({"zweite_person": [["brain_senken"]]}),
            // a wrong `lesen` could hide the overlap with `zweite_person`
            json!({"lesen": "brain_senken", "zweite_person": ["brain_senken"]}),
            json!({"lesen": [null], "zweite_person": ["brain_senken"]}),
            // the wrong type goes before the overlap (contract 2, order of the stages)
            json!({"lesen": ["x"], "zweite_person": ["x", 7]}),
        ] {
            let d = json!({"mcp": {"brain": schlecht}, "stelle": {"senken_zweite_person": true}});
            assert_eq!(
                Regeldatei::lesen(&datei(&d), None),
                Err(typ_falsch()),
                "{d}"
            );
        }
        // the type of any server and of a duty goes before the overlap of another server
        for schlecht in [
            json!({"mcp": {"a": {"lesen": ["x"], "zweite_person": ["x"]}, "b": {"zweite_person": 1}}}),
            json!({"mcp": {"a": {"lesen": ["x"], "zweite_person": ["x"]}, "b": {"freigabe": 1}}}),
        ] {
            assert_eq!(
                Regeldatei::lesen(&datei(&schlecht), None),
                Err(typ_falsch()),
                "{schlecht}"
            );
        }
    }

    /// Orchestrator decision of 22.12.2026: a tool that only reads needs no second person, so the overlap is refused.
    #[test]
    fn a_tool_in_lesen_and_zweite_person_is_refused() {
        let fehler = Err(Code::from(::einstellungen::Fehler::McpDoppelt));
        for schlecht in [
            json!({"mcp": {"brain": {"lesen": ["x"], "zweite_person": ["x"]}}}),
            json!({"mcp": {"a": {}, "brain": {"lesen": ["w", "x"], "zweite_person": ["y", "x"]}}}),
        ] {
            assert_eq!(
                Regeldatei::lesen(&datei(&schlecht), None),
                fehler,
                "{schlecht}"
            );
        }
        // the same name on two servers is no overlap
        let r = Regeldatei::lesen(
            &datei(&json!({"mcp": {"a": {"lesen": ["x"]}, "b": {"lesen": [], "zweite_person": ["x"]}}})),
            None,
        )
        .expect("file");
        assert_eq!(r.zweite_person("a"), Vec::<String>::new());
        assert_eq!(r.zweite_person("b"), ["x"]);
    }
}
