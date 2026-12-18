//! The evaluation of the costs (contract `kosten-auswertung`, requirement A86).
//!
//! [`kern`] is pure: no file, no clock, no network. It takes the call, the setting and the lines of the chain through
//! the trait [`kern::Umgebung`] and returns exit code, stdout and stderr. [`datei`] is that trait over the file system:
//! it checks the chain with `formate` and writes the export. [`anschluss`] gives the setting to the program: the company
//! default through the reader of `vorgabe-leser` and the loader `regelebenen::auswertung::kosten`. [`betrieb`] is the watch
//! in operation (section 15): it reads the chain as it grows and gives each line to the pure [`kern::betrieb::Wachkern`].

pub mod anschluss;
pub mod betrieb;
pub mod datei;
pub mod kern;
