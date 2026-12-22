//! The holder `werkbank-halter` (contract `rust/spec/halter/README.md`, version 1, Linux step I).
//!
//! The holder keeps keys and tokens outside every agent session. It never gives a value out; it only uses one for a
//! model call (`modell.aufruf`, `modell.strom`), a search (`modell.suche`) or an MCP call. The library holds the pure
//! order of checks ([`pruefung`]), the answer lines ([`antwort`]), the leak lock ([`leck`]), the frame reader of the
//! stream ([`rahmen`]), the diagnosis of the answer form of the first start ([`antwortform`]), the model list of each
//! target with `anmeldung.copilot` ([`modellwahl`]) and the plan of its own query ([`eigenabfrage`]), the way to a target
//! ([`ziel`], [`mcp`]) and, under Unix, the store ([`ablage`]) and the
//! search ([`suche`]); under Linux the peer check ([`peer`]) and the start ([`start`]). The server ([`dienst`]) runs on every
//! system over a stream ([`strom`]) and a disk ([`speicher`]); under Linux behind the socket, under Windows behind the pipe with the
//! role from the SID ([`pipe`]) and the folders of the service account ([`ablage_windows`]). The start under Windows, steps 2 and 3
//! with the form of `halter.json` of section 2.2a, is [`start_windows`]; like the server under Windows it runs on every system
//! against a stand-in, and under Windows against `winsys` and `peerkanal`. Under Windows the holder is a service of the frame
//! `dienstrahmen` (section 2.2a, "Dienstrahmen"); its lines go to the event log as [`ereignis`] chooses.

#[cfg(unix)]
pub mod ablage;
pub mod ablage_windows;
pub mod antwort;
pub mod antwortform;
pub mod b64;
pub mod code;
pub mod dienst;
pub mod ed25519;
pub mod eigenabfrage;
pub mod ereignis;
pub mod form;
pub mod geheim;
pub mod git;
pub mod gitflow;
pub mod json;
pub mod kette;
pub mod konfig;
pub mod leck;
pub mod mcp;
pub mod modellwahl;
#[cfg(target_os = "linux")]
pub mod peer;
pub mod pipe;
pub mod pruefung;
pub mod rahmen;
pub mod sha512;
pub mod speicher;
#[cfg(target_os = "linux")]
pub mod start;
pub mod start_windows;
pub mod strom;
#[cfg(unix)]
pub mod suche;
#[cfg(windows)]
pub mod sys;
pub mod ziel;
