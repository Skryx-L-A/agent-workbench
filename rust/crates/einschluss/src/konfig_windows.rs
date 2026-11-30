//! The enclosure file under Windows (contract `rust/spec/windows-einschluss`, "Einschlussdatei (`konfig`)"): the
//! reader of its bytes, stages 1 to 9 of "Fehlercodes der Einschlussdatei".
//!
//! The reader is pure: bytes in, the checked form or exactly one code out, the code of the first violated stage in the
//! order of the contract. It does not touch the file system and is built and tested on every host, as the cases of the
//! contract are. The stages 10 to 13 need the file system and the person; they are not built. [`dateisystem_pruefen`]
//! is the one place for them and refuses every file until they are.

pub mod windows_pfad;

use std::fmt;

use einstellungen::json::{self, Wert, feld};

use self::windows_pfad::{ist_windows_pfad, pfad_gleich};

/// The largest enclosure file in bytes (stage 1).
pub const GROESSE_MAX: usize = 4096;

/// The most entries of `projektwurzeln` and of `programmordner` (stage 7).
pub const LISTE_MAX: usize = 16;

/// The only version of the form.
pub const FASSUNG: u32 = 1;

/// The keys of the form, and no others (stage 3).
const SCHLUESSEL: [&str; 4] = ["fassung", "projektwurzeln", "programmordner", "shell"];

/// The one shell that the contract allows (stage 9).
const SHELL: &str = "powershell";

/// The violation of one of the stages 1 to 9, as the contract numbers them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KonfigFehler {
    /// Stage 1: more than 4096 bytes.
    ZuGross,
    /// Stage 2: no UTF-8, a byte order mark, a syntax error, a key twice, no object, text after the object.
    JsonUngueltig,
    /// Stage 3: a key outside the form, also `modellweg_port` or `sid`.
    SchluesselUnbekannt,
    /// Stage 4: a required key is missing.
    SchluesselFehlt,
    /// Stage 5: a wrong JSON type.
    TypFalsch,
    /// Stage 6: `fassung` is an integer, but not 1.
    FassungUnbekannt,
    /// Stage 7: an empty list, more than 16 entries, an entry twice.
    ListeGrenze,
    /// Stage 8: a path breaks the rule for Windows paths.
    PfadForm,
    /// Stage 9: `shell` is not `powershell`.
    ShellUnbekannt,
}

impl KonfigFehler {
    /// The code of the contract, such as `einschluss.zu_gross`.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::ZuGross => "einschluss.zu_gross",
            Self::JsonUngueltig => "einschluss.json_ungueltig",
            Self::SchluesselUnbekannt => "einschluss.schluessel_unbekannt",
            Self::SchluesselFehlt => "einschluss.schluessel_fehlt",
            Self::TypFalsch => "einschluss.typ_falsch",
            Self::FassungUnbekannt => "einschluss.fassung_unbekannt",
            Self::ListeGrenze => "einschluss.liste_grenze",
            Self::PfadForm => "einschluss.pfad_form",
            Self::ShellUnbekannt => "einschluss.shell_unbekannt",
        }
    }

    /// The number of the stage in the table of the contract, 1 to 9.
    #[must_use]
    pub const fn stufe(self) -> u8 {
        match self {
            Self::ZuGross => 1,
            Self::JsonUngueltig => 2,
            Self::SchluesselUnbekannt => 3,
            Self::SchluesselFehlt => 4,
            Self::TypFalsch => 5,
            Self::FassungUnbekannt => 6,
            Self::ListeGrenze => 7,
            Self::PfadForm => 8,
            Self::ShellUnbekannt => 9,
        }
    }
}

impl fmt::Display for KonfigFehler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl std::error::Error for KonfigFehler {}

/// The shell of the harness inside the enclosure (A117). Git Bash is not allowed there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shell {
    /// PowerShell.
    Powershell,
}

/// The enclosure file after stages 1 to 9. The paths have the form of a Windows path and are not checked against the
/// file system (stages 10 to 13).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Einschlussdatei {
    /// The version of the form, always [`FASSUNG`].
    pub fassung: u32,
    /// The roots below which a working folder lies. 1 to 16 paths, none twice.
    pub projektwurzeln: Vec<String>,
    /// The folders that get read and execute rights for the `AppContainer` SID. 1 to 16 paths, none twice.
    pub programmordner: Vec<String>,
    /// The shell of the harness.
    pub shell: Shell,
}

/// Reads the bytes of an enclosure file: stages 1 to 9.
///
/// # Errors
/// Returns the [`KonfigFehler`] of the first stage, in the order of the contract, that the bytes violate.
pub fn lesen(bytes: &[u8]) -> Result<Einschlussdatei, KonfigFehler> {
    if bytes.len() > GROESSE_MAX {
        return Err(KonfigFehler::ZuGross);
    }
    let Ok(Wert::Objekt(felder)) = json::lesen(bytes) else {
        return Err(KonfigFehler::JsonUngueltig);
    };
    if felder
        .iter()
        .any(|(name, _)| !SCHLUESSEL.contains(&name.as_str()))
    {
        return Err(KonfigFehler::SchluesselUnbekannt);
    }
    let [Some(fassung), Some(wurzeln), Some(programme), Some(shell)] =
        SCHLUESSEL.map(|name| feld(&felder, name))
    else {
        return Err(KonfigFehler::SchluesselFehlt);
    };
    let (Wert::Ganzzahl(fassung), Some(wurzeln), Some(programme), Wert::Text(shell)) =
        (fassung, pfade(wurzeln), pfade(programme), shell)
    else {
        return Err(KonfigFehler::TypFalsch);
    };
    if fassung != "1" {
        return Err(KonfigFehler::FassungUnbekannt);
    }
    if !liste_gut(&wurzeln) || !liste_gut(&programme) {
        return Err(KonfigFehler::ListeGrenze);
    }
    if !wurzeln
        .iter()
        .chain(&programme)
        .all(|p| ist_windows_pfad(p))
    {
        return Err(KonfigFehler::PfadForm);
    }
    if shell != SHELL {
        return Err(KonfigFehler::ShellUnbekannt);
    }
    Ok(Einschlussdatei {
        fassung: FASSUNG,
        projektwurzeln: wurzeln.into_iter().map(str::to_owned).collect(),
        programmordner: programme.into_iter().map(str::to_owned).collect(),
        shell: Shell::Powershell,
    })
}

/// The texts of a JSON list; `None` when the value is no list or one entry is no text.
fn pfade(wert: &Wert) -> Option<Vec<&str>> {
    let Wert::Liste(eintraege) = wert else {
        return None;
    };
    eintraege
        .iter()
        .map(|e| match e {
            Wert::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// One to [`LISTE_MAX`] entries, none twice (equal without regard to case, as every comparison of paths).
fn liste_gut(liste: &[&str]) -> bool {
    (1..=LISTE_MAX).contains(&liste.len())
        && liste
            .iter()
            .enumerate()
            .all(|(i, a)| liste[i + 1..].iter().all(|b| !pfad_gleich(a, b)))
}

/// The stages 10 to 13 are not built: the answer of [`dateisystem_pruefen`], for every file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateisystemOffen;

impl fmt::Display for DateisystemOffen {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("stages 10 to 13 of the enclosure file are not built")
    }
}

impl std::error::Error for DateisystemOffen {}

/// The stages 10 to 13 of the contract: the folders overlap (10), a folder is protected (11), a folder is missing (12), a
/// path is redirected (13). They need the file system and the person. This function refuses every file until they are
/// built: a caller that wants a checked enclosure file never gets one from here, so an unbuilt check cannot pass. It
/// takes the file of [`lesen`] so that the place of the call stays the one it will keep.
///
/// kommt mit winsys (L3)
///
/// # Errors
/// Always [`DateisystemOffen`].
pub fn dateisystem_pruefen(_datei: &Einschlussdatei) -> Result<(), DateisystemOffen> {
    Err(DateisystemOffen)
}
