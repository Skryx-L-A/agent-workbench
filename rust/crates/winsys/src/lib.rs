//! The Windows forms of the checks and calls of the starter "Lauf starten" (contract 1, `rust/spec/start/README.md`, and
//! contract windows-einschluss, `rust/spec/windows-einschluss/README.md`).
//!
//! Part A, the counterparts of the Unix checks of contract 1:
//! - [`eigen_oeffnen`]: an own file or folder, checked on the open handle (steps 2, 5a and 5d: "own, 0600/0700").
//! - [`eigen_anlegen`]: a new file or folder with exactly the own list (the counterpart of `O_CREAT | O_EXCL` with 0600 and
//!   `mkdir` with 0700).
//! - [`eigen_anlegen_mit_leser`], [`eigen_oeffnen_mit_leser`] and [`leser_urteil`]: an own file or folder with one reader that
//!   only reads (holder contract, section 2.2a, "Rechte der Modellliste"), and the judgement of the reader over its list.
//! - [`fremd_oeffnen`] and [`fremd_lesen`]: the side of that reader, who opens such an entry of a service, judges it at the handle
//!   and reads at most a given number of bytes.
//! - [`verwaltet_anlegen_mit_leser`], [`erhoeht`], [`konto_person`] and [`sid_person`]: an entry kept by the administrators for
//!   one person, made by an elevated program, which [`verwaltet_oeffnen`] takes (the run folder of a person that the program `wb`
//!   makes).
//! - [`verwaltet_lesen_genau`], [`verwaltet_ersetzen`], [`dienst_zustand`], [`dienst_anhalten`] and [`dienst_starten`]: `halter.json`
//!   read and replaced with exactly the list of the setup, and the restart of its two services (the program `wb`, package contract,
//!   section "Halter einrichten").
//! - [`ungefolgt_oeffnen`] and [`deskriptor`]: an entry opened on the way of [`verwaltet_oeffnen`] without its judgement of owner
//!   and list, and its owner and list read as values, for a caller that judges them itself (decision of the orchestrator,
//!   11.12.2026: the templates below the product folder inherit their list).
//! - [`kanonisch`], [`nicht_umgelenkt`] and [`nicht_umgelenkt_oeffnen`]: the canonical path of an open handle and the check that a
//!   path is not redirected (stages 10 to 13 of the inclusion file, step 6b).
//! - [`ordner_oeffnen`]: a folder opened with links followed and without the check "not redirected" (step 5; the caller checks
//!   [`nicht_umgelenkt`] on the handle), and [`pfad_gleich_ordinal`]: the comparison that decides an acceptance (step 6b).
//! - [`programmdaten`], [`profilordner`], [`windows_ordner`], [`programme_ordner`] and [`lokale_appdaten`]: known folders as the
//!   system names them, never from the environment of the process (stages 10 and 11 of the inclusion file; decision of the
//!   orchestrator, 02.12.2026). Each one says how it gets there; `SHGetKnownFolderPath` alone follows `%SystemDrive%` for
//!   `%ProgramData%` (measured in a VM, 02.12.2026).
//! - [`profil_von`]: the profile folder of another person by the SID, for the elevated program `wb` (decision of the orchestrator,
//!   11.12.2026), from `ProfileImagePath` of the registry, without reparse points and canonical.
//! - [`global_ordner_oeffnen`] and [`systemlaufwerk_eigen`]: a known folder opened by its text through the global DOS devices
//!   (`\GLOBAL??`), never through those of the logon session, for its final path (stage 11 and step 6b); and whether the session
//!   has an own target for the drive of the system (decision of the orchestrator, 02.12.2026, condition 2).
//! - The volume check: every way below the level `%ProgramData%\agent-workbench` ([`eltern_oeffnen`], [`verwaltet_oeffnen`],
//!   [`verwaltet_anlegen_mit_leser`], [`fremd_oeffnen`], [`fremd_lesen`]) checks at the open handle that the entry lies on the
//!   volume of the folder of Windows ([`Fehler::Volume`]). That volume comes from `\SystemRoot`, opened by its NT name, never
//!   from a drive letter: a person can move a drive letter of the own logon session with `DefineDosDevice` (decision of the
//!   orchestrator, 02.12.2026, condition 2). alt: from the folder of Windows opened by its path `C:\WINDOWS`.
//! - [`UnixKlient`]: the client of an `AF_UNIX` socket (the counterpart of `--meldung`; the server is bound by the service). It
//!   connects only when the parent folder of the socket is an own folder like 0700 that is not redirected.
//!
//! Part B, steps 6c and 6d and the lifetime of the search process:
//! - [`konto_sid`], [`steuer_anfrage`] and [`steuer_anfrage_mit_frist`]: one line to the control pipe and one line back, after
//!   the check of the owner of the pipe instance (step 6c), within 3 s or the time limit of the caller.
//! - [`ordner_schluessel`], [`ordner_schluessel_von`], [`appcontainer_name`], [`appcontainer_sid`], [`profil_anlegen`], [`profil_loeschen`]: the app container
//!   of a project (step 6d).
//! - [`freigaben_setzen`] and [`freigaben_entfernen`]: the grants of a project on all three chains (step 6d; the counterpart for
//!   `einschluss-loeschen`), with the certificate stores of the person; the program folders and the parents only their chains need are checked, never written; [`installer_freigaben_setzen`] and [`installer_freigaben_entfernen`] for `C:\` and `C:\Users`;
//!   [`faehigkeit_sid`] and [`containerordner`].
//! - [`fensterfreigabe_setzen`] and [`fensterfreigabe_entfernen`]: `READ_CONTROL` per SID on the window station and the desktop
//!   of this process (addendum "Vorprobe V1", point 3; whether `WinSta0` needs it is OPEN 1 of the contract).
//! - [`tcp_hoerer_exklusiv`]: a TCP listener on loopback with `SO_EXCLUSIVEADDRUSE` (the session ports of the forwarders).
//! - [`im_job_starten`] and [`HilfsJob`]: a helper process in a job of its own with `KILL_ON_JOB_CLOSE`.
//! - [`im_job_starten_mit_kanal`] and [`KanalJob`]: the same with the read end of a pipe that holds a value, and a list of exactly the
//!   handles the process inherits.
//!
//! - [`wegwerf_ca`]: the throw-away CA of a cloud session, an ephemeral P-256 key pair of CNG and the certificate of [`ca`]
//!   (contract `modellweg`, 17a.10; decision of the orchestrator, 11.12.2026).
//! - [`sha256_strom`]: the sha256 of a stream through CNG, piece by piece (the program of `opencode` before each start; decision of
//!   the orchestrator, 13.12.2026).
//!
//! Part C, the core image step of a program that holds a secret (contract windows-einschluss, point "Kernabbild unter Windows"):
//! - [`kernabbild_abschirmen`] with the reasons of [`Kernabbildfehler`], the same codes as in `wb-dienst` and `wb-bruecke`.
//!
//! Every function is built on every system. Outside Windows each one returns [`Fehler::System`] (fail closed); the types whose
//! values only Windows makes have no value there. The checks that need no Win32 (reading an access list, the form of a path,
//! the comparison "not redirected") are pure functions outside `sys` and are tested on every system. Every `unsafe` of the
//! crate stands under `src/sys/`, in the files `windows.rs`, `cng.rs`, `meldung.rs`, `beschreibung.rs`, `umgebung.rs`,
//! `ladeconfig.rs` and `nullen.rs` (decision E3 of the plan "lauf unter Windows"; `cng.rs` and `nullen.rs` by decision of the
//! orchestrator, 11.12.2026; `meldung.rs` by decision of the owner of the contract, 12.12.2026); `unsafe_code` is `deny`
//! everywhere else.
//!
//! Every error refuses. No call falls back to a weaker check, and no error text names a path or a SID.

#![deny(unsafe_code)]

// Part D (the sign-in under Windows): the pure decisions of the delete of a tree and of a living process.
#[cfg_attr(not(windows), allow(dead_code))]
mod aufraeumen;
#[cfg_attr(not(windows), allow(dead_code))]
mod befehl;
pub mod ca;
mod deskriptor;
#[cfg_attr(not(windows), allow(dead_code))]
mod dienste;
mod fehler;
// The pure checks are used by `sys::windows` only; elsewhere their tests use them.
#[cfg_attr(not(windows), allow(dead_code))]
mod freigabe;
#[cfg_attr(not(windows), allow(dead_code))]
mod fremd;
pub mod gitordner;
#[cfg_attr(not(windows), allow(dead_code))]
mod job;
#[cfg_attr(not(windows), allow(dead_code))]
mod kernabbild;
#[cfg_attr(not(windows), allow(dead_code))]
mod leser;
#[cfg_attr(not(windows), allow(dead_code))]
mod liste;
#[cfg_attr(not(windows), allow(dead_code))]
mod name;
#[cfg_attr(not(windows), allow(dead_code))]
mod netz;
#[cfg_attr(not(windows), allow(dead_code))]
mod ort;
#[cfg_attr(not(windows), allow(dead_code))]
mod pfad;
#[cfg_attr(not(windows), allow(dead_code))]
mod profil;
pub mod regel;
// The mask of the rights to write an entry (contract export-tor, 13.4): used by `sys::windows` only; elsewhere its tests use it.
#[cfg_attr(
    not(windows),
    allow(
        dead_code,
        reason = "used by sys::windows only; its tests run on every system"
    )
)]
mod schreibrecht;
mod sid;
#[cfg_attr(not(windows), allow(dead_code))]
mod signal;
#[cfg_attr(not(windows), allow(dead_code))]
mod sperre;
mod sys;
#[cfg_attr(not(windows), allow(dead_code))]
mod verwaltet;
#[cfg_attr(not(windows), allow(dead_code))]
mod zeile;
#[cfg_attr(not(windows), allow(dead_code))]
mod zeit;
// The pure part of the grants on the certificate stores of the person: used by `sys::windows` only; elsewhere its tests use it.
#[cfg_attr(not(windows), allow(dead_code))]
mod zertspeicher;

use std::fs::File;
use std::net::{SocketAddr, TcpListener};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

pub use deskriptor::{Ace, Deskriptor};
pub use dienste::Dienstzustand;
pub use fehler::Fehler;
pub use kernabbild::{
    DUMPCOUNT, KERNABBILD_EXIT, Kernabbildfehler, LOCALDUMPS, REG_DWORD, dumpcount_urteil,
    localdumps_schluessel,
};
pub use liste::{Art, verwaltet_oeffnen_leser};
pub use name::{appcontainer_name, ordner_schluessel};
pub use pfad::windows_pfad;
pub use schreibrecht::{SCHREIBEN_EINTRAG, SCHREIBEN_OBEN};
pub use sid::Sid;
pub use sys::beschreibung::beschreibung_von;
pub use sys::ladeconfig;
#[cfg(windows)]
pub use sys::prozess_signalisiert;
pub use sys::umgebung::umgebung_entfernen;

/// The sha256 of what `quelle` gives, at most `max` bytes, as 64 lower-case hex digits: read in pieces of 1 MiB into a buffer of
/// its own and hashed piece by piece by CNG (`BCryptHashData` on the pseudo handle of SHA-256), so the content never stands in
/// memory as a whole (decision of the orchestrator, 13.12.2026: the program of `opencode`, about 200 MB, before each start). The
/// caller hands over a file it opened and keeps open, so the file it checks is the file it holds.
///
/// # Errors
/// [`Fehler::ZuLang`] when `quelle` gives more than `max` bytes; [`Fehler::Os`] with the status of CNG or the error number of a
/// read; [`Fehler::System`] outside Windows.
pub fn sha256_strom(quelle: &mut impl std::io::Read, max: u64) -> Result<String, Fehler> {
    let digest = sys::sha256_strom(quelle, max)?;
    let mut hex = String::with_capacity(64);
    for b in digest {
        hex.push(char::from(b"0123456789abcdef"[usize::from(b >> 4)]));
        hex.push(char::from(b"0123456789abcdef"[usize::from(b & 15)]));
    }
    Ok(hex)
}

/// Overwrites every byte of `puffer` with 0 so that the compiler keeps the writes (one volatile write per byte, then a compiler
/// fence): for a secret before its buffer is freed. Built on every system.
pub fn nullen(puffer: &mut [u8]) {
    sys::nullen(puffer);
}
pub use sys::{HilfsJob, KanalJob, UnixKlient};
pub use zeile::{PLATTFORM_KONTO, STEUER_PIPE, ZEILE_MAX};

/// Win32 values for opening a file through `std::os::windows::fs::OpenOptionsExt` in a crate that depends on `winsys` but not on
/// `windows-sys` (decision of the orchestrator, 04.12.2026: the reader of the company default takes them from here). Re-exported
/// unchanged from `windows-sys`; no function, no `unsafe`.
#[cfg(windows)]
pub mod konst {
    pub use windows_sys::Win32::Storage::FileSystem::{
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES,
        FILE_SHARE_READ, SECURITY_IDENTIFICATION, SYNCHRONIZE,
    };

    #[cfg(test)]
    mod tests {
        /// The values the reader of the company default relied on as literals before.
        #[test]
        fn die_werte_sind_die_von_win32() {
            assert_eq!(super::FILE_READ_ATTRIBUTES, 0x0000_0080);
            assert_eq!(super::SYNCHRONIZE, 0x0010_0000);
            assert_eq!(super::FILE_SHARE_READ, 0x0000_0001);
            assert_eq!(super::FILE_FLAG_BACKUP_SEMANTICS, 0x0200_0000);
            assert_eq!(super::FILE_FLAG_OPEN_REPARSE_POINT, 0x0020_0000);
            assert_eq!(super::SECURITY_IDENTIFICATION, 0x0001_0000);
        }
    }
}

/// The core image step of a program that holds a secret (contract windows-einschluss, point "Kernabbild unter Windows", promise
/// W15; decision of the orchestrator E5, 01.12.2026). First `WerAddExcludedApplication(<file name of the own program>, FALSE)`: the
/// key of the person, no administrator; `wer.dll` comes from `System32` only. Then it reads
/// `HKLM\` [`LOCALDUMPS`] `<file name of the own program>`: the value [`DUMPCOUNT`] must be `REG_DWORD` 0 (the installer sets the
/// key). Nothing is written to `HKEY_LOCAL_MACHINE`. The caller ends its start with [`KERNABBILD_EXIT`] on an error, before it reads
/// any secret.
///
/// # Errors
/// [`Kernabbildfehler::WerAusschluss`] outside Windows and when the exclusion fails; [`Kernabbildfehler::LocaldumpsFehlt`],
/// [`Kernabbildfehler::LocaldumpsTyp`] or [`Kernabbildfehler::LocaldumpsWert`] for the key.
pub fn kernabbild_abschirmen() -> Result<(), Kernabbildfehler> {
    sys::kernabbild_abschirmen()
}

/// The first part of [`kernabbild_abschirmen`] alone: `WerAddExcludedApplication(<file name of the own program>, FALSE)` with
/// `wer.dll` from `System32` only. `true` when the call succeeded; `false` when the name, the library, the function or the call
/// failed, and always outside Windows (fail closed). For a caller that runs the two parts one by one (the switches of a test build);
/// [`kernabbild_abschirmen`] stays the one call of a delivered program.
#[must_use]
pub fn wer_ausschliessen() -> bool {
    sys::wer_ausschliessen()
}

/// The second part of [`kernabbild_abschirmen`] alone: the value [`DUMPCOUNT`] of `HKLM\` [`LOCALDUMPS`] `<file name of the own
/// program>` as read, its type and at most 16 of its bytes. [`dumpcount_urteil`] judges what was read; only `REG_DWORD` 0 passes.
///
/// # Errors
/// The Win32 error of the reading; a missing key or value, a name that cannot be read and every system but Windows give 2
/// (`ERROR_FILE_NOT_FOUND`), which [`dumpcount_urteil`] judges as [`Kernabbildfehler::LocaldumpsFehlt`] (fail closed).
pub fn localdumps_lesen() -> Result<(u32, Vec<u8>), u32> {
    sys::localdumps_lesen()
}

/// The setting "Make text bigger" of the person (Settings, Accessibility, Text size): the value `TextScaleFactor` of
/// `HKEY_CURRENT_USER\Software\Microsoft\Accessibility`, a `REG_DWORD` in percent (Windows offers 100 to 225). Only read,
/// never written; the caller checks the range. For the text size of the app window (contract `seite`, OF14).
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Fehlt`] when the key or the value is missing (the setting was never changed);
/// [`Fehler::Os`] with the Win32 code for every other failure, also for a value of another type or size.
pub fn textgroesse() -> Result<u32, Fehler> {
    sys::textgroesse()
}

/// The folder `%ProgramData%` of this machine, never from the environment of the process (decision of the orchestrator,
/// 02.12.2026). The raw value `ProgramData` of `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList` is read without
/// expansion (`REG_EXPAND_SZ` or `REG_SZ`); only `%SystemDrive%` in it is replaced by the drive of [`windows_ordner`], and a fixed
/// path counts only on that drive. Every other value ends fail closed. The path has the form of [`windows_pfad`].
///
/// alt: `SHGetKnownFolderPath(FOLDERID_ProgramData)`, "never from the environment"; measured in a VM (02.12.2026), that call
/// follows `%SystemDrive%` of the process (`SystemDrive=W:` gave `W:\ProgramData`, an empty one `0x80070003`).
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Fehlt`] or [`Fehler::Os`] when the value cannot be read; [`Fehler::Form`] for a
/// value of another form or type, and for a Windows folder without a drive.
pub fn programmdaten() -> Result<std::path::PathBuf, Fehler> {
    sys::programmdaten()
}

/// The profile folder of the user of this process as the system names it (`SHGetKnownFolderPath(FOLDERID_Profile)` for the user of
/// the process), never from the variable `USERPROFILE`. Measured in a VM (02.12.2026): the result stays the same with
/// `USERPROFILE`, `SystemDrive`, `ProgramData` and `ALLUSERSPROFILE` changed and with an empty environment. The path has the form
/// of [`windows_pfad`].
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Os`] with the `HRESULT`; [`Fehler::Form`] for a path without that form.
pub fn profilordner() -> Result<std::path::PathBuf, Fehler> {
    sys::profilordner()
}

/// The profile folder of the account `sid` on this machine, for an elevated program that does not run as that account (the
/// program `wb` writes `lauf.json` for each person with paths below `<LocalAppData of the person>\agent-workbench`; decision of the
/// orchestrator, 11.12.2026). It is the value `ProfileImagePath` of the key `<SID>` below
/// `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList`, read twice with `RegGetValueW` (first the length in bytes,
/// then the value) and without expansion. The value must have the type `REG_EXPAND_SZ`. It is resolved by the rule of
/// [`programmdaten`]: only `%SystemDrive%` is replaced, by the drive of [`windows_ordner`]; a fixed path counts only on that drive;
/// every other variable, a relative path, a share (`\\server\…`) and a device path are errors, and nothing comes from the
/// environment of the process (decision of the orchestrator, 02.12.2026). alt (asked): `ExpandEnvironmentStringsW`; it reads
/// the environment of the elevated process. No level of the path from the drive root down is a reparse point (link, junction,
/// mount point), looked at without following it, and the folder opened by its path has exactly that canonical path
/// ([`nicht_umgelenkt`]). The path has the form of [`windows_pfad`].
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::ProfilFehlt`] when the key of the SID or its value is missing (the person never
/// signed in here); [`Fehler::Form`] for another type or form of the value; [`Fehler::Umgelenkt`] for a reparse point on the way
/// or another canonical path; [`Fehler::Fehlt`], [`Fehler::Art`] or [`Fehler::Os`] when the folder cannot be opened as a folder.
pub fn profil_von(sid: &Sid) -> Result<std::path::PathBuf, Fehler> {
    sys::profil_von(sid)
}

/// The folder of Windows of the system (`GetSystemWindowsDirectoryW`, the shared folder also on a terminal server), never from
/// `SystemRoot` or `windir`. The path has the form of [`windows_pfad`]. alt: `SHGetKnownFolderPath(FOLDERID_Windows)`; it stayed
/// `C:\WINDOWS` in every measured environment, but `SystemRoot` was never changed there.
///
/// The path is a text of the system: its drive letter is resolved in the DOS devices of the logon session when it is opened, and
/// a person can move that letter for the own session (`DefineDosDevice`). So the volume check never opens this path; it takes the
/// volume of `\SystemRoot` (decision of the orchestrator, 02.12.2026, condition 2).
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Os`] with the Win32 code; [`Fehler::Form`] for a path without that form.
pub fn windows_ordner() -> Result<std::path::PathBuf, Fehler> {
    sys::windows_ordner()
}

/// The folder of the programs (`%ProgramFiles%`) as the system names it (`SHGetKnownFolderPath(FOLDERID_ProgramFiles)`). Measured
/// in a VM (02.12.2026): the same in every measured environment. The path has the form of [`windows_pfad`].
///
/// # Errors
/// As [`profilordner`].
pub fn programme_ordner() -> Result<std::path::PathBuf, Fehler> {
    sys::programme_ordner()
}

/// The way of a measurement of `SHGetKnownFolderPath(FOLDERID_ProgramData)` ([`programmdaten_shell`]).
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellWeg {
    /// `KF_FLAG_DEFAULT` and no token: the former way of [`programmdaten`].
    Standard,
    /// `KF_FLAG_DONT_UNEXPAND` and no token.
    OhneAufloesen,
    /// `KF_FLAG_DEFAULT` with the token of this process (`TOKEN_QUERY | TOKEN_IMPERSONATE`).
    MitToken,
}

/// Only for the measurement in a VM (addendum 1 of the decision of the orchestrator, 02.12.2026: the choice against
/// `KF_FLAG_DONT_UNEXPAND` and against a token is measured): `SHGetKnownFolderPath(FOLDERID_ProgramData)` in the way `weg`. Never a
/// decision of a program; [`programmdaten`] is the one place of the folder.
///
/// # Errors
/// As [`profilordner`].
#[doc(hidden)]
pub fn programmdaten_shell(weg: ShellWeg) -> Result<std::path::PathBuf, Fehler> {
    sys::programmdaten_shell(weg)
}

/// Whether the two paths are equal by the upper-case table of the system: `CompareStringOrdinal` with `bIgnoreCase` TRUE, the
/// same comparison as in [`nicht_umgelenkt`]. A failure of the call is "not equal", and outside Windows the answer is always
/// `false` (fail closed).
///
/// This comparison decides an acceptance: whether a path is really below a project root (step 6b of contract
/// windows-einschluss). A refusal (stages 10 and 11 of the inclusion file, the data folders of the workbench) keeps
/// `winpfad::pfad_gleich`, which is broader and so refuses more; it never decides an acceptance (decision of the orchestrator,
/// 01.12.2026).
#[must_use]
pub fn pfad_gleich_ordinal(a: &str, b: &str) -> bool {
    sys::gleich_ordinal(a, b)
}

/// Opens the folder `pfad` through the global DOS devices, never through those of the logon session: `NtOpenFile` on the NT name
/// `\GLOBAL??\<pfad>` (such as `\GLOBAL??\C:\Users\beispiel`), as the volume of the folder of Windows is opened by `\SystemRoot`.
/// Links on the way are followed, so that the canonical path ([`kanonisch`]) of the handle names the real place of a folder that
/// the system names by its text ([`profilordner`], [`programme_ordner`], [`windows_ordner`], [`programmdaten`],
/// [`lokale_appdaten`]). The handle only reads attributes (`FILE_READ_ATTRIBUTES | SYNCHRONIZE`), shares everything and holds
/// nothing; the caller takes its final path once and keeps the text (decision of the orchestrator, 02.12.2026, condition 2).
///
/// Why: a person can define a drive letter for the own logon session (`DefineDosDeviceW`, no right of an administrator), also
/// `C:`. A path opened by its text, as [`ordner_oeffnen`] does, then resolves its drive there, and the final path names a folder
/// of the person. `\GLOBAL??` lies in the root of the namespace of the object manager, where only the system and the
/// administrators make objects, and only the name `\??` is looked up in the devices of the session first; so the session cannot
/// cover the drive of this name (derived, not measured). A junction on the way whose target begins with `\??\` is still resolved
/// by the object manager in the devices of the process (derived; the starter refuses an own target of the drive of the system
/// with [`systemlaufwerk_eigen`]).
///
/// # Errors
/// [`Fehler::Form`] for a path without the form of [`windows_pfad`] that is no drive root either: relative, without a drive, a
/// device path (`\\?\`, `\\.\`), a UNC share (on every system, before the first system call); [`Fehler::System`] outside
/// Windows; [`Fehler::Os`] with the `NTSTATUS` for every refusal of the open, also for a missing entry and one that is no folder
/// (`FILE_DIRECTORY_FILE`).
pub fn global_ordner_oeffnen(pfad: &Path) -> Result<File, Fehler> {
    let name = pfad::global_name(pfad)?;
    sys::global_ordner_oeffnen(&name)
}

/// Whether the logon session of this process has an own target for the drive of the system, the drive of [`windows_ordner`]
/// (`C:`): `QueryDosDeviceW` of the drive, as the session resolves it, against the target of the link `\GLOBAL??\<drive>`
/// (`NtOpenSymbolicLinkObject`, `NtQuerySymbolicLinkObject`). `Ok(false)` only when both texts are equal. A person makes such a
/// target with `DefineDosDeviceW`; every process of the session resolves `C:\…` through it then, also a child (decision of the
/// orchestrator, 02.12.2026, condition 2: the starter ends then with 78 `lauf.ort_fremd`). An own device map of the process
/// is resolved by `QueryDosDeviceW` as well (derived).
///
/// # Errors
/// [`Fehler::System`] outside Windows; the errors of [`windows_ordner`]; [`Fehler::Os`] with the Win32 code or the `NTSTATUS`
/// when a target cannot be read; [`Fehler::Form`] for a target that is empty or no valid UTF-16. The caller counts every error
/// as an own target (fail closed).
pub fn systemlaufwerk_eigen() -> Result<bool, Fehler> {
    sys::systemlaufwerk_eigen()
}

/// Opens the folder `pfad` and follows links on the way, so that the canonical path ([`kanonisch`]) of the handle shows them. It
/// checks only that the entry is a folder. It does NOT check that the path is not redirected: a link, a junction, a mount point
/// or a short 8.3 name on the way passes here. The caller must check [`nicht_umgelenkt`] on the returned handle before it trusts
/// the folder (step 6b of contract windows-einschluss). The handle reads attributes and the security descriptor and asks for
/// `FILE_TRAVERSE` (`READ_CONTROL | FILE_READ_ATTRIBUTES | FILE_TRAVERSE | SYNCHRONIZE`); it shares reading and writing, not
/// deletion. Only because it asks for `FILE_TRAVERSE`, a right to the data of a folder, does the system check its sharing: so no
/// other open can rename or delete the folder while it is held (an open without that right let both through, measured as a
/// standard account). The caller needs `READ_CONTROL` and `FILE_TRAVERSE` on the folder; traversing is enough, listing is not
/// needed (such as `0x100020`, with `READ_CONTROL` from the ownership). Without `FILE_TRAVERSE` the open fails with [`Fehler::Os`] 5.
///
/// # Errors
/// [`Fehler::Form`] for a path without the form of [`windows_pfad`] that is no drive root either (on every system);
/// [`Fehler::System`] outside Windows; [`Fehler::Fehlt`]; [`Fehler::Art`] for an entry that is no folder; [`Fehler::Os`].
pub fn ordner_oeffnen(pfad: &Path) -> Result<File, Fehler> {
    pfad::form(pfad)?;
    sys::ordner_oeffnen(pfad)
}

/// Opens a file or folder that the administrators keep and `leser` only reads (holder contract, section 2.2a, step 2: `halter.json`
/// and its folder): no reparse point is followed and the entry is none, it has the art `art`, its path is not redirected
/// ([`nicht_umgelenkt`]), its owner is the group of the administrators or `SYSTEM`, its list is protected and holds no inherited
/// entry and no unknown entry, every allowing entry names the administrators, `SYSTEM` or `leser`, and no entry of `leser` gives a
/// right to write, delete, change the list or the owner (a folder may give `FILE_ADD_SUBDIRECTORY`). A denying entry may name anyone.
/// A file is opened to read its data, a folder with `FILE_TRAVERSE` (`leser` must hold it, as `0x1200ad` of the holder contract
/// does). The handle does not share writing or deletion; because it asks for a right to the data, the system checks that sharing,
/// so the entry cannot be renamed or deleted while it is held. The entry must lie on the volume of the folder of Windows
/// ([`windows_ordner`]), judged at the open handle by the volume name of the mount manager (`GetFinalPathNameByHandleW` with
/// `VOLUME_NAME_GUID`; decision of the orchestrator, 02.12.2026): a drive prepared elsewhere carries the administrators and
/// `SYSTEM` as on every machine, and a mount point on the way may keep the DOS path.
/// A holder that has the entry open for writing without sharing keeps this open out for every token. A holder that only reads
/// without sharing keeps out a standard account, not a token with the backup right enabled, since the open uses backup
/// semantics (measured in the Windows VM on 13.12.2026; such a token reads every file anyway, decision of the orchestrator,
/// 13.12.2026).
///
/// # Errors
/// [`Fehler::Form`] for a path without the form of [`windows_pfad`] (on every system); [`Fehler::System`] outside Windows;
/// [`Fehler::Fehlt`]; [`Fehler::Umgelenkt`]; [`Fehler::Art`]; [`Fehler::Volume`] for another volume; [`Fehler::Fremd`] for another
/// owner; [`Fehler::Offen`]; [`Fehler::Os`].
pub fn verwaltet_oeffnen(pfad: &Path, art: Art, leser: &Sid) -> Result<File, Fehler> {
    pfad::form(pfad)?;
    sys::verwaltet_oeffnen(pfad, art, leser)
}

/// Opens a file or folder on the way of [`verwaltet_oeffnen`], without its judgement of owner and list (decision of the
/// orchestrator, 11.12.2026: the templates below the product folder inherit their list, which [`verwaltet_oeffnen`] refuses; the
/// program `wb` judges them with [`deskriptor`]). No reparse point is followed and the entry is none; it has the art `art`; it
/// lies on the volume of the folder of Windows ([`windows_ordner`]), judged at the open handle; its path is not redirected
/// ([`nicht_umgelenkt`]). A file is opened to read its data and with `READ_CONTROL`, a folder with `FILE_TRAVERSE` and
/// `READ_CONTROL`. The handle shares only reading, never writing or deletion; so the entry cannot be changed, renamed or deleted
/// while it is held.
/// A holder that has the entry open for writing without sharing keeps this open out for every token. A holder that only reads
/// without sharing keeps out a standard account, not a token with the backup right enabled, since the open uses backup
/// semantics (measured in the Windows VM on 13.12.2026; such a token reads every file anyway, decision of the orchestrator,
/// 13.12.2026).
///
/// # Errors
/// [`Fehler::Form`] for a path without the form of [`windows_pfad`] (on every system); [`Fehler::System`] outside Windows;
/// [`Fehler::Fehlt`]; [`Fehler::Umgelenkt`]; [`Fehler::Art`]; [`Fehler::Volume`] for another volume; [`Fehler::Os`].
pub fn ungefolgt_oeffnen(pfad: &Path, art: Art) -> Result<File, Fehler> {
    pfad::form(pfad)?;
    sys::ungefolgt_oeffnen(pfad, art)
}

/// Owner and access list of the open handle `griff` (opened with `READ_CONTROL`, such as by [`ungefolgt_oeffnen`]), read with
/// `GetSecurityInfo` ([`beschreibung_von`]) and taken apart: the owner, whether the list is protected, and each entry with its
/// type, flags, mask and SID. Every length is checked before it is read: each entry against the size of the list, `AceCount`
/// against the entries that fit, each SID against its entry. Nothing is judged here.
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Fremd`] for a descriptor without owner; [`Fehler::Offen`] for a missing or null
/// list, an entry of another type than allowing or denying (object, callback, audit or label entry), and every length that does
/// not fit; [`Fehler::Os`] for an error of the call.
pub fn deskriptor(griff: &File) -> Result<Deskriptor, Fehler> {
    deskriptor::deskriptor(griff)
}

/// The raw value `name` of the key `schluessel` below `HKEY_LOCAL_MACHINE`, without expansion: its type (`REG_SZ` is 1) and its text up to
/// the first NUL, at most 65536 bytes. `Ok(None)` when the key or the value is missing. For a caller that judges the value itself
/// (`wb pruefen`, installed version); the key's own list is read by [`registry_deskriptor`].
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Form`] for a longer value or a text that is no UTF-16; [`Fehler::Os`] otherwise.
pub fn registry_wert(schluessel: &str, name: &str) -> Result<Option<(u32, String)>, Fehler> {
    sys::registry_roh(schluessel, name)
}

/// Owner and access list of the key `schluessel` below `HKEY_LOCAL_MACHINE` as values ([`Deskriptor`]); it only reads and never makes
/// a key.
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Fehlt`] for a missing key; [`Fehler::Os`] for another failure, also 5 without the
/// right to read it; [`Fehler::Fremd`] for a descriptor without owner; [`Fehler::Offen`] for a missing or null list, an entry of
/// another type than allowing or denying, and every length that does not fit.
pub fn registry_deskriptor(schluessel: &str) -> Result<Deskriptor, Fehler> {
    sys::registry_deskriptor(schluessel)
}

/// Opens the folder above a folder that the administrators keep (holder contract, section 2.2a: `%ProgramData%\agent-workbench`) and
/// checks it: no reparse point, not redirected, the owner is the group of the administrators or `SYSTEM`, a list exists, and no
/// allowing entry that counts for the folder itself gives another account `DELETE`, `FILE_DELETE_CHILD`, `WRITE_DAC`, `WRITE_OWNER`,
/// `GENERIC_ALL` or `MAXIMUM_ALLOWED`. Inherited entries count; entries that are only handed down do not. The folder is opened as
/// in [`verwaltet_oeffnen`]: with `FILE_TRAVERSE`, which the caller must hold on it, and without sharing writing or deletion, so it
/// cannot be renamed or deleted while it is held, and it must lie on the volume of the folder of Windows as there.
///
/// # Errors
/// As [`verwaltet_oeffnen`].
pub fn eltern_oeffnen(pfad: &Path) -> Result<File, Fehler> {
    pfad::form(pfad)?;
    sys::eltern_oeffnen(pfad)
}

/// The SID of the account `konto` on this machine (`LookupAccountNameW`), such as [`PLATTFORM_KONTO`].
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Form`] for an empty name or one with a NUL; [`Fehler::Os`] for an unknown
/// account.
pub fn konto_sid(konto: &str) -> Result<Sid, Fehler> {
    sys::konto_sid(konto)
}

/// The SID of the account `konto` on this machine (`LookupAccountNameW`), only when the system names it a user (`SidTypeUser`):
/// a person, whose run folder the program `wb` makes (decision of the orchestrator, 01.12.2026). A group, an alias such as the
/// administrators, a domain, a well-known account such as `SYSTEM` and a computer are refused. [`konto_sid`] stays the call that
/// takes any kind of account.
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Form`] for an empty name, one with a NUL, and every account that is no user;
/// [`Fehler::Os`] for an unknown account.
pub fn konto_person(konto: &str) -> Result<Sid, Fehler> {
    sys::konto_person(konto)
}

/// Whether the SID `sid` is the one of a person: the system looks it up (`LookupAccountSidW`) and names it a user
/// (`SidTypeUser`), the same judgement as [`konto_person`] for a name (decision of the orchestrator, 01.12.2026: the program `wb`
/// takes a SID in text form only so). A group of the domain has the same form as a user; only the kind tells them apart.
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Form`] for every SID that is no user; [`Fehler::Os`] when the lookup fails,
/// such as 1332 (`ERROR_NONE_MAPPED`) for a SID the system cannot resolve, also while the domain cannot be reached.
pub fn sid_person(sid: &Sid) -> Result<(), Fehler> {
    sys::sid_person(sid)
}

/// Whether the token of this process is elevated (`TokenElevation`): `true` for an administrator with the elevated token (and for
/// `SYSTEM`), `false` for a standard user and for an administrator with the filtered token (decision of the orchestrator,
/// 01.12.2026: the program `wb` makes the run folders as an administrator).
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Os`] when the token cannot be read.
pub fn erhoeht() -> Result<bool, Fehler> {
    sys::erhoeht()
}

/// Makes the file or folder `pfad` new as an entry kept by the administrators for one reader `leser`, so that
/// [`verwaltet_oeffnen`] with the same `art` and `leser` takes it (decision of the orchestrator, 01.12.2026: the program `wb` makes
/// the run folder `%ProgramData%\agent-workbench\lauf\<SID>` of a person, who opens it with [`verwaltet_oeffnen`]). Owner the
/// group of the administrators, a protected list that takes nothing from above, with exactly these entries in this order. A
/// folder: `(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)(A;;0x1200a9;;;<leser>)(A;OIIO;FR;;;<leser>)`. A file:
/// `(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;<leser>)`. So `leser` lists the folder and reads its files, and never writes, deletes or
/// changes a list or an owner.
///
/// First the parent folder is opened and checked with [`eltern_oeffnen`]; its handle is held until the call returns, so the
/// parent cannot be renamed or deleted meanwhile. The descriptor is given to the creation itself and never set afterwards, and an
/// existing entry is never written over (`CREATE_NEW`, `CreateDirectoryW`). The new entry is opened without following a reparse
/// point and must be none, of the art `art`, not redirected ([`nicht_umgelenkt`]); then its list is read back from the open handle,
/// and unless it is exactly that list, the new entry is removed again over the handle and the call fails. The owner is never
/// replaced by another one: without an elevated token ([`erhoeht`]) the system refuses the owner, and the call fails. A file is
/// returned open for reading and writing, a folder open for listing; neither shares deletion. While the file is open so,
/// [`verwaltet_oeffnen`] of it is refused by the system (it reads the data and shares no writing); the folder it opens.
///
/// # Errors
/// [`Fehler::Form`] for a path without the form of [`windows_pfad`] (on every system), a path without a parent, and for `leser`
/// equal to the administrators or `SYSTEM`; [`Fehler::System`] outside Windows; the errors of [`eltern_oeffnen`] for the parent;
/// [`Fehler::Besteht`] when the entry exists; [`Fehler::Umgelenkt`]; [`Fehler::Art`]; [`Fehler::Volume`] when the new entry lies
/// on another volume than the folder of Windows (checked at its handle as in [`verwaltet_oeffnen`]); [`Fehler::Zurueckgelesen`] when
/// the list read back is another one; [`Fehler::Os`], such as 1307 (`ERROR_INVALID_OWNER`) without an elevated token.
pub fn verwaltet_anlegen_mit_leser(pfad: &Path, art: Art, leser: &Sid) -> Result<File, Fehler> {
    pfad::form(pfad)?;
    verwaltet::leser_pruefen(leser)?;
    sys::verwaltet_anlegen_mit_leser(pfad, art, leser)
}

/// Reads a file that the administrators keep for the readers `leser` and that carries exactly the owner and the list the setup gave
/// it (holder contract, section 2.2a, the row `halter.json`): owner the group of the administrators, protected, exactly
/// `(A;;FA;;;BA)(A;;FA;;;SY)` and one `(A;;FR;;;<leser>)` per reader, in the order of `leser`. The folder above the folder of the file
/// is checked with [`eltern_oeffnen`] and the folder itself as [`verwaltet_oeffnen_leser`] does; the file is opened on the way of
/// [`verwaltet_oeffnen`]. At most `hoechstens` bytes are read.
///
/// # Errors
/// [`Fehler::Form`] for a path without the form of [`windows_pfad`] (on every system); [`Fehler::System`] outside Windows; the errors
/// of [`verwaltet_oeffnen`] for the two folders and the file, [`Fehler::Offen`] also for a list that is only similar;
/// [`Fehler::ZuLang`] for a larger file.
pub fn verwaltet_lesen_genau(
    pfad: &Path,
    leser: &[Sid],
    hoechstens: u64,
) -> Result<Vec<u8>, Fehler> {
    pfad::form(pfad)?;
    sys::verwaltet_lesen_genau(pfad, leser, hoechstens)
}

/// Replaces the bytes `alt` of the file `pfad` of [`verwaltet_lesen_genau`] by `neu`, in one step: a reader sees the old file or the
/// new one, never a part. `Ok(true)` when it is replaced; `Ok(false)` when the file no longer holds `alt`, then nothing is changed.
///
/// The two folders are checked as in [`verwaltet_lesen_genau`] and held until the return. The new bytes go into `<name>.neu` next to
/// the file, made with `CREATE_NEW` and the same owner and list given to the creation, read back from the open handle, and written to
/// the disk. Only then the old file is opened, checked and compared, and the new one takes its name relative to the held folder with
/// replacing. The open `<name>.neu` is the lock between two calls: it shares no deletion, so a second call ends with the sharing
/// error 32 of the system. A `<name>.neu` that an ended call left behind is removed first. On every other end the new file is
/// removed again and the old one stays.
///
/// # Errors
/// The errors of [`verwaltet_lesen_genau`]; [`Fehler::Zurueckgelesen`] when the list of the new file is another one; [`Fehler::Os`],
/// such as 32 (`ERROR_SHARING_VIOLATION`) while another call runs and 1307 (`ERROR_INVALID_OWNER`) without an elevated token.
pub fn verwaltet_ersetzen(
    pfad: &Path,
    leser: &[Sid],
    alt: &[u8],
    neu: &[u8],
) -> Result<bool, Fehler> {
    pfad::form(pfad)?;
    sys::verwaltet_ersetzen(pfad, leser, alt, neu)
}

/// The state of the service `name` at the service control manager of this machine.
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Form`] for a name with a NUL; [`Fehler::Os`], such as 1060
/// (`ERROR_SERVICE_DOES_NOT_EXIST`) for a service that is not installed.
pub fn dienst_zustand(name: &str) -> Result<Dienstzustand, Fehler> {
    sys::dienst_zustand(name)
}

/// Asks the service `name` to stop (`SERVICE_CONTROL_STOP`) and returns without waiting for its end ([`dienst_zustand`] tells it).
///
/// # Errors
/// As [`dienst_zustand`]; [`Fehler::Os`], such as 1051 (a service that depends on it runs), 1061 (it takes no control now) and 1062
/// (it does not run).
pub fn dienst_anhalten(name: &str) -> Result<(), Fehler> {
    sys::dienst_anhalten(name)
}

/// Starts the service `name` without arguments of its own and returns without waiting until it runs ([`dienst_zustand`] tells it).
///
/// # Errors
/// As [`dienst_zustand`]; [`Fehler::Os`], such as 1056 (it runs already) and 1058 (it is disabled).
pub fn dienst_starten(name: &str) -> Result<(), Fehler> {
    sys::dienst_starten(name)
}

/// Makes the log folder `pfad` of the person `person` new (package contract, section "Laufordner einer Person", step 5b:
/// `%ProgramData%\agent-workbench\protokoll\<SID>`, in the same elevated run as the run folder). Owner the group of the
/// administrators, group `SYSTEM`, a protected list that takes nothing from above, with exactly the entries of
/// [`protokoll_sddl`] in this order:
/// `O:BAG:SYD:P(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)(A;OICI;0x1301bf;;;<person>)(A;OICI;0x1301bf;;;<SID of NT SERVICE\wb-modellweg>)`.
/// The person and the service of the model way ([`MODELLWEG_DIENST`]) get "modify" without `WRITE_DAC`, `WRITE_OWNER` and
/// `FILE_DELETE_CHILD`; every entry is handed down, so the files of the chain inside get the same list. [`protokoll_oeffnen`] with
/// the same `person` takes the folder.
///
/// The way is the one of [`verwaltet_anlegen_mit_leser`]: first the parent folder (`protokoll\`) is opened and checked with
/// [`eltern_oeffnen`] and held until the call returns; the descriptor is given to `CreateDirectoryW` itself and never set
/// afterwards, and an existing entry is never written over; the new folder is opened without following a reparse point and must
/// be a folder, on the volume of the folder of Windows and not redirected; then its owner and list are read back from the open
/// handle, and unless they are exactly that list, the new folder is removed again over the handle and the call fails. Without an
/// elevated token ([`erhoeht`]) the system refuses the owner, and the call fails. The folder is returned open for listing; the
/// handle does not share deletion.
///
/// # Errors
/// [`Fehler::Form`] for a path without the form of [`windows_pfad`] (on every system), a path without a parent, and for `person`
/// equal to the administrators, `SYSTEM` or the service; [`Fehler::System`] outside Windows; the errors of [`eltern_oeffnen`] for the parent,
/// such as [`Fehler::Fehlt`] when `protokoll\` is missing; [`Fehler::Besteht`] when the folder exists; [`Fehler::Umgelenkt`];
/// [`Fehler::Art`]; [`Fehler::Volume`]; [`Fehler::Fremd`] when the owner read back is another one; [`Fehler::Zurueckgelesen`]
/// when the list read back is another one (in another order, with an entry missing or more); [`Fehler::Os`], such as 1307
/// (`ERROR_INVALID_OWNER`) without an elevated token.
pub fn protokoll_anlegen(pfad: &Path, person: &Sid) -> Result<File, Fehler> {
    pfad::form(pfad)?;
    verwaltet::protokoll::person_pruefen(person)?;
    sys::protokoll_anlegen(pfad, person)
}

/// Opens the existing log folder `pfad` of the person `person` and checks it, the counterpart of [`verwaltet_oeffnen`] for the
/// list of [`protokoll_anlegen`]: no reparse point is followed and the entry is none, it is a folder on the volume of the folder of
/// Windows, its path is not redirected, its owner is the group of the administrators, and its list is protected and holds exactly
/// the four entries of [`protokoll_sddl`] in this order, nothing inherited and nothing more. The folder is opened with
/// `FILE_TRAVERSE` (which "modify" holds) and shares neither writing nor deletion of the folder itself, so it cannot be renamed or
/// deleted while it is held; files inside can still be made and written. The person and the service may each open it so.
///
/// # Errors
/// [`Fehler::Form`] for a path without the form of [`windows_pfad`] (on every system) and for `person` equal to the
/// administrators, `SYSTEM` or the service; [`Fehler::System`] outside Windows; [`Fehler::Fehlt`]; [`Fehler::Umgelenkt`];
/// [`Fehler::Art`]; [`Fehler::Volume`]; [`Fehler::Fremd`] for another owner; [`Fehler::Offen`] for another list; [`Fehler::Os`].
pub fn protokoll_oeffnen(pfad: &Path, person: &Sid) -> Result<File, Fehler> {
    pfad::form(pfad)?;
    verwaltet::protokoll::person_pruefen(person)?;
    sys::protokoll_oeffnen(pfad, person)
}

/// The name of the service of the model way, `NT SERVICE\wb-modellweg` (the role `bruecke` of the holder configuration), whose
/// SID ([`dienst_sid`]) is the fourth entry of the log folder of a person.
pub const MODELLWEG_DIENST: &str = verwaltet::dienst::MODELLWEG_DIENST;

/// The SID of the virtual service account `NT SERVICE\<name>`, computed without the system: `S-1-5-80-` and the SHA-1 of the name
/// in capitals as UTF-16LE, its 20 bytes read as five 32-bit numbers in little-endian order (the rule of `RtlCreateServiceSid`).
/// The capitals are those of ASCII, so the value is the one of the system for every name whose letters are ASCII. Such as
/// `NT SERVICE\TrustedInstaller`: `S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464`.
#[must_use]
pub fn dienst_sid(name: &str) -> Sid {
    verwaltet::dienst::dienst_sid(name)
}

/// The list of the log folder of `person` in SDDL, the one source of [`protokoll_anlegen`] and [`protokoll_oeffnen`]:
/// `O:BAG:SYD:P(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)(A;OICI;0x1301bf;;;<person>)(A;OICI;0x1301bf;;;<SID of NT SERVICE\wb-modellweg>)`,
/// each SID but those of the administrators and `SYSTEM` in its text form. A pure function: it judges no account.
#[must_use]
pub fn protokoll_sddl(person: &Sid) -> String {
    verwaltet::protokoll::sddl(person)
}

/// The access of a handle of a file of the chain in the log folder ([`protokoll_datei_anlegen`], [`protokoll_datei_oeffnen`]).
/// Every handle shares reading, writing and deletion, as `std::fs::OpenOptions` does in `formate::kette`, so that the person
/// (through the core service) and the service of the model way hold the same file at once; their order is the lock of the
/// chain, not a business of this crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zugriff {
    /// The month file: read (for the last line) and write only at the end, `FILE_GENERIC_READ | FILE_APPEND_DATA`, as
    /// `read(true).append(true)` of `formate::kette::monate` (`monat_oeffnen`). No `FILE_WRITE_DATA`.
    Anhaengen,
    /// An earlier month file: `FILE_GENERIC_READ` alone, no right to write.
    Lesen,
    /// The anchor file, which is also the lock of the source (`anker_oeffnen` of `formate::kette::monate`, `File::lock` on it;
    /// `anhaengen_gesperrt` of `formate::kette::schreiber` opens the same way): the rights of [`Zugriff::Anhaengen`], read and
    /// append. `LockFileEx` needs `GENERIC_READ` or `GENERIC_WRITE` on the handle; the reading right is enough.
    Sperre,
}

/// The number of hard links of the open file `datei` (`GetFileInformationByHandleEx` with `FileStandardInfo`, the field
/// `NumberOfLinks`). The handle needs `FILE_READ_ATTRIBUTES`.
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Os`] when the system refuses the call.
pub fn link_zahl(datei: &File) -> Result<u32, Fehler> {
    sys::link_zahl(datei)
}

/// Makes the file `name` new in the log folder `ordnerpfad` (`…\protokoll\<SID>`), whose handle `ordner` the caller holds (from
/// [`protokoll_oeffnen`]). The file takes its list from the folder (no descriptor is given). An existing entry of the name is
/// never opened or written over (`CREATE_NEW`), and a reparse point at the name is not followed (`FILE_FLAG_OPEN_REPARSE_POINT`).
/// Then, at the open handle: it is a file on a disk and no reparse point, on the volume of the folder of Windows, not
/// redirected ([`nicht_umgelenkt`] of `ordnerpfad` joined with `name`), with exactly 1 link ([`link_zahl`]), its owner the person,
/// the service, the administrators or `SYSTEM`, and its list exactly the four inherited entries of the folder. On any difference
/// the new file is deleted over its handle. The handle has the rights of `zugriff` and `DELETE`.
///
/// Two writers may make the same file at once: one wins, the other gets [`Fehler::Besteht`] and nothing else, and goes on with
/// [`protokoll_datei_oeffnen`].
///
/// # Errors
/// - [`Fehler::Form`]: `zugriff` is [`Zugriff::Lesen`]; `name` is no single name ([`protokoll_datei_oeffnen`] says which); the last
///   component of `ordnerpfad` is no SID of a person (not the administrators, `SYSTEM` or the service); the joined path has no
///   form of [`windows_pfad`]. Checked on every system, before the first system call.
/// - [`Fehler::System`] outside Windows.
/// - [`Fehler::Besteht`]: the entry exists already (a file, a folder, a link, also one made by another writer at the same time).
/// - [`Fehler::Fehlt`]: the folder is missing.
/// - [`Fehler::Umgelenkt`]: `ordner` is not the folder `ordnerpfad` (a redirection on the way), or the new entry is a reparse point
///   or redirected; [`Fehler::Art`]: `ordner` is no folder or the new entry no file on a disk; [`Fehler::Volume`]: another
///   volume.
/// - [`Fehler::Fremd`]: the new file has more than 1 link, or another owner.
/// - [`Fehler::Offen`]: the list of the new file is not the inherited list of the folder.
/// - [`Fehler::Os`]: every other refusal of the system, such as 5 without the right to make a file in the folder.
pub fn protokoll_datei_anlegen(
    ordner: &File,
    ordnerpfad: &Path,
    name: &str,
    zugriff: Zugriff,
) -> Result<File, Fehler> {
    if zugriff == Zugriff::Lesen {
        return Err(Fehler::Form);
    }
    let (datei, _) = verwaltet::protokoll::datei_pfad(ordnerpfad, name)?;
    pfad::form(ordnerpfad)?;
    pfad::form(&datei)?;
    sys::protokoll_datei_anlegen(ordner, ordnerpfad, name, zugriff)
}

/// Opens the existing file `name` of the log folder `ordnerpfad` (`…\protokoll\<SID>`) with the rights of `zugriff`, without
/// following a reparse point at the name, also a file that the other writer made. Then the checks of [`protokoll_datei_anlegen`]
/// at the open handle: a file on a disk and no reparse point, on the volume of the folder of Windows, not redirected, exactly 1
/// link, its owner the person, the service, the administrators or `SYSTEM`, and its list exactly the four entries it inherits from
/// the folder (each `INHERITED_ACE`, not protected). Nothing is deleted here.
///
/// # Errors
/// - [`Fehler::Form`]: `name` is empty, longer than 255 UTF-16 units, holds `\`, `/`, `:`, `..`, one of `* ? " < > |` or a control
///   character, or ends in `.` or a space; the last component of `ordnerpfad` is no SID of a person; the joined path has no form
///   of [`windows_pfad`]. Checked on every system, before the first system call.
/// - [`Fehler::System`] outside Windows.
/// - [`Fehler::Fehlt`]: the file (or the folder) is missing.
/// - [`Fehler::Umgelenkt`]: the entry is a reparse point (a link, a junction) or its path is redirected.
/// - [`Fehler::Art`]: the entry is no file on a disk (a folder, a device).
/// - [`Fehler::Volume`]: another volume than the folder of Windows.
/// - [`Fehler::Fremd`]: more than 1 link (a hard link to a file elsewhere), or another owner.
/// - [`Fehler::Offen`]: the list is not the inherited list of the folder (set by hand, protected, an entry more or less).
/// - [`Fehler::Os`]: every other refusal of the system, such as 32 (`ERROR_SHARING_VIOLATION`) or 5.
pub fn protokoll_datei_oeffnen(
    ordnerpfad: &Path,
    name: &str,
    zugriff: Zugriff,
) -> Result<File, Fehler> {
    pfad::form(&verwaltet::protokoll::datei_pfad(ordnerpfad, name)?.0)?;
    sys::protokoll_datei_oeffnen(ordnerpfad, name, zugriff)
}

/// One request at a local pipe of the platform service (contract windows-einschluss, `steuer`; step 6c) with the time limit of
/// 3 s for the whole exchange: [`steuer_anfrage_mit_frist`] with 3 s.
///
/// # Errors
/// As [`steuer_anfrage_mit_frist`].
pub fn steuer_anfrage(pipe: &str, besitzer: &Sid, anfrage: &[u8]) -> Result<Vec<u8>, Fehler> {
    steuer_anfrage_mit_frist(pipe, besitzer, anfrage, STEUER_FRIST)
}

/// The time limit of [`steuer_anfrage`] (contract windows-einschluss: "Lesefrist 3 s je Zeile"; here for the whole exchange,
/// which is stricter).
pub const STEUER_FRIST: Duration = Duration::from_secs(3);

/// One request at a local pipe of the platform service (contract windows-einschluss, `steuer`; step 6c): opens `pipe` with
/// `SECURITY_IDENTIFICATION` (the server may identify the caller, never act as it), checks that the owner of the pipe instance is
/// `besitzer` before the first byte goes out, sends `anfrage` with an LF and returns the answer line without its LF. Both lines
/// have at most [`ZEILE_MAX`] bytes before the LF; nothing may follow the LF of the answer. A busy pipe is waited for. The request
/// and the answer are never read or judged as JSON here.
///
/// `frist` holds for connecting, writing and reading together, counted from the call. When it passes during a write or a read,
/// that call is cancelled (`CancelIoEx`) and its end is waited for at most 200 ms more; so every wait of the function ends at the
/// latest 200 ms after the limit, and no thread of this crate waits on after it has returned. Should the cancelled call still not have
/// ended then, its buffer and its `OVERLAPPED` stay allocated for good (a few hundred bytes, never freed while the system may
/// write into them), and the error is [`Fehler::Frist`] all the same.
///
/// # Errors
/// [`Fehler::Frist`] for a limit of zero (before any system call, on every system) and when the limit passes;
/// [`Fehler::Form`] for a limit too long to have an end (on every system), a name that is no local pipe, or a request that is
/// empty or holds an LF; [`Fehler::System`] outside Windows; [`Fehler::ZuLang`]; [`Fehler::Fehlt`] when the pipe does not
/// exist; [`Fehler::Besitzer`]; [`Fehler::Ende`] when the service closes before the LF; [`Fehler::Os`].
pub fn steuer_anfrage_mit_frist(
    pipe: &str,
    besitzer: &Sid,
    anfrage: &[u8],
    frist: Duration,
) -> Result<Vec<u8>, Fehler> {
    let ende = zeit::ende(frist)?;
    sys::steuer_anfrage(pipe, besitzer, anfrage, ende)
}

/// A TCP listener on the loopback address `addr`, bound for exclusive use (contract windows-einschluss, "Weiterleiter und
/// Sitzungsports", addendum of 01.12.2026): a socket of the family of `addr` that is not inherited by children, with
/// `SO_EXCLUSIVEADDRUSE` set and read back before `bind`, an IPv6 socket with `IPV6_V6ONLY`, then `bind` and `listen`. No other
/// socket can then bind the same address and port, not even one of the same person with `SO_REUSEADDR`. Port 0 lets the system
/// pick a port; [`TcpListener::local_addr`] tells it, and the same port can then be bound on the other loopback address
/// (`127.0.0.1` and `[::1]`, rule 3 of the contract). The listener blocks, as one of `std` does.
///
/// # Errors
/// [`Fehler::Form`] for an address other than `127.0.0.1` and `::1` without scope and flow information (also the rest of
/// `127.0.0.0/8`), checked before the first system call, on every system; [`Fehler::System`] outside Windows;
/// [`Fehler::Zurueckgelesen`] when the option does not read back as set; [`Fehler::Os`] with the Winsock code, such as 10048
/// (`WSAEADDRINUSE`) or 10013 (`WSAEACCES`) when the address is taken.
pub fn tcp_hoerer_exklusiv(addr: SocketAddr) -> Result<TcpListener, Fehler> {
    netz::loopback(&addr)?;
    sys::tcp_hoerer_exklusiv(addr)
}

/// Gives the app container SID `sid` `READ_CONTROL` on the window station of this process and on the desktop of the calling
/// thread (contract windows-einschluss, addendum "Vorprobe V1", point 3: without it `node.exe` ends in the container with
/// `0xC0000142`). A child started without its own desktop name gets that window station and desktop, so the starter calls this
/// in the session of the run, before step 8a. Each object is opened by its name with `READ_CONTROL` and `WRITE_DAC`; the entry is
/// one of its own (allowing, the SID, `READ_CONTROL`, nothing handed down), set behind the own entries and never twice; every
/// other entry stays byte for byte. All of it runs under the lock of the session: a named mutex in `Local\` with the ID of the
/// session in its name, owned by the person, with a list for the person and `SYSTEM` only, waited for at most 5 s and released
/// on every way out; a mutex abandoned by an ended owner counts as taken. Without the lock no list is read or written. After each
/// change the list is read back and must be exactly the list written; a writer outside the lock may write between, so the
/// cycle of read, write and read-back runs at most three times. A handle opened by name
/// must name the same object as the handle of the process or thread, else nothing changes. Both objects exist per session, so
/// the grant holds per session; the contract says who takes it out and when (addendum of 01.12.2026).
///
/// A failure after the first change leaves the grant on the window station; [`fensterfreigabe_entfernen`] takes it out.
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Form`] for a SID that is no app container SID (also `ALL APPLICATION
/// PACKAGES`); [`Fehler::Frist`] when the lock is not free within 5 s; [`Fehler::Fremd`] when another owns the name of the lock
/// (or denies the person access to it, or an object of another type holds it); [`Fehler::Offen`] for an object without a list
/// and for a lock whose list allows anyone but the person and `SYSTEM`; [`Fehler::Zurueckgelesen`]; [`Fehler::Os`] (such as 5
/// when the person may not change the list).
pub fn fensterfreigabe_setzen(sid: &Sid) -> Result<(), Fehler> {
    sys::fensterfreigabe(sid, true)
}

/// Takes out exactly the entry of [`fensterfreigabe_setzen`] for `sid` on the window station of this process and the desktop of
/// the calling thread; every other entry stays, also another entry of the same SID. A missing entry is a success (repeatable).
///
/// # Errors
/// As [`fensterfreigabe_setzen`].
pub fn fensterfreigabe_entfernen(sid: &Sid) -> Result<(), Fehler> {
    sys::fensterfreigabe(sid, false)
}

/// The SID of the app container `name` (`DeriveAppContainerSidFromAppContainerName`); it depends on the name alone.
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Form`] for a name without the form `wb.` and 32 hex digits, or a derived SID
/// that is no app container SID; [`Fehler::Os`] with the `HRESULT`.
pub fn appcontainer_sid(name: &str) -> Result<Sid, Fehler> {
    sys::appcontainer_sid(name)
}

/// Makes the app container profile `name` for the user of this process, or takes the one that exists (idempotent), and returns its
/// SID. The SID is checked against [`appcontainer_sid`] of the name. No capability is given.
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Form`]; [`Fehler::Zurueckgelesen`] when the SID of the profile is not the SID of
/// the name; [`Fehler::Os`] with the `HRESULT`.
pub fn profil_anlegen(name: &str) -> Result<Sid, Fehler> {
    sys::profil_anlegen(name)
}

/// Removes the app container profile `name` (`DeleteAppContainerProfile`); a missing profile is a success (repeatable, as
/// `einschluss-loeschen` must be).
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Form`]; [`Fehler::Os`] with the `HRESULT`.
pub fn profil_loeschen(name: &str) -> Result<(), Fehler> {
    sys::profil_loeschen(name)
}

/// The name of the capability of the workbench (contract windows-einschluss, addendum "Vorprobe V1", point 1). Its SID is
/// [`faehigkeit_sid`].
pub const FAEHIGKEIT: &str = "werkbankEinschluss";

/// The SID of the capability [`FAEHIGKEIT`] (`DeriveCapabilitySidsFromName`), of the form `S-1-15-3-1024-` and eight numbers
/// ([`Sid::ist_faehigkeit`]).
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Os`] when the call fails; [`Fehler::Form`] when it gives not exactly one SID of
/// that form.
pub fn faehigkeit_sid() -> Result<Sid, Fehler> {
    sys::faehigkeit_sid(FAEHIGKEIT)
}

/// The folder of the app container `sid` (`GetAppContainerFolderPath`), such as
/// `C:\Users\<Person>\AppData\Local\Packages\<Name>\AC`. Its parent is the folder of the profile of the container.
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Form`] for a SID that is no app container SID and for a path without the form
/// of [`windows_pfad`]; [`Fehler::Os`] with the `HRESULT`.
pub fn containerordner(sid: &Sid) -> Result<std::path::PathBuf, Fehler> {
    sys::containerordner(sid)
}

/// Step 6d of "Lauf starten": the grants of the project for the app container SID `sid`, never for `ALL APPLICATION PACKAGES`
/// (contract windows-einschluss, "Freigaben" and addendum "Vorprobe V1", points 1 and 2):
///
/// - the work folder Modify with `(OI)(CI)` for `sid`;
/// - each reading folder `leseordner` RX with `(OI)(CI)` for `sid`, written only when it is missing: a folder of the person in its
///   own profile (the folder `konfig` of a session of `pi` or `opencode`), not of the installation, so it is written like the
///   work folder (decision of the orchestrator, 11.12.2026); a reading folder that may be, lie inside or hold the work folder or
///   a program folder is [`Fehler::Form`];
/// - every program folder is only checked, never written: the app container `sid` with the capability [`FAEHIGKEIT`] must get
///   RX on it and on a new file and folder in it, judged by the access check of the system (`AuthZ` with the app container
///   information of `sid`): an entry of `ALL APPLICATION PACKAGES` or `ALL RESTRICTED APPLICATION PACKAGES` with `(OI)(CI)`,
///   as the installer writes it, passes; a denial for those, for `sid` or for the capability in front of it does not
///   ([`Fehler::NichtFreigegeben`], step 6d ends with 69). Decision of the orchestrator, 11.12.2026; Stand bis 11.12.2026:
///   every program folder got RX with inheritance for `sid`, which needs `WRITE_DAC` of the person;
/// - the chains, that is every parent of the work folder, of each program folder, of each reading folder and of the folder of
///   the container ([`containerordner`]) down to the drive root, `(RA,S)` (`FILE_READ_ATTRIBUTES` and `SYNCHRONIZE`) without inheritance,
///   never RX: the folder of the profile of the container (`Packages\<Name>`) for `sid`, every other parent of the chains of
///   the work folder, of the reading folders and of the container for the capability [`FAEHIGKEIT`], written only when it is
///   missing; a parent that
///   only the chain of a program folder needs is checked as a program folder is, for `(RA,S)` on itself, and never written
///   ([`Fehler::NichtFreigegeben`]);
/// - the folder of the profiles of the machine (`ProfilesDirectory` of the registry, `C:\Users`) and the root of its drive
///   (`C:\`) carry the entry of the
///   capability from the installer ([`installer_freigaben_setzen`]); this call never writes it there and ends with
///   [`Fehler::Fehlt`] when it is missing (step 6d ends with 69, fail closed);
/// - an old entry of `sid` on a parent of the capability (RX, or `(RA,S)` per SID of an earlier grant) goes out;
/// - after the folders, the certificate stores of the person: `KEY_READ` for `sid`, handed down to the keys below (`CI`), on
///   exactly the keys `CA`, `Root`, `AuthRoot`, `Disallowed`, `TrustedPeople`, `trust` and `SmartCardRoot` below
///   `HKEY_CURRENT_USER\Software\Microsoft\SystemCertificates` that exist; a missing key is skipped and never made, the parent
///   key, `My`, `Request`, `AddressBook` and every other key stay as they are (contract windows-einschluss, addendum
///   "Zertifikatsspeicher der Person"; Entscheid des Orchestrators, 12.12.2026). Each key is read back: the protection of its
///   list is the old one, the entries of every other SID are the old set (the system turns own copies of the entries of the
///   parent into inherited ones and sets `AI` in the head; that change of form is known and not compared), and every key below
///   that takes entries holds the inherited entry of `sid`. An error of the system there ends the call ([`Fehler::Os`]).
///
/// Each folder is opened by its path, must be a folder and must not be redirected ([`nicht_umgelenkt`]). Every folder is
/// opened, checked and read, and every checked folder judged, before the first list changes, and every folder that must change is opened for writing before
/// the first change; a folder whose entry stands already is never opened for writing. After each change the list is read
/// back. A grant with inheritance reaches what lies in the folder already (`SetSecurityInfo`); every other folder changes
/// alone (`SetKernelObjectSecurity`).
///
/// A failure after the first change leaves the grants made before it; [`freigaben_entfernen`] takes those of `sid` out, the
/// entries of the capability stay as on every run.
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Form`] for a SID that is no app container SID, a path without the form, a drive
/// root as work or program folder, or a program folder that may be the work folder ([`winpfad::pfad_gleich`]); the errors
/// of [`faehigkeit_sid`], [`containerordner`], [`programmdaten`] (for `ProfilesDirectory`) and [`nicht_umgelenkt_oeffnen`]; [`Fehler::Fehlt`] for a
/// missing entry of the installer; [`Fehler::NichtFreigegeben`] for a program folder or a parent of only its chain that the
/// container may not use; [`Fehler::ElternOhneEintrag`] for a parent of a project root outside the profiles without the entry
/// `(RA,S)` of the capability that the person may not write (an administrator writes it with `wb laufordner anlegen`);
/// [`Fehler::Offen`] for a folder or a key of a store without a list; [`Fehler::Zurueckgelesen`];
/// [`Fehler::ZuLang`] for a store with more than 4096 keys or 16 levels below it; [`Fehler::Os`] (such as 5 for a folder or a
/// key whose list the person may not change).
pub fn freigaben_setzen(
    sid: &Sid,
    arbeitsordner: &Path,
    programmordner: &[&Path],
    leseordner: &[&Path],
) -> Result<(), Fehler> {
    sys::freigaben(sid, arbeitsordner, programmordner, leseordner, true)
}

/// The counterpart for `einschluss-loeschen`: takes out exactly the entries of `sid` on the folders of [`freigaben_setzen`], also
/// an old entry of `sid` on a parent (RX, or `(RA,S)` per SID). The entries of the capability stay (contract windows-einschluss,
/// addendum "Vorprobe V1", "Fälle"; OPEN 13: the uninstaller removes them). Every other entry stays, also another entry of the
/// same SID. A missing entry is a success (repeatable); a folder without an entry of `sid` is never opened for writing. The
/// program folders and the parents only their chains need are left out: step 6d never writes there. Stand bis 11.12.2026: the
/// entries of `sid` on the program folders and the old entries of `sid` on their parents were taken out too.
///
/// The entries of `sid` on the certificate stores of the person go out with the profile as well: every own entry of `sid` on
/// the keys of [`freigaben_setzen`] that exist, and the check that no entry of `sid` stands on them and on any key below them,
/// own or inherited. The stores do not need the folder of the container; they are worked also when the folders end with an
/// error, and the first error is the result.
///
/// Without a profile of the container (deleted already, or never made) `GetAppContainerFolderPath` answers 0x80070002. Then the
/// folder `Packages` of the person and its parents stand for the chain of the container, and without `Packages` only the other
/// chains are worked; the folder of the profile went with the profile (contract windows-einschluss, addendum of 12.12.2026
/// "Freigaben ohne Profil"). So a second call after a deletion ends with success. Every other answer stays an error. Stand bis
/// 12.12.2026: the call ended with every error of `GetAppContainerFolderPath`; for one day every error fell back.
///
/// # Errors
/// As [`freigaben_setzen`], without [`Fehler::Fehlt`] for an entry of the installer, without [`Fehler::NichtFreigegeben`] and
/// without the answer 0x80070002 for the folder of the container.
pub fn freigaben_entfernen(
    sid: &Sid,
    arbeitsordner: &Path,
    programmordner: &[&Path],
    leseordner: &[&Path],
) -> Result<(), Fehler> {
    sys::freigaben(sid, arbeitsordner, programmordner, leseordner, false)
}

/// For `einschluss-loeschen --schluessel`, a project whose folder no longer exists: takes the entries of `sid` out of the
/// certificate stores of the person, as [`freigaben_entfernen`] does with the folders, and checks that no entry of `sid` stands
/// on those keys and on any key below them (contract windows-einschluss, addendum "Zertifikatsspeicher der Person"). A missing
/// key is skipped. Repeatable.
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Form`] for a SID that is no app container SID; [`Fehler::Offen`] for a key
/// without a list; [`Fehler::Zurueckgelesen`] when an entry of `sid` stays; [`Fehler::ZuLang`] for a store with more than 4096
/// keys or 16 levels below it; [`Fehler::Os`].
pub fn zertifikatspeicher_entfernen(sid: &Sid) -> Result<(), Fehler> {
    sys::zertifikatspeicher(sid, false)
}

/// For the installer, as an administrator or `SYSTEM`: the entry `(RA,S)` without inheritance of the capability [`FAEHIGKEIT`]
/// on the folder of the profiles of the machine (`ProfilesDirectory` of the registry with the rules of [`programmdaten`]) and
/// on the root of its drive (`C:\Users`, `C:\`; contract windows-einschluss, addendum
/// "Vorprobe V1", point 2, table). Both folders are opened for writing before the first change; an entry that stands is not set
/// twice, an old RX entry of the capability goes out; each list is read back.
///
/// # Errors
/// [`Fehler::System`] outside Windows; the errors of [`faehigkeit_sid`] and [`programmdaten`]; [`Fehler::Os`] (5 for an account
/// that may not change the list, such as a standard account); [`Fehler::Zurueckgelesen`].
pub fn installer_freigaben_setzen() -> Result<(), Fehler> {
    sys::installer_freigaben(true)
}

/// For an administrator (`wb laufordner anlegen`; contract windows-einschluss, addendum "Elternordner einer Projektwurzel"):
/// the entry `(RA,S)` without inheritance of the capability [`FAEHIGKEIT`] on every parent of each project root of `wurzeln`,
/// except `C:\Users` and `C:\` (the installer, [`installer_freigaben_setzen`]) and the profile `profil` of the person with every
/// folder inside it. Every folder is opened for writing before the first change, so a missing right changes nothing; an
/// entry is written only where it is missing, no other entry is taken out but an old RX entry of the capability, and each list
/// is read back. Returns each folder with whether its entry was written now (`true`) or stood already (`false`), nearest
/// parent of the first root first.
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Form`] for a root or profile without the form of [`windows_pfad`]; the errors
/// of [`faehigkeit_sid`] and of the folder of the profiles; [`Fehler::Os`] (5 for an account that may not change the list of a
/// parent) and the errors of opening a folder; [`Fehler::Zurueckgelesen`].
pub fn wurzel_eltern_setzen(wurzeln: &[&str], profil: &str) -> Result<Vec<(String, bool)>, Fehler> {
    sys::wurzel_eltern(wurzeln, profil)
}

/// For the uninstaller: takes out exactly the entries of [`installer_freigaben_setzen`]. Repeatable.
///
/// # Errors
/// As [`installer_freigaben_setzen`].
pub fn installer_freigaben_entfernen() -> Result<(), Fehler> {
    sys::installer_freigaben(false)
}

/// Starts `befehl` suspended (`CREATE_SUSPENDED`; any other creation flags of the caller are replaced), lays it into a job of its
/// own with `KILL_ON_JOB_CLOSE` and without `BREAKAWAY_OK`, reads the limits of the job back, checks that the process is in the
/// job, and only then lets its one thread go on. The job handle is held by the returned [`HilfsJob`] alone; when it is dropped,
/// even by a hard end of this process, every process of the job ends (contract windows-einschluss, "Such-Pipe", "Lebensdauer").
/// On every error the process is ended before it ran.
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Job`]; [`Fehler::Fehlt`] for a missing program; [`Fehler::Os`].
pub fn im_job_starten(befehl: &mut Command) -> Result<HilfsJob, Fehler> {
    sys::im_job_starten(befehl)
}

/// Starts `argv[0]` (a full path) with the arguments `argv[1..]` in the folder `ordner`, as [`im_job_starten`] in a job of its own, and
/// hands it the bytes `wert` through a new anonymous pipe (addendum "Kanal der Marke", `rust/spec/start/marke-kanal.md`, sections 3
/// and 5 point 1). The bytes are written and the write end is closed before the process is made, so they must fit into the buffer of
/// the pipe (at most [`KANAL_MAX`]). The process inherits the read end and the standard handles of this process and nothing else
/// (`PROC_THREAD_ATTRIBUTE_HANDLE_LIST`); this process closes its copy of the read end right after. Its environment is exactly
/// `umgebung` and `variable` with the value of the handle of the read end as a decimal number, never `wert`.
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Form`] for an `argv`, a folder or an environment out of form (also when `umgebung`
/// already names `variable`) and for `wert` empty or over [`KANAL_MAX`]; [`Fehler::Job`]; [`Fehler::Fehlt`] for a missing program or
/// folder; [`Fehler::Os`].
pub fn im_job_starten_mit_kanal(
    argv: &[String],
    ordner: &Path,
    umgebung: &[(String, String)],
    variable: &str,
    wert: &[u8],
) -> Result<KanalJob, Fehler> {
    if wert.is_empty() || wert.len() > KANAL_MAX {
        return Err(Fehler::Form);
    }
    sys::im_job_starten_mit_kanal(argv, ordner, umgebung, variable, wert)
}

/// The most bytes [`im_job_starten_mit_kanal`] writes into its pipe: far below the buffer of an anonymous pipe, so the write never
/// waits for a reader.
pub const KANAL_MAX: usize = 1024;

/// Whether the entry `pfad` is writable for the person `konto` or for that person in its app container `container` (contract
/// export-tor, section 13.4, build note for Windows; decision of the owner of that contract, 14.12.2026). The access check of
/// step 6d answers (the checker in `sys::windows`, `AuthZ` on the token of this process), never an own reading of the
/// entries. `Ok(true)` when:
/// - the user of this process is not `konto`, or `container` is `None`;
/// - the list is a null list, or it holds a denial for `ALL APPLICATION PACKAGES`, `ALL RESTRICTED APPLICATION PACKAGES`,
///   `container` or the capability [`FAEHIGKEIT`] (the system does not enforce such a denial beside a grant, measured in the
///   Windows VM on 13.12.2026);
/// - the person alone, or the person in `container`, is granted a right of [`SCHREIBEN_EINTRAG`] (with `oben`, a folder above:
///   [`SCHREIBEN_OBEN`]). In a process that already runs in an app container only its own token is asked; where that token may
///   not read the list of a folder (`READ_CONTROL` refused), the system answers one open per right of the mask, each asked for
///   alone with full sharing and closed at once (decision of the owner of the contract, 14.12.2026). Each open also asks for
///   `SYNCHRONIZE` and `FILE_READ_ATTRIBUTES`, which `CreateFileW` adds anyway; where an open with these two alone is refused,
///   the folder is writable (decision of the owner of the contract, 15.12.2026).
///
/// A grant only for `container` without a right of the person is not writable: the system judges a container as the person and
/// the container together, so the container does not write there either. Links on the way are followed.
///
/// # Errors
/// [`Fehler::Form`] for a path without the form of [`windows_pfad`] or a drive root; [`Fehler::System`] outside Windows;
/// [`Fehler::Fehlt`], [`Fehler::Art`], [`Fehler::Offen`] and [`Fehler::Os`] when the entry or its list cannot be read;
/// [`Fehler::Os`] with the code of the reply when the access check answers with any code but 0 and `ERROR_ACCESS_DENIED`. The
/// caller counts every error as writable (fail closed).
pub fn schreibbar(
    pfad: &Path,
    konto: &Sid,
    container: Option<&Sid>,
    oben: bool,
) -> Result<bool, Fehler> {
    pfad::form(pfad)?;
    sys::schreibbar(pfad, konto, container, oben)
}

/// The SID of the user of this process (`TokenUser` of the token of the process).
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Os`] when the token cannot be read; [`Fehler::Form`] when it holds no valid SID.
pub fn eigene_sid() -> Result<Sid, Fehler> {
    sys::eigene_sid()
}

/// Opens the file or folder `pfad` itself and checks it on the open handle: no reparse point is followed
/// (`FILE_FLAG_OPEN_REPARSE_POINT`), the entry is no reparse point, it is a file on a disk (`art` [`Art::Datei`]) or a folder
/// ([`Art::Ordner`]), its owner is the own user, its access list is protected, holds no inherited entry and no unknown entry,
/// every allowing entry names only the own user or `SYSTEM`, and the own user holds read and write (file, 0600) or full access
/// (folder, 0700). With `lesen` the handle may read the data (a folder: list its entries); a folder is always opened with
/// `FILE_TRAVERSE` as well. The handle does not share deletion, and because it asks for a right to the data (a file with `lesen`,
/// a folder always), the system checks that sharing, so the checked entry cannot be renamed or removed while it is open. A file
/// opened without `lesen` asks for no such right: another open can rename or delete it meanwhile.
///
/// The check covers the entry itself, as `O_NOFOLLOW` does; a link among the parents is the business of [`nicht_umgelenkt`].
///
/// # Errors
/// `pfad` must have the form of [`windows_pfad`] or be a drive root alone; this is checked before the first system call, on
/// every system. So no
/// alternate data stream (`datei:strom`), no UNC share (whose server would report owner and list) and no device path (`\\?\`)
/// is opened.
///
/// # Errors
/// [`Fehler::Form`] for a path without that form (on every system); [`Fehler::System`] outside Windows; [`Fehler::Fehlt`];
/// [`Fehler::Umgelenkt`] for a reparse point; [`Fehler::Art`]; [`Fehler::Fremd`]; [`Fehler::Offen`]; [`Fehler::Os`] for every
/// other error of the system.
pub fn eigen_oeffnen(pfad: &Path, art: Art, lesen: bool) -> Result<File, Fehler> {
    pfad::form(pfad)?;
    sys::eigen_oeffnen(pfad, art, lesen)
}

/// Makes the file or folder `pfad` new, never over an existing entry (`CREATE_NEW`, `CreateDirectoryW`), with the own user as
/// owner and a protected access list with exactly one entry: full access for the own user (for a folder handed down to what is
/// made inside, `(OI)(CI)`). The descriptor is given to the creation itself, so the entry never exists with another list. Then the
/// list is read back from the open handle; unless it is exactly that list, the new entry is removed again and the call fails.
/// A file is returned open for reading and writing, a folder open for listing; neither shares deletion. `pfad` must have the form
/// of [`windows_pfad`] or be a drive root alone, checked before the first system call as in [`eigen_oeffnen`].
///
/// # Errors
/// [`Fehler::Form`] for a path without that form (on every system); [`Fehler::System`] outside Windows; [`Fehler::Besteht`] when
/// the entry exists; [`Fehler::Fehlt`] when the parent is missing; [`Fehler::Zurueckgelesen`] when the list read back is another
/// one; [`Fehler::Os`].
pub fn eigen_anlegen(pfad: &Path, art: Art) -> Result<File, Fehler> {
    pfad::form(pfad)?;
    sys::eigen_anlegen(pfad, art)
}

/// Makes the file or folder `pfad` new like [`eigen_anlegen`], with one reader `leser` (holder contract, section 2.2a, "Rechte der
/// Modellliste"): owner the own user, a protected list that takes nothing from above, with exactly these entries in this order.
/// A folder: full access for the own user handed down, `(OI)(CI)`; "read and traverse" (`0x1200a9`) for `leser` on the folder
/// itself; "read" (`FILE_GENERIC_READ`, `0x120089`) for `leser` handed down to files only, `(OI)(IO)`. A file: full access for the
/// own user and "read" for `leser`. So `leser` lists the folder and reads its files, and never writes, deletes or changes a list
/// or an owner. The descriptor is given to the creation itself; then the list is read back from the open handle, and unless it is
/// exactly that list, the new entry is removed again over the handle and the call fails. Handles as in [`eigen_anlegen`].
///
/// # Errors
/// [`Fehler::Form`] for a path without the form of [`eigen_anlegen`] (on every system) and for `leser` equal to the own user;
/// [`Fehler::System`] outside Windows; [`Fehler::Besteht`]; [`Fehler::Fehlt`] when the parent is missing;
/// [`Fehler::Zurueckgelesen`] when the list read back is another one; [`Fehler::Os`].
pub fn eigen_anlegen_mit_leser(pfad: &Path, art: Art, leser: &Sid) -> Result<File, Fehler> {
    pfad::form(pfad)?;
    sys::eigen_anlegen_mit_leser(pfad, art, leser)
}

/// The throw-away CA of a cloud session (contract 1, "Wegwerf-CA"; contract `modellweg`, 17a.10): a new ephemeral P-256 key pair
/// of CNG that never leaves the process but as the PEM of the result, and the certificate of [`ca::bauen`] for exactly `hosts`,
/// with the common name of `sitzung`, valid from [`ca::VORLAUF`] seconds before `jetzt` (seconds since 1970) for
/// [`ca::LAUFZEIT`] seconds, with its name constraints. The same properties as the CA of `lauf` under Linux (decision of the
/// orchestrator, 11.12.2026).
///
/// # Errors
/// [`Fehler::Form`] for the inputs [`ca::bauen`] refuses (checked before the first system call, on every system);
/// [`Fehler::System`] outside Windows; [`Fehler::Os`] with the status of CNG.
pub fn wegwerf_ca(hosts: &[&str], sitzung: &str, jetzt: i64) -> Result<ca::WegwerfCa, Fehler> {
    let nicht_vor = jetzt.checked_sub(ca::VORLAUF).ok_or(Fehler::Form)?;
    let teile = ca::Teile {
        hosts,
        sitzung,
        nicht_vor,
        nicht_nach: nicht_vor.checked_add(ca::LAUFZEIT).ok_or(Fehler::Form)?,
        grenzen: true,
    };
    ca::form(&teile)?;
    sys::wegwerf_ca(&teile)
}

/// Makes the folder `pfad` new like [`eigen_anlegen_mit_leser`], with one reader `leser` that may also make folders in it: owner
/// the own user, a protected list that takes nothing from above, with exactly these entries in this order. Full access for the
/// own user handed down, `(OI)(CI)`; "read and traverse" and "make a folder" (`0x1200ad`) for `leser` on the folder itself;
/// "read" (`0x120089`) for `leser` handed down to files only, `(OI)(IO)`; "Modify" (`0x1301bf`, without `FILE_DELETE_CHILD`,
/// `WRITE_DAC` and `WRITE_OWNER`) for `leser` handed down to folders only, `(CI)(IO)`. So `leser` reads the folder, makes a folder
/// in it and removes that again (the lock folders `<name>.lock` of a program in the folder), and never adds a file to the folder
/// itself, writes, deletes or renames an entry it did not make, or changes a list or an owner. An entry the own user makes in it
/// with a list of its own keeps that list. The descriptor is given to the creation itself; then the list is read back from the
/// open handle, and unless it is exactly that list, the new folder is removed again over the handle and the call fails. Handles as
/// in [`eigen_anlegen`].
///
/// # Errors
/// As [`eigen_anlegen_mit_leser`].
pub fn eigen_anlegen_mit_unterordnern(pfad: &Path, leser: &Sid) -> Result<File, Fehler> {
    pfad::form(pfad)?;
    sys::eigen_anlegen_mit_unterordnern(pfad, leser)
}

/// Makes the folder `pfad` new like [`eigen_anlegen_mit_leser`], with one reader `leser` that also writes in it (contract
/// `start`, point 11 of "opencode unter Windows", addendum 13.12.2026: the cache of `opencode`): owner the own user, a protected
/// list that takes nothing from above, with exactly these entries in this order. Full access for the own user handed down,
/// `(OI)(CI)`; "read and traverse", "add a file" and "make a folder" (`0x1200af`) for `leser` on the folder itself; "Modify"
/// (`0x1301bf`, without `FILE_DELETE_CHILD`, `WRITE_DAC` and `WRITE_OWNER`) for `leser` handed down to files and folders,
/// `(OI)(CI)(IO)`. So `leser` adds files and folders, changes and removes what it made, and never deletes or renames an entry it
/// did not make, or changes a list or an owner: an entry the own user makes in it with a list of its own (an empty read-only
/// folder of [`eigen_anlegen_mit_leser`]) stays as it is. The descriptor is given to the creation itself; then the list is read
/// back from the open handle, and unless it is exactly that list, the new folder is removed again over the handle and the call
/// fails. Handles as in [`eigen_anlegen`].
///
/// # Errors
/// As [`eigen_anlegen_mit_leser`].
pub fn eigen_anlegen_mit_schreiber(pfad: &Path, leser: &Sid) -> Result<File, Fehler> {
    pfad::form(pfad)?;
    sys::eigen_anlegen_mit_schreiber(pfad, leser)
}

/// Opens an entry made by [`eigen_anlegen_mit_leser`] with the same `leser` and checks it on the open handle, so that a new start
/// of a service takes the entries it made before: no reparse point is followed and the entry is none, it has the art `art`, its
/// owner is the own user, and its list is protected and holds exactly the entries of [`eigen_anlegen_mit_leser`], byte for byte
/// and in that order (an entry of `SYSTEM`, a denying entry or an inherited entry all refuse). With `mit_inhalt` the handle may read
/// the data; a folder is always opened with `FILE_TRAVERSE` as well. The handle does not share deletion; for a folder, and for a
/// file with `mit_inhalt`, the system checks that sharing, so the entry cannot be renamed or deleted while it is held. A link among
/// the parents is the business of [`nicht_umgelenkt`].
///
/// # Errors
/// [`Fehler::Form`] as in [`eigen_anlegen_mit_leser`]; [`Fehler::System`] outside Windows; [`Fehler::Fehlt`];
/// [`Fehler::Umgelenkt`]; [`Fehler::Art`]; [`Fehler::Fremd`] for another owner; [`Fehler::Offen`] for another list (also the own
/// list of [`eigen_anlegen`] and the list of another reader); [`Fehler::Os`].
pub fn eigen_oeffnen_mit_leser(
    pfad: &Path,
    art: Art,
    mit_inhalt: bool,
    leser: &Sid,
) -> Result<File, Fehler> {
    pfad::form(pfad)?;
    sys::eigen_oeffnen_mit_leser(pfad, art, mit_inhalt, leser)
}

/// The judgement of a reader over the list of an entry made by another account with [`eigen_anlegen_mit_leser`] (holder contract,
/// section 2.2a, "Rechte der Modellliste": the person reads its model list), over the bytes of a self-relative security descriptor
/// `bytes` as `GetSecurityInfo` gives them with owner and list. It passes when: the owner is `besitzer` (the SID of the service); the list
/// exists and is protected; no entry is inherited; every entry is an allowing or denying one; every allowing entry names
/// `besitzer` or `leser`; no entry of `leser` gives a right to write data, attributes or extended attributes, to add, to delete
/// the entry or a child, to change list or owner, `ACCESS_SYSTEM_SECURITY`, `MAXIMUM_ALLOWED`, `GENERIC_ALL` or `GENERIC_WRITE`,
/// also not an entry that is only handed down; and one allowing entry of `leser` that counts for the entry itself holds
/// `FILE_GENERIC_READ` (file) or `0x1200a9` (folder). A denying entry may name anyone. A pure function on every system; who calls
/// it, and how the reader reads the descriptor at its handle, is not part of this crate yet (holder contract, OPEN 30).
///
/// # Errors
/// [`Fehler::Fremd`] for another owner (also none) and for `leser` equal to `besitzer`; [`Fehler::Offen`] for every other breach
/// and for bytes without the whole form of a descriptor.
pub fn leser_urteil(bytes: &[u8], besitzer: &Sid, leser: &Sid, art: Art) -> Result<(), Fehler> {
    leser::urteil_bytes(bytes, besitzer, leser, art)
}

/// Opens as the reader a file or folder that the service `besitzer` made with [`eigen_anlegen_mit_leser`] and the own user as reader
/// (holder contract, section 2.2a, "Rechte der Modellliste": the person reads its model list), and judges it on the open handle before
/// a byte of it is read: no reparse point is followed and the entry is none, it is a file on a disk ([`Art::Datei`]) or a folder
/// ([`Art::Ordner`]), and its owner and list pass [`leser_urteil`] with `besitzer` and the own SID as reader. A file is opened to
/// read its data, a folder only to read its attributes and its descriptor. The handle shares reading and deletion, never writing:
/// the service may replace the file by renaming over its name while the reader holds it, and the reader keeps the entry it checked.
/// A folder asks for no right to its data, so the system does not check the sharing for it; the deletion is shared anyway, and
/// while it is held another open may rename or delete it. A link among the parents is not checked: only the service and the administrators write there, and an entry the reader reaches
/// still has to belong to `besitzer` (a person cannot give an entry another owner). The entry must lie on the volume of the folder of
/// Windows, judged at the open handle (decision of the orchestrator, 02.12.2026): a drive prepared elsewhere can carry the service SID,
/// which is the same on every machine.
///
/// # Errors
/// [`Fehler::Form`] for a path without the form of [`windows_pfad`] (on every system); [`Fehler::System`] outside Windows;
/// [`Fehler::Fehlt`]; [`Fehler::Umgelenkt`] for a reparse point; [`Fehler::Art`]; [`Fehler::Volume`] for another volume;
/// [`Fehler::Fremd`] for another owner and for `besitzer` equal to the own user; [`Fehler::Offen`] for a list that breaks
/// [`leser_urteil`]; [`Fehler::Os`] (also error 5 when the own user has no right to read).
pub fn fremd_oeffnen(pfad: &Path, art: Art, besitzer: &Sid) -> Result<File, Fehler> {
    pfad::form(pfad)?;
    sys::fremd_oeffnen(pfad, art, besitzer)
}

/// The data of the file `pfad` of the service `besitzer`, after the checks of [`fremd_oeffnen`] with [`Art::Datei`]: at most
/// `hoechstens` bytes. A file with more bytes refuses whole; nothing of it is returned.
///
/// # Errors
/// As [`fremd_oeffnen`]; [`Fehler::ZuLang`] for more than `hoechstens` bytes; [`Fehler::Os`] for a fault of reading.
pub fn fremd_lesen(pfad: &Path, besitzer: &Sid, hoechstens: u64) -> Result<Vec<u8>, Fehler> {
    pfad::form(pfad)?;
    sys::fremd_lesen(pfad, besitzer, hoechstens)
}

/// The canonical path of the open handle `griff` (`GetFinalPathNameByHandleW`, normalized, with the DOS name of the volume): the
/// long names of every segment, with the prefix `\\?\`.
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Form`] when the path is not valid UTF-16; [`Fehler::Os`].
pub fn kanonisch(griff: &File) -> Result<String, Fehler> {
    sys::kanonisch(griff)
}

/// The folder key ([`ordner_schluessel`]) of the open work folder `griff`: from its final path ([`kanonisch`]) without the
/// prefix `\\?\`, in the spelling on the disk. The starter calls it as the person before step 6d, never the agent in the
/// container (there `GetFinalPathNameByHandleW` fails with error 5).
///
/// # Errors
/// [`Fehler::System`] outside Windows; the errors of [`kanonisch`]; [`Fehler::Umgelenkt`] for a final path of a UNC share or a
/// volume without a drive letter; [`Fehler::Form`] for a drive root.
pub fn ordner_schluessel_von(griff: &File) -> Result<String, Fehler> {
    name::schluessel_aus_endpfad(&sys::kanonisch(griff)?)
}

/// Whether the open handle `griff` is the entry at `pfad` without a redirection: its canonical path ([`kanonisch`]) without the
/// prefix `\\?\` is equal to `pfad` by `CompareStringOrdinal` with `bIgnoreCase` TRUE (the upper-case table of the system, as
/// NTFS uses it; `ß`, umlauts, `ı` and `İ` are allowed). A link, a junction or a mount point on the way, a short 8.3 name, a
/// UNC path and a volume without a drive letter all differ. `pfad` must have the form of [`windows_pfad`] or be a drive root
/// alone (a parent of a work folder).
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Form`] when `pfad` has not that form; [`Fehler::Umgelenkt`]; the errors of
/// [`kanonisch`].
pub fn nicht_umgelenkt(pfad: &Path, griff: &File) -> Result<(), Fehler> {
    sys::nicht_umgelenkt(pfad, griff)
}

/// Opens `pfad` (links on the way are followed, so that the canonical path shows them), checks that it is a file on a disk or a
/// folder as `art` says, and that it is not redirected ([`nicht_umgelenkt`]). The handle reads attributes and the security
/// descriptor, a folder also asks for `FILE_TRAVERSE` as in [`ordner_oeffnen`]; it does not share deletion. So a held folder cannot
/// be renamed or deleted; a held file asks for no right to its data, and another open can rename or delete it meanwhile.
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Form`]; [`Fehler::Fehlt`]; [`Fehler::Art`]; [`Fehler::Umgelenkt`];
/// [`Fehler::Os`].
pub fn nicht_umgelenkt_oeffnen(pfad: &Path, art: Art) -> Result<File, Fehler> {
    sys::nicht_umgelenkt_oeffnen(pfad, art)
}

// ---- Part D: the sign-in under Windows (contract 9, section 3d; `werkbank-anmelden`) -----------------------------------------

/// The folder `%LOCALAPPDATA%` of the user of this process: `<profilordner>\AppData\Local` from [`profilordner`], never from the
/// environment (decision of the orchestrator, 02.12.2026: step 6b refuses it as a project root, so it serves a decision). The path
/// has the form of [`windows_pfad`]. alt: `SHGetKnownFolderPath(FOLDERID_LocalAppData)`, "never from the environment"; measured in
/// a VM (02.12.2026), that call follows `USERPROFILE` (a changed one gave `0x80070003`; a folder prepared there would have been
/// taken).
///
/// # Errors
/// As [`profilordner`].
pub fn lokale_appdaten() -> Result<std::path::PathBuf, Fehler> {
    sys::lokale_appdaten()
}

/// Deletes the own folder `pfad` with everything below it, only through handles. The folder is opened without following a
/// reparse point and checked as [`eigen_oeffnen`] checks an own folder (owner the own user, protected list of the own user and
/// `SYSTEM`); its path must not be redirected ([`nicht_umgelenkt`]). Each entry below is opened by its name relative to the handle
/// of its held parent folder (`NtOpenFile` with `RootDirectory` and `FILE_OPEN_REPARSE_POINT`, never by a path), so a folder on the
/// way that became a reparse point after it was opened is not followed, and it is marked for deletion on its handle
/// (`FileDispositionInfoEx` with POSIX semantics and without regard to the read-only attribute; where the volume does not know it,
/// `FileDispositionInfo`). A folder that is no
/// reparse point is emptied first and must not be redirected either; a reparse point goes as itself, its target stays. Every held
/// folder does not share deletion, so no folder on the way can be renamed or replaced while the delete runs.
///
/// # Errors
/// [`Fehler::Form`] for a path without the form of [`windows_pfad`] (on every system, before the first system call; so also an
/// entry below whose name breaks the form); [`Fehler::System`] outside Windows; [`Fehler::Fehlt`]; [`Fehler::Umgelenkt`] when the
/// folder itself is a reparse point or a folder is redirected; [`Fehler::Art`]; [`Fehler::Fremd`]; [`Fehler::Offen`];
/// [`Fehler::Os`] when an entry cannot be opened or deleted. A failure leaves what was not deleted yet.
pub fn eigen_loeschen(pfad: &Path) -> Result<(), Fehler> {
    pfad::form(pfad)?;
    sys::eigen_loeschen(pfad)
}

/// Deletes the folder `pfad` of the own user with everything below it, as [`eigen_loeschen`] does, but with a weaker check of the
/// folder itself: owner the own user, a protected list without inherited entries, and an allowing entry of the own user with full
/// access for the folder itself; other allowing entries may stand. For the session folder of a start (contract 1, "konfig von
/// pi"): the grants give it and its `konfig` entries of the app container and of its capability, so [`eigen_loeschen`] refuses
/// them. Every entry below is opened relative to the handle of its held parent folder without following a reparse point, as in
/// [`eigen_loeschen`]; a reparse point goes as itself, its target stays.
///
/// # Errors
/// As [`eigen_loeschen`].
pub fn besessen_loeschen(pfad: &Path) -> Result<(), Fehler> {
    pfad::form(pfad)?;
    sys::besessen_loeschen(pfad)
}

/// Whether the process `pid` lives (`OpenProcess` with `PROCESS_QUERY_LIMITED_INFORMATION`, `GetExitCodeProcess`): `Some(true)` for
/// a running process; `Some(false)` for an ended one, for an id without a process and for a process the user may not open (it is
/// not the user's); `None` for every other answer (the caller counts it as living). Outside Windows always `None`.
#[must_use]
pub fn prozess_lebt(pid: u32) -> Option<bool> {
    sys::prozess_lebt(pid)
}

/// Takes the three console events `CTRL_C_EVENT` (0), `CTRL_BREAK_EVENT` (1) and `CTRL_CLOSE_EVENT` (2) for this process
/// (`SetConsoleCtrlHandler`): the handler notes the first event for [`konsolenereignis`] and keeps the process running. For
/// `CTRL_CLOSE_EVENT` it waits up to 4.5 s before it returns, because the system ends the process when the handler returns; the
/// process uses the time to end its child and delete what it made, and ends itself. Other events are left to the system.
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Os`] when the handler cannot be set.
pub fn konsolenereignisse_fangen() -> Result<(), Fehler> {
    sys::konsolenereignisse_fangen()
}

/// The first console event taken by [`konsolenereignisse_fangen`] (0, 1 or 2), or `None` while none came. Outside Windows always
/// `None`.
#[must_use]
pub fn konsolenereignis() -> Option<u32> {
    sys::konsolenereignis()
}

/// The number of processes attached to the console of this process (`GetConsoleProcessList`): 1 when the console belongs to
/// this process alone (Windows makes one for a console program started from Explorer, and it closes with the process), 2 or
/// more when it is shared, 0 without a console, after a failed call and outside Windows.
#[must_use]
pub fn konsole_prozesse() -> u32 {
    sys::konsole_prozesse()
}

/// Shows a message window (`MessageBoxW`, one button, the icon of an error) with the title `titel` and the text `text`, and
/// returns after the click. It blocks: only for a program that ends and whose line on stderr nobody reads.
///
/// # Errors
/// [`Fehler::Form`] when `titel` or `text` holds NUL, on every system; [`Fehler::System`] outside Windows; [`Fehler::Os`] with
/// the Win32 error of a failed call.
pub fn meldungsfenster(titel: &str, text: &str) -> Result<(), Fehler> {
    if titel.contains('\0') || text.contains('\0') {
        return Err(Fehler::Form);
    }
    sys::meldungsfenster(titel, text)
}

// ---- The conversations of "Lauf starten": renaming without replacing (contract 1, step 8) --------------------------------------

/// Renames the own folder `alt` to `neu` inside the held folder `ordner`, never over an existing entry. `ordner` is a folder opened
/// with [`eigen_oeffnen`] and held by the caller; `alt` is the path of an entry directly inside it. The call opens `alt` without
/// following a reparse point and with `DELETE`, checks it on that handle like [`eigen_oeffnen`] with [`Art::Ordner`], checks that
/// its final path lies directly in the final path of `ordner`, and renames it at that handle (`NtSetInformationFile` with
/// `FileRenameInformationEx`, only the flag `FILE_RENAME_POSIX_SEMANTICS`, without `REPLACE_IF_EXISTS`), the new name relative to
/// `ordner` (`RootDirectory`), never a path. So the folder renamed is the one checked, a junction in place of a folder above
/// `ordner` does not redirect the new name, and an entry of any kind at `neu` (file, folder, empty folder, junction) makes the
/// call fail.
///
/// # Errors
/// [`Fehler::Form`] for an `alt` without the form of [`windows_pfad`] or a `neu` that is not one segment (on every system);
/// [`Fehler::System`] outside Windows; [`Fehler::Fehlt`] when `alt` is missing; [`Fehler::Umgelenkt`] for a reparse point at
/// `alt` or an `alt` outside `ordner`; [`Fehler::Art`]; [`Fehler::Fremd`]; [`Fehler::Offen`]; [`Fehler::Besteht`] when an entry is
/// at `neu`; [`Fehler::Os`].
pub fn eigen_umbenennen(ordner: &File, alt: &Path, neu: &str) -> Result<(), Fehler> {
    pfad::form(alt)?;
    if !pfad::glied_gut(neu) {
        return Err(Fehler::Form);
    }
    sys::eigen_umbenennen(ordner, alt, neu)
}

/// Moves the own folder `quelle` to the path `ziel` on the same volume, never over an existing entry: the conversation of a
/// session between its place at rest and the session folder. `quelle` is opened and checked as in [`eigen_umbenennen`] (owner the
/// own user, a protected list of the own user and `SYSTEM` only) and must not be redirected ([`nicht_umgelenkt`]). The folder of
/// `ziel` is checked as [`besessen_loeschen`] checks its folder, since the session folder carries entries of the app container,
/// and must not be redirected either; both stay held, and the new name is relative to its handle. The move keeps the list of
/// the folder and of everything in it.
///
/// # Errors
/// [`Fehler::Form`] for a path without the form of [`windows_pfad`] (on every system); [`Fehler::System`] outside Windows;
/// [`Fehler::Fehlt`]; [`Fehler::Umgelenkt`]; [`Fehler::Art`]; [`Fehler::Fremd`]; [`Fehler::Offen`]; [`Fehler::Besteht`] when an
/// entry is at `ziel`; [`Fehler::Os`], also while an entry below `quelle` is open.
pub fn eigen_verschieben(quelle: &Path, ziel: &Path) -> Result<(), Fehler> {
    pfad::form(quelle)?;
    pfad::form(ziel)?;
    sys::eigen_verschieben(quelle, ziel)
}

/// Writes the list of the folder `pfad` and of every entry below it. With `schreiber`, an app container SID, the folder gets the
/// form of [`eigen_anlegen_mit_schreiber`] and every entry below "Modify" for the writer beside the own user; without one only the
/// own user stands in every list, so no container reaches the tree, also not by a path it knows. The folder must be one of the
/// own user as [`besessen_loeschen`] asks and must not be redirected. Every entry below is opened relative to the handle of its
/// held folder without following a reparse point, and its list is written on that handle alone: the system hands nothing down, so
/// no junction in the tree carries an entry out of it. The whole tree is checked before the first list is written. Calling it
/// again after a stop in between gives the same end.
///
/// # Errors
/// [`Fehler::Form`] for a path without the form of [`windows_pfad`] or a `schreiber` that is no app container SID (on every
/// system); [`Fehler::System`] outside Windows; [`Fehler::Fehlt`]; [`Fehler::Umgelenkt`] for a reparse point at `pfad` or below;
/// [`Fehler::Fremd`] for an entry of another owner; [`Fehler::Offen`] for a folder `pfad` open to inheritance and for a file with
/// a second name; [`Fehler::Zurueckgelesen`]; [`Fehler::Os`].
pub fn eigen_baum_freigeben(pfad: &Path, schreiber: Option<&Sid>) -> Result<(), Fehler> {
    pfad::form(pfad)?;
    if schreiber.is_some_and(|s| !s.ist_appcontainer()) {
        return Err(Fehler::Form);
    }
    sys::eigen_baum_freigeben(pfad, schreiber)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A reader that gives at most `stueck` bytes per call: the stream reaches CNG in many pieces.
    #[cfg(windows)]
    struct Stueckweise<R> {
        innen: R,
        stueck: usize,
    }

    #[cfg(windows)]
    impl<R: std::io::Read> std::io::Read for Stueckweise<R> {
        fn read(&mut self, puffer: &mut [u8]) -> std::io::Result<usize> {
            let n = puffer.len().min(self.stueck);
            self.innen.read(&mut puffer[..n])
        }
    }

    /// The sha256 of a stream: outside Windows `System` (fail closed); under Windows the vectors of FIPS 180-4, one million `a`
    /// in one piece and in pieces of 7 bytes, and the limit: one byte more than `max` refuses with `ZuLang`, exactly `max`
    /// passes.
    #[test]
    fn sha256_strom_vektoren_stuecke_und_grenze() {
        #[cfg(not(windows))]
        assert_eq!(sha256_strom(&mut &b"abc"[..], 3), Err(Fehler::System));
        #[cfg(windows)]
        {
            use std::io::Read;
            assert_eq!(
                sha256_strom(&mut &b""[..], 0).as_deref(),
                Ok("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
            );
            assert_eq!(
                sha256_strom(&mut &b"abc"[..], 3).as_deref(),
                Ok("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
            );
            assert_eq!(
                sha256_strom(
                    &mut &b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"[..],
                    56
                )
                .as_deref(),
                Ok("248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1")
            );
            let million = "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0";
            assert_eq!(
                sha256_strom(&mut std::io::repeat(b'a').take(1_000_000), 1_000_000).as_deref(),
                Ok(million)
            );
            let mut stueckweise = Stueckweise {
                innen: std::io::repeat(b'a').take(1_000_000),
                stueck: 7,
            };
            assert_eq!(
                sha256_strom(&mut stueckweise, 1_000_000).as_deref(),
                Ok(million)
            );
            // more than one piece of 1 MiB: 3 MiB and 5 bytes of `a` against the same bytes in pieces of 7
            let lang = 3 * (1 << 20) + 5;
            let ganz = sha256_strom(&mut std::io::repeat(b'a').take(lang), lang);
            let mut stueckweise = Stueckweise {
                innen: std::io::repeat(b'a').take(lang),
                stueck: 7,
            };
            assert!(ganz.is_ok());
            assert_eq!(sha256_strom(&mut stueckweise, lang), ganz);
            assert_eq!(
                sha256_strom(&mut std::io::repeat(b'a').take(1_000_000), 999_999),
                Err(Fehler::ZuLang)
            );
            // one other byte at the same length gives another sum
            let mut anders = vec![b'a'; 1_000_000];
            anders[500_000] = b'b';
            assert_ne!(
                sha256_strom(&mut &anders[..], 1_000_000).as_deref(),
                Ok(million)
            );
        }
    }

    /// A title or a text with NUL is refused before the call, on every system; outside Windows the window is `System` and the
    /// console has no process.
    #[test]
    fn meldungsfenster_ohne_nul_und_ausserhalb_von_windows_system() {
        assert_eq!(meldungsfenster("t\0", "x"), Err(Fehler::Form));
        assert_eq!(meldungsfenster("t", "x\0y"), Err(Fehler::Form));
        #[cfg(not(windows))]
        {
            assert_eq!(meldungsfenster("t", "x"), Err(Fehler::System));
            assert_eq!(konsole_prozesse(), 0);
        }
    }

    /// The managed checks refuse a path without the form before the first system call, on every system; outside Windows a path
    /// with the form gives `System`, and the folder `ProgramData` is `System` too.
    #[test]
    fn verwaltet_und_eltern_verlangen_die_pfadform() {
        let leser = Sid::system();
        for p in [
            r"C:\ProgramData\x:strom",
            r"\\server\share\x",
            r"\\?\C:\x",
            "",
        ] {
            let p = Path::new(p);
            assert_eq!(
                verwaltet_oeffnen(p, Art::Datei, &leser).err(),
                Some(Fehler::Form),
                "{p:?}"
            );
            assert_eq!(
                verwaltet_oeffnen(p, Art::Ordner, &leser).err(),
                Some(Fehler::Form),
                "{p:?}"
            );
            assert_eq!(eltern_oeffnen(p).err(), Some(Fehler::Form), "{p:?}");
            for art in [Art::Datei, Art::Ordner] {
                assert_eq!(
                    verwaltet_anlegen_mit_leser(p, art, &leser).err(),
                    Some(Fehler::Form),
                    "{p:?}"
                );
            }
        }
        // the administrators and SYSTEM are no reader of a managed entry, refused before the first system call
        let lauf = Path::new(r"C:\ProgramData\agent-workbench\lauf\S-1-5-21-1-2-3-1001");
        for verwaltung in [Sid::administratoren(), Sid::system()] {
            for art in [Art::Datei, Art::Ordner] {
                assert_eq!(
                    verwaltet_anlegen_mit_leser(lauf, art, &verwaltung).err(),
                    Some(Fehler::Form)
                );
            }
        }
        #[cfg(not(windows))]
        {
            let person = Sid::aus_text("S-1-5-21-1-2-3-1001").expect("form");
            for art in [Art::Datei, Art::Ordner] {
                assert_eq!(
                    verwaltet_anlegen_mit_leser(lauf, art, &person).err(),
                    Some(Fehler::System)
                );
            }
            assert_eq!(erhoeht(), Err(Fehler::System));
            assert_eq!(konto_person("beispiel"), Err(Fehler::System));
            assert_eq!(sid_person(&person), Err(Fehler::System));
            let gut = Path::new(r"C:\ProgramData\agent-workbench\halter\halter.json");
            assert_eq!(
                verwaltet_oeffnen(gut, Art::Datei, &leser).err(),
                Some(Fehler::System)
            );
            assert_eq!(eltern_oeffnen(gut).err(), Some(Fehler::System));
            assert_eq!(programmdaten().err(), Some(Fehler::System));
            assert_eq!(
                ungefolgt_oeffnen(gut, Art::Datei).err(),
                Some(Fehler::System)
            );
            assert_eq!(profil_von(&person), Err(Fehler::System));
        }
    }

    /// Renaming without replacing refuses an old path without the form and a new name that is not one segment before the first
    /// system call, on every system; outside Windows the rest is `System`.
    #[test]
    fn umbenennen_verlangt_pfadform_und_ein_glied() {
        // a folder as a stand-in handle: under Windows `File::open` opens no folder (Os 3 in the VM on 13.12.2026), so there it is
        // opened with backup semantics, as the tests of `sys::windows` open the temp folder
        #[cfg(windows)]
        let ordner = {
            use std::os::windows::fs::OpenOptionsExt;
            std::fs::OpenOptions::new()
                .read(true)
                .custom_flags(konst::FILE_FLAG_BACKUP_SEMANTICS)
                .open(std::env::temp_dir())
                .expect("a folder as a stand-in handle")
        };
        #[cfg(not(windows))]
        let ordner = File::open(std::env::temp_dir()).expect("a folder as a stand-in handle");
        let gut = Path::new(r"C:\Users\beispiel\gespraeche\s-1");
        for p in [r"\\?\C:\x\s-1", r"C:\x\s-1:strom", "s-1", ""] {
            assert_eq!(
                eigen_umbenennen(&ordner, Path::new(p), "s-2"),
                Err(Fehler::Form),
                "{p:?}"
            );
        }
        // one case for each form the new name must not have (direction of the orchestrator for the rename relative to the handle):
        // a separator, a stream, NUL, a dot segment, empty, longer than 255
        let zu_lang = "a".repeat(256);
        for neu in [
            "",
            ".",
            "..",
            r"a\s-2",
            "a/s-2",
            "s-2:strom",
            "s-\u{0}2",
            "NUL",
            zu_lang.as_str(),
        ] {
            assert_eq!(
                eigen_umbenennen(&ordner, gut, neu),
                Err(Fehler::Form),
                "{neu:?}"
            );
        }
        #[cfg(not(windows))]
        assert_eq!(eigen_umbenennen(&ordner, gut, "s-2"), Err(Fehler::System));
    }

    /// The files of the chain: every check before the first system call ends with `Form` on every system (a reading creation, a
    /// bad name, a folder whose name is no SID of a person, a path without the form); outside Windows the rest is `System`.
    #[test]
    fn protokoll_datei_vor_dem_system() {
        let o = Path::new(r"C:\ProgramData\agent-workbench\protokoll\S-1-5-21-1-2-3-1001");
        let ordner =
            File::open(std::env::current_exe().expect("own program")).expect("some open file");
        let anlegen = |p: &Path, n: &str, z| protokoll_datei_anlegen(&ordner, p, n, z).err();
        for z in [Zugriff::Anhaengen, Zugriff::Sperre, Zugriff::Lesen] {
            for name in ["", "a:b", r"a\b", "..", "a."] {
                assert_eq!(anlegen(o, name, z), Some(Fehler::Form), "{name:?}");
                assert_eq!(
                    protokoll_datei_oeffnen(o, name, z).err(),
                    Some(Fehler::Form),
                    "{name:?}"
                );
            }
            let fremd_ordner = [
                r"C:\ProgramData\agent-workbench\protokoll".to_owned(),
                format!(r"C:\ProgramData\x\{}", Sid::system().text()),
                format!(r"C:\ProgramData\x\{}", dienst_sid(MODELLWEG_DIENST).text()),
                r"\\?\C:\x\S-1-5-21-1-2-3-1001".to_owned(),
            ];
            for p in &fremd_ordner {
                let p = Path::new(p);
                assert_eq!(anlegen(p, "a.jsonl", z), Some(Fehler::Form), "{p:?}");
                assert_eq!(
                    protokoll_datei_oeffnen(p, "a.jsonl", z).err(),
                    Some(Fehler::Form),
                    "{p:?}"
                );
            }
        }
        assert_eq!(anlegen(o, "a.jsonl", Zugriff::Lesen), Some(Fehler::Form));
        #[cfg(not(windows))]
        {
            for z in [Zugriff::Anhaengen, Zugriff::Sperre] {
                assert_eq!(anlegen(o, "a.jsonl", z), Some(Fehler::System));
            }
            for z in [Zugriff::Anhaengen, Zugriff::Sperre, Zugriff::Lesen] {
                assert_eq!(
                    protokoll_datei_oeffnen(o, "a.jsonl", z).err(),
                    Some(Fehler::System)
                );
            }
            assert_eq!(link_zahl(&ordner), Err(Fehler::System));
        }
    }

    /// The log folder: a path without the form and the administrators or `SYSTEM` as the person are refused before the first
    /// system call, on every system; outside Windows a path with the form gives `System`.
    #[test]
    fn protokoll_verlangt_pfadform_und_person() {
        let person = Sid::aus_text("S-1-5-21-1-2-3-1001").expect("form");
        for p in [
            r"C:\ProgramData\x:strom",
            r"\\server\share\x",
            r"\\?\C:\x",
            "",
        ] {
            let p = Path::new(p);
            assert_eq!(
                protokoll_anlegen(p, &person).err(),
                Some(Fehler::Form),
                "{p:?}"
            );
            assert_eq!(
                protokoll_oeffnen(p, &person).err(),
                Some(Fehler::Form),
                "{p:?}"
            );
        }
        let gut = Path::new(r"C:\ProgramData\agent-workbench\protokoll\S-1-5-21-1-2-3-1001");
        for verwaltung in [
            Sid::administratoren(),
            Sid::system(),
            dienst_sid(MODELLWEG_DIENST),
        ] {
            assert_eq!(
                protokoll_anlegen(gut, &verwaltung).err(),
                Some(Fehler::Form)
            );
            assert_eq!(
                protokoll_oeffnen(gut, &verwaltung).err(),
                Some(Fehler::Form)
            );
        }
        // the one source of the list, word for word (gate 1 of the decision)
        assert_eq!(
            protokoll_sddl(&person),
            "O:BAG:SYD:P(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)(A;OICI;0x1301bf;;;S-1-5-21-1-2-3-1001)\
             (A;OICI;0x1301bf;;;S-1-5-80-3182365524-4227432959-46960747-2518925901-3894446873)"
        );
        assert_eq!(
            dienst_sid("TrustedInstaller").text(),
            "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464"
        );
        #[cfg(not(windows))]
        {
            assert_eq!(protokoll_anlegen(gut, &person).err(), Some(Fehler::System));
            assert_eq!(protokoll_oeffnen(gut, &person).err(), Some(Fehler::System));
        }
    }

    /// `ordner_oeffnen` checks the form of the path on every system; outside Windows the known folders and the opening refuse with
    /// `Fehler::System`, and `pfad_gleich_ordinal` is `false` even for equal texts (fail closed).
    #[test]
    fn ordner_und_vergleich_fuer_lauf_unter_windows() {
        for p in [r"C:\x:strom", r"\\server\share\x", r"\\?\C:\x", "x", ""] {
            assert_eq!(
                ordner_oeffnen(Path::new(p)).err(),
                Some(Fehler::Form),
                "{p:?}"
            );
        }
        #[cfg(not(windows))]
        {
            for p in [r"C:\heim\beispiel", r"C:\"] {
                assert_eq!(
                    ordner_oeffnen(Path::new(p)).err(),
                    Some(Fehler::System),
                    "{p:?}"
                );
            }
            assert_eq!(profilordner(), Err(Fehler::System));
            assert_eq!(windows_ordner(), Err(Fehler::System));
            assert_eq!(programme_ordner(), Err(Fehler::System));
            assert_eq!(lokale_appdaten(), Err(Fehler::System));
            for weg in [
                ShellWeg::Standard,
                ShellWeg::OhneAufloesen,
                ShellWeg::MitToken,
            ] {
                assert_eq!(programmdaten_shell(weg), Err(Fehler::System), "{weg:?}");
            }
            for (a, b) in [
                ("k", "K"),
                ("k", "k"),
                ("", ""),
                (r"C:\heim\beispiel", r"C:\heim\beispiel"),
            ] {
                assert!(!pfad_gleich_ordinal(a, b), "{a:?} {b:?}");
            }
        }
    }

    /// The reader of an entry of a service refuses a path without the form before the first system call, on every system: no alternate
    /// data stream, no UNC share, no device path, no empty path.
    #[test]
    fn fremd_verlangt_die_pfadform() {
        let dienst = Sid::aus_text("S-1-5-80-1-2-3-4-5").expect("form");
        for p in [
            r"C:\ProgramData\agent-workbench\halter\modellwahl\x:strom",
            r"\\server\share\x",
            r"\\?\C:\x",
            "",
        ] {
            let p = Path::new(p);
            for art in [Art::Datei, Art::Ordner] {
                assert_eq!(
                    fremd_oeffnen(p, art, &dienst).err(),
                    Some(Fehler::Form),
                    "{p:?}"
                );
            }
            assert_eq!(fremd_lesen(p, &dienst, 16), Err(Fehler::Form), "{p:?}");
        }
    }

    /// The text size of the person is a setting of Windows only; elsewhere the reading refuses.
    #[test]
    #[cfg(not(windows))]
    fn textgroesse_ausserhalb_von_windows() {
        assert_eq!(textgroesse(), Err(Fehler::System));
    }

    /// The two parts of the core image step refuse outside Windows (fail closed), and the judgement of the public parts gives the
    /// codes of `wb-dienst` and `wb-bruecke`.
    #[test]
    fn teile_des_kernabbild_schritts() {
        #[cfg(not(windows))]
        {
            assert!(!wer_ausschliessen());
            assert_eq!(localdumps_lesen(), Err(2));
            assert_eq!(
                dumpcount_urteil(localdumps_lesen()).map_err(Kernabbildfehler::code),
                Err("kernabbild.localdumps_fehlt")
            );
            assert_eq!(
                kernabbild_abschirmen().map_err(Kernabbildfehler::code),
                Err("kernabbild.wer_ausschluss")
            );
        }
        assert_eq!(dumpcount_urteil(Ok((REG_DWORD, vec![0; 4]))), Ok(()));
        assert_eq!(
            dumpcount_urteil(Ok((REG_DWORD, vec![1, 0, 0, 0]))).map_err(Kernabbildfehler::code),
            Err("kernabbild.localdumps_wert")
        );
        assert_eq!(
            dumpcount_urteil(Ok((1, vec![0; 4]))).map_err(Kernabbildfehler::code),
            Err("kernabbild.localdumps_typ")
        );
        assert_eq!(REG_DWORD, 4);
    }

    /// A path without the form is refused before the first system call, on every system: outside Windows the error is `Form`,
    /// not the fixed `System`. Counter probe: a path with the form reaches the system (`System` outside Windows).
    #[test]
    fn eigen_oeffnen_und_anlegen_verlangen_die_pfadform() {
        for p in [
            r"C:\Users\beispiel\start.json:strom",
            r"C:\Users\beispiel\start.json::$DATA",
            r"\\server\share\start.json",
            r"\\?\C:\Users\beispiel\start.json",
            r"\\?\UNC\server\share\start.json",
            r"\\.\C:\Users\beispiel\start.json",
            r"C:\Users\beispiel\NUL",
            r"C:\Users\beispiel\",
            r"C:Users\beispiel",
            "",
        ] {
            let p = Path::new(p);
            for art in [Art::Datei, Art::Ordner] {
                assert_eq!(
                    eigen_oeffnen(p, art, true).err(),
                    Some(Fehler::Form),
                    "{p:?}"
                );
                assert_eq!(
                    eigen_oeffnen(p, art, false).err(),
                    Some(Fehler::Form),
                    "{p:?}"
                );
                assert_eq!(eigen_anlegen(p, art).err(), Some(Fehler::Form), "{p:?}");
                let leser = Sid::system();
                assert_eq!(
                    eigen_anlegen_mit_leser(p, art, &leser).err(),
                    Some(Fehler::Form),
                    "{p:?}"
                );
                assert_eq!(
                    eigen_oeffnen_mit_leser(p, art, false, &leser).err(),
                    Some(Fehler::Form),
                    "{p:?}"
                );
            }
        }
        #[cfg(not(windows))]
        {
            let gut = Path::new(r"C:\Users\beispiel\start.json");
            assert_eq!(
                eigen_oeffnen(gut, Art::Datei, true).err(),
                Some(Fehler::System)
            );
            assert_eq!(eigen_anlegen(gut, Art::Datei).err(), Some(Fehler::System));
        }
    }

    /// The time limit and the loopback address are checked before the first system call, on every system: a limit of zero is
    /// `Frist`, an endless one `Form`, an address that is not loopback `Form`. Counter probes: under Windows the usual limit and
    /// a loopback address reach the system (outside Windows `System`, in the test below).
    #[test]
    fn frist_und_adresse_vor_dem_system() {
        assert_eq!(
            steuer_anfrage_mit_frist(STEUER_PIPE, &Sid::system(), b"{}", Duration::ZERO),
            Err(Fehler::Frist)
        );
        assert_eq!(
            steuer_anfrage_mit_frist(STEUER_PIPE, &Sid::system(), b"{}", Duration::MAX),
            Err(Fehler::Form)
        );
        assert_eq!(STEUER_FRIST, Duration::from_secs(3));
        for a in [
            "0.0.0.0:0",
            "[::]:0",
            "192.0.2.2:4242",
            "[::ffff:127.0.0.1]:0",
            "127.0.0.2:0",
        ] {
            let a: SocketAddr = a.parse().expect("address");
            assert_eq!(tcp_hoerer_exklusiv(a).err(), Some(Fehler::Form), "{a}");
        }
    }

    /// The judgement of the reader over a descriptor, called through the public function: the built list passes for its
    /// owner and reader; another owner, a reader equal to the owner and bytes without the form of a descriptor do not.
    #[test]
    fn leser_urteil_ueber_die_oeffentliche_funktion() {
        let dienst = Sid::aus_text("S-1-5-80-1-2-3-4-5").expect("form");
        let person = Sid::aus_text("S-1-5-21-1-2-3-1001").expect("form");
        let fremder = Sid::aus_text("S-1-5-21-1-2-3-1002").expect("form");
        for art in [Art::Datei, Art::Ordner] {
            let bytes = leser::beschreibung(&dienst, &person, art);
            assert_eq!(leser_urteil(&bytes, &dienst, &person, art), Ok(()));
            assert_eq!(
                leser_urteil(&bytes, &fremder, &person, art),
                Err(Fehler::Fremd)
            );
            assert_eq!(
                leser_urteil(&bytes, &dienst, &dienst, art),
                Err(Fehler::Fremd)
            );
            assert_eq!(leser_urteil(&[], &dienst, &person, art), Err(Fehler::Offen));
            assert_eq!(
                leser_urteil(&bytes[..bytes.len() - 1], &dienst, &person, art),
                Err(Fehler::Offen)
            );
        }
    }

    /// The delete of an own folder refuses a path without the form on every system, before the first system call; outside
    /// Windows a path with the form gives `System`, and the other calls of the last group refuse in the same way: the drive of
    /// the system has no own target, no process is known to live, no console event came and none can be taken.
    #[test]
    fn loeschen_prozess_und_konsole_ausserhalb_von_windows() {
        for p in [
            r"C:\Users\beispiel\x:strom",
            r"\\server\share\x",
            r"\\?\C:\x",
            "",
        ] {
            assert_eq!(eigen_loeschen(Path::new(p)), Err(Fehler::Form), "{p:?}");
            assert_eq!(besessen_loeschen(Path::new(p)), Err(Fehler::Form), "{p:?}");
        }
        #[cfg(not(windows))]
        {
            assert_eq!(
                eigen_loeschen(Path::new(r"C:\Users\beispiel\x")),
                Err(Fehler::System)
            );
            assert_eq!(
                besessen_loeschen(Path::new(r"C:\Users\beispiel\x")),
                Err(Fehler::System)
            );
            assert_eq!(systemlaufwerk_eigen(), Err(Fehler::System));
            for pid in [0, 1, std::process::id(), u32::MAX] {
                assert_eq!(prozess_lebt(pid), None, "{pid}");
            }
            assert_eq!(konsolenereignisse_fangen(), Err(Fehler::System));
            assert_eq!(konsolenereignis(), None);
        }
    }

    /// Outside Windows every function refuses with the fixed error.
    #[cfg(not(windows))]
    #[test]
    fn ausserhalb_von_windows_lehnt_jede_funktion_ab() {
        let pfad = Path::new(r"C:\Users\beispiel\x");
        let datei = File::open(std::env::current_exe().expect("own program")).expect("open");
        assert_eq!(eigene_sid(), Err(Fehler::System));
        assert_eq!(
            kernabbild_abschirmen(),
            Err(Kernabbildfehler::WerAusschluss)
        );
        assert_eq!(
            eigen_oeffnen(pfad, Art::Datei, true).err(),
            Some(Fehler::System)
        );
        assert_eq!(
            eigen_oeffnen(pfad, Art::Ordner, false).err(),
            Some(Fehler::System)
        );
        assert_eq!(eigen_anlegen(pfad, Art::Datei).err(), Some(Fehler::System));
        assert_eq!(eigen_anlegen(pfad, Art::Ordner).err(), Some(Fehler::System));
        let leser = Sid::aus_text("S-1-5-21-1-2-3-1001").expect("form");
        for art in [Art::Datei, Art::Ordner] {
            assert_eq!(
                eigen_anlegen_mit_leser(pfad, art, &leser).err(),
                Some(Fehler::System)
            );
            assert_eq!(
                eigen_oeffnen_mit_leser(pfad, art, true, &leser).err(),
                Some(Fehler::System)
            );
        }
        for art in [Art::Datei, Art::Ordner] {
            assert_eq!(fremd_oeffnen(pfad, art, &leser).err(), Some(Fehler::System));
        }
        assert_eq!(fremd_lesen(pfad, &leser, 16), Err(Fehler::System));
        assert_eq!(kanonisch(&datei), Err(Fehler::System));
        assert_eq!(ordner_schluessel_von(&datei), Err(Fehler::System));
        assert_eq!(nicht_umgelenkt(pfad, &datei), Err(Fehler::System));
        assert_eq!(
            nicht_umgelenkt_oeffnen(pfad, Art::Ordner).err(),
            Some(Fehler::System)
        );
        assert_eq!(UnixKlient::verbinden(pfad).err(), Some(Fehler::System));
        let sid = Sid::aus_text("S-1-15-2-1-2-3-4-5-6-7").expect("form");
        let name = "wb.0123456789abcdef0123456789abcdef";
        assert_eq!(konto_sid(PLATTFORM_KONTO), Err(Fehler::System));
        let einer = std::slice::from_ref(&leser);
        assert_eq!(verwaltet_lesen_genau(pfad, einer, 16), Err(Fehler::System));
        assert_eq!(
            verwaltet_ersetzen(pfad, einer, b"a", b"b"),
            Err(Fehler::System)
        );
        // the form of the path comes before the system, on every system
        for f in [
            verwaltet_lesen_genau(Path::new("halter.json"), einer, 16).err(),
            verwaltet_ersetzen(Path::new("halter.json"), einer, b"a", b"b").err(),
        ] {
            assert_eq!(f, Some(Fehler::Form));
        }
        assert_eq!(dienst_zustand("wb-halter"), Err(Fehler::System));
        assert_eq!(dienst_anhalten("wb-halter"), Err(Fehler::System));
        assert_eq!(dienst_starten("wb-halter"), Err(Fehler::System));
        assert_eq!(
            steuer_anfrage(STEUER_PIPE, &Sid::system(), b"{}"),
            Err(Fehler::System)
        );
        assert_eq!(
            steuer_anfrage_mit_frist(STEUER_PIPE, &Sid::system(), b"{}", Duration::from_secs(1)),
            Err(Fehler::System)
        );
        for a in ["127.0.0.1:0", "[::1]:0", "127.0.0.1:4242"] {
            let a: SocketAddr = a.parse().expect("address");
            assert_eq!(tcp_hoerer_exklusiv(a).err(), Some(Fehler::System), "{a}");
        }
        assert_eq!(fensterfreigabe_setzen(&sid), Err(Fehler::System));
        assert_eq!(fensterfreigabe_entfernen(&sid), Err(Fehler::System));
        assert_eq!(appcontainer_sid(name), Err(Fehler::System));
        assert_eq!(profil_anlegen(name), Err(Fehler::System));
        assert_eq!(profil_loeschen(name), Err(Fehler::System));
        assert_eq!(freigaben_setzen(&sid, pfad, &[], &[]), Err(Fehler::System));
        assert_eq!(zertifikatspeicher_entfernen(&sid), Err(Fehler::System));
        assert_eq!(installer_freigaben_setzen(), Err(Fehler::System));
        assert_eq!(installer_freigaben_entfernen(), Err(Fehler::System));
        assert_eq!(faehigkeit_sid(), Err(Fehler::System));
        assert_eq!(containerordner(&sid).err(), Some(Fehler::System));
        assert_eq!(
            freigaben_entfernen(&sid, pfad, &[pfad], &[]),
            Err(Fehler::System)
        );
        let mut befehl = Command::new("true");
        assert_eq!(im_job_starten(&mut befehl).err(), Some(Fehler::System));
        let argv = ["x".to_owned()];
        let kanal =
            |wert: &[u8]| im_job_starten_mit_kanal(&argv, Path::new("x"), &[], "K", wert).err();
        assert_eq!(kanal(b"x"), Some(Fehler::System));
        assert_eq!(kanal(&[b'x'; KANAL_MAX]), Some(Fehler::System));
        // the length of the value is checked before the system
        assert_eq!(kanal(b""), Some(Fehler::Form));
        assert_eq!(kanal(&[b'x'; KANAL_MAX + 1]), Some(Fehler::Form));
    }
}

// The account of the token of this process (contract export-tor, 13.3): the pure rules, used by `sys::windows` only; elsewhere
// their tests use them.
#[cfg_attr(
    not(windows),
    allow(
        dead_code,
        reason = "used by sys::windows only; its tests run on every system"
    )
)]
mod token;

/// The person (`TokenUser`) of the token of this process and, when the process runs in an app container
/// (`TokenIsAppContainer`), the app container SID of its token (`TokenAppContainerSid`); `None` outside an app container
/// (contract export-tor, 13.3 „Welches git der Hook ruft“).
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Os`] when the token cannot be read; [`Fehler::Form`] when it holds no valid
/// SID, or in an app container no app container SID.
pub fn prozess_konto() -> Result<(Sid, Option<Sid>), Fehler> {
    sys::prozess_konto()
}

/// Whether the entry `pfad` is writable for the token of this process ([`prozess_konto`]): its person and, in an app
/// container, that container (contract export-tor, 13.3, the trusted git of the system; the same rule as for the hook folder,
/// 13.4). `Ok(true)` when the owner of the entry is the person or the container, when the list is a null list, or when the
/// access check of step 6d grants a right of [`SCHREIBEN_EINTRAG`] (with `oben`, a folder above: [`SCHREIBEN_OBEN`]). Outside
/// an app container the token itself is asked, with its groups (such as `Everyone` and `Users`) and every denial as the system
/// orders them; in an app container [`schreibbar`] for the person and the container answers. Links on the way are followed.
///
/// # Errors
/// [`Fehler::Form`] for a path without the form of [`windows_pfad`] or a drive root; [`Fehler::System`] outside Windows; the
/// errors of [`prozess_konto`]; [`Fehler::Fehlt`], [`Fehler::Art`], [`Fehler::Offen`] and [`Fehler::Os`] when the entry or its
/// list cannot be read. The caller counts every error as writable (fail closed).
pub fn schreibbar_fuer_prozess(pfad: &Path, oben: bool) -> Result<bool, Fehler> {
    pfad::form(pfad)?;
    let (person, container) = sys::prozess_konto()?;
    sys::schreibbar_fuer_prozess(pfad, &person, container.as_ref(), oben)
}
