//! The environment of the own process: one variable taken out, for a value that a program takes once at its start and must not
//! keep in its environment (the run certificate of `modellweg`, contract 8, section 17a.3). The form of the name is checked on
//! every system; the call is `SetEnvironmentVariableW(name, NULL)` under Windows, the one `unsafe` of this file, and the fixed
//! error [`Fehler::System`] on every other system.

use crate::Fehler;

/// Removes the variable `name` from the environment of this process (`SetEnvironmentVariableW(name, NULL)`). The caller reads
/// the environment again afterwards to see that the name is gone. Call it before a second thread of the process starts: the
/// call does not take the lock of `std::env`. A name that is not set is no error: the removal succeeds (measured under
/// Windows, 05.12.2026), so a second removal of the same name succeeds too.
///
/// # Errors
/// [`Fehler::Form`] for an empty name and a name with `=` or NUL, on every system; [`Fehler::System`] outside Windows;
/// [`Fehler::Os`] with the Win32 error of a failed call.
pub fn umgebung_entfernen(name: &str) -> Result<(), Fehler> {
    if name.is_empty() || name.contains(['=', '\0']) {
        return Err(Fehler::Form);
    }
    entfernen(name)
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn SetEnvironmentVariableW(name: *const u16, wert: *const u16) -> i32;
}

#[cfg(windows)]
fn entfernen(name: &str) -> Result<(), Fehler> {
    let name: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: `name` ends with NUL and lives for the call; the null value removes the variable. The call changes only the
    // environment block of this process. The caller runs it at the start, before a second thread of the process reads the
    // environment, so no reader sees the block while it changes.
    let ok = unsafe { SetEnvironmentVariableW(name.as_ptr(), std::ptr::null()) } != 0;
    if ok {
        return Ok(());
    }
    let code = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
    Err(Fehler::aus_win32(code.cast_unsigned()))
}

#[cfg(not(windows))]
#[allow(clippy::unnecessary_wraps, reason = "the form of the Windows call")]
fn entfernen(_name: &str) -> Result<(), Fehler> {
    Err(Fehler::System)
}

#[cfg(test)]
mod tests {
    use super::umgebung_entfernen;
    use crate::Fehler;

    /// The form of the name is checked on every system before any call; outside Windows a good name gives the fixed error.
    #[test]
    fn the_name_of_a_variable_to_remove() {
        for name in ["", "A=B", "=A", "A\0B"] {
            assert_eq!(umgebung_entfernen(name), Err(Fehler::Form), "{name:?}");
        }
        #[cfg(not(windows))]
        assert_eq!(
            umgebung_entfernen("WB_MODELLWEG_SCHEIN"),
            Err(Fehler::System)
        );
    }

    /// Under Windows (a case of the VM): a variable set in this process is gone afterwards, and a second removal of the same
    /// name, which is no longer set, succeeds as well and leaves it gone (measured under Windows, 05.12.2026).
    #[cfg(windows)]
    #[test]
    fn a_variable_is_gone_after_the_removal() {
        let name = "WB_WINSYS_TEST_UMGEBUNG_ENTFERNEN";
        // SAFETY of the test: this test is the only user of this name; std takes its own lock for the write.
        unsafe { std::env::set_var(name, "x") };
        assert_eq!(
            std::env::var_os(name).as_deref(),
            Some(std::ffi::OsStr::new("x"))
        );
        assert_eq!(umgebung_entfernen(name), Ok(()));
        assert_eq!(std::env::var_os(name), None);
        assert_eq!(umgebung_entfernen(name), Ok(()));
        assert_eq!(std::env::var_os(name), None);
    }
}
