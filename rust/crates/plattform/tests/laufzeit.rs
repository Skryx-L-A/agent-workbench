//! The load check of the C runtime as a library (contract `windows-einschluss`, section "Ladeprüfung der C-Laufzeit", point 8).

/// Outside Windows the check is not possible: the step `windows`, the code 0, never green.
#[cfg(not(windows))]
#[test]
fn outside_windows_the_load_check_is_not_possible() {
    assert_eq!(
        plattform::sys::laufzeit_pruefen(),
        Err(plattform::ladepfad::Befund::Abfrage {
            schritt: "windows",
            code: 0
        })
    );
}

/// Under Windows the test program itself loads its C runtime from the system directory (the same build as the package).
#[cfg(windows)]
#[test]
fn under_windows_the_test_program_loads_from_the_system_directory() {
    assert_eq!(plattform::sys::laufzeit_pruefen(), Ok(()));
}
