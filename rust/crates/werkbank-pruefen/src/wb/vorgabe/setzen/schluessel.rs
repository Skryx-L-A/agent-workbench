//! `wb vorgabe setzen schluessel <konto> <route> <pfad>` (Windows; contract `rust/spec/paket`, part "wb vorgabe"): sets the path
//! of the key file of a local route, `schluessel.<route>`, in `%ProgramData%\agent-workbench\lauf\<SID>\lauf.json` of a person,
//! the file that "Lauf starten" reads in step 3. Step 7b passes the path to the model way as `--schluessel-datei`.
//!
//! Order, each step ends with its code and leaves `lauf.json` byte for byte as it was: the form of the call, of the route and of
//! the path (`winsys::windows_pfad`, the rule of the reader of `lauf.json`); the elevated token; the SID of the person and the
//! place; `vorgabe.json` of the person read with `winsys::verwaltet_lesen_genau` and judged with `einstellungen::lesen`, where the
//! route must be a local route; the old `lauf.json` read the same way and judged with `lauf::konfig_form::lesen_text_windows`,
//! the reader of step 3; the new content made from the old bytes so that only the entry of the route changes ([`neuer_inhalt`])
//! and judged with the same reader; one replacement with `winsys::verwaltet_ersetzen`; at the end the file is opened on the way
//! of step 3 and judged once more.
//!
//! The command never opens the key file: it neither reads nor names its content, and it checks only the form of its path. Owner,
//! list and content of the key file are checked by the model way when it starts (contract `modellweg`, 17a.7, addendum E2).

use std::path::PathBuf;

use einstellungen::Routenart;
use einstellungen::json::{self, Wert};
use lauf::konfig_form::{self, Konfig};

use super::route::{self, Neu, Schreiber, eindeutig, eingesetzt, stellen, wert_ersetzt};
use crate::bewerte::{Ergebnis, Strom};
use crate::wb::Ende;
use crate::wb::vorgabe::VORGABE_MAX;

// `Schreiber::genau_lesen` and `Schreiber::wie_lauf_lesen` read at most `VORGABE_MAX` bytes; step 3 reads `lauf.json` up to
// `KONFIG_MAX`. Both bounds must stay the same.
const _: () = assert!(VORGABE_MAX == konfig_form::KONFIG_MAX);

/// The key of the object in `lauf.json` that holds the key files.
pub const FELD: &str = "schluessel";

/// The line on success.
pub const GESETZT: &str = "wb.vorgabe_gesetzt: Die Datei ist geschrieben und hat die Form ihres Vertrags; die Schluesseldatei ist nicht gelesen (lauf).";

/// The second line on success when the file was written anew from its content ([`Neu::byte_genau`] is `false`).
pub const NEU_GESCHRIEBEN: &str = "wb.vorgabe_neu_geschrieben: Die Datei ist aus ihrem Inhalt neu geschrieben; die anderen Felder sind inhaltlich gleich, nicht byte-gleich (lauf).";

/// How the command ends when it does not succeed. In every case `lauf.json` stays as it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fehler {
    /// An end of `wb` (its code, its line).
    Ende(Ende),
    /// `vorgabe.json` of the person cannot be read or breaks contract 2: the end of `wb vorgabe setzen route-lokal` for that
    /// file, with its lines.
    Vorgabe(route::Fehler),
    /// The route has no form of a key, or it is no local route in `vorgabe.json` of the person (exit 65).
    Route,
    /// The path has no form of a Windows path of the contract (exit 65).
    Pfad,
    /// The run folder or `lauf.json` is missing (exit 69).
    DateiFehlt,
    /// `lauf.json` or a folder above it is redirected, of another art, or has another owner or list than the contract (exit 69).
    DateiUnsicher,
    /// The old `lauf.json` is larger than the bound or fails the reader of step 3 (exit 69).
    DateiForm,
    /// The new content fails the reader of step 3 or does not carry exactly the change of the call (exit 65).
    Wert,
    /// `lauf.json` changed during the call (exit 75).
    Veraendert,
    /// Another call writes `lauf.json` at the same time (exit 75).
    Belegt,
    /// The file written does not pass the reader of step 3 when read again (exit 70).
    Nachpruefung,
}

impl Fehler {
    /// The result: one line on stderr with the exit code.
    #[must_use]
    pub fn ergebnis(self) -> Ergebnis {
        let (rc, zeile) = match self {
            Fehler::Ende(e) => return e.ergebnis(),
            Fehler::Vorgabe(f) => return f.ergebnis(),
            Fehler::Route => (
                65,
                "wb.vorgabe_route_unbekannt: Die Route ist keine lokale Route in vorgabe.json der Person; nichts ist geschrieben (lauf).",
            ),
            Fehler::Pfad => (
                65,
                "wb.vorgabe_pfad: Der Pfad der Schluesseldatei hat nicht die Form eines Windows-Pfads; nichts ist gelesen (lauf).",
            ),
            Fehler::DateiFehlt => (
                69,
                "wb.vorgabe_datei_fehlt: Der Laufordner oder die Datei lauf.json der Person fehlt; nichts ist geschrieben (lauf).",
            ),
            Fehler::DateiUnsicher => (
                69,
                "wb.vorgabe_datei_unsicher: Die Datei ist umgelenkt oder hat nicht Besitzer und Liste des Vertrags; nichts ist geschrieben (lauf).",
            ),
            Fehler::DateiForm => (
                69,
                "wb.vorgabe_datei_form: Die alte Datei hat eine falsche Form; nichts ist geschrieben (lauf).",
            ),
            Fehler::Wert => (
                65,
                "wb.vorgabe_wert: Der neue Inhalt verletzt die Form des Vertrags; nichts ist geschrieben (lauf).",
            ),
            Fehler::Veraendert => (
                75,
                "wb.vorgabe_veraendert: Die Datei hat sich waehrend des Aufrufs geaendert; nichts ist geschrieben (lauf).",
            ),
            Fehler::Belegt => (
                75,
                "wb.vorgabe_belegt: Ein anderer Aufruf schreibt die Datei gerade; nichts ist geschrieben (lauf).",
            ),
            Fehler::Nachpruefung => (
                70,
                "wb.vorgabe_nachpruefung: Die geschriebene Datei besteht die Pruefung nicht (lauf).",
            ),
        };
        Ergebnis {
            rc,
            strom: Strom::Stderr,
            zeilen: vec![zeile.to_owned()],
        }
    }
}

impl From<Ende> for Fehler {
    fn from(e: Ende) -> Self {
        Fehler::Ende(e)
    }
}

/// The end of an error of the machine on `lauf.json` ([`Schreiber`] gives the ends of `vorgabe.json`): each one by its kind. An end
/// that only the command for `vorgabe.json` gives is [`Ende::System`] here (fail closed); there is no catch-all, so a new end of
/// [`route::Fehler`] breaks the build until it is placed.
#[must_use]
pub fn lauf_fehler(f: route::Fehler) -> Fehler {
    match f {
        route::Fehler::Ende(e) => Fehler::Ende(e),
        route::Fehler::DateiFehlt => Fehler::DateiFehlt,
        route::Fehler::DateiUnsicher => Fehler::DateiUnsicher,
        route::Fehler::DateiForm(_) => Fehler::DateiForm,
        route::Fehler::Veraendert => Fehler::Veraendert,
        route::Fehler::Belegt => Fehler::Belegt,
        route::Fehler::RouteArt | route::Fehler::Wert(_) | route::Fehler::Nachpruefung => {
            Fehler::Ende(Ende::System)
        }
    }
}

/// The call after `setzen schluessel`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aufruf {
    /// The account or SID of the person.
    pub konto: String,
    /// The key of the route (a key of contract 2, `einstellungen::ist_kennung`).
    pub route: String,
    /// The path of the key file (`winsys::windows_pfad`).
    pub pfad: String,
}

/// Reads the call `<konto> <route> <pfad>`: exactly three values, none starting with `--`; then the form of the route and of the
/// path. Nothing here touches the machine.
///
/// # Errors
/// [`Ende::Aufruf`] for any other number or an option; [`Fehler::Route`] for a route without the form of a key; [`Fehler::Pfad`]
/// for a path without the form of a Windows path.
pub fn aufruf(argumente: &[&str]) -> Result<Aufruf, Fehler> {
    let [konto, route, pfad] = argumente else {
        return Err(Ende::Aufruf.into());
    };
    if [konto, route, pfad].iter().any(|a| a.starts_with("--")) {
        return Err(Ende::Aufruf.into());
    }
    if !einstellungen::ist_kennung(route) {
        return Err(Fehler::Route);
    }
    if !winsys::windows_pfad(pfad) {
        return Err(Fehler::Pfad);
    }
    Ok(Aufruf {
        konto: (*konto).to_owned(),
        route: (*route).to_owned(),
        pfad: (*pfad).to_owned(),
    })
}

/// The path of `lauf.json` next to the path `vorgabe` of `vorgabe.json` in the run folder of the person; `None` when `vorgabe` does
/// not end on `\vorgabe.json`.
#[must_use]
pub fn lauf_pfad(vorgabe: &str) -> Option<String> {
    let ordner = vorgabe.strip_suffix(route::DATEI)?;
    ordner
        .ends_with('\\')
        .then(|| format!("{ordner}{}", konfig_form::KONFIG_NAME))
}

/// The fields of the object [`FELD`] in the value tree of `lauf.json`.
fn schluessel_felder(wert: &mut Wert) -> Option<&mut Vec<(String, Wert)>> {
    let Wert::Objekt(felder) = wert else {
        return None;
    };
    match felder.iter_mut().find(|(n, _)| n == FELD) {
        Some((_, Wert::Objekt(f))) => Some(f),
        _ => None,
    }
}

/// `text` with the entry text `eintrag` as the last entry of an object: before each `}`, after the whitespace before it, with `, `
/// unless the object is empty; the one place that gives the tree `soll`.
fn eingetragen(text: &[u8], eintrag: &str, soll: &Wert) -> Option<Vec<u8>> {
    let leer = |z: &u8| matches!(z, b' ' | b'\t' | b'\n' | b'\r');
    eindeutig(
        soll,
        stellen(text, b"}").map(|i| {
            let davor = text.get(..i).unwrap_or_default();
            let j = i - davor.iter().rev().take_while(|z| leer(z)).count();
            let einschub = if j > 0 && text.get(j - 1) == Some(&b'{') {
                eintrag.to_owned()
            } else {
                format!(", {eintrag}")
            };
            eingesetzt(text, j, j, einschub.as_bytes())
        }),
    )
}

/// The new bytes on the bytes of `alt` (tree `baum`): the value of the entry `route` replaced, or the entry put last into the
/// object [`FELD`]; each at the one place that gives the wanted tree. `None` when there is no such place.
fn gespleisst(alt: &[u8], baum: &Wert, route: &str, pfad: &str) -> Option<Vec<u8>> {
    let mut soll = baum.clone();
    let felder = schluessel_felder(&mut soll)?;
    if let Some(i) = felder.iter().position(|(n, _)| n == route) {
        let Some((_, Wert::Text(alter))) = felder.get_mut(i) else {
            return None;
        };
        if alter.as_str() == pfad {
            return Some(alt.to_vec());
        }
        let alter = std::mem::replace(alter, pfad.to_owned());
        return wert_ersetzt(alt, &alter, pfad, &soll);
    }
    felder.push((route.to_owned(), Wert::Text(pfad.to_owned())));
    let eintrag = format!(
        "{}: {}",
        json::text_schreiben(route),
        json::text_schreiben(pfad)
    );
    eingetragen(alt, &eintrag, &soll)
}

/// The whole file written anew in the form of `wb laufordner anlegen` (`serde_json::to_vec_pretty` and a line end,
/// `laufdateien::lauf_json`), with the entry `route` set to `pfad`.
fn neu_geschrieben(alt: &[u8], route: &str, pfad: &str) -> Option<Vec<u8>> {
    let Ok(serde_json::Value::Object(mut felder)) = crate::ohne_doppel::lesen(alt) else {
        return None;
    };
    felder
        .get_mut(FELD)?
        .as_object_mut()?
        .insert(route.to_owned(), serde_json::Value::from(pfad));
    let mut bytes = serde_json::to_vec_pretty(&serde_json::Value::Object(felder)).ok()?;
    bytes.push(b'\n');
    Some(bytes)
}

/// The new content: the bytes of `alt` with `schluessel.<route>` set to `pfad`, every other byte unchanged where the place is
/// unique; otherwise the whole file written anew ([`Neu::byte_genau`] `false`).
///
/// # Errors
/// [`Fehler::DateiForm`] when `alt` is no JSON object with the object [`FELD`].
pub fn neuer_inhalt(alt: &[u8], route: &str, pfad: &str) -> Result<Neu, Fehler> {
    let baum = json::lesen(alt).map_err(|_| Fehler::DateiForm)?;
    if let Some(bytes) = gespleisst(alt, &baum, route, pfad) {
        return Ok(Neu {
            bytes,
            byte_genau: true,
        });
    }
    neu_geschrieben(alt, route, pfad)
        .map(|bytes| Neu {
            bytes,
            byte_genau: false,
        })
        .ok_or(Fehler::DateiForm)
}

/// The check of a content `bytes` for the call: at most [`konfig_form::KONFIG_MAX`] bytes, read by
/// `lauf::konfig_form::lesen_text_windows` (the reader of step 3), and equal to the configuration `alt` with only
/// `schluessel.<route>` set to `pfad`.
#[must_use]
pub fn pruefen(bytes: &[u8], alt: &Konfig, route: &str, pfad: &str) -> bool {
    if !u64::try_from(bytes.len()).is_ok_and(|n| n <= konfig_form::KONFIG_MAX) {
        return false;
    }
    let Some(neu) = konfig_form::lesen_text_windows(bytes) else {
        return false;
    };
    let mut soll = alt.clone();
    soll.schluessel
        .insert(route.to_owned(), PathBuf::from(pfad));
    neu == soll
}

/// The whole command for `argumente` (after `setzen schluessel`): `true` when the file kept every other byte.
///
/// # Errors
/// [`Fehler`] of the first step that fails.
pub fn setzen(argumente: &[&str], s: &impl Schreiber) -> Result<bool, Fehler> {
    let a = aufruf(argumente)?;
    if !s.ist_erhoeht()? {
        return Err(Ende::NichtErhoeht.into());
    }
    let person = s.person_sid(&a.konto)?;
    let vorgabe_pfad = s.vorgabe_pfad(&person)?;
    let datei = lauf_pfad(&vorgabe_pfad).ok_or(Ende::OrtFremd)?;
    let vorgabe = s
        .genau_lesen(&vorgabe_pfad, &person)
        .map_err(Fehler::Vorgabe)?;
    let e = einstellungen::lesen(&vorgabe)
        .map_err(|f| Fehler::Vorgabe(route::Fehler::DateiForm(Some(f.code()))))?;
    if !e
        .route(&a.route)
        .is_some_and(|r| r.art() == Routenart::Lokal)
    {
        return Err(Fehler::Route);
    }
    let alt = s.genau_lesen(&datei, &person).map_err(lauf_fehler)?;
    let konfig = konfig_form::lesen_text_windows(&alt).ok_or(Fehler::DateiForm)?;
    let neu = neuer_inhalt(&alt, &a.route, &a.pfad)?;
    if !pruefen(&neu.bytes, &konfig, &a.route, &a.pfad) {
        return Err(Fehler::Wert);
    }
    if neu.bytes != alt {
        s.genau_ersetzen(&datei, &person, &alt, &neu.bytes)
            .map_err(lauf_fehler)?;
    }
    match s.wie_lauf_lesen(&datei, &person) {
        Ok(b) if pruefen(&b, &konfig, &a.route, &a.pfad) => Ok(neu.byte_genau),
        _ => Err(Fehler::Nachpruefung),
    }
}

/// `wb vorgabe setzen schluessel <argumente>`.
#[must_use]
pub fn ausfuehren(argumente: &[&str], s: &impl Schreiber) -> Ergebnis {
    match setzen(argumente, s) {
        Ok(genau) => {
            let mut zeilen = vec![GESETZT.to_owned()];
            if !genau {
                zeilen.push(NEU_GESCHRIEBEN.to_owned());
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
