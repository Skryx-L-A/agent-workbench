//! Test build only (feature `pruefbau`, hidden; never in the delivered build): the three reads of the service with a time
//! limit, for the reproductions of `EINTR` in `tests/frist.rs`. Those stop their own process, so they live in a test program of
//! their own, where no other test reads meanwhile; this module only hands them the private functions, unchanged.

use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Map, Value};

/// The channel of the point that [`stelle_fragen`] asks on.
pub const KANAL_MENSCH: &str = crate::stelle::KANAL_MENSCH;

/// Asks the helper at `pfad` (stage 3 and 4, DI-E1): `Ok` with its answer, otherwise the outcome as text.
///
/// # Errors
///
/// The helper gave no answer: `NichtErreichbar` or `Unklar`.
pub fn helfer_fragen(pfad: &str, anfrage: &[u8], frist: Duration) -> Result<Value, String> {
    match crate::ebenen::helfer_fragen(Some(pfad), anfrage, frist) {
        crate::ebenen::Ausgang::Antwort(v) => Ok(v),
        anders => Err(format!("{anders:?}")),
    }
}

/// Asks the point in `ordner` (expected account `uid`) on [`KANAL_MENSCH`] with the step `vorgang`.
///
/// # Errors
///
/// The code of the service when the point gave no answer.
pub fn stelle_fragen(
    ordner: PathBuf,
    uid: u32,
    vorgang: &str,
    eingabe: &Value,
) -> Result<Map<String, Value>, &'static str> {
    let ort = crate::stelle::Ort {
        ordner: Some(ordner),
        erwartet: peerkanal::Erwartet::Unix { uid },
        nachweis: None,
    };
    crate::stelle::fragen(&ort, KANAL_MENSCH, vorgang, eingabe)
}

/// The pump of the local way between the client `verbindung` and the end of the loop `pumpe`, until one side ends.
pub fn pumpen(verbindung: peerkanal::Verbindung, pumpe: &std::os::unix::net::UnixStream) {
    crate::lokal::pumpen(verbindung, pumpe);
}

/// The hub of a session (Nachtrag 18.12.2026 "MCP-Hub je Sitzung"): the writer of the service, unchanged, for the way core -> socket ->
/// shim in `tests/mcp_hub_weg.rs`.
pub use crate::mcp_hub::{Anlass, Einheit, Hub, HubOrt, starten as hub_starten};
