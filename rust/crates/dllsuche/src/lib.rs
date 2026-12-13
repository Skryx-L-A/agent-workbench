//! The search for libraries of a program of the Werkbank under Windows.
//!
//! [`haerten`] is the first step of `main` under Windows: from then on the process loads a library that it names without a path
//! from `System32` only, never from the program folder, the working folder or a folder of `PATH`
//! (`SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32)`). When the call fails it writes one fixed line to stderr and
//! returns the exit code 5; the program then ends at once (fail closed). The programs `wb-dienst` and `wb-bruecke` keep their
//! own function of the same rule (contract `dienst`, section 21e; contract `bruecke`, section 17 point 13).
//!
//! The call stands in `src/sys/windows.rs`, the one place of the crate with `unsafe`; the mutation gate leaves that file out,
//! because Linux does not compile it. Under other systems that part of the crate is empty.
//!
//! [`bau`] is for build scripts, on every host: it loads libraries of a program delayed, so that they and their own imports
//! come after the first step (`dllsuche::bau::verzoegert`).

pub mod bau;

#[cfg(windows)]
#[allow(unsafe_code)]
#[path = "sys/windows.rs"]
mod windows;

#[cfg(windows)]
pub use windows::haerten;
