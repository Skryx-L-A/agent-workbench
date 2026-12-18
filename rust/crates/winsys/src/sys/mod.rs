//! The system calls. Windows: Win32 over `windows-sys` in the submodule `windows`, CNG for the key pair of the throw-away CA
//! in the submodule `cng`, and the console of the process and the message window in the submodule `meldung`. Together with
//! the submodules `beschreibung` (built on every system), `umgebung` (built on every system, the one call
//! `SetEnvironmentVariableW`), `ladeconfig` (built on every system, the one attribute `export_name` of the load configuration
//! under `x86_64-pc-windows-gnu`) and `nullen` (built on every system, the volatile writes that overwrite a secret) it is the
//! only place of the crate with `unsafe` (decision E3). Other systems: the submodule `ohne`, whose every function returns
//! [`crate::Fehler::System`].

#[cfg(windows)]
#[allow(unsafe_code)]
mod windows;

#[cfg(windows)]
#[allow(unsafe_code)]
mod cng;

#[cfg(windows)]
pub(crate) use cng::{sha256_strom, wegwerf_ca};

#[cfg(windows)]
#[allow(
    unsafe_code,
    reason = "the two calls of the message window, each with its SAFETY comment"
)]
mod meldung;

#[cfg(windows)]
pub(crate) use meldung::{konsole_prozesse, meldungsfenster};

#[allow(unsafe_code)]
pub(crate) mod beschreibung;

#[allow(unsafe_code)]
pub mod ladeconfig;

#[allow(unsafe_code)]
pub(crate) mod umgebung;

#[allow(unsafe_code)]
mod nullen;

pub(crate) use nullen::nullen;

#[cfg(windows)]
pub(crate) use windows::*;

#[cfg(windows)]
pub use windows::{HilfsJob, KanalJob, UnixKlient, prozess_signalisiert};

#[cfg(not(windows))]
mod ohne;

#[cfg(not(windows))]
pub(crate) use ohne::*;

#[cfg(not(windows))]
pub use ohne::{HilfsJob, KanalJob, UnixKlient};
