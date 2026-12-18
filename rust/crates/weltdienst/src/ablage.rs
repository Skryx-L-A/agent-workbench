//! The layout of the store (contract section 6): which file holds which part of the world, the stamp of each file
//! and the strict check of a file that was read.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use welt::{Agent, Welt, kennung_gueltig};

use crate::fehler::{AblageCode, Ausgang, ablage};
use crate::json::{
    self, J, agent_json, agenten_aus, frage_aus, frage_json, nachrichten_aus, nachrichten_json,
    objekt, ticket_aus, ticket_json,
};

/// The version of the format of the store.
pub(crate) const FORMAT: u64 = 1;

/// The file of the world.
pub(crate) const WELT: &str = "welt.json";
/// The file of the channel.
pub(crate) const KANAL: &str = "kanal.json";
/// The history; only appended.
pub(crate) const VERLAUF: &str = "verlauf.jsonl";
/// The folders below the store folder, in this order.
pub(crate) const ORDNER: [&str; 3] = ["tickets", "fragen", "direkt"];
/// The key of the stamp in every file except the history.
pub(crate) const STAND: &str = "stand";

/// A file of the store as the service holds it: the number of the history entry that last wrote it, and its content
/// without the stamp.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Datei {
    pub(crate) stand: u64,
    pub(crate) inhalt: Value,
}

/// The files of a world by their path relative to the store folder, without stamps.
pub(crate) fn dateien(welt: &Welt) -> BTreeMap<String, Value> {
    let mut aus = BTreeMap::new();
    let agenten: Vec<Value> = welt.agenten().map(agent_json).collect();
    aus.insert(
        WELT.to_owned(),
        json!({
            "format": FORMAT,
            "kennung": welt.kennung(),
            "name": welt.name(),
            "zustand": json::welt_zustand_json(welt.zustand()),
            "mensch": welt.mensch(),
            "hauptagent": welt.hauptagent(),
            "agenten": agenten,
            "dod": welt.dod(),
            "risiko_abnahme": json::risiko_abnahme_json(welt.risiko_abnahme()),
        }),
    );
    aus.insert(
        KANAL.to_owned(),
        json!({"nachrichten": nachrichten_json(welt.kanal())}),
    );
    for t in welt.tickets() {
        aus.insert(format!("tickets/{}.json", t.kennung), ticket_json(t));
    }
    for f in welt.fragen() {
        aus.insert(format!("fragen/{}.json", f.kennung), frage_json(f));
    }
    for (a, b, nachrichten) in welt.direktchats() {
        aus.insert(
            direkt_pfad(a, b),
            json!({"teilnehmer": [a, b], "nachrichten": nachrichten_json(nachrichten)}),
        );
    }
    aus
}

/// The path of the direct chat between `a` and `b` (sorted). `+` never occurs in an identifier.
pub(crate) fn direkt_pfad(a: &str, b: &str) -> String {
    format!("direkt/{a}+{b}.json")
}

/// Refuses a set of paths of which two differ only in case: on a file system without case they would be one file.
pub(crate) fn namen_pruefen(dateien: &BTreeMap<String, Value>) -> Ausgang<()> {
    let mut gesehen = BTreeSet::new();
    for pfad in dateien.keys() {
        if !gesehen.insert(pfad.to_ascii_lowercase()) {
            return ablage(
                AblageCode::Namenskollision,
                Some(pfad.as_str()),
                "Ein anderer Pfad der Ablage unterscheidet sich nur in Gross- und Kleinschreibung",
            );
        }
    }
    Ok(())
}

/// The bytes of a file: its content with the stamp, pretty and with a final line break.
///
/// # Errors
///
/// `ablage_schreiben` if the content is not an object or cannot be written as JSON.
pub(crate) fn bytes(pfad: &str, datei: &Datei) -> Ausgang<Vec<u8>> {
    let Value::Object(inhalt) = &datei.inhalt else {
        return ablage(
            AblageCode::Schreiben,
            Some(pfad),
            "Der Inhalt ist kein Objekt",
        );
    };
    let mut o = inhalt.clone();
    o.insert(STAND.to_owned(), Value::from(datei.stand));
    match serde_json::to_vec_pretty(&Value::Object(o)) {
        Ok(mut aus) => {
            aus.push(b'\n');
            Ok(aus)
        }
        Err(e) => ablage(AblageCode::Schreiben, Some(pfad), e.to_string()),
    }
}

/// Reads the bytes of a file of the store at `pfad` and checks its form strictly.
///
/// # Errors
///
/// `ablage_kaputt` if the bytes are not JSON, the stamp is missing, a field is missing or of the wrong kind, a field
/// is unknown, or the name of the file does not match its content.
pub(crate) fn datei_lesen(pfad: &str, roh: &[u8]) -> Ausgang<Datei> {
    let kaputt = |text: String| ablage(AblageCode::Kaputt, Some(pfad), text);
    let wert: Value = match serde_json::from_slice(roh) {
        Ok(wert) => wert,
        Err(e) => return kaputt(format!("Kein gueltiges JSON: {e}")),
    };
    let Value::Object(mut o) = wert else {
        return kaputt("Die Datei ist kein Objekt".to_owned());
    };
    let Some(stand) = o.remove(STAND).as_ref().and_then(Value::as_u64) else {
        return kaputt("Der Stempel stand fehlt oder ist keine Zahl".to_owned());
    };
    let inhalt = Value::Object(o);
    match datei_pruefen(pfad, &inhalt) {
        Ok(()) => Ok(Datei { stand, inhalt }),
        Err(text) => {
            if text.starts_with("Format ") {
                ablage(AblageCode::Fassung, Some(pfad), text)
            } else {
                kaputt(text)
            }
        }
    }
}

/// Reads the content with the reader of its kind, writes it again and compares: an unknown or a missing field, and
/// a name that does not match the content, are errors.
fn datei_pruefen(pfad: &str, inhalt: &Value) -> J<()> {
    let neu = if pfad == WELT {
        welt_neu_schreiben(inhalt)?
    } else if pfad == KANAL {
        let o = objekt(inhalt, "Kanal")?;
        json!({"nachrichten": nachrichten_json(&nachrichten_aus(o, "nachrichten")?)})
    } else if let Some(name) = unter(pfad, "tickets/") {
        let t = ticket_aus(inhalt)?;
        if t.kennung != name {
            return Err(format!("Die Datei traegt das Ticket {}", t.kennung));
        }
        ticket_json(&t)
    } else if let Some(name) = unter(pfad, "fragen/") {
        let f = frage_aus(inhalt)?;
        if f.kennung != name {
            return Err(format!("Die Datei traegt die Frage {}", f.kennung));
        }
        frage_json(&f)
    } else if let Some(name) = unter(pfad, "direkt/") {
        direkt_neu_schreiben(name, inhalt)?
    } else {
        return Err("Die Datei gehoert nicht zur Ablage".to_owned());
    };
    if neu == *inhalt {
        Ok(())
    } else {
        Err("Die Datei hat Felder ausserhalb der Form".to_owned())
    }
}

/// The name of a file directly in `ordner` without `.json`, if `pfad` is one.
fn unter<'a>(pfad: &'a str, ordner: &str) -> Option<&'a str> {
    let name = pfad.strip_prefix(ordner)?.strip_suffix(".json")?;
    (!name.contains('/')).then_some(name)
}

fn welt_neu_schreiben(inhalt: &Value) -> J<Value> {
    let o = objekt(inhalt, "Welt")?;
    let format = json::zahl(o, "format")?;
    if format != FORMAT {
        return Err(format!("Format {format} ist unbekannt, erwartet {FORMAT}"));
    }
    let agenten: Vec<Agent> = agenten_aus(o, "agenten")?;
    Ok(json!({
        "format": format,
        "kennung": json::text(o, "kennung")?,
        "name": json::text(o, "name")?,
        "zustand": json::welt_zustand_json(json::welt_zustand_feld(o, "zustand")?),
        "mensch": json::text(o, "mensch")?,
        "hauptagent": json::text(o, "hauptagent")?,
        "agenten": agenten.iter().map(agent_json).collect::<Vec<_>>(),
        "dod": json::texte_feld(o, "dod")?,
        "risiko_abnahme": json::risiko_abnahme_json(json::risiko_abnahme_feld(o, "risiko_abnahme")?),
    }))
}

fn direkt_neu_schreiben(name: &str, inhalt: &Value) -> J<Value> {
    let o = objekt(inhalt, "Direktchat")?;
    let teilnehmer = json::texte_feld(o, "teilnehmer")?;
    let [a, b] = teilnehmer.as_slice() else {
        return Err("Ein Direktchat hat genau zwei Teilnehmer".to_owned());
    };
    if a >= b
        || !kennung_gueltig(a)
        || !kennung_gueltig(b)
        || direkt_pfad(a, b) != format!("direkt/{name}.json")
    {
        return Err("Name und Teilnehmer des Direktchats passen nicht".to_owned());
    }
    Ok(json!({
        "teilnehmer": [a, b],
        "nachrichten": nachrichten_json(&nachrichten_aus(o, "nachrichten")?),
    }))
}
