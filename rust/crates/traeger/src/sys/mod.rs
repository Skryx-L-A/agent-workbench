//! The end of a child under Windows. The submodule `windows` is the only place of the crate with Windows logic (the other modules only
//! import from here); it has no `unsafe` (the system call is `winsys::prozess_signalisiert`). `rust/.cargo/mutants.toml` leaves
//! `crates/*/src/sys/windows.rs` out of the Linux run, because it is never compiled there.

mod windows;

pub(crate) use windows::{code_gesetzt, endcode, ende_endgueltig};
