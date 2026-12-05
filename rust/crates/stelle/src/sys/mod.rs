//! The system part of the point (contract 6, section 16): under Windows the submodule `windows`, the frame of the service, the
//! calls of `winsys` for the start, the store of contract 9 over own files, the pipes and the loop. The crate has no `unsafe`; the
//! calls of the system go through `winsys`, `peerkanal` and `dienstrahmen`. Under Unix the part is empty, the shell of
//! `crate::huelle` serves there.

#[cfg(windows)]
pub mod windows;
