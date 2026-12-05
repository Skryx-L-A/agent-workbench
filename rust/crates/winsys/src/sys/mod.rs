//! The system calls. Windows: Win32 over `windows-sys` in the submodule `windows`. Together with the submodules `beschreibung`
//! (built on every system), `umgebung` (built on every system, the one call `SetEnvironmentVariableW`) and `ladeconfig` (built on
//! every system, the one attribute `export_name` of the load configuration under `x86_64-pc-windows-gnu`) it is the only place
//! of the crate with `unsafe` (decision E3). Other systems: the submodule `ohne`, whose every function returns
//! [`crate::Fehler::System`].

#[cfg(windows)]
#[allow(unsafe_code)]
mod windows;

#[allow(unsafe_code)]
pub(crate) mod beschreibung;

#[allow(unsafe_code)]
pub mod ladeconfig;

#[allow(unsafe_code)]
pub(crate) mod umgebung;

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
