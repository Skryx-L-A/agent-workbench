//! Every system but Windows: each call refuses with [`Fehler::System`] (fail closed). A type whose values only Windows makes has
//! no value here, so its methods are not needed and do not exist.

use std::fs::File;
use std::net::{SocketAddr, TcpListener};
use std::path::Path;
use std::time::Instant;

use crate::{Art, Fehler, Kernabbildfehler, Sid};

/// No Windows Error Reporting to exclude from: the step refuses (fail closed).
pub(crate) fn kernabbild_abschirmen() -> Result<(), Kernabbildfehler> {
    Err(Kernabbildfehler::WerAusschluss)
}

pub(crate) fn eigene_sid() -> Result<Sid, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn eigen_oeffnen(_pfad: &Path, _art: Art, _lesen: bool) -> Result<File, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn eigen_anlegen(_pfad: &Path, _art: Art) -> Result<File, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn kanonisch(_griff: &File) -> Result<String, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn nicht_umgelenkt(_pfad: &Path, _griff: &File) -> Result<(), Fehler> {
    Err(Fehler::System)
}

pub(crate) fn nicht_umgelenkt_oeffnen(_pfad: &Path, _art: Art) -> Result<File, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn konto_sid(_konto: &str) -> Result<Sid, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn steuer_anfrage(
    _pipe: &str,
    _besitzer: &Sid,
    _anfrage: &[u8],
    _ende: Instant,
) -> Result<Vec<u8>, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn tcp_hoerer_exklusiv(_addr: SocketAddr) -> Result<TcpListener, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn fensterfreigabe(_sid: &Sid, _setzen: bool) -> Result<(), Fehler> {
    Err(Fehler::System)
}

pub(crate) fn appcontainer_sid(_name: &str) -> Result<Sid, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn profil_anlegen(_name: &str) -> Result<Sid, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn profil_loeschen(_name: &str) -> Result<(), Fehler> {
    Err(Fehler::System)
}

pub(crate) fn freigaben(
    _sid: &Sid,
    _arbeitsordner: &Path,
    _programmordner: &[&Path],
    _setzen: bool,
) -> Result<(), Fehler> {
    Err(Fehler::System)
}

pub(crate) fn im_job_starten(_befehl: &mut std::process::Command) -> Result<HilfsJob, Fehler> {
    Err(Fehler::System)
}

/// A helper process in a job of its own. Outside Windows it has no value: [`crate::im_job_starten`] refuses.
#[derive(Debug)]
pub enum HilfsJob {}

/// The client of an `AF_UNIX` stream socket. Outside Windows it has no value: [`UnixKlient::verbinden`] refuses.
#[derive(Debug)]
pub enum UnixKlient {}

impl UnixKlient {
    /// Refuses: the client exists only under Windows here (the Unix side of `lauf` has its own).
    ///
    /// # Errors
    /// Always [`Fehler::System`].
    pub fn verbinden(_pfad: &Path) -> Result<Self, Fehler> {
        Err(Fehler::System)
    }
}
