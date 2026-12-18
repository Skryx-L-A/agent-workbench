//! Calls of the file system for the store (contract section 6 and 10.4).
//!
//! SECURITY (A25): nothing below the fixed root of the service is reached by a path. The root is opened with
//! `O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_NONBLOCK | O_CLOEXEC`; every level below it, the store folder, its
//! subfolders and its files are opened with `openat` relative to the descriptor of the level above, each with
//! `O_NOFOLLOW | O_NONBLOCK | O_CLOEXEC`, so a symbolic link is never followed and a named pipe never blocks. Kind,
//! owner and mode come from `fstat` of the open descriptor:
//!
//! - the root and every folder between it and the store folder (the parents) belong to root or the service account
//!   and are writable neither for the group nor for others (`ablage_eltern`);
//! - the store folder and its subfolders belong to the service account with mode exactly 0700, every file with mode
//!   exactly 0600 (`ablage_eigner`, `ablage_modus`), and the kind must match (`ablage_art`).
//!
//! A store folder outside the root, or a path with `.` or `..` below it, is `ablage_ausserhalb`. The store folder is
//! held open for the life of the service; later calls go down from its descriptor and never resolve the path again.
//!
//! Writing is atomic: a temporary file `.<name>.tmp` in the same folder (created with `O_CREAT | O_EXCL | O_NOFOLLOW`
//! and mode 0600), `fsync`, `renameat` onto the target, `fsync` of the folder. The history is opened once for reading
//! and appending and held with an exclusive lock for the life of the service.
//!
//! On a system without these calls (Windows without the checked calls of the workspace) every call refuses with
//! `ablage_ohne_pruefung`: nothing is read unchecked.

#[cfg(unix)]
pub(crate) use unix::{
    Ordner, abschneiden, anhaengen, eintraege, entfernen, lesen, schreiben, sperren,
    unterordner_anlegen, unterordner_pruefen, verlauf_anlegen, verlauf_lesen, verlauf_oeffnen,
    welt_anlegen, welt_oeffnen,
};

#[cfg(all(test, unix))]
pub(crate) use unix::{Angabe, Art, ablage_regel, eltern_regel};

#[cfg(not(unix))]
pub(crate) use ohne_pruefung::{
    Ordner, abschneiden, anhaengen, eintraege, entfernen, lesen, schreiben, sperren,
    unterordner_anlegen, unterordner_pruefen, verlauf_anlegen, verlauf_lesen, verlauf_oeffnen,
    welt_anlegen, welt_oeffnen,
};

#[cfg(unix)]
mod unix {
    use std::fs::{self, File};
    use std::io::{self, Read, Write};
    use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
    use std::path::{Component, Path};

    use rustix::fs::{AtFlags, FileType, Mode, OFlags, Stat};
    use rustix::io::Errno;

    use crate::fehler::{AblageCode, Ablagefehler, Ausgang, ablage};

    /// The largest file of the store except the history, in bytes.
    const DATEI_MAX: u64 = 16 * 1024 * 1024;
    /// The largest history, in bytes.
    const VERLAUF_MAX: u64 = 256 * 1024 * 1024;

    const ORDNER_MODUS: u32 = 0o700;
    const DATEI_MODUS: u32 = 0o600;
    /// The bits of a parent that let the group or others write.
    const FREMD_SCHREIBBAR: u32 = 0o022;

    /// The open, checked store folder of one world and the service account it belongs to.
    pub(crate) struct Ordner {
        fd: OwnedFd,
        eigner: u32,
    }

    /// The kind of an opened object.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) enum Art {
        Ordner,
        Datei,
        Andere,
    }

    /// Kind, owner and permission bits of an opened object, from `fstat`.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) struct Angabe {
        pub(crate) art: Art,
        pub(crate) uid: u32,
        pub(crate) modus: u32,
    }

    fn angabe(st: &Stat) -> Angabe {
        let art = match FileType::from_raw_mode(st.st_mode) {
            FileType::RegularFile => Art::Datei,
            FileType::Directory => Art::Ordner,
            _ => Art::Andere,
        };
        // `st_mode` is `u32` under Linux and `u16` under macOS
        #[allow(clippy::useless_conversion)]
        let modus = u32::from(st.st_mode) & 0o7777;
        Angabe {
            art,
            uid: st.st_uid,
            modus,
        }
    }

    /// The rule of the store for a folder or a file of the store: the expected kind, the service account as owner,
    /// mode exactly 0700 for a folder and 0600 for a file.
    pub(crate) fn ablage_regel(a: &Angabe, art: Art, eigner: u32, rel: &str) -> Ausgang<()> {
        if a.art != art {
            return ablage(
                AblageCode::Art,
                Some(rel),
                "Das geoeffnete Objekt hat die falsche Art",
            );
        }
        if a.uid != eigner {
            return ablage(
                AblageCode::Eigner,
                Some(rel),
                format!("Eigner ist uid {}, erwartet {eigner}", a.uid),
            );
        }
        let soll = if art == Art::Ordner {
            ORDNER_MODUS
        } else {
            DATEI_MODUS
        };
        if a.modus != soll {
            return ablage(
                AblageCode::Modus,
                Some(rel),
                format!("Modus ist {:o}, erwartet {soll:o}", a.modus),
            );
        }
        Ok(())
    }

    /// The rule for the root and every folder between it and the store folder: a folder of root or the service
    /// account, writable neither for the group nor for others. `stufe` names the level for the text.
    pub(crate) fn eltern_regel(a: &Angabe, eigner: u32, stufe: &str) -> Ausgang<()> {
        if a.art != Art::Ordner {
            return ablage(AblageCode::Art, None, format!("{stufe}: kein Ordner"));
        }
        if a.uid != 0 && a.uid != eigner {
            return ablage(
                AblageCode::Eltern,
                None,
                format!(
                    "{stufe}: Eigner ist uid {}, erwartet root oder {eigner}",
                    a.uid
                ),
            );
        }
        if a.modus & FREMD_SCHREIBBAR != 0 {
            return ablage(
                AblageCode::Eltern,
                None,
                format!(
                    "{stufe}: Modus {:o} ist fuer Gruppe oder andere schreibbar",
                    a.modus
                ),
            );
        }
        Ok(())
    }

    fn os_fehler(code: AblageCode, rel: Option<&str>, wo: &str, e: Errno) -> Ablagefehler {
        Ablagefehler::neu(code, rel, format!("{wo}: {}", io::Error::from(e)))
    }

    fn io_fehler<T>(code: AblageCode, rel: &str, e: &io::Error) -> Ausgang<T> {
        ablage(code, Some(rel), e.to_string())
    }

    /// The error of a failed open. `art` is the kind of the name from `lstat`, if that worked: a link is
    /// `ablage_verknuepfung` whatever the open said (Linux gives `ENOTDIR` for a link opened with `O_DIRECTORY`).
    fn oeffnen_fehler(
        e: Errno,
        art: Option<FileType>,
        rel: Option<&str>,
        wo: &str,
        sonst: AblageCode,
    ) -> Ablagefehler {
        let code = if art == Some(FileType::Symlink) || e == Errno::LOOP {
            AblageCode::Verknuepfung
        } else if e == Errno::NOENT {
            AblageCode::Fehlt
        } else if e == Errno::EXIST {
            AblageCode::Vorhanden
        } else if e == Errno::NOTDIR {
            AblageCode::Art
        } else {
            sonst
        };
        os_fehler(code, rel, wo, e)
    }

    fn ordner_flaggen() -> OFlags {
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC
    }

    fn datei_flaggen() -> OFlags {
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC
    }

    fn verlauf_flaggen() -> OFlags {
        OFlags::RDWR | OFlags::APPEND | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC
    }

    fn neu_flaggen() -> OFlags {
        OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC
    }

    fn datei_mode() -> Mode {
        Mode::RUSR | Mode::WUSR
    }

    /// `openat` of one name relative to `dir`; on failure the kind of the name decides the code.
    fn at_oeffnen(
        dir: BorrowedFd<'_>,
        name: &str,
        flaggen: OFlags,
        mode: Mode,
        rel: Option<&str>,
        wo: &str,
        sonst: AblageCode,
    ) -> Ausgang<OwnedFd> {
        match rustix::fs::openat(dir, name, flaggen, mode) {
            Ok(fd) => Ok(fd),
            Err(e) => {
                let art = rustix::fs::statat(dir, name, AtFlags::SYMLINK_NOFOLLOW)
                    .ok()
                    .map(|st| FileType::from_raw_mode(st.st_mode));
                Err(oeffnen_fehler(e, art, rel, wo, sonst))
            }
        }
    }

    /// `fstat` of an open descriptor.
    fn angabe_von(fd: BorrowedFd<'_>, rel: Option<&str>, wo: &str) -> Ausgang<Angabe> {
        match rustix::fs::fstat(fd) {
            Ok(st) => Ok(angabe(&st)),
            Err(e) => Err(os_fehler(AblageCode::Lesen, rel, wo, e)),
        }
    }

    /// A name of the store must be one plain component: not empty, not `.` or `..`, no `/`.
    fn name_pruefen(name: &str, rel: &str) -> Ausgang<()> {
        if name.is_empty() || name == "." || name == ".." || name.contains('/') {
            return ablage(
                AblageCode::Kaputt,
                Some(rel),
                "Der Pfad ist kein Name der Ablage",
            );
        }
        Ok(())
    }

    /// The levels of `ordner` below `wurzel`, each a plain name; at least one. The root must be absolute.
    fn stufen<'a>(wurzel: &Path, ordner: &'a Path) -> Ausgang<Vec<&'a str>> {
        let ausserhalb = |text: String| ablage(AblageCode::Ausserhalb, None, text);
        if !wurzel.is_absolute() || wurzel.components().any(|c| c == Component::ParentDir) {
            return ausserhalb(format!(
                "Die Wurzel {} ist kein absoluter Pfad ohne '..'",
                wurzel.display()
            ));
        }
        let Ok(rest) = ordner.strip_prefix(wurzel) else {
            return ausserhalb(format!(
                "Der Weltordner {} liegt nicht unter der Wurzel {}",
                ordner.display(),
                wurzel.display()
            ));
        };
        let mut aus = Vec::new();
        for teil in rest.components() {
            let Component::Normal(name) = teil else {
                return ausserhalb(format!(
                    "Der Weltordner {} hat unter der Wurzel einen Teil, der kein Name ist",
                    ordner.display()
                ));
            };
            let Some(name) = name.to_str() else {
                return ausserhalb(format!(
                    "Der Weltordner {} hat unter der Wurzel einen Namen, der kein UTF-8 ist",
                    ordner.display()
                ));
            };
            aus.push(name);
        }
        if aus.is_empty() {
            return ausserhalb("Der Weltordner ist die Wurzel selbst".to_owned());
        }
        Ok(aus)
    }

    /// Opens the root, goes down with `openat` level by level to the folder that holds the store folder, and checks
    /// the root and every level with [`eltern_regel`]. Returns that folder and the name of the store folder in it.
    fn eltern_oeffnen<'a>(
        wurzel: &Path,
        ordner: &'a Path,
        eigner: u32,
    ) -> Ausgang<(OwnedFd, &'a str)> {
        let stufen = stufen(wurzel, ordner)?;
        let wo_wurzel = format!("Die Wurzel {}", wurzel.display());
        let mut fd = match rustix::fs::open(wurzel, ordner_flaggen(), Mode::empty()) {
            Ok(fd) => fd,
            Err(e) => {
                let art = rustix::fs::lstat(wurzel)
                    .ok()
                    .map(|st| FileType::from_raw_mode(st.st_mode));
                return Err(oeffnen_fehler(e, art, None, &wo_wurzel, AblageCode::Lesen));
            }
        };
        eltern_regel(
            &angabe_von(fd.as_fd(), None, &wo_wurzel)?,
            eigner,
            &wo_wurzel,
        )?;
        let Some((letzte, davor)) = stufen.split_last() else {
            return ablage(
                AblageCode::Ausserhalb,
                None,
                "Der Weltordner ist die Wurzel selbst",
            );
        };
        let mut weg = String::new();
        for name in davor {
            if !weg.is_empty() {
                weg.push('/');
            }
            weg.push_str(name);
            let wo = format!("Die Stufe {weg} unter der Wurzel");
            fd = at_oeffnen(
                fd.as_fd(),
                name,
                ordner_flaggen(),
                Mode::empty(),
                None,
                &wo,
                AblageCode::Lesen,
            )?;
            eltern_regel(&angabe_von(fd.as_fd(), None, &wo)?, eigner, &wo)?;
        }
        Ok((fd, *letzte))
    }

    /// Opens the folder `name` in `dir` and checks it as a folder of the store.
    fn ordner_at(dir: BorrowedFd<'_>, name: &str, rel: &str, eigner: u32) -> Ausgang<OwnedFd> {
        let fd = at_oeffnen(
            dir,
            name,
            ordner_flaggen(),
            Mode::empty(),
            Some(rel),
            rel,
            AblageCode::Lesen,
        )?;
        ablage_regel(
            &angabe_von(fd.as_fd(), Some(rel), rel)?,
            Art::Ordner,
            eigner,
            rel,
        )?;
        Ok(fd)
    }

    /// Creates the folder `name` in `dir` with mode 0700; it must not exist yet. Sets the mode on the descriptor
    /// (the umask may have taken bits away), checks it and makes the creation durable.
    fn ordner_neu(dir: BorrowedFd<'_>, name: &str, rel: &str, eigner: u32) -> Ausgang<OwnedFd> {
        if let Err(e) = rustix::fs::mkdirat(dir, name, Mode::RWXU) {
            let code = if e == Errno::EXIST {
                AblageCode::Vorhanden
            } else {
                AblageCode::Schreiben
            };
            return Err(os_fehler(code, Some(rel), rel, e));
        }
        let fd = at_oeffnen(
            dir,
            name,
            ordner_flaggen(),
            Mode::empty(),
            Some(rel),
            rel,
            AblageCode::Schreiben,
        )?;
        if let Err(e) = rustix::fs::fchmod(&fd, Mode::RWXU) {
            return Err(os_fehler(AblageCode::Schreiben, Some(rel), rel, e));
        }
        ablage_regel(
            &angabe_von(fd.as_fd(), Some(rel), rel)?,
            Art::Ordner,
            eigner,
            rel,
        )?;
        ordner_sync(dir, rel)?;
        Ok(fd)
    }

    fn ordner_sync(dir: BorrowedFd<'_>, rel: &str) -> Ausgang<()> {
        rustix::fs::fsync(dir).map_err(|e| os_fehler(AblageCode::Schreiben, Some(rel), rel, e))
    }

    /// Creates the store folder `ordner` below the fixed root `wurzel` with mode 0700; it must not exist yet, its
    /// parent must. The root and every level between are checked first.
    pub(crate) fn welt_anlegen(wurzel: &Path, ordner: &Path, eigner: u32) -> Ausgang<Ordner> {
        let (eltern, name) = eltern_oeffnen(wurzel, ordner, eigner)?;
        let fd = ordner_neu(eltern.as_fd(), name, ".", eigner)?;
        Ok(Ordner { fd, eigner })
    }

    /// Opens and checks the store folder `ordner` below the fixed root `wurzel`.
    pub(crate) fn welt_oeffnen(wurzel: &Path, ordner: &Path, eigner: u32) -> Ausgang<Ordner> {
        let (eltern, name) = eltern_oeffnen(wurzel, ordner, eigner)?;
        let fd = ordner_at(eltern.as_fd(), name, ".", eigner)?;
        Ok(Ordner { fd, eigner })
    }

    /// Creates a subfolder of the store with mode 0700.
    pub(crate) fn unterordner_anlegen(o: &Ordner, sub: &str) -> Ausgang<()> {
        name_pruefen(sub, sub)?;
        ordner_neu(o.fd.as_fd(), sub, sub, o.eigner).map(drop)
    }

    fn unterordner(o: &Ordner, sub: &str) -> Ausgang<OwnedFd> {
        name_pruefen(sub, sub)?;
        ordner_at(o.fd.as_fd(), sub, sub, o.eigner)
    }

    /// Checks a subfolder of the store.
    pub(crate) fn unterordner_pruefen(o: &Ordner, sub: &str) -> Ausgang<()> {
        unterordner(o, sub).map(drop)
    }

    /// Calls `f` with the folder that holds `rel` (the store folder or a checked subfolder) and the last name.
    fn im_ordner<T>(
        o: &Ordner,
        rel: &str,
        f: impl FnOnce(BorrowedFd<'_>, &str) -> Ausgang<T>,
    ) -> Ausgang<T> {
        if let Some((sub, name)) = rel.split_once('/') {
            name_pruefen(name, rel)?;
            let fd = unterordner(o, sub)?;
            f(fd.as_fd(), name)
        } else {
            name_pruefen(rel, rel)?;
            f(o.fd.as_fd(), rel)
        }
    }

    fn begrenzt(datei: &File, rel: &str, max: u64) -> Ausgang<Vec<u8>> {
        let mut aus = Vec::new();
        if let Err(e) = datei.take(max.saturating_add(1)).read_to_end(&mut aus) {
            return io_fehler(AblageCode::Lesen, rel, &e);
        }
        if u64::try_from(aus.len()).unwrap_or(u64::MAX) > max {
            return ablage(
                AblageCode::ZuGross,
                Some(rel),
                format!("Die Datei ist groesser als {max} Bytes"),
            );
        }
        Ok(aus)
    }

    /// Reads a checked file of the store; `rel` is `name` or `subfolder/name`.
    pub(crate) fn lesen(o: &Ordner, rel: &str) -> Ausgang<Vec<u8>> {
        im_ordner(o, rel, |dir, name| {
            let fd = at_oeffnen(
                dir,
                name,
                datei_flaggen(),
                Mode::empty(),
                Some(rel),
                rel,
                AblageCode::Lesen,
            )?;
            ablage_regel(
                &angabe_von(fd.as_fd(), Some(rel), rel)?,
                Art::Datei,
                o.eigner,
                rel,
            )?;
            begrenzt(&File::from(fd), rel, DATEI_MAX)
        })
    }

    fn liste(dir: BorrowedFd<'_>, rel: &str) -> Ausgang<Vec<String>> {
        let lesefehler = |e: Errno| os_fehler(AblageCode::Lesen, Some(rel), rel, e);
        let eintraege = rustix::fs::Dir::read_from(dir).map_err(lesefehler)?;
        let mut aus = Vec::new();
        for eintrag in eintraege {
            let eintrag = eintrag.map_err(lesefehler)?;
            let Ok(name) = eintrag.file_name().to_str() else {
                return ablage(
                    AblageCode::Kaputt,
                    Some(rel),
                    "Ein Name im Ordner ist kein UTF-8",
                );
            };
            if name != "." && name != ".." {
                aus.push(name.to_owned());
            }
        }
        aus.sort();
        Ok(aus)
    }

    /// The names in the store folder (`rel` is `.`) or in a checked subfolder. A name that is not UTF-8 is an error.
    pub(crate) fn eintraege(o: &Ordner, rel: &str) -> Ausgang<Vec<String>> {
        if rel == "." {
            liste(o.fd.as_fd(), rel)
        } else {
            liste(unterordner(o, rel)?.as_fd(), rel)
        }
    }

    /// Creates the file `name` in `dir` exclusively with mode 0600; `O_EXCL | O_NOFOLLOW` never follows a link.
    fn neu_anlegen(dir: BorrowedFd<'_>, name: &str, rel: &str, lesbar: bool) -> Ausgang<File> {
        let flaggen = if lesbar {
            neu_flaggen() | OFlags::RDWR | OFlags::APPEND
        } else {
            neu_flaggen() | OFlags::WRONLY
        };
        let fd = at_oeffnen(
            dir,
            name,
            flaggen,
            datei_mode(),
            Some(rel),
            rel,
            AblageCode::Schreiben,
        )?;
        if let Err(e) = rustix::fs::fchmod(&fd, datei_mode()) {
            return Err(os_fehler(AblageCode::Schreiben, Some(rel), rel, e));
        }
        Ok(File::from(fd))
    }

    /// Writes `inhalt` atomically to `rel` in the store: temporary file, `fsync`, `renameat`, `fsync` of the folder.
    pub(crate) fn schreiben(o: &Ordner, rel: &str, inhalt: &[u8]) -> Ausgang<()> {
        im_ordner(o, rel, |dir, name| {
            let zwischen = format!(".{name}.tmp");
            match rustix::fs::unlinkat(dir, zwischen.as_str(), AtFlags::empty()) {
                Ok(()) | Err(Errno::NOENT) => {}
                Err(e) => return Err(os_fehler(AblageCode::Schreiben, Some(rel), rel, e)),
            }
            let mut datei = neu_anlegen(dir, &zwischen, rel, false)?;
            if let Err(e) = datei.write_all(inhalt).and_then(|()| datei.sync_all()) {
                return io_fehler(AblageCode::Schreiben, rel, &e);
            }
            drop(datei);
            if let Err(e) = rustix::fs::renameat(dir, zwischen.as_str(), dir, name) {
                return Err(os_fehler(AblageCode::Schreiben, Some(rel), rel, e));
            }
            ordner_sync(dir, rel)
        })
    }

    /// Removes `rel` in the store, a file written by an interrupted action or a temporary file.
    pub(crate) fn entfernen(o: &Ordner, rel: &str) -> Ausgang<()> {
        im_ordner(o, rel, |dir, name| {
            if let Err(e) = rustix::fs::unlinkat(dir, name, AtFlags::empty()) {
                return Err(os_fehler(AblageCode::Schreiben, Some(rel), rel, e));
            }
            ordner_sync(dir, rel)
        })
    }

    /// Creates the history `rel` in the store folder exclusively and returns it open for reading and appending.
    pub(crate) fn verlauf_anlegen(o: &Ordner, rel: &str) -> Ausgang<File> {
        name_pruefen(rel, rel)?;
        let datei = neu_anlegen(o.fd.as_fd(), rel, rel, true)?;
        ablage_regel(
            &angabe_von(datei.as_fd(), Some(rel), rel)?,
            Art::Datei,
            o.eigner,
            rel,
        )?;
        ordner_sync(o.fd.as_fd(), rel)?;
        Ok(datei)
    }

    /// Opens the checked history `rel` in the store folder for reading and appending.
    pub(crate) fn verlauf_oeffnen(o: &Ordner, rel: &str) -> Ausgang<File> {
        name_pruefen(rel, rel)?;
        let fd = at_oeffnen(
            o.fd.as_fd(),
            rel,
            verlauf_flaggen(),
            Mode::empty(),
            Some(rel),
            rel,
            AblageCode::Lesen,
        )?;
        ablage_regel(
            &angabe_von(fd.as_fd(), Some(rel), rel)?,
            Art::Datei,
            o.eigner,
            rel,
        )?;
        Ok(File::from(fd))
    }

    /// Reads the whole history from its start.
    pub(crate) fn verlauf_lesen(verlauf: &File, rel: &str) -> Ausgang<Vec<u8>> {
        begrenzt(verlauf, rel, VERLAUF_MAX)
    }

    /// Takes the exclusive lock of the history; another service that holds it gives `ablage_belegt`.
    pub(crate) fn sperren(verlauf: &File, rel: &str) -> Ausgang<()> {
        match verlauf.try_lock() {
            Ok(()) => Ok(()),
            Err(fs::TryLockError::WouldBlock) => ablage(
                AblageCode::Belegt,
                Some(rel),
                "Ein anderer Dienst haelt diese Welt offen",
            ),
            Err(fs::TryLockError::Error(e)) => io_fehler(AblageCode::Lesen, rel, &e),
        }
    }

    /// Appends one line to the history and makes it durable.
    pub(crate) fn anhaengen(mut verlauf: &File, rel: &str, zeile: &[u8]) -> Ausgang<()> {
        match verlauf.write_all(zeile).and_then(|()| verlauf.sync_data()) {
            Ok(()) => Ok(()),
            Err(e) => io_fehler(AblageCode::Schreiben, rel, &e),
        }
    }

    /// Cuts the history after `laenge` bytes: removes a torn last line of an interrupted append.
    pub(crate) fn abschneiden(verlauf: &File, rel: &str, laenge: u64) -> Ausgang<()> {
        match verlauf.set_len(laenge).and_then(|()| verlauf.sync_data()) {
            Ok(()) => Ok(()),
            Err(e) => io_fehler(AblageCode::Schreiben, rel, &e),
        }
    }
}

#[cfg(not(unix))]
mod ohne_pruefung {
    use std::fs::File;
    use std::path::Path;

    use crate::fehler::{AblageCode, Ausgang, ablage};

    /// No store folder can be opened on this system; the type only fills the field of the service and is never
    /// made (a unit type would trip `clippy::let_unit_value` at the callers).
    pub(crate) type Ordner = File;

    fn nein<T>(rel: &str) -> Ausgang<T> {
        ablage(
            AblageCode::OhnePruefung,
            Some(rel),
            "Dieses System prueft Dateien nicht auf dem offenen Deskriptor; die Ablage lehnt ab",
        )
    }

    pub(crate) fn welt_anlegen(_wurzel: &Path, _ordner: &Path, _eigner: u32) -> Ausgang<Ordner> {
        nein(".")
    }

    pub(crate) fn welt_oeffnen(_wurzel: &Path, _ordner: &Path, _eigner: u32) -> Ausgang<Ordner> {
        nein(".")
    }

    pub(crate) fn unterordner_anlegen(_o: &Ordner, sub: &str) -> Ausgang<()> {
        nein(sub)
    }

    pub(crate) fn unterordner_pruefen(_o: &Ordner, sub: &str) -> Ausgang<()> {
        nein(sub)
    }

    pub(crate) fn lesen(_o: &Ordner, rel: &str) -> Ausgang<Vec<u8>> {
        nein(rel)
    }

    pub(crate) fn eintraege(_o: &Ordner, rel: &str) -> Ausgang<Vec<String>> {
        nein(rel)
    }

    pub(crate) fn schreiben(_o: &Ordner, rel: &str, _inhalt: &[u8]) -> Ausgang<()> {
        nein(rel)
    }

    pub(crate) fn entfernen(_o: &Ordner, rel: &str) -> Ausgang<()> {
        nein(rel)
    }

    pub(crate) fn verlauf_anlegen(_o: &Ordner, rel: &str) -> Ausgang<File> {
        nein(rel)
    }

    pub(crate) fn verlauf_oeffnen(_o: &Ordner, rel: &str) -> Ausgang<File> {
        nein(rel)
    }

    pub(crate) fn verlauf_lesen(_verlauf: &File, rel: &str) -> Ausgang<Vec<u8>> {
        nein(rel)
    }

    pub(crate) fn sperren(_verlauf: &File, rel: &str) -> Ausgang<()> {
        nein(rel)
    }

    pub(crate) fn anhaengen(_verlauf: &File, rel: &str, _zeile: &[u8]) -> Ausgang<()> {
        nein(rel)
    }

    pub(crate) fn abschneiden(_verlauf: &File, rel: &str, _laenge: u64) -> Ausgang<()> {
        nein(rel)
    }
}
