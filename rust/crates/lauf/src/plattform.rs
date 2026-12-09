//! The steps of contract 1 whose form a system lacks ("Plattformen in Fassung 1"). On every system, so the decision for
//! Windows is checked on the gate machine too.
//!
//! Under Windows the program runs step 0, step 1 with the report over `winsys::UnixKlient` and step 2 with the check of the
//! start file on the open handle (`winsys::eigen_oeffnen`, [`crate::ablauf_win`]) and step 3 with the own configuration kept
//! by the administrators (`winsys::verwaltet_oeffnen`), steps 4 to 4b with the checks of `route_pruefung`, and steps 5 to 6b
//! (the working folder and its mark, the enclosure file, the working folder against the project roots and the data folders),
//! then steps 6c and 6d (the control pipe, `projekt_neu`, the profile, the grants), steps 7a and 7b (the search process and the
//! model path) and step 8 (the starter of `wb-dienst` in the form `geerbt`). No step lacks its Windows form any more; a part
//! of a step that has none ends inside that step, fail closed (the exit of a cloud route in step 7b, a harness without a form
//! in step 8). alt: "It ends at the first part that lacks its Windows form, the grants of step 6d, with 69
//! `lauf.einschluss_fehlt`".

use crate::fehler::Fehler;

/// The system a build of the program runs on, as far as contract 1 tells the systems apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    /// Linux and macOS: every step has its form.
    Unix,
    /// Windows: every step has its form; parts of steps 7b and 8 end inside their step (see the module).
    Windows,
}

/// The fault of the first step after step 6b that `system` lacks; `None`: every step has its form. Both systems have every
/// step now. alt: under Windows the grants of step 6d, 69 `lauf.einschluss_fehlt`.
#[must_use]
pub fn luecke(_system: System) -> Option<Fehler> {
    None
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

    /// The grants of step 6d have their Windows form: no end at them any more (alt: 69 `lauf.einschluss_fehlt`).
    #[test]
    fn windows_lacks_no_step_since_the_grants_of_step_6d() {
        assert_eq!(luecke(System::Windows), None);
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
