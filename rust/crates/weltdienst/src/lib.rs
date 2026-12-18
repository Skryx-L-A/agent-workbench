//! Service of the agent carrier: holds the core `welt` and stores the world (contract `rust/spec/welt/README.md`,
//! sections 6 and 10).
//!
//! [`Weltdienst`] creates or opens the store of one world, applies actions through the core and keeps the store in
//! step: read, apply, write every touched file atomically, append the history, then answer. Opening replays the
//! history and restores the files of an action that was interrupted before its history line.
//!
//! SECURITY: the core trusts the actor of an action. Only the service calls [`Weltdienst::handeln`], with the actor
//! from a measured origin (contract 5.3). The caller sets the fixed root of the service; the store folder must lie
//! below it, and every level from the root down is opened with `openat` and `O_NOFOLLOW` relative to the level above.
//! The root and the folders between it and the store folder must belong to root or the service account and be
//! writable neither for the group nor for others; every folder and file of the store is checked on the open
//! descriptor (owner, mode, kind) before it is used (A25). On a system without that check the store refuses with
//! `ablage_ohne_pruefung`.

mod ablage;
mod datei;
mod dienst;
mod fehler;
mod json;

#[cfg(all(test, unix))]
mod tests;

pub use crate::dienst::Weltdienst;
pub use crate::fehler::{AblageCode, Ablagefehler, Fehler};
