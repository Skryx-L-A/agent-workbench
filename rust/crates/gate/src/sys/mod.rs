//! The system side of the program: whether stdout can reach a reader at all (section 6.1), the one write of the report
//! channel (section 15.3) and where a shell finds the gate (section 7a). One function each per platform family; the module
//! `windows` stands behind `cfg(windows)` and is left out of the mutation runs under Linux (`.cargo/mutants.toml`).

#[cfg(not(windows))]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(not(windows))]
pub(crate) use unix::{gate_der_huelle, melden, stdout_ohne_leser};
#[cfg(windows)]
pub(crate) use windows::{gate_der_huelle, melden, stdout_ohne_leser};
