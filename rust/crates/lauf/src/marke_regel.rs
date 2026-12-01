//! The rules of the folder mark without a file (contract 1, E6, "Ordnermarke"): the form of `ordnermarken.json`, the
//! relation of two folders and the decision of step 5b. On every system, so that the Unix form ([`crate::marke`]) and the
//! Windows form ([`crate::marke_win`]) share one decision and both spellings are tested on every machine.
//!
//! The two spellings differ only in three places ([`Schreibung`]): the form of a folder, the separator of the segments and
//! the equality of two segments. Under Windows a folder is a path of `winpfad::ist_windows_pfad`, the separator is `\`,
//! and two segments are equal by `winpfad::pfad_gleich`, without regard to case (decision of the orchestrator, 01.12.2026,
//! F2). That comparison leans to "equal", so a wrong guess makes a folder related or the same that is not, and the mark
//! refuses more, never less.

use einstellungen::json::{Wert, lesen, text_schreiben};

use crate::fehler::Fehler;

/// The file of the marks.
pub const MARKEN_DATEI: &str = "ordnermarken.json";
/// The file of the lock.
pub const SPERR_DATEI: &str = "ordnermarken.lock";
/// How long a start waits for the lock before it gives up (fail closed).
pub const SPERR_FRIST: std::time::Duration = std::time::Duration::from_secs(5);
/// The largest file of marks.
pub const MARKEN_MAX: u64 = 1024 * 1024;
/// The most marks.
pub const ANZAHL_MAX: usize = 4096;
/// How often a key is drawn before the start gives up (a clash of 128 random bits does not happen; a broken source of
/// randomness does).
pub const ZUEGE_MAX: usize = 16;

/// The spelling of the folders of a file of marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Schreibung {
    /// Linux and macOS: [`crate::ordner_form`], segments at `/`, compared byte for byte.
    Unix,
    /// Windows: `winpfad::ist_windows_pfad`, segments at `\`, compared without regard to case (`winpfad::pfad_gleich`).
    Windows,
}

impl Schreibung {
    /// The text is a folder of this spelling.
    #[must_use]
    pub fn form(self, ordner: &str) -> bool {
        match self {
            Schreibung::Unix => crate::ordner_form(ordner),
            Schreibung::Windows => winpfad::ist_windows_pfad(ordner),
        }
    }

    /// The two folders are the same folder.
    #[must_use]
    pub fn gleich(self, a: &str, b: &str) -> bool {
        match self {
            Schreibung::Unix => a == b,
            Schreibung::Windows => winpfad::pfad_gleich(a, b),
        }
    }

    /// `a` is `b` or lies below it, compared whole segments.
    #[must_use]
    pub fn innerhalb(self, a: &str, b: &str) -> bool {
        match self {
            Schreibung::Unix => std::path::Path::new(a).starts_with(b),
            Schreibung::Windows => {
                let (mut a, mut b) = (a.split('\\'), b.split('\\'));
                loop {
                    match (a.next(), b.next()) {
                        (_, None) => return true,
                        (Some(x), Some(y)) if winpfad::pfad_gleich(x, y) => {}
                        _ => return false,
                    }
                }
            }
        }
    }

    /// The mark is related to the folder: the same folder, an ancestor or a descendant.
    #[must_use]
    pub fn verwandt(self, marke: &str, ordner: &str) -> bool {
        self.innerhalb(ordner, marke) || self.innerhalb(marke, ordner)
    }
}

/// One mark: the resolved folder, its key, the customer (`None` is the value "no customer") and the highest class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marke {
    /// The folder, already resolved (`realpath`; under Windows the final path of the open folder).
    pub ordner: String,
    /// The key of the mark: 32 lower-case hex characters, drawn once, kept when the class rises.
    pub kennung: String,
    /// The customer, or `None` for "no customer".
    pub kunde: Option<String>,
    /// The highest class that worked in the folder, a name of `klassen`.
    pub klasse_hoch: String,
}

/// What the start asks for: the resolved working folder, the customer of the start and the class of the route.
#[derive(Debug, Clone, Copy)]
pub struct Anfrage<'a> {
    /// `realpath(arbeitsordner)`; under Windows the final path of the open folder.
    pub ordner: &'a str,
    /// The customer of the start.
    pub kunde: Option<&'a str>,
    /// The class of the route.
    pub klasse: &'a str,
}

/// The position of `klasse` in `klassen`.
#[must_use]
pub fn rang(klassen: &[String], klasse: &str) -> Option<usize> {
    klassen.iter().position(|k| k == klasse)
}

/// Reads the text of the file in the spelling `schreibung`.
///
/// # Errors
/// `lauf.ordner_marke_kaputt` for a broken file: not the closed form, a folder without the form of the spelling, a class
/// the settings do not know, a folder twice (equal by the spelling), more than 4096 marks. Then, for a file of the right
/// form, `lauf.ordner_marke_kennung` when any mark (related or not) has no key, a key of the wrong form, or the key of
/// another entry.
pub fn lesen_marken_mit(
    bytes: &[u8],
    klassen: &[String],
    schreibung: Schreibung,
) -> Result<Vec<Marke>, Fehler> {
    let kaputt = Fehler::OrdnerMarkeKaputt;
    if u64::try_from(bytes.len()).map_err(|_| Fehler::OrdnerMarkeKaputt)? > MARKEN_MAX {
        return Err(kaputt);
    }
    let Ok(Wert::Objekt(felder)) = lesen(bytes) else {
        return Err(kaputt);
    };
    if felder.len() != 2
        || einstellungen::json::feld(&felder, "fassung") != Some(&Wert::Ganzzahl("1".to_owned()))
    {
        return Err(kaputt);
    }
    let Some(Wert::Liste(liste)) = einstellungen::json::feld(&felder, "marken") else {
        return Err(kaputt);
    };
    if liste.len() > ANZAHL_MAX {
        return Err(kaputt);
    }
    let mut marken: Vec<Marke> = Vec::with_capacity(liste.len());
    let mut kennung_falsch = false;
    for eintrag in liste {
        let Wert::Objekt(f) = eintrag else {
            return Err(kaputt);
        };
        if f.iter()
            .any(|(n, _)| !matches!(n.as_str(), "ordner" | "kennung" | "kunde" | "klasse_hoch"))
        {
            return Err(kaputt);
        }
        let (Some(Wert::Text(ordner)), Some(kunde_wert), Some(Wert::Text(klasse_hoch))) = (
            einstellungen::json::feld(f, "ordner"),
            einstellungen::json::feld(f, "kunde"),
            einstellungen::json::feld(f, "klasse_hoch"),
        ) else {
            return Err(kaputt);
        };
        let kunde = match kunde_wert {
            Wert::Null => None,
            Wert::Text(k) if einstellungen::ist_kennung(k) => Some(k.clone()),
            _ => return Err(kaputt),
        };
        if !schreibung.form(ordner)
            || rang(klassen, klasse_hoch).is_none()
            || marken.iter().any(|m| schreibung.gleich(&m.ordner, ordner))
        {
            return Err(kaputt);
        }
        let kennung = match einstellungen::json::feld(f, "kennung") {
            Some(Wert::Text(k)) if start::ist_marken_kennung(k) => k.clone(),
            _ => {
                kennung_falsch = true;
                String::new()
            }
        };
        marken.push(Marke {
            ordner: ordner.clone(),
            kennung,
            kunde,
            klasse_hoch: klasse_hoch.clone(),
        });
    }
    let doppelt = marken
        .iter()
        .enumerate()
        .any(|(i, m)| marken[i + 1..].iter().any(|n| n.kennung == m.kennung));
    if kennung_falsch || doppelt {
        return Err(Fehler::OrdnerMarkeKennung);
    }
    Ok(marken)
}

/// Bytes as lower-case hex.
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    const ZIFFERN: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(char::from(ZIFFERN[usize::from(b >> 4)]));
        s.push(char::from(ZIFFERN[usize::from(b & 0x0f)]));
    }
    s
}

/// The text of the file.
#[must_use]
pub fn schreiben_marken(marken: &[Marke]) -> String {
    let mut s = String::from("{\"fassung\":1,\"marken\":[");
    for (i, m) in marken.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str("{\"ordner\":");
        s.push_str(&text_schreiben(&m.ordner));
        s.push_str(",\"kennung\":");
        s.push_str(&text_schreiben(&m.kennung));
        s.push_str(",\"kunde\":");
        match &m.kunde {
            Some(k) => s.push_str(&text_schreiben(k)),
            None => s.push_str("null"),
        }
        s.push_str(",\"klasse_hoch\":");
        s.push_str(&text_schreiben(&m.klasse_hoch));
        s.push('}');
    }
    s.push_str("]}\n");
    s
}

/// The decision on the marks in the spelling `schreibung`, without the file: the codes of steps 4 and 5 of "Prüfung in
/// Schritt 5b", and the new list when it changed.
///
/// # Errors
/// `lauf.ordner_anderer_kunde`, `lauf.ordner_hoeher_markiert`, or `lauf.ordner_marke_kaputt` when the class of the
/// route is unknown or the list is full; `lauf.intern` when `zufall` gives no new key. A new mark gets a key from
/// `zufall`, drawn again while another mark of the file carries it. The mark of the same folder (equal by the spelling)
/// keeps its text and its key.
pub fn entscheiden_mit(
    mut marken: Vec<Marke>,
    anfrage: Anfrage<'_>,
    klassen: &[String],
    zufall: &mut dyn FnMut() -> Option<String>,
    schreibung: Schreibung,
) -> Result<Option<Vec<Marke>>, Fehler> {
    let route = rang(klassen, anfrage.klasse).ok_or(Fehler::OrdnerMarkeKaputt)?;
    let verwandte: Vec<&Marke> = marken
        .iter()
        .filter(|m| schreibung.verwandt(&m.ordner, anfrage.ordner))
        .collect();
    if verwandte
        .iter()
        .any(|m| m.kunde.as_deref() != anfrage.kunde)
    {
        return Err(Fehler::OrdnerAndererKunde);
    }
    let hoechste = verwandte
        .iter()
        .filter_map(|m| rang(klassen, &m.klasse_hoch))
        .max();
    if hoechste.is_some_and(|h| route < h) {
        return Err(Fehler::OrdnerHoeherMarkiert);
    }
    if let Some(m) = marken
        .iter_mut()
        .find(|m| schreibung.gleich(&m.ordner, anfrage.ordner))
    {
        let alt = rang(klassen, &m.klasse_hoch).ok_or(Fehler::OrdnerMarkeKaputt)?;
        if route <= alt {
            return Ok(None);
        }
        anfrage.klasse.clone_into(&mut m.klasse_hoch);
        return Ok(Some(marken));
    }
    if marken.len() >= ANZAHL_MAX {
        return Err(Fehler::OrdnerMarkeKaputt);
    }
    let kennung = (0..ZUEGE_MAX)
        .filter_map(|_| zufall())
        .find(|k| start::ist_marken_kennung(k) && marken.iter().all(|m| &m.kennung != k))
        .ok_or(Fehler::Intern)?;
    marken.push(Marke {
        ordner: anfrage.ordner.to_owned(),
        kennung,
        kunde: anfrage.kunde.map(str::to_owned),
        klasse_hoch: anfrage.klasse.to_owned(),
    });
    Ok(Some(marken))
}
