//! The configuration of a service at the service control manager, as values: the required privileges and the restart only after
//! a crash (contract, section "Dienstrahmen"). The installer, or a test, sets both once per service with the two calls of
//! `sys` (`ChangeServiceConfig2W`); the service itself sets nothing. The values of the constants are those of the Windows SDK
//! (`winsvc.h`).

/// The required privileges of every service of the frame (`RequiredPrivileges`): `SeImpersonatePrivilege` for
/// `ImpersonateNamedPipeClient` (without it the measurement of the caller fails), `SeChangeNotifyPrivilege` for every path
/// below a folder without the right to list it. The token of the service holds no other privilege.
pub const RECHTE: [&str; 2] = ["SeImpersonatePrivilege", "SeChangeNotifyPrivilege"];

/// `SERVICE_CONFIG_FAILURE_ACTIONS`.
pub const SERVICE_CONFIG_FAILURE_ACTIONS: u32 = 2;
/// `SERVICE_CONFIG_FAILURE_ACTIONS_FLAG`.
pub const SERVICE_CONFIG_FAILURE_ACTIONS_FLAG: u32 = 4;
/// `SERVICE_CONFIG_REQUIRED_PRIVILEGES_INFO`.
pub const SERVICE_CONFIG_REQUIRED_PRIVILEGES_INFO: u32 = 6;
/// `SC_ACTION_NONE`.
pub const SC_ACTION_NONE: u32 = 0;
/// `SC_ACTION_RESTART`.
pub const SC_ACTION_RESTART: u32 = 1;

/// The wait before a restart after a crash.
pub const NEUSTART_MS: u32 = 5000;
/// The most restarts after a crash within [`RUECKSETZEN_S`].
pub const NEUSTARTS: usize = 3;
/// The time without a crash after which the service control manager counts the crashes from 0 again (one day).
pub const RUECKSETZEN_S: u32 = 86_400;
/// `fFailureActionsOnNonCrashFailures`: off. A service that ends with `SERVICE_STOPPED` and an exit code other than 0 (a red
/// check, for example 78) is a fault of the setup and does not restart; only the end of the process without `SERVICE_STOPPED` is
/// a crash.
pub const AUCH_OHNE_ABSTURZ: bool = false;

/// `SC_ACTION`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Aktion {
    /// `Type` (`SC_ACTION_*`).
    pub art: u32,
    /// `Delay` in milliseconds.
    pub warten_ms: u32,
}

/// The actions after the first, second, ... crash. The service control manager repeats the last action for every crash past
/// the list, so the list ends with one `SC_ACTION_NONE` after the [`NEUSTARTS`] restarts: the fourth crash within a day leaves the
/// service stopped.
#[must_use]
pub fn aktionen() -> [Aktion; NEUSTARTS + 1] {
    std::array::from_fn(|i| {
        if i < NEUSTARTS {
            Aktion {
                art: SC_ACTION_RESTART,
                warten_ms: NEUSTART_MS,
            }
        } else {
            Aktion {
                art: SC_ACTION_NONE,
                warten_ms: 0,
            }
        }
    })
}

/// A list of names as `REG_MULTI_SZ` in UTF-16: each name with its NUL, then one more NUL (the form of
/// `SERVICE_REQUIRED_PRIVILEGES_INFOW`).
#[must_use]
pub fn mehrfachtext(namen: &[&str]) -> Vec<u16> {
    let mut aus: Vec<u16> = Vec::new();
    for name in namen {
        aus.extend(name.encode_utf16());
        aus.push(0);
    }
    aus.push(0);
    aus
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aktionen_dreimal_neustart_dann_nichts() {
        let neu = Aktion {
            art: 1,
            warten_ms: 5000,
        };
        let nichts = Aktion {
            art: 0,
            warten_ms: 0,
        };
        assert_eq!(aktionen(), [neu, neu, neu, nichts]);
        assert_eq!(RUECKSETZEN_S, 86_400);
        assert_eq!(i32::from(AUCH_OHNE_ABSTURZ), 0);
    }

    #[test]
    fn mehrfachtext_mit_doppeltem_ende() {
        let t = mehrfachtext(&["ab", "c"]);
        assert_eq!(t, vec![97, 98, 0, 99, 0, 0]);
        let rechte = mehrfachtext(&RECHTE);
        let text = String::from_utf16(&rechte).expect("UTF-16");
        assert_eq!(text, "SeImpersonatePrivilege\0SeChangeNotifyPrivilege\0\0");
        assert_eq!(mehrfachtext(&[]), vec![0]);
    }
}
