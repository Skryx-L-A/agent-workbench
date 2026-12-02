//! The states of a service as values: what the frame reports to the service control manager (`SERVICE_STATUS`), how it answers
//! a control, and which exit code the service and the program end with. The values of the constants are those of the Windows SDK
//! (`winsvc.h`, `winerror.h`).

use std::io;
use std::sync::atomic::{AtomicU32, Ordering};

/// `SERVICE_WIN32_OWN_PROCESS`.
pub const SERVICE_WIN32_OWN_PROCESS: u32 = 0x0000_0010;
/// `SERVICE_STOPPED`.
pub const SERVICE_STOPPED: u32 = 1;
/// `SERVICE_START_PENDING`.
pub const SERVICE_START_PENDING: u32 = 2;
/// `SERVICE_STOP_PENDING`.
pub const SERVICE_STOP_PENDING: u32 = 3;
/// `SERVICE_RUNNING`.
pub const SERVICE_RUNNING: u32 = 4;
/// `SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN` (the flags have no bit in common, so the sum is their union; with `|` the
/// mutation gate would see an equivalent mutant `^`).
pub const ANNAHME_LAUFEND: u32 = 0x1 + 0x4;
/// `SERVICE_CONTROL_STOP`.
pub const SERVICE_CONTROL_STOP: u32 = 1;
/// `SERVICE_CONTROL_INTERROGATE`.
pub const SERVICE_CONTROL_INTERROGATE: u32 = 4;
/// `SERVICE_CONTROL_SHUTDOWN`.
pub const SERVICE_CONTROL_SHUTDOWN: u32 = 5;
/// `NO_ERROR`.
pub const NO_ERROR: u32 = 0;
/// `ERROR_CALL_NOT_IMPLEMENTED`: the answer of the handler to every other control, and the exit code of a service whose error
/// carries no Win32 code.
pub const ERROR_CALL_NOT_IMPLEMENTED: u32 = 120;
/// `ERROR_SERVICE_SPECIFIC_ERROR`: the status carries the service-specific code.
pub const ERROR_SERVICE_SPECIFIC_ERROR: u32 = 1066;

/// The wait hint of `START_PENDING`.
pub const START_WARTEN_MS: u32 = 3000;
/// The longest wait of the state `STOP_PENDING`. Every wait of a connection ends at the stop event, so a stop takes the time of
/// the cancelled operations, not a deadline; this value is only the bound reported to the service control manager.
pub const STOP_WARTEN_MS: u32 = 8000;

/// `SERVICE_STATUS`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Status {
    /// `dwServiceType`.
    pub art: u32,
    /// `dwCurrentState`.
    pub zustand: u32,
    /// `dwControlsAccepted`.
    pub annahme: u32,
    /// `dwWin32ExitCode`.
    pub code: u32,
    /// `dwServiceSpecificExitCode`, read when `code` is [`ERROR_SERVICE_SPECIFIC_ERROR`].
    pub dienst_code: u32,
    /// `dwCheckPoint`.
    pub schritt: u32,
    /// `dwWaitHint`.
    pub warten: u32,
}

/// The status of a state: only `RUNNING` accepts stop and shutdown; the pending states count the check point `schritt` up from
/// 1, the resting states (`RUNNING`, `STOPPED`) report 0.
#[must_use]
pub fn status(
    zustand: u32,
    code: u32,
    dienst_code: u32,
    warten_ms: u32,
    schritt: &AtomicU32,
) -> Status {
    let ruhend = zustand == SERVICE_RUNNING || zustand == SERVICE_STOPPED;
    Status {
        art: SERVICE_WIN32_OWN_PROCESS,
        zustand,
        annahme: if zustand == SERVICE_RUNNING {
            ANNAHME_LAUFEND
        } else {
            0
        },
        code,
        dienst_code,
        schritt: if ruhend {
            0
        } else {
            schritt.fetch_add(1, Ordering::SeqCst) + 1
        },
        warten: warten_ms,
    }
}

/// What a control of the service control manager asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Steuerung {
    /// Stop or shutdown: the frame reports `STOP_PENDING` and signals the stop event.
    Stop,
    /// Interrogate: nothing to do.
    Abfrage,
    /// Every other control.
    Unbekannt,
}

impl Steuerung {
    /// The control `befehl` (`SERVICE_CONTROL_*`).
    #[must_use]
    pub fn von(befehl: u32) -> Self {
        match befehl {
            SERVICE_CONTROL_STOP | SERVICE_CONTROL_SHUTDOWN => Self::Stop,
            SERVICE_CONTROL_INTERROGATE => Self::Abfrage,
            _ => Self::Unbekannt,
        }
    }

    /// The answer of the handler: `NO_ERROR` for stop, shutdown and interrogate, `ERROR_CALL_NOT_IMPLEMENTED` otherwise.
    #[must_use]
    pub fn antwort(self) -> u32 {
        match self {
            Self::Stop | Self::Abfrage => NO_ERROR,
            Self::Unbekannt => ERROR_CALL_NOT_IMPLEMENTED,
        }
    }
}

/// The Win32 code a service ends with after it ran: 0 for `Ok`, otherwise the code of the system error (for example 5 when the
/// name of the pipe was taken before the start); an error without a code, or with 0, ends with
/// [`ERROR_CALL_NOT_IMPLEMENTED`], so that a failed service never reports 0.
#[must_use]
pub fn ende_code(aus: &io::Result<()>) -> u32 {
    match aus {
        Ok(()) => NO_ERROR,
        Err(e) => e
            .raw_os_error()
            .and_then(|c| u32::try_from(c).ok())
            .filter(|c| *c != 0)
            .unwrap_or(ERROR_CALL_NOT_IMPLEMENTED),
    }
}

/// The exit code of the program after the dispatcher returned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Programmende {
    /// The service ended with 0: exit code 0.
    Erfolg,
    /// The service ended with a Win32 code: exit code 1.
    Fehler,
    /// A red check before the pipe ([`crate::Startfehler`]): its code.
    Code(u8),
}

/// The exit code of the program from the service-specific code `spezifisch` (0: none) and the Win32 code `ende` the service ended
/// with. A service-specific code wins.
#[must_use]
pub fn programmende(spezifisch: u32, ende: u32) -> Programmende {
    match u8::try_from(spezifisch) {
        Ok(code) if code != 0 => Programmende::Code(code),
        _ if ende == NO_ERROR => Programmende::Erfolg,
        _ => Programmende::Fehler,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_je_zustand() {
        let schritt = AtomicU32::new(0);
        let start = status(
            SERVICE_START_PENDING,
            NO_ERROR,
            0,
            START_WARTEN_MS,
            &schritt,
        );
        assert_eq!(
            start,
            Status {
                art: SERVICE_WIN32_OWN_PROCESS,
                zustand: SERVICE_START_PENDING,
                annahme: 0,
                code: NO_ERROR,
                dienst_code: 0,
                schritt: 1,
                warten: 3000,
            }
        );
        let laufend = status(SERVICE_RUNNING, NO_ERROR, 0, 0, &schritt);
        assert_eq!(
            (
                laufend.zustand,
                laufend.annahme,
                laufend.schritt,
                laufend.warten
            ),
            (SERVICE_RUNNING, ANNAHME_LAUFEND, 0, 0)
        );
        // `SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN`: without them the service control manager cannot stop the service
        assert_eq!(laufend.annahme, 5);
        let halt = status(SERVICE_STOP_PENDING, NO_ERROR, 0, STOP_WARTEN_MS, &schritt);
        assert_eq!(
            (halt.zustand, halt.annahme, halt.schritt, halt.warten),
            (SERVICE_STOP_PENDING, 0, 2, 8000)
        );
        let halt2 = status(SERVICE_STOP_PENDING, NO_ERROR, 0, STOP_WARTEN_MS, &schritt);
        assert_eq!(halt2.schritt, 3);
        let ende = status(SERVICE_STOPPED, 5, 0, 0, &schritt);
        assert_eq!(
            (
                ende.zustand,
                ende.annahme,
                ende.code,
                ende.schritt,
                ende.warten
            ),
            (SERVICE_STOPPED, 0, 5, 0, 0)
        );
        let rot = status(
            SERVICE_STOPPED,
            ERROR_SERVICE_SPECIFIC_ERROR,
            78,
            0,
            &schritt,
        );
        assert_eq!((rot.code, rot.dienst_code, rot.schritt), (1066, 78, 0));
        assert_eq!(
            schritt.load(Ordering::SeqCst),
            3,
            "resting states do not count"
        );
    }

    #[test]
    fn steuerung_je_befehl() {
        assert_eq!(Steuerung::von(1), Steuerung::Stop);
        assert_eq!(Steuerung::von(5), Steuerung::Stop);
        assert_eq!(Steuerung::von(4), Steuerung::Abfrage);
        for befehl in [0, 2, 3, 6, 15, 0x40] {
            assert_eq!(Steuerung::von(befehl), Steuerung::Unbekannt, "{befehl}");
        }
        assert_eq!(Steuerung::Stop.antwort(), 0);
        assert_eq!(Steuerung::Abfrage.antwort(), 0);
        assert_eq!(Steuerung::Unbekannt.antwort(), 120);
    }

    #[test]
    fn ende_code_je_fehler() {
        assert_eq!(ende_code(&Ok(())), 0);
        assert_eq!(ende_code(&Err(io::Error::from_raw_os_error(5))), 5);
        assert_eq!(ende_code(&Err(io::Error::from_raw_os_error(0))), 120);
        assert_eq!(ende_code(&Err(io::Error::from_raw_os_error(-1))), 120);
        assert_eq!(ende_code(&Err(io::Error::other("ohne Code"))), 120);
    }

    #[test]
    fn programmende_je_code() {
        assert_eq!(programmende(0, 0), Programmende::Erfolg);
        assert_eq!(programmende(0, 5), Programmende::Fehler);
        assert_eq!(programmende(78, 1066), Programmende::Code(78));
        assert_eq!(programmende(78, 0), Programmende::Code(78));
        assert_eq!(programmende(1, 0), Programmende::Code(1));
        // a code that does not fit an exit code is no code: the Win32 code decides
        assert_eq!(programmende(256, 0), Programmende::Erfolg);
        assert_eq!(programmende(256, 1066), Programmende::Fehler);
    }
}
