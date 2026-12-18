//! The one error type of the crate. Its text is fixed ASCII and never holds a path, a SID or a name, so that a caller may write
//! it where the agent could read it (contract windows-einschluss: "ein Pfad oder eine SID erreicht nie das Terminal").

use std::fmt;

/// Why a call of this crate refused. Every error is a refusal: no call falls back to a weaker check (fail closed).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fehler {
    /// The call exists only under Windows; this system is another one.
    System,
    /// The entry is missing.
    Fehlt,
    /// The entry exists already (an exclusive creation never writes over it).
    Besteht,
    /// The entry is a reparse point (link, junction, mount point, `AF_UNIX` entry), or its canonical path differs from the
    /// given one (a link on the way, a short 8.3 name, another volume form), or the system refused a mount point on the way as
    /// untrusted.
    Umgelenkt,
    /// A file where a folder is wanted or the other way round, or no entry on a disk (a device, a pipe).
    Art,
    /// The owner is not the own user.
    Fremd,
    /// The access list is missing, not protected, holds an inherited entry, an unknown entry, or an allowing entry for anyone
    /// but the own user and `SYSTEM`; or the own user lacks the rights of the counterpart of the Unix mode.
    Offen,
    /// The list read back after a change is not the list that was written.
    Zurueckgelesen,
    /// An input does not have its form (path, name, SID, folder key, pipe name, request line).
    Form,
    /// The time limit passed.
    Frist,
    /// A line is longer than its limit, or bytes follow its LF; or a stream is longer than its limit ([`crate::sha256_strom`]).
    ZuLang,
    /// The connection ended before a whole line.
    Ende,
    /// The pipe instance belongs to another account than the one named.
    Besitzer,
    /// A stream that timed out once is never used again (Winsock leaves it in an undefined state).
    Unbrauchbar,
    /// A helper process could not be laid into its job for certain (another limit of the job read back, the process not in the
    /// job, not exactly one thread, or a thread that did not go on exactly once); the process was ended.
    Job,
    /// The entry lies on another volume than the folder of Windows, judged at the open handle (decision of the orchestrator,
    /// 02.12.2026: every way below the level `%ProgramData%\agent-workbench` checks it). A path of the system that leads there,
    /// a mount point on the way or a prepared drive all end here.
    Volume,
    /// The app container may not read and run the programs of a program folder, or may not pass a parent that only the chain
    /// of a program folder needs (step 6d checks those folders and never writes them; decision of the orchestrator,
    /// 11.12.2026).
    NichtFreigegeben,
    /// Step 6d: a parent of a project root outside the profiles lacks the entry `(RA,S)` of the capability, and the person may
    /// not write it (opening the folder with `WRITE_DAC` was refused with `ERROR_ACCESS_DENIED`); an administrator writes it
    /// with `wb laufordner anlegen` (contract windows-einschluss, addendum "Elternordner einer Projektwurzel"; Entscheid des
    /// Orchestrators, 15.12.2026). Nothing was changed.
    ElternOhneEintrag,
    /// The account has no profile on this machine: the key of its SID below `ProfileList` or its value `ProfileImagePath` is
    /// missing, so the person never signed in here.
    ProfilFehlt,
    /// Any other error of the system, with its code (Win32 or Winsock).
    Os(i32),
}

impl Fehler {
    /// The fixed ASCII text of the error.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Fehler::System => "nicht unter diesem System",
            Fehler::Fehlt => "Eintrag fehlt",
            Fehler::Besteht => "Eintrag besteht schon",
            Fehler::Umgelenkt => "Eintrag umgelenkt",
            Fehler::Art => "Eintrag hat die falsche Art",
            Fehler::Fremd => "Eintrag gehoert einem anderen Benutzer",
            Fehler::Offen => "Zugriffsliste nicht nur eigen",
            Fehler::Zurueckgelesen => "Zugriffsliste nach dem Setzen anders",
            Fehler::Form => "Eingabe ohne gueltige Form",
            Fehler::Frist => "Frist verstrichen",
            Fehler::ZuLang => "Zeile zu lang",
            Fehler::Ende => "Verbindung vor dem Zeilenende zu",
            Fehler::Besitzer => "Pipe gehoert einem anderen Konto",
            Fehler::Unbrauchbar => "Verbindung nach Fristablauf unbrauchbar",
            Fehler::Job => "Prozess nicht sicher im Job",
            Fehler::Volume => "Eintrag nicht auf dem Datentraeger von Windows",
            Fehler::NichtFreigegeben => "Ordner fuer den Container nicht freigegeben",
            Fehler::ElternOhneEintrag => "Elternordner ohne Eintrag der Faehigkeit",
            Fehler::ProfilFehlt => "Profil der Person fehlt",
            Fehler::Os(_) => "Systemfehler",
        }
    }
}

/// The Win32 codes that [`Fehler::aus_win32`] names, with their values from `winerror.h` of the Windows SDK. `sys::windows`
/// checks at compile time that each one equals the constant of `windows-sys`.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) mod win32 {
    /// `ERROR_ACCESS_DENIED`: "Access is denied."
    pub(crate) const ERROR_ACCESS_DENIED: u32 = 5;
    /// `ERROR_INVALID_HANDLE`: "The handle is invalid." `CreateMutexW` gives it when the name belongs to an object of another
    /// type.
    pub(crate) const ERROR_INVALID_HANDLE: u32 = 6;
    /// `ERROR_INSUFFICIENT_BUFFER`: "The data area passed to a system call is too small."
    pub(crate) const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
    /// `ERROR_FILE_NOT_FOUND`: "The system cannot find the file specified."
    pub(crate) const ERROR_FILE_NOT_FOUND: u32 = 2;
    /// `ERROR_PATH_NOT_FOUND`: "The system cannot find the path specified."
    pub(crate) const ERROR_PATH_NOT_FOUND: u32 = 3;
    /// `ERROR_FILE_EXISTS`: "The file exists."
    pub(crate) const ERROR_FILE_EXISTS: u32 = 80;
    /// `ERROR_ALREADY_EXISTS`: "Cannot create a file when that file already exists."
    pub(crate) const ERROR_ALREADY_EXISTS: u32 = 183;
    /// `ERROR_UNTRUSTED_MOUNT_POINT`: "The path cannot be traversed because it contains an untrusted mount point." Windows
    /// gives it when a path runs through a mount point or junction that the system does not trust for the caller, for
    /// example one that a user without administrator rights made, opened under the Medium Mandatory Level.
    pub(crate) const ERROR_UNTRUSTED_MOUNT_POINT: u32 = 448;
}

impl Fehler {
    /// A Win32 error code as an error of this crate, the one translation of Win32 codes: "not found" is [`Fehler::Fehlt`],
    /// "exists" is [`Fehler::Besteht`], an untrusted mount point on the way is [`Fehler::Umgelenkt`] (the path holds a mount
    /// point, which is a redirection), every other code is [`Fehler::Os`]. The mapping of the untrusted mount point holds for
    /// every call, not only for those that open a path; that is right, because Windows gives this code only while it walks
    /// a path.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub(crate) fn aus_win32(code: u32) -> Fehler {
        match code {
            win32::ERROR_FILE_NOT_FOUND | win32::ERROR_PATH_NOT_FOUND => Fehler::Fehlt,
            win32::ERROR_FILE_EXISTS | win32::ERROR_ALREADY_EXISTS => Fehler::Besteht,
            win32::ERROR_UNTRUSTED_MOUNT_POINT => Fehler::Umgelenkt,
            c => Fehler::Os(c.cast_signed()),
        }
    }
}

impl fmt::Display for Fehler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fehler::Os(code) => write!(f, "{} {code}", self.text()),
            andere => f.write_str(andere.text()),
        }
    }
}

impl std::error::Error for Fehler {}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every text is ASCII, not empty and distinct; the OS code follows its text.
    #[test]
    fn texte_sind_ascii_verschieden_und_der_code_steht_dabei() {
        let alle = [
            Fehler::System,
            Fehler::Fehlt,
            Fehler::Besteht,
            Fehler::Umgelenkt,
            Fehler::Art,
            Fehler::Fremd,
            Fehler::Offen,
            Fehler::Zurueckgelesen,
            Fehler::Form,
            Fehler::Frist,
            Fehler::ZuLang,
            Fehler::Ende,
            Fehler::Besitzer,
            Fehler::Unbrauchbar,
            Fehler::Job,
            Fehler::Volume,
            Fehler::NichtFreigegeben,
            Fehler::ElternOhneEintrag,
            Fehler::ProfilFehlt,
            Fehler::Os(5),
        ];
        let mut gesehen = std::collections::BTreeSet::new();
        for f in alle {
            let t = f.text();
            assert!(!t.is_empty() && t.is_ascii(), "{f:?}");
            assert!(gesehen.insert(t), "text twice: {t}");
        }
        assert_eq!(Fehler::System.to_string(), "nicht unter diesem System");
        assert_eq!(Fehler::Os(5).to_string(), "Systemfehler 5");
        assert_eq!(Fehler::Offen.to_string(), "Zugriffsliste nicht nur eigen");
    }

    /// The translation of Win32 codes: the named codes, and their neighbours and the access error stay `Os` with the code.
    #[test]
    fn win32_codes() {
        assert_eq!(Fehler::aus_win32(2), Fehler::Fehlt);
        assert_eq!(Fehler::aus_win32(3), Fehler::Fehlt);
        assert_eq!(Fehler::aus_win32(80), Fehler::Besteht);
        assert_eq!(Fehler::aus_win32(183), Fehler::Besteht);
        assert_eq!(Fehler::aus_win32(448), Fehler::Umgelenkt);
        for c in [0, 1, 4, 5, 79, 81, 182, 184, 447, 449, 1332] {
            assert_eq!(Fehler::aus_win32(c), Fehler::Os(c.cast_signed()), "{c}");
        }
        assert_eq!(Fehler::aus_win32(u32::MAX), Fehler::Os(-1));
    }
}
