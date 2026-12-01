//! Step 6a under Windows (contract windows-einschluss, "Ablauf in „Lauf starten“ unter Windows" and "Einschlussdatei
//! (`konfig`)"): reads the enclosure file of the person and checks it through all stages 1 to 13. Every fault ends the start with
//! 69 `lauf.einschluss_fehlt`; the exact reason ([`Grund`]) stays inside and never names a path or a SID.
//!
//! The place of the file is `%ProgramData%\agent-workbench\lauf\<own SID>\einschluss.json` (decision of the orchestrator,
//! 01.12.2026, F1): one folder per person, written by the installer or a tool of the admin, never by the agent, and read with
//! `winsys::verwaltet_oeffnen` with the own SID as the reader. Stages 1 to 9 are `einschluss::konfig_windows::lesen`, stages 10 to
//! 13 `einschluss::konfig_windows::dateisystem_pruefen` with the protected folders of the system.
//!
//! The order runs against the trait [`EinschlussSystem`]: under Windows `sys::windows::Echt` with the calls of `winsys`, in the
//! tests a stand-in. This module holds no call of the system and is built on every system.

use std::io::Read;

use einschluss::konfig_windows::{
    self, DateisystemFehler, Einschlussdatei, GROESSE_MAX, Geoeffnet, KonfigFehler, Ordner, Wurzeln,
};

use crate::fehler::Fehler;

/// The name of the enclosure file in the folder of the person (F1).
pub const NAME: &str = "einschluss.json";

/// The most bytes read from the file: one more than stage 1 allows, so a longer file is cut there and stage 1 refuses it.
pub const LESEN_MAX: u64 = GROESSE_MAX as u64 + 1;

/// The path of the enclosure file of the person with the SID text `sid` below the folder `programmdaten` (`%ProgramData%` as the
/// system names it): `<programmdaten>\agent-workbench\lauf\<sid>\einschluss.json`. The folder of the person comes from its one
/// place, [`crate::konfig_form::ordner_windows`], the same as for `lauf.json` and `vorgabe.json`; a `\` at the end of
/// `programmdaten` is left out first.
///
/// `None` when `sid` has not the text form of a SID or the path has not the form of a Windows path.
#[must_use]
pub fn ort(programmdaten: &str, sid: &str) -> Option<String> {
    crate::konfig_form::ordner_windows(programmdaten.trim_end_matches('\\'), sid)
        .map(|ordner| format!("{ordner}\\{NAME}"))
}

/// Why step 6a failed. Only for the inside and the tests: outside every reason is 69 `lauf.einschluss_fehlt` ([`Grund::fehler`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grund {
    /// `%ProgramData%` or the own SID could not be named, so the file has no place.
    Ort,
    /// The file is missing, or its check on the open handle refused it (owner, list, redirection, art).
    Oeffnen,
    /// The open file could not be read.
    Lesen,
    /// Stages 1 to 9.
    Konfig(KonfigFehler),
    /// A protected folder of stage 11 could not be named.
    Wurzeln,
    /// Stages 10 to 13, or a call of the system there.
    Dateisystem(DateisystemFehler),
}

impl Grund {
    /// The fault of the program: always `lauf.einschluss_fehlt`, exit 69.
    #[must_use]
    pub const fn fehler(self) -> Fehler {
        Fehler::EinschlussFehlt
    }

    /// The code of the contract (`einschluss.*`) for stages 1 to 13; `None` for every other reason.
    #[must_use]
    pub const fn code(self) -> Option<&'static str> {
        match self {
            Self::Konfig(f) => Some(f.code()),
            Self::Dateisystem(f) => f.code(),
            Self::Ort | Self::Oeffnen | Self::Lesen | Self::Wurzeln => None,
        }
    }
}

/// The calls of the system step 6a needs under Windows, besides the folders of stages 12 and 13 ([`Ordner`]).
pub trait EinschlussSystem: Ordner {
    /// The open enclosure file.
    type Einschluss: Read;

    /// Opens the enclosure file of the person at its place ([`ort`] with `%ProgramData%` and the own SID) with
    /// `winsys::verwaltet_oeffnen` and the own SID as the reader.
    ///
    /// # Errors
    /// [`Grund::Ort`] when the place cannot be named; [`Grund::Oeffnen`] for every refusal of the opening.
    fn einschluss_oeffnen(&self) -> Result<Self::Einschluss, Grund>;

    /// The protected folders of stage 11 as the system names them (`winsys::profilordner`, `windows_ordner`,
    /// `programme_ordner`).
    ///
    /// # Errors
    /// [`Grund::Wurzeln`] when one of them cannot be named.
    fn wurzeln(&self) -> Result<Wurzeln, Grund>;
}

/// The enclosure file after step 6a, with its folders held open.
#[derive(Debug)]
pub struct Einschluss<G> {
    /// The checked file.
    pub datei: Einschlussdatei,
    /// The open folders of the file, in its order.
    pub ordner: Geoeffnet<G>,
}

/// Step 6a: opens and reads the enclosure file (at most [`LESEN_MAX`] bytes), checks stages 1 to 9, names the protected folders
/// and checks stages 10 to 13. The first fault ends the step.
///
/// # Errors
/// The [`Grund`] of the first fault.
pub fn pruefen<S: EinschlussSystem>(sys: &S) -> Result<Einschluss<S::Griff>, Grund> {
    let datei = sys.einschluss_oeffnen()?;
    let mut bytes = Vec::new();
    datei
        .take(LESEN_MAX)
        .read_to_end(&mut bytes)
        .map_err(|_| Grund::Lesen)?;
    let datei = konfig_windows::lesen(&bytes).map_err(Grund::Konfig)?;
    let wurzeln = sys.wurzeln()?;
    let ordner =
        konfig_windows::dateisystem_pruefen(&datei, &wurzeln, sys).map_err(Grund::Dateisystem)?;
    Ok(Einschluss { datei, ordner })
}
