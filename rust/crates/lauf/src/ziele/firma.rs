//! The state of the company default for the values of the admins in step 4b (contract 2, "Vergleich in Schritt 4b", point
//! "Bezug"; decision of the orchestrator, 03.12.2026 and 04.12.2026): the reader of the crate `vorgabe-leser` reads the file with
//! the rights of the service (H3) and loads it (H4); [`abbilden`] turns its answer into the [`Firmenstand`] of
//! [`crate::ziele::admin::pruefen`].
//!
//! - A loaded file is [`Firmenstand::Da`] with a state of empty `admins` and `leseklassen` (this program needs no pseudonym)
//!   and the values of the level `firma` from its field `werte`. A value outside its line of the catalogue makes the state
//!   [`Firmenstand::Ungueltig`] (`ebenen.firmenwert_ungueltig`), as in the service.
//! - `firmenvorgabe.ladefehler` (H4) is [`Firmenstand::Ungueltig`]: every start ends with `lauf.vorgabe_unsicher`.
//! - `firmenvorgabe.datei_unsicher` (H3: wrong rights, a link, another owner) is [`Firmenstand::Unsicher`].
//! - "fehlt" of the reader (`Ok(None)` of `vorgabe_leser::pruefen_oder_fehlt`: exactly the file is missing, its folder and
//!   the parents passed H3) is [`Firmenstand::Fehlt`]: there are no values of the firm (decision of the orchestrator,
//!   04.12.2026). Every other error of the reader stays `firmenvorgabe.datei_unsicher`.
//!
//! The classes are those of the settings file of the user that step 3 read, as the service takes them from its settings file.

use regelebenen::Werte;
use regelebenen::vorgabe::{Firmenvorgabe, Vorgabefehler};

use crate::ziele::admin::Firmenstand;

/// The company default of the delivered build under Linux (contract 2, point "Bezug"; `regelebenen` 15.12.4), owned by the
/// helper user. Its name is [`vorgabe_leser::NAME`].
#[cfg(unix)]
pub const FIRMENVORGABE_PFAD: &str = "/etc/werkbank/vorgabe/firmenvorgabe.json";

/// The state of step 4b from the answer of the reader. `klassen` are the classes of the settings file.
#[must_use]
pub fn abbilden(
    gelesen: Result<Option<Firmenvorgabe>, Vorgabefehler>,
    klassen: &[String],
) -> Firmenstand {
    match gelesen {
        Ok(None) => Firmenstand::Fehlt,
        Ok(Some(fv)) => {
            // no account is mapped: the state drops every admin without a pseudonym, and the empty `leseklassen` keep an
            // entry of a person from failing
            let ohne_konten = Firmenvorgabe {
                leseklassen: Vec::new(),
                ..fv
            };
            match ohne_konten.stand(klassen.to_vec(), Vec::new(), Werte::default(), |_| None) {
                Ok(stand) => Firmenstand::Da(stand),
                Err(_) => Firmenstand::Ungueltig,
            }
        }
        Err(Vorgabefehler::Ladefehler) => Firmenstand::Ungueltig,
        Err(Vorgabefehler::DateiUnsicher) => Firmenstand::Unsicher,
    }
}

/// Place and owner of the company default in this build: [`FIRMENVORGABE_PFAD`] with the helper user and its parents
/// ([`vorgabe_leser::Eigner::helfer`]); in the test build (feature `pruefbau`) `firmenvorgabe.json` next to the program,
/// owned by the own user, without the parents ([`vorgabe_leser::Eigner::pruefmodus`]), like `vorgabe.json`. `None` when the
/// test build cannot name its program or the path is no text.
#[cfg(unix)]
#[must_use]
pub fn ort() -> Option<(String, vorgabe_leser::Eigner)> {
    if cfg!(feature = "pruefbau") {
        let programm = std::env::current_exe().ok()?.canonicalize().ok()?;
        let pfad = programm.parent()?.join(vorgabe_leser::NAME);
        let eigner = vorgabe_leser::Eigner::pruefmodus(rustix::process::geteuid().as_raw());
        Some((pfad.to_str()?.to_owned(), eigner))
    } else {
        Some((
            FIRMENVORGABE_PFAD.to_owned(),
            vorgabe_leser::Eigner::helfer(),
        ))
    }
}

/// Reads the company default of this build ([`ort`]) and maps it ([`abbilden`]). Without a place it is unsafe.
#[cfg(unix)]
#[must_use]
pub fn lesen(klassen: &[String]) -> Firmenstand {
    let gelesen = match ort() {
        Some((pfad, eigner)) => vorgabe_leser::pruefen_oder_fehlt(&pfad, eigner),
        None => Err(Vorgabefehler::DateiUnsicher),
    };
    abbilden(gelesen, klassen)
}

/// The company default under Windows below the level `ebene` (`%ProgramData%\agent-workbench`, from `winsys::programmdaten`):
/// `<ebene>\admin\firmenvorgabe.json` (contract 2, point "Bezug").
#[must_use]
pub fn pfad_windows(ebene: &str) -> String {
    format!(
        "{ebene}\\{}\\{}",
        vorgabe_leser::ORDNER_WINDOWS,
        vorgabe_leser::NAME
    )
}

#[cfg(test)]
mod tests;
