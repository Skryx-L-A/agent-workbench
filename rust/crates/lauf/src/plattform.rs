//! The steps of contract 1 whose form a system lacks ("Plattformen in Fassung 1"). On every system, so the decision for
//! Windows is checked on the gate machine too.
//!
//! Under Windows the program runs step 0, step 1 with the report over `winsys::UnixKlient` and step 2 with the check of the
//! start file on the open handle (`winsys::eigen_oeffnen`, [`crate::ablauf_win`]) and step 3 with the own configuration kept
//! by the administrators (`winsys::verwaltet_oeffnen`), steps 4 to 4b with the checks of `route_pruefung`, and steps 5 to 6b
//! (the working folder and its mark, the enclosure file, the working folder against the project roots and the data folders),
//! then steps 6c and 6d up to the grants (the control pipe, `projekt_neu`, the profile). It ends at the first part that lacks
//! its Windows form, the grants of step 6d, with 69 `lauf.einschluss_fehlt`: no child exists then and
//! the enclosure is not built (fail closed). Each later step that gets its Windows form moves this end.

use crate::fehler::Fehler;

/// The system a build of the program runs on, as far as contract 1 tells the systems apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    /// Linux and macOS: every step has its form.
    Unix,
    /// Windows: the steps after step 6b lack their form so far.
    Windows,
}

/// The fault of the first step after step 6b that `system` lacks; `None`: every step has its form. Under Windows that is the
/// grants of step 6d, which end with `lauf.einschluss_fehlt` (69), the code with which a system without the enclosure ends. No child exists
/// then; the only file of its own is the folder mark of step 5b, as after every later refusal; the project at the
/// service and the app container profile of 6d stand, as every later start makes them anyway.
#[must_use]
pub fn luecke(system: System) -> Option<Fehler> {
    match system {
        System::Unix => None,
        System::Windows => Some(Fehler::EinschlussFehlt),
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
    fn windows_ends_at_the_grants_of_step_6d_with_the_code_of_a_missing_enclosure() {
        let ende = luecke(System::Windows);
        assert_eq!(ende, Some(Fehler::EinschlussFehlt));
        assert_eq!(ende.as_ref().map(Fehler::exitcode), Some(69));
        assert_eq!(
            ende.as_ref().map(Fehler::code),
            Some("lauf.einschluss_fehlt")
        );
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
