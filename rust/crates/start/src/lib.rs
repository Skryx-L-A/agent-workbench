//! Start structure of a session (contract 1): reads the request of the view and the start file of the
//! service, and checks a start against the settings file.
//!
//! [`lesen_anfrage`] and [`lesen_datei`] check the form and the stages 1 to 13 (with 4a, 9a, 11a, 11b and 13a of
//! version 2, and 13c for `berater`). [`pruefen`] adds the stages 14 to 18 (with 15b and 16a) against the settings file; [`effort`] gives the effort "Lauf starten" passes
//! on, the one stage 18 checks. Version 2 carries `effort` and `name`, the
//! start file also `fortsetzung_von` ([`Startanfrage::mit_fortsetzung`]) and optionally `git` ([`Startdatei::git`]). [`copilot_argv`] builds the start command of `copilot`, [`ist_marken_kennung`] tests the key of a folder mark. [`schreiben`] writes the start file that the program
//! `Lauf starten` reads. The crate reads bytes and never touches the file system.

mod fehler;
mod form;
mod lesen;
mod pruefen;
mod schreiben;
mod startbefehl;

pub use einstellungen::Routenart;
pub use einstellungen::Werkzeug;
pub use fehler::Fehler;
pub use form::{GitAngaben, Marker, Startanfrage, Startdatei, Startform};
pub use lesen::{Pfadform, lesen_anfrage, lesen_anfrage_nach, lesen_datei, lesen_datei_nach};
pub use pruefen::{
    COPILOT_OHNE_OPTION, COPILOT_RUECKFALL, EFFORT_WEGLASSEN, Modelleintrag, Modellklassen,
    Modellpaar, Modellpaare, effort, effort_angabe, pruefen, pruefen_mit, pruefen_voll,
};
pub use schreiben::schreiben;
pub use startbefehl::{MODELL_AUTO, copilot_argv, ist_marken_kennung};
