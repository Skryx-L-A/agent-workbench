//! The steps of contract 1 whose form a system lacks ("Plattformen in Fassung 1"). On every system, so the decision for
//! Windows is checked on the gate machine too.
//!
//! Under Windows the client of the report (`AF_UNIX` without `unsafe`) and the check of the start file (an own DACL in
//! place of mode 0600) come with the crate of the Win32 calls. Until then the program runs steps 0 and 1 and ends at the
//! first step that lacks its Windows form, with the code that contract 1 gives that step: no file, no child and no
//! connection exist then (fail closed).

use crate::fehler::Fehler;

/// The system a build of the program runs on, as far as contract 1 tells the systems apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    /// Linux and macOS: every step has its form.
    Unix,
    /// Windows: the steps after step 1 lack their form so far.
    Windows,
}

/// The fault of the first step after step 1 that `system` lacks; `meldung` says whether the call has `--meldung`. `None`:
/// every step has its form. Under Windows a call with `--meldung` ends at step 1 with `lauf.meldung_fehlt` (69, the
/// connection to the service cannot be made), a call without it at step 2 with `lauf.datei_modus` (66, the start file
/// cannot be checked).
#[must_use]
pub fn luecke(system: System, meldung: bool) -> Option<Fehler> {
    match (system, meldung) {
        (System::Unix, _) => None,
        (System::Windows, true) => Some(Fehler::MeldungFehlt),
        (System::Windows, false) => Some(Fehler::DateiModus),
    }
}

#[cfg(test)]
mod tests {
    use super::{System, luecke};
    use crate::fehler::Fehler;

    #[test]
    fn windows_ends_before_any_file_with_the_code_of_contract_1() {
        let mit = luecke(System::Windows, true);
        assert_eq!(mit, Some(Fehler::MeldungFehlt));
        assert_eq!(mit.map(|f| f.exitcode()), Some(69));
        let ohne = luecke(System::Windows, false);
        assert_eq!(ohne, Some(Fehler::DateiModus));
        assert_eq!(ohne.map(|f| f.exitcode()), Some(66));
    }

    #[test]
    fn unix_lacks_no_step() {
        assert_eq!(luecke(System::Unix, true), None);
        assert_eq!(luecke(System::Unix, false), None);
    }
}
