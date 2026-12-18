//! Errors of the service: a refusal of the core, or an error of the store (contract section 10.5).

use std::error::Error;
use std::fmt;

use welt::Ablehnung;

/// The code of an error of the store. The text form is the one of the contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AblageCode {
    /// A folder or a file of the store is missing.
    Fehlt,
    /// The store folder exists already when a world is created.
    Vorhanden,
    /// A path is a symbolic link, or the opened object is not the one the path names.
    Verknuepfung,
    /// A path is neither a regular file nor a folder where one is expected.
    Art,
    /// A folder or a file belongs to another user than the service account.
    Eigner,
    /// A folder is not mode 0700 or a file is not mode 0600.
    Modus,
    /// A file is larger than the limit of the store.
    ZuGross,
    /// A file is not valid JSON or does not have the form of the store.
    Kaputt,
    /// The format version of the store is unknown.
    Fassung,
    /// The files do not match the history, beyond one interrupted action.
    Abweichung,
    /// Two files of the store would differ only in case.
    Namenskollision,
    /// Another service holds the store open.
    Belegt,
    /// Reading the store failed.
    Lesen,
    /// Writing the store failed; the service takes no further action until it is opened again.
    Schreiben,
    /// The system cannot check files on the open descriptor; the store refuses (fail closed).
    OhnePruefung,
    /// The root of the service or a folder between it and the store folder belongs to another user than root or the
    /// service account, or is writable for the group or for others.
    Eltern,
    /// The store folder is not below the root of the service, or the root is not an absolute path.
    Ausserhalb,
}

impl AblageCode {
    /// The code as the contract writes it.
    #[must_use]
    pub fn als_text(self) -> &'static str {
        match self {
            Self::Fehlt => "ablage_fehlt",
            Self::Vorhanden => "ablage_vorhanden",
            Self::Verknuepfung => "ablage_verknuepfung",
            Self::Art => "ablage_art",
            Self::Eigner => "ablage_eigner",
            Self::Modus => "ablage_modus",
            Self::ZuGross => "ablage_zu_gross",
            Self::Kaputt => "ablage_kaputt",
            Self::Fassung => "ablage_fassung",
            Self::Abweichung => "ablage_abweichung",
            Self::Namenskollision => "ablage_namenskollision",
            Self::Belegt => "ablage_belegt",
            Self::Lesen => "ablage_lesen",
            Self::Schreiben => "ablage_schreiben",
            Self::OhnePruefung => "ablage_ohne_pruefung",
            Self::Eltern => "ablage_eltern",
            Self::Ausserhalb => "ablage_ausserhalb",
        }
    }
}

/// An error of the store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ablagefehler {
    /// The code.
    pub code: AblageCode,
    /// The path relative to the store folder, if the error belongs to one; `None` for the root and the levels between
    /// it and the store folder (the text names the level).
    pub pfad: Option<String>,
    /// A text for people.
    pub text: String,
}

impl Ablagefehler {
    pub(crate) fn neu(code: AblageCode, pfad: Option<&str>, text: impl Into<String>) -> Self {
        Self {
            code,
            pfad: pfad.map(str::to_owned),
            text: text.into(),
        }
    }
}

impl fmt::Display for Ablagefehler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.pfad {
            Some(pfad) => write!(f, "{} ({pfad}): {}", self.code.als_text(), self.text),
            None => write!(f, "{}: {}", self.code.als_text(), self.text),
        }
    }
}

impl Error for Ablagefehler {}

/// An error of the service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fehler {
    /// The core refused the action; nothing was written.
    Abgelehnt(Ablehnung),
    /// The store failed.
    Ablage(Ablagefehler),
}

impl fmt::Display for Fehler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Abgelehnt(ablehnung) => ablehnung.fmt(f),
            Self::Ablage(fehler) => fehler.fmt(f),
        }
    }
}

impl Error for Fehler {}

impl From<Ablagefehler> for Fehler {
    fn from(fehler: Ablagefehler) -> Self {
        Self::Ablage(fehler)
    }
}

/// The result of a step of the store.
pub(crate) type Ausgang<T> = Result<T, Ablagefehler>;

/// An error of the store as an error value.
pub(crate) fn ablage<T>(
    code: AblageCode,
    pfad: Option<&str>,
    text: impl Into<String>,
) -> Ausgang<T> {
    Err(Ablagefehler::neu(code, pfad, text))
}
