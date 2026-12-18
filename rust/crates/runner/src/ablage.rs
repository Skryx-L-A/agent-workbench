//! The file system of the runner: the configuration (contract `runner`, section 5.1), the state folder with the device key, the
//! coupling and the seen assignments (section 5.2), and the chain of contract 5 (section 6).
//!
//! Under Unix the state folder is own, a folder, no link and mode 0700; every file is own, no link and without rights for group and
//! others, and is written as a new file of mode 0600 that replaces the old one by `rename` after `sync`. Under Windows the folder and
//! the files are made and opened through `winsys` (owner the own user, a protected list with the own user only).

use std::io::Read;
use std::path::{Path, PathBuf};

use ed25519_compact::{KeyPair, Seed};
use serde_json::Value;
use vergabe::form::{Signierer, geraet_von};

use crate::ablauf::{Ablage, Ablagefehler, Protokoll};
use crate::zustand::{Bestand, GROESSTE_DATEI, Konfiguration, Kopplung, konfiguration_lesen};

/// The file of the private device key: the 32 bytes of the seed.
pub const SCHLUESSEL: &str = "geraet.key";
/// The file of the coupling.
pub const KOPPLUNG: &str = "kopplung.json";
/// The file of the seen assignments.
pub const VERGABEN: &str = "vergaben.jsonl";
/// The lock after `vg.widerrufen` (contract `runner`, addendum 17.12.2026, section 15): while it is there, `koppeln` and `dienst`
/// start nothing; only `entkoppeln` removes it, together with key and coupling.
pub const SPERRE: &str = "sperre";
/// The content of the lock, canonical.
const SPERRE_INHALT: &[u8] = br#"{"code":"vg.widerrufen","fassung":1}"#;
/// The source of the lines in the chain (contract `runner`, section 6).
pub const QUELLE: &str = "runner";

/// The configuration under Linux (contract `runner`, section 5.1).
pub const KONFIGURATION_LINUX: &str = "/etc/werkbank/runner.json";

/// The device key.
pub struct Geraeteschluessel(KeyPair);

impl Geraeteschluessel {
    /// The key from its seed.
    #[must_use]
    pub fn aus_seed(seed: [u8; 32]) -> Geraeteschluessel {
        Geraeteschluessel(KeyPair::from_seed(Seed::new(seed)))
    }

    /// A new key from the random source of the system.
    ///
    /// # Errors
    /// `Ablagefehler` when the system gives no random bytes.
    pub fn erzeugen() -> Result<([u8; 32], Geraeteschluessel), Ablagefehler> {
        let mut seed = [0u8; 32];
        getrandom::fill(&mut seed).map_err(|_| Ablagefehler)?;
        Ok((seed, Geraeteschluessel::aus_seed(seed)))
    }

    /// The public key.
    #[must_use]
    pub fn oeffentlich(&self) -> [u8; 32] {
        *self.0.pk
    }

    /// The identifier of this device: the sha256 of the public key.
    #[must_use]
    pub fn geraet(&self) -> String {
        geraet_von(&self.oeffentlich())
    }
}

impl Signierer for Geraeteschluessel {
    fn signiere(&self, nachricht: &[u8]) -> [u8; 64] {
        *self.0.sk.sign(nachricht, None)
    }
}

/// The state folder.
#[derive(Debug, Clone)]
pub struct Zustandsordner {
    pfad: PathBuf,
}

impl Zustandsordner {
    /// Opens the state folder of the configuration; with `anlegen` a missing folder is made (its parent must exist).
    ///
    /// # Errors
    /// `Ablagefehler` (exit 74) when the folder is missing or not own, not a folder, a link, or has other rights than 0700.
    pub fn oeffnen(pfad: &Path, anlegen: bool) -> Result<Zustandsordner, Ablagefehler> {
        if anlegen && !sys::besteht(pfad) {
            sys::ordner_anlegen(pfad)?;
        }
        sys::ordner_pruefen(pfad)?;
        Ok(Zustandsordner {
            pfad: pfad.to_path_buf(),
        })
    }

    /// The path of the folder.
    #[must_use]
    pub fn pfad(&self) -> &Path {
        &self.pfad
    }

    /// The device key, the coupling and the seen assignments; `Ok(None)` when key or coupling is missing (not coupled).
    ///
    /// # Errors
    /// `Ablagefehler` (exit 74) when a file is unsafe or out of form, or the key does not belong to the coupling.
    pub fn laden(&self) -> Result<Option<(Bestand, Geraeteschluessel)>, Ablagefehler> {
        let Some(seed) = sys::lesen(&self.pfad.join(SCHLUESSEL))? else {
            return Ok(None);
        };
        let Some(kopplung) = sys::lesen(&self.pfad.join(KOPPLUNG))? else {
            return Ok(None);
        };
        let seed: [u8; 32] = seed.try_into().map_err(|_| Ablagefehler)?;
        let schluessel = Geraeteschluessel::aus_seed(seed);
        let kopplung = Kopplung::lesen(&kopplung).ok_or(Ablagefehler)?;
        if kopplung.geraet != schluessel.geraet() {
            return Err(Ablagefehler);
        }
        let mut bestand = Bestand::neu(kopplung);
        if let Some(v) = sys::lesen(&self.pfad.join(VERGABEN))? {
            bestand.vergaben_lesen(&v).ok_or(Ablagefehler)?;
        }
        Ok(Some((bestand, schluessel)))
    }

    /// Whether a device key is there.
    #[must_use]
    pub fn hat_schluessel(&self) -> bool {
        sys::besteht(&self.pfad.join(SCHLUESSEL))
    }

    /// Writes the seed of a new device key.
    ///
    /// # Errors
    /// `Ablagefehler` when the file cannot be written.
    pub fn schluessel_schreiben(&self, seed: &[u8; 32]) -> Result<(), Ablagefehler> {
        sys::schreiben(&self.pfad, SCHLUESSEL, seed)
    }

    /// Stores a confirmed coupling: first `kopplung.json` and `vergaben.jsonl`, then the key. A stop in between leaves a
    /// coupling without key; the folder then counts as not coupled, and the next `koppeln` makes a new key and replaces the
    /// coupling. The other order left a key without coupling, and `koppeln` ended with `runner.bereits_gekoppelt` until
    /// `entkoppeln` (review of 17.12.2026, N4).
    ///
    /// # Errors
    /// `Ablagefehler` when a file cannot be written.
    pub fn kopplung_ablegen(
        &mut self,
        seed: &[u8; 32],
        bestand: &Bestand,
    ) -> Result<(), Ablagefehler> {
        self.sichern(bestand)?;
        self.schluessel_schreiben(seed)
    }

    /// Writes the lock after `vg.widerrufen`, as a new file of the folder like every other. Key and coupling stay.
    ///
    /// # Errors
    /// `Ablagefehler` when the file cannot be written.
    pub fn sperren(&self) -> Result<(), Ablagefehler> {
        sys::schreiben(&self.pfad, SPERRE, SPERRE_INHALT)
    }

    /// Whether the lock is there.
    ///
    /// # Errors
    /// `Ablagefehler` when the file is there but fails the checks: not own, a link, or rights for others.
    pub fn gesperrt(&self) -> Result<bool, Ablagefehler> {
        Ok(sys::lesen(&self.pfad.join(SPERRE))?.is_some())
    }

    /// Removes key, coupling, assignments and the lock (`wb-runner entkoppeln`). The chain stays. The lock goes last, so a
    /// failure before leaves it in place.
    ///
    /// # Errors
    /// `Ablagefehler` when a file stays.
    pub fn entkoppeln(&self) -> Result<(), Ablagefehler> {
        for name in [SCHLUESSEL, KOPPLUNG, VERGABEN, SPERRE] {
            sys::loeschen(&self.pfad.join(name))?;
        }
        Ok(())
    }
}

impl Ablage for Zustandsordner {
    fn sichern(&mut self, bestand: &Bestand) -> Result<(), Ablagefehler> {
        sys::schreiben(&self.pfad, KOPPLUNG, &bestand.kopplung.bytes())?;
        sys::schreiben(&self.pfad, VERGABEN, &bestand.vergaben_bytes())
    }
}

/// The chain of contract 5 in the state folder, source `runner`, file `runner-<JJJJ-MM>.jsonl`.
#[derive(Debug, Clone)]
pub struct Kette {
    ordner: PathBuf,
}

impl Kette {
    /// The chain in `ordner`.
    #[must_use]
    pub fn neu(ordner: &Path) -> Kette {
        Kette {
            ordner: ordner.to_path_buf(),
        }
    }
}

impl Protokoll for Kette {
    fn bereit(&mut self, zeit_ms: i64) -> bool {
        formate::kette::abschnitt(QUELLE, zeit_ms).is_ok()
    }

    fn zeile(&mut self, zeile: &Value, zeit_ms: i64) -> Result<(), Ablagefehler> {
        formate::kette::anhaengen_zeile(&self.ordner, QUELLE, zeit_ms, zeile)
            .map(|_| ())
            .map_err(|_| Ablagefehler)
    }
}

/// Reads the configuration of this system (section 5.1).
///
/// # Errors
/// `Ablagefehler` (exit 78) when it is missing, unsafe or out of form.
pub fn konfiguration() -> Result<Konfiguration, Ablagefehler> {
    let bytes = sys::konfiguration_bytes()?;
    konfiguration_lesen(&bytes).ok_or(Ablagefehler)
}

fn begrenzt_lesen(mut datei: impl Read) -> Result<Vec<u8>, Ablagefehler> {
    let mut aus = Vec::new();
    let grenze = u64::try_from(GROESSTE_DATEI).unwrap_or(u64::MAX) + 1;
    (&mut datei)
        .take(grenze)
        .read_to_end(&mut aus)
        .map_err(|_| Ablagefehler)?;
    if aus.len() > GROESSTE_DATEI {
        return Err(Ablagefehler);
    }
    Ok(aus)
}

fn neuer_name(name: &str) -> String {
    format!("{name}.neu")
}

#[cfg(unix)]
mod sys {
    use std::fs::{self, OpenOptions};
    use std::io::{ErrorKind, Write};
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
    use std::path::Path;

    use super::{Ablagefehler, KONFIGURATION_LINUX, begrenzt_lesen, neuer_name};

    fn euid() -> u32 {
        rustix::process::geteuid().as_raw()
    }

    pub(super) fn besteht(pfad: &Path) -> bool {
        fs::symlink_metadata(pfad).is_ok()
    }

    pub(super) fn ordner_anlegen(pfad: &Path) -> Result<(), Ablagefehler> {
        fs::DirBuilder::new()
            .mode(0o700)
            .create(pfad)
            .map_err(|_| Ablagefehler)
    }

    pub(super) fn ordner_pruefen(pfad: &Path) -> Result<(), Ablagefehler> {
        let m = fs::symlink_metadata(pfad).map_err(|_| Ablagefehler)?;
        let gut = m.file_type().is_dir() && m.uid() == euid() && m.mode() & 0o777 == 0o700;
        if gut { Ok(()) } else { Err(Ablagefehler) }
    }

    pub(super) fn lesen(pfad: &Path) -> Result<Option<Vec<u8>>, Ablagefehler> {
        let m = match fs::symlink_metadata(pfad) {
            Ok(m) => m,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(Ablagefehler),
        };
        if !m.file_type().is_file() || m.uid() != euid() || m.mode() & 0o077 != 0 {
            return Err(Ablagefehler);
        }
        let datei = gleich_oeffnen(pfad, &m)?;
        begrenzt_lesen(datei).map(Some)
    }

    /// Opens the file that `lstat` saw: the open descriptor must be the same file (device and inode), so a link put in
    /// between is not followed into another file.
    fn gleich_oeffnen(pfad: &Path, m: &fs::Metadata) -> Result<fs::File, Ablagefehler> {
        let datei = fs::File::open(pfad).map_err(|_| Ablagefehler)?;
        let nach = datei.metadata().map_err(|_| Ablagefehler)?;
        if nach.ino() != m.ino() || nach.dev() != m.dev() || !nach.file_type().is_file() {
            return Err(Ablagefehler);
        }
        Ok(datei)
    }

    pub(super) fn schreiben(ordner: &Path, name: &str, bytes: &[u8]) -> Result<(), Ablagefehler> {
        let neu = ordner.join(neuer_name(name));
        match fs::remove_file(&neu) {
            Ok(()) => {}
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(_) => return Err(Ablagefehler),
        }
        let mut datei = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&neu)
            .map_err(|_| Ablagefehler)?;
        datei.write_all(bytes).map_err(|_| Ablagefehler)?;
        datei.sync_all().map_err(|_| Ablagefehler)?;
        drop(datei);
        fs::rename(&neu, ordner.join(name)).map_err(|_| Ablagefehler)?;
        fs::File::open(ordner)
            .and_then(|o| o.sync_all())
            .map_err(|_| Ablagefehler)
    }

    pub(super) fn loeschen(pfad: &Path) -> Result<(), Ablagefehler> {
        match fs::remove_file(pfad) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            Err(_) => Err(Ablagefehler),
        }
    }

    /// The configuration under Linux: owner root, no rights to write for group and others, a regular file, and every folder
    /// from `/` on owned by root without `& 022` and no link (section 5.1).
    pub(super) fn konfiguration_bytes() -> Result<Vec<u8>, Ablagefehler> {
        if !cfg!(target_os = "linux") {
            return Err(Ablagefehler);
        }
        let pfad = Path::new(KONFIGURATION_LINUX);
        let mut weg = pfad.parent();
        while let Some(o) = weg {
            let m = fs::symlink_metadata(o).map_err(|_| Ablagefehler)?;
            if !m.file_type().is_dir() || m.uid() != 0 || m.mode() & 0o022 != 0 {
                return Err(Ablagefehler);
            }
            weg = o.parent();
        }
        let m = fs::symlink_metadata(pfad).map_err(|_| Ablagefehler)?;
        if !m.file_type().is_file() || m.uid() != 0 || m.mode() & 0o022 != 0 {
            return Err(Ablagefehler);
        }
        let datei = gleich_oeffnen(pfad, &m)?;
        begrenzt_lesen(datei)
    }
}

#[cfg(windows)]
mod sys {
    use std::fs;
    use std::io::Write;
    use std::path::Path;

    use winsys::{Art, Fehler};

    use super::{Ablagefehler, begrenzt_lesen, neuer_name};

    pub(super) fn besteht(pfad: &Path) -> bool {
        fs::symlink_metadata(pfad).is_ok()
    }

    pub(super) fn ordner_anlegen(pfad: &Path) -> Result<(), Ablagefehler> {
        winsys::eigen_anlegen(pfad, Art::Ordner)
            .map(drop)
            .map_err(|_| Ablagefehler)
    }

    pub(super) fn ordner_pruefen(pfad: &Path) -> Result<(), Ablagefehler> {
        let griff = winsys::eigen_oeffnen(pfad, Art::Ordner, true).map_err(|_| Ablagefehler)?;
        winsys::nicht_umgelenkt(pfad, &griff).map_err(|_| Ablagefehler)
    }

    pub(super) fn lesen(pfad: &Path) -> Result<Option<Vec<u8>>, Ablagefehler> {
        match winsys::eigen_oeffnen(pfad, Art::Datei, true) {
            Ok(d) => begrenzt_lesen(d).map(Some),
            Err(Fehler::Fehlt) => Ok(None),
            Err(_) => Err(Ablagefehler),
        }
    }

    pub(super) fn schreiben(ordner: &Path, name: &str, bytes: &[u8]) -> Result<(), Ablagefehler> {
        let neu = ordner.join(neuer_name(name));
        if besteht(&neu) {
            fs::remove_file(&neu).map_err(|_| Ablagefehler)?;
        }
        let mut datei = winsys::eigen_anlegen(&neu, Art::Datei).map_err(|_| Ablagefehler)?;
        datei.write_all(bytes).map_err(|_| Ablagefehler)?;
        datei.sync_all().map_err(|_| Ablagefehler)?;
        drop(datei);
        fs::rename(&neu, ordner.join(name)).map_err(|_| Ablagefehler)
    }

    pub(super) fn loeschen(pfad: &Path) -> Result<(), Ablagefehler> {
        if besteht(pfad) {
            fs::remove_file(pfad).map_err(|_| Ablagefehler)?;
        }
        Ok(())
    }

    /// The configuration under Windows (H): `%ProgramData%\agent-workbench\runner\<SID>\runner.json`, `%ProgramData%` from the
    /// system, opened as a file managed by the administrators with the own user as reader.
    pub(super) fn konfiguration_bytes() -> Result<Vec<u8>, Ablagefehler> {
        let sid = winsys::eigene_sid().map_err(|_| Ablagefehler)?;
        let pfad = winsys::programmdaten()
            .map_err(|_| Ablagefehler)?
            .join("agent-workbench")
            .join("runner")
            .join(sid.text())
            .join("runner.json");
        let datei = winsys::verwaltet_oeffnen(&pfad, Art::Datei, &sid).map_err(|_| Ablagefehler)?;
        begrenzt_lesen(datei)
    }
}

#[cfg(not(any(unix, windows)))]
mod sys {
    use std::path::Path;

    use super::Ablagefehler;

    pub(super) fn besteht(_pfad: &Path) -> bool {
        false
    }
    pub(super) fn ordner_anlegen(_pfad: &Path) -> Result<(), Ablagefehler> {
        Err(Ablagefehler)
    }
    pub(super) fn ordner_pruefen(_pfad: &Path) -> Result<(), Ablagefehler> {
        Err(Ablagefehler)
    }
    pub(super) fn lesen(_pfad: &Path) -> Result<Option<Vec<u8>>, Ablagefehler> {
        Err(Ablagefehler)
    }
    pub(super) fn schreiben(
        _ordner: &Path,
        _name: &str,
        _bytes: &[u8],
    ) -> Result<(), Ablagefehler> {
        Err(Ablagefehler)
    }
    pub(super) fn loeschen(_pfad: &Path) -> Result<(), Ablagefehler> {
        Err(Ablagefehler)
    }
    pub(super) fn konfiguration_bytes() -> Result<Vec<u8>, Ablagefehler> {
        Err(Ablagefehler)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::{Geraeteschluessel, Zustandsordner};
    use crate::ablauf::Ablage;
    use crate::zustand::{Bestand, Kopplung};

    fn ordner(name: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("runner-ablage-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        p
    }

    #[test]
    fn key_coupling_and_assignments_survive_a_new_start() {
        let p = ordner("gut");
        let mut z = Zustandsordner::oeffnen(&p, true).expect("angelegt");
        let (seed, s) = Geraeteschluessel::erzeugen().expect("Zufall");
        z.schluessel_schreiben(&seed).expect("Schluessel");
        let b = Bestand::neu(Kopplung {
            person: "ps_0123456789abcdef0123456789abcdef".into(),
            geraet: s.geraet(),
            server_schluessel: [3; 32],
            folge: 4,
        });
        z.sichern(&b).expect("gesichert");
        let (b2, s2) = Zustandsordner::oeffnen(&p, false)
            .expect("offen")
            .laden()
            .expect("lesbar")
            .expect("gekoppelt");
        assert_eq!(b2, b);
        assert_eq!(s2.oeffentlich(), s.oeffentlich());
        z.entkoppeln().expect("entkoppelt");
        assert!(z.laden().expect("lesbar").is_none());
        std::fs::remove_dir_all(&p).expect("aufgeraeumt");
    }

    fn bestand(s: &Geraeteschluessel) -> Bestand {
        Bestand::neu(Kopplung {
            person: "ps_0123456789abcdef0123456789abcdef".into(),
            geraet: s.geraet(),
            server_schluessel: [3; 32],
            folge: 4,
        })
    }

    #[test]
    fn a_stop_before_the_key_leaves_the_folder_not_coupled_and_the_next_coupling_replaces_it() {
        let p = ordner("halb");
        let mut z = Zustandsordner::oeffnen(&p, true).expect("angelegt");
        let (seed, s) = Geraeteschluessel::erzeugen().expect("Zufall");
        // The key cannot be written: a folder stands where its new file goes.
        let sperrt = p.join("geraet.key.neu");
        std::fs::create_dir(&sperrt).expect("Ordner im Weg");
        assert!(z.kopplung_ablegen(&seed, &bestand(&s)).is_err());
        // The coupling came first; without the key the folder is not coupled, and `koppeln` is not refused.
        assert!(p.join("kopplung.json").exists());
        assert!(!z.hat_schluessel());
        assert!(z.laden().expect("lesbar").is_none());
        std::fs::remove_dir(&sperrt).expect("frei");
        let (seed2, s2) = Geraeteschluessel::erzeugen().expect("Zufall");
        z.kopplung_ablegen(&seed2, &bestand(&s2))
            .expect("gekoppelt");
        let (b2, k2) = z.laden().expect("lesbar").expect("gekoppelt");
        assert_eq!(k2.oeffentlich(), s2.oeffentlich());
        assert_eq!(b2.kopplung.geraet, s2.geraet());
        std::fs::remove_dir_all(&p).expect("aufgeraeumt");
    }

    #[test]
    fn a_lock_keeps_key_and_coupling_and_only_entkoppeln_removes_it() {
        let p = ordner("sperre");
        let mut z = Zustandsordner::oeffnen(&p, true).expect("angelegt");
        let (seed, s) = Geraeteschluessel::erzeugen().expect("Zufall");
        z.kopplung_ablegen(&seed, &bestand(&s)).expect("gekoppelt");
        // Counter check: a coupled folder without the lock is not locked.
        assert!(!z.gesperrt().expect("lesbar"));
        z.sperren().expect("gesperrt");
        assert!(z.gesperrt().expect("lesbar"));
        assert!(z.hat_schluessel());
        let (_, k) = z.laden().expect("lesbar").expect("noch gekoppelt");
        assert_eq!(k.oeffentlich(), s.oeffentlich());
        let modus = std::fs::metadata(p.join(super::SPERRE))
            .expect("Sperre")
            .permissions()
            .mode();
        assert_eq!(modus & 0o777, 0o600);
        z.entkoppeln().expect("entkoppelt");
        assert!(!z.gesperrt().expect("lesbar"));
        assert!(!z.hat_schluessel());
        std::fs::remove_dir_all(&p).expect("aufgeraeumt");
    }

    #[test]
    fn a_folder_with_other_rights_is_refused() {
        let p = ordner("offen");
        std::fs::create_dir(&p).expect("Ordner");
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).expect("Modus");
        assert!(Zustandsordner::oeffnen(&p, false).is_err());
        std::fs::remove_dir_all(&p).expect("aufgeraeumt");
    }
}
