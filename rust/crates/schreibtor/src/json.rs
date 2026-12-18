//! One case of the contract (section 7) as JSON: reads it, checks its form, asks the gate for every request and writes the
//! answers. The decision itself is [`crate::entscheide`]; this module only turns JSON into its types and back.
//!
//! A case that breaks the form is an error with one line of text; no answer is made then (the program exits with 2).

use serde_json::{Map, Value, json};

use crate::form::ist_hex64;
use crate::ohne_doppel;
use crate::tor::entscheide;
use crate::typen::{
    Ablehnung, Anfrage, Antwort, Bestand, Erbe, Erkannt, Felder, Freigabe, Herkunft, Kontext, Lage,
    Regel, Roh, Schreiben, Vorbelegung, Werkzeug, Ziel,
};

/// The most bytes of a case.
pub const MAX_BYTES: usize = 4_194_304;

/// A value that stands in for a missing field when a map was checked to have it.
static NULL: Value = Value::Null;

/// Runs one case: `{"antworten": [...]}`, one answer for every entry of `anfragen` in the same order.
///
/// # Errors
///
/// Returns one line of text if the case is invalid: more than [`MAX_BYTES`], no JSON, no object, a duplicate key in any
/// object, a field the case does not know, an invalid settings object, or an entry whose `kontext` or `lage` breaks the form
/// of sections 3.2 and 3.3. A wrong `anfrage` is never an error; it is answered with `anfrage-ungueltig`.
pub fn lauf(eingabe: &[u8]) -> Result<Value, String> {
    if eingabe.len() > MAX_BYTES {
        return Err(format!("the input has more than {MAX_BYTES} bytes"));
    }
    let wert =
        ohne_doppel::lesen(eingabe).map_err(|e| format!("the input is no valid JSON: {e}"))?;
    let fall = objekt(&wert, "case")?;
    nur(
        fall,
        &["name", "regeln", "beschreibung", "vorgabe", "anfragen"],
        "case",
    )?;
    let (vorgabe, schreiben) = vorgabe_lesen(fall.get("vorgabe").ok_or("vorgabe is missing")?)?;
    let anfragen = fall
        .get("anfragen")
        .and_then(Value::as_array)
        .ok_or("anfragen is missing or no list")?;
    let eintraege = anfragen
        .iter()
        .map(|e| eintrag_lesen(&vorgabe, e))
        .collect::<Result<Vec<_>, _>>()?;
    let antworten: Vec<Value> = eintraege
        .iter()
        .map(|(kontext, anfrage, lage)| {
            antwort_json(&entscheide(&vorgabe, &schreiben, kontext, anfrage, lage))
        })
        .collect();
    Ok(json!({ "antworten": antworten }))
}

/// The answer of the gate as the contract writes it (section 6): six fields.
#[must_use]
pub fn antwort_json(a: &Antwort) -> Value {
    json!({
        "ergebnis": a.ergebnis.name(),
        "grund": a.grund.map(Ablehnung::code),
        "klasse": a.klasse,
        "kunde": a.kunde,
        "klasse_alt": a.klasse_alt,
        "werkzeug": a.werkzeug.map(Werkzeug::name),
    })
}

// ---------------------------------------------------------------- small readers

/// The value as an object.
fn objekt<'a>(w: &'a Value, was: &str) -> Result<&'a Map<String, Value>, String> {
    w.as_object().ok_or_else(|| format!("{was} is no object"))
}

/// The field, or `null` if it is missing.
fn feld<'a>(m: &'a Map<String, Value>, name: &str) -> &'a Value {
    m.get(name).unwrap_or(&NULL)
}

/// Every key of the object is one of `erlaubt`.
fn nur(m: &Map<String, Value>, erlaubt: &[&str], was: &str) -> Result<(), String> {
    match m.keys().find(|k| !erlaubt.contains(&k.as_str())) {
        Some(k) => Err(format!("{was} has the unknown field {k:?}")),
        None => Ok(()),
    }
}

/// The object has exactly the keys in `erlaubt`.
fn genau(m: &Map<String, Value>, erlaubt: &[&str], was: &str) -> Result<(), String> {
    nur(m, erlaubt, was)?;
    match erlaubt.iter().find(|k| !m.contains_key(**k)) {
        Some(k) => Err(format!("{was} lacks the field {k:?}")),
        None => Ok(()),
    }
}

/// True if `s` has the key form `^[a-z0-9][a-z0-9._-]{0,63}$`.
fn ist_kennung(s: &str) -> bool {
    let b = s.as_bytes();
    let Some((erstes, rest)) = b.split_first() else {
        return false;
    };
    b.len() <= 64
        && (erstes.is_ascii_lowercase() || erstes.is_ascii_digit())
        && rest.iter().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'.' | b'_' | b'-')
        })
}

/// True if `s` is a pseudonym of a person: `ps_` and 32 lower-case hexadecimal digits.
fn ist_pseudonym(s: &str) -> bool {
    s.strip_prefix("ps_").is_some_and(|rest| {
        rest.len() == 32 && rest.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    })
}

/// A text of the key form.
fn kennung(w: &Value, was: &str) -> Result<String, String> {
    match w.as_str() {
        Some(s) if ist_kennung(s) => Ok(s.to_owned()),
        _ => Err(format!("{was} is no key")),
    }
}

/// A list of keys.
fn kennungen(w: &Value, was: &str) -> Result<Vec<String>, String> {
    w.as_array()
        .ok_or_else(|| format!("{was} is no list"))?
        .iter()
        .map(|x| kennung(x, was))
        .collect()
}

/// A key of `klassen`, or `null`.
fn klasse_oder_null(w: &Value, kl: &[String], was: &str) -> Result<Option<String>, String> {
    match w {
        Value::Null => Ok(None),
        Value::String(s) if kl.contains(s) => Ok(Some(s.clone())),
        _ => Err(format!("{was} is no class")),
    }
}

/// A person: `null` or a pseudonym.
fn person_oder_null(w: &Value, was: &str) -> Result<Option<String>, String> {
    match w {
        Value::Null => Ok(None),
        Value::String(s) if ist_pseudonym(s) => Ok(Some(s.clone())),
        _ => Err(format!("{was} is no pseudonym")),
    }
}

/// The value as the gate sees a field of a note: `null`, a text, or anything else.
fn roh_von(w: &Value) -> Roh {
    match w {
        Value::Null => Roh::Null,
        Value::String(s) => Roh::Text(s.clone()),
        _ => Roh::Andere,
    }
}

// ---------------------------------------------------------------- settings

/// The settings of contract 3, section 2, and the block `schreiben` (section 7 of this contract).
fn vorgabe_lesen(w: &Value) -> Result<(datentor::Vorgabe, Schreiben), String> {
    let v = objekt(w, "vorgabe")?;
    nur(
        v,
        &[
            "klassen",
            "vorgabestufe",
            "routen",
            "kunden",
            "kundendaten_an_cloud",
            "schreiben",
        ],
        "vorgabe",
    )?;
    let klassen = kennungen(feld(v, "klassen"), "klassen")?;
    let stufe = match v.get("vorgabestufe") {
        None => None,
        Some(s) => Some(kennung(s, "vorgabestufe")?),
    };
    let routen = liste_von(feld(v, "routen"), "routen")?
        .into_iter()
        .map(route_lesen)
        .collect::<Result<Vec<_>, _>>()?;
    let kunden = liste_von(feld(v, "kunden"), "kunden")?
        .into_iter()
        .map(kunde_lesen)
        .collect::<Result<Vec<_>, _>>()?;
    let freigaben = match v.get("kundendaten_an_cloud") {
        None => Vec::new(),
        Some(k) => freigaben_lesen(k)?,
    };
    let vorgabe = datentor::Vorgabe::neu(klassen, stufe, routen, kunden, freigaben)
        .map_err(|e| format!("vorgabe: {e}"))?;
    let schreiben = match v.get("schreiben") {
        None => Schreiben::default(),
        Some(b) => schreiben_lesen(b, &vorgabe)?,
    };
    Ok((vorgabe, schreiben))
}

/// A list of objects.
fn liste_von<'a>(w: &'a Value, was: &str) -> Result<Vec<&'a Map<String, Value>>, String> {
    w.as_array()
        .ok_or_else(|| format!("{was} is no list"))?
        .iter()
        .map(|x| objekt(x, was))
        .collect()
}

/// A route: `schluessel`, `art` (`cloud` or `lokal`) and a `klasse` that may be `null` or missing.
fn route_lesen(r: &Map<String, Value>) -> Result<datentor::Route, String> {
    nur(r, &["schluessel", "art", "klasse"], "route")?;
    let art = match feld(r, "art").as_str() {
        Some("cloud") => datentor::Art::Cloud,
        Some("lokal") => datentor::Art::Lokal,
        _ => return Err("route: art is neither cloud nor lokal".to_owned()),
    };
    let klasse = match r.get("klasse") {
        None | Some(Value::Null) => None,
        Some(k) => Some(kennung(k, "klasse of a route")?),
    };
    Ok(datentor::Route {
        schluessel: kennung(feld(r, "schluessel"), "schluessel of a route")?,
        art,
        klasse,
    })
}

/// A customer: `schluessel`, and the lists `erlaubt` and `verboten`, each empty if missing.
fn kunde_lesen(k: &Map<String, Value>) -> Result<datentor::Kunde, String> {
    nur(k, &["schluessel", "erlaubt", "verboten"], "kunde")?;
    let liste = |name: &str| match k.get(name) {
        None => Ok(Vec::new()),
        Some(x) => kennungen(x, name),
    };
    Ok(datentor::Kunde {
        schluessel: kennung(feld(k, "schluessel"), "schluessel of a customer")?,
        erlaubt: liste("erlaubt")?,
        verboten: liste("verboten")?,
    })
}

/// `kundendaten_an_cloud`: `vorgabe` must be `"nie"`; a missing `freigaben` is empty.
fn freigaben_lesen(w: &Value) -> Result<Vec<datentor::Freigabe>, String> {
    let k = objekt(w, "kundendaten_an_cloud")?;
    nur(k, &["vorgabe", "freigaben"], "kundendaten_an_cloud")?;
    if feld(k, "vorgabe").as_str() != Some("nie") {
        return Err("kundendaten_an_cloud: vorgabe is not \"nie\"".to_owned());
    }
    let Some(liste) = k.get("freigaben") else {
        return Ok(Vec::new());
    };
    liste_von(liste, "freigaben")?
        .into_iter()
        .map(|f| -> Result<datentor::Freigabe, String> {
            genau(f, &["route", "kunde"], "release")?;
            Ok(datentor::Freigabe {
                route: kennung(feld(f, "route"), "route of a release")?,
                kunde: kennung(feld(f, "kunde"), "kunde of a release")?,
            })
        })
        .collect()
}

/// The block `schreiben`: `vorbelegung_mensch` and at most 1024 rules.
fn schreiben_lesen(w: &Value, v: &datentor::Vorgabe) -> Result<Schreiben, String> {
    let b = objekt(w, "schreiben")?;
    nur(b, &["vorbelegung_mensch", "regeln"], "schreiben")?;
    let vorbelegung_mensch = match b.get("vorbelegung_mensch").map(Value::as_str) {
        None | Some(Some("auto")) => Vorbelegung::Auto,
        Some(Some("keine")) => Vorbelegung::Keine,
        Some(_) => return Err("schreiben: vorbelegung_mensch is neither auto nor keine".to_owned()),
    };
    let regeln = match b.get("regeln") {
        None => Vec::new(),
        Some(r) => liste_von(r, "regeln")?
            .into_iter()
            .map(|g| regel_lesen(g, v))
            .collect::<Result<Vec<_>, _>>()?,
    };
    if regeln.len() > 1024 {
        return Err("schreiben: more than 1024 rules".to_owned());
    }
    for (i, r) in regeln.iter().enumerate() {
        if regeln[..i].iter().any(|x| x.schluessel == r.schluessel) {
            return Err(format!(
                "schreiben: the rule {:?} occurs twice",
                r.schluessel
            ));
        }
    }
    Ok(Schreiben {
        vorbelegung_mensch,
        regeln,
    })
}

/// A rule: `schluessel`, `ordner`, `klasse` and an optional `kennzeichen`.
fn regel_lesen(g: &Map<String, Value>, v: &datentor::Vorgabe) -> Result<Regel, String> {
    nur(
        g,
        &["schluessel", "ordner", "kennzeichen", "klasse"],
        "rule",
    )?;
    let ordner = match feld(g, "ordner").as_str() {
        Some(o) if ordner_form(o) => o.to_owned(),
        _ => return Err("rule: ordner breaks the form".to_owned()),
    };
    let klasse = match feld(g, "klasse").as_str() {
        Some(c) if v.rang(c).is_some() => c.to_owned(),
        _ => return Err("rule: klasse is not in klassen".to_owned()),
    };
    let kennzeichen = match g.get("kennzeichen") {
        None => None,
        Some(k) => Some(kennung(k, "kennzeichen of a rule")?),
    };
    Ok(Regel {
        schluessel: kennung(feld(g, "schluessel"), "schluessel of a rule")?,
        ordner,
        kennzeichen,
        klasse,
    })
}

/// A folder: relative, no slash at the start or at the end, no `//`, no segment `..`, no control character.
fn ordner_form(o: &str) -> bool {
    !o.is_empty()
        && !o.starts_with('/')
        && !o.ends_with('/')
        && !o.contains("//")
        && !o.split('/').any(|t| t == "..")
        && !o.chars().any(|c| c.is_ascii_control())
}

// ---------------------------------------------------------------- one entry

/// One entry of `anfragen`: `kontext` and `lage` must keep their form, `anfrage` can be anything.
fn eintrag_lesen(v: &datentor::Vorgabe, w: &Value) -> Result<(Kontext, Anfrage, Lage), String> {
    let e = objekt(w, "an entry of anfragen")?;
    genau(e, &["kontext", "anfrage", "lage"], "an entry of anfragen")?;
    let kontext = kontext_lesen(feld(e, "kontext"), v.klassen())?;
    let lage = lage_lesen(feld(e, "lage"), v.klassen(), kontext.herkunft)?;
    Ok((kontext, anfrage_lesen(feld(e, "anfrage")), lage))
}

/// The request as the writer sent it: no check of its form here, that is rule S1.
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
fn kontext_lesen(w: &Value, kl: &[String]) -> Result<Kontext, String> {
    let m = objekt(w, "kontext")?;
    genau(
        m,
        &[
            "herkunft",
            "sitzung",
            "route",
            "freigabe",
            "person",
            "entscheidend",
        ],
        "kontext",
    )?;
    let herkunft = match feld(m, "herkunft").as_str() {
        Some("modell") => Herkunft::Modell,
        Some("mensch") => Herkunft::Mensch,
        _ => return Err("kontext: herkunft is neither modell nor mensch".to_owned()),
    };
    let route = match feld(m, "route") {
        Value::Null => None,
        Value::String(r) => Some(r.clone()),
        _ => return Err("kontext: route is no text".to_owned()),
    };
    let sitzung = match (herkunft, feld(m, "sitzung")) {
        (Herkunft::Modell, s) => Some(kennung(s, "sitzung")?),
        (Herkunft::Mensch, Value::Null) => None,
        (Herkunft::Mensch, _) => return Err("kontext: a person has no sitzung".to_owned()),
    };
    if herkunft == Herkunft::Mensch && route.is_some() {
        return Err("kontext: a person has no route".to_owned());
    }
    let freigabe = freigabe_lesen(feld(m, "freigabe"), kl)?;
    let person = person_oder_null(feld(m, "person"), "person")?;
    let entscheidend = person_oder_null(feld(m, "entscheidend"), "entscheidend")?;
    if entscheidend.is_some() && freigabe.is_none() {
        return Err("kontext: entscheidend without a freigabe".to_owned());
    }
    if herkunft == Herkunft::Mensch && freigabe.is_some() && entscheidend.is_none() {
        return Err("kontext: a person with a freigabe needs entscheidend".to_owned());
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
fn freigabe_lesen(w: &Value, kl: &[String]) -> Result<Option<Freigabe>, String> {
    if w.is_null() {
        return Ok(None);
    }
    let f = objekt(w, "freigabe")?;
    genau(
        f,
        &["klasse", "kunde", "werkzeug", "zweite_person"],
        "freigabe",
    )?;
    let klasse = klasse_oder_null(feld(f, "klasse"), kl, "klasse of a freigabe")?
        .ok_or("freigabe: klasse is null")?;
    let kunde = match feld(f, "kunde") {
        Value::Null => None,
        k => Some(kennung(k, "kunde of a freigabe")?),
    };
    let werkzeug = match feld(f, "werkzeug").as_str() {
        Some("brain_schreiben") => Werkzeug::Schreiben,
        Some("brain_senken") => Werkzeug::Senken,
        _ => return Err("freigabe: werkzeug is no tool of the gate".to_owned()),
    };
    let Value::Bool(zweite_person) = feld(f, "zweite_person") else {
        return Err("freigabe: zweite_person is no flag".to_owned());
    };
    Ok(Some(Freigabe {
        klasse,
        kunde,
        werkzeug,
        zweite_person: *zweite_person,
    }))
}

/// The situation, section 3.3.
fn lage_lesen(w: &Value, kl: &[String], herkunft: Herkunft) -> Result<Lage, String> {
    let m = objekt(w, "lage")?;
    genau(
        m,
        &["ziel", "ort", "kennzeichen", "erkannt", "erbe"],
        "lage",
    )?;
    let erkannt = klassenpaar_lesen(feld(m, "erkannt"), kl, "erkannt")?;
    let erbe = match feld(m, "erbe") {
        Value::Null if herkunft == Herkunft::Mensch => Erbe::Keins,
        Value::Null => return Err("lage: a model needs erbe".to_owned()),
        Value::String(s) if s == "unklar" => Erbe::Unklar,
        e => {
            let p = klassenpaar_lesen(e, kl, "erbe")?;
            Erbe::Wert {
                klasse: p.klasse,
                kunden: p.kunden,
            }
        }
    };
    Ok(Lage {
        ziel: ziel_lesen(feld(m, "ziel"))?,
        ort: klasse_oder_null(feld(m, "ort"), kl, "ort")?,
        kennzeichen: kennungen(feld(m, "kennzeichen"), "kennzeichen")?,
        erkannt,
        erbe,
    })
}

/// `{"klasse": …, "kunden": […]}`.
fn klassenpaar_lesen(w: &Value, kl: &[String], was: &str) -> Result<Erkannt, String> {
    let m = objekt(w, was)?;
    genau(m, &["klasse", "kunden"], was)?;
    Ok(Erkannt {
        klasse: klasse_oder_null(feld(m, "klasse"), kl, was)?,
        kunden: kennungen(feld(m, "kunden"), was)?,
    })
}

/// `lage.ziel`: `{"vorhanden": false}` or the four fields of a note.
fn ziel_lesen(w: &Value) -> Result<Ziel, String> {
    let z = objekt(w, "lage.ziel")?;
    if z.len() == 1 && matches!(z.get("vorhanden"), Some(Value::Bool(false))) {
        return Ok(Ziel::Neu);
    }
    genau(z, &["vorhanden", "sha256", "klasse", "kunde"], "lage.ziel")?;
    if !matches!(feld(z, "vorhanden"), Value::Bool(true)) {
        return Err("lage.ziel: vorhanden is not true".to_owned());
    }
    match feld(z, "sha256").as_str() {
        Some(h) if ist_hex64(h) => Ok(Ziel::Vorhanden(Bestand {
            sha256: h.to_owned(),
            klasse: roh_von(feld(z, "klasse")),
            kunde: roh_von(feld(z, "kunde")),
        })),
        _ => Err("lage.ziel: sha256 is no hash".to_owned()),
    }
}
