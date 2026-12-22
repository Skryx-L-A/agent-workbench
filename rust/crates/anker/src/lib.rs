//! Approval anchor (contract `rust/spec/freigabe-anker`), first cut: the parts without a platform.
//!
//! - [`stamm`]: the root file of the anchor (section 3.1), read only from its fixed place, and the rules R-ROOT and
//!   R-DIENST (section 3.2) on rights that the platform measures ([`rechte`]).
//! - [`dienst`]: the operations of the endpoint with their order of checks (section 8.3), the human proof (section 5.3,
//!   [`nachweis`]) and the confirmation by the orchestrator account that the platform measures (section 6).
//! - [`start`]: the start checks of the anchor service (section 8.2).
//! - [`ausroller`]: the rollout steps A1 to A12 (section 7.4) and the way back (section 7.5) as a state machine against
//!   the trait [`ausroller::Plattform`].
//! - [`client`] and [`pruefbefehl`]: the client `werkbank-freigabe` (section 8.5) and `werkbank-anker pruefen` (9.4).
//! - [`codes`]: every code of section 10 with its exit and its fixed reason.
//! - [`signatur`]: Ed25519 over RFC 8785 of `daten` (section 7.2); [`mengen`]: a limit of requests per caller and time.
//!
//! - [`sys`]: the platform of the second cut (Linux and macOS) and the three programs on it; Windows refuses fail
//!   closed until its own cut.
//!
//! The setup (accounts, units, the initial states) comes with the third cut.

pub mod ausroller;
pub mod client;
pub mod codes;
pub mod dienst;
pub mod json;
pub mod mengen;
pub mod nachfuehren;
pub mod nachweis;
pub mod orte;
pub mod pruefbefehl;
pub mod rechte;
pub mod signatur;
pub mod stamm;
pub mod start;
pub mod sys;
pub mod zeilen;
pub mod zustand;
