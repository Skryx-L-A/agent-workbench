//! Steps 5 to 5d of "Lauf starten" (contract 1, table "Ablauf vor dem exec") in their Windows form, and step 5c for both
//! systems. On every system, so that the order and the code of every refusal are tested on every machine.
//!
//! Under Windows (decisions of the orchestrator, 01.12.2026, F2, F3, F4 and F8) the steps run against the trait
//! [`OrdnerSystem`]: under Windows `sys::windows::Echt` with the calls of `winsys`, in the tests a stand-in. In order:
//! - 5: the working folder is opened as a folder (`winsys::ordner_oeffnen`, which follows links); a missing entry, an entry
//!   that is no folder and a path without the form of a local Windows path end with 65, `lauf.ordner_fehlt`. When the open
//!   itself sees a redirection (`winsys::Fehler::Umgelenkt`, a junction a standard account may not follow), that is a
//!   redirection and ends with 69, `lauf.einschluss_fehlt`, as F8 does. The handle is
//!   held: it goes on to step 6b, and the folder cannot be renamed or deleted while it is held.
//! - F8, right after step 5: the open folder is not redirected (`winsys::nicht_umgelenkt` on the handle: no link, junction,
//!   mount point or 8.3 name on the way), else 69, `lauf.einschluss_fehlt`. So a redirected folder never gets a mark.
//! - 5a: a start with `marker` ends with 73, `lauf.marker_ordner` (fail closed, F3): there is no rule for the counting folder
//!   under Windows yet.
//! - 5b: the mark of the final path of the handle (`winsys::kanonisch` without `\\?\`) through [`crate::marke_win`], related
//!   with `\` and without regard to case (F2).
//! - 5c: [`startordner_frei`], the same check as under Unix.
//! - 5d: a start with `fortsetzung_von` ends with 69, `lauf.fortsetzung_unmoeglich` (F4), until a step of its own after 6b.

use std::path::Path;
use std::time::Duration;

use crate::fehler::Fehler;
use crate::marke_regel::Anfrage;
use crate::marke_win::Ablage;

/// The names of the PID files next to the start file.
pub const SESSIONSDATEIEN: [&str; 2] = ["suche.pid", "modellweg.pid"];

/// Step 5c: the two files every start writes next to the start file must not exist yet, not even as a link of that name:
/// the program never writes over a file, and a folder that several sessions share (the home folder, say) may still hold
/// the files of an earlier run. The files of a cloud route are not checked here: an existing one ends the start at step
/// 7a with the cleanup of the contract. Only `std` (`symlink_metadata`), on every system.
///
/// # Errors
/// `lauf.startordner_belegt` (73) for an existing entry and for every fault but "missing".
pub fn startordner_frei(ordner: &Path) -> Result<(), Fehler> {
    for name in SESSIONSDATEIEN {
        match std::fs::symlink_metadata(ordner.join(name)) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            _ => return Err(Fehler::StartordnerBelegt),
        }
    }
    Ok(())
}

/// Why step 5 could not open the working folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verweigert {
    /// The open itself saw a redirection on the way (`winsys::Fehler::Umgelenkt`, such as a junction a standard account may
    /// not follow). It is a redirection like that of F8 and ends with 69 `lauf.einschluss_fehlt`, never with 65.
    Umgelenkt,
    /// Every other refusal: missing, no folder, no form of a local Windows path, any other error; 65 `lauf.ordner_fehlt`.
    Fehlt,
}

impl Verweigert {
    /// The fault of step 5 for this refusal.
    #[must_use]
    pub fn fehler(self) -> Fehler {
        match self {
            Verweigert::Umgelenkt => Fehler::EinschlussFehlt,
            Verweigert::Fehlt => Fehler::OrdnerFehlt,
        }
    }
}

/// The calls of the system that steps 5 to 5b need under Windows.
pub trait OrdnerSystem {
    /// The open working folder.
    type Griff;
    /// The open state folder of the marks.
    type Ablage: Ablage;

    /// Opens the working folder `pfad` as a folder and follows links on the way (`winsys::ordner_oeffnen`).
    ///
    /// # Errors
    /// [`Verweigert::Umgelenkt`] when the open sees a redirection; [`Verweigert::Fehlt`] for every other refusal.
    fn arbeitsordner_oeffnen(&self, pfad: &Path) -> Result<Self::Griff, Verweigert>;

    /// The open folder `griff` is the entry at `pfad` without a redirection (`winsys::nicht_umgelenkt`); `false` for every
    /// error.
    fn nicht_umgelenkt(&self, pfad: &Path, griff: &Self::Griff) -> bool;

    /// The final path of the open folder (`winsys::kanonisch`), with the prefix `\\?\`; `None` for every error.
    fn endpfad(&self, griff: &Self::Griff) -> Option<String>;

    /// Opens the state folder `zustand` of the marks as an own folder of the person (`winsys::eigen_oeffnen` with
    /// `Art::Ordner`) and holds it; `None` for every refusal.
    fn ablage(&self, zustand: &Path) -> Option<Self::Ablage>;

    /// A new key of a mark from the randomness of the system: 32 lower-case hex characters; `None` without a source.
    fn zufall(&self) -> Option<String>;
}

/// What steps 5 to 5d take from the start file, the own configuration and the settings (steps 3 and 4 give them).
#[derive(Debug, Clone, Copy)]
pub struct Eingabe<'a> {
    /// `arbeitsordner` of the start file, a Windows path (step 4 checked its form).
    pub arbeitsordner: &'a str,
    /// The start file names `marker`.
    pub marker: bool,
    /// The customer of the start.
    pub kunde: Option<&'a str>,
    /// The class of the route of the start.
    pub klasse: &'a str,
    /// `klassen` of the settings, lowest first.
    pub klassen: &'a [String],
    /// The state folder of the marks, from the own configuration.
    pub zustand: &'a Path,
    /// The folder of the start file (step 5c looks there).
    pub startordner: &'a Path,
    /// The start file names `fortsetzung_von` (not `null`).
    pub fortsetzung: bool,
}

/// What steps 5 to 5d leave for the later steps: the open working folder and its final path without `\\?\`.
#[derive(Debug)]
pub struct Ordner<G> {
    /// The open working folder; step 6b takes it (contract windows-einschluss, step 6b).
    pub griff: G,
    /// The final path of the open folder without `\\?\`, the folder of the mark.
    pub endpfad: String,
}

/// The final path without the prefix `\\?\`, when the rest is a local Windows path (`winpfad::ist_windows_pfad`). A path of
/// a share (`\\?\UNC\`) or of a volume without a drive letter has not that form.
#[must_use]
pub fn ohne_vorsatz(endpfad: &str) -> Option<&str> {
    endpfad
        .strip_prefix(r"\\?\")
        .filter(|rest| winpfad::ist_windows_pfad(rest))
}

/// Steps 5 to 5d under Windows, in the order of the contract with F8 right after step 5, against the system `sys`, with
/// the time limit `frist` of the lock of the mark ([`crate::marke_win::SPERR_FRIST`] in the program).
///
/// # Errors
/// 65 `lauf.ordner_fehlt` (5); 69 `lauf.einschluss_fehlt` (a redirection the open of step 5 sees, and F8); 73 `lauf.marker_ordner` (5a); the codes of
/// [`crate::marke_win::pruefen_und_markieren`] (5b; a final path without the form of a local Windows path and a state
/// folder that is no own folder are `lauf.ordner_marke_kaputt`, 78); 73 `lauf.startordner_belegt` (5c); 69
/// `lauf.fortsetzung_unmoeglich` (5d).
pub fn pruefen<S: OrdnerSystem>(
    sys: &S,
    e: &Eingabe<'_>,
    frist: Duration,
) -> Result<Ordner<S::Griff>, Fehler> {
    // step 5
    let pfad = Path::new(e.arbeitsordner);
    let griff = sys
        .arbeitsordner_oeffnen(pfad)
        .map_err(Verweigert::fehler)?;
    // F8: right after step 5, before the mark, so a redirected folder never gets one
    if !sys.nicht_umgelenkt(pfad, &griff) {
        return Err(Fehler::EinschlussFehlt);
    }
    // step 5a (F3)
    if e.marker {
        return Err(Fehler::MarkerOrdner);
    }
    // step 5b (F2); its text, as under Unix a fault of the mark when it has not the form
    let endpfad = sys
        .endpfad(&griff)
        .as_deref()
        .and_then(ohne_vorsatz)
        .map(str::to_owned)
        .ok_or(Fehler::OrdnerMarkeKaputt)?;
    let ablage = sys.ablage(e.zustand).ok_or(Fehler::OrdnerMarkeKaputt)?;
    crate::marke_win::pruefen_und_markieren(
        &ablage,
        Anfrage {
            ordner: &endpfad,
            kunde: e.kunde,
            klasse: e.klasse,
        },
        e.klassen,
        frist,
        &mut || sys.zufall(),
    )?;
    drop(ablage);
    // step 5c
    startordner_frei(e.startordner)?;
    // step 5d (F4)
    if e.fortsetzung {
        return Err(Fehler::FortsetzungUnmoeglich);
    }
    Ok(Ordner { griff, endpfad })
}

#[cfg(test)]
mod tests;
