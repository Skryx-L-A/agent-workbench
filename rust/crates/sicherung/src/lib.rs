//! Backup and checked restore of the installation (contract `rust/spec/sicherung`, A19, A140, A151).
//!
//! `wb sichern` writes one encrypted file (`XChaCha20-Poly1305`, head as associated data, outer sha256). `wb wiederherstellen`
//! opens it into an empty check target and runs eight fixed stages before anything of the operation changes. No network,
//! no unsafe code: the rights under Windows come only from the classes of `winsys`.

pub mod befehl;
mod code;
pub mod echt;
pub mod format;
pub mod liste;
pub mod manifest;
pub mod pfade;
pub mod rueckspiel;
pub mod schluessel;
pub mod sichern;
pub mod umgebung;
pub mod wiederherstellen;

pub use code::Code;

/// The lines on stderr before the line of the code.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bericht {
    /// The lines in their order.
    pub zeilen: Vec<String>,
}

impl Bericht {
    /// Adds a line.
    pub fn zeile(&mut self, z: String) {
        self.zeilen.push(z);
    }
}
