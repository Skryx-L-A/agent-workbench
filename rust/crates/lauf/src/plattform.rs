//! The steps of contract 1 whose form a system lacks ("Plattformen in Fassung 1"). On every system, so the decision for
//! Windows is checked on the gate machine too.
//!
//! Under Windows the program runs step 0, step 1 with the report over `winsys::UnixKlient` and step 2 with the check of the
//! start file on the open handle (`winsys::eigen_oeffnen`, [`crate::ablauf_win`]). It ends at the first step that lacks its
//! Windows form, step 3, with the code that contract 1 gives that step when the own configuration is missing: no file of its
//! own and no child exist then (fail closed). Each later step that gets its Windows form moves this end.

use crate::fehler::Fehler;

/// The system a build of the program runs on, as far as contract 1 tells the systems apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    /// Linux and macOS: every step has its form.
    Unix,
    /// Windows: the steps after step 2 lack their form so far.
    Windows,
}

/// The fault of the first step after step 2 that `system` lacks; `None`: every step has its form. Under Windows that is step
/// 3, which ends with `lauf.konfig_fehlt` (78): the own configuration has no place and no reader there yet.
#[must_use]
pub fn luecke(system: System) -> Option<Fehler> {
    match system {
        System::Unix => None,
        System::Windows => Some(Fehler::KonfigFehlt),
    }
}

/// The system of this build, from `cfg` and never from an input.
#[must_use]
pub const fn aktuell() -> System {
    if cfg!(windows) {
        System::Windows
    } else {
        System::Unix
    }
}

/// The sentence of the start line for the harness `copilot` under Windows (decision of the orchestrator, 30.11.2026).
pub const HINWEIS_COPILOT_WINDOWS: &str = "copilot läuft unter Windows nur für Gespräch und Planung. Für Aufgaben mit Werkzeugen pi oder opencode wählen.";

/// The hint of the platform for the harness of the start: `Some` exactly for `copilot` under Windows, `None` otherwise.
/// The step 8 line on standard error is a hint and not a gate: a failed write does not end the start.
#[must_use]
pub fn hinweis(system: System, harness: &str) -> Option<&'static str> {
    match (system, harness) {
        (System::Windows, "copilot") => Some(HINWEIS_COPILOT_WINDOWS),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{HINWEIS_COPILOT_WINDOWS, System, aktuell, hinweis, luecke};
    use crate::fehler::Fehler;

    #[test]
    fn windows_ends_in_step_3_with_the_code_of_contract_1() {
        let ende = luecke(System::Windows);
        assert_eq!(ende, Some(Fehler::KonfigFehlt));
        assert_eq!(ende.as_ref().map(Fehler::exitcode), Some(78));
        assert_eq!(ende.as_ref().map(Fehler::code), Some("lauf.konfig_fehlt"));
    }

    #[test]
    fn unix_lacks_no_step() {
        assert_eq!(luecke(System::Unix), None);
    }

    #[test]
    fn copilot_under_windows_gets_the_sentence_with_umlauts() {
        assert_eq!(
            hinweis(System::Windows, "copilot"),
            Some(
                "copilot läuft unter Windows nur für Gespräch und Planung. Für Aufgaben mit Werkzeugen pi oder opencode wählen."
            )
        );
        assert_eq!(
            hinweis(System::Windows, "copilot"),
            Some(HINWEIS_COPILOT_WINDOWS)
        );
    }

    #[test]
    fn no_other_harness_and_no_unix_system_gets_the_sentence() {
        for harness in [
            "copilot",
            "pi",
            "opencode",
            "claude",
            "unbekannt",
            "",
            "Copilot",
        ] {
            assert_eq!(hinweis(System::Unix, harness), None, "unix, {harness}");
            if harness != "copilot" {
                assert_eq!(
                    hinweis(System::Windows, harness),
                    None,
                    "windows, {harness}"
                );
            }
        }
    }

    #[test]
    fn the_build_system_shows_no_hint_on_unix() {
        if cfg!(not(windows)) {
            assert_eq!(aktuell(), System::Unix);
            assert_eq!(hinweis(aktuell(), "copilot"), None);
        }
    }
}
