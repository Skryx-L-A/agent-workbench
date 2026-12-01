//! The holder `werkbank-halter` (contract `rust/spec/halter/README.md`, version 1, Linux step I).
//!
//! The holder keeps keys and tokens outside every agent session. It never gives a value out; it only uses one for a
//! model call (`modell.aufruf`, `modell.strom`), a search (`modell.suche`) or an MCP call. The library holds the pure
//! order of checks ([`pruefung`]), the answer lines ([`antwort`]), the leak lock ([`leck`]), the frame reader of the
//! stream ([`rahmen`]), the diagnosis of the answer form of the first start ([`antwortform`]), the model list of each
//! target with `anmeldung.copilot` ([`modellwahl`]) and the plan of its own query ([`eigenabfrage`]), the way to a target
//! ([`ziel`], [`mcp`]) and, under Unix, the store ([`ablage`]) and the
//! search ([`suche`]); under Linux the peer check ([`peer`]), the start ([`start`]) and the server ([`dienst`]). The start under
//! Windows, steps 2 and 3 with the form of `halter.json` of section 2.2a, is [`start_windows`]; it runs on every system against a
//! stand-in, and under Windows against `winsys`. The server under Windows follows (plan "Halter unter Windows", step H-W4).

#[cfg(unix)]
pub mod ablage;
pub mod antwort;
pub mod antwortform;
pub mod b64;
pub mod code;
#[cfg(target_os = "linux")]
pub mod dienst;
pub mod ed25519;
pub mod eigenabfrage;
pub mod form;
pub mod geheim;
pub mod json;
pub mod kette;
pub mod konfig;
pub mod leck;
pub mod mcp;
pub mod modellwahl;
#[cfg(target_os = "linux")]
pub mod peer;
pub mod pruefung;
pub mod rahmen;
pub mod sha512;
#[cfg(target_os = "linux")]
pub mod start;
pub mod start_windows;
#[cfg(unix)]
pub mod suche;
pub mod ziel;
