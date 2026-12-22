//! The system calls that differ between Unix and Windows (Nachtrag 25.11.2026, contract `dienst`, section 21).
//!
//! Unix: only the names of `std` and `rustix` the service used before; nothing changes there. Windows: the submodule `windows`,
//! with every `unsafe` of the crate under Windows; under macOS the submodule `macos` holds one call (`sandbox_check`, DI-L11). It declares the few Win32 calls itself (`ws2_32`, `advapi32`, `kernel32`, which
//! every Windows build of `std` links already), so the crate needs no new package. The socket under Windows is `AF_UNIX`
//! (Windows 10 and later): a file entry in the socket folder like on Unix, refused when the path exists, reachable only through
//! the access list of the folder and the entry.

#[cfg(unix)]
pub(crate) use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
#[cfg(unix)]
pub(crate) use std::os::unix::net::{UnixListener, UnixStream};

/// Reading and searching the working folder of a session (`arbeitsordner_fs.rs`; under Windows refused, `windows.rs`).
#[cfg(unix)]
pub(crate) use crate::arbeitsordner_fs::{inhalt_suchen, ordner_lesen};

/// The open socket folder: every removal below it goes through it (`loeschen.rs`).
#[cfg(unix)]
pub(crate) type Ordner = OwnedFd;

/// The number of the effective user (Unix). Under Windows the owner is a SID, which `windows::eigene_sid` reads; the number is 0.
#[cfg(unix)]
pub(crate) fn euid() -> u32 {
    rustix::process::geteuid().as_raw()
}

/// A path of the argv of `lauf` (section 18 point 2) as the service made it: under Unix it is absolute already. Windows: `windows.rs`.
#[cfg(unix)]
pub(crate) fn lauf_pfad(pfad: &std::path::Path) -> String {
    pfad.to_string_lossy().into_owned()
}

/// Unix has no enclosure of the child of `kind` (`kind.einschluss`, section 21a point 5): a start file that asks for one is refused.
#[cfg(unix)]
pub(crate) const EINSCHLUSS: bool = false;

/// Nachtrag 21g: only Windows asks `SystemRoot` in the environment of a child; under Unix every environment is good and nothing
/// changes.
#[cfg(unix)]
pub(crate) fn systemroot_gut(_env: &[(String, String)]) -> bool {
    true
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod windows;

/// macOS: the sandbox of the other side of the local way (DI-L11 point 5), the one call of the crate under Unix that needs `unsafe`.
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod macos;

#[cfg(target_os = "macos")]
pub(crate) use macos::einschluss as sandbox_einschluss;
#[cfg(all(test, target_os = "macos"))]
pub(crate) use macos::sandkasten;
/// macOS: the processes of the system and the question for the mark of a run, for the watch (`waechter.rs`).
#[cfg(target_os = "macos")]
pub(crate) use macos::{Prozessblick, alle_pids, prozess, schreiben_erlaubt};

// Windows (decision of 25.11.2026): every line of Windows code of the crate stands in `windows.rs`, which the mutation gate leaves
// out; the other modules only call what is named here (checked by `tests/sys_regel.rs`).
#[cfg(windows)]
pub(crate) use windows::projekt_von;
/// The start file with `DI1a` under Windows (`startdatei.rs`).
#[cfg(windows)]
pub(crate) use windows::startdatei_lesen;
#[cfg(all(test, windows))]
pub(crate) use windows::stelle_standort::{
    StelleOrdner, stelle_fremd, stelle_ich, stelle_ort, stelle_server,
};
#[cfg(windows)]
pub(crate) use windows::{
    AsFd, BorrowedFd, JobStand, Ordner, OwnedFd, UnixListener, UnixStream, alte_zielliste_raeumen,
    alter_socketordner_raeumen, arbeitskopie_anwenden, dll_suche_haerten, eintrag_durchsuchbar,
    euid, gegenseite_gut, gleiche_datei, gruppe_beenden, inhalt_suchen, job_schliessen,
    kernabbild_abschirmen, kind_argv, kind_beenden, kind_mit_job, kind_nochmal_beenden,
    kinder_beenden, lauf_pfad, laufen, lokal_einschluss, lokal_erlaubnis, lokal_konto, lokal_ort,
    marker_lesen, meldung_binden, mit_job, nanosekunden, ordner_anlegen, ordner_lesen,
    ordner_oeffnen, programm_urteil, sitzung_mit_job, socket_binden, systemroot_gut, zufall_16,
};
#[cfg(windows)]
pub(crate) use windows::{
    EINSCHLUSS, einschluss_ende, einschluss_merken, jobs_nach_starterende, starter,
};
#[cfg(windows)]
pub use windows::{Signale, signale_anmelden};
#[cfg(all(windows, feature = "pruefbau"))]
pub(crate) use windows::{
    laufkind, mitschrift_eingabe, mitschrift_ereignisse, mitschrift_groesse, modus_von, ohne_exe,
    pfad_text, signal_an_sich, stty, symlink,
};

#[cfg(windows)]
pub(crate) use windows::{gespraeche_entfernen, gespraeche_ort_pruefen};

/// DI-L11 point 4 under Windows: the identifier of an account of the Firmenvorgabe and the own account (`firmenvorgabe.rs`,
/// `arbeitskopie.rs`).
#[cfg(windows)]
pub(crate) use windows::{eigenes_konto, konto_kennung};

/// The fixed call `wb-dienst.exe --startdatei-der-person` (`lib.rs`).
#[cfg(windows)]
pub(crate) use windows::person_aufruf;
