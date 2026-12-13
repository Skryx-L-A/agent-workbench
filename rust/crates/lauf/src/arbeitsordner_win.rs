//! Step 6b of "Lauf starten" under Windows (contract windows-einschluss, "Ablauf in „Lauf starten“ unter Windows", row 6b):
//! the working folder that step 5 opened, checked on its final path. On every system, so that the order and every refusal are
//! tested on every machine.
//!
//! The step takes the open folder of step 5 ([`crate::ordnerschritte::Ordner`]: its handle and its final path without `\\?\`;
//! "not redirected" ran right after step 5, F8) and the project roots of step 6a. In order:
//! - (a) the folder lies really below a project root: [`crate::datenordner::lage`] with the comparison of the system
//!   ([`ArbeitsordnerSystem::gleich_ordinal`], `winsys::pfad_gleich_ordinal`). Only this comparison decides the acceptance,
//!   never `winpfad::pfad_gleich` (decision of the orchestrator, 01.12.2026, F7). A folder equal to a root is refused, and so
//!   is one equal to any root even when it lies below another.
//! - (b) the folder is neither equal to a data folder of the workbench nor below nor above it: [`crate::datenordner::pruefen`]
//!   with the data folders of [`ArbeitsordnerSystem::datenordner`] (read once before step 3) and `winpfad::pfad_gleich`, which
//!   refuses more (F7).
//! - (c) the folder key from the open handle ([`ArbeitsordnerSystem::schluessel`], `winsys::ordner_schluessel_von`).
//!
//! Every fault ends the start with 69 `lauf.einschluss_fehlt`, the one line of contract 1; the reason ([`Grund`]) stays inside
//! and never names a path or a SID. This module holds no call of the system: every call goes through the trait.

use crate::datenordner::{DatenordnerFehler, Lage, lage};
use crate::fehler::{Fehler, Schritt};
use crate::ordnerschritte::{Ordner, OrdnerSystem};

/// The calls of the system step 6b needs under Windows, besides those of step 5 ([`OrdnerSystem`], whose handle it takes).
pub trait ArbeitsordnerSystem: OrdnerSystem {
    /// Whether `a` and `b` are equal by the upper-case table of the system (`winsys::pfad_gleich_ordinal`, `CompareStringOrdinal`
    /// with `bIgnoreCase` TRUE); `false` for every error.
    fn gleich_ordinal(&self, a: &str, b: &str) -> bool;

    /// The two data folders of the workbench, from the final paths of their roots ([`crate::datenordner::datenordner`]). The order
    /// calls it once per run, before step 3, and holds the answer for (b) ([`pruefen`]; decision of the orchestrator, 02.12.2026,
    /// condition 2). alt: called in (b).
    ///
    /// # Errors
    /// [`DatenordnerFehler::Wurzel`] when a root cannot be named or opened.
    fn datenordner(&self) -> Result<[String; 2], DatenordnerFehler>;

    /// The folder key of the open working folder (`winsys::ordner_schluessel_von`): 64 lower-case hex characters over the final
    /// path of the handle; `None` for every error.
    fn schluessel(&self, griff: &Self::Griff) -> Option<String>;
}

/// Why step 6b failed. Only for the inside and the tests: outside every reason is 69 `lauf.einschluss_fehlt` ([`Grund::fehler`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grund {
    /// (a) The working folder is a project root itself.
    WurzelGleich,
    /// (a) The working folder lies below no project root (beside it, above it, or the comparison failed).
    NichtUnterWurzel,
    /// (b) The lock of the data folders: equal, below or above a data folder, or a root of them failed.
    Datenordner(DatenordnerFehler),
    /// (c) The folder key could not be made from the handle.
    Schluessel,
}

impl Grund {
    /// The fault of the program: always `lauf.einschluss_fehlt`, exit 69.
    #[must_use]
    pub fn fehler(self) -> Fehler {
        let schritt = match self {
            Self::Datenordner(_) => Schritt::Datenordner,
            _ => Schritt::Arbeitsordner,
        };
        Fehler::EinschlussFehlt.im_schritt(schritt)
    }

    /// The code of the contract for a refusal by the lock of the data folders (`einschluss.pfad_geschuetzt`); `None` otherwise.
    #[must_use]
    pub const fn code(self) -> Option<&'static str> {
        match self {
            Self::Datenordner(f) => f.grund(),
            Self::WurzelGleich | Self::NichtUnterWurzel | Self::Schluessel => None,
        }
    }
}

/// (a) Whether the final path `endpfad` lies really below one of `wurzeln` by `gleich`: equal to any root is
/// [`Grund::WurzelGleich`], below one is accepted, everything else is [`Grund::NichtUnterWurzel`].
///
/// # Errors
/// [`Grund::WurzelGleich`]; [`Grund::NichtUnterWurzel`].
pub fn unter_wurzel<W: AsRef<str>>(
    endpfad: &str,
    wurzeln: &[W],
    gleich: impl Fn(&str, &str) -> bool,
) -> Result<(), Grund> {
    let lagen: Vec<Option<Lage>> = wurzeln
        .iter()
        .map(|w| lage(endpfad, w.as_ref(), &gleich))
        .collect();
    if lagen.contains(&Some(Lage::Gleich)) {
        Err(Grund::WurzelGleich)
    } else if lagen.contains(&Some(Lage::Darunter)) {
        Ok(())
    } else {
        Err(Grund::NichtUnterWurzel)
    }
}

/// Step 6b against the system `sys`: the open working folder `ordner` of step 5 and the project roots `wurzeln` of step 6a, in
/// the order (a), (b), (c). (b) takes the data folders `daten` that the order read once before step 3
/// ([`ArbeitsordnerSystem::datenordner`]); a fault of that reading ends the step at (b). Returns the folder key.
///
/// # Errors
/// The [`Grund`] of the first fault.
pub fn pruefen<S: ArbeitsordnerSystem, W: AsRef<str>>(
    sys: &S,
    ordner: &Ordner<S::Griff>,
    wurzeln: &[W],
    daten: &Result<[String; 2], DatenordnerFehler>,
) -> Result<String, Grund> {
    // (a) F7: only the comparison of the system accepts
    unter_wurzel(&ordner.endpfad, wurzeln, |a, b| sys.gleich_ordinal(a, b))?;
    // (b) F7: the refusal with the broader comparison
    let daten = daten.as_ref().map_err(|f| Grund::Datenordner(*f))?;
    crate::datenordner::pruefen(&ordner.endpfad, daten, winpfad::pfad_gleich)
        .map_err(Grund::Datenordner)?;
    // (c) from the same handle as the final path
    sys.schluessel(&ordner.griff).ok_or(Grund::Schluessel)
}

#[cfg(test)]
mod tests;
