//! One connection of the pipe as a service sees it. Under Windows the frame implements [`Verbindung`] for each connection it
//! accepted (`sys::WinVerbindung`); the course of a connection (what is read, when the caller is measured, what is answered) is
//! the service's own and can be tested without Windows against any other implementation.

use std::time::Instant;

/// The caller of a connection, measured after its first bytes were read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aufrufer {
    /// The user SID from the impersonation of the client (`ImpersonateNamedPipeClient`).
    pub sid: String,
    /// The process of the client (`GetNamedPipeClientProcessId`).
    pub pid: u32,
}

/// The caller of a connection could not be measured (impersonation, token or process id failed).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OhneAufrufer;

/// The outcome of one read on a connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lesen {
    /// So many bytes came.
    Stueck(usize),
    /// The client closed its end.
    Ende,
    /// The deadline passed without a byte, or the service stops.
    Frist,
    /// The read failed.
    Fehler,
}

/// One connection as the service sees it.
pub trait Verbindung {
    /// Reads at most `puffer.len()` bytes, waiting at the latest until `bis`; the stop of the service ends the wait as well.
    fn lesen(&mut self, puffer: &mut [u8], bis: Instant) -> Lesen;
    /// The caller (impersonation of the client and its process). Under Windows this works only after the server has read from
    /// the instance (error 1368 before); a service calls it only then.
    ///
    /// # Errors
    /// When the caller cannot be measured.
    fn aufrufer(&mut self) -> Result<Aufrufer, OhneAufrufer>;
    /// Writes the answer line within the write deadline; `false` when that fails.
    fn schreiben(&mut self, zeile: &[u8]) -> bool;
}
