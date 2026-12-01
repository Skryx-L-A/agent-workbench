//! The Windows forms of the checks and calls of the starter "Lauf starten" (contract 1, `rust/spec/start/README.md`, and
//! contract windows-einschluss, `rust/spec/windows-einschluss/README.md`).
//!
//! Part A, the counterparts of the Unix checks of contract 1:
//! - [`eigen_oeffnen`]: an own file or folder, checked on the open handle (steps 2, 5a and 5d: "own, 0600/0700").
//! - [`eigen_anlegen`]: a new file or folder with exactly the own list (the counterpart of `O_CREAT | O_EXCL` with 0600 and
//!   `mkdir` with 0700).
//! - [`kanonisch`], [`nicht_umgelenkt`] and [`nicht_umgelenkt_oeffnen`]: the canonical path of an open handle and the check that a
//!   path is not redirected (stages 10 to 13 of the inclusion file, step 6b).
//! - [`UnixKlient`]: the client of an `AF_UNIX` socket (the counterpart of `--meldung`; the server is bound by the service). It
//!   connects only when the parent folder of the socket is an own folder like 0700 that is not redirected.
//!
//! Part B, steps 6c and 6d and the lifetime of the search process:
//! - [`konto_sid`] and [`steuer_anfrage`]: one line to the control pipe and one line back, after the check of the owner of the
//!   pipe instance (step 6c).
//! - [`ordner_schluessel`], [`ordner_schluessel_von`], [`appcontainer_name`], [`appcontainer_sid`], [`profil_anlegen`], [`profil_loeschen`]: the app container
//!   of a project (step 6d).
//! - [`freigaben_setzen`] and [`freigaben_entfernen`]: the grants per SID (step 6d; the counterpart for `einschluss-loeschen`).
//!   Window station and desktop are not part of this crate (OPEN 1 of the contract).
//! - [`im_job_starten`] and [`HilfsJob`]: a helper process in a job of its own with `KILL_ON_JOB_CLOSE`.
//!
//! Every function is built on every system. Outside Windows each one returns [`Fehler::System`] (fail closed); the types whose
//! values only Windows makes have no value there. The checks that need no Win32 (reading an access list, the form of a path,
//! the comparison "not redirected") are pure functions outside `sys` and are tested on every system. Every `unsafe` of the
//! crate stands in `src/sys/windows.rs` (decision E3 of the plan "lauf unter Windows"); `unsafe_code` is `deny` everywhere else.
//!
//! Every error refuses. No call falls back to a weaker check, and no error text names a path or a SID.

#![deny(unsafe_code)]

mod fehler;
// The pure checks are used by `sys::windows` only; elsewhere their tests use them.
#[cfg_attr(not(windows), allow(dead_code))]
mod freigabe;
#[cfg_attr(not(windows), allow(dead_code))]
mod job;
#[cfg_attr(not(windows), allow(dead_code))]
mod liste;
#[cfg_attr(not(windows), allow(dead_code))]
mod name;
#[cfg_attr(not(windows), allow(dead_code))]
mod pfad;
mod sid;
mod sys;
#[cfg_attr(not(windows), allow(dead_code))]
mod zeile;
#[cfg_attr(not(windows), allow(dead_code))]
mod zeit;

use std::fs::File;
use std::path::Path;
use std::process::Command;

pub use fehler::Fehler;
pub use liste::Art;
pub use name::{appcontainer_name, ordner_schluessel};
pub use pfad::windows_pfad;
pub use sid::Sid;
pub use sys::{HilfsJob, UnixKlient};
pub use zeile::{PLATTFORM_KONTO, STEUER_PIPE, ZEILE_MAX};

/// The SID of the account `konto` on this machine (`LookupAccountNameW`), such as [`PLATTFORM_KONTO`].
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Form`] for an empty name or one with a NUL; [`Fehler::Os`] for an unknown
/// account.
pub fn konto_sid(konto: &str) -> Result<Sid, Fehler> {
    sys::konto_sid(konto)
}

/// One request at a local pipe of the platform service (contract windows-einschluss, `steuer`; step 6c): opens `pipe` with
/// `SECURITY_IDENTIFICATION` (the server may identify the caller, never act as it), checks that the owner of the pipe instance is
/// `besitzer` before the first byte goes out, sends `anfrage` with an LF and returns the answer line without its LF. Both lines
/// have at most [`ZEILE_MAX`] bytes before the LF; nothing may follow the LF of the answer. A busy pipe is waited for. The whole
/// exchange has 3 s; the request and the answer are never read or judged as JSON here.
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Form`] for a name that is no local pipe or a request that is empty or holds an LF;
/// [`Fehler::ZuLang`]; [`Fehler::Fehlt`] when the pipe does not exist; [`Fehler::Besitzer`]; [`Fehler::Frist`];
/// [`Fehler::Ende`] when the service closes before the LF; [`Fehler::Os`].
pub fn steuer_anfrage(pipe: &str, besitzer: &Sid, anfrage: &[u8]) -> Result<Vec<u8>, Fehler> {
    sys::steuer_anfrage(pipe, besitzer, anfrage)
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

/// The grants of the project for the app container SID `sid` (contract windows-einschluss, "Freigaben"), never for
/// `ALL APPLICATION PACKAGES`: every parent of `arbeitsordner` down to the drive root RX without inheritance, every program
/// folder RX with inheritance, the work folder Modify with `(OI)(CI)`. Each folder is opened by its path, must be a folder and must
/// not be redirected ([`nicht_umgelenkt`]); every folder is opened and checked before the first list changes. An entry that
/// stands already is not set twice. After each change the list is read back. A grant with inheritance reaches what lies in the
/// folder already (`SetSecurityInfo`); a parent changes alone (`SetKernelObjectSecurity`).
///
/// A failure after the first change leaves the grants made before it; they belong to the SID of this project only, and
/// [`freigaben_entfernen`] takes them out.
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Form`] for a SID that is no app container SID, a path without the form, a drive
/// root as work or program folder, or a program folder equal to the work folder; the errors of [`nicht_umgelenkt_oeffnen`];
/// [`Fehler::Offen`] for a folder without a list; [`Fehler::Zurueckgelesen`]; [`Fehler::Os`] (such as 5 for a folder whose list
/// the person may not change).
pub fn freigaben_setzen(
    sid: &Sid,
    arbeitsordner: &Path,
    programmordner: &[&Path],
) -> Result<(), Fehler> {
    sys::freigaben(sid, arbeitsordner, programmordner, true)
}

/// Takes out exactly the entries of [`freigaben_setzen`] for `sid` on the same folders; every other entry stays, also another
/// entry of the same SID. A missing entry is a success (repeatable).
///
/// # Errors
/// As [`freigaben_setzen`].
pub fn freigaben_entfernen(
    sid: &Sid,
    arbeitsordner: &Path,
    programmordner: &[&Path],
) -> Result<(), Fehler> {
    sys::freigaben(sid, arbeitsordner, programmordner, false)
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
/// (folder, 0700). With `lesen` the handle may read the data (a folder: list its entries). The handle does not share deletion,
/// so the checked entry cannot be renamed or removed while it is open.
///
/// The check covers the entry itself, as `O_NOFOLLOW` does; a link among the parents is the business of [`nicht_umgelenkt`].
///
/// # Errors
/// `pfad` must have the form of [`windows_pfad`]; this is checked before the first system call, on every system. So no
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
/// of [`windows_pfad`], checked before the first system call as in [`eigen_oeffnen`].
///
/// # Errors
/// [`Fehler::Form`] for a path without that form (on every system); [`Fehler::System`] outside Windows; [`Fehler::Besteht`] when
/// the entry exists; [`Fehler::Fehlt`] when the parent is missing; [`Fehler::Zurueckgelesen`] when the list read back is another
/// one; [`Fehler::Os`].
pub fn eigen_anlegen(pfad: &Path, art: Art) -> Result<File, Fehler> {
    pfad::form(pfad)?;
    sys::eigen_anlegen(pfad, art)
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
/// UNC path and a volume without a drive letter all differ. `pfad` must have the form of [`windows_pfad`].
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Form`] when `pfad` has not that form; [`Fehler::Umgelenkt`]; the errors of
/// [`kanonisch`].
pub fn nicht_umgelenkt(pfad: &Path, griff: &File) -> Result<(), Fehler> {
    sys::nicht_umgelenkt(pfad, griff)
}

/// Opens `pfad` (links on the way are followed, so that the canonical path shows them), checks that it is a file on a disk or a
/// folder as `art` says, and that it is not redirected ([`nicht_umgelenkt`]). The handle reads only attributes and the security
/// descriptor, and does not share deletion.
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Form`]; [`Fehler::Fehlt`]; [`Fehler::Art`]; [`Fehler::Umgelenkt`];
/// [`Fehler::Os`].
pub fn nicht_umgelenkt_oeffnen(pfad: &Path, art: Art) -> Result<File, Fehler> {
    sys::nicht_umgelenkt_oeffnen(pfad, art)
}

#[cfg(test)]
mod tests {
    use super::*;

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

    /// Outside Windows every function refuses with the fixed error.
    #[cfg(not(windows))]
    #[test]
    fn ausserhalb_von_windows_lehnt_jede_funktion_ab() {
        let pfad = Path::new(r"C:\Users\beispiel\x");
        let datei = File::open(std::env::current_exe().expect("own program")).expect("open");
        assert_eq!(eigene_sid(), Err(Fehler::System));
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
        assert_eq!(
            steuer_anfrage(STEUER_PIPE, &Sid::system(), b"{}"),
            Err(Fehler::System)
        );
        assert_eq!(appcontainer_sid(name), Err(Fehler::System));
        assert_eq!(profil_anlegen(name), Err(Fehler::System));
        assert_eq!(profil_loeschen(name), Err(Fehler::System));
        assert_eq!(freigaben_setzen(&sid, pfad, &[]), Err(Fehler::System));
        assert_eq!(
            freigaben_entfernen(&sid, pfad, &[pfad]),
            Err(Fehler::System)
        );
        let mut befehl = Command::new("true");
        assert_eq!(im_job_starten(&mut befehl).err(), Some(Fehler::System));
    }
}
