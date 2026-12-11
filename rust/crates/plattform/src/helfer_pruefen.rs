//! The check of the server of the helper pipe (contract `windows-einschluss`, addendum "Netzgrenze je AppContainer-SID
//! (Schritt N1)", point 19, with its addendum of 10.12.2026).
//!
//! After `CreateFileW` on `\\.\pipe\wb-helfer` the service measures the owner of the pipe on the opened client handle
//! (`GetSecurityInfo`, before the first byte; the calls stand in `sys::helfer_windows`). The helper creates its pipe with the
//! owner `SY`, and only a process under `SYSTEM` or with the privilege to restore can set that owner. Only `LocalSystem` is
//! the helper. This module holds the decision over the measured SID, pure and on every system, so that its cases and mutants
//! run without Windows.

use crate::antwort::Code;

/// The SID of `LocalSystem`, the account of the admin helper.
pub const SYSTEM: &str = "S-1-5-18";

/// Whether the measured server of the helper pipe is the helper.
///
/// `sid` is the text of the owner SID of the pipe, `None` when a step of the measurement failed. Only exactly
/// [`SYSTEM`] passes; any other SID and every failed measurement count as a helper that does not answer: the service writes
/// no line to that server, and `projekt_neu` answers [`Code::HelferFehlt`] (stage 16).
///
/// # Errors
///
/// [`Code::HelferFehlt`] for every server that is not [`SYSTEM`], and for a failed measurement.
pub fn server_pruefen(sid: Option<&str>) -> Result<(), Code> {
    if sid == Some(SYSTEM) {
        Ok(())
    } else {
        Err(Code::HelferFehlt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nur_system_ist_der_helfer() {
        assert_eq!(server_pruefen(Some("S-1-5-18")), Ok(()));
    }

    #[test]
    fn eine_gescheiterte_messung_ist_kein_helfer() {
        assert_eq!(server_pruefen(None), Err(Code::HelferFehlt));
    }

    #[test]
    fn jede_andere_sid_ist_kein_helfer() {
        for sid in [
            // the person, which can take the name of the pipe before the helper starts
            "S-1-5-21-1-2-3-1001",
            // the service account of the platform service itself
            "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464",
            // LocalService and NetworkService
            "S-1-5-19",
            "S-1-5-20",
            // an agent in its AppContainer
            "S-1-15-2-1111111111-2222222222-3333333333-1444444444-1555555555-3666666666-2777777777",
            // the administrators: the owner of a pipe that an elevated person creates; only `SYSTEM` passes
            "S-1-5-32-544",
            // near forms of `S-1-5-18`: only the exact text passes
            "S-1-5-180",
            "S-1-5-1",
            "s-1-5-18",
            " S-1-5-18",
            "S-1-5-18 ",
            "S-1-5-18\0",
            "",
        ] {
            assert_eq!(server_pruefen(Some(sid)), Err(Code::HelferFehlt), "{sid:?}");
        }
    }

    #[test]
    fn die_sid_von_localsystem() {
        assert_eq!(SYSTEM, "S-1-5-18");
    }
}
