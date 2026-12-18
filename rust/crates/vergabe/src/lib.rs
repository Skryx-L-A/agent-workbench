//! Assignment point on the company server (contract `rust/spec/vergabe`), the pure core: no network, no clock, no file.
//!
//! - [`stelle`]: the assignment point. Codes for coupling, the requests of a runner (section 7 of the contract), the
//!   decision of a human on a coupling, issuing an assignment, abort and revocation.
//! - [`empfang`]: the check of a message of the assignment point in the runner (contract `runner`, section 4.2).
//! - [`form`]: the shared forms of section 4.1 (identifiers, times, signatures) and the strict JSON reader.
//! - [`codes`]: the codes `vg.*` with their fixed reasons.
//!
//! Time comes in as `jetzt_ms`, the key of the assignment point stays outside ([`form::Signierer`]).

pub mod codes;
pub mod empfang;
pub mod form;
pub mod stelle;
