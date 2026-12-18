//! Every system but Windows: each call refuses with [`Fehler::System`] (fail closed). A type whose values only Windows makes has
//! no value here, so its methods are not needed and do not exist.

use std::fs::File;
use std::net::{SocketAddr, TcpListener};
use std::path::Path;
use std::time::Instant;

use crate::{Art, Fehler, Kernabbildfehler, Sid};

/// No CNG: no throw-away CA (fail closed).
pub(crate) fn wegwerf_ca(_teile: &crate::ca::Teile<'_>) -> Result<crate::ca::WegwerfCa, Fehler> {
    Err(Fehler::System)
}

/// No CNG: no sha256 of a stream (fail closed).
pub(crate) fn sha256_strom(_quelle: &mut dyn std::io::Read, _max: u64) -> Result<[u8; 32], Fehler> {
    Err(Fehler::System)
}

/// No Windows Error Reporting to exclude from: the step refuses (fail closed).
pub(crate) fn kernabbild_abschirmen() -> Result<(), Kernabbildfehler> {
    Err(Kernabbildfehler::WerAusschluss)
}

/// No Windows Error Reporting: the exclusion fails (fail closed).
pub(crate) fn wer_ausschliessen() -> bool {
    false
}

/// No registry: the value is missing, `ERROR_FILE_NOT_FOUND` (fail closed).
pub(crate) fn localdumps_lesen() -> Result<(u32, Vec<u8>), u32> {
    Err(2)
}

pub(crate) fn verwaltet_oeffnen(_pfad: &Path, _art: Art, _leser: &Sid) -> Result<File, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn ungefolgt_oeffnen(_pfad: &Path, _art: Art) -> Result<File, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn verwaltet_oeffnen_leser(
    _pfad: &Path,
    _art: Art,
    _leser: &[Sid],
) -> Result<File, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn verwaltet_lesen_genau(
    _pfad: &Path,
    _leser: &[Sid],
    _hoechstens: u64,
) -> Result<Vec<u8>, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn verwaltet_ersetzen(
    _pfad: &Path,
    _leser: &[Sid],
    _alt: &[u8],
    _neu: &[u8],
) -> Result<bool, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn dienst_zustand(_name: &str) -> Result<crate::Dienstzustand, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn dienst_anhalten(_name: &str) -> Result<(), Fehler> {
    Err(Fehler::System)
}

pub(crate) fn dienst_starten(_name: &str) -> Result<(), Fehler> {
    Err(Fehler::System)
}

pub(crate) fn eltern_oeffnen(_pfad: &Path) -> Result<File, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn verwaltet_anlegen_mit_leser(
    _pfad: &Path,
    _art: Art,
    _leser: &Sid,
) -> Result<File, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn erhoeht() -> Result<bool, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn konto_person(_konto: &str) -> Result<Sid, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn sid_person(_sid: &Sid) -> Result<(), Fehler> {
    Err(Fehler::System)
}

pub(crate) fn programmdaten() -> Result<std::path::PathBuf, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn profilordner() -> Result<std::path::PathBuf, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn profil_von(_sid: &Sid) -> Result<std::path::PathBuf, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn windows_ordner() -> Result<std::path::PathBuf, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn programme_ordner() -> Result<std::path::PathBuf, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn programmdaten_shell(_weg: crate::ShellWeg) -> Result<std::path::PathBuf, Fehler> {
    Err(Fehler::System)
}

/// No upper-case table of Windows: never equal (fail closed).
pub(crate) fn gleich_ordinal(_a: &str, _b: &str) -> bool {
    false
}

pub(crate) fn ordner_oeffnen(_pfad: &Path) -> Result<File, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn global_ordner_oeffnen(_name: &str) -> Result<File, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn systemlaufwerk_eigen() -> Result<bool, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn eigene_sid() -> Result<Sid, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn schreibbar(
    _pfad: &Path,
    _konto: &Sid,
    _container: Option<&Sid>,
    _oben: bool,
) -> Result<bool, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn eigen_oeffnen(_pfad: &Path, _art: Art, _lesen: bool) -> Result<File, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn eigen_anlegen(_pfad: &Path, _art: Art) -> Result<File, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn eigen_anlegen_mit_leser(
    _pfad: &Path,
    _art: Art,
    _leser: &Sid,
) -> Result<File, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn eigen_anlegen_mit_unterordnern(_pfad: &Path, _leser: &Sid) -> Result<File, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn eigen_anlegen_mit_schreiber(_pfad: &Path, _leser: &Sid) -> Result<File, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn eigen_oeffnen_mit_leser(
    _pfad: &Path,
    _art: Art,
    _mit_inhalt: bool,
    _leser: &Sid,
) -> Result<File, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn fremd_oeffnen(_pfad: &Path, _art: Art, _besitzer: &Sid) -> Result<File, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn fremd_lesen(
    _pfad: &Path,
    _besitzer: &Sid,
    _hoechstens: u64,
) -> Result<Vec<u8>, Fehler> {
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

/// No registry: no value (fail closed).
pub(crate) fn registry_roh(
    _schluessel: &str,
    _name: &str,
) -> Result<Option<(u32, String)>, Fehler> {
    Err(Fehler::System)
}

/// No registry: no descriptor (fail closed).
pub(crate) fn registry_deskriptor(_schluessel: &str) -> Result<crate::Deskriptor, Fehler> {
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
    _leseordner: &[&Path],
    _setzen: bool,
) -> Result<(), Fehler> {
    Err(Fehler::System)
}

pub(crate) fn zertifikatspeicher(_sid: &Sid, _setzen: bool) -> Result<(), Fehler> {
    Err(Fehler::System)
}

pub(crate) fn ordner_freigabe(
    _pfad: &Path,
    _sid: &Sid,
    _f: crate::freigabe::Freigabe,
    _setzen: bool,
) -> Result<(), Fehler> {
    Err(Fehler::System)
}

pub(crate) fn installer_freigaben(_setzen: bool) -> Result<(), Fehler> {
    Err(Fehler::System)
}

pub(crate) fn wurzel_eltern(
    _wurzeln: &[&str],
    _profil: &str,
) -> Result<Vec<(String, bool)>, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn faehigkeit_sid(_name: &str) -> Result<Sid, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn containerordner(_sid: &Sid) -> Result<std::path::PathBuf, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn im_job_starten(_befehl: &mut std::process::Command) -> Result<HilfsJob, Fehler> {
    Err(Fehler::System)
}

/// A helper process in a job of its own. Outside Windows it has no value: [`crate::im_job_starten`] refuses.
#[derive(Debug)]
pub enum HilfsJob {}

pub(crate) fn im_job_starten_mit_kanal(
    _argv: &[String],
    _ordner: &Path,
    _umgebung: &[(String, String)],
    _variable: &str,
    _wert: &[u8],
) -> Result<KanalJob, Fehler> {
    Err(Fehler::System)
}

/// A process with a channel in a job of its own. Outside Windows it has no value: [`crate::im_job_starten_mit_kanal`] refuses.
#[derive(Debug)]
pub enum KanalJob {}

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

// ---- Part D: the sign-in under Windows ------------------------------------------------------------------------------------------

pub(crate) fn lokale_appdaten() -> Result<std::path::PathBuf, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn besessen_loeschen(_pfad: &Path) -> Result<(), Fehler> {
    Err(Fehler::System)
}

pub(crate) fn eigen_loeschen(_pfad: &Path) -> Result<(), Fehler> {
    Err(Fehler::System)
}

/// No process of Windows to ask: unclear.
pub(crate) fn prozess_lebt(_pid: u32) -> Option<bool> {
    None
}

pub(crate) fn konsolenereignisse_fangen() -> Result<(), Fehler> {
    Err(Fehler::System)
}

/// No console events: none came.
pub(crate) fn konsolenereignis() -> Option<u32> {
    None
}

pub(crate) fn protokoll_anlegen(_pfad: &Path, _person: &Sid) -> Result<File, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn protokoll_oeffnen(_pfad: &Path, _person: &Sid) -> Result<File, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn link_zahl(_datei: &File) -> Result<u32, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn protokoll_datei_anlegen(
    _ordner: &File,
    _ordnerpfad: &Path,
    _name: &str,
    _zugriff: crate::Zugriff,
) -> Result<File, Fehler> {
    Err(Fehler::System)
}

pub(crate) fn protokoll_datei_oeffnen(
    _ordnerpfad: &Path,
    _name: &str,
    _zugriff: crate::Zugriff,
) -> Result<File, Fehler> {
    Err(Fehler::System)
}

/// No setting "Make text bigger" of Windows.
pub(crate) fn textgroesse() -> Result<u32, Fehler> {
    Err(Fehler::System)
}

/// No console of Windows: 0, the value of a failed call.
pub(crate) fn konsole_prozesse() -> u32 {
    0
}

/// No message window of Windows (fail closed).
pub(crate) fn meldungsfenster(_titel: &str, _text: &str) -> Result<(), Fehler> {
    Err(Fehler::System)
}

pub(crate) fn eigen_verschieben(_quelle: &Path, _ziel: &Path) -> Result<(), Fehler> {
    Err(Fehler::System)
}

pub(crate) fn eigen_baum_freigeben(_pfad: &Path, _schreiber: Option<&Sid>) -> Result<(), Fehler> {
    Err(Fehler::System)
}

pub(crate) fn eigen_umbenennen(_ordner: &File, _alt: &Path, _neu: &str) -> Result<(), Fehler> {
    Err(Fehler::System)
}

pub(crate) fn prozess_konto() -> Result<(Sid, Option<Sid>), Fehler> {
    Err(Fehler::System)
}

pub(crate) fn schreibbar_fuer_prozess(
    _pfad: &Path,
    _person: &Sid,
    _container: Option<&Sid>,
    _oben: bool,
) -> Result<bool, Fehler> {
    Err(Fehler::System)
}
