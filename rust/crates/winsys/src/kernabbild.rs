//! The core image step of a program under Windows (contract windows-einschluss, point "Kernabbild unter Windows", promise W15;
//! decision of the orchestrator E5, 01.12.2026): the pure parts. The system calls stand in `sys`.
//!
//! A program that holds a secret excludes itself from Windows Error Reporting by the file name of its own program
//! (`WerAddExcludedApplication(<file name>, FALSE)`, the key of the person, no administrator) and reads the key
//! `HKLM\SOFTWARE\Microsoft\Windows\Windows Error Reporting\LocalDumps\<file name>`: its value `DumpCount` must be `REG_DWORD` 0.
//! The installer sets the key. Every other state refuses the start. The codes are those of `wb-dienst` and `wb-bruecke`, so that
//! every program names the same reason.

/// The key below which the installer sets one key per program, below `HKEY_LOCAL_MACHINE`.
pub const LOCALDUMPS: &str = r"SOFTWARE\Microsoft\Windows\Windows Error Reporting\LocalDumps\";

/// The value that must be `REG_DWORD` 0.
pub const DUMPCOUNT: &str = "DumpCount";

/// The type `REG_DWORD` of a value of the registry.
pub(crate) const REG_DWORD: u32 = 4;

/// The exit code of a program whose core image step refuses (the code of the shield at the start).
pub const KERNABBILD_EXIT: u8 = 5;

/// Why the core image step refuses. Each reason has one fixed code ([`Kernabbildfehler::code`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kernabbildfehler {
    /// `kernabbild.wer_ausschluss`: the name of the own program, `wer.dll`, its function or the call failed.
    WerAusschluss,
    /// `kernabbild.localdumps_fehlt`: the key or the value `DumpCount` is missing or cannot be read.
    LocaldumpsFehlt,
    /// `kernabbild.localdumps_typ`: `DumpCount` has another type than `REG_DWORD`.
    LocaldumpsTyp,
    /// `kernabbild.localdumps_wert`: `DumpCount` is not 0.
    LocaldumpsWert,
}

impl Kernabbildfehler {
    /// The fixed code (ASCII, the same in every program).
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::WerAusschluss => "kernabbild.wer_ausschluss",
            Self::LocaldumpsFehlt => "kernabbild.localdumps_fehlt",
            Self::LocaldumpsTyp => "kernabbild.localdumps_typ",
            Self::LocaldumpsWert => "kernabbild.localdumps_wert",
        }
    }

    /// The fixed explanation in brackets of the line of `wb-dienst` and `wb-bruecke` (ASCII, no path).
    #[must_use]
    pub fn erklaerung(self) -> &'static str {
        match self {
            Self::WerAusschluss => {
                "Windows Error Reporting did not exclude the program; the program must not run without it"
            }
            Self::LocaldumpsFehlt | Self::LocaldumpsTyp | Self::LocaldumpsWert => {
                "the key LocalDumps of the program with DumpCount 0 is missing; the installer sets it"
            }
        }
    }

    /// The one line of `wb-dienst` and `wb-bruecke` for `programm`:
    /// `<programm>: Kernabbild nicht abschirmbar: <code> (<explanation>)` and LF.
    #[must_use]
    pub fn zeile(self, programm: &str) -> String {
        format!(
            "{programm}: Kernabbild nicht abschirmbar: {} ({})\n",
            self.code(),
            self.erklaerung()
        )
    }
}

/// The key of the program with the file name `datei` below `HKEY_LOCAL_MACHINE`.
#[must_use]
pub fn localdumps_schluessel(datei: &str) -> String {
    format!("{LOCALDUMPS}{datei}")
}

/// The decision on the value `DumpCount` as read: its type and bytes, or the Win32 error of the reading (a missing key or value is
/// `ERROR_FILE_NOT_FOUND`). Only `REG_DWORD` with the four bytes 0 passes.
///
/// # Errors
/// [`Kernabbildfehler::LocaldumpsFehlt`], [`Kernabbildfehler::LocaldumpsTyp`] or [`Kernabbildfehler::LocaldumpsWert`].
pub(crate) fn dumpcount_urteil(
    gelesen: Result<(u32, Vec<u8>), u32>,
) -> Result<(), Kernabbildfehler> {
    match gelesen {
        Err(_) => Err(Kernabbildfehler::LocaldumpsFehlt),
        Ok((typ, _)) if typ != REG_DWORD => Err(Kernabbildfehler::LocaldumpsTyp),
        Ok((_, daten)) if daten != [0, 0, 0, 0] => Err(Kernabbildfehler::LocaldumpsWert),
        Ok(_) => Ok(()),
    }
}

/// The whole step from the two results of the system: first the exclusion, then the key. The key is judged only after a
/// successful exclusion.
///
/// # Errors
/// [`Kernabbildfehler::WerAusschluss`] or the error of [`dumpcount_urteil`].
pub(crate) fn schritt(
    ausgeschlossen: bool,
    lesen: impl FnOnce() -> Result<(u32, Vec<u8>), u32>,
) -> Result<(), Kernabbildfehler> {
    if !ausgeschlossen {
        return Err(Kernabbildfehler::WerAusschluss);
    }
    dumpcount_urteil(lesen())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only `DumpCount` as `REG_DWORD` 0 passes; counter probes: the key missing, another type, another value, a short value.
    #[test]
    fn nur_dumpcount_0_als_dword_besteht() {
        assert_eq!(dumpcount_urteil(Ok((REG_DWORD, vec![0, 0, 0, 0]))), Ok(()));
        assert_eq!(
            dumpcount_urteil(Err(2)),
            Err(Kernabbildfehler::LocaldumpsFehlt)
        );
        // REG_SZ "0"
        assert_eq!(
            dumpcount_urteil(Ok((1, b"0\0".to_vec()))),
            Err(Kernabbildfehler::LocaldumpsTyp)
        );
        // REG_QWORD 0
        assert_eq!(
            dumpcount_urteil(Ok((11, vec![0; 8]))),
            Err(Kernabbildfehler::LocaldumpsTyp)
        );
        assert_eq!(
            dumpcount_urteil(Ok((REG_DWORD, vec![1, 0, 0, 0]))),
            Err(Kernabbildfehler::LocaldumpsWert)
        );
        assert_eq!(
            dumpcount_urteil(Ok((REG_DWORD, vec![0, 0, 0, 1]))),
            Err(Kernabbildfehler::LocaldumpsWert)
        );
        assert_eq!(
            dumpcount_urteil(Ok((REG_DWORD, vec![0, 0]))),
            Err(Kernabbildfehler::LocaldumpsWert)
        );
    }

    /// A failed exclusion refuses before the key is read; after a successful one the key decides.
    #[test]
    fn der_ausschluss_kommt_vor_dem_schluessel() {
        let mut gelesen = false;
        assert_eq!(
            schritt(false, || {
                gelesen = true;
                Ok((REG_DWORD, vec![0; 4]))
            }),
            Err(Kernabbildfehler::WerAusschluss)
        );
        assert!(!gelesen, "no reading after a failed exclusion");
        assert_eq!(schritt(true, || Ok((REG_DWORD, vec![0; 4]))), Ok(()));
        assert_eq!(
            schritt(true, || Err(2)),
            Err(Kernabbildfehler::LocaldumpsFehlt)
        );
    }

    /// The codes and lines are those of `wb-dienst` and `wb-bruecke`, byte for byte.
    #[test]
    fn codes_und_zeilen_wie_dienst_und_bruecke() {
        let alle = [
            (Kernabbildfehler::WerAusschluss, "kernabbild.wer_ausschluss"),
            (
                Kernabbildfehler::LocaldumpsFehlt,
                "kernabbild.localdumps_fehlt",
            ),
            (Kernabbildfehler::LocaldumpsTyp, "kernabbild.localdumps_typ"),
            (
                Kernabbildfehler::LocaldumpsWert,
                "kernabbild.localdumps_wert",
            ),
        ];
        for (f, code) in alle {
            assert_eq!(f.code(), code);
            assert!(f.zeile("x").is_ascii());
        }
        assert_eq!(
            Kernabbildfehler::WerAusschluss.zeile("wb-dienst"),
            "wb-dienst: Kernabbild nicht abschirmbar: kernabbild.wer_ausschluss (Windows Error Reporting did not exclude \
the program; the program must not run without it)\n"
        );
        assert_eq!(
            Kernabbildfehler::LocaldumpsWert.zeile("wb-bruecke"),
            "wb-bruecke: Kernabbild nicht abschirmbar: kernabbild.localdumps_wert (the key LocalDumps of the program with \
DumpCount 0 is missing; the installer sets it)\n"
        );
        assert_eq!(
            localdumps_schluessel("modellweg.exe"),
            r"SOFTWARE\Microsoft\Windows\Windows Error Reporting\LocalDumps\modellweg.exe"
        );
        assert_eq!(KERNABBILD_EXIT, 5);
    }
}
