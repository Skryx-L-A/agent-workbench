//! The system calls. Windows: Win32 over `windows-sys` in the submodule `windows`. Together with the submodule `beschreibung`
//! (built on every system) it is the only place of the crate with `unsafe` (decision E3). Other systems: the submodule `ohne`,
//! whose every function returns [`crate::Fehler::System`].

#[cfg(windows)]
#[allow(unsafe_code)]
mod windows;

#[allow(unsafe_code)]
pub(crate) mod beschreibung;

#[cfg(windows)]
pub(crate) use windows::*;

#[cfg(windows)]
pub use windows::{HilfsJob, UnixKlient, prozess_signalisiert};

#[cfg(not(windows))]
mod ohne;

#[cfg(not(windows))]
pub(crate) use ohne::*;

#[cfg(not(windows))]
pub use ohne::{HilfsJob, UnixKlient};
