//! The start of the point under Windows, steps 4 to 11 of contract 6, section 16.8, and the forms of its pipes (16.3). Steps 0 to
//! 3 (hardening, call, frame of the service, core image), the chain check of step 11 by `formate` and steps 12 to 14 (start form,
//! pipes, loop) stand in the system part `crate::sys`.
//!
//! The order runs against the trait [`System`]: under Windows the calls of `winsys`, in the tests a stand-in. So the order, the
//! code of every error and each counter probe are tested on every machine. This module holds no call of Win32.
//!
//! SECURITY: every entry is checked at its open handle by `winsys` before a byte is read (16.5); a missing own folder or key is
//! made by the point itself, never taken from another account; any doubt ends the start (fail closed), except a missing or
//! unsafe default of the admins, which only leaves the point without rules for workers (section 14.5).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use peerkanal::{Kennung, ServerVorgabe};
use winsys::{Art, Fehler, Sid};

use super::{ARTEN, KONFIG_MAX, KonfigWindows, konfig_lesen_windows};
use crate::huelle::speicher::Zufall;
use crate::{Aufrufer, Code, Personenspeicher, PrueferH1, VORGABE_MAX, Zustand, laden};

/// The largest settings file in bytes (as under Unix).
pub const EINSTELLUNGEN_MAX: usize = 1_048_576;
/// Instances per pipe (section 14.1, point 3).
pub const INSTANZEN: u8 = 8;
/// The time a client has for its hello (section 14.1, point 3).
pub const HALLO_FRIST: Duration = Duration::from_secs(2);

/// An end of the start: the exit code and the reason of the line `werkbank-stelle: <grund>` (16.8).
pub type Abbruch = (u8, &'static str);

/// The places of the point below `%ProgramData%` (16.4, 16.5). Built as text with `\`, so that they are the same on every system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Orte {
    /// `%ProgramData%\agent-workbench`, the level above (rule `eltern`).
    pub eltern: PathBuf,
    /// `%ProgramData%\agent-workbench\stelle` (rule `verwaltet_ordner`).
    pub stelle: PathBuf,
}

impl Orte {
    /// The places below the folder `programmdaten` (`%ProgramData%` as the system names it).
    #[must_use]
    pub fn unter(programmdaten: &str) -> Self {
        let basis = programmdaten.trim_end_matches('\\');
        Self {
            eltern: PathBuf::from(format!("{basis}\\agent-workbench")),
            stelle: PathBuf::from(format!("{basis}\\agent-workbench\\stelle")),
        }
    }

    /// The company default of the admins, `%ProgramData%\agent-workbench\admin\firmenvorgabe.json` (`vorgabe_leser`), for the
    /// retention of the chain (contract 5, section 5.8).
    #[must_use]
    pub fn firmenvorgabe(&self) -> PathBuf {
        PathBuf::from(format!(
            "{}\\{}\\{}",
            self.eltern.to_string_lossy(),
            vorgabe_leser::ORDNER_WINDOWS,
            vorgabe_leser::NAME
        ))
    }

    /// `stelle.json`, the one place of the configuration (16.4, "Ort").
    #[must_use]
    pub fn konfig(&self) -> PathBuf {
        PathBuf::from(format!("{}\\stelle.json", self.stelle.to_string_lossy()))
    }
}

/// The calls of the system the start needs. Under Windows those of `winsys`; every error is a refusal.
pub trait System {
    /// The SID of the own account (`winsys::eigene_sid`).
    ///
    /// # Errors
    /// Any error of the system.
    fn eigene_sid(&self) -> Result<Sid, Fehler>;
    /// The check of the level above (`winsys::eltern_oeffnen`, rule `eltern`).
    ///
    /// # Errors
    /// Any breach of the rule.
    fn eltern(&self, pfad: &Path) -> Result<(), Fehler>;
    /// The check of a folder kept by the administrators with `leser` as its reader (`winsys::verwaltet_oeffnen`).
    ///
    /// # Errors
    /// Any breach of the rule.
    fn verwaltet_ordner(&self, pfad: &Path, leser: &Sid) -> Result<(), Fehler>;
    /// The bytes of a file kept by the administrators with `leser` as its reader, at most `max` + 1 bytes.
    ///
    /// # Errors
    /// Any breach of the rule or error of reading.
    fn verwaltet_lesen(&self, pfad: &Path, leser: &Sid, max: usize) -> Result<Vec<u8>, Fehler>;
    /// The check of an own entry at its handle (`winsys::eigen_oeffnen` and `winsys::nicht_umgelenkt`).
    ///
    /// # Errors
    /// [`Fehler::Fehlt`] for a missing entry, any other breach of the rule.
    fn eigen(&self, pfad: &Path, art: Art) -> Result<(), Fehler>;
    /// A new own entry (`winsys::eigen_anlegen`).
    ///
    /// # Errors
    /// [`Fehler::Besteht`] for an entry that exists, any other error.
    fn anlegen(&self, pfad: &Path, art: Art) -> Result<(), Fehler>;
    /// The bytes of an own file, at most `max` + 1 bytes (`winsys::eigen_oeffnen` with reading).
    ///
    /// # Errors
    /// [`Fehler::Fehlt`] for a missing file, any other breach or error.
    fn eigen_lesen(&self, pfad: &Path, max: usize) -> Result<Vec<u8>, Fehler>;
    /// A new own file with `bytes`, written and flushed (`winsys::eigen_anlegen`, `FlushFileBuffers`).
    ///
    /// # Errors
    /// [`Fehler::Besteht`] for a file that exists, any other error.
    fn eigen_schreiben(&self, pfad: &Path, bytes: &[u8]) -> Result<(), Fehler>;
    /// The randomness of the system (`ProcessPrng`).
    fn zufall(&self) -> Zufall;
    /// The store of contract 9 over the own folder `ordner` (16.5).
    ///
    /// # Errors
    /// A code of the store.
    fn speicher(
        &self,
        ordner: &Path,
        zufall: Zufall,
        jetzt_ms: i64,
    ) -> Result<Arc<dyn Personenspeicher>, &'static str>;
    /// The names of the entries of the folder `pfad`.
    ///
    /// # Errors
    /// Any error of reading; a name that is no Unicode is [`Fehler::Form`].
    fn namen(&self, pfad: &Path) -> Result<Vec<String>, Fehler>;
    /// The rule `kette_datei` at the handle of the file `pfad` (`winsys::regel::kette_datei`).
    ///
    /// # Errors
    /// Any breach of the rule.
    fn kette_datei(&self, pfad: &Path, eigen: &Sid) -> Result<(), Fehler>;
}

/// What the start hands on after step 11: the configuration and the loaded state, whose chain `formate` checks next.
pub struct Geladen {
    /// The configuration of 16.4.
    pub konfig: KonfigWindows,
    /// The state of the core with checker, store and rules.
    pub zustand: Zustand,
}

/// The text of a path with `\` as its separator, as the configuration names it.
fn text(pfad: &Path) -> String {
    pfad.to_string_lossy().into_owned()
}

/// The folder of a path given as Windows text, or `None` for a path without a folder.
fn ordner_von(pfad: &Path) -> Option<PathBuf> {
    text(pfad)
        .rsplit_once('\\')
        .map(|(ordner, _)| PathBuf::from(ordner))
}

/// Whether `pfad` lies directly in `ordner` (compared with `winpfad::pfad_gleich`).
fn kind_von(pfad: &Path, ordner: &Path) -> bool {
    ordner_von(pfad).is_some_and(|o| winpfad::pfad_gleich(&text(&o), &text(ordner)))
}

/// The folders the point makes itself (16.5): chain, store and the folder of the key, each a child of `…\stelle`.
///
/// # Errors
/// `konfig_ungueltig` when one of them lies elsewhere.
pub fn eigene_ordner(k: &KonfigWindows, stelle: &Path) -> Result<[PathBuf; 3], &'static str> {
    let geheim = ordner_von(&k.schluessel_h1).ok_or(super::UNGUELTIG)?;
    let ordner = [k.protokoll.clone(), k.personenbezug.clone(), geheim];
    if ordner.iter().all(|o| kind_von(o, stelle)) {
        Ok(ordner)
    } else {
        Err(super::UNGUELTIG)
    }
}

/// An own folder that the point makes when it is missing: open it as own; a missing one is made with `winsys::eigen_anlegen` (an
/// entry made between is no error) and opened again. Every other error is `ordner_unsicher`.
fn eigener_ordner(sys: &impl System, pfad: &Path) -> Result<(), Abbruch> {
    const FEHLER: Abbruch = (78, "ordner_unsicher");
    match sys.eigen(pfad, Art::Ordner) {
        Ok(()) => return Ok(()),
        Err(Fehler::Fehlt) => {}
        Err(_) => return Err(FEHLER),
    }
    match sys.anlegen(pfad, Art::Ordner) {
        Ok(()) | Err(Fehler::Besteht) => {}
        Err(_) => return Err(FEHLER),
    }
    sys.eigen(pfad, Art::Ordner).map_err(|_| FEHLER)
}

/// Step 8, the key of `h1` (16.5): an existing own file with exactly 32 bytes; a missing one is made with 32 bytes of the
/// randomness of the system. Every other case is `schluessel_ungueltig`.
fn schluessel(sys: &impl System, pfad: &Path) -> Result<[u8; 32], Abbruch> {
    const FEHLER: Abbruch = (78, "schluessel_ungueltig");
    match sys.eigen_lesen(pfad, 32) {
        Ok(b) => <[u8; 32]>::try_from(b.as_slice()).map_err(|_| FEHLER),
        Err(Fehler::Fehlt) => {
            let wert = sys.zufall()().ok_or(FEHLER)?;
            sys.eigen_schreiben(pfad, &wert).map_err(|_| FEHLER)?;
            Ok(wert)
        }
        Err(_) => Err(FEHLER),
    }
}

/// Bytes of at most `max`, or `None`.
fn hoechstens(bytes: Vec<u8>, max: usize) -> Option<Vec<u8>> {
    (bytes.len() <= max).then_some(bytes)
}

/// Whether `name` is a file of the chain of the source `stelle`, `stelle*.jsonl`, without regard to case (NTFS does not tell
/// case apart).
#[must_use]
pub fn kettendatei(name: &str) -> bool {
    let klein = name.to_ascii_lowercase();
    klein.starts_with("stelle") && Path::new(&klein).extension().is_some_and(|e| e == "jsonl")
}

/// Step 11, the lists of the chain (16.5): every file `stelle*.jsonl` in the folder of the chain passes `kette_datei`. Other
/// entries do not count.
fn kette_pruefen(sys: &impl System, ordner: &Path, eigen: &Sid) -> Result<(), Abbruch> {
    const FEHLER: Abbruch = (78, "protokoll_gebrochen");
    for name in sys.namen(ordner).map_err(|_| FEHLER)? {
        if kettendatei(&name) {
            let pfad = PathBuf::from(format!("{}\\{name}", text(ordner)));
            sys.kette_datei(&pfad, eigen).map_err(|_| FEHLER)?;
        }
    }
    Ok(())
}

/// Steps 4 to 11 of 16.8, in this order; the first error ends the start. `jetzt_ms` is the time of the loading.
///
/// # Errors
/// The exit code and reason of the first failing step: 78 with `konfig_unsicher`, `konfig_ungueltig`, `ordner_unsicher`,
/// `datei_unsicher` or the code of `laden`, `schluessel_ungueltig`, the code of the store, `protokoll_gebrochen`.
pub fn starten(sys: &impl System, orte: &Orte, jetzt_ms: i64) -> Result<Geladen, Abbruch> {
    const UNSICHER: Abbruch = (78, "konfig_unsicher");
    let eigen = sys.eigene_sid().map_err(|_| UNSICHER)?;
    // step 4: the level, the folder `stelle` and `stelle.json` at their handles
    sys.eltern(&orte.eltern).map_err(|_| UNSICHER)?;
    sys.verwaltet_ordner(&orte.stelle, &eigen)
        .map_err(|_| UNSICHER)?;
    let bytes = sys
        .verwaltet_lesen(&orte.konfig(), &eigen, KONFIG_MAX)
        .map_err(|_| UNSICHER)?;
    // step 5: the form of 16.4 and the place of the own folders
    let konfig = konfig_lesen_windows(&bytes).map_err(|g| (78, g))?;
    let ordner = eigene_ordner(&konfig, &orte.stelle).map_err(|g| (78, g))?;
    // step 6: the own folders, made when missing
    for o in &ordner {
        eigener_ordner(sys, o)?;
    }
    // step 7: the settings of the administrators, and `laden` over them
    let einstellungen = sys
        .verwaltet_lesen(&konfig.einstellungen, &eigen, EINSTELLUNGEN_MAX)
        .ok()
        .and_then(|b| hoechstens(b, EINSTELLUNGEN_MAX))
        .ok_or((78, "datei_unsicher"))?;
    laden(&einstellungen, jetzt_ms, Box::new(PrueferH1::neu([0; 32])))
        .map_err(|c| (78, Code::code(c)))?;
    // step 8: the key of `h1`
    let schluessel = schluessel(sys, &konfig.schluessel_h1)?;
    // step 9: the store of contract 9
    let personen = sys
        .speicher(&konfig.personenbezug, sys.zufall(), jetzt_ms)
        .map_err(|g| (78, g))?;
    // step 10: the default of the admins; without a safe one there are no rules
    let regeln = sys
        .verwaltet_lesen(&konfig.vorgabe, &eigen, VORGABE_MAX)
        .ok()
        .and_then(|b| hoechstens(b, VORGABE_MAX))
        .and_then(|b| crate::worker_regeln_lesen(&b));
    // step 11: the lists of the chain (the chain itself is checked by `formate` next)
    kette_pruefen(sys, &konfig.protokoll, &eigen)?;
    let zustand = laden(
        &einstellungen,
        jetzt_ms,
        Box::new(PrueferH1::neu(schluessel)),
    )
    .map_err(|c| (78, Code::code(c)))?
    .mit_personen(personen)
    .mit_worker_regeln(regeln);
    Ok(Geladen { konfig, zustand })
}

/// The retention of the chain in days under Windows (contract 5, section 5.8; `protokoll.aufbewahrung_tage`, contract `regelebenen`
/// 15.1.3) from the answer of the reader of the company default (`vorgabe_leser::pruefen_oder_fehlt` at [`Orte::firmenvorgabe`]):
/// - a missing file (the list of `admin\` passed): the default 365, as without a company default under Unix;
/// - a file that is not safe or not in its form: 0, nothing is deleted (the chain stays, it does not get lost);
/// - else the value of the level `firma` in `werte` as [`crate::huelle::aufbewahrung_wert`].
#[must_use]
pub fn aufbewahrung_aus(
    gelesen: Result<
        Option<regelebenen::vorgabe::Firmenvorgabe>,
        regelebenen::vorgabe::Vorgabefehler,
    >,
) -> i64 {
    match gelesen {
        Ok(None) => regelebenen::katalog::AUFBEWAHRUNG_VORGABE,
        Ok(Some(f)) => crate::huelle::aufbewahrung_wert(
            f.werte.get(regelebenen::katalog::PROTOKOLL_AUFBEWAHRUNG),
        ),
        Err(_) => 0,
    }
}

/// The server of one pipe (16.3, point 4; section 14.1, point 3): the permissions of its kind, [`INSTANZEN`] instances,
/// [`HALLO_FRIST`], `prozess_pflicht` false (16.3, point 5), no job and no Unix place.
///
/// # Errors
/// The code of `peerkanal` for a name it does not take.
pub fn vorgabe(
    name: &str,
    erlaubt: Vec<peerkanal::Erlaubnis>,
) -> Result<ServerVorgabe, &'static str> {
    let kanal = Kennung::neu(name).map_err(|f| f.code.als_str())?;
    let mut v = ServerVorgabe::neu(kanal, erlaubt, INSTANZEN);
    v.hallo_frist = HALLO_FRIST;
    v.prozess_pflicht = false;
    v.job = None;
    v.unix = None;
    Ok(v)
}

/// The servers of the pipes of the configuration, in the order of [`ARTEN`]: one per kind with a permission; none in the start
/// form (16.3, point 1).
///
/// # Errors
/// The code of `peerkanal` (`pk.vorgabe_ungueltig`), or `konfig_ungueltig` for a SID it does not take.
pub fn vorgaben(
    k: &KonfigWindows,
) -> Result<Vec<(Aufrufer, &'static str, ServerVorgabe)>, &'static str> {
    let mut aus = Vec::new();
    for (i, (art, _, name)) in ARTEN.iter().enumerate() {
        let erlaubt = k.erlaubnisse(i)?;
        if !erlaubt.is_empty() {
            aus.push((*art, *name, vorgabe(name, erlaubt)?));
        }
    }
    Ok(aus)
}

#[cfg(test)]
mod tests;
