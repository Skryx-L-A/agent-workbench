//! `runner`: the runner at the work computer and the program `wb-runner` made from it (contract `rust/spec/runner/README.md`).
//!
//! The runner fetches assignments of the assignment point (contract `rust/spec/vergabe/README.md`), checks each one with the
//! core of the crate vergabe (module `empfang`, stages 1 to 9), hands a valid one unchanged to the core service of the person as
//! `Starten` and reports the outcome only after the service has reported it. It never runs a tool call, never starts `lauf` or a
//! harness itself and never asks the decision point.
//!
//! - [`ablauf`]: the core with network, clock, service, state folder and chain as traits; the cases run against it.
//! - [`rahmen`]: the frames on the socket of the service (contract `dienst`, DI3), pure.
//! - [`zustand`]: the configuration and the files of the state folder as values and bytes, pure.
//! - [`koppeln`]: the course of a coupling, with network and clock as parameters.
//! - [`netz`], [`dienstweg`], [`ablage`]: HTTPS, the socket of the service and the file system.
//! - [`programm`]: the calls, the main loop and the exit codes.

pub mod ablage;
pub mod ablauf;
pub mod codes;
pub mod dienstweg;
pub mod koppeln;
pub mod netz;
pub mod programm;
pub mod rahmen;
pub mod zustand;

pub use programm::programm;
