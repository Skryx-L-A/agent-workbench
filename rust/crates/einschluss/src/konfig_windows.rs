//! The enclosure file under Windows (contract `rust/spec/windows-einschluss`, "Einschlussdatei (`konfig`)"): the
//! reader of its bytes, stages 1 to 9 of "Fehlercodes der Einschlussdatei", and the stages 10 to 13.
//!
//! The reader is pure: bytes in, the checked form or exactly one code out, the code of the first violated stage in the
//! order of the contract. It does not touch the file system and is built and tested on every host, as the cases of the
//! contract are. Stages 10 and 11 are pure as well, with the protected folders of the system as input, each in two forms ([`Schutzordner`]).
//! Stages 12 and 13 need the file system: [`dateisystem_pruefen`] runs them against the trait [`Ordner`], whose Windows
//! form lives in the crate `lauf` and calls `winsys`; this crate makes no call of the system.

use std::fmt;

use einstellungen::json::{self, Wert, feld};

use winpfad::{ist_windows_pfad, pfad_gleich};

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

// ---- Stages 10 to 13: the folders against each other, the protected folders and the file system ------------------------

/// The violation of one of the stages 10 to 13, or a call of the system that failed. Every one of them ends step 6a of "Lauf
/// starten" with 69 `lauf.einschluss_fehlt`; the reason stays inside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateisystemFehler {
    /// Stage 10: a program folder is equal to a project root, lies above it or below it.
    Ueberlappt,
    /// Stage 11: a path is equal to the profile folder of the person, the Windows folder or `Program Files`, or lies above
    /// one of them, in the form the system names or in the final path of the folder.
    Geschuetzt,
    /// Stage 12: a path is no folder that exists.
    Fehlt,
    /// Stage 13: the canonical path of a folder differs from its path (junction, link, short 8.3 name).
    Umgelenkt,
    /// A call of the system failed in stage 12 or 13 for another reason. The contract has no code for it; fail closed.
    System,
}

impl DateisystemFehler {
    /// The code of the contract, such as `einschluss.pfad_ueberlappt`; `None` for [`DateisystemFehler::System`].
    #[must_use]
    pub const fn code(self) -> Option<&'static str> {
        match self {
            Self::Ueberlappt => Some("einschluss.pfad_ueberlappt"),
            Self::Geschuetzt => Some("einschluss.pfad_geschuetzt"),
            Self::Fehlt => Some("einschluss.pfad_fehlt"),
            Self::Umgelenkt => Some("einschluss.pfad_umgelenkt"),
            Self::System => None,
        }
    }

    /// The number of the stage in the table of the contract, 10 to 13; `None` for [`DateisystemFehler::System`].
    #[must_use]
    pub const fn stufe(self) -> Option<u8> {
        match self {
            Self::Ueberlappt => Some(10),
            Self::Geschuetzt => Some(11),
            Self::Fehlt => Some(12),
            Self::Umgelenkt => Some(13),
            Self::System => None,
        }
    }
}

impl fmt::Display for DateisystemFehler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(
            self.code()
                .unwrap_or("einschluss: call of the system failed"),
        )
    }
}

impl std::error::Error for DateisystemFehler {}

/// The protected folders of stage 11, as the system names them (under Windows `SHGetKnownFolderPath` by `winsys`, never from
/// the environment or a file). A path equal to one of them or above one of them is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wurzeln {
    /// The profile folder of the person (`FOLDERID_Profile`).
    pub profilordner: String,
    /// The Windows folder (`FOLDERID_Windows`).
    pub windows_ordner: String,
    /// The folder `Program Files` (`FOLDERID_ProgramFiles`).
    pub programme_ordner: String,
}

impl Wurzeln {
    /// The three folders in the order of the fields.
    #[must_use]
    pub fn alle(&self) -> [&str; 3] {
        [
            &self.profilordner,
            &self.windows_ordner,
            &self.programme_ordner,
        ]
    }
}

/// The protected folders of stage 11 in two forms each: the path the system names, and the final path of the open folder
/// (under Windows `winsys::kanonisch` without the prefix `\\?\`). A path equal to either form or above it is refused, so a
/// redirected profile is protected at its real place as well; the second form only refuses more (decision of the
/// orchestrator, 01.12.2026).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schutzordner {
    /// The paths as the system names them.
    pub namen: Wurzeln,
    /// The final paths of the same folders from their open handles.
    pub endpfade: Wurzeln,
}

/// Why a folder of stage 12 or 13 failed (the answer of an [`Ordner`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrdnerFehler {
    /// The entry is missing or is no folder (stage 12).
    Fehlt,
    /// The canonical path of the handle differs from the path (stage 13).
    Umgelenkt,
    /// Any other error of the system.
    System,
}

/// The calls of the file system for stages 12 and 13. Under Windows `winsys::ordner_oeffnen` and `winsys::nicht_umgelenkt` at
/// the handle; in the tests a stand-in.
pub trait Ordner {
    /// The open folder. It is held until the caller drops it, so the folder cannot be renamed or deleted meanwhile.
    type Griff;

    /// Stage 12: opens the folder `pfad`, following links, so that the canonical path of the handle shows them.
    ///
    /// # Errors
    /// [`OrdnerFehler::Fehlt`] for a missing entry or one that is no folder; [`OrdnerFehler::Umgelenkt`] when the open itself
    /// sees a redirection (a junction a standard account may not follow), which counts for stage 13; [`OrdnerFehler::System`]
    /// otherwise.
    fn oeffnen(&self, pfad: &str) -> Result<Self::Griff, OrdnerFehler>;

    /// Stage 13: whether the canonical path of `griff` is `pfad` without a redirection.
    ///
    /// # Errors
    /// [`OrdnerFehler::Umgelenkt`]; [`OrdnerFehler::System`] when the canonical path cannot be read.
    fn nicht_umgelenkt(&self, pfad: &str, griff: &Self::Griff) -> Result<(), OrdnerFehler>;
}

/// The folders of an enclosure file after stages 10 to 13, held open in the order of the file: first the project roots, then
/// the program folders.
#[derive(Debug)]
pub struct Geoeffnet<G> {
    /// The handles of `projektwurzeln`.
    pub projektwurzeln: Vec<G>,
    /// The handles of `programmordner`.
    pub programmordner: Vec<G>,
}

/// Stages 10 and 11, pure: the paths of `datei` against each other and against both forms of the protected folders
/// `schutz`. Each refusal compares with `winpfad::pfad_gleich`, which counts more pairs as equal than the system does and so
/// refuses more; it never decides an acceptance (decision of the orchestrator, 01.12.2026).
///
/// # Errors
/// [`DateisystemFehler::Ueberlappt`] (stage 10) before [`DateisystemFehler::Geschuetzt`] (stage 11).
pub fn wurzeln_pruefen(
    datei: &Einschlussdatei,
    schutz: &Schutzordner,
) -> Result<(), DateisystemFehler> {
    let ueberlappt = datei.programmordner.iter().any(|p| {
        datei
            .projektwurzeln
            .iter()
            .any(|w| gleich(p, w) || liegt_unter(p, w) || liegt_unter(w, p))
    });
    if ueberlappt {
        return Err(DateisystemFehler::Ueberlappt);
    }
    let namen = schutz.namen.alle();
    let endpfade = schutz.endpfade.alle();
    let schuetzt = datei
        .projektwurzeln
        .iter()
        .chain(&datei.programmordner)
        .any(|p| {
            namen
                .iter()
                .chain(&endpfade)
                .any(|g| gleich(p, g) || liegt_unter(g, p))
        });
    if schuetzt {
        return Err(DateisystemFehler::Geschuetzt);
    }
    Ok(())
}

/// Whether two paths are equal by `winpfad::pfad_gleich`, a `\` at the end of either left out first (a protected folder of the
/// system may carry one; a path of the file never does).
fn gleich(a: &str, b: &str) -> bool {
    pfad_gleich(a.trim_end_matches('\\'), b.trim_end_matches('\\'))
}

/// Whether `pfad` lies below `oben`: the first characters of `pfad` in the length of `oben` (a `\` at the end of either is
/// left out first) are equal by `winpfad::pfad_gleich`, and the next character is `\`. A sibling such as `Projekte2` next to
/// `Projekte` does not lie below it.
#[must_use]
pub fn liegt_unter(pfad: &str, oben: &str) -> bool {
    let pfad = pfad.trim_end_matches('\\');
    let oben = oben.trim_end_matches('\\');
    let n = oben.chars().count();
    let mut zeichen = pfad.char_indices().skip(n);
    match zeichen.next() {
        Some((i, '\\')) => pfad_gleich(&pfad[..i], oben),
        _ => false,
    }
}

/// The stages 10 to 13 of the contract in their order: the folders overlap (10), a folder is protected (11), a folder is
/// missing (12), a path is redirected (13). Stages 10 and 11 are pure ([`wurzeln_pruefen`]). Stage 12 opens every folder of
/// the file by `ordner` before stage 13 checks any handle, so the code is that of the first violated stage over all paths.
/// An open that sees a redirection already ([`OrdnerFehler::Umgelenkt`]) is stage 13 and is reported once every folder is
/// open. The handles stay open in the answer.
///
/// # Errors
/// The [`DateisystemFehler`] of the first violated stage; [`DateisystemFehler::System`] for another failure of `ordner`.
pub fn dateisystem_pruefen<O: Ordner>(
    datei: &Einschlussdatei,
    schutz: &Schutzordner,
    ordner: &O,
) -> Result<Geoeffnet<O::Griff>, DateisystemFehler> {
    wurzeln_pruefen(datei, schutz)?;
    // a redirection the open sees already (a junction a standard account may not follow) is one of stage 13: it waits until
    // every folder is open, so a missing folder (stage 12) still comes first
    let mut umgelenkt = false;
    let mut oeffnen = |liste: &[String]| -> Result<Vec<O::Griff>, DateisystemFehler> {
        let mut griffe = Vec::with_capacity(liste.len());
        for p in liste {
            match ordner.oeffnen(p) {
                Ok(g) => griffe.push(g),
                Err(OrdnerFehler::Umgelenkt) => umgelenkt = true,
                Err(OrdnerFehler::Fehlt) => return Err(DateisystemFehler::Fehlt),
                Err(OrdnerFehler::System) => return Err(DateisystemFehler::System),
            }
        }
        Ok(griffe)
    };
    let projektwurzeln = oeffnen(&datei.projektwurzeln)?;
    let programmordner = oeffnen(&datei.programmordner)?;
    if umgelenkt {
        return Err(DateisystemFehler::Umgelenkt);
    }
    let geoeffnet = Geoeffnet {
        projektwurzeln,
        programmordner,
    };
    let paare = datei
        .projektwurzeln
        .iter()
        .zip(&geoeffnet.projektwurzeln)
        .chain(datei.programmordner.iter().zip(&geoeffnet.programmordner));
    for (pfad, griff) in paare {
        ordner.nicht_umgelenkt(pfad, griff).map_err(|f| match f {
            OrdnerFehler::Umgelenkt => DateisystemFehler::Umgelenkt,
            OrdnerFehler::Fehlt | OrdnerFehler::System => DateisystemFehler::System,
        })?;
    }
    Ok(geoeffnet)
}
