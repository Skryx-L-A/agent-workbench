//! The own configuration of "Lauf starten" (contract 1: the paths of the settings file, the vault, the log, the
//! sockets and the state never come from the start file, the environment or the agent).
//!
//! The delivered build reads [`KONFIG_PFAD`]. The test build (feature `pruefbau`) reads `lauf.json` in the folder of
//! the program instead, so a test needs neither root nor an environment variable. The file is a closed JSON object:
//!
//! ```text
//! { "fassung": 1,
//!   "einstellungen": str, "vault": str, "protokoll": str,
//!   "zustand": str,            the folder of ordnermarken.json (0700)
//!   "laufzeit": str,           the folder of the socket folders, short (sun_path)
//!   "sitzungen": str,          the folder of the state folders and configuration files of the sessions
//!   "gespraeche": str,         the folder of the conversations of the sessions (`<gespraeche>/<sitzung>/`, 0700)
//!   "heim": str,               the home of the user on the host (an empty tmpfs inside)
//!   "path": str,               PATH of the harness
//!   "programme": {"rangkern": str, "modellweg": str, "kind": str, "such_mcp": str, "weiter": str},
//!   "harness": {"<harness>": str, ...},   program of each harness of the table, a subset of claude, copilot, pi
//!   "programmordner": [str],   folders bound read-only (the programs of the harness)
//!   "schluessel": {"<route>": str, ...},  key file of the route for the model path
//!   "ca_zulassung": "zugelassen" | "offen" | "abgelehnt",
//!   "bwrap": str,              only in the test build: the bwrap of the direct way
//!   "ohne_fortsetzen": [str],  only in the test build: harnesses taken as without an option to continue
//!   "bereit_frist_ms": int,    only in the test build: the wait for the ready line of a child, 10000 to 120000
//!   "gate": {"programm": str, "copilot_policy": str, "pi": str, "pi_sha256": str, "opencode": str, "pi_recall": str} }
//!                              optional: the files of the gate and the sha256 of the shell of pi (64 digits of lower-case
//!                              hex); without the key those of the installation ([`crate::gate`]); inside it `pi_recall`
//!                              (the recall shell of pi) is optional, without it pi starts without recall; only in the
//!                              test build also `opencode_sha256` (str), the sha256 of its own programs of opencode
//!                              (the delivered build refuses the key; it compares with `gate::OPENCODE_SHA256`)
//!   "ausfuhrtor": {"hookordner": str}
//!                              optional: the hook folder of the export gate; with it step 6g sets up and checks the
//!                              repository of the agent ([`crate::git_ordner`], Unix); only in the test build also
//!                              `konto` (int), the account of `einrichtung-pruefen` in place of the own user id
//! ```
//!
//! The keys and their checks stand in [`crate::konfig_form`], on every system; this module adds the Unix rule for a path
//! ([`crate::ordner_form`]) and the reader of the file.

use std::path::{Path, PathBuf};

use crate::fehler::Fehler;
use crate::konfig_form::KONFIG_MAX;
pub use crate::konfig_form::{Konfig, Programme};

/// The configuration file of the delivered build.
pub const KONFIG_PFAD: &str = "/etc/werkbank/lauf.json";

/// Reads the text of the configuration. `None` for every fault: no JSON, an unknown or missing key, a wrong type, a
/// path that is not absolute and normal, a harness outside the table, a route that is no key.
#[must_use]
pub fn lesen_text(bytes: &[u8]) -> Option<Konfig> {
    crate::konfig_form::lesen_text(bytes, crate::ordner_form)
}

/// Where the configuration of this build stands.
#[must_use]
pub fn pfad() -> Option<PathBuf> {
    if cfg!(feature = "pruefbau") {
        let programm = std::env::current_exe().ok()?.canonicalize().ok()?;
        Some(programm.parent()?.join("lauf.json"))
    } else {
        Some(PathBuf::from(KONFIG_PFAD))
    }
}

/// The rule on the result of `fstat`: a regular file that no other user may write, owned by root or by the own user.
#[must_use]
pub fn modus_gut(regulaer: bool, modus: u32, eigner: u32, eigen: u32) -> bool {
    regulaer && modus & 0o022 == 0 && (eigner == 0 || eigner == eigen)
}

/// Reads the configuration of this build. A missing file is `KonfigFehlt`; every other fault is `KonfigKaputt`: the file
/// cannot be opened or read, is not regular, belongs to another user, may be written by others, is over the limit or
/// has an invalid form.
///
/// # Errors
/// `Fehler::KonfigFehlt` or `Fehler::KonfigKaputt` as above.
pub fn lesen_datei(pfad: &Path) -> Result<Konfig, Fehler> {
    use std::io::Read;
    use std::os::unix::fs::MetadataExt;
    let datei = std::fs::File::open(pfad).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            Fehler::KonfigFehlt
        } else {
            Fehler::KonfigKaputt
        }
    })?;
    let meta = datei.metadata().map_err(|_| Fehler::KonfigKaputt)?;
    let eigen = rustix::process::geteuid().as_raw();
    if !modus_gut(meta.is_file(), meta.mode(), meta.uid(), eigen) {
        return Err(Fehler::KonfigKaputt);
    }
    let mut text = Vec::new();
    datei
        .take(KONFIG_MAX + 1)
        .read_to_end(&mut text)
        .map_err(|_| Fehler::KonfigKaputt)?;
    if u64::try_from(text.len()).map_err(|_| Fehler::KonfigKaputt)? > KONFIG_MAX {
        return Err(Fehler::KonfigKaputt);
    }
    lesen_text(&text).ok_or(Fehler::KonfigKaputt)
}

#[cfg(all(test, feature = "voll"))]
mod tests;
