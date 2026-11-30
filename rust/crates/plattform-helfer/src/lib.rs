//! The admin helper of the platform service under Windows (contract `rust/spec/windows-einschluss/README.md`, section
//! "Admin-Helfer").
//!
//! The helper runs as `LocalSystem` and changes the loopback exceptions of `AppContainer` SIDs. Its pipe takes one text line,
//! `SETZE <sid>` or `ENTFERNE <sid>`. This crate holds the check of that line ([`zeile`], stages 2 to 5); stage 1 (the
//! caller) and the stages 6 and 7 need the system and come with it. The crate has no `unsafe` and no dependency.

pub mod zeile;
