//! The conversation of a session under Windows (contract 1, "Fassung 2: `fortsetzung_von` und Fortsetzen", paragraph "Unter
//! Windows"): step 5d with the same codes in the same order as under Unix ([`crate::gespraech`]), and step 8, which makes the
//! folder `<gespraeche>\<sitzung>\` of a new start or renames the folder of the predecessor without replacing anything.
//!
//! The order runs against the trait [`GespraechSystem`]: under Windows `sys::windows::Echt` with the calls of `winsys`
//! (`eigen_oeffnen`, `eigen_anlegen`, `eigen_umbenennen`), in the tests a stand-in. So the order and every code are tested on
//! every machine. This module holds no `unsafe` and no call of the system. It never removes a conversation.
//!
//! A harness continues under Windows when it has an option to continue and a place of its conversation ([`ORTE`]): `pi` and
//! `copilot`. Every other harness ends in step 5d.1 with 69 `lauf.fortsetzung_unmoeglich`, never as a new start without the
//! conversation. A new start of version 2 of such a harness gets a key of its own ([`wahl`]), which stands in `gespraech.json`.
//!
//! The container never sees `gespraeche`: every session of a project runs under the same app container SID, so no entry of it
//! may stand on a conversation at rest. For the run the folder `zustand` of this one conversation moves into the session folder
//! and gets the rights of the container there; after the run it loses them and moves back
//! ([`crate::ablauf_win::sitzung::gespraech_holen`], [`crate::ablauf_win::sitzung::gespraech_zurueckgeben`]).

use std::path::{Path, PathBuf};

use start::{Startdatei, Startform};

use crate::ablauf_win::Oeffnen;
use crate::fehler::Fehler;
use crate::gespraech_form::{DATEI, DATEI_MAX, Fortsetzung, Gespraech, ZUSTAND};

/// Why an entry could not be made exclusively.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anlegen {
    /// An entry of any kind is at the name (`winsys::Fehler::Besteht`).
    Besteht,
    /// Every other error.
    Sonst,
}

/// Why the folder of the predecessor could not be renamed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Umbenennen {
    /// An entry of any kind is at the new name.
    Besteht,
    /// The old folder is gone.
    Fehlt,
    /// Every other error.
    Sonst,
}

/// The calls of the system of steps 5d and 8 under Windows.
pub trait GespraechSystem {
    /// An open folder of a conversation, held while it lives.
    type GespraechOrdner;

    /// Opens the own folder `pfad` and checks it on the handle (`winsys::eigen_oeffnen` with `Art::Ordner`): no reparse point,
    /// owner the own user, a protected list with only the own user and `SYSTEM`, the counterpart of `O_NOFOLLOW` and mode 0700.
    /// The handle does not share deletion.
    ///
    /// # Errors
    /// The refusal as [`Oeffnen`].
    fn gespraech_ordner(&self, pfad: &Path) -> Result<Self::GespraechOrdner, Oeffnen>;

    /// Reads at most [`DATEI_MAX`] + 1 bytes of the own file `pfad`, opened and checked like [`Self::gespraech_ordner`] as a
    /// file (the counterpart of mode 0600). `None` for every refusal and error.
    fn gespraech_datei(&self, pfad: &Path) -> Option<Vec<u8>>;

    /// `true` only when no entry of any kind is at `pfad`, a link counts too (`std::fs::symlink_metadata` gives `NotFound`).
    fn gespraech_frei(&self, pfad: &Path) -> bool;

    /// Makes the own folder `pfad` (`winsys::eigen_anlegen` with `Art::Ordner`), never over an existing entry.
    ///
    /// # Errors
    /// The refusal as [`Anlegen`].
    fn gespraech_ordner_neu(&self, pfad: &Path) -> Result<(), Anlegen>;

    /// Makes the own file `pfad` with `inhalt` (`winsys::eigen_anlegen` with `Art::Datei`, then the bytes), never over an
    /// existing entry.
    ///
    /// # Errors
    /// The refusal as [`Anlegen`].
    fn gespraech_datei_neu(&self, pfad: &Path, inhalt: &[u8]) -> Result<(), Anlegen>;

    /// Renames the own folder `alt`, directly inside the held folder `ordner`, to `neu` without replacing anything
    /// (`winsys::eigen_umbenennen`).
    ///
    /// # Errors
    /// The refusal as [`Umbenennen`].
    fn gespraech_umbenennen(
        &self,
        ordner: &Self::GespraechOrdner,
        alt: &Path,
        neu: &str,
    ) -> Result<(), Umbenennen>;
}

/// The entry `name` inside the folder `ordner`, by the path rule of Windows (the same on every system). `None` when `ordner` is
/// no text.
#[must_use]
pub fn unter(ordner: &Path, name: &str) -> Option<PathBuf> {
    Some(crate::konfig_form::datei_windows(ordner.to_str()?, name))
}

/// The place of the conversation of a harness below the session folder while the session runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ort {
    /// The harness.
    pub harness: &'static str,
    /// The variable of the harness that names [`Ort::ordner`].
    pub variable: &'static str,
    /// The folder below the session folder the variable names: the conversation itself, or a home of the harness that is new in
    /// every session and goes with the session folder.
    pub ordner: &'static str,
    /// The folder of the conversation below the session folder, [`Ort::ordner`] or a folder right in it: here stands `zustand`
    /// during the run. Two harnesses never share it ([`crate::ablauf_win::sitzung::verwaiste_raeumen`] looks at every one).
    pub gespraech: &'static str,
}

/// The harnesses with a place of their conversation under Windows; a further one is one line here, with its option in
/// [`crate::harness::fortsetzen_optionen`]. Only the conversation passes to the next session, never a setting: `pi` takes the
/// folder of its conversations by a variable of its own; `copilot` keeps conversation and settings below `COPILOT_HOME`, so it
/// gets a new home in every session with only its `session-state` from before. Its `session-store.db` in that home lists every
/// session of the home and stays out; `copilot --resume=<uuid>` finds the conversation without it (measured with 1.0.117).
pub const ORTE: [Ort; 2] = [
    Ort {
        harness: einschluss::HARNESS_PI,
        variable: "PI_CODING_AGENT_SESSION_DIR",
        ordner: "gespraech",
        gespraech: "gespraech",
    },
    Ort {
        harness: einschluss::HARNESS_COPILOT,
        variable: "COPILOT_HOME",
        ordner: "heim",
        gespraech: r"heim\session-state",
    },
];

/// The place of the conversation of `harness` under Windows ([`ORTE`]).
#[must_use]
pub fn ort(harness: &str) -> Option<&'static Ort> {
    ORTE.iter().find(|o| o.harness == harness)
}

/// Step 5d.1 under Windows: whether the harness can continue. It needs an option to continue in the harness table and a place of
/// its conversation ([`ort`]).
#[must_use]
pub fn fortsetzbar(harness: &str) -> bool {
    ort(harness).is_some() && crate::harness::fortsetzen_optionen(harness, "").is_some()
}

/// The conversation a start of version 2 gives its harness: key, options and place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wahl {
    /// The key of the harness session, for `gespraech.json`.
    pub kennung: String,
    /// The options of the harness: those of a new session with the key, or those to continue it.
    pub optionen: Vec<String>,
    /// The place of the harness.
    pub ort: &'static Ort,
}

/// The conversation of the start, before step 8 builds the argv: the key of step 5d to continue, or a new UUID v4 from `zufall`
/// (32 hex characters of 16 random bytes) for a new start of version 2. `None` for a start of version 1 and for a harness that
/// cannot continue ([`fortsetzbar`]): no key and no session option, as under Unix. `zufall` is asked only for a new key.
///
/// # Errors
/// `lauf.intern` (70) without randomness; `lauf.fortsetzung_unmoeglich` (69) to continue a harness without place or option.
pub fn wahl(
    start: &Startdatei,
    fortsetzung: Option<&Fortsetzung>,
    zufall: impl FnOnce() -> Option<String>,
) -> Result<Option<Wahl>, Fehler> {
    let harness = start.harness();
    if let Some(f) = fortsetzung {
        let gut = ort(harness).zip(crate::harness::fortsetzen_optionen(harness, &f.kennung));
        let (ort, optionen) = gut.ok_or(Fehler::FortsetzungUnmoeglich)?;
        return Ok(Some(Wahl {
            kennung: f.kennung.clone(),
            optionen,
            ort,
        }));
    }
    let Some(ort) = ort(harness).filter(|_| start.fassung() == 2 && fortsetzbar(harness)) else {
        return Ok(None);
    };
    let kennung = zufall()
        .as_deref()
        .and_then(sechzehn)
        .map(crate::gespraech_form::kennung_aus)
        .ok_or(Fehler::Intern)?;
    Ok(Some(Wahl {
        optionen: crate::harness::neu_optionen(&kennung),
        kennung,
        ort,
    }))
}

/// The 16 bytes of 32 hex characters.
fn sechzehn(hex: &str) -> Option<[u8; 16]> {
    if hex.len() != 32 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u128::from_str_radix(hex, 16).ok().map(u128::to_be_bytes)
}

/// What step 5d takes: the folder `gespraeche` of the own configuration, the checked start and step 5d.1.
#[derive(Debug, Clone, Copy)]
pub struct Eingabe<'a> {
    /// `gespraeche` of the own configuration, a Windows path.
    pub gespraeche: &'a Path,
    /// The checked start file.
    pub start: &'a Startdatei,
    /// Step 5d.1: the harness can continue.
    pub fortsetzbar: bool,
}

fn ohne_namen<T>(x: Option<T>) -> Result<T, Fehler> {
    x.ok_or(Fehler::Intern)
}

/// The fault of an open of a folder of step 5d: a missing one is `lauf.fortsetzung_fehlt` (66), every other refusal
/// `lauf.fortsetzung_kaputt` (65).
fn fortsetzung_von(o: Oeffnen) -> Fehler {
    match o {
        Oeffnen::Fehlt => Fehler::FortsetzungFehlt,
        _ => Fehler::FortsetzungKaputt,
    }
}

/// Steps 5d.5 and 5d.6: no entry `sitzung` below `gespraeche`.
///
/// # Errors
/// `lauf.sitzung_belegt` (73) for any entry and when the name cannot be formed (fail closed).
fn frei<S: GespraechSystem>(sys: &S, gespraeche: &Path, sitzung: &str) -> Result<(), Fehler> {
    match unter(gespraeche, sitzung) {
        Some(p) if sys.gespraech_frei(&p) => Ok(()),
        _ => Err(Fehler::SitzungBelegt),
    }
}

/// `gespraech.json` from its bytes: at most [`DATEI_MAX`] bytes in the closed form.
fn datei_aus(bytes: &[u8]) -> Option<Gespraech> {
    if u64::try_from(bytes.len()).ok()? > DATEI_MAX {
        return None;
    }
    crate::gespraech_form::lesen_text(bytes)
}

/// Step 5d.4: harness, working folder, route and customer exactly equal; no comparison of classes.
fn gleich(g: &Gespraech, start: &Startdatei) -> bool {
    g.harness == start.harness()
        && g.arbeitsordner == start.arbeitsordner()
        && g.route == start.route()
        && g.kunde.as_deref() == start.kunde()
}

/// Step 5d under Windows in the order of the contract. Returns `None` for a new start. The folders are held while they are
/// checked; step 8 opens `gespraeche` again, as under Unix.
///
/// # Errors
/// `lauf.fortsetzung_unmoeglich` (69; 5d.1, 5d.3a), `lauf.fortsetzung_fehlt` (66; 5d.2, also without the folder `gespraeche`),
/// `lauf.fortsetzung_kaputt` (65; 5d.3, also for a folder `gespraeche` that is a reparse point, foreign or open to others),
/// `lauf.fortsetzung_fremd` (65; 5d.4), `lauf.sitzung_belegt` (73; 5d.5, and 5d.6 for a new start).
pub fn pruefen<S: GespraechSystem>(
    sys: &S,
    e: &Eingabe<'_>,
) -> Result<Option<Fortsetzung>, Fehler> {
    let start = e.start;
    let Some(alt) = start.fortsetzung_von() else {
        // 5d.6: only with a usable folder `gespraeche`; without one step 8 makes it or ends with `lauf.intern`
        if let Ok(_basis) = sys.gespraech_ordner(e.gespraeche) {
            frei(sys, e.gespraeche, start.sitzung())?;
        }
        return Ok(None);
    };
    // 5d.1
    if !e.fortsetzbar {
        return Err(Fehler::FortsetzungUnmoeglich);
    }
    let _basis = sys
        .gespraech_ordner(e.gespraeche)
        .map_err(fortsetzung_von)?;
    // 5d.2 and 5d.3: the folder of the predecessor, then its file
    let ordner = ohne_namen(unter(e.gespraeche, alt))?;
    let _ordner = sys.gespraech_ordner(&ordner).map_err(fortsetzung_von)?;
    let g = sys
        .gespraech_datei(&ohne_namen(unter(&ordner, DATEI))?)
        .as_deref()
        .and_then(datei_aus)
        .ok_or(Fehler::FortsetzungKaputt)?;
    // 5d.3a
    let kennung = g.kennung.clone().ok_or(Fehler::FortsetzungUnmoeglich)?;
    // 5d.4
    if !gleich(&g, start) {
        return Err(Fehler::FortsetzungFremd);
    }
    // 5d.5
    frei(sys, e.gespraeche, start.sitzung())?;
    Ok(Some(Fortsetzung {
        alt: alt.to_owned(),
        kennung,
    }))
}

/// Step 8: opens the folder `gespraeche`, made when it does not exist yet (its parent must exist).
///
/// # Errors
/// `lauf.intern` when it cannot be made, or is a reparse point, no folder, foreign or open to others.
fn basis_fuer_start<S: GespraechSystem>(
    sys: &S,
    gespraeche: &Path,
) -> Result<S::GespraechOrdner, Fehler> {
    match sys.gespraech_ordner(gespraeche) {
        Err(Oeffnen::Fehlt) => {
            // the result of making it does not count: another start may make it at the same time, and whatever is there
            // afterwards is checked like a folder that was found
            let _ = sys.gespraech_ordner_neu(gespraeche);
            sys.gespraech_ordner(gespraeche).map_err(|_| Fehler::Intern)
        }
        andere => andere.map_err(|_| Fehler::Intern),
    }
}

/// Step 8 under Windows, as the last step before the start of the starter. Returns the old key when it renamed the conversation
/// of the predecessor, so that [`zurueck`] can rename it back after a fault before the starter.
/// - Continuing: renames `<gespraeche>\<fortsetzung_von>` to `<gespraeche>\<sitzung>` without replacing anything.
/// - Every other start: makes `<gespraeche>\<sitzung>` exclusively with `gespraech.json` (the key `kennung` of [`wahl`], `null`
///   without one) and, for version 2, the empty folder `zustand`.
///
/// # Errors
/// `lauf.sitzung_belegt` (73) when the new name exists, `lauf.fortsetzung_fehlt` (66) when the old folder is gone,
/// `lauf.fortsetzung_kaputt` (65) when its folder `zustand` is missing, a reparse point, foreign or open to others, `lauf.intern` (70) for every other fault.
pub fn bereitstellen<S: GespraechSystem>(
    sys: &S,
    gespraeche: &Path,
    start: &Startdatei,
    fortsetzung: Option<&Fortsetzung>,
    kennung: Option<&str>,
) -> Result<Option<String>, Fehler> {
    if let Some(f) = fortsetzung {
        let basis = sys
            .gespraech_ordner(gespraeche)
            .map_err(|_| Fehler::Intern)?;
        let alt = ohne_namen(unter(gespraeche, &f.alt))?;
        // before the rename: without its `zustand` the conversation still lies in the session folder of the predecessor (its run
        // lives, or it could not be brought back), and then the name must stay (`sitzung::gespraech_zurueckgeben`). The
        // handle closes at once, an open one below would stop the rename.
        if sys
            .gespraech_ordner(&ohne_namen(unter(&alt, ZUSTAND))?)
            .map(drop)
            .is_err()
        {
            return Err(if sys.gespraech_frei(&alt) {
                Fehler::FortsetzungFehlt
            } else {
                Fehler::FortsetzungKaputt
            });
        }
        sys.gespraech_umbenennen(&basis, &alt, start.sitzung())
            .map_err(|u| match u {
                Umbenennen::Besteht => Fehler::SitzungBelegt,
                Umbenennen::Fehlt => Fehler::FortsetzungFehlt,
                Umbenennen::Sonst => Fehler::Intern,
            })?;
        return Ok(Some(f.alt.clone()));
    }
    let _basis = basis_fuer_start(sys, gespraeche)?;
    let ordner = ohne_namen(unter(gespraeche, start.sitzung()))?;
    sys.gespraech_ordner_neu(&ordner).map_err(|a| match a {
        Anlegen::Besteht => Fehler::SitzungBelegt,
        Anlegen::Sonst => Fehler::Intern,
    })?;
    let g = Gespraech {
        harness: start.harness().to_owned(),
        arbeitsordner: start.arbeitsordner().to_owned(),
        route: start.route().to_owned(),
        kunde: start.kunde().map(str::to_owned),
        kennung: kennung.map(str::to_owned),
    };
    sys.gespraech_datei_neu(
        &ohne_namen(unter(&ordner, DATEI))?,
        crate::gespraech_form::text(&g).as_bytes(),
    )
    .map_err(|_| Fehler::Intern)?;
    if start.fassung() == 2 {
        sys.gespraech_ordner_neu(&ohne_namen(unter(&ordner, ZUSTAND))?)
            .map_err(|_| Fehler::Intern)?;
    }
    Ok(None)
}

/// After a fault before the starter: renames the conversation back from `neu` to `alt`, best effort and without replacing
/// anything.
pub fn zurueck<S: GespraechSystem>(sys: &S, gespraeche: &Path, neu: &str, alt: &str) {
    if let (Ok(basis), Some(pfad)) = (sys.gespraech_ordner(gespraeche), unter(gespraeche, neu)) {
        let _ = sys.gespraech_umbenennen(&basis, &pfad, alt);
    }
}

#[cfg(test)]
pub(crate) mod tests;
