//! The start of the anchor service (section 8.2): steps 0 to 6, fail closed, each break with one code and one exit.

use std::ffi::OsString;

use crate::codes::Code;
use crate::orte;
use crate::rechte::dienst_eigen;
use crate::stamm::{self, Ablage, Stamm};

/// What the start needs from its platform besides the root file.
pub trait Plattform: Ablage {
    /// Shields the process from a core image (step 0); false if that is not possible.
    fn kernabbild_abschirmen(&mut self) -> bool;
    /// The account the process runs under (step 4).
    fn eigenes_konto(&self) -> String;
    /// Creates the endpoint exclusively (step 6); false if it exists already.
    fn endpunkt_anlegen(&mut self) -> bool;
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
    let rechte = p
        .rechte(orte::schluessel(p.system()))
        .ok_or(Code::SchluesselRechte)?;
    if !dienst_eigen(&rechte, &stamm.anker_konto) {
        return Err(Code::SchluesselRechte);
    }
    if !p.endpunkt_anlegen() {
        return Err(Code::EndpunktBelegt);
    }
    Ok(stamm)
}
