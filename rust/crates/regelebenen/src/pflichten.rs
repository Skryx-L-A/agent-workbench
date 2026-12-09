//! The duty file of the operator (contract `rust/spec/regelebenen/README.md`, section 15.19.2; A77, A78): the loader builds it from
//! the level `firma` and the settings file of contract 2. The export gate and the hook `pre-push` read it next to the rule file of
//! the gate (decision P1).
//!
//! A pure function: it takes the bytes of the settings file and the state of the levels and hands back the bytes of the file and
//! the notices. It opens no file and asks no service.

use serde_json::{Map, Value};

use crate::Stand;
use crate::katalog::{self, ENTWURF_SPERRT, ENTWURFSMARKIERUNG, KI_KENNZEICHNUNG};

/// The version of the duty file (15.19.2).
pub const FASSUNG: i64 = 1;
/// The fixed text of the draft marking (15.19.1, A78); it is not a key of the catalogue.
pub const ENTWURFSTEXT: &str = "Entwurf, KI-unterstützt";
/// The code of the notice for a customer without a counterpart in `kunden` of contract 2 (15.19.2, decision P3).
pub const KUNDE_UNBEKANNT: &str = "ebenen.kunde_unbekannt";

/// Why the loader writes no duty file. Every error is fail closed: the reader finds no valid file, and the check applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pflichtfehler {
    /// A value of the level `firma` fails its line of the catalogue (stage 7 of 15.4) or is `null`; the key.
    Wert(&'static str),
    /// The settings file fails contract 2; the code of its lowest stage, such as `einst.fassung_unbekannt`.
    Datei(&'static str),
}

impl Pflichtfehler {
    /// The fixed code of the error (15.19.2).
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Pflichtfehler::Wert(_) => "ebenen.firmenwert_ungueltig",
            Pflichtfehler::Datei(_) => "ebenen.datei_ungueltig",
        }
    }
}

/// The duty file and the notices of its building.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pflichten {
    /// The bytes of the file: RFC 8785 with a line feed at the end.
    pub datei: Vec<u8>,
    /// The index of every customer of [`KI_KENNZEICHNUNG`] without a counterpart in `kunden` of the settings file, in the order of
    /// the customers sorted byte for byte. The notice never names the customer (decision P3).
    pub kunde_unbekannt: Vec<usize>,
}

/// The value of `schluessel` on the level `firma`, or the default of the catalogue without one. A value outside its line of the
/// catalogue, and `null`, is an error with the key. Values below the company do not count (direction `nur_firma`).
pub(crate) fn firmenwert(stand: &Stand, schluessel: &'static str) -> Result<Value, &'static str> {
    let Some(e) = katalog::eintrag(schluessel) else {
        return Err(schluessel);
    };
    match stand.werte.firma.get(schluessel) {
        None => Ok(e.vorgabe.wert()),
        Some(w) if !w.is_null() && katalog::wert_gueltig(e, w, &stand.klassen, &stand.gruppen) => {
            Ok(w.clone())
        }
        Some(_) => Err(schluessel),
    }
}

/// The duty file for the settings file `datei` and the level `firma` of `stand` (15.19.2):
///
/// - `entwurf_sperrt` is the value of [`ENTWURF_SPERRT`]: a draft that no person has accepted locks the target repository (A78; the
///   export gate and the hook `pre-push` read it).
/// - `entwurfsmarkierung` is the value of [`ENTWURFSMARKIERUNG`].
/// - `ki_kennzeichnung` holds every customer of [`KI_KENNZEICHNUNG`] with `an: true` that stands in `kunden` of `datei`, as
///   `{"orte", "text"}` with the places sorted byte for byte; `an` is not in the file.
/// - A customer without a counterpart in `kunden` does not count, with `an` true or false; the other customers stay. It gives a
///   notice with its index (rule of section 6: an unknown customer gives a notice, the entry does not count).
///
/// The bytes are RFC 8785 with the keys `entwurf_sperrt`, `entwurfsmarkierung`, `fassung` and `ki_kennzeichnung` and a line feed at
/// the end.
///
/// # Errors
/// [`Pflichtfehler::Wert`] for a value of the level `firma` (checked first), [`Pflichtfehler::Datei`] for a settings file that
/// fails contract 2. No error writes a file.
pub fn datei(datei: &[u8], stand: &Stand) -> Result<Pflichten, Pflichtfehler> {
    let kennzeichnung = firmenwert(stand, KI_KENNZEICHNUNG).map_err(Pflichtfehler::Wert)?;
    let entwurf = firmenwert(stand, ENTWURFSMARKIERUNG).map_err(Pflichtfehler::Wert)?;
    let sperrt = firmenwert(stand, ENTWURF_SPERRT).map_err(Pflichtfehler::Wert)?;
    let gelesen = einstellungen::lesen(datei).map_err(|f| Pflichtfehler::Datei(f.code()))?;
    let leer = Map::new();
    let kunden = kennzeichnung.as_object().unwrap_or(&leer);
    let mut namen: Vec<&String> = kunden.keys().collect();
    namen.sort_unstable();
    let mut aus = Map::new();
    let mut kunde_unbekannt = Vec::new();
    for (index, name) in namen.into_iter().enumerate() {
        if gelesen.kunde(name).is_none() {
            kunde_unbekannt.push(index);
            continue;
        }
        let eintrag = &kunden[name.as_str()];
        if eintrag["an"] != Value::Bool(true) {
            continue;
        }
        let mut orte: Vec<&str> = eintrag["orte"]
            .as_array()
            .map(|o| o.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        orte.sort_unstable();
        let mut x = Map::new();
        x.insert("orte".to_owned(), Value::from(orte));
        x.insert("text".to_owned(), eintrag["text"].clone());
        aus.insert(name.clone(), Value::Object(x));
    }
    let mut obj = Map::new();
    obj.insert("entwurf_sperrt".to_owned(), sperrt);
    obj.insert("entwurfsmarkierung".to_owned(), entwurf);
    obj.insert("fassung".to_owned(), Value::from(FASSUNG));
    obj.insert("ki_kennzeichnung".to_owned(), Value::Object(aus));
    // Texts, truth values and one whole number hold no number that is not finite, so `kanonisch` cannot fail here; an empty text
    // would be no valid file, and the reader would apply the check (fail closed, decision P1).
    let mut text = formate::kette::kanonisch(&Value::Object(obj)).unwrap_or_default();
    text.push('\n');
    Ok(Pflichten {
        datei: text.into_bytes(),
        kunde_unbekannt,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{ENTWURFSTEXT, Pflichtfehler, datei, firmenwert};
    use crate::Stand;
    use crate::katalog::{ENTWURF_SPERRT, ENTWURFSMARKIERUNG, INVENTAR, KI_KENNZEICHNUNG};

    #[allow(clippy::needless_pass_by_value)]
    fn stand(firma: Value) -> Stand {
        Stand::aus_wert(&json!({
            "klassen": ["oeffentlich", "intern"], "admins": [], "gruppen": {},
            "werte": {"firma": firma, "gruppen": {}, "nutzer": {}}
        }))
        .expect("state")
    }

    fn einst(kunden: &[&str]) -> Vec<u8> {
        let k: Vec<Value> = kunden.iter().map(|k| json!({"schluessel": k})).collect();
        serde_json::to_vec(&json!({
            "fassung": 1, "klassen": ["oeffentlich", "intern"],
            "routen": [{"schluessel": "r", "art": "lokal", "klasse": "intern"}],
            "kunden": k, "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []}
        }))
        .expect("bytes")
    }

    fn text(s: &Stand, kunden: &[&str]) -> String {
        String::from_utf8(datei(&einst(kunden), s).expect("file").datei).expect("utf-8")
    }

    #[test]
    fn default_is_off_for_everything() {
        assert_eq!(
            text(&stand(json!({})), &[]),
            "{\"entwurf_sperrt\":true,\"entwurfsmarkierung\":false,\"fassung\":1,\"ki_kennzeichnung\":{}}\n"
        );
        assert_eq!(ENTWURFSTEXT, "Entwurf, KI-unterstützt");
    }

    #[test]
    fn only_customers_on_and_known_count_with_their_index() {
        let s = stand(json!({KI_KENNZEICHNUNG: {
            "b": {"an": true, "text": "T", "orte": ["quelltext", "doku"]},
            "a": {"an": false, "text": "T", "orte": []},
            "c": {"an": true, "text": "T", "orte": ["doku"]}}}));
        let p = datei(&einst(&["a", "b"]), &s).expect("file");
        assert_eq!(
            String::from_utf8(p.datei).expect("utf-8"),
            "{\"entwurf_sperrt\":true,\"entwurfsmarkierung\":false,\"fassung\":1,\"ki_kennzeichnung\":{\"b\":{\"orte\":[\"doku\",\"quelltext\"],\"text\":\"T\"}}}\n"
        );
        assert_eq!(p.kunde_unbekannt, vec![2]);
        assert_eq!(
            datei(&einst(&["a", "b", "c"]), &s)
                .expect("file")
                .kunde_unbekannt,
            Vec::<usize>::new()
        );
    }

    #[test]
    fn errors_come_in_their_order() {
        let falsch = stand(json!({KI_KENNZEICHNUNG: true, ENTWURFSMARKIERUNG: "ja"}));
        assert_eq!(
            datei(b"{", &falsch),
            Err(Pflichtfehler::Wert(KI_KENNZEICHNUNG))
        );
        let entwurf = stand(json!({ENTWURFSMARKIERUNG: null}));
        assert_eq!(
            datei(b"{", &entwurf),
            Err(Pflichtfehler::Wert(ENTWURFSMARKIERUNG))
        );
        let sperre = stand(json!({ENTWURF_SPERRT: "aus"}));
        assert_eq!(
            datei(b"{", &sperre),
            Err(Pflichtfehler::Wert(ENTWURF_SPERRT))
        );
        assert_eq!(
            datei(b"{", &stand(json!({}))),
            Err(Pflichtfehler::Datei("einst.json_ungueltig"))
        );
        assert_eq!(
            Pflichtfehler::Wert("x").code(),
            "ebenen.firmenwert_ungueltig"
        );
        assert_eq!(Pflichtfehler::Datei("x").code(), "ebenen.datei_ungueltig");
        assert_eq!(
            text(&stand(json!({ENTWURFSMARKIERUNG: true})), &[]).len(),
            84
        );
        assert_eq!(
            text(&stand(json!({ENTWURF_SPERRT: false})), &[]),
            "{\"entwurf_sperrt\":false,\"entwurfsmarkierung\":false,\"fassung\":1,\"ki_kennzeichnung\":{}}\n"
        );
    }

    #[test]
    fn firmenwert_gives_the_default_and_refuses_an_unknown_key() {
        let s = stand(json!({}));
        assert_eq!(firmenwert(&s, INVENTAR), Ok(Value::Bool(true)));
        assert_eq!(
            firmenwert(&s, "optionen.unbekannt"),
            Err("optionen.unbekannt")
        );
    }
}
