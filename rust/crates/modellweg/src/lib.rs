//! Model path (contract 8, `rust/spec/modellweg/README.md`): a forwarder outside the enclosure. It takes requests of the
//! harness on a Unix socket (under Windows on its own session port, [`eingang`]), lets through only what a rule allows
//! and hands the answer back byte for byte. Every request leaves one line in the chain of contract 5 (source `gateway`).
//!
//! Where the key lies depends on the way. In mode 1 (`openai-lokal`) the forwarder reads it from a file of the person
//! and runs its own lock against a mirrored key ([`schluessel`], [`dienst`]). For a **bound** target of mode 2 it
//! holds no token at all: the request goes to the holder ([`halter`]), who inserts the header with the token, keeps
//! the way out and runs the leak lock himself (contract 8, section 5.1). An unbound target never gets a key.
//!
//! Part A of the contract (every mode) lives in [`aufruf`], [`schluessel`], [`ziel`], [`tls`], [`dienst`] (with the leak lock
//! and the answer), [`protokoll`] and [`start`]. The rules of a mode (part B, `openai-lokal`) live in their own module
//! below `betriebsart`; [`Betriebsart`] chooses one. Mode 2 (`kopf-einsetzen`) is `tunnel` with `ca` and the way of a
//! bound target (`betriebsart::kopf_einsetzen::weg`): under Linux to the [`halter`], under Windows to the service part
//! ([`dienstteil`], section 17a.10). It is built under Linux and Windows (both have OpenSSL: the system library under Linux,
//! the vendored one under Windows).
//!
//! Systems: Linux builds both modes, macOS everything but mode 2. Windows builds both modes with the entrance over TCP
//! (contract 8, section 17a.3, addendum E1): the modules with Unix sockets, permissions, signals and descriptors
//! (`os`, `loeschen`, `suche`, the client of the holder) stand under `cfg(unix)`, and [`start`] has a form of its own there.

pub mod anlauf;
pub mod aufruf;
pub mod b64;
pub mod betrieb;
pub mod betriebsart;
#[cfg(any(target_os = "linux", all(windows, target_env = "gnu")))]
pub mod ca;
pub mod codes;
#[cfg(any(target_os = "linux", all(windows, target_env = "gnu")))]
mod der;
pub mod dienst;
pub mod dienstteil;
pub mod eingang;
pub mod halter;
mod http;
mod json;
pub mod kosten;
#[cfg(unix)]
mod loeschen;
#[cfg(unix)]
mod os;
pub mod pfad;
pub mod probelauf;
pub mod protokoll;
pub mod schein;
pub mod schluessel;
mod sperre;
#[cfg(unix)]
pub mod start;
#[cfg(windows)]
#[path = "sys/start_windows.rs"]
pub mod start;
#[cfg(unix)]
pub mod suche;
pub mod tls;
mod tokens;
#[cfg(any(target_os = "linux", all(windows, target_env = "gnu")))]
pub mod tunnel;
#[cfg(any(target_os = "linux", all(windows, target_env = "gnu")))]
mod websocket;
pub mod ziel;

pub use betriebsart::Betriebsart;
pub mod entscheid;
