//! The system side of the program: whether stdout can reach a reader at all (section 6.1). One function per platform family;
//! the module `windows` stands behind `cfg(windows)` and is left out of the mutation runs under Linux (`.cargo/mutants.toml`).

#[cfg(not(windows))]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(not(windows))]
pub(crate) use unix::stdout_ohne_leser;
#[cfg(windows)]
pub(crate) use windows::stdout_ohne_leser;
