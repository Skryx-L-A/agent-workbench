//! The inventory of routes, models, harnesses and MCP servers (contract `rust/spec/regelebenen/README.md`, section 15.19.3; A94):
//! the loader builds it from the settings file of contract 2 and the level `firma`.
//!
//! A pure function: it takes the bytes of the settings file and the state of the levels. Reading the file is the work of the caller:
//! the service hands in the file of `lauf.einstellungen` of its start file, read as for every start (decision P5). The function opens
//! no file and asks no service.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::Stand;
use crate::json::streng_lesen;
use crate::katalog::{INVENTAR, INVENTAR_ARTEN, INVENTAR_PFLEGE, PFLEGEFELDER};
use crate::pflichten::firmenwert;

/// The version of the inventory (15.19.3).
pub const FASSUNG: i64 = 1;
/// The list per class of the models (15.1); the inventory reads it from the level `firma`.
const MODELLE: &str = "modelle";
/// The list per class of the harnesses (15.1); the inventory reads it from the level `firma`.
const HARNESSES: &str = "harnesses";

/// Why there is no inventory: exactly one code, of the first stage that fails (15.19.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Inventarfehler {
    /// A value of the level `firma` fails its line of the catalogue or is `null`; the key (stage 1 for [`INVENTAR`], stage 4 for
    /// [`INVENTAR_PFLEGE`], `modelle` and `harnesses`).
    Wert(&'static str),
    /// The option [`INVENTAR`] is off: the command says „aus" (stage 2).
    Aus,
    /// The settings file fails contract 2; the code of its lowest stage (stage 3). The file is unreadable for the inventory; it
    /// never gives an empty inventory (decision P5).
    Datei(&'static str),
}

impl Inventarfehler {
    /// The fixed code of the error (15.19.3).
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Inventarfehler::Wert(_) => "ebenen.firmenwert_ungueltig",
            Inventarfehler::Aus => "ebenen.inventar_aus",
            Inventarfehler::Datei(_) => "ebenen.datei_ungueltig",
        }
    }
}

/// The inventory: its entries in the order of the output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inventar {
    eintraege: Vec<Value>,
}

impl Inventar {
    /// The entries, each an object with `art`, `name` and the five fields `klasse`, `zweck`, `verantwortlich`, `status` and
    /// `pruefdatum`; an empty field is `null`.
    #[must_use]
    pub fn eintraege(&self) -> &[Value] {
        &self.eintraege
    }

    /// The inventory as RFC 8785 `{"eintraege":[...],"fassung":1}` with a line feed at the end.
    #[must_use]
    pub fn json(&self) -> Vec<u8> {
        let mut obj = Map::new();
        obj.insert("eintraege".to_owned(), Value::from(self.eintraege.clone()));
        obj.insert("fassung".to_owned(), Value::from(FASSUNG));
        zeile(&Value::Object(obj)).into_bytes()
    }

    /// The export as JSON Lines: one line per entry, the same object in RFC 8785, in the same order; empty without an entry.
    #[must_use]
    pub fn export(&self) -> Vec<u8> {
        self.eintraege
            .iter()
            .map(zeile)
            .collect::<String>()
            .into_bytes()
    }
}

/// A value in RFC 8785 with a line feed. Texts, truth values, `null` and one whole number hold no number that is not finite, so
/// `kanonisch` cannot fail here.
fn zeile(wert: &Value) -> String {
    let mut text = formate::kette::kanonisch(wert).unwrap_or_default();
    text.push('\n');
    text
}

/// The highest of `ks` by its position in `klassen`; a class outside `klassen` does not count, and none gives `None`.
fn hoechste(ks: &[String], klassen: &[String]) -> Option<String> {
    ks.iter()
        .filter_map(|k| klassen.iter().position(|x| x == k))
        .max()
        .map(|i| klassen[i].clone())
}

/// Every name of the lists per class in `wert` (`modelle` or `harnesses` of the level `firma`) with its classes.
fn aus_klassenliste(wert: &Value, ziel: &mut BTreeMap<String, Vec<String>>) {
    for (klasse, liste) in wert.as_object().into_iter().flatten() {
        for name in liste
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            ziel.entry(name.to_owned())
                .or_default()
                .push(klasse.clone());
        }
    }
}

/// The inventory of the settings file `datei` and the level `firma` of `stand` (15.19.3):
///
/// - `route`: every route of the file; `klasse` is the class of the route.
/// - `modell`: every `modell` at a route and every name in `modelle`; `klasse` is the highest of the classes of these routes and
///   lists.
/// - `harness`: every key of the block `harness` and every name in `harnesses`; `klasse` is the highest class of these lists, else
///   `null`.
/// - `mcp`: every server of the block `mcp`; `klasse` is `null`, contract 2 has no class per server (decision P4).
///
/// The four maintained fields come from `inventar.pflege`; a missing field is `null`, and a maintained entry without a counterpart
/// is left out (decision P6). Empty fields lock nothing. The entries stand by kind (`route`, `modell`, `harness`, `mcp`), then by
/// name byte for byte.
///
/// # Errors
/// In this order: [`Inventarfehler::Wert`] for `optionen.inventar`, [`Inventarfehler::Aus`], [`Inventarfehler::Datei`],
/// [`Inventarfehler::Wert`] for `inventar.pflege`, `modelle` and `harnesses` of the level `firma`.
pub fn inventar(datei: &[u8], stand: &Stand) -> Result<Inventar, Inventarfehler> {
    if firmenwert(stand, INVENTAR).map_err(Inventarfehler::Wert)? != Value::Bool(true) {
        return Err(Inventarfehler::Aus);
    }
    let gelesen = einstellungen::lesen(datei).map_err(|f| Inventarfehler::Datei(f.code()))?;
    let pflege = firmenwert(stand, INVENTAR_PFLEGE).map_err(Inventarfehler::Wert)?;
    let modelle = firmenwert(stand, MODELLE).map_err(Inventarfehler::Wert)?;
    let harnesses = firmenwert(stand, HARNESSES).map_err(Inventarfehler::Wert)?;
    let klassen = gelesen.klassen();

    // kind -> name -> class (or the classes it counts from)
    let mut je_art: [BTreeMap<String, Vec<String>>; 4] = Default::default();
    for r in gelesen.routen() {
        je_art[0].insert(r.schluessel().to_owned(), vec![r.klasse().to_owned()]);
        if let Some(m) = r.modell() {
            je_art[1]
                .entry(m.to_owned())
                .or_default()
                .push(r.klasse().to_owned());
        }
    }
    aus_klassenliste(&modelle, &mut je_art[1]);
    // The typed view of the crate `einstellungen` does not hand out the keys of the block `harness`; the file passed its check
    // above, so the strict reader reads it.
    let roh = streng_lesen(datei).unwrap_or(Value::Null);
    for h in roh
        .get("harness")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        je_art[2].entry(h.0.clone()).or_default();
    }
    aus_klassenliste(&harnesses, &mut je_art[2]);
    for s in gelesen.mcp() {
        je_art[3].insert(s.name().to_owned(), Vec::new());
    }

    let gepflegt: Vec<&Map<String, Value>> = pflege
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .collect();
    let mut eintraege = Vec::new();
    for (art, namen) in INVENTAR_ARTEN.iter().zip(&je_art) {
        for (name, ks) in namen {
            let p = gepflegt
                .iter()
                .find(|x| x["art"] == *art && x["name"] == name.as_str());
            let mut e = Map::new();
            e.insert("art".to_owned(), Value::from(*art));
            e.insert("name".to_owned(), Value::from(name.as_str()));
            e.insert(
                "klasse".to_owned(),
                hoechste(ks, klassen).map_or(Value::Null, Value::String),
            );
            for f in PFLEGEFELDER {
                let w = p.and_then(|p| p.get(f)).cloned().unwrap_or(Value::Null);
                e.insert(f.to_owned(), w);
            }
            eintraege.push(Value::Object(e));
        }
    }
    Ok(Inventar { eintraege })
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{Inventarfehler, hoechste, inventar};
    use crate::Stand;
    use crate::katalog::{INVENTAR, INVENTAR_PFLEGE};

    #[allow(clippy::needless_pass_by_value)]
    fn stand(firma: Value) -> Stand {
        Stand::aus_wert(&json!({
            "klassen": ["oeffentlich", "intern", "kundendaten"], "admins": [], "gruppen": {},
            "werte": {"firma": firma, "gruppen": {}, "nutzer": {}}
        }))
        .expect("state")
    }

    fn datei() -> Vec<u8> {
        serde_json::to_vec(&json!({
            "fassung": 2, "klassen": ["oeffentlich", "intern", "kundendaten"], "vorgabestufe": "kundendaten",
            "routen": [
                {"schluessel": "z", "art": "lokal", "klasse": "kundendaten", "ziel": "http://127.0.0.1:11434/v1",
                 "modell": "m", "netzziele": []},
                {"schluessel": "a", "art": "lokal", "klasse": "oeffentlich", "ziel": "http://127.0.0.1:11434/v1",
                 "modell": "m", "netzziele": []}],
            "kunden": [], "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []},
            "harness": {"copilot": {"werkzeuge_ohne_rueckfrage": []}},
            "mcp": {"t": {"lesen": ["get"], "schreiben": ["update"]}}
        }))
        .expect("bytes")
    }

    fn paare(s: &Stand) -> Vec<(String, String, Value)> {
        inventar(&datei(), s)
            .expect("inventory")
            .eintraege()
            .iter()
            .map(|e| {
                (
                    e["art"].as_str().expect("art").to_owned(),
                    e["name"].as_str().expect("name").to_owned(),
                    e["klasse"].clone(),
                )
            })
            .collect()
    }

    #[test]
    fn order_and_highest_class() {
        let s =
            stand(json!({"harnesses": {"intern": ["pi", "copilot"], "oeffentlich": ["copilot"]}}));
        assert_eq!(
            paare(&s),
            vec![
                ("route".into(), "a".into(), json!("oeffentlich")),
                ("route".into(), "z".into(), json!("kundendaten")),
                ("modell".into(), "m".into(), json!("kundendaten")),
                ("harness".into(), "copilot".into(), json!("intern")),
                ("harness".into(), "pi".into(), json!("intern")),
                ("mcp".into(), "t".into(), Value::Null),
            ]
        );
        let k: Vec<String> = ["a", "b", "c"].map(String::from).to_vec();
        assert_eq!(hoechste(&["c".into(), "a".into()], &k), Some("c".into()));
        assert_eq!(hoechste(&["x".into()], &k), None);
        assert_eq!(hoechste(&[], &k), None);
    }

    #[test]
    fn maintained_fields_match_kind_and_name() {
        let s = stand(json!({INVENTAR_PFLEGE: [
            {"art": "modell", "name": "a", "zweck": "falsche Art"},
            {"art": "route", "name": "a", "status": "aktiv", "pruefdatum": "2026-02-28"}]}));
        let inv = inventar(&datei(), &s).expect("inventory");
        let e = inv.eintraege();
        assert_eq!(e[0]["status"], json!("aktiv"));
        assert_eq!(e[0]["pruefdatum"], json!("2026-02-28"));
        assert_eq!(e[0]["zweck"], Value::Null);
        assert_eq!(e[2]["zweck"], Value::Null);
        let json = String::from_utf8(inv.json()).expect("utf-8");
        let export = String::from_utf8(inv.export()).expect("utf-8");
        assert!(json.ends_with("],\"fassung\":1}\n"), "{json}");
        assert_eq!(export.lines().count(), 5);
        assert!(export.ends_with('\n'));
        assert!(json.starts_with(&format!(
            "{{\"eintraege\":[{}",
            export.lines().next().expect("line")
        )));
    }

    #[test]
    fn codes_in_their_order() {
        assert_eq!(
            inventar(b"{", &stand(json!({INVENTAR: 1}))),
            Err(Inventarfehler::Wert(INVENTAR))
        );
        assert_eq!(
            inventar(b"{", &stand(json!({INVENTAR: false}))),
            Err(Inventarfehler::Aus)
        );
        assert_eq!(
            inventar(b"{", &stand(json!({INVENTAR_PFLEGE: 1}))),
            Err(Inventarfehler::Datei("einst.json_ungueltig"))
        );
        assert_eq!(
            inventar(&datei(), &stand(json!({INVENTAR_PFLEGE: 1}))),
            Err(Inventarfehler::Wert(INVENTAR_PFLEGE))
        );
        assert_eq!(
            inventar(&datei(), &stand(json!({"modelle": null}))),
            Err(Inventarfehler::Wert("modelle"))
        );
        assert_eq!(
            inventar(&datei(), &stand(json!({"harnesses": {"intern": ["x"]}}))),
            Err(Inventarfehler::Wert("harnesses"))
        );
        assert_eq!(
            Inventarfehler::Wert("x").code(),
            "ebenen.firmenwert_ungueltig"
        );
        assert_eq!(Inventarfehler::Aus.code(), "ebenen.inventar_aus");
        assert_eq!(Inventarfehler::Datei("x").code(), "ebenen.datei_ungueltig");
    }

    #[test]
    fn an_empty_inventory_gives_an_empty_export() {
        let f1 = serde_json::to_vec(&json!({
            "fassung": 1, "klassen": ["intern"], "routen": [{"schluessel": "r", "art": "lokal", "klasse": "intern"}],
            "kunden": [], "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []}}))
        .expect("bytes");
        let inv = inventar(&f1, &stand(json!({}))).expect("inventory");
        assert_eq!(inv.eintraege().len(), 1);
        let leer = super::Inventar { eintraege: vec![] };
        assert_eq!(leer.export(), Vec::<u8>::new());
        assert_eq!(leer.json(), b"{\"eintraege\":[],\"fassung\":1}\n".to_vec());
    }
}
