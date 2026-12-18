//! What the commands need from the system: places, rights, time, randomness. The real systems stand in `echt`; the cases
//! use a stand-in in a scratch folder.

use std::path::{Path, PathBuf};

use crate::Code;
use crate::liste::{Klasse, Regel, Wurzel};

/// `sicherung.aufbewahrung` (contract, section 12).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aufbewahrung {
    /// Keep the newest `n`.
    Anzahl(u32),
    /// Delete every backup older than `n` days.
    Tage(u32),
}

/// The settings of the company (contract, section 12).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Einstellungen {
    /// `sicherung.ziel`.
    pub ziel: Option<PathBuf>,
    /// `sicherung.aufbewahrung`.
    pub aufbewahrung: Option<Aufbewahrung>,
}

/// The system below the commands.
pub trait Umgebung {
    /// `linux` or `windows`.
    fn system(&self) -> &'static str;
    /// Name and version of the product for the manifest.
    fn produkt(&self) -> String;
    /// Milliseconds since 1970 (UTC).
    fn jetzt_ms(&self) -> u64;
    /// Fills `puffer` from the randomness of the system.
    ///
    /// # Errors
    /// [`Code::Intern`] without randomness.
    fn zufall(&self, puffer: &mut [u8]) -> Result<(), Code>;
    /// True with raised rights (uid 0, or an elevated token of the administrators).
    fn erhoeht(&self) -> bool;
    /// The positive list of this system.
    fn liste(&self) -> Vec<Wurzel>;
    /// The folder of a row (for a row per person: of this person), or `None` when the system has no such place.
    fn ort(&self, wurzel: &Wurzel, person: Option<&str>) -> Option<PathBuf>;
    /// The persons that have a folder of this row.
    fn personen(&self, wurzel: &Wurzel) -> Vec<String>;
    /// The folder of the key of the backup.
    fn schluessel_ordner(&self) -> PathBuf;
    /// True when file and folder of the key have the rights of section 6.
    fn schluessel_rechte_ok(&self, datei: &Path) -> bool;
    /// Sets the rights of section 6 on the key file or its folder.
    ///
    /// # Errors
    /// [`Code::Intern`] when the rights cannot be set.
    fn schluessel_rechte_setzen(&self, pfad: &Path, ordner: bool) -> Result<(), Code>;
    /// The settings of the company.
    ///
    /// # Errors
    /// [`Code::Einstellung`] for an invalid form.
    fn einstellungen(&self) -> Result<Einstellungen, Code>;
    /// The places no target, check target or key output may lie in (section 9, step 2), besides the rows and the key folder.
    fn gesperrt(&self) -> Vec<PathBuf>;
    /// The default check target (section 10.1).
    fn pruefziel_vorgabe(&self) -> PathBuf;
    /// The folder of the quarantine (section 10.3, rule 2).
    fn quarantaene(&self) -> PathBuf;
    /// True when a decision point is set up that has no place in the positive list (section 7.1).
    fn stelle_ohne_ort(&self) -> bool;
    /// True while the operation runs (section 10.2).
    fn betrieb_laeuft(&self) -> bool;
    /// Sets the rights of `regel` on `pfad` (a folder when `ordner`).
    ///
    /// # Errors
    /// [`Code::Rechte`] when the rights cannot be set.
    fn rechte_setzen(
        &self,
        pfad: &Path,
        regel: Regel,
        person: Option<&str>,
        ordner: bool,
    ) -> Result<(), Code>;
    /// True when `pfad` carries exactly the rights of `regel`.
    fn rechte_pruefen(&self, pfad: &Path, regel: Regel, person: Option<&str>, ordner: bool)
    -> bool;
    /// The rights of the check target, the work folder and the quarantine (only the administrators).
    ///
    /// # Errors
    /// [`Code::Intern`] when the rights cannot be set.
    fn rechte_verwaltung(&self, pfad: &Path, ordner: bool) -> Result<(), Code>;
    /// Writes the files of a class that the restore cannot place itself into the restore folder of section 20.
    ///
    /// # Errors
    /// [`Code::Intern`] on every failure; the system without restore folders always fails.
    fn rueckspiel_ablegen(
        &self,
        klasse: Klasse,
        person: Option<&str>,
        dateien: &[(String, Vec<u8>)],
    ) -> Result<(), Code>;
}
