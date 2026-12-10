//! The start of the anchor service (section 8.2): steps 0 to 6, fail closed, each break with one code and one exit.
//!
//! Step 5 checks the three stores of the service (section 3.2): key store and state after R-DIENST (folders exactly
//! 0700, files exactly 0600 under Linux and macOS), the chain with the rule that only the service writes (folders 0700
//! or 0755, files 0600 or 0644). Every file and folder below a store is checked too, without its ancestors (those are
//! the store and the folders checked before them).

use std::ffi::OsString;

use crate::codes::Code;
use crate::orte::{self, System};
use crate::rechte::{Rechte, dienst_eigen, dienst_schreibt};
use crate::stamm::{self, Ablage, Stamm};

/// One file or folder below a store of the service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Eintrag {
    /// The path, as [`Ablage::rechte`] and [`Plattform::modus`] take it.
    pub pfad: String,
    /// A folder (else a file or anything else).
    pub ordner: bool,
}

/// What the start needs from its platform besides the root file.
pub trait Plattform: Ablage {
    /// Shields the process from a core image (step 0); false if that is not possible.
    fn kernabbild_abschirmen(&mut self) -> bool;
    /// The account the process runs under (step 4).
    fn eigenes_konto(&self) -> String;
    /// Creates the endpoint exclusively (step 6); false if it exists already.
    fn endpunkt_anlegen(&mut self) -> bool;
    /// The mode bits (`st_mode & 0o7777`) of `pfad`, measured without following a link; `None` if they cannot be
    /// measured. Asked under Linux and macOS only.
    fn modus(&self, pfad: &str) -> Option<u32>;
    /// Every file and folder below the folder `ordner`, at any depth; `None` if the folder cannot be read.
    fn eintraege(&self, ordner: &str) -> Option<Vec<Eintrag>>;
}

/// The rule of one store.
#[derive(Clone, Copy)]
enum Regel {
    /// R-DIENST: only the service reads and writes.
    Dienst,
    /// The chain: only the service writes, anyone reads.
    Kette,
}

impl Regel {
    fn rechte(self, r: &Rechte, konto: &str) -> bool {
        match self {
            Regel::Dienst => dienst_eigen(r, konto),
            Regel::Kette => dienst_schreibt(r, konto),
        }
    }

    fn modus(self, m: u32, ordner: bool) -> bool {
        match (self, ordner) {
            (Regel::Dienst, true) => m == 0o700,
            (Regel::Dienst, false) => m == 0o600,
            (Regel::Kette, true) => m == 0o700 || m == 0o755,
            (Regel::Kette, false) => m == 0o600 || m == 0o644,
        }
    }
}

/// The store `ort` and everything below it after `regel`.
fn ablage_ok(p: &dyn Plattform, ort: &str, konto: &str, regel: Regel) -> bool {
    let unix = p.system() != System::Windows;
    let modus_ok =
        |pfad: &str, ordner: bool| !unix || p.modus(pfad).is_some_and(|m| regel.modus(m, ordner));
    let Some(r) = p.rechte(ort) else {
        return false;
    };
    if !regel.rechte(&r, konto) || !modus_ok(ort, true) {
        return false;
    }
    let Some(eintraege) = p.eintraege(ort) else {
        return false;
    };
    eintraege.iter().all(|e| {
        p.rechte(&e.pfad).is_some_and(|r| {
            // the ancestors of an entry are the store and the folders checked here
            let r = Rechte {
                vorfahren_ok: true,
                ..r
            };
            regel.rechte(&r, konto)
        }) && modus_ok(&e.pfad, e.ordner)
    })
}

/// Steps 0 to 6. `Ok` with the root file means "ready"; `Err` names the code (its exit is [`Code::programm_exit`]).
///
/// # Errors
/// The code of the first broken step.
pub fn start(p: &mut dyn Plattform, argumente: &[OsString]) -> Result<Stamm, Code> {
    if !p.kernabbild_abschirmen() {
        return Err(Code::Kernabbild);
    }
    if !argumente.is_empty() {
        return Err(Code::Aufruf);
    }
    let stamm = stamm::laden(&*p)?;
    if p.eigenes_konto() != stamm.anker_konto {
        return Err(Code::Konto);
    }
    let s = p.system();
    let konto = stamm.anker_konto.as_str();
    if !ablage_ok(&*p, orte::schluessel(s), konto, Regel::Dienst) {
        return Err(Code::SchluesselRechte);
    }
    let zustand = ablage_ok(&*p, orte::zustand(s), konto, Regel::Dienst);
    if !zustand || !ablage_ok(&*p, orte::protokoll(s), konto, Regel::Kette) {
        return Err(Code::AblageRechte);
    }
    if !p.endpunkt_anlegen() {
        return Err(Code::EndpunktBelegt);
    }
    Ok(stamm)
}
