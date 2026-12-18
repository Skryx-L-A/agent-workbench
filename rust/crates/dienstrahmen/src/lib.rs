//! The frame of a Windows service of the workbench (contract `rust/spec/windows-einschluss/README.md`, section
//! "Dienstrahmen").
//!
//! A service names only what is its own: the name at the service control manager, the name of its pipe, the access list of the
//! pipe in SDDL, a check before the pipe exists (for `wb-plattform` the load check of the C runtime, code 78), a step before
//! `SERVICE_RUNNING`, the admission of a connection by the session of its client, and the handling of one connection. Everything
//! else is the frame, the same for every service:
//!
//! - [`zustand`]: the states reported to the service control manager (`START_PENDING`, `RUNNING`, `STOP_PENDING` with the wait
//!   hint of 8000 ms, `STOPPED` with the Win32 code and the service-specific code), the answer to a control, the choice of the
//!   exit code of the service and of the program. Pure.
//! - [`pipe`]: the open mode of an instance (the first with `FILE_FLAG_FIRST_PIPE_INSTANCE`), the type of the pipe, the
//!   deadlines of a connection. Pure.
//! - [`verbindung`]: one connection as a service sees it (read with a deadline, the caller, write). Pure.
//! - [`konfig`]: the configuration that the installer (or a test) sets once per service: the required privileges
//!   (`SeImpersonatePrivilege`, `SeChangeNotifyPrivilege`) and the restart only after a crash (5 s, at most three times a day,
//!   reset after 86400 s), as values. Pure.
//! - [`dienstlage`]: the state and the account of a registered service and the existence of a pipe, as `wb pruefen` reads them:
//!   the checks of the raw answers of the two queries of `sys` and the listing of the pipe folder. Pure or plain `std`.
//! - [`ereignis`]: the type of an event in the Application log (error, warning) as a value. Pure.
//! - [`sys`]: under Windows the dispatcher, the handler, the stop event, the pipe server with one thread per connection, the
//!   event log, the two calls of the configuration (`ChangeServiceConfig2W`) and the read of one service
//!   (`QueryServiceStatusEx`, `QueryServiceConfigW`). Its submodule `windows` is the only place of
//!   the crate with `unsafe`; outside Windows the module holds only the read of a service, which fails there.
//!
//! A service without a pipe of the frame (for `wb-halter` the start form and its own pipe over `peerkanal`) uses the second
//! entry `sys::starten_frei` with a `sys::FreierDienst`: the same dispatcher, handler, stop event, states and codes; the service
//! runs its own course and reports `SERVICE_RUNNING` itself (`sys::Lauf::laeuft`).

pub mod dienstlage;
pub mod ereignis;
pub mod konfig;
pub mod pipe;
pub mod sys;
pub mod verbindung;
pub mod zustand;

pub use verbindung::{Aufrufer, Lesen, OhneAufrufer, Verbindung};

/// The exit code of the program when the service control manager did not start it (`EX_UNAVAILABLE`): the dispatcher failed.
pub const NICHT_GESTARTET: u8 = 69;

/// The exit code of the program when `FreierDienst::laufen` panicked (`EX_SOFTWARE`): the frame ends the process at once, without
/// `SERVICE_STOPPED`, so the service control manager counts a crash and restarts the service after its restart values.
pub const PANIK: u8 = 70;

/// A red check before the pipe exists: the service ends with `ERROR_SERVICE_SPECIFIC_ERROR` (1066) and `code` as its
/// service-specific code, the program with exit code `code`; `zeile` goes to stderr first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Startfehler {
    /// The line on stderr, without its LF.
    pub zeile: String,
    /// The service-specific code and the exit code of the program; not 0.
    pub code: u8,
}
