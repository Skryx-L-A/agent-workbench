//! The disk of the holder under Windows (section 2.2a): the store `halter\geheim\`, the files of the chain in `halter\protokoll\`
//! and the model list in `halter\modellwahl\`, all of the service account. Every folder and every file the holder makes comes from
//! `winsys::eigen_anlegen` (owner the own SID, a protected list with one entry of the own SID), every one it reads passes
//! `winsys::eigen_oeffnen` and `winsys::nicht_umgelenkt`. So the start (step 3) takes the files the holder wrote at the next start
//! again (OPEN 39).
//!
//! One exception (section 2.2a, "Rechte der Modellliste"): the folder `modellwahl\<SID>` of an account and every file of the list
//! in it come from `winsys::eigen_anlegen_mit_leser` with the SID of the account as reader, and are checked with
//! `winsys::eigen_oeffnen_mit_leser`; so the person reads its list and never writes it. `modellwahl` itself stays own.
//!
//! The order of the calls runs against the layer [`Dateien`]: under Windows [`crate::start_windows::Echt`] with `winsys`, in the
//! tests a stand-in, so that the order is tested on every system.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use winsys::{Fehler, Sid};

use crate::form;
use crate::geheim::Geheim;
use crate::speicher::{Abgelehnt, Gehalten, Speicher};

/// Most bytes of a file of the store: 12288 characters and the LF (section 2.3).
pub const DATEI_MAX: usize = form::DATEIWERT_MAX + 1;
/// Most bytes the holder reads of a file of the model list.
pub const LISTE_MAX: usize = crate::modellwahl::LESEN_MAX;
/// The anchor file of the chain of the holder (contract 5, source `halter`).
pub const ANKER: &str = "halter.anker.jsonl";
/// The class of a failed write of the model list: the folder is missing or breaks the rule.
pub const ORDNER_FEHLT: &str = "ordner";
/// The class of a failed write of the model list: making, writing or renaming the file failed.
pub const EIN_AUSGABE: &str = "ein_ausgabe";

/// The calls of the system the disk of the holder needs under Windows; every error is a refusal.
pub trait Dateien: Send + Sync {
    /// The bytes of an own file (`winsys::eigen_oeffnen` for reading, `winsys::nicht_umgelenkt`), at most `max` + 1.
    ///
    /// # Errors
    /// [`Fehler::Fehlt`] for a missing file, any other breach of the rule or error of reading.
    fn eigen_lesen(&self, pfad: &Path, max: usize) -> Result<Vec<u8>, Fehler>;
    /// The check of an own folder (`winsys::eigen_oeffnen`, `winsys::nicht_umgelenkt`).
    ///
    /// # Errors
    /// [`Fehler::Fehlt`] for a missing folder, any other breach of the rule.
    fn eigen_ordner(&self, pfad: &Path) -> Result<(), Fehler>;
    /// A new own folder (`winsys::eigen_anlegen`).
    ///
    /// # Errors
    /// [`Fehler::Besteht`] for an entry that exists, any other error.
    fn ordner_anlegen(&self, pfad: &Path) -> Result<(), Fehler>;
    /// A new own file (`winsys::eigen_anlegen`) with `inhalt`, written to the disk (`FlushFileBuffers`), then closed.
    ///
    /// # Errors
    /// [`Fehler::Besteht`] for an entry that exists, any other error; a file made is left for the caller to remove.
    fn datei_anlegen(&self, pfad: &Path, inhalt: &[u8]) -> Result<(), Fehler>;
    /// Renames the file `von` over `nach` (`MoveFileExW` with `MOVEFILE_REPLACE_EXISTING`); the file keeps its own list.
    ///
    /// # Errors
    /// Any error of the system.
    fn umbenennen(&self, von: &Path, nach: &Path) -> Result<(), Fehler>;
    /// Removes the file `pfad`.
    ///
    /// # Errors
    /// [`Fehler::Fehlt`] for a missing file, any other error.
    fn entfernen(&self, pfad: &Path) -> Result<(), Fehler>;
    /// The entries of the folder `pfad`: name and whether it is a folder.
    ///
    /// # Errors
    /// Any error of reading; a name that is no Unicode is [`Fehler::Form`].
    fn eintraege(&self, pfad: &Path) -> Result<Vec<(String, bool)>, Fehler>;
    /// The check of an own folder with the reader `leser` (`winsys::eigen_oeffnen_mit_leser`, `winsys::nicht_umgelenkt`).
    ///
    /// # Errors
    /// [`Fehler::Fehlt`] for a missing folder, any other breach of the rule.
    fn leser_ordner(&self, pfad: &Path, leser: &Sid) -> Result<(), Fehler>;
    /// A new own folder with the reader `leser` (`winsys::eigen_anlegen_mit_leser`).
    ///
    /// # Errors
    /// [`Fehler::Besteht`] for an entry that exists, any other error.
    fn leser_ordner_anlegen(&self, pfad: &Path, leser: &Sid) -> Result<(), Fehler>;
    /// A new own file with the reader `leser` (`winsys::eigen_anlegen_mit_leser`) with `inhalt`, written to the disk
    /// (`FlushFileBuffers`), then closed.
    ///
    /// # Errors
    /// [`Fehler::Besteht`] for an entry that exists, any other error; a file made is left for the caller to remove.
    fn leser_datei_anlegen(&self, pfad: &Path, inhalt: &[u8], leser: &Sid) -> Result<(), Fehler>;
    /// The bytes of an own file with the reader `leser` (`winsys::eigen_oeffnen_mit_leser` for reading,
    /// `winsys::nicht_umgelenkt`), at most `max` + 1.
    ///
    /// # Errors
    /// [`Fehler::Fehlt`] for a missing file, any other breach of the rule or error of reading.
    fn leser_lesen(&self, pfad: &Path, max: usize, leser: &Sid) -> Result<Vec<u8>, Fehler>;
}

fn io_fehler(e: &std::io::Error) -> Fehler {
    match e.kind() {
        std::io::ErrorKind::NotFound => Fehler::Fehlt,
        std::io::ErrorKind::AlreadyExists => Fehler::Besteht,
        _ => Fehler::Os(e.raw_os_error().unwrap_or(-1)),
    }
}

impl Dateien for crate::start_windows::Echt {
    fn eigen_lesen(&self, pfad: &Path, max: usize) -> Result<Vec<u8>, Fehler> {
        use std::io::Read;
        let datei = winsys::eigen_oeffnen(pfad, winsys::Art::Datei, true)?;
        winsys::nicht_umgelenkt(pfad, &datei)?;
        let mut bytes = Vec::new();
        let grenze = u64::try_from(max).unwrap_or(u64::MAX).saturating_add(1);
        datei
            .take(grenze)
            .read_to_end(&mut bytes)
            .map_err(|e| io_fehler(&e))?;
        Ok(bytes)
    }

    fn eigen_ordner(&self, pfad: &Path) -> Result<(), Fehler> {
        let griff = winsys::eigen_oeffnen(pfad, winsys::Art::Ordner, false)?;
        winsys::nicht_umgelenkt(pfad, &griff)
    }

    fn ordner_anlegen(&self, pfad: &Path) -> Result<(), Fehler> {
        winsys::eigen_anlegen(pfad, winsys::Art::Ordner).map(drop)
    }

    fn datei_anlegen(&self, pfad: &Path, inhalt: &[u8]) -> Result<(), Fehler> {
        use std::io::Write;
        let mut datei = winsys::eigen_anlegen(pfad, winsys::Art::Datei)?;
        datei
            .write_all(inhalt)
            .and_then(|()| datei.sync_all())
            .map_err(|e| io_fehler(&e))
    }

    fn umbenennen(&self, von: &Path, nach: &Path) -> Result<(), Fehler> {
        std::fs::rename(von, nach).map_err(|e| io_fehler(&e))
    }

    fn entfernen(&self, pfad: &Path) -> Result<(), Fehler> {
        std::fs::remove_file(pfad).map_err(|e| io_fehler(&e))
    }

    fn eintraege(&self, pfad: &Path) -> Result<Vec<(String, bool)>, Fehler> {
        let mut aus = Vec::new();
        for e in std::fs::read_dir(pfad).map_err(|e| io_fehler(&e))? {
            let e = e.map_err(|e| io_fehler(&e))?;
            let ordner = e.file_type().map_err(|e| io_fehler(&e))?.is_dir();
            aus.push((
                e.file_name().into_string().map_err(|_| Fehler::Form)?,
                ordner,
            ));
        }
        Ok(aus)
    }

    fn leser_ordner(&self, pfad: &Path, leser: &Sid) -> Result<(), Fehler> {
        let griff = winsys::eigen_oeffnen_mit_leser(pfad, winsys::Art::Ordner, false, leser)?;
        winsys::nicht_umgelenkt(pfad, &griff)
    }

    fn leser_ordner_anlegen(&self, pfad: &Path, leser: &Sid) -> Result<(), Fehler> {
        winsys::eigen_anlegen_mit_leser(pfad, winsys::Art::Ordner, leser).map(drop)
    }

    fn leser_datei_anlegen(&self, pfad: &Path, inhalt: &[u8], leser: &Sid) -> Result<(), Fehler> {
        use std::io::Write;
        let mut datei = winsys::eigen_anlegen_mit_leser(pfad, winsys::Art::Datei, leser)?;
        datei
            .write_all(inhalt)
            .and_then(|()| datei.sync_all())
            .map_err(|e| io_fehler(&e))
    }

    fn leser_lesen(&self, pfad: &Path, max: usize, leser: &Sid) -> Result<Vec<u8>, Fehler> {
        use std::io::Read;
        let datei = winsys::eigen_oeffnen_mit_leser(pfad, winsys::Art::Datei, true, leser)?;
        winsys::nicht_umgelenkt(pfad, &datei)?;
        let mut bytes = Vec::new();
        let grenze = u64::try_from(max).unwrap_or(u64::MAX).saturating_add(1);
        datei
            .take(grenze)
            .read_to_end(&mut bytes)
            .map_err(|e| io_fehler(&e))?;
        Ok(bytes)
    }
}

/// The value of the bytes of a file of the store: 1 to 12288 characters `\x21` to `\x7e` and exactly one LF at the end.
#[must_use]
pub fn wert_aus_datei(inhalt: &[u8]) -> Option<&[u8]> {
    let wert = inhalt.strip_suffix(b"\n")?;
    form::dateiwert_form(wert).then_some(wert)
}

/// An own folder: checked when it is there, made when it is missing (a folder made between the look and the making by another
/// thread is checked again).
fn ordner_sichern(sys: &dyn Dateien, pfad: &Path) -> Result<(), Fehler> {
    match sys.eigen_ordner(pfad) {
        Err(Fehler::Fehlt) => match sys.ordner_anlegen(pfad) {
            Ok(()) => Ok(()),
            Err(Fehler::Besteht) => sys.eigen_ordner(pfad),
            Err(e) => Err(e),
        },
        r => r,
    }
}

/// An own folder with the reader `leser`, as [`ordner_sichern`]: checked when it is there, made when it is missing.
fn leser_ordner_sichern(sys: &dyn Dateien, pfad: &Path, leser: &Sid) -> Result<(), Fehler> {
    match sys.leser_ordner(pfad, leser) {
        Err(Fehler::Fehlt) => match sys.leser_ordner_anlegen(pfad, leser) {
            Ok(()) => Ok(()),
            Err(Fehler::Besteht) => sys.leser_ordner(pfad, leser),
            Err(e) => Err(e),
        },
        r => r,
    }
}

/// Writes `inhalt` as `ordner\<name>` atomically: the new file `.<name>.neu` (a rest goes first) with `eigen_anlegen`, or with
/// `eigen_anlegen_mit_leser` when `leser` is given, the content to the disk, the rename over `name`. On an error the new file goes
/// again.
fn atomar(
    sys: &dyn Dateien,
    ordner: &Path,
    name: &str,
    inhalt: &[u8],
    leser: Option<&Sid>,
) -> Result<(), Fehler> {
    let neu = ordner.join(format!(".{name}.neu"));
    match sys.entfernen(&neu) {
        Ok(()) | Err(Fehler::Fehlt) => {}
        Err(e) => return Err(e),
    }
    let r = match leser {
        None => sys.datei_anlegen(&neu, inhalt),
        Some(l) => sys.leser_datei_anlegen(&neu, inhalt, l),
    }
    .and_then(|()| sys.umbenennen(&neu, &ordner.join(name)));
    if r.is_err() {
        let _ = sys.entfernen(&neu);
    }
    r
}

/// The disk of the holder under Windows.
pub struct Windows<D: Dateien> {
    sys: D,
    geheim: PathBuf,
    modellwahl: PathBuf,
    konten: BTreeSet<String>,
}

impl<D: Dateien> Windows<D> {
    /// The store `geheim` and the model list `modellwahl` (both under `halter`) for the accounts `konten` of `halter.json`.
    #[must_use]
    pub fn neu(sys: D, geheim: PathBuf, modellwahl: PathBuf, konten: BTreeSet<String>) -> Self {
        Windows {
            sys,
            geheim,
            modellwahl,
            konten,
        }
    }

    /// The value of the own file `pfad` of the store, `None` if it is missing or breaks a rule.
    fn wert(&self, pfad: &Path) -> Option<Geheim> {
        let inhalt = Geheim::neu(self.sys.eigen_lesen(pfad, DATEI_MAX).ok()?);
        wert_aus_datei(inhalt.bytes()).map(|w| Geheim::neu(w.to_vec()))
    }

    /// The secrets of one folder: `modell.*` directly in `geheim` (`konto` `None`), the others in `geheim\<SID>`.
    fn aus_ordner(&self, ordner: &Path, konto: Option<&str>, aus: &mut Vec<Gehalten>) {
        let Ok(mut eintraege) = self.sys.eintraege(ordner) else {
            return;
        };
        eintraege.sort();
        for (name, ist_ordner) in eintraege {
            let maschine = name.starts_with("modell.");
            if ist_ordner || !form::ist_name(&name) || maschine != konto.is_none() {
                continue;
            }
            if let Some(wert) = self.wert(&ordner.join(&name)) {
                aus.push(Gehalten {
                    name,
                    konto: konto.map(str::to_owned),
                    wert,
                });
            }
        }
    }

    /// The folder of the model list of `konto` and its reader: `modellwahl\<SID>` with the SID of an account of `konten` as reader
    /// (section 2.2a, "Rechte der Modellliste"), `modellwahl` without a reader for no account. `None` for an account outside
    /// `konten` and for one whose name is no SID.
    fn liste_von(&self, konto: Option<&str>) -> Option<(PathBuf, Option<Sid>)> {
        match konto {
            None => Some((self.modellwahl.clone(), None)),
            Some(k) if self.konten.contains(k) => {
                Some((self.modellwahl.join(k), Some(Sid::aus_text(k).ok()?)))
            }
            Some(_) => None,
        }
    }

    /// The check of the folder of a list: an own folder, or an own folder with its reader.
    fn liste_ordner_pruefen(&self, ordner: &Path, leser: Option<&Sid>) -> Result<(), Fehler> {
        match leser {
            None => self.sys.eigen_ordner(ordner),
            Some(l) => self.sys.leser_ordner(ordner, l),
        }
    }
}

impl<D: Dateien> Speicher for Windows<D> {
    fn alle(&self) -> Vec<Gehalten> {
        let mut aus = Vec::new();
        if self.sys.eigen_ordner(&self.geheim).is_err() {
            return aus;
        }
        self.aus_ordner(&self.geheim, None, &mut aus);
        for konto in &self.konten {
            let ordner = self.geheim.join(konto);
            if self.sys.eigen_ordner(&ordner).is_ok() {
                self.aus_ordner(&ordner, Some(konto), &mut aus);
            }
        }
        aus
    }

    fn je_konto(&self) -> bool {
        true
    }

    fn nimmt_uebergabe(&self) -> bool {
        true
    }

    fn uebergeben(&self, konto: &str, name: &str, wert: &[u8]) -> Result<(), Abgelehnt> {
        if !self.konten.contains(konto)
            || !form::ist_name(name)
            || !name.starts_with("anmeldung.")
            || !form::dateiwert_form(wert)
        {
            return Err(Abgelehnt);
        }
        self.sys.eigen_ordner(&self.geheim).map_err(|_| Abgelehnt)?;
        let ordner = self.geheim.join(konto);
        ordner_sichern(&self.sys, &ordner).map_err(|_| Abgelehnt)?;
        let mut bytes = Vec::with_capacity(wert.len() + 1);
        bytes.extend_from_slice(wert);
        bytes.push(b'\n');
        let inhalt = Geheim::neu(bytes);
        atomar(&self.sys, &ordner, name, inhalt.bytes(), None).map_err(|_| Abgelehnt)
    }

    fn kette_vorbereiten(&self, ordner: &Path, zeit_ms: i64) {
        let Ok(monat) = formate::kette::abschnitt("halter", zeit_ms) else {
            return;
        };
        for name in [ANKER, monat.as_str()] {
            let pfad = ordner.join(name);
            if self.sys.eigen_lesen(&pfad, 0) == Err(Fehler::Fehlt) {
                // a file made between the look and the making by another thread is taken as it is
                let _ = self.sys.datei_anlegen(&pfad, &[]);
            }
        }
    }

    fn liste_ordner(&self) -> Option<PathBuf> {
        Some(self.modellwahl.clone())
    }

    fn liste_schreiben(
        &self,
        konto: Option<&str>,
        name: &str,
        inhalt: &[u8],
    ) -> Result<(), &'static str> {
        let (ordner, leser) = self.liste_von(konto).ok_or(ORDNER_FEHLT)?;
        ordner_sichern(&self.sys, &self.modellwahl).map_err(|_| ORDNER_FEHLT)?;
        if let Some(l) = &leser {
            leser_ordner_sichern(&self.sys, &ordner, l).map_err(|_| ORDNER_FEHLT)?;
        }
        atomar(&self.sys, &ordner, name, inhalt, leser.as_ref()).map_err(|_| EIN_AUSGABE)
    }

    fn liste_lesen(&self, konto: Option<&str>, name: &str) -> Option<Vec<u8>> {
        let (ordner, leser) = self.liste_von(konto)?;
        self.sys.eigen_ordner(&self.modellwahl).ok()?;
        self.liste_ordner_pruefen(&ordner, leser.as_ref()).ok()?;
        let pfad = ordner.join(name);
        let b = match &leser {
            None => self.sys.eigen_lesen(&pfad, LISTE_MAX),
            Some(l) => self.sys.leser_lesen(&pfad, LISTE_MAX, l),
        }
        .ok()?;
        (b.len() <= LISTE_MAX).then_some(b)
    }

    fn liste_entfernen(&self, konto: Option<&str>, name: &str) -> bool {
        let Some((ordner, leser)) = self.liste_von(konto) else {
            return false;
        };
        self.liste_ordner_pruefen(&ordner, leser.as_ref()).is_ok()
            && matches!(
                self.sys.entfernen(&ordner.join(name)),
                Ok(()) | Err(Fehler::Fehlt)
            )
    }
}

#[cfg(test)]
pub(crate) mod probe {
    //! A stand-in of the system over a folder of the test: every entry the holder makes through the layer is marked as its own;
    //! an entry made past the layer (as the writer of `formate` would make it) is not, as under Windows a file that inherits the
    //! list of its folder. An entry made with a reader carries that reader: the own check refuses it, and the check with a reader
    //! takes only an entry made with the same reader, as under Windows the exact list of `winsys::eigen_oeffnen_mit_leser`.

    use std::collections::{BTreeMap, BTreeSet};
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;

    use winsys::{Art, Fehler, Sid};

    use super::{Dateien, io_fehler};

    /// The stand-in.
    #[derive(Default)]
    pub(crate) struct Probe {
        /// The entries made through the layer: own entries, each with the text of its reader, `None` without one.
        pub(crate) eigen: Mutex<BTreeMap<PathBuf, Option<String>>>,
        /// Paths whose next making fails.
        pub(crate) kaputt: Mutex<BTreeSet<PathBuf>>,
    }

    impl Probe {
        fn ist_eigen(&self, pfad: &Path) -> Result<(), Fehler> {
            self.mit_leser(pfad, None)
        }

        /// The entry exists, was made through the layer, and carries exactly the reader `leser`.
        fn mit_leser(&self, pfad: &Path, leser: Option<&Sid>) -> Result<(), Fehler> {
            if !pfad.exists() {
                return Err(Fehler::Fehlt);
            }
            match self.eigen.lock().expect("lock").get(pfad) {
                None => Err(Fehler::Fremd),
                Some(l) if l.as_deref() == leser.map(Sid::text).as_deref() => Ok(()),
                Some(_) => Err(Fehler::Offen),
            }
        }

        fn marke(&self, pfad: &Path) {
            self.marke_mit(pfad, None);
        }

        fn marke_mit(&self, pfad: &Path, leser: Option<&Sid>) {
            self.eigen
                .lock()
                .expect("lock")
                .insert(pfad.to_path_buf(), leser.map(Sid::text));
        }

        fn kaputt(&self, pfad: &Path) -> bool {
            self.kaputt.lock().expect("lock").remove(pfad)
        }
    }

    impl Dateien for Probe {
        fn eigen_lesen(&self, pfad: &Path, max: usize) -> Result<Vec<u8>, Fehler> {
            self.ist_eigen(pfad)?;
            let mut b = std::fs::read(pfad).map_err(|e| io_fehler(&e))?;
            b.truncate(max + 1);
            Ok(b)
        }

        fn eigen_ordner(&self, pfad: &Path) -> Result<(), Fehler> {
            self.ist_eigen(pfad)?;
            if pfad.is_dir() {
                Ok(())
            } else {
                Err(Fehler::Art)
            }
        }

        fn ordner_anlegen(&self, pfad: &Path) -> Result<(), Fehler> {
            if self.kaputt(pfad) {
                return Err(Fehler::Os(5));
            }
            std::fs::create_dir(pfad).map_err(|e| io_fehler(&e))?;
            self.marke(pfad);
            Ok(())
        }

        fn datei_anlegen(&self, pfad: &Path, inhalt: &[u8]) -> Result<(), Fehler> {
            use std::io::Write;
            if self.kaputt(pfad) {
                return Err(Fehler::Os(5));
            }
            let mut f = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(pfad)
                .map_err(|e| io_fehler(&e))?;
            self.marke(pfad);
            f.write_all(inhalt).map_err(|e| io_fehler(&e))
        }

        fn umbenennen(&self, von: &Path, nach: &Path) -> Result<(), Fehler> {
            std::fs::rename(von, nach).map_err(|e| io_fehler(&e))?;
            let mut e = self.eigen.lock().expect("lock");
            if let Some(l) = e.remove(von) {
                e.insert(nach.to_path_buf(), l);
            } else {
                e.remove(nach);
            }
            Ok(())
        }

        fn entfernen(&self, pfad: &Path) -> Result<(), Fehler> {
            std::fs::remove_file(pfad).map_err(|e| io_fehler(&e))?;
            self.eigen.lock().expect("lock").remove(pfad);
            Ok(())
        }

        fn eintraege(&self, pfad: &Path) -> Result<Vec<(String, bool)>, Fehler> {
            let mut aus = Vec::new();
            for e in std::fs::read_dir(pfad).map_err(|e| io_fehler(&e))? {
                let e = e.map_err(|e| io_fehler(&e))?;
                aus.push((
                    e.file_name().into_string().map_err(|_| Fehler::Form)?,
                    e.path().is_dir(),
                ));
            }
            Ok(aus)
        }

        fn leser_ordner(&self, pfad: &Path, leser: &Sid) -> Result<(), Fehler> {
            self.mit_leser(pfad, Some(leser))?;
            if pfad.is_dir() {
                Ok(())
            } else {
                Err(Fehler::Art)
            }
        }

        fn leser_ordner_anlegen(&self, pfad: &Path, leser: &Sid) -> Result<(), Fehler> {
            if self.kaputt(pfad) {
                return Err(Fehler::Os(5));
            }
            std::fs::create_dir(pfad).map_err(|e| io_fehler(&e))?;
            self.marke_mit(pfad, Some(leser));
            Ok(())
        }

        fn leser_datei_anlegen(
            &self,
            pfad: &Path,
            inhalt: &[u8],
            leser: &Sid,
        ) -> Result<(), Fehler> {
            self.datei_anlegen(pfad, inhalt)?;
            self.marke_mit(pfad, Some(leser));
            Ok(())
        }

        fn leser_lesen(&self, pfad: &Path, max: usize, leser: &Sid) -> Result<Vec<u8>, Fehler> {
            self.mit_leser(pfad, Some(leser))?;
            let mut b = std::fs::read(pfad).map_err(|e| io_fehler(&e))?;
            b.truncate(max + 1);
            Ok(b)
        }
    }

    /// The same stand-in as the system of the start (`start_windows::System`), so that a test runs step 3 over the files the
    /// holder wrote.
    impl crate::start_windows::System for Probe {
        fn eigene_sid(&self) -> Result<Sid, Fehler> {
            Err(Fehler::System)
        }
        fn konto_sid(&self, _name: &str) -> Result<Sid, Fehler> {
            Err(Fehler::System)
        }
        fn eltern(&self, _pfad: &Path) -> Result<(), Fehler> {
            Err(Fehler::System)
        }
        fn verwaltet_ordner(&self, _pfad: &Path, _leser: &[Sid]) -> Result<(), Fehler> {
            Err(Fehler::System)
        }
        fn verwaltet_lesen(
            &self,
            _pfad: &Path,
            _leser: &[Sid],
            _max: usize,
        ) -> Result<Vec<u8>, Fehler> {
            Err(Fehler::System)
        }
        fn eigen(&self, pfad: &Path, art: Art) -> Result<(), Fehler> {
            self.ist_eigen(pfad)?;
            if (art == Art::Ordner) == pfad.is_dir() {
                Ok(())
            } else {
                Err(Fehler::Art)
            }
        }
        fn anlegen(&self, pfad: &Path, art: Art) -> Result<(), Fehler> {
            match art {
                Art::Ordner => self.ordner_anlegen(pfad),
                Art::Datei => self.datei_anlegen(pfad, &[]),
            }
        }
        fn entfernen(&self, pfad: &Path) -> Result<(), Fehler> {
            Dateien::entfernen(self, pfad)
        }
        fn namen(&self, pfad: &Path) -> Result<Vec<String>, Fehler> {
            Ok(self.eintraege(pfad)?.into_iter().map(|(n, _)| n).collect())
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    use super::probe::Probe;
    use super::*;

    const SID_A: &str = "S-1-5-21-1000-1000-1000-1001";
    const SID_B: &str = "S-1-5-21-1000-1000-1000-1002";

    fn ordner(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "halter-ablage-windows-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).expect("folder of the test");
        p
    }

    /// The folder `halter` with `geheim` and `protokoll` as the start leaves them (own folders).
    fn halter(name: &str) -> (Windows<Probe>, PathBuf) {
        let h = ordner(name);
        let probe = Probe::default();
        for o in ["geheim", "protokoll"] {
            probe.ordner_anlegen(&h.join(o)).expect("own folder");
        }
        let konten = BTreeSet::from([SID_A.to_owned(), SID_B.to_owned()]);
        (
            Windows::neu(probe, h.join("geheim"), h.join("modellwahl"), konten),
            h,
        )
    }

    fn namen(s: &Windows<Probe>) -> Vec<(String, Option<String>, Vec<u8>)> {
        s.alle()
            .into_iter()
            .map(|g| (g.name, g.konto, g.wert.bytes().to_vec()))
            .collect()
    }

    #[test]
    fn wert_einer_datei() {
        assert_eq!(wert_aus_datei(b"abc\n"), Some(&b"abc"[..]));
        assert_eq!(wert_aus_datei(b"abc"), None);
        assert_eq!(wert_aus_datei(b"\n"), None);
        assert_eq!(wert_aus_datei(b"a c\n"), None);
        assert_eq!(wert_aus_datei(b"abc\n\n"), None);
        let lang = vec![b'x'; form::DATEIWERT_MAX];
        let mut d = lang.clone();
        d.push(b'\n');
        assert_eq!(wert_aus_datei(&d), Some(&lang[..]));
        let mut d = vec![b'x'; form::DATEIWERT_MAX + 1];
        d.push(b'\n');
        assert_eq!(wert_aus_datei(&d), None);
    }

    /// The handing over makes the folder of the account, lays the value down with LF, replaces a value of the same name and
    /// leaves no `.neu`; the store reads it back for its account only.
    #[test]
    fn uebergabe_legt_ab_und_ersetzt() {
        let (s, h) = halter("uebergabe");
        assert_eq!(
            s.uebergeben(SID_A, "anmeldung.copilot", b"wert-eins"),
            Ok(())
        );
        assert_eq!(
            std::fs::read(h.join("geheim").join(SID_A).join("anmeldung.copilot")).expect("file"),
            b"wert-eins\n"
        );
        assert_eq!(
            s.uebergeben(SID_A, "anmeldung.copilot", b"wert-zwei"),
            Ok(())
        );
        assert_eq!(s.uebergeben(SID_B, "anmeldung.copilot", b"wert-b"), Ok(()));
        assert_eq!(
            namen(&s),
            vec![
                (
                    "anmeldung.copilot".to_owned(),
                    Some(SID_A.to_owned()),
                    b"wert-zwei".to_vec()
                ),
                (
                    "anmeldung.copilot".to_owned(),
                    Some(SID_B.to_owned()),
                    b"wert-b".to_vec()
                ),
            ]
        );
        let rest: Vec<_> = std::fs::read_dir(h.join("geheim").join(SID_A))
            .expect("folder")
            .map(|e| e.expect("entry").file_name())
            .collect();
        assert_eq!(rest, vec![std::ffi::OsString::from("anmeldung.copilot")]);
        let _ = std::fs::remove_dir_all(h);
    }

    /// Every refusal of the handing over lays nothing down: another account, another kind, a value without the form, a store
    /// that is not own, a failed write (then no `.neu` stays).
    #[test]
    fn uebergabe_gegenproben() {
        let (s, h) = halter("uebergabe-gegen");
        let fremd = "S-1-5-21-1000-1000-1000-1003";
        assert_eq!(
            s.uebergeben(fremd, "anmeldung.copilot", b"w"),
            Err(Abgelehnt)
        );
        assert_eq!(s.uebergeben(SID_A, "mcp.tickets", b"w"), Err(Abgelehnt));
        assert_eq!(s.uebergeben(SID_A, "modell.x", b"w"), Err(Abgelehnt));
        assert_eq!(
            s.uebergeben(SID_A, "anmeldung.copilot", b"a b"),
            Err(Abgelehnt)
        );
        assert_eq!(
            s.uebergeben(SID_A, "anmeldung.copilot", b""),
            Err(Abgelehnt)
        );
        assert_eq!(s.uebergeben(SID_A, "../anmeldung.x", b"w"), Err(Abgelehnt));
        assert!(!h.join("geheim").join(SID_A).exists());
        // a folder of the account that is not own (made past the layer) refuses
        std::fs::create_dir(h.join("geheim").join(SID_A)).expect("folder");
        assert_eq!(
            s.uebergeben(SID_A, "anmeldung.copilot", b"w"),
            Err(Abgelehnt)
        );
        // a failed write leaves no new file
        let neu = h.join("geheim").join(SID_B).join(".anmeldung.copilot.neu");
        s.sys.kaputt.lock().expect("lock").insert(neu.clone());
        assert_eq!(
            s.uebergeben(SID_B, "anmeldung.copilot", b"w"),
            Err(Abgelehnt)
        );
        assert!(!neu.exists());
        assert!(
            !h.join("geheim")
                .join(SID_B)
                .join("anmeldung.copilot")
                .exists()
        );
        assert_eq!(namen(&s), Vec::new());
        let _ = std::fs::remove_dir_all(h);
    }

    /// The store reads `modell.*` directly in `geheim` (area `maschine`) and the other kinds only in the folder of an account of
    /// `konten`; a file past the layer, a file without the form and a folder of an account outside `konten` give nothing.
    #[test]
    fn lesen_nach_bereich_und_konto() {
        let (s, h) = halter("lesen");
        let g = h.join("geheim");
        s.sys
            .datei_anlegen(&g.join("modell.x"), b"m-wert\n")
            .expect("own");
        s.sys
            .datei_anlegen(&g.join("anmeldung.x"), b"a-wert\n")
            .expect("own");
        s.sys
            .datei_anlegen(&g.join("modell.leer"), b"\n")
            .expect("own");
        std::fs::write(g.join("modell.fremd"), b"f\n").expect("foreign");
        let fremd = g.join("S-1-5-21-1000-1000-1000-1003");
        s.sys.ordner_anlegen(&fremd).expect("own");
        s.sys
            .datei_anlegen(&fremd.join("anmeldung.copilot"), b"x\n")
            .expect("own");
        let a = g.join(SID_A);
        s.sys.ordner_anlegen(&a).expect("own");
        s.sys
            .datei_anlegen(&a.join("anmeldung.copilot"), b"t\n")
            .expect("own");
        s.sys
            .datei_anlegen(&a.join("modell.y"), b"y\n")
            .expect("own");
        s.sys
            .datei_anlegen(&a.join("mcp.tickets"), b"m\n")
            .expect("own");
        assert_eq!(
            namen(&s),
            vec![
                ("modell.x".to_owned(), None, b"m-wert".to_vec()),
                (
                    "anmeldung.copilot".to_owned(),
                    Some(SID_A.to_owned()),
                    b"t".to_vec()
                ),
                (
                    "mcp.tickets".to_owned(),
                    Some(SID_A.to_owned()),
                    b"m".to_vec()
                ),
            ]
        );
        let _ = std::fs::remove_dir_all(h);
    }

    /// OPEN 39: a chain line the writer of `formate` appends after [`Speicher::kette_vorbereiten`] lands in files of the holder,
    /// and step 3 of the start takes them at the next start; without the preparation the month file inherits the list of its
    /// folder, and step 3 refuses it.
    #[test]
    fn die_kette_besteht_den_naechsten_start() {
        let (s, h) = halter("kette");
        let orte = crate::start_windows::Orte {
            halter: h.clone(),
            ..crate::start_windows::Orte::unter(Path::new("/x"))
        };
        let zeit = 1_795_000_000_000;
        let zeile = serde_json::json!({"aktionsname": "halter.leck_gesperrt", "ergebnis": "abgelehnt",
            "grund": "leck", "op": "modell.aufruf", "ziel": "z"});
        s.kette_vorbereiten(&orte.protokoll(), zeit);
        formate::kette::anhaengen_zeile(&orte.protokoll(), "halter", zeit, &zeile).expect("line");
        // a second line and the next month
        s.kette_vorbereiten(&orte.protokoll(), zeit + 1);
        formate::kette::anhaengen_zeile(&orte.protokoll(), "halter", zeit + 1, &zeile)
            .expect("line");
        let spaeter = zeit + 40 * 86_400_000;
        s.kette_vorbereiten(&orte.protokoll(), spaeter);
        formate::kette::anhaengen_zeile(&orte.protokoll(), "halter", spaeter, &zeile)
            .expect("line");
        assert_eq!(crate::start_windows::kette_pruefen(&s.sys, &orte), Ok(()));
        let pruefung =
            formate::kette::pruefe_quelle(&orte.protokoll(), "halter", &"0".repeat(64), None)
                .expect("source");
        assert!(pruefung.ok(), "{pruefung:?}");
        assert_eq!(pruefung.zeilen, 3);
        // without the preparation
        let (s2, h2) = halter("kette-ohne");
        let orte2 = crate::start_windows::Orte {
            halter: h2.clone(),
            ..crate::start_windows::Orte::unter(Path::new("/x"))
        };
        formate::kette::anhaengen_zeile(&orte2.protokoll(), "halter", zeit, &zeile).expect("line");
        assert_eq!(
            crate::start_windows::kette_pruefen(&s2.sys, &orte2),
            Err(crate::code::Startfehler::KetteRechte)
        );
        let _ = std::fs::remove_dir_all(h);
        let _ = std::fs::remove_dir_all(h2);
    }

    /// The model list lies per account in `modellwahl\<SID>`, made at the first write; an account outside `konten` has no
    /// folder; the list is read back by the rule and removed.
    #[test]
    fn modellliste_je_konto() {
        let (s, h) = halter("liste");
        assert_eq!(s.liste_ordner(), Some(h.join("modellwahl")));
        assert_eq!(s.liste_lesen(Some(SID_A), "copilot-z.json"), None);
        assert_eq!(
            s.liste_schreiben(Some(SID_A), "copilot-z.json", b"{}"),
            Ok(())
        );
        assert_eq!(
            s.liste_schreiben(Some(SID_B), "copilot-z.json", b"[]"),
            Ok(())
        );
        assert_eq!(
            s.liste_lesen(Some(SID_A), "copilot-z.json").as_deref(),
            Some(&b"{}"[..])
        );
        assert_eq!(
            s.liste_lesen(Some(SID_B), "copilot-z.json").as_deref(),
            Some(&b"[]"[..])
        );
        let fremd = Some("S-1-5-21-1000-1000-1000-1003");
        assert_eq!(
            s.liste_schreiben(fremd, "copilot-z.json", b"{}"),
            Err(ORDNER_FEHLT)
        );
        assert_eq!(s.liste_lesen(fremd, "copilot-z.json"), None);
        assert!(!s.liste_entfernen(fremd, "copilot-z.json"));
        assert!(s.liste_entfernen(Some(SID_A), "copilot-z.json"));
        assert!(s.liste_entfernen(Some(SID_A), "copilot-z.json"));
        assert_eq!(s.liste_lesen(Some(SID_A), "copilot-z.json"), None);
        // a file past the layer is not read; a folder `modellwahl` that is not own refuses every write
        std::fs::write(
            h.join("modellwahl").join(SID_B).join("copilot-y.json"),
            b"{}",
        )
        .expect("file");
        assert_eq!(s.liste_lesen(Some(SID_B), "copilot-y.json"), None);
        let (s2, h2) = halter("liste-fremd");
        std::fs::create_dir(h2.join("modellwahl")).expect("folder");
        assert_eq!(
            s2.liste_schreiben(Some(SID_A), "copilot-z.json", b"{}"),
            Err(ORDNER_FEHLT)
        );
        let neu = h.join("modellwahl").join(SID_A).join(".copilot-z.json.neu");
        s.sys.kaputt.lock().expect("lock").insert(neu.clone());
        assert_eq!(
            s.liste_schreiben(Some(SID_A), "copilot-z.json", b"{}"),
            Err(EIN_AUSGABE)
        );
        assert!(!neu.exists());
        let _ = std::fs::remove_dir_all(h);
        let _ = std::fs::remove_dir_all(h2);
    }

    /// Section 2.2a, "Rechte der Modellliste": the folder `modellwahl\<SID>` and every file of the list in it carry the SID of the
    /// account as reader; `modellwahl` itself and a list without an account stay own without a reader. Counter probes: an own
    /// folder of the account without a reader (the form before the reader), a folder of another reader, and a file without a
    /// reader in the folder of the account refuse writing or reading.
    #[test]
    fn modellliste_mit_leser_des_kontos() {
        let (s, h) = halter("liste-leser");
        let leser_a = Sid::aus_text(SID_A).expect("form");
        let leser_b = Sid::aus_text(SID_B).expect("form");
        let mw = h.join("modellwahl");
        assert_eq!(
            s.liste_schreiben(Some(SID_A), "copilot-z.json", b"{}"),
            Ok(())
        );
        assert_eq!(s.liste_schreiben(None, "copilot-z.json", b"[]"), Ok(()));
        assert_eq!(s.sys.eigen_ordner(&mw), Ok(()));
        assert_eq!(s.sys.leser_ordner(&mw.join(SID_A), &leser_a), Ok(()));
        assert_eq!(s.sys.eigen_ordner(&mw.join(SID_A)), Err(Fehler::Offen));
        assert_eq!(
            s.sys.leser_ordner(&mw.join(SID_A), &leser_b),
            Err(Fehler::Offen),
            "another reader"
        );
        let datei = mw.join(SID_A).join("copilot-z.json");
        assert_eq!(
            s.sys.leser_lesen(&datei, LISTE_MAX, &leser_a).as_deref(),
            Ok(&b"{}"[..])
        );
        assert_eq!(s.sys.eigen_lesen(&datei, LISTE_MAX), Err(Fehler::Offen));
        assert_eq!(
            s.sys
                .eigen_lesen(&mw.join("copilot-z.json"), LISTE_MAX)
                .as_deref(),
            Ok(&b"[]"[..])
        );
        // a second write replaces the file, which keeps the reader
        assert_eq!(
            s.liste_schreiben(Some(SID_A), "copilot-z.json", b"{\"a\":1}"),
            Ok(())
        );
        assert_eq!(
            s.liste_lesen(Some(SID_A), "copilot-z.json").as_deref(),
            Some(&b"{\"a\":1}"[..])
        );
        assert_eq!(
            s.sys.leser_lesen(&datei, LISTE_MAX, &leser_a).map(|_| ()),
            Ok(())
        );
        // a file without the reader in the folder of the account is not read
        s.sys
            .datei_anlegen(&mw.join(SID_A).join("copilot-y.json"), b"{}")
            .expect("own file");
        assert_eq!(s.liste_lesen(Some(SID_A), "copilot-y.json"), None);
        // an own folder of the account without a reader refuses writing, reading and removing
        s.sys
            .ordner_anlegen(&mw.join(SID_B))
            .expect("own folder without a reader");
        assert_eq!(
            s.liste_schreiben(Some(SID_B), "copilot-z.json", b"{}"),
            Err(ORDNER_FEHLT)
        );
        assert_eq!(s.liste_lesen(Some(SID_B), "copilot-z.json"), None);
        assert!(!s.liste_entfernen(Some(SID_B), "copilot-z.json"));
        assert!(!mw.join(SID_B).join("copilot-z.json").exists());
        let _ = std::fs::remove_dir_all(h);
    }

    /// The disk takes a handing over and keeps a list per account.
    #[test]
    fn die_platte_nimmt_uebergaben_und_haelt_listen_je_konto() {
        let (s, h) = halter("art");
        assert!(s.je_konto());
        assert!(s.nimmt_uebergabe());
        let _ = std::fs::remove_dir_all(h);
    }

    /// The largest value (12288 characters and the LF) is read back, a file with one more byte is not read, and the whole file
    /// is read: the bound `DATEI_MAX` lets the LF and one byte beyond it through to the check.
    #[test]
    fn die_groesste_datei_wird_gelesen_eine_laengere_nicht() {
        let (s, h) = halter("datei-max");
        let max = vec![b'x'; form::DATEIWERT_MAX];
        assert_eq!(s.uebergeben(SID_A, "anmeldung.copilot", &max), Ok(()));
        assert!(
            namen(&s).iter().any(|(n, k, w)| n == "anmeldung.copilot"
                && k.as_deref() == Some(SID_A)
                && *w == max),
            "the longest value is held"
        );
        let zu_lang = h.join("geheim").join(SID_A).join("anmeldung.zwei");
        let mut d = max.clone();
        d.extend_from_slice(b"\n\n");
        std::fs::write(&zu_lang, d).expect("file");
        s.sys
            .eigen
            .lock()
            .expect("lock")
            .insert(zu_lang.clone(), None);
        assert!(
            !namen(&s).iter().any(|(n, ..)| n == "anmeldung.zwei"),
            "a file one byte longer than the rule is not a secret"
        );
        let _ = std::fs::remove_dir_all(h);
    }

    /// A layer that lists a folder where the store expects files, and answers every read: an entry that is a folder is never read
    /// as a file, whatever the layer answers for its path.
    struct Starr;

    impl Dateien for Starr {
        fn eigen_lesen(&self, _pfad: &Path, _max: usize) -> Result<Vec<u8>, Fehler> {
            Ok(b"wert\n".to_vec())
        }
        fn eigen_ordner(&self, _pfad: &Path) -> Result<(), Fehler> {
            Ok(())
        }
        fn ordner_anlegen(&self, _pfad: &Path) -> Result<(), Fehler> {
            Err(Fehler::System)
        }
        fn datei_anlegen(&self, _pfad: &Path, _inhalt: &[u8]) -> Result<(), Fehler> {
            Err(Fehler::System)
        }
        fn umbenennen(&self, _von: &Path, _nach: &Path) -> Result<(), Fehler> {
            Err(Fehler::System)
        }
        fn entfernen(&self, _pfad: &Path) -> Result<(), Fehler> {
            Err(Fehler::System)
        }
        fn eintraege(&self, _pfad: &Path) -> Result<Vec<(String, bool)>, Fehler> {
            Ok(vec![
                ("modell.ordner".to_owned(), true),
                ("anmeldung.datei".to_owned(), false),
            ])
        }
        fn leser_ordner(&self, _pfad: &Path, _leser: &Sid) -> Result<(), Fehler> {
            Err(Fehler::System)
        }
        fn leser_ordner_anlegen(&self, _pfad: &Path, _leser: &Sid) -> Result<(), Fehler> {
            Err(Fehler::System)
        }
        fn leser_datei_anlegen(
            &self,
            _pfad: &Path,
            _inhalt: &[u8],
            _leser: &Sid,
        ) -> Result<(), Fehler> {
            Err(Fehler::System)
        }
        fn leser_lesen(&self, _pfad: &Path, _max: usize, _leser: &Sid) -> Result<Vec<u8>, Fehler> {
            Err(Fehler::System)
        }
    }

    #[test]
    fn ein_eintrag_der_ein_ordner_ist_wird_nie_als_datei_gelesen() {
        let s = Windows::neu(
            Starr,
            PathBuf::from("geheim"),
            PathBuf::from("modellwahl"),
            BTreeSet::new(),
        );
        // `modell.ordner` is a folder in the area `maschine`, `anmeldung.datei` a file that belongs to an account: the folder
        // is skipped, the file of the wrong area too
        let mut aus = Vec::new();
        s.aus_ordner(Path::new("geheim"), None, &mut aus);
        assert!(
            aus.is_empty(),
            "{:?}",
            aus.iter().map(|g| &g.name).collect::<Vec<_>>()
        );
        // a file `anmeldung.datei` in the folder of an account is read
        let mut aus = Vec::new();
        s.aus_ordner(Path::new("geheim"), Some(SID_A), &mut aus);
        assert_eq!(
            aus.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(),
            ["anmeldung.datei"]
        );
    }

    /// The mapping of an error of `std::io` to the error of the layer: a missing entry, an entry that exists, any other error
    /// with its number, and `-1` where it has none.
    #[test]
    fn io_fehler_nach_art() {
        use std::io::{Error, ErrorKind};
        assert_eq!(io_fehler(&Error::from(ErrorKind::NotFound)), Fehler::Fehlt);
        assert_eq!(
            io_fehler(&Error::from(ErrorKind::AlreadyExists)),
            Fehler::Besteht
        );
        assert_eq!(io_fehler(&Error::from_raw_os_error(5)), Fehler::Os(5));
        assert_eq!(io_fehler(&Error::other("ohne Nummer")), Fehler::Os(-1));
    }

    /// The real layer: the calls of `std::fs` against a folder of the test (any system); a missing entry is `Fehlt`.
    #[test]
    fn echt_std_fs_aufrufe() {
        use crate::start_windows::Echt;
        let h = ordner("echt-fs");
        let a = h.join("a.txt");
        let b = h.join("b.txt");
        std::fs::write(&a, b"inhalt").expect("file");
        std::fs::create_dir(h.join("ordner")).expect("folder");
        assert_eq!(
            Dateien::eintraege(&Echt, &h).map(|mut e| {
                e.sort();
                e
            }),
            Ok(vec![
                ("a.txt".to_owned(), false),
                ("ordner".to_owned(), true)
            ])
        );
        assert_eq!(Dateien::umbenennen(&Echt, &a, &b), Ok(()));
        assert!(!a.exists() && b.exists());
        assert_eq!(std::fs::read(&b).expect("read"), b"inhalt");
        assert_eq!(Dateien::umbenennen(&Echt, &a, &b), Err(Fehler::Fehlt));
        assert_eq!(Dateien::entfernen(&Echt, &b), Ok(()));
        assert!(!b.exists());
        assert_eq!(Dateien::entfernen(&Echt, &b), Err(Fehler::Fehlt));
        assert_eq!(
            Dateien::eintraege(&Echt, &h.join("fehlt")),
            Err(Fehler::Fehlt)
        );
        let _ = std::fs::remove_dir_all(h);
    }

    /// Outside Windows the real layer refuses every call of `winsys` with `System` (fail closed), also the ones that would make
    /// or read an entry; the path has the form of Windows, so that the refusal comes from the system and not from the form.
    #[cfg(not(windows))]
    #[test]
    fn echt_verweigert_ausserhalb_von_windows() {
        use crate::start_windows::Echt;
        let p = Path::new(r"C:\ProgramData\agent-workbench\halter\geheim");
        let sid = Sid::system();
        assert_eq!(Dateien::eigen_lesen(&Echt, p, 10), Err(Fehler::System));
        assert_eq!(Dateien::eigen_ordner(&Echt, p), Err(Fehler::System));
        assert_eq!(Dateien::ordner_anlegen(&Echt, p), Err(Fehler::System));
        assert_eq!(Dateien::datei_anlegen(&Echt, p, b"x"), Err(Fehler::System));
        assert_eq!(Dateien::leser_ordner(&Echt, p, &sid), Err(Fehler::System));
        assert_eq!(
            Dateien::leser_ordner_anlegen(&Echt, p, &sid),
            Err(Fehler::System)
        );
        assert_eq!(
            Dateien::leser_datei_anlegen(&Echt, p, b"x", &sid),
            Err(Fehler::System)
        );
        assert_eq!(
            Dateien::leser_lesen(&Echt, p, 10, &sid),
            Err(Fehler::System)
        );
    }
}
