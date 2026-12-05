//! The service part of mode 2 under Windows (contract 8, section 17a.10, addendum CA1): `modellweg.exe --dienstteil` as the
//! service `wb-modellweg` under `NT SERVICE\wb-modellweg`, one per machine. It holds no token (B1). Between the exit of a session
//! (the checking part of mode 2, running as the person) and the holder it is the second check (B2), the carrier of the service
//! SID the holder takes as role `bruecke`, and the deputy that names the measured SID of the person as `konto` (17a.2).
//!
//! The parts:
//! - [`zeilen`]: the lines of the pipe `\\.\pipe\wb-modellweg` (17a.10, point 5): the session line, the four requests without
//!   `konto`, the check after B2 against the rules of the target, the error lines and the fields of the own line (B4). Pure.
//! - [`regeln`]: what the service reads from `halter.json` (step 2): the accounts, the own role `bruecke` and the rules of each
//!   target. Pure.
//! - [`grenze`]: at most 32 open connections per SID of a person, 64 instances (decision c). Pure.
//! - [`verbindung`]: one connection from the session line to the last line, against the traits of the pipe, the holder and the
//!   chain; so the order and every outcome run on every system against the cases of `faelle/dienstteil.json`.
//! - [`client`]: the client of the pipe for the exit (CA3) with the check of the owner, and what the exit makes of each outcome
//!   (17a.10, point 5, "Was der Ausgang daraus macht").
//! - [`start`]: the steps of the start (17a.10, point 3) against the trait of the system, with their exit codes.
//! - `windows` (Windows only, file `src/sys/windows.rs`): the frame of the service (`dienstrahmen::sys::starten_frei`), the pipe over `peerkanal`, the
//!   client to `\\.\pipe\wb-halter` and the chain of the session. No `unsafe`: every call of the system goes through
//!   `winsys`, `peerkanal` and `dienstrahmen`.

pub mod client;
pub mod datei;
pub mod grenze;
pub mod regeln;
pub mod start;
pub mod verbindung;
// The Windows file stands below `src/sys/`, where the mutation gate leaves Windows code out (`.cargo/mutants.toml`).
#[cfg(windows)]
#[path = "sys/windows.rs"]
mod windows;
pub mod zeilen;

#[cfg(windows)]
pub use windows::{als_dienst, lauf};

/// The option of the call (17a.10, point 1): the only one of the service part.
pub const OPTION: &str = "--dienstteil";
