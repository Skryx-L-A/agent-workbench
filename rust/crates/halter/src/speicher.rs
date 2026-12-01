//! What the server keeps on the disk, on every system: the secrets of the store, the files of the chain and the model list. Under
//! Unix the store of the person (`crate::ablage`) and the folder `modellwahl` with modes 0700 and 0600; under Windows the folders
//! of the service account under `%ProgramData%\agent-workbench\halter` (`crate::ablage_windows`, section 2.2a).

use std::path::{Path, PathBuf};

use crate::geheim::Geheim;

/// A handing over that laid nothing down ([`Speicher::uebergeben`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Abgelehnt;

/// One held secret: its name, the account it belongs to (`None` in the area `maschine`) and its value, read anew.
#[derive(Debug)]
pub struct Gehalten {
    /// Name of the secret.
    pub name: String,
    /// Account of the owner (uid under Unix, SID under Windows), `None` for `modell.*`.
    pub konto: Option<String>,
    /// The value.
    pub wert: Geheim,
}

/// The disk of the server.
pub trait Speicher: Send + Sync {
    /// Every secret of the store with its value, read anew.
    fn alle(&self) -> Vec<Gehalten>;

    /// `true` if the model list lies per target and account (Windows, decision of the orchestrator, 01.12.2026, to OPEN 30);
    /// `false` if one account holds the store (Unix) and the list lies per target only.
    fn je_konto(&self) -> bool;

    /// `true` if this store takes `anmeldung.uebergeben` (Windows); under Unix `werkbank-anmelden` writes the file itself
    /// (section 2.3, F7 b).
    fn nimmt_uebergabe(&self) -> bool;

    /// Lays the value `wert` (without LF) of `name` down for the account `konto` atomically (section 2.2a, "Uebergabe in die
    /// Ablage").
    ///
    /// # Errors
    /// [`Abgelehnt`] for any error of the disk or a value, name or account outside the rule; nothing is laid down then.
    fn uebergeben(&self, konto: &str, name: &str, wert: &[u8]) -> Result<(), Abgelehnt>;

    /// Before a line is appended to the chain in `ordner` at `zeit_ms`: under Windows the files of the chain the writer of
    /// `formate` may make (the month file and the anchor) are made first with their own list (OPEN 39); under Unix nothing.
    fn kette_vorbereiten(&self, ordner: &Path, zeit_ms: i64);

    /// The folder of the model list, `None` without one.
    fn liste_ordner(&self) -> Option<PathBuf>;

    /// Writes the file `name` of the model list (of the account `konto` where [`Speicher::je_konto`]) atomically.
    ///
    /// # Errors
    /// The class of the failed write (`ordner` or `ein_ausgabe`).
    fn liste_schreiben(
        &self,
        konto: Option<&str>,
        name: &str,
        inhalt: &[u8],
    ) -> Result<(), &'static str>;

    /// The bytes of the file `name` of the model list by the rule of the readers, `None` if it is missing or breaks the rule.
    fn liste_lesen(&self, konto: Option<&str>, name: &str) -> Option<Vec<u8>>;

    /// Removes the file `name` of the model list after a failed write; `true` if no such file is left.
    fn liste_entfernen(&self, konto: Option<&str>, name: &str) -> bool;
}

/// The disk under Unix: the store of the person and the folder `modellwahl` next to the chain, both of the uid `konto`.
#[cfg(unix)]
pub struct Unix {
    ablage: crate::ablage::Ablage,
    modellwahl: crate::modellwahl::Ablage,
    konto: u32,
}

#[cfg(unix)]
impl Unix {
    /// The store `ablage` and the folder `modellwahl` next to the folder of the chain `kette`, of the uid `konto`.
    #[must_use]
    pub fn neu(ablage: crate::ablage::Ablage, kette: &Path, konto: u32) -> Self {
        Unix {
            ablage,
            modellwahl: crate::modellwahl::Ablage::neben(kette, konto),
            konto,
        }
    }
}

#[cfg(unix)]
impl Speicher for Unix {
    fn alle(&self) -> Vec<Gehalten> {
        let konto = self.konto.to_string();
        self.ablage
            .alle()
            .into_iter()
            .map(|(name, wert)| Gehalten {
                konto: (!name.starts_with("modell.")).then(|| konto.clone()),
                name,
                wert,
            })
            .collect()
    }

    fn je_konto(&self) -> bool {
        false
    }

    fn nimmt_uebergabe(&self) -> bool {
        false
    }

    fn uebergeben(&self, _konto: &str, _name: &str, _wert: &[u8]) -> Result<(), Abgelehnt> {
        Err(Abgelehnt)
    }

    fn kette_vorbereiten(&self, _ordner: &Path, _zeit_ms: i64) {}

    fn liste_ordner(&self) -> Option<PathBuf> {
        self.modellwahl.ordner()
    }

    fn liste_schreiben(
        &self,
        _konto: Option<&str>,
        name: &str,
        inhalt: &[u8],
    ) -> Result<(), &'static str> {
        self.modellwahl.schreiben(name, inhalt)
    }

    fn liste_lesen(&self, _konto: Option<&str>, name: &str) -> Option<Vec<u8>> {
        self.modellwahl.lesen(name)
    }

    fn liste_entfernen(&self, _konto: Option<&str>, name: &str) -> bool {
        self.modellwahl.entfernen(name)
    }
}
