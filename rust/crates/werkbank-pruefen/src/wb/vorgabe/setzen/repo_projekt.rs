//! `wb vorgabe setzen repo-projekt <konto> <url> <projekt>` (Linux; contract `rust/spec/paket`, part "wb vorgabe"): maps one remote
//! to a project in `push_tor.repo_projekte` of the options file of the export gate of a person, the file the hook `pre-push` reads.
//! Without a session the hook takes the project of a push from this map (`exporttor::hook`, the mapping of the remote); without a
//! project stage 4 refuses every push while target repositories are listed (`et.projekt_unbekannt`).
//!
//! Order, each step ends with its code and leaves the file byte for byte as it was: the form of the call; the URL by the rule of the
//! gate (`exporttor::zielrepo::normalform`) and the project by the rule of the gate (`exporttor::optionen::schluessel_gueltig`),
//! both before anything is read; then the shared way of [`super::zielrepo::schreiben`] (elevation, uid, `hook.json`, the old file,
//! one replacement, the counter check on the way of the hook). The key is the normal form of the URL. A key that equals it without
//! ASCII case keeps its spelling: with the same project nothing is written, with another project only its value is replaced. A URL
//! that is no target repository is mapped all the same; one more line says so.

use exporttor::optionen::{Optionen, schluessel_gueltig};
use exporttor::programm::DATEI_GRENZE;
use exporttor::zielrepo::{eintrag_gueltig, normalform};
use serde_json::Value;

use super::zielrepo::{
    Datei, Fehler, GESETZT, NEU_GESCHRIEBEN, Neu, STELLEN_MAX, Schreiber, angehaengt, eindeutig,
    erlaubtes_ziel, fertig, schreiben,
};
use crate::bewerte::{Ergebnis, Strom};
use crate::wb::Ende;

/// The line when the remote is mapped to the project already.
pub const SCHON: &str = "wb.vorgabe_schon_eingetragen: Das Remote steht schon mit diesem Projekt in der Datei; nichts ist geschrieben (optionen).";

/// The line when the remote is no target repository of the file.
pub const ZIEL_FEHLT: &str = "wb.vorgabe_ziel_fehlt: Das Remote steht nicht in push_tor.zielrepos; die Zuordnung wirkt erst mit diesem Zielrepo (optionen).";

/// The line when the remote was mapped to another project, which is replaced.
#[must_use]
pub fn ersetzt(vorher: &str) -> String {
    format!(
        "wb.vorgabe_ersetzt: Das Remote war dem Projekt {vorher} zugeordnet; dieser Wert ist ersetzt (optionen)."
    )
}

/// The call after `setzen repo-projekt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aufruf {
    /// The account or uid of the person.
    pub konto: String,
    /// The URL as given.
    pub url: String,
    /// The key: the normal form of the URL by the rule of the gate.
    pub eintrag: String,
    /// The project.
    pub projekt: String,
}

/// Reads the call `<konto> <url> <projekt>`: exactly three values, none starting with `--`; the URL must have a normal form of the
/// gate that is a valid key of `push_tor.repo_projekte`, the project must be a key of the gate.
///
/// # Errors
/// [`Ende::Aufruf`] for any other form; [`Fehler::Url`] for a URL the gate refuses; [`Fehler::Projekt`] for a project the gate
/// refuses.
pub fn aufruf(argumente: &[&str]) -> Result<Aufruf, Fehler> {
    let [konto, url, projekt] = argumente else {
        return Err(Ende::Aufruf.into());
    };
    if konto.is_empty()
        || konto.starts_with("--")
        || url.starts_with("--")
        || projekt.starts_with("--")
    {
        return Err(Ende::Aufruf.into());
    }
    let eintrag = normalform(url)
        .map(|n| n.als_str().to_owned())
        .filter(|e| eintrag_gueltig(e))
        .ok_or(Fehler::Url)?;
    if !schluessel_gueltig(projekt) {
        return Err(Fehler::Projekt);
    }
    Ok(Aufruf {
        konto: (*konto).to_owned(),
        url: (*url).to_owned(),
        eintrag,
        projekt: (*projekt).to_owned(),
    })
}

/// The project of `url` in `optionen` as the hook finds it without a session (`exporttor::hook`, the mapping of the remote): the
/// value of the key of `push_tor.repo_projekte` that equals the normal form of `url` without ASCII case. `None` for none and for a
/// URL without normal form.
#[must_use]
pub fn projekt_von<'a>(optionen: &'a Optionen, url: &str) -> Option<&'a str> {
    let n = normalform(url)?;
    optionen
        .repo_projekte
        .iter()
        .find(|(k, _)| n.gleich(k))
        .map(|(_, p)| p.as_str())
}

/// The key of `push_tor.repo_projekte` that equals `eintrag` without ASCII case, and its project. The reader allows no two keys
/// that are equal after ASCII lower case, so there is at most one.
fn bisher<'a>(optionen: &'a Optionen, eintrag: &str) -> Option<(&'a str, &'a str)> {
    optionen
        .repo_projekte
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(eintrag))
        .map(|(k, p)| (k.as_str(), p.as_str()))
}

/// The value tree `baum` with `projekt` as the value of `schluessel` in `push_tor.repo_projekte`, the block and the map made where
/// missing. `None` when the tree has not the form the reader of the hook accepted.
fn mit_zuordnung(baum: &Value, schluessel: &str, projekt: &str) -> Option<Value> {
    let mut soll = baum.clone();
    let tor = soll
        .as_object_mut()?
        .entry("push_tor")
        .or_insert_with(|| Value::Object(serde_json::Map::new()));
    let karte = tor
        .as_object_mut()?
        .entry("repo_projekte")
        .or_insert_with(|| Value::Object(serde_json::Map::new()));
    karte
        .as_object_mut()?
        .insert(schluessel.to_owned(), Value::String(projekt.to_owned()));
    Some(soll)
}

/// `text` with one place of `alt` replaced by `neu`: the one place that gives the tree `soll`. `None` when there is no such place,
/// more than one, or more than [`STELLEN_MAX`] places to try.
fn ersetzt_an(text: &[u8], alt: &str, neu: &str, soll: &Value) -> Option<Vec<u8>> {
    let a = alt.as_bytes();
    if a.is_empty() {
        return None;
    }
    let stellen: Vec<usize> = text
        .windows(a.len())
        .enumerate()
        .filter(|(_, w)| *w == a)
        .map(|(i, _)| i)
        .collect();
    if stellen.len() > STELLEN_MAX {
        return None;
    }
    eindeutig(
        soll,
        stellen.into_iter().map(|i| {
            let mut k = Vec::with_capacity(text.len() + neu.len());
            k.extend_from_slice(text.get(..i).unwrap_or_default());
            k.extend_from_slice(neu.as_bytes());
            k.extend_from_slice(text.get(i + a.len()..).unwrap_or_default());
            k
        }),
    )
}

/// The new content: `None` when a key equal to `eintrag` without ASCII case holds `projekt` already; otherwise the bytes of `alt`
/// with the one change, every other byte unchanged where the place is unique, else the whole value tree written anew
/// ([`Neu::byte_genau`] `false`). An equal key keeps its spelling and gets the new value in place of the old one; a new key comes
/// as the last member of `push_tor.repo_projekte`, the map or block made where missing.
///
/// # Errors
/// [`Fehler::DateiForm`] when `alt` fails the reader of the hook.
pub fn neuer_inhalt(alt: &[u8], eintrag: &str, projekt: &str) -> Result<Option<Neu>, Fehler> {
    let form = |c: Option<&'static str>| Fehler::DateiForm(Datei::Optionen, c);
    let optionen = Optionen::laden(alt).map_err(|c| form(Some(c.text())))?;
    let vorher = bisher(&optionen, eintrag);
    if vorher.is_some_and(|(_, p)| p == projekt) {
        return Ok(None);
    }
    let baum: Value = serde_json::from_slice(alt).map_err(|_| form(None))?;
    let schluessel = vorher.map_or(eintrag, |(k, _)| k);
    let soll = mit_zuordnung(&baum, schluessel, projekt).ok_or_else(|| form(None))?;
    let text =
        |s: &str| serde_json::to_string(&Value::String(s.to_owned())).map_err(|_| form(None));
    let wert = text(projekt)?;
    let bytes = if let Some((_, p)) = vorher {
        ersetzt_an(alt, &text(p)?, &wert, &soll)
    } else {
        let paar = format!("{}: {wert}", text(eintrag)?);
        let tor = baum.get("push_tor");
        let einschub = match tor.and_then(|t| t.get("repo_projekte")) {
            Some(_) => paar,
            None if tor.is_some() => format!("\"repo_projekte\": {{{paar}}}"),
            None => format!("\"push_tor\": {{\"repo_projekte\": {{{paar}}}}}"),
        };
        angehaengt(alt, b'{', b'}', &einschub, &soll)
    };
    fertig(bytes, &soll).map(Some)
}

/// The check of a content `bytes` for the call: at most [`DATEI_GRENZE`] bytes, the reader of the hook (`Optionen::laden`), and
/// `projekt` the project of `url` as the hook finds it without a session ([`projekt_von`]).
///
/// # Errors
/// The code of the gate where it has one.
pub fn pruefen(bytes: &[u8], url: &str, projekt: &str) -> Result<(), Option<&'static str>> {
    if bytes.len() > DATEI_GRENZE {
        return Err(None);
    }
    let optionen = Optionen::laden(bytes).map_err(|c| Some(c.text()))?;
    if projekt_von(&optionen, url) != Some(projekt) {
        return Err(None);
    }
    Ok(())
}

/// What the command did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gesetzt {
    /// `None` when the remote was mapped to the project already, else `Some(_)` with `true` when the file kept every other byte.
    pub geschrieben: Option<bool>,
    /// The project the remote was mapped to before, when it was another one.
    pub vorher: Option<String>,
    /// `true` when the remote is no target repository of the file (stage 8).
    pub ziel_fehlt: bool,
}

/// The whole command for `argumente` (after `setzen repo-projekt`).
///
/// # Errors
/// [`Fehler`] of the first step that fails.
pub fn setzen(argumente: &[&str], s: &impl Schreiber) -> Result<Gesetzt, Fehler> {
    let a = aufruf(argumente)?;
    let stand = schreiben(
        &a.konto,
        s,
        |alt| neuer_inhalt(alt, &a.eintrag, &a.projekt),
        |b| pruefen(b, &a.url, &a.projekt),
    )?;
    // the old bytes passed the reader inside `schreiben`; the target repositories are the same before and after
    let optionen = Optionen::laden(&stand.alt)
        .map_err(|c| Fehler::DateiForm(Datei::Optionen, Some(c.text())))?;
    let vorher = bisher(&optionen, &a.eintrag)
        .map(|(_, p)| p.to_owned())
        .filter(|p| *p != a.projekt);
    Ok(Gesetzt {
        geschrieben: stand.geschrieben,
        vorher,
        ziel_fehlt: !erlaubtes_ziel(&optionen, &a.url),
    })
}

/// `wb vorgabe setzen repo-projekt <argumente>`.
#[must_use]
pub fn ausfuehren(argumente: &[&str], s: &impl Schreiber) -> Ergebnis {
    match setzen(argumente, s) {
        Ok(g) => {
            let mut zeilen = Vec::new();
            match g.geschrieben {
                None => zeilen.push(SCHON.to_owned()),
                Some(byte_genau) => {
                    zeilen.push(GESETZT.to_owned());
                    if let Some(p) = &g.vorher {
                        zeilen.push(ersetzt(p));
                    }
                    if !byte_genau {
                        zeilen.push(NEU_GESCHRIEBEN.to_owned());
                    }
                }
            }
            if g.ziel_fehlt {
                zeilen.push(ZIEL_FEHLT.to_owned());
            }
            Ergebnis {
                rc: 0,
                strom: Strom::Stdout,
                zeilen,
            }
        }
        Err(f) => f.ergebnis(),
    }
}

#[cfg(test)]
mod tests;
