//! The Linux enclosure of a session (part of the platform layer): a fixed `bwrap` profile that the start
//! builds from a typed description and runs by `exec`.
//!
//! What the enclosure holds is a property of the namespaces, not of a promise:
//! - the harness sees only the whitelist of the profile; the vault, the log and the start file do not exist inside
//!   (an access fails with "no such file", not with "denied");
//! - it has its own network space with `lo` only;
//! - it has its own process space: the search process runs under the same user but is not visible, cannot be signalled
//!   and its environment and memory cannot be read (property E3). The user is the same; the namespaces separate;
//! - the search socket stands at one fixed path, [`GAST_SUCH_SOCKET`]; its folder is not mounted;
//! - the environment is cleared and set again with five variables (the cloud harness gets three more, with fixed
//!   values);
//! - the cloud harness reaches the outside only through a forwarder on the own loopback that passes the bytes to one
//!   socket ([`weiter`]), and sees the bundle of certificates of the session at the place of the system bundle.
//!
//! There is no `seccomp` filter yet. A fault of the kernel breaks this enclosure.
//!
//! Use: describe ([`Beschreibung`]), build ([`Profil::bauen`], pure, runs on every platform), check the host
//! ([`Profil::vorpruefen`], Linux only: on another system it answers [`Fehler::NichtVerfuegbar`]; under macOS the run takes
//! the Seatbelt way of [`mac::vorbereiten`] instead, whose self test runs before every start), then run
//! [`Profil::befehl`]. The program "Lauf starten" (not part of this crate) calls these steps and replaces itself by the
//! command, so the pseudo-terminal stays the terminal of the harness.
//!
//! The stand-in harness for the outside tests exists only in test builds (feature `attrappe`, and the unit tests of
//! the crate).

mod beschreibung;
mod daten;
mod eingabe;
pub mod erweiterung;
mod fehler;
mod git;
mod json;
pub mod konfig_windows;
pub mod paket;
pub mod pfad;
mod profil;
pub mod profil_zelle;
pub mod starter;
pub mod verbote;
mod vorpruefung;
#[cfg(unix)]
pub mod weiter;
pub mod zelle;

// the unit tests of the crate check the stand-in too: they run without the feature (and so in the mutation run)
#[cfg(any(test, feature = "attrappe"))]
pub mod attrappe;

pub use beschreibung::COPILOT_PKG_ZIEL;
// the fixed values and places of claude (contract 1, "Konfigurationsorte von claude")
pub use beschreibung::{
    Beschreibung, COPILOT_PLATZHALTER, COPILOT_POLICY_ZIEL, Cloud, DATEI_ZIELE, DATEN_FD,
    DATEN_JE_BESCHREIBUNG, DATEN_MAX, DATEN_ZIELE, Datei, Daten, ETC_DATEIEN,
    GAST_ANFORDERN_SOCKET, GAST_GATE_SOCKET, GAST_MCP_SOCKET, GAST_MODELL_SOCKET, GAST_SUCH_SOCKET,
    GAST_WEITER, GESPRAECH_ORTE, GitOrdner, HARNESS_COPILOT, HARNESS_OPENCODE, HARNESS_PI, KETTEN,
    KETTEN_ZUSTAND, KONFIG_MASKE_MODUS, KONFIG_MASKEN, LOKAL_PORT, OPENCODE_HEIM_GITIGNORE,
    OPENCODE_HEIM_MODUS, OPENCODE_HEIM_ORDNER, OPENCODE_INHALT, OPENCODE_KONFIG_GITIGNORE,
    OPENCODE_KONFIG_ZIEL, OPENCODE_MODULE, OPENCODE_ORDNER, OPENCODE_PROGRAMMORDNER, OPENCODE_PURE,
    OPENCODE_SPERRE, OPENCODE_SPERRE_INHALT, OPENCODE_UMGEBUNG, OPENCODE_ZUSTAND, ORDNERMARKE_PFAD,
    PAKET_GAST_CACHE, PAKET_MARKE, PAKET_PLATTFORMEN, PI_EINSTELLUNGEN_ZIEL, PI_PROGRAMMORDNER,
    PI_SCHLUESSEL_ZIEL, PI_UMGEBUNG, Paket, System, Umgebung, Verteilung, WEITER_PORT,
    WURZEL_HARNESS, Zustand, fassung_gut, gespraech_ort, ketten, ketten_zustand, konfig_masken,
    opencode_ordner, paket_pfade, paket_ziel,
};
pub use beschreibung::{
    CLAUDE_EINSTELLUNGEN_ZIEL, CLAUDE_MCP_ZIEL, CLAUDE_PLATZHALTER, CLAUDE_UMGEBUNG,
    CLAUDE_VERWALTET_ZIEL, HARNESS_CLAUDE,
};
pub use daten::DatenGelegt;
pub use eingabe::{EINGABE_MAX, beschreibung_lesen, beschreibung_schreiben};
pub use fehler::Fehler;
pub use git::{git_orte, git_umgebung};
pub use paket::{
    PaketMangel, Vorentpacken, paket_pruefen, vorentpacken_lesen, vorentpacken_schreiben,
};
pub use profil::{
    ANKER_ABBRUCH, ANKER_NAME, ANKER_SKRIPT, BWRAP_PFAD, LEINE_FD, MARKE_FD, MARKE_VARIABLE,
    Profil, VORLADER_NAME, VORLADER_VARIABLE, vorlader_wert,
};
#[cfg(unix)]
pub use vorpruefung::vorentpacken_pruefen;
// the places of the configuration of copilot (contract 1, "Konfigurationsorte von copilot")
pub use beschreibung::{
    COPILOT_EINSTELLUNGEN_ZIEL, COPILOT_LSP_KONFIG_ZIEL, COPILOT_MCP_KONFIG_ZIEL,
    COPILOT_VERWALTET_ZIEL,
};
// the Seatbelt profile under macOS: pure, built and tested on every platform (contract `macos-einschluss`)
pub mod seatbelt;
// the start under the Seatbelt profile: the pure parts on every platform, the host checks, the self test and the start only
// under macOS (contract `macos-einschluss`, version 2, steps 6c and 8a to 8e, section 7)
pub mod mac;
// the calls of the system of the macOS start; the only module with `unsafe`, and only macOS builds it
#[cfg(target_os = "macos")]
mod sys {
    pub(crate) mod macos;
}
