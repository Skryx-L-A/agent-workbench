//! "Lauf starten" under Windows (contract 1, "Plattformen in Fassung 1"; contract windows-einschluss, "Ablauf in „Lauf
//! starten“ unter Windows"): step 0, step 1 with the report to the core service, step 2 with the start file, then the end at
//! the first step whose Windows form is missing ([`crate::plattform::luecke`], step 3).
//!
//! The order runs against the trait [`WinSystem`]: under Windows `sys::windows::Echt` with the calls of `winsys`, in the tests a
//! stand-in. So the order, the code of every refusal and each counter probe are tested on every machine. This module holds no
//! `unsafe` and no call of the system; every call of the system goes through the trait. Later steps add their calls to the
//! trait and their order here.

use std::ffi::{OsStr, OsString};
use std::io::Read;
use std::path::Path;
use std::time::Duration;

use crate::fehler::Fehler;
use crate::plattform::{System, luecke};

/// The time limit for writing the one line of the report. The line has at most 69 bytes and the service reads the socket at
/// the end of the child, so the write does not wait for the service (derived; the contract names no limit).
pub const MELDEN_FRIST: Duration = Duration::from_secs(2);

/// Why the start file could not be opened: the refusals of the check of step 2 that the step tells apart (under Windows the
/// errors of `winsys::eigen_oeffnen` with `Art::Datei`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Oeffnen {
    /// The owner is not the own user.
    Fremd,
    /// The access list is not protected or names someone but the own user and `SYSTEM` (the counterpart of mode 0600).
    Offen,
    /// The entry is a reparse point (link, junction), the counterpart of `O_NOFOLLOW`.
    Umgelenkt,
    /// The entry is no file on a disk (a folder, a device, a pipe).
    Art,
    /// The path has no form of a local Windows path (a share, a stream, a device path).
    Form,
    /// The entry is missing.
    Fehlt,
    /// Any other error of the system.
    Os,
}

impl Oeffnen {
    /// The fault of step 2 (contract 1, table "Ablauf vor dem exec", step 2; contract windows-einschluss): every refusal of the
    /// rule is `lauf.datei_modus`, a file that cannot be opened is `lauf.datei_unlesbar`; both end with 66.
    #[must_use]
    pub fn fehler(self) -> Fehler {
        match self {
            Oeffnen::Fremd | Oeffnen::Offen | Oeffnen::Umgelenkt | Oeffnen::Art | Oeffnen::Form => {
                Fehler::DateiModus
            }
            Oeffnen::Fehlt | Oeffnen::Os => Fehler::DateiUnlesbar,
        }
    }
}

/// The connection of the report to the service.
pub trait Meldeweg {
    /// Writes `zeile` once within [`MELDEN_FRIST`]. Best effort: a service that is gone changes nothing about the code of the
    /// program.
    fn schreiben(&mut self, zeile: &[u8]);
}

/// The calls of the system the start needs under Windows. Every error is a refusal.
pub trait WinSystem {
    /// The connection of the report.
    type Klient: Meldeweg;
    /// The open start file.
    type Datei: Read;

    /// Connects to the socket of the service at `pfad` (`winsys::UnixKlient::verbinden`, which checks the parent folder of the
    /// socket first). `None` for every refusal.
    fn verbinden(&self, pfad: &Path) -> Option<Self::Klient>;

    /// Opens the start file `pfad` for reading and checks it on the open handle (`winsys::eigen_oeffnen` with `Art::Datei`): a
    /// file without redirection, owned by the own user, with a protected list that names only the own user and `SYSTEM`.
    ///
    /// # Errors
    /// The refusal as [`Oeffnen`].
    fn startdatei_oeffnen(&self, pfad: &Path) -> Result<Self::Datei, Oeffnen>;
}

/// The whole program under Windows against the system `sys`. `args` are the arguments without the program name, `namen` the
/// names of the own environment. Returns the fault that ends the start; there is no other way out yet. With `--meldung` and a
/// connection, exactly one line of the fault goes to the service; without a connection the fault is `lauf.meldung_fehlt` and
/// only the line on standard error remains (the caller writes it).
#[must_use]
pub fn lauf<S, I, N>(sys: &S, args: &[OsString], namen: I) -> Fehler
where
    S: WinSystem,
    I: IntoIterator<Item = N>,
    N: AsRef<OsStr>,
{
    // step 0, before everything else
    if crate::tls_gesetzt(namen) {
        return Fehler::TlsUmgebung;
    }
    // step 1: the arguments, before any file or connection
    let (meldung_pfad, _worker, startdatei) = match crate::aufruf::aufruf_lesen(args) {
        Ok(a) => a,
        Err(f) => return f,
    };
    // step 1: the report, the first step after the arguments
    let mut klient = match meldung_pfad {
        None => None,
        Some(p) => match sys.verbinden(p) {
            Some(k) => Some(k),
            None => return Fehler::MeldungFehlt,
        },
    };
    let fehler = pruefen(sys, Path::new(startdatei));
    // no start reaches the starter yet: every fault here is one before the start
    if let Some(k) = klient.as_mut() {
        k.schreiben(crate::meldezeile::zeile(&fehler).as_bytes());
    }
    fehler
}

/// Steps 2 and 3.
fn pruefen<S: WinSystem>(sys: &S, startdatei: &Path) -> Fehler {
    // step 2
    let _text = match startdatei_lesen(sys, startdatei) {
        Ok(t) => t,
        Err(f) => return f,
    };
    // step 3 lacks its Windows form; step 4 checks the text once step 3 is there. Fail closed: a Windows form that is there
    // one day changes `luecke`, never this fallback.
    luecke(System::Windows).unwrap_or(Fehler::Intern)
}

/// Step 2: opens the start file with the check of [`WinSystem::startdatei_oeffnen`] and reads at most
/// [`crate::START_LESEN_MAX`] bytes (a longer file is cut there and stage 1 of contract 1 refuses it).
///
/// # Errors
/// The fault of [`Oeffnen::fehler`]; `lauf.datei_unlesbar` when the file cannot be read.
pub fn startdatei_lesen<S: WinSystem>(sys: &S, pfad: &Path) -> Result<Vec<u8>, Fehler> {
    let datei = sys.startdatei_oeffnen(pfad).map_err(Oeffnen::fehler)?;
    let mut text = Vec::new();
    datei
        .take(crate::START_LESEN_MAX)
        .read_to_end(&mut text)
        .map_err(|_| Fehler::DateiUnlesbar)?;
    Ok(text)
}

#[cfg(test)]
mod tests;
