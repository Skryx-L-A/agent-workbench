//! The real write gate for [`Torweg`](super::Torweg): the trait [`Schreibtor`] on top of the crate `schreibtor`.
//!
//! The write path hands the request, the context and the situation over as JSON objects of contract `schreibtor`, section 3,
//! and the settings as they are at the moment of the call (contract `braind`, 10.3). This part reads the three objects into
//! the types of the gate, calls [`schreibtor::entscheide`] with `vorgabe` of the settings handed in, and turns the answer
//! back into a [`Torantwort`]. It holds no copy of the settings, so a new file counts with the next call.
//!
//! Fail closed: an object that breaks the form of sections 3.2 and 3.3, or an answer of the gate that does not fit its own
//! contract, is a refusal ([`GRUND_EINGABE`], [`GRUND_INTERN`]), never `schreiben`. The write path turns both into the error
//! `braind.tor_abgelehnt`.

use serde_json::{Map, Value};

use schreibtor::{
    Ablehnung, Anfrage, Antwort, Bestand, Erbe, Ergebnis, Erkannt, Felder, Freigabe, Herkunft,
    Kontext, Roh, Schreiben, Werkzeug, Ziel,
};

use super::{Schreibtor, Torantwort};
use crate::Lage;
use crate::rechte::pseudonym_form;

#[cfg(test)]
mod tests;

/// The refusal for an object of the write path that breaks the form of contract `schreibtor`, sections 3.2 and 3.3.
pub const GRUND_EINGABE: &str = "eingabe-ungueltig";

/// The refusal for an answer of the gate that does not fit its contract (a class missing at `schreiben`, no tool at
/// `freigabe-noetig`).
pub const GRUND_INTERN: &str = "tor-intern";

/// A source of the block `schreiben` other than the settings of the call; only tests use one.
type Quelle = Box<dyn Fn(&Lage) -> Schreiben + Send + Sync>;

/// The write gate of the crate `schreibtor`. It is called with the settings of the moment; the block `schreiben` is the one of
/// those settings (contract 2, version 3, addendum 17.12.2026), read again with every call.
pub struct EchtesTor {
    schreiben: Option<Quelle>,
}

impl EchtesTor {
    /// The gate with the block `schreiben` of the settings of each call ([`Lage::schreiben`]). A file without the block gives
    /// the block that is missing: the class of the place is chosen in advance and no rule of the admins raises a class.
    #[must_use]
    pub fn neu() -> Self {
        Self { schreiben: None }
    }

    /// The gate with another source of the block `schreiben`, for tests. The source gets the settings of the call.
    #[must_use]
    pub fn mit_schreiben(quelle: impl Fn(&Lage) -> Schreiben + Send + Sync + 'static) -> Self {
        Self {
            schreiben: Some(Box::new(quelle)),
        }
    }
}

impl Default for EchtesTor {
    fn default() -> Self {
        Self::neu()
    }
}

impl Schreibtor for EchtesTor {
    fn entscheide(
        &self,
        stand: &Lage,
        anfrage: &Value,
        kontext: &Value,
        lage: &Value,
    ) -> Torantwort {
        let Ok(kontext) = kontext_lesen(kontext, stand) else {
            return abgelehnt(GRUND_EINGABE);
        };
        let Ok(lage) = lage_lesen(lage, stand, kontext.herkunft) else {
            return abgelehnt(GRUND_EINGABE);
        };
        let eigen;
        let schreiben = match &self.schreiben {
            Some(quelle) => {
                eigen = quelle(stand);
                &eigen
            }
            None => &stand.schreiben,
        };
        let antwort = schreibtor::entscheide(
            &stand.vorgabe,
            schreiben,
            &kontext,
            &anfrage_lesen(anfrage),
            &lage,
        );
        torantwort(&antwort)
    }
}

/// A refusal with a code.
fn abgelehnt(grund: &str) -> Torantwort {
    Torantwort::Abgelehnt(grund.to_owned())
}

/// The answer of the gate for the write path.
fn torantwort(a: &Antwort) -> Torantwort {
    match (a.ergebnis, &a.klasse) {
        (Ergebnis::Abgelehnt, _) => abgelehnt(a.grund.map_or(GRUND_INTERN, Ablehnung::code)),
        (Ergebnis::Schreiben, Some(klasse)) => Torantwort::Schreiben {
            klasse: klasse.clone(),
            kunde: a.kunde.clone(),
        },
        (Ergebnis::FreigabeNoetig, Some(klasse)) => match a.werkzeug {
            Some(w) => Torantwort::FreigabeNoetig {
                klasse: klasse.clone(),
                kunde: a.kunde.clone(),
                werkzeug: w.name().to_owned(),
            },
            None => abgelehnt(GRUND_INTERN),
        },
        _ => abgelehnt(GRUND_INTERN),
    }
}

// --- reading the three objects --------------------------------------------------------------------------------------------

/// An object that breaks the form.
struct Ungueltig;

/// The result of a reader.
type Lese<T> = Result<T, Ungueltig>;

/// The value as an object with exactly these keys.
fn genau<'a>(w: &'a Value, keys: &[&str]) -> Lese<&'a Map<String, Value>> {
    let m = w.as_object().ok_or(Ungueltig)?;
    if m.len() == keys.len() && keys.iter().all(|k| m.contains_key(*k)) {
        Ok(m)
    } else {
        Err(Ungueltig)
    }
}

/// A value that stands in for a missing field when an object was checked to have it.
static NULL: Value = Value::Null;

/// A field of an object that was checked to have it.
fn feld<'a>(m: &'a Map<String, Value>, name: &str) -> &'a Value {
    m.get(name).unwrap_or(&NULL)
}

/// A key of the form of contract 1 and 2.
fn kennung(w: &Value) -> Lese<String> {
    match w.as_str() {
        Some(s) if einstellungen::ist_kennung(s) => Ok(s.to_owned()),
        _ => Err(Ungueltig),
    }
}

/// A list of keys.
fn kennungen(w: &Value) -> Lese<Vec<String>> {
    w.as_array().ok_or(Ungueltig)?.iter().map(kennung).collect()
}

/// A class of the settings, or `null`.
fn klasse_oder_null(w: &Value, stand: &Lage) -> Lese<Option<String>> {
    match w {
        Value::Null => Ok(None),
        Value::String(s) if stand.vorgabe.rang(s).is_some() => Ok(Some(s.clone())),
        _ => Err(Ungueltig),
    }
}

/// A pseudonym, or `null`.
fn person_oder_null(w: &Value) -> Lese<Option<String>> {
    match w {
        Value::Null => Ok(None),
        Value::String(s) if pseudonym_form(s) => Ok(Some(s.clone())),
        _ => Err(Ungueltig),
    }
}

/// The value as the gate sees a field: `null`, a text, or anything else.
fn roh_von(w: &Value) -> Roh {
    match w {
        Value::Null => Roh::Null,
        Value::String(s) => Roh::Text(s.clone()),
        _ => Roh::Andere,
    }
}

/// The request as the writer sent it. No check of the form here: that is rule S1 of the gate.
fn anfrage_lesen(w: &Value) -> Anfrage {
    let Some(m) = w.as_object() else {
        return Anfrage::Fremd;
    };
    let bekannt = [
        "ziel",
        "art",
        "inhalt",
        "vorher_sha256",
        "klasse",
        "kunde",
        "grund",
    ];
    if m.keys().any(|k| !bekannt.contains(&k.as_str())) {
        return Anfrage::Fremd;
    }
    let roh = |name: &str| m.get(name).map(roh_von);
    Anfrage::Felder(Felder {
        art: roh("art"),
        ziel: roh("ziel"),
        inhalt: roh("inhalt"),
        vorher_sha256: roh("vorher_sha256"),
        klasse: roh("klasse"),
        kunde: roh("kunde"),
        grund: roh("grund"),
    })
}

/// The context, section 3.2.
fn kontext_lesen(w: &Value, stand: &Lage) -> Lese<Kontext> {
    let m = genau(
        w,
        &[
            "herkunft",
            "sitzung",
            "route",
            "freigabe",
            "person",
            "entscheidend",
        ],
    )?;
    let herkunft = match feld(m, "herkunft").as_str() {
        Some("modell") => Herkunft::Modell,
        Some("mensch") => Herkunft::Mensch,
        _ => return Err(Ungueltig),
    };
    let route = match feld(m, "route") {
        Value::Null => None,
        Value::String(r) => Some(r.clone()),
        _ => return Err(Ungueltig),
    };
    let sitzung = match (herkunft, feld(m, "sitzung")) {
        (Herkunft::Modell, s) => Some(kennung(s)?),
        (Herkunft::Mensch, Value::Null) => None,
        (Herkunft::Mensch, _) => return Err(Ungueltig),
    };
    if herkunft == Herkunft::Mensch && route.is_some() {
        return Err(Ungueltig);
    }
    let freigabe = freigabe_lesen(feld(m, "freigabe"), stand)?;
    let person = person_oder_null(feld(m, "person"))?;
    let entscheidend = person_oder_null(feld(m, "entscheidend"))?;
    if entscheidend.is_some() && freigabe.is_none() {
        return Err(Ungueltig);
    }
    if herkunft == Herkunft::Mensch && freigabe.is_some() && entscheidend.is_none() {
        return Err(Ungueltig);
    }
    Ok(Kontext {
        herkunft,
        sitzung,
        route,
        freigabe,
        person,
        entscheidend,
    })
}

/// `kontext.freigabe`: `null` or exactly `klasse`, `kunde`, `werkzeug` and `zweite_person`.
fn freigabe_lesen(w: &Value, stand: &Lage) -> Lese<Option<Freigabe>> {
    if w.is_null() {
        return Ok(None);
    }
    let f = genau(w, &["klasse", "kunde", "werkzeug", "zweite_person"])?;
    let klasse = klasse_oder_null(feld(f, "klasse"), stand)?.ok_or(Ungueltig)?;
    let kunde = match feld(f, "kunde") {
        Value::Null => None,
        k => Some(kennung(k)?),
    };
    let werkzeug = match feld(f, "werkzeug").as_str() {
        Some("brain_schreiben") => Werkzeug::Schreiben,
        Some("brain_senken") => Werkzeug::Senken,
        _ => return Err(Ungueltig),
    };
    let Value::Bool(zweite_person) = feld(f, "zweite_person") else {
        return Err(Ungueltig);
    };
    Ok(Some(Freigabe {
        klasse,
        kunde,
        werkzeug,
        zweite_person: *zweite_person,
    }))
}

/// The situation, section 3.3.
fn lage_lesen(w: &Value, stand: &Lage, herkunft: Herkunft) -> Lese<schreibtor::Lage> {
    let m = genau(w, &["ziel", "ort", "kennzeichen", "erkannt", "erbe"])?;
    let erbe = match feld(m, "erbe") {
        Value::Null if herkunft == Herkunft::Mensch => Erbe::Keins,
        Value::Null => return Err(Ungueltig),
        Value::String(s) if s == "unklar" => Erbe::Unklar,
        e => {
            let p = klassenpaar_lesen(e, stand)?;
            Erbe::Wert {
                klasse: p.klasse,
                kunden: p.kunden,
            }
        }
    };
    Ok(schreibtor::Lage {
        ziel: ziel_lesen(feld(m, "ziel"))?,
        ort: klasse_oder_null(feld(m, "ort"), stand)?,
        kennzeichen: kennungen(feld(m, "kennzeichen"))?,
        erkannt: klassenpaar_lesen(feld(m, "erkannt"), stand)?,
        erbe,
    })
}

/// `{"klasse": …, "kunden": […]}`.
fn klassenpaar_lesen(w: &Value, stand: &Lage) -> Lese<Erkannt> {
    let m = genau(w, &["klasse", "kunden"])?;
    Ok(Erkannt {
        klasse: klasse_oder_null(feld(m, "klasse"), stand)?,
        kunden: kennungen(feld(m, "kunden"))?,
    })
}

/// `lage.ziel`: `{"vorhanden": false}` or the four fields of a note.
fn ziel_lesen(w: &Value) -> Lese<Ziel> {
    let z = w.as_object().ok_or(Ungueltig)?;
    if z.len() == 1 && matches!(z.get("vorhanden"), Some(Value::Bool(false))) {
        return Ok(Ziel::Neu);
    }
    let z = genau(w, &["vorhanden", "sha256", "klasse", "kunde"])?;
    if !matches!(feld(z, "vorhanden"), Value::Bool(true)) {
        return Err(Ungueltig);
    }
    match feld(z, "sha256").as_str() {
        Some(h) if schreibtor::form::ist_hex64(h) => Ok(Ziel::Vorhanden(Bestand {
            sha256: h.to_owned(),
            klasse: roh_von(feld(z, "klasse")),
            kunde: roh_von(feld(z, "kunde")),
        })),
        _ => Err(Ungueltig),
    }
}
