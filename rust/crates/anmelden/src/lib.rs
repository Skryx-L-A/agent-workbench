//! `werkbank-anmelden` (contract 9, `rust/spec/anmelden/README.md`): the login of the Copilot CLI so that the
//! token lands only in the store of the holder (`anmeldung.copilot`) and never in the home of the user.
//!
//! The logic lives here, the process shell (arguments, signals, output) in `main.rs`. The Unix way (Linux, and macOS for the
//! tests) uses Unix permissions and signals; its modules are `cfg(unix)`. The way under Windows (section 3d) hands the token to the
//! holder over its pipe: the pure order of its steps is [`halterweg`], built and tested on every system; the system calls of it
//! stand in `sys` (Windows only, the module `src/sys/windows.rs`, without `unsafe`).

pub mod fehler;
pub mod form;
#[cfg(unix)]
pub mod gateway;
#[cfg(unix)]
pub mod gruppe;
pub mod halterweg;
#[cfg(unix)]
pub mod lauf;
#[cfg(unix)]
pub mod schutz;
#[cfg(windows)]
pub mod sys;
#[cfg(unix)]
pub mod uebernehmen;
