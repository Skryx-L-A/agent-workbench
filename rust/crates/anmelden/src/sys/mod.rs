//! The system side of the way under Windows (contract 9, section 3d). Windows only; the pure order of the steps is
//! [`crate::halterweg`]. The module `windows` holds no `unsafe`: its Win32 calls are those of `winsys` and `peerkanal`.

mod windows;

pub use windows::lauf;
