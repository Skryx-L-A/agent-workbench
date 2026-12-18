//! `wb vorgabe setzen harness <name> <programm> [--ordner <pfad>]…` (Windows; contract `rust/spec/paket`, part "wb vorgabe"):
//! enters one harness into `%ProgramData%\agent-workbench\admin\harness.json`.
//!
//! Order, each step ends with its code: the form of the call; the elevated token; the folder of the installation and the place;
//! an existing file is read and judged with `laufdateien::harness_datei` before anything is written (a file that fails stays as it
//! is); the new content is judged with the same reader; it is written as a new file `harness.json.neu` kept by the administrators
//! with the users as readers (`winsys::verwaltet_anlegen_mit_leser`), which then replaces `harness.json`; at the end the file is
//! read again and judged once more.

use serde_json::{Map, Value};

use super::super::{Echt, Ende, System, laufdateien, laufordner};
use crate::bewerte::{Ergebnis, Strom};

/// The name of the new file next to `harness.json` until it replaces it.
pub const NEU: &str = ".neu";

/// The line on success.
pub const GESETZT: &str =
    "wb.vorgabe_gesetzt: Die Datei ist geschrieben und hat die Form ihres Vertrags (harness).";

/// How the command ends when it does not succeed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fehler {
    /// An end of `wb` (its code, its line).
    Ende(Ende),
    /// The new content breaks the form of the contract; nothing is written (exit 65).
    Wert,
    /// The new file of an earlier call is still there; nothing is written (exit 69).
    Rest,
    /// The file written does not pass the reader when read again (exit 70).
    Nachpruefung,
}

impl Fehler {
    /// The result: one line on stderr with the exit code.
    #[must_use]
    pub fn ergebnis(self) -> Ergebnis {
        let (rc, zeile) = match self {
            Fehler::Ende(e) => return e.ergebnis(),
            Fehler::Wert => (
                65,
                "wb.vorgabe_wert: Der neue Inhalt verletzt die Form des Vertrags; nichts ist geschrieben (harness).",
            ),
            Fehler::Rest => (
                69,
                "wb.vorgabe_rest: Eine neue Datei eines frueheren Aufrufs liegt noch im Ordner; nichts ist geschrieben (harness).",
            ),
            Fehler::Nachpruefung => (
                70,
                "wb.vorgabe_nachpruefung: Die geschriebene Datei besteht die Pruefung nicht (harness).",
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

/// What `wb vorgabe setzen harness` reads from and writes to the machine. [`Echt`] is the real form; the tests use their own.
pub trait Schreiber {
    /// Whether the process runs elevated.
    ///
    /// # Errors
    /// [`Ende::System`] when the check fails.
    fn erhoeht(&self) -> Result<bool, Ende>;
    /// The folder of the installation.
    ///
    /// # Errors
    /// The end of the lookup.
    fn installation(&self) -> Result<String, Ende>;
    /// The path of `harness.json` below `%ProgramData%` of the system.
    ///
    /// # Errors
    /// The end of the lookup.
    fn harness_pfad(&self) -> Result<String, Ende>;
    /// The bytes of `harness.json` (`None` when it is missing), opened as `wb vorgabe pruefen` opens it.
    ///
    /// # Errors
    /// [`Ende::HarnessUnsicher`] and the other ends of the opening.
    fn harness_lesen(&self, pfad: &str) -> Result<Option<Vec<u8>>, Ende>;
    /// Makes the new file `pfad` kept by the administrators with the users as readers and writes `bytes` into it.
    ///
    /// # Errors
    /// [`Fehler::Rest`] when it exists; the ends of [`neu_fehler`].
    fn neu_anlegen(&self, pfad: &str, bytes: &[u8]) -> Result<(), Fehler>;
    /// Replaces `nach` by `von` (one rename); on failure `von` is removed.
    ///
    /// # Errors
    /// [`Ende::System`].
    fn ersetzen(&self, von: &str, nach: &str) -> Result<(), Ende>;
}

/// The call after `setzen harness`: the name, the program and the folders of `--ordner`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aufruf {
    /// The name of the harness.
    pub name: String,
    /// The program of the harness.
    pub programm: String,
    /// The folders to add, in their order.
    pub ordner: Vec<String>,
}

/// Reads the call `<name> <programm> [--ordner <pfad>]…`.
///
/// # Errors
/// [`Ende::Aufruf`] for any other form.
pub fn aufruf(argumente: &[&str]) -> Result<Aufruf, Ende> {
    let [name, programm, rest @ ..] = argumente else {
        return Err(Ende::Aufruf);
    };
    if name.starts_with("--") || programm.starts_with("--") || !rest.len().is_multiple_of(2) {
        return Err(Ende::Aufruf);
    }
    let mut ordner = Vec::new();
    for paar in rest.chunks(2) {
        match paar {
            ["--ordner", o] if !o.starts_with("--") => ordner.push((*o).to_owned()),
            _ => return Err(Ende::Aufruf),
        }
    }
    Ok(Aufruf {
        name: (*name).to_owned(),
        programm: (*programm).to_owned(),
        ordner,
    })
}

/// The new content: the harnesses of `alt` (if any) with `name` set to `programm`, and the folders of `alt` followed by each new
/// folder that is not there yet (compared without regard to case).
#[must_use]
pub fn neuer_inhalt(alt: Option<&laufdateien::Harness>, a: &Aufruf) -> Vec<u8> {
    let mut harness = alt.map_or_else(Map::new, |h| h.harness.clone());
    harness.insert(a.name.clone(), Value::String(a.programm.clone()));
    let mut ordner: Vec<String> = alt.map_or_else(Vec::new, |h| h.ordner.clone());
    for o in &a.ordner {
        if !ordner.iter().any(|x| x.to_lowercase() == o.to_lowercase()) {
            ordner.push(o.clone());
        }
    }
    let wert = serde_json::json!({
        "fassung": 1,
        "harness": harness,
        "programmordner": ordner,
    });
    let mut bytes = serde_json::to_vec_pretty(&wert).unwrap_or_default();
    bytes.push(b'\n');
    bytes
}

/// The whole command for `argumente` (after `setzen harness`).
///
/// # Errors
/// [`Fehler`] of the first step that fails.
pub fn setzen(argumente: &[&str], s: &impl Schreiber) -> Result<(), Fehler> {
    let a = aufruf(argumente)?;
    if !s.erhoeht()? {
        return Err(Ende::NichtErhoeht.into());
    }
    let installation = s.installation()?;
    let pfad = s.harness_pfad()?;
    let alt = match s.harness_lesen(&pfad)? {
        Some(b) => Some(laufdateien::harness_datei(&b, &installation)?),
        None => None,
    };
    let bytes = neuer_inhalt(alt.as_ref(), &a);
    if laufdateien::harness_datei(&bytes, &installation).is_err() {
        return Err(Fehler::Wert);
    }
    let neu = format!("{pfad}{NEU}");
    s.neu_anlegen(&neu, &bytes)?;
    s.ersetzen(&neu, &pfad)?;
    match s.harness_lesen(&pfad) {
        Ok(Some(b)) if laufdateien::harness_datei(&b, &installation).is_ok() => Ok(()),
        _ => Err(Fehler::Nachpruefung),
    }
}

/// `wb vorgabe setzen <argumente>` for `harness`; every other call is `wb.aufruf` (64). `route-lokal` goes to [`route`],
/// `schluessel` to [`schluessel`], `zielrepo` to [`zielrepo`] and `repo-projekt` to [`repo_projekt`] before this function
/// (`super::ausfuehren`).
#[must_use]
pub fn ausfuehren(argumente: &[&str], s: &impl Schreiber) -> Ergebnis {
    let ["harness", rest @ ..] = argumente else {
        return Ende::Aufruf.ergebnis();
    };
    match setzen(rest, s) {
        Ok(()) => Ergebnis {
            rc: 0,
            strom: Strom::Stdout,
            zeilen: vec![GESETZT.to_owned()],
        },
        Err(f) => f.ergebnis(),
    }
}

/// The end of an error of `winsys::verwaltet_anlegen_mit_leser` for the new file: an existing one is [`Fehler::Rest`]; a missing
/// `admin\` or level is [`Ende::PaketordnerFehlt`]; a redirection, an entry of another art, another owner and an open list are
/// [`Ende::PaketordnerUnsicher`]; another volume is [`Ende::OrtFremd`]; every other error is [`Ende::System`].
#[must_use]
pub fn neu_fehler(f: winsys::Fehler) -> Fehler {
    match f {
        winsys::Fehler::Besteht => Fehler::Rest,
        winsys::Fehler::Fehlt => Ende::PaketordnerFehlt.into(),
        winsys::Fehler::Umgelenkt
        | winsys::Fehler::Art
        | winsys::Fehler::Fremd
        | winsys::Fehler::Offen => Ende::PaketordnerUnsicher.into(),
        winsys::Fehler::Volume => Ende::OrtFremd.into(),
        _ => Ende::System.into(),
    }
}

/// The real machine through `winsys` (outside Windows each call fails, fail closed; `wb vorgabe setzen` is only called there).
impl Schreiber for Echt {
    fn erhoeht(&self) -> Result<bool, Ende> {
        System::erhoeht(self)
    }

    fn installation(&self) -> Result<String, Ende> {
        System::installation(self)
    }

    fn harness_pfad(&self) -> Result<String, Ende> {
        let programmdaten = self.programmdaten()?;
        let ebene = laufordner::ebene(&programmdaten).ok_or(Ende::OrtFremd)?;
        Ok(format!("{ebene}\\{}", laufdateien::HARNESS_DATEI))
    }

    fn harness_lesen(&self, pfad: &str) -> Result<Option<Vec<u8>>, Ende> {
        match super::harness_bytes(pfad) {
            Ok(b) => Ok(Some(b)),
            Err(Ende::HarnessFehlt) => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn neu_anlegen(&self, pfad: &str, bytes: &[u8]) -> Result<(), Fehler> {
        use std::io::Write;
        let benutzer = winsys::Sid::aus_text(super::super::BENUTZER).map_err(|_| Ende::System)?;
        let mut datei = winsys::verwaltet_anlegen_mit_leser(
            std::path::Path::new(pfad),
            winsys::Art::Datei,
            &benutzer,
        )
        .map_err(neu_fehler)?;
        let geschrieben = datei.write_all(bytes).and_then(|()| datei.sync_all());
        drop(datei);
        if geschrieben.is_err() {
            let _ = std::fs::remove_file(pfad);
            return Err(Ende::System.into());
        }
        Ok(())
    }

    fn ersetzen(&self, von: &str, nach: &str) -> Result<(), Ende> {
        // one rename that replaces the target (`MoveFileExW` with `MOVEFILE_REPLACE_EXISTING`); the new file keeps its list
        std::fs::rename(von, nach).map_err(|_| {
            let _ = std::fs::remove_file(von);
            Ende::System
        })
    }
}

pub mod repo_projekt;
pub mod route;
pub mod schluessel;
pub mod zielrepo;

#[cfg(test)]
mod tests;
