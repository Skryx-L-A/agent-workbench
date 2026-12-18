//! The working copy of the settings after E4 (contract `dienst`, Nachtrag "Arbeitskopie nach E4"; contract `regelebenen`, section
//! 15.14): once at the start of the service, right after the levels are loaded with the checked Firmenvorgabe, the loader of
//! `regelebenen` writes the block `effort` and the options of the pilot of the level `firma` into the file `lauf.einstellungen`.
//!
//! SECURITY: fail closed. Every error gives its code and the old file stays as it was; an error never passes as "no settings".
//! The checks go over descriptors: the folder is opened without following a link and checked (no write right for group and others),
//! the file is opened relative to it without following a link and checked (a regular file of the service's own user with exactly
//! the mode 0600). New bytes go into a side file made exclusively with mode 0600, `fsync`, `rename` onto the file and `fsync` of the
//! folder; a failed step removes the side file over the folder's descriptor.

use std::ffi::{OsStr, OsString};
use std::path::Path;

use regelebenen::Stand;

use crate::starten::Abgelehnt;

/// A link, no regular file, another owner, a mode other than 0600, a folder that is a link or writable for others, or another
/// refusal at the path than a missing file (a missing file is no error, point 4).
pub(crate) const DATEI_UNSICHER: &str = "ebenen.datei_unsicher";
/// Making, writing, `fsync` or `rename` of the side file or `fsync` of the folder failed.
pub(crate) const DATEI_SCHREIBEN: &str = "ebenen.datei_schreiben";
/// Windows only (point 2c, decision of the orchestrator, 16.12.2026): the settings file is missing, and `vorgabe.json` of the run folder
/// of the person cannot be read as the administrators keep it; nothing was made.
pub(crate) const VORGABE_UNLESBAR: &str = "ebenen.vorgabe_unlesbar";
/// Windows only (decision of the orchestrator, 16.12.2026): a data folder of the person from `lauf.json` is missing and cannot be
/// made, or its path holds a reparse point, a file or another entry that is no plain folder; nothing there was changed.
pub(crate) const DATENORDNER_UNSICHER: &str = "ebenen.datenordner_unsicher";
/// The fixed word of the refusal of every `Starten` after an error (point 6 of the Nachtrag).
pub(crate) const GRUND: &str = "einstellungsdatei";

/// The fixed text to a code of the table in point 7 of the Nachtrag.
fn text_zu(code: &str) -> &'static str {
    match code {
        DATEI_UNSICHER => "Einstellungsdatei unsicher",
        DATEI_SCHREIBEN => "Einstellungsdatei nicht schreibbar",
        VORGABE_UNLESBAR => "Vorgabe der Einstellungen nicht lesbar",
        DATENORDNER_UNSICHER => "Datenordner der Person nicht anlegbar",
        _ => "Einstellungsdatei nicht übernommen",
    }
}

/// The refusal of every `Starten` after an error with `code` (point 6 of the Nachtrag).
pub(crate) fn ablehnung(code: &str) -> Abgelehnt {
    Abgelehnt {
        grund: GRUND.to_owned(),
        code: code.to_owned(),
        text: text_zu(code).to_owned(),
    }
}

/// The account of the running process, the only source of the person of the file (point 5 of the Nachtrag; decision of the
/// orchestrator, 04.12.2026, option A): under Unix the name of the effective uid from the user database (`getpwuid_r`). The service
/// runs there as the person (a service of the user, never root). Never a file, a key of the start file or an environment variable.
/// Under Windows `DOMAIN\name` of the SID of `TokenUser` of the own token (`peerkanal::eigene_sid`, then `LookupAccountSidW`;
/// decision of the orchestrator, 16.12.2026, `sys::eigenes_konto`); `kennung_von` takes exactly this name back to the SID. No account
/// is guessed from a session.
pub(crate) fn eigenes_konto() -> Option<String> {
    #[cfg(unix)]
    {
        crate::lokal::konto_name(crate::sys::euid())
    }
    #[cfg(windows)]
    {
        crate::sys::eigenes_konto()
    }
}

/// The pseudonym of the person of `konto` (the account of the running process, [`eigenes_konto`]) for the field `herabstufen` of a
/// file of version 3. An account the start already mapped (an account of the Firmenvorgabe) takes its pseudonym from that mapping,
/// without a second question; any other goes the way of the service from an account to a pseudonym, `pseudonym`, the same as for the
/// accounts of the Firmenvorgabe (`kennung_von`, then the decision point). `None` without a loaded Firmenvorgabe (no gate), without
/// an account and without a mapping: then `herabstufen` is off (fail closed), without an error.
///
/// SECURITY: the pseudonym goes only to the loader; it never reaches stderr, a line or the state.
pub(crate) fn eigene_person(
    ebenen: &crate::ebenen::Ebenen,
    konto: Option<&str>,
    pseudonym: impl FnOnce(&str) -> Option<String>,
) -> Option<String> {
    let geladen = ebenen.vorgabe.as_ref().is_some_and(|v| v.code.is_none());
    if !geladen {
        return None;
    }
    let konto = konto?;
    match ebenen.zuordnung.iter().find(|(k, _)| k == konto) {
        Some((_, p)) => Some(p.clone()),
        None => pseudonym(konto),
    }
}

/// The three steps of the system of the working copy (the seam of the core, [`anwenden_kern`]; the seam of its tests).
pub(crate) trait Ablage {
    /// The checked folder of the file, held while the file is read and replaced.
    type Ordner;

    /// The folder of the file, checked. `Ok(None)`: a folder of the path is missing.
    ///
    /// # Errors
    /// [`DATEI_UNSICHER`]: a link, no folder, or a refusal other than a missing folder.
    fn ordner_oeffnen(&mut self, ordner: &Path) -> Result<Option<Self::Ordner>, &'static str>;

    /// The file `name` in `ordner`, checked; its bytes up to one byte over the bound of 65 536. `Ok(None)`: the file is missing.
    ///
    /// # Errors
    /// [`DATEI_UNSICHER`]: a link, no regular file, another owner or other rights, or a refusal other than a missing file.
    fn datei_lesen(
        &mut self,
        ordner: &Self::Ordner,
        name: &OsStr,
    ) -> Result<Option<Vec<u8>>, &'static str>;

    /// Writes `roh` into the side file `neben`, renames it onto `name` and flushes; a failed step removes the side file.
    ///
    /// # Errors
    /// [`DATEI_SCHREIBEN`]: a step failed; the old file stays.
    fn ersetzen(
        &mut self,
        ordner: &Self::Ordner,
        name: &OsStr,
        neben: &OsStr,
        roh: &[u8],
    ) -> Result<(), &'static str>;
}

/// The steps of the working copy over a system [`Ablage`]: the same for Unix and Windows. `Ok(true)`: new bytes were written;
/// `Ok(false)`: nothing was written.
///
/// # Errors
/// The code of point 7 of the Nachtrag; the file stays unchanged.
pub(crate) fn anwenden_kern<A: Ablage>(
    a: &mut A,
    pfad: &str,
    stand: &Stand,
    wer: Option<&str>,
) -> Result<bool, &'static str> {
    let p = Path::new(pfad);
    let (Some(ordner), Some(name)) = (p.parent(), p.file_name()) else {
        return Err(DATEI_UNSICHER);
    };
    // point 4: a missing file (a missing folder of the path or a missing file) starts nothing anyway, every start is
    // `einst_unlesbar` (DI12); no error of the service
    let Some(ordner) = a.ordner_oeffnen(ordner)? else {
        return Ok(false);
    };
    // a file over the bound arrives with one byte more than the bound; the reader of contract 2 refuses it (DI12 point 3): an
    // invalid file, point 2b
    let Some(roh) = a.datei_lesen(&ordner, name)? else {
        return Ok(false);
    };
    // The person of the file is that of the service's own account (`eigene_person`); without one the field `herabstufen` of a
    // file of version 3 is written with `an: false` (contract `regelebenen` 15.14, fail closed). alt: "The person of the file is
    // not known to the service at its start: no pseudonym".
    let neu = match regelebenen::einstellungsdatei::schreiben(&roh, stand, wer) {
        Ok(neu) => neu,
        // point 2a: a file of version 1 has no block `harness`, `effort` or `netzziele` (contract 2), nothing to narrow;
        // point 2b: a file the reader of contract 2 refuses starts nothing anyway, every start is `einst_unlesbar` (DI12).
        // Neither is an error of the service: nothing written, no field in the state.
        Err(
            regelebenen::einstellungsdatei::Dateifehler::Fassung(_)
            | regelebenen::einstellungsdatei::Dateifehler::Eingabe(_),
        ) => return Ok(false),
        Err(f) => return Err(f.code()),
    };
    if neu == roh {
        return Ok(false);
    }
    let mut neben = OsString::from(".");
    neben.push(name);
    neben.push(format!(".neu.{}", std::process::id()));
    a.ersetzen(&ordner, name, &neben, &neu)?;
    Ok(true)
}

/// Applies the loader to the file `pfad` with the levels `stand` and the person `wer` of the file ([`eigene_person`]). `Ok(true)`:
/// new bytes were written; `Ok(false)`: the loader gave the same bytes, and nothing was written (inode and time of change stay).
///
/// # Errors
/// The code of point 7 of the Nachtrag; the file stays unchanged.
pub(crate) fn anwenden(pfad: &str, stand: &Stand, wer: Option<&str>) -> Result<bool, &'static str> {
    #[cfg(unix)]
    {
        unix::anwenden_mit(pfad, stand, wer, crate::sys::euid(), &unix::umbenennen)
    }
    #[cfg(windows)]
    {
        crate::sys::arbeitskopie_anwenden(pfad, stand, wer)
    }
}

#[cfg(unix)]
mod unix {
    use std::ffi::OsStr;
    use std::io::{Read, Write};
    use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;

    use regelebenen::Stand;
    use rustix::fs::{AtFlags, FileType, Mode, OFlags};
    use rustix::io::Errno;

    use super::{Ablage, DATEI_SCHREIBEN, DATEI_UNSICHER, anwenden_kern};

    /// The bound of the settings file, the same as for reading it at a start (contract `dienst`, DI12 point 3, 65 536 bytes).
    const EINST_MAX: u64 = 65_536;

    /// The mode of the file and of the side file: read and write for the owner only.
    const MODUS: Mode = Mode::RUSR.union(Mode::WUSR);

    /// The bits of a folder writable for group or others.
    const FREMD_SCHREIBBAR: Mode = Mode::WGRP.union(Mode::WOTH);

    /// The step `rename` of the side file onto the file, both names relative to the folder (the seam of the tests).
    pub(super) type Umbenennen = dyn Fn(BorrowedFd<'_>, &OsStr, &OsStr) -> std::io::Result<()>;

    /// [`Umbenennen`] with the call of the system.
    pub(super) fn umbenennen(
        ordner: BorrowedFd<'_>,
        von: &OsStr,
        nach: &OsStr,
    ) -> std::io::Result<()> {
        rustix::fs::renameat(ordner, von, ordner, nach).map_err(Into::into)
    }

    /// The folder of the file: opened without following a link, a folder, and no write right for group and others. `None`: a
    /// folder of the path is missing (ENOENT).
    fn ordner_oeffnen(ordner: &Path) -> Result<Option<OwnedFd>, &'static str> {
        let flaggen = OFlags::from_iter([
            OFlags::RDONLY,
            OFlags::DIRECTORY,
            OFlags::NOFOLLOW,
            OFlags::CLOEXEC,
        ]);
        let fd = match rustix::fs::open(ordner, flaggen, Mode::empty()) {
            Ok(fd) => fd,
            Err(Errno::NOENT) => return Ok(None),
            // a link (ELOOP, or ENOTDIR together with O_DIRECTORY) and every other refusal
            Err(_) => return Err(DATEI_UNSICHER),
        };
        let st = rustix::fs::fstat(&fd).map_err(|_| DATEI_UNSICHER)?;
        if FileType::from_raw_mode(st.st_mode) != FileType::Directory
            || Mode::from_raw_mode(st.st_mode).intersects(FREMD_SCHREIBBAR)
        {
            return Err(DATEI_UNSICHER);
        }
        Ok(Some(fd))
    }

    /// The file `name` in `ordner`: opened without following a link and without blocking on a FIFO, a regular file of `eigner`
    /// with exactly the mode 0600; its bytes up to one byte over [`EINST_MAX`]. `None`: the file is missing (ENOENT).
    fn datei_lesen(
        ordner: BorrowedFd<'_>,
        name: &OsStr,
        eigner: u32,
    ) -> Result<Option<Vec<u8>>, &'static str> {
        let flaggen = OFlags::from_iter([
            OFlags::RDONLY,
            OFlags::NOFOLLOW,
            OFlags::NONBLOCK,
            OFlags::CLOEXEC,
        ]);
        let fd = match rustix::fs::openat(ordner, name, flaggen, Mode::empty()) {
            Ok(fd) => fd,
            Err(Errno::NOENT) => return Ok(None),
            Err(_) => return Err(DATEI_UNSICHER),
        };
        let st = rustix::fs::fstat(&fd).map_err(|_| DATEI_UNSICHER)?;
        // a folder, a FIFO or a device in the place of the file is no missing file
        if FileType::from_raw_mode(st.st_mode) != FileType::RegularFile {
            return Err(DATEI_UNSICHER);
        }
        if st.st_uid != eigner || Mode::from_raw_mode(st.st_mode) != MODUS {
            return Err(DATEI_UNSICHER);
        }
        let mut roh = Vec::new();
        std::fs::File::from(fd)
            .take(EINST_MAX + 1)
            .read_to_end(&mut roh)
            .map_err(|_| DATEI_UNSICHER)?;
        Ok(Some(roh))
    }

    /// Writes `roh` into the side file `neben`, renames it onto `name` and calls `fsync` on the folder. A failed step removes the
    /// side file over the folder's descriptor; a side file that could not be made is not there to remove.
    fn ersetzen(
        ordner: BorrowedFd<'_>,
        name: &OsStr,
        neben: &OsStr,
        roh: &[u8],
        umbenennen: &Umbenennen,
    ) -> Result<(), &'static str> {
        let flaggen = OFlags::from_iter([
            OFlags::WRONLY,
            OFlags::CREATE,
            OFlags::EXCL,
            OFlags::NOFOLLOW,
            OFlags::CLOEXEC,
        ]);
        let fd = rustix::fs::openat(ordner, neben, flaggen, MODUS).map_err(|_| DATEI_SCHREIBEN)?;
        let geschrieben = (|| -> std::io::Result<()> {
            // the mode is exactly 0600 whatever the umask of the process is
            rustix::fs::fchmod(&fd, MODUS)?;
            let mut datei = std::fs::File::from(fd);
            datei.write_all(roh)?;
            datei.sync_all()?;
            drop(datei);
            umbenennen(ordner, neben, name)
        })();
        if geschrieben.is_err() {
            let _ = rustix::fs::unlinkat(ordner, neben, AtFlags::empty());
            return Err(DATEI_SCHREIBEN);
        }
        rustix::fs::fsync(ordner).map_err(|_| DATEI_SCHREIBEN)
    }

    /// The system of the working copy under Unix: descriptors, `openat` and `renameat`.
    struct UnixAblage<'a> {
        eigner: u32,
        umbenennen: &'a Umbenennen,
    }

    impl Ablage for UnixAblage<'_> {
        type Ordner = OwnedFd;

        fn ordner_oeffnen(&mut self, ordner: &Path) -> Result<Option<OwnedFd>, &'static str> {
            ordner_oeffnen(ordner)
        }

        fn datei_lesen(
            &mut self,
            ordner: &OwnedFd,
            name: &OsStr,
        ) -> Result<Option<Vec<u8>>, &'static str> {
            datei_lesen(ordner.as_fd(), name, self.eigner)
        }

        fn ersetzen(
            &mut self,
            ordner: &OwnedFd,
            name: &OsStr,
            neben: &OsStr,
            roh: &[u8],
        ) -> Result<(), &'static str> {
            // a name with a byte of the form of a path is never made: `name` comes from `file_name`, the rest is fixed
            debug_assert!(!neben.as_bytes().contains(&b'/'));
            ersetzen(ordner.as_fd(), name, neben, roh, self.umbenennen)
        }
    }

    /// [`super::anwenden`] with the owner `eigner` the file must have and the step `umbenennen` (the seams of the tests).
    pub(super) fn anwenden_mit(
        pfad: &str,
        stand: &Stand,
        wer: Option<&str>,
        eigner: u32,
        umbenennen: &Umbenennen,
    ) -> Result<bool, &'static str> {
        anwenden_kern(&mut UnixAblage { eigner, umbenennen }, pfad, stand, wer)
    }
}

/// The cases the tests of the core and of the system share.
#[cfg(test)]
pub(crate) mod fall {
    use regelebenen::Stand;
    use serde_json::{Map, Value, json};

    /// The demonstration file of contract 2 (version 2).
    pub(crate) const VORFUEHRUNG: &str =
        include_str!("../../../spec/einstellungen/vorfuehrung.json");

    /// The limits of the block `effort` of the tests (the demonstration file has no block `effort`).
    pub(crate) fn grenzen() -> Value {
        json!([{"harness": "claude", "klasse": "internal", "erlaubt": ["low", "high"]}])
    }

    /// The demonstration file with the block `effort` of [`grenzen`].
    pub(crate) fn mit_effort() -> Vec<u8> {
        let mut datei: Value = serde_json::from_str(VORFUEHRUNG).expect("JSON");
        datei["effort"] = json!({ "grenzen": grenzen() });
        serde_json::to_vec_pretty(&datei).expect("bytes")
    }

    /// The state with the values of the level `firma` that keep [`mit_effort`] as it is: its block `effort` and both options on.
    pub(crate) fn stand_wie_vorfuehrung() -> Stand {
        let datei: Value = serde_json::from_str(VORFUEHRUNG).expect("JSON");
        let klassen = datei["klassen"]
            .as_array()
            .expect("classes")
            .iter()
            .map(|k| k.as_str().expect("class").to_owned())
            .collect();
        let mut firma = Map::new();
        firma.insert("effort.grenzen".to_owned(), grenzen());
        firma.insert("optionen.copilot_ohne_rueckfrage".to_owned(), json!(true));
        firma.insert("optionen.copilot_telemetrie".to_owned(), json!(true));
        let mut s = Stand {
            klassen,
            ..Stand::default()
        };
        s.werte.firma = firma;
        s
    }

    /// [`mit_effort`] as the loader writes it with [`stand_wie_vorfuehrung`]: the same content in canonical bytes.
    pub(crate) fn kanonisch() -> Vec<u8> {
        regelebenen::einstellungsdatei::schreiben(&mit_effort(), &stand_wie_vorfuehrung(), None)
            .expect("canonical")
    }

    /// [`mit_effort`] with spaces to `laenge` bytes: before its closing brace (`innen`) or after it. Each byte matters within
    /// the bound; after the bound the first 65 536 bytes alone are still a valid file.
    pub(crate) fn gepolstert(laenge: usize, innen: bool) -> Vec<u8> {
        let mut roh = mit_effort();
        let polster = vec![b' '; laenge - roh.len()];
        if innen {
            let klammer = roh.pop();
            assert_eq!(klammer, Some(b'}'));
            roh.extend(polster);
            roh.push(b'}');
        } else {
            roh.extend(polster);
        }
        assert_eq!(roh.len(), laenge);
        roh
    }
}

/// The tests of the core [`anwenden_kern`] over a recording stand-in of the system (under every system).
#[cfg(test)]
mod kern_tests {
    use std::ffi::OsStr;
    use std::path::Path;

    use regelebenen::Stand;
    use regelebenen::einstellungsdatei::HERABSTUFEN;
    use serde_json::{Value, json};

    use super::fall::{VORFUEHRUNG, gepolstert, kanonisch, mit_effort, stand_wie_vorfuehrung};
    use super::{Ablage, DATEI_SCHREIBEN, DATEI_UNSICHER, anwenden_kern};

    type Antwort<T> = Result<T, &'static str>;
    /// What the core gave to `ersetzen`: name, side name and bytes.
    type Ersatz = (String, String, Vec<u8>);

    /// The stand-in: it answers as set and records every call.
    struct Attrappe {
        ordner: Antwort<Option<()>>,
        datei: Antwort<Option<Vec<u8>>>,
        ersetzen: Antwort<()>,
        /// The calls in order: `ordner <path>`, `datei <name>`, `ersetzen`.
        aufrufe: Vec<String>,
        /// The arguments of `ersetzen`: name, side name and bytes.
        ersetzt: Vec<Ersatz>,
    }

    impl Attrappe {
        /// A stand-in whose folder is there and whose file holds `roh`.
        fn mit(roh: &[u8]) -> Self {
            Self {
                ordner: Ok(Some(())),
                datei: Ok(Some(roh.to_vec())),
                ersetzen: Ok(()),
                aufrufe: Vec::new(),
                ersetzt: Vec::new(),
            }
        }
    }

    impl Ablage for Attrappe {
        type Ordner = ();

        fn ordner_oeffnen(&mut self, ordner: &Path) -> Antwort<Option<()>> {
            self.aufrufe.push(format!("ordner {}", ordner.display()));
            self.ordner
        }

        fn datei_lesen(&mut self, (): &(), name: &OsStr) -> Antwort<Option<Vec<u8>>> {
            self.aufrufe
                .push(format!("datei {}", name.to_string_lossy()));
            self.datei.clone()
        }

        fn ersetzen(&mut self, (): &(), name: &OsStr, neben: &OsStr, roh: &[u8]) -> Antwort<()> {
            self.aufrufe.push("ersetzen".to_owned());
            self.ersetzt.push((
                name.to_string_lossy().into_owned(),
                neben.to_string_lossy().into_owned(),
                roh.to_vec(),
            ));
            self.ersetzen
        }
    }

    const PFAD: &str = "/wo/ordner/einst.json";

    #[test]
    fn kern_missing_folder_writes_nothing() {
        let mut a = Attrappe::mit(&mit_effort());
        a.ordner = Ok(None);
        assert_eq!(
            anwenden_kern(&mut a, PFAD, &Stand::default(), None),
            Ok(false)
        );
        assert_eq!(a.aufrufe, ["ordner /wo/ordner"]);
    }

    #[test]
    fn kern_missing_file_writes_nothing() {
        let mut a = Attrappe::mit(&mit_effort());
        a.datei = Ok(None);
        assert_eq!(
            anwenden_kern(&mut a, PFAD, &Stand::default(), None),
            Ok(false)
        );
        assert_eq!(a.aufrufe, ["ordner /wo/ordner", "datei einst.json"]);
    }

    #[test]
    fn kern_same_bytes_call_no_replace() {
        let mut a = Attrappe::mit(&kanonisch());
        assert_eq!(
            anwenden_kern(&mut a, PFAD, &stand_wie_vorfuehrung(), None),
            Ok(false)
        );
        assert_eq!(a.aufrufe, ["ordner /wo/ordner", "datei einst.json"]);
        assert_eq!(a.ersetzt, Vec::<Ersatz>::new());
    }

    #[test]
    fn kern_version_1_and_invalid_file_call_no_replace() {
        let fall: Value = serde_json::from_str(include_str!(
            "../../../spec/einstellungen/faelle/gueltig-fassung-1.json"
        ))
        .expect("case");
        let fassung_1 = fall["text"].as_str().expect("text").as_bytes().to_vec();
        for (name, roh) in [
            ("fassung 1", fassung_1),
            ("form", br#"{"fassung": 1, "routen": 5}"#.to_vec()),
            ("null", b"null".to_vec()),
            ("gross", gepolstert(65_537, false)),
        ] {
            let mut a = Attrappe::mit(&roh);
            assert_eq!(
                anwenden_kern(&mut a, PFAD, &stand_wie_vorfuehrung(), None),
                Ok(false),
                "{name}"
            );
            assert!(a.ersetzt.is_empty(), "{name}");
            assert_eq!(a.aufrufe.len(), 2, "{name}");
        }
    }

    #[test]
    fn kern_loader_error_passes_its_code() {
        let mut stand = stand_wie_vorfuehrung();
        stand.werte.firma.insert(
            "effort.grenzen".to_owned(),
            json!([{"harness": "claude", "klasse": "gibt-es-nicht", "erlaubt": ["low"]}]),
        );
        let mut a = Attrappe::mit(&mit_effort());
        assert_eq!(
            anwenden_kern(&mut a, PFAD, &stand, None),
            Err("ebenen.firmenwert_ungueltig")
        );
        assert_eq!(a.ersetzt, Vec::<Ersatz>::new());
    }

    #[test]
    fn kern_new_bytes_go_with_the_side_name() {
        let mut a = Attrappe::mit(VORFUEHRUNG.as_bytes());
        let stand = Stand::default();
        assert_eq!(anwenden_kern(&mut a, PFAD, &stand, None), Ok(true));
        let erwartet =
            regelebenen::einstellungsdatei::schreiben(VORFUEHRUNG.as_bytes(), &stand, None)
                .expect("loader");
        assert_ne!(erwartet, VORFUEHRUNG.as_bytes());
        assert_eq!(
            a.ersetzt,
            [(
                "einst.json".to_owned(),
                format!(".einst.json.neu.{}", std::process::id()),
                erwartet
            )]
        );
        assert_eq!(
            a.aufrufe,
            ["ordner /wo/ordner", "datei einst.json", "ersetzen"]
        );
    }

    #[test]
    fn kern_errors_of_the_seam_pass_unchanged() {
        for fehler in [DATEI_UNSICHER, DATEI_SCHREIBEN] {
            let mut a = Attrappe::mit(VORFUEHRUNG.as_bytes());
            a.ordner = Err(fehler);
            assert_eq!(
                anwenden_kern(&mut a, PFAD, &Stand::default(), None),
                Err(fehler)
            );
            assert_eq!(a.aufrufe, ["ordner /wo/ordner"]);

            let mut a = Attrappe::mit(VORFUEHRUNG.as_bytes());
            a.datei = Err(fehler);
            assert_eq!(
                anwenden_kern(&mut a, PFAD, &Stand::default(), None),
                Err(fehler)
            );
            assert_eq!(a.ersetzt, Vec::<Ersatz>::new());

            let mut a = Attrappe::mit(VORFUEHRUNG.as_bytes());
            a.ersetzen = Err(fehler);
            assert_eq!(
                anwenden_kern(&mut a, PFAD, &Stand::default(), None),
                Err(fehler)
            );
            assert_eq!(a.ersetzt.len(), 1);
        }
    }

    #[test]
    fn kern_path_without_parent_or_name_is_unsafe() {
        for pfad in ["/", ""] {
            let mut a = Attrappe::mit(VORFUEHRUNG.as_bytes());
            assert_eq!(
                anwenden_kern(&mut a, pfad, &Stand::default(), None),
                Err(DATEI_UNSICHER),
                "{pfad:?}"
            );
            assert!(a.aufrufe.is_empty(), "{pfad:?}: no step of the system");
        }
    }

    #[test]
    fn kern_person_reaches_the_loader() {
        const PS: &str = "ps_0000000000000000000000000000a001";
        let mut drei: Value = serde_json::from_str(VORFUEHRUNG).expect("JSON");
        drei["fassung"] = json!(3);
        let roh = serde_json::to_vec(&drei).expect("bytes");
        let mut stand = stand_wie_vorfuehrung();
        stand
            .werte
            .firma
            .insert(HERABSTUFEN.to_owned(), json!(true));
        stand.werte.nutzer.insert(
            PS.to_owned(),
            serde_json::from_value(json!({ HERABSTUFEN: true })).expect("map"),
        );
        // the person of the file picks the value of the person; without one the field stays off
        for (wer, an) in [(Some(PS), true), (None, false)] {
            let mut a = Attrappe::mit(&roh);
            assert_eq!(anwenden_kern(&mut a, PFAD, &stand, wer), Ok(true));
            let neu: Value = serde_json::from_slice(&a.ersetzt[0].2).expect("JSON");
            assert_eq!(neu["herabstufen"], json!({"an": an}), "{wer:?}");
        }
    }
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use std::fs;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    use std::path::{Path, PathBuf};

    use regelebenen::Stand;
    use serde_json::{Value, json};

    use super::fall::{
        VORFUEHRUNG, gepolstert, grenzen, kanonisch, mit_effort, stand_wie_vorfuehrung,
    };
    use super::unix::{anwenden_mit, umbenennen};
    use super::{DATEI_SCHREIBEN, DATEI_UNSICHER, GRUND, ablehnung, eigene_person, eigenes_konto};
    use crate::ebenen::Ebenen;
    use regelebenen::einstellungsdatei::HERABSTUFEN;
    use regelebenen::vorgabe::{self, Vorgabefehler};

    /// A throw-away folder 0700 of the test, removed on drop.
    struct Ordner(PathBuf);

    impl Ordner {
        fn neu(name: &str) -> Self {
            let p = std::env::temp_dir().join(format!("ak-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&p);
            fs::create_dir_all(&p).expect("folder");
            fs::set_permissions(&p, fs::Permissions::from_mode(0o700)).expect("mode");
            Self(p)
        }

        /// The settings file `einst.json` with `inhalt` and `modus`.
        fn datei(&self, inhalt: &[u8], modus: u32) -> PathBuf {
            let d = self.0.join("einst.json");
            fs::write(&d, inhalt).expect("file");
            fs::set_permissions(&d, fs::Permissions::from_mode(modus)).expect("mode");
            d
        }

        /// The names in the folder, sorted.
        fn namen(&self) -> Vec<String> {
            let mut n: Vec<String> = fs::read_dir(&self.0)
                .expect("list")
                .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
                .collect();
            n.sort();
            n
        }
    }

    impl Drop for Ordner {
        fn drop(&mut self) {
            // a test that fails between taking and giving back the rights of a folder leaves it closed
            freigeben(&self.0);
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Gives the folder `p` and every folder below it (no link) the mode 0700 again, so that it can be removed.
    fn freigeben(p: &Path) {
        let _ = fs::set_permissions(p, fs::Permissions::from_mode(0o700));
        for e in fs::read_dir(p).into_iter().flatten().flatten() {
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                freigeben(&e.path());
            }
        }
    }

    fn euid() -> u32 {
        rustix::process::geteuid().as_raw()
    }

    fn text(p: &Path) -> &str {
        p.to_str().expect("utf8")
    }

    #[test]
    fn the_same_bytes_write_nothing() {
        let o = Ordner::neu("gleich");
        // a valid file the loader keeps byte for byte, no invalid file (point 2b, also no write)
        let k = kanonisch();
        assert_eq!(
            regelebenen::einstellungsdatei::schreiben(&k, &stand_wie_vorfuehrung(), None)
                .expect("valid"),
            k
        );
        let d = o.datei(&k, 0o600);
        let vorher = fs::metadata(&d).expect("meta");
        assert_eq!(
            anwenden_mit(
                text(&d),
                &stand_wie_vorfuehrung(),
                None,
                euid(),
                &umbenennen
            ),
            Ok(false)
        );
        let nachher = fs::metadata(&d).expect("meta");
        assert_eq!(vorher.ino(), nachher.ino());
        assert_eq!(vorher.mtime(), nachher.mtime());
        assert_eq!(vorher.mtime_nsec(), nachher.mtime_nsec());
        assert_eq!(fs::read(&d).expect("read"), kanonisch());
        assert_eq!(o.namen(), ["einst.json"]);
    }

    #[test]
    fn without_values_of_the_company_the_file_is_narrowed_and_written() {
        let o = Ordner::neu("eng");
        let d = o.datei(&mit_effort(), 0o600);
        let vorher = fs::metadata(&d).expect("meta").ino();
        assert_eq!(
            anwenden_mit(text(&d), &Stand::default(), None, euid(), &umbenennen),
            Ok(true)
        );
        let neu: Value = serde_json::from_slice(&fs::read(&d).expect("read")).expect("JSON");
        assert!(neu.get("effort").is_none());
        assert_eq!(
            neu["harness"]["copilot"]["werkzeuge_ohne_rueckfrage"],
            json!([])
        );
        // the host of the plan individual goes without the option (regelebenen 15.14)
        assert!(
            !neu.to_string()
                .contains("telemetry.individual.githubcopilot.com")
        );
        let meta = fs::metadata(&d).expect("meta");
        assert_ne!(
            meta.ino(),
            vorher,
            "a new file took the place of the old one"
        );
        assert_eq!(meta.permissions().mode() & 0o7777, 0o600);
        assert_eq!(meta.uid(), euid());
        assert_eq!(o.namen(), ["einst.json"]);
        // a second start finds the same bytes and writes nothing
        assert_eq!(
            anwenden_mit(text(&d), &Stand::default(), None, euid(), &umbenennen),
            Ok(false)
        );
    }

    #[test]
    fn with_the_values_of_the_company_an_effort_stays_selectable() {
        let o = Ordner::neu("effort");
        let d = o.datei(VORFUEHRUNG.as_bytes(), 0o600);
        anwenden_mit(
            text(&d),
            &stand_wie_vorfuehrung(),
            None,
            euid(),
            &umbenennen,
        )
        .expect("applied");
        let roh = fs::read(&d).expect("read");
        let neu: Value = serde_json::from_slice(&roh).expect("JSON");
        assert_eq!(neu["effort"]["grenzen"], grenzen());
        assert_ne!(
            einstellungen::lesen(&roh)
                .expect("contract 2")
                .effort_grenzen(),
            []
        );
    }

    #[test]
    fn a_link_as_the_file_is_unsafe_and_the_target_stays() {
        let o = Ordner::neu("verweis");
        let ziel = o.0.join("ziel.json");
        fs::write(&ziel, VORFUEHRUNG).expect("target");
        fs::set_permissions(&ziel, fs::Permissions::from_mode(0o600)).expect("mode");
        let d = o.0.join("einst.json");
        std::os::unix::fs::symlink(&ziel, &d).expect("link");
        assert_eq!(
            anwenden_mit(text(&d), &Stand::default(), None, euid(), &umbenennen),
            Err(DATEI_UNSICHER)
        );
        assert_eq!(fs::read_to_string(&ziel).expect("read"), VORFUEHRUNG);
        assert!(
            fs::symlink_metadata(&d)
                .expect("meta")
                .file_type()
                .is_symlink()
        );
        assert_eq!(o.namen(), ["einst.json", "ziel.json"]);
    }

    #[test]
    fn a_link_as_the_folder_is_unsafe() {
        let o = Ordner::neu("ordnerverweis");
        let echt = o.0.join("echt");
        fs::create_dir(&echt).expect("folder");
        fs::set_permissions(&echt, fs::Permissions::from_mode(0o700)).expect("mode");
        fs::write(echt.join("einst.json"), VORFUEHRUNG).expect("file");
        fs::set_permissions(echt.join("einst.json"), fs::Permissions::from_mode(0o600))
            .expect("mode");
        let verweis = o.0.join("verweis");
        std::os::unix::fs::symlink(&echt, &verweis).expect("link");
        assert_eq!(
            anwenden_mit(
                text(&verweis.join("einst.json")),
                &Stand::default(),
                None,
                euid(),
                &umbenennen
            ),
            Err(DATEI_UNSICHER)
        );
        assert_eq!(
            fs::read_to_string(echt.join("einst.json")).expect("read"),
            VORFUEHRUNG
        );
    }

    #[test]
    fn another_owner_or_a_wider_mode_is_unsafe() {
        let o = Ordner::neu("rechte");
        let d = o.datei(VORFUEHRUNG.as_bytes(), 0o600);
        assert_eq!(
            anwenden_mit(
                text(&d),
                &Stand::default(),
                None,
                euid().wrapping_add(1),
                &umbenennen
            ),
            Err(DATEI_UNSICHER)
        );
        for modus in [0o644, 0o640, 0o604, 0o700, 0o400] {
            fs::set_permissions(&d, fs::Permissions::from_mode(modus)).expect("mode");
            assert_eq!(
                anwenden_mit(text(&d), &Stand::default(), None, euid(), &umbenennen),
                Err(DATEI_UNSICHER),
                "{modus:o}"
            );
        }
        fs::set_permissions(&d, fs::Permissions::from_mode(0o600)).expect("mode");
        assert_eq!(fs::read_to_string(&d).expect("read"), VORFUEHRUNG);
    }

    #[test]
    fn a_folder_writable_for_others_is_unsafe() {
        let o = Ordner::neu("offen");
        let d = o.datei(VORFUEHRUNG.as_bytes(), 0o600);
        for modus in [0o770, 0o702, 0o777] {
            fs::set_permissions(&o.0, fs::Permissions::from_mode(modus)).expect("mode");
            assert_eq!(
                anwenden_mit(text(&d), &Stand::default(), None, euid(), &umbenennen),
                Err(DATEI_UNSICHER),
                "{modus:o}"
            );
        }
        fs::set_permissions(&o.0, fs::Permissions::from_mode(0o700)).expect("mode");
        assert_eq!(fs::read_to_string(&d).expect("read"), VORFUEHRUNG);
    }

    #[test]
    fn a_missing_file_is_no_error_and_writes_nothing() {
        let o = Ordner::neu("fehlt");
        let d = o.0.join("einst.json");
        assert_eq!(
            anwenden_mit(text(&d), &Stand::default(), None, euid(), &umbenennen),
            Ok(false)
        );
        let ohne_ordner = o.0.join("nicht-da").join("einst.json");
        assert_eq!(
            anwenden_mit(
                text(&ohne_ordner),
                &Stand::default(),
                None,
                euid(),
                &umbenennen
            ),
            Ok(false)
        );
        assert!(o.namen().is_empty(), "nothing made");
    }

    #[test]
    fn another_refusal_than_enoent_is_unsafe() {
        // point 4: only ENOENT counts as missing. The test runs without root (the gate and its runs); as root EACCES would not
        // arise and the asserts fail instead of passing quietly.
        let o = Ordner::neu("eacces");
        let zu = o.0.join("zu");
        fs::create_dir(&zu).expect("folder");
        fs::write(zu.join("einst.json"), mit_effort()).expect("file");
        fs::set_permissions(zu.join("einst.json"), fs::Permissions::from_mode(0o600))
            .expect("mode");
        // no read right on the folder: opening the folder is EACCES
        fs::set_permissions(&zu, fs::Permissions::from_mode(0o300)).expect("mode");
        let d = zu.join("einst.json");
        assert_eq!(
            anwenden_mit(text(&d), &Stand::default(), None, euid(), &umbenennen),
            Err(DATEI_UNSICHER)
        );
        // no search right on the folder: opening the file in it is EACCES, also for a file that is not there
        fs::set_permissions(&zu, fs::Permissions::from_mode(0o600)).expect("mode");
        for name in ["einst.json", "nicht-da.json"] {
            assert_eq!(
                anwenden_mit(
                    text(&zu.join(name)),
                    &Stand::default(),
                    None,
                    euid(),
                    &umbenennen
                ),
                Err(DATEI_UNSICHER),
                "{name}"
            );
        }
        fs::set_permissions(&zu, fs::Permissions::from_mode(0o700)).expect("mode");
        assert_eq!(fs::read(&d).expect("read"), mit_effort());
    }

    #[test]
    fn no_regular_file_in_its_place_is_unsafe() {
        let o = Ordner::neu("keine-datei");
        let d = o.0.join("einst.json");
        fs::create_dir(&d).expect("folder in its place");
        fs::set_permissions(&d, fs::Permissions::from_mode(0o700)).expect("mode");
        assert_eq!(
            anwenden_mit(text(&d), &Stand::default(), None, euid(), &umbenennen),
            Err(DATEI_UNSICHER)
        );
        fs::remove_dir(&d).expect("remove");
        // `mkfifo` exists under Linux and macOS (`rustix::fs::mknodat` does not exist under macOS)
        let status = std::process::Command::new("mkfifo")
            .arg(&d)
            .status()
            .expect("mkfifo runs");
        assert!(status.success(), "FIFO");
        assert_eq!(
            anwenden_mit(text(&d), &Stand::default(), None, euid(), &umbenennen),
            Err(DATEI_UNSICHER)
        );
        // a file of the path in the place of a folder (ENOTDIR) is no missing file
        let datei = o.0.join("datei");
        fs::write(&datei, b"x").expect("file");
        assert_eq!(
            anwenden_mit(
                text(&datei.join("einst.json")),
                &Stand::default(),
                None,
                euid(),
                &umbenennen
            ),
            Err(DATEI_UNSICHER)
        );
    }

    #[test]
    fn a_failed_rename_keeps_the_old_file_and_leaves_no_side_file() {
        let o = Ordner::neu("umbenennen");
        let d = o.datei(VORFUEHRUNG.as_bytes(), 0o600);
        let vorher = fs::metadata(&d).expect("meta").ino();
        let scheitert =
            |_: std::os::fd::BorrowedFd<'_>, _: &std::ffi::OsStr, _: &std::ffi::OsStr| {
                Err(std::io::Error::from_raw_os_error(28))
            };
        assert_eq!(
            anwenden_mit(text(&d), &Stand::default(), None, euid(), &scheitert),
            Err(DATEI_SCHREIBEN)
        );
        assert_eq!(fs::read_to_string(&d).expect("read"), VORFUEHRUNG);
        assert_eq!(fs::metadata(&d).expect("meta").ino(), vorher);
        assert_eq!(o.namen(), ["einst.json"]);
    }

    #[test]
    fn a_file_of_version_1_stays_without_an_error() {
        let o = Ordner::neu("fassung1");
        let fall: Value = serde_json::from_str(include_str!(
            "../../../spec/einstellungen/faelle/gueltig-fassung-1.json"
        ))
        .expect("case");
        let fassung_1 = fall["text"].as_str().expect("text");
        let d = o.datei(fassung_1.as_bytes(), 0o600);
        let vorher = fs::metadata(&d).expect("meta");
        assert_eq!(
            anwenden_mit(text(&d), &Stand::default(), None, euid(), &umbenennen),
            Ok(false)
        );
        let nachher = fs::metadata(&d).expect("meta");
        assert_eq!(
            (vorher.ino(), vorher.mtime_nsec()),
            (nachher.ino(), nachher.mtime_nsec())
        );
        assert_eq!(fs::read_to_string(&d).expect("read"), fassung_1);
        assert_eq!(o.namen(), ["einst.json"]);
    }

    #[test]
    fn an_error_of_the_loader_keeps_the_file_and_passes_its_code() {
        let o = Ordner::neu("lader");
        let d = o.datei(&mit_effort(), 0o600);
        // a limit of a class the file does not name: a value of the level `firma` outside its line of the catalogue
        let mut stand = stand_wie_vorfuehrung();
        stand.werte.firma.insert(
            "effort.grenzen".to_owned(),
            json!([{"harness": "claude", "klasse": "gibt-es-nicht", "erlaubt": ["low"]}]),
        );
        assert_eq!(
            anwenden_mit(text(&d), &stand, None, euid(), &umbenennen),
            Err("ebenen.firmenwert_ungueltig")
        );
        assert_eq!(fs::read(&d).expect("read"), mit_effort());
        assert_eq!(o.namen(), ["einst.json"]);
    }

    #[test]
    fn an_invalid_file_stays_without_an_error() {
        // point 2b: the reader of contract 2 refuses these files; every start with them is `einst_unlesbar` (DI12)
        for (name, roh) in [
            ("form", br#"{"fassung": 1, "routen": 5}"#.to_vec()),
            ("null", b"null".to_vec()),
            ("gross", gepolstert(65_537, false)),
        ] {
            let o = Ordner::neu(&format!("ungueltig-{name}"));
            let d = o.datei(&roh, 0o600);
            let vorher = fs::metadata(&d).expect("meta");
            assert_eq!(
                anwenden_mit(
                    text(&d),
                    &stand_wie_vorfuehrung(),
                    None,
                    euid(),
                    &umbenennen
                ),
                Ok(false),
                "{name}"
            );
            let nachher = fs::metadata(&d).expect("meta");
            assert_eq!(fs::read(&d).expect("read"), roh, "{name}");
            assert_eq!(vorher.ino(), nachher.ino(), "{name}");
            assert_eq!(o.namen(), ["einst.json"], "{name}");
        }
    }

    #[test]
    fn a_file_of_version_3_is_written_with_herabstufen_off() {
        // The reader of contract 2 takes version 3, and the loader writes into it (contract `regelebenen` 15.14, OPEN 17). Without a
        // person of the file `herabstufen` is off (fail closed); the person of the service's own account is the case of the tests
        // below. alt: "The service knows no person at its start, so `herabstufen` is off (fail closed)." alt: the case "drei" of
        // `an_invalid_file_stays_without_an_error` with `Ok(false)` and the same bytes and inode.
        let mut drei: Value = serde_json::from_str(VORFUEHRUNG).expect("JSON");
        drei["fassung"] = json!(3);
        // even with the option on at the company
        let mut s = stand_wie_vorfuehrung();
        s.werte
            .firma
            .insert("optionen.herabstufen".to_owned(), json!(true));
        let o = Ordner::neu("fassung-drei");
        let d = o.datei(&serde_json::to_vec(&drei).expect("bytes"), 0o600);
        assert_eq!(
            anwenden_mit(text(&d), &s, None, euid(), &umbenennen),
            Ok(true)
        );
        let neu: Value = serde_json::from_slice(&fs::read(&d).expect("read")).expect("JSON");
        assert_eq!(neu["fassung"], json!(3));
        assert_eq!(neu["herabstufen"], json!({"an": false}));
        assert_eq!(o.namen(), ["einst.json"]);
        assert_eq!(
            fs::metadata(&d).expect("meta").permissions().mode() & 0o777,
            0o600
        );
    }

    /// The account of the person in the test table and its pseudonym (the way of the service, `kennung_von` and the decision
    /// point, stands in as a table, as in the tests of `ebenen.rs`).
    const KONTO: &str = "konto-person";
    const PS: &str = "ps_0000000000000000000000000000a001";

    /// The test table: only [`KONTO`] has a pseudonym.
    fn zuordnung(konto: &str) -> Option<String> {
        (konto == KONTO).then(|| PS.to_owned())
    }

    /// The levels of a start with a loaded Firmenvorgabe whose field `werte` sets `herabstufen` to `firma` (no value for `None`),
    /// and the value `person` of the person [`PS`] (no value for `None`).
    fn ebenen_mit(firma: Option<bool>, person: Option<bool>) -> Ebenen {
        let werte = firma.map_or_else(|| json!({}), |f| json!({ HERABSTUFEN: f }));
        let inhalt = json!({"admins": [], "leseklassen": [], "werte": werte});
        let fv = vorgabe::laden(&serde_json::to_vec(&inhalt).expect("bytes")).expect("loaded");
        let klassen = stand_wie_vorfuehrung().klassen;
        let mut eb = Ebenen::laden(Some(Ok(fv)), klassen, Vec::new(), true, zuordnung);
        assert_eq!(eb.startcode(), None, "the Firmenvorgabe is loaded");
        if let Some(p) = person {
            eb.stand.werte.nutzer.insert(
                PS.to_owned(),
                serde_json::from_value(json!({ HERABSTUFEN: p })).expect("map"),
            );
        }
        eb
    }

    /// The demonstration file as version 3.
    fn fassung_3() -> Vec<u8> {
        let mut drei: Value = serde_json::from_str(VORFUEHRUNG).expect("JSON");
        drei["fassung"] = json!(3);
        serde_json::to_vec(&drei).expect("bytes")
    }

    /// The way of the start for `konto`: the person of the account, the loader on `roh`, the new file.
    fn arbeitskopie(name: &str, eb: &Ebenen, konto: Option<&str>, roh: &[u8]) -> Value {
        let wer = eigene_person(eb, konto, zuordnung);
        let o = Ordner::neu(name);
        let d = o.datei(roh, 0o600);
        anwenden_mit(text(&d), &eb.stand, wer.as_deref(), euid(), &umbenennen).expect("applied");
        assert_eq!(o.namen(), ["einst.json"]);
        serde_json::from_slice(&fs::read(&d).expect("read")).expect("JSON")
    }

    #[test]
    fn the_own_account_with_a_mapping_and_the_company_on_turns_herabstufen_on() {
        let eb = ebenen_mit(Some(true), None);
        assert_eq!(
            eigene_person(&eb, Some(KONTO), zuordnung),
            Some(PS.to_owned())
        );
        let neu = arbeitskopie("person-an", &eb, Some(KONTO), &fassung_3());
        assert_eq!(neu["fassung"], json!(3));
        assert_eq!(neu["herabstufen"], json!({"an": true}));
    }

    #[test]
    fn an_account_of_the_company_file_takes_its_pseudonym_from_the_mapping_of_the_start() {
        // the own account as an admin of the Firmenvorgabe: the start mapped it, no second question to the decision point
        let inhalt = json!({"admins": [KONTO], "leseklassen": [], "werte": { HERABSTUFEN: true }});
        let fv = vorgabe::laden(&serde_json::to_vec(&inhalt).expect("bytes")).expect("loaded");
        let eb = Ebenen::laden(
            Some(Ok(fv)),
            stand_wie_vorfuehrung().klassen,
            Vec::new(),
            true,
            zuordnung,
        );
        assert_eq!(eb.zuordnung, [(KONTO.to_owned(), PS.to_owned())]);
        let mut gefragt = 0;
        let wer = eigene_person(&eb, Some(KONTO), |k| {
            gefragt += 1;
            zuordnung(k)
        });
        assert_eq!((wer.as_deref(), gefragt), (Some(PS), 0));
        // another account goes the way and is asked once
        let wer = eigene_person(&eb, Some("konto-fremd"), |k| {
            gefragt += 1;
            zuordnung(k)
        });
        assert_eq!((wer, gefragt), (None, 1));
        let neu = arbeitskopie("zuordnung-start", &eb, Some(KONTO), &fassung_3());
        assert_eq!(neu["herabstufen"], json!({"an": true}));
    }

    #[test]
    fn the_person_off_keeps_herabstufen_off() {
        let eb = ebenen_mit(Some(true), Some(false));
        let neu = arbeitskopie("person-aus", &eb, Some(KONTO), &fassung_3());
        assert_eq!(neu["herabstufen"], json!({"an": false}));
    }

    #[test]
    fn an_account_without_a_mapping_keeps_herabstufen_off() {
        let eb = ebenen_mit(Some(true), None);
        for konto in [Some("konto-fremd"), None] {
            assert_eq!(eigene_person(&eb, konto, zuordnung), None, "{konto:?}");
            let neu = arbeitskopie("ohne-zuordnung", &eb, konto, &fassung_3());
            assert_eq!(neu["herabstufen"], json!({"an": false}), "{konto:?}");
        }
    }

    #[test]
    fn the_company_off_keeps_herabstufen_off_whatever_the_person_wants() {
        for firma in [Some(false), None] {
            let eb = ebenen_mit(firma, Some(true));
            let neu = arbeitskopie("firma-aus", &eb, Some(KONTO), &fassung_3());
            assert_eq!(neu["herabstufen"], json!({"an": false}), "{firma:?}");
        }
    }

    #[test]
    fn without_a_loaded_company_file_there_is_no_person_and_no_error() {
        // without `lauf.firmenvorgabe` and with a Firmenvorgabe that failed its check: no gate, the way to a pseudonym is never asked
        let ohne = Ebenen::default();
        let gescheitert = Ebenen::laden(
            Some(Err(Vorgabefehler::DateiUnsicher)),
            stand_wie_vorfuehrung().klassen,
            Vec::new(),
            true,
            zuordnung,
        );
        assert_eq!(
            gescheitert.startcode(),
            Some("firmenvorgabe.datei_unsicher")
        );
        for (name, eb) in [("ohne", &ohne), ("gescheitert", &gescheitert)] {
            let mut gefragt = 0;
            let wer = eigene_person(eb, Some(KONTO), |k| {
                gefragt += 1;
                zuordnung(k)
            });
            assert_eq!((wer, gefragt), (None, 0), "{name}");
            let neu = arbeitskopie(&format!("ohne-tor-{name}"), eb, Some(KONTO), &fassung_3());
            assert_eq!(neu["herabstufen"], json!({"an": false}), "{name}");
        }
    }

    #[test]
    fn a_file_of_version_2_stays_without_herabstufen_also_with_a_person() {
        let eb = ebenen_mit(Some(true), Some(true));
        assert_eq!(
            eigene_person(&eb, Some(KONTO), zuordnung),
            Some(PS.to_owned())
        );
        let neu = arbeitskopie("fassung-zwei", &eb, Some(KONTO), VORFUEHRUNG.as_bytes());
        assert_eq!(neu["fassung"], json!(2));
        assert!(neu.get("herabstufen").is_none());
    }

    #[test]
    fn the_own_account_is_that_of_the_effective_user() {
        let name = nix::unistd::User::from_uid(nix::unistd::Uid::from_raw(euid()))
            .expect("lookup")
            .expect("own account")
            .name;
        assert_eq!(eigenes_konto(), Some(name.clone()));
        assert_eq!(
            crate::firmenvorgabe::kennung_von(&name),
            Some(format!("uid-{}", euid()))
        );
    }

    #[test]
    fn the_working_copy_writes_nothing_to_stderr_or_stdout() {
        // The pseudonym goes only to the loader: the code of the working copy has no write to stderr or stdout, and the state holds
        // only a fixed code (`Option<&'static str>`). A check of the source; the test cannot catch stderr of its own process.
        let quelle = include_str!("arbeitskopie.rs");
        let (code, _) = quelle
            .split_once(concat!("#[cfg(", "test)]"))
            .expect("the module has tests");
        for verboten in [
            concat!("io::", "stderr"),
            concat!("io::", "stdout"),
            concat!("eprint", "ln!"),
            concat!("eprint", "!("),
            concat!("print", "ln!"),
            concat!("dbg", "!("),
        ] {
            assert!(!code.contains(verboten), "{verboten}");
        }
        let ablehnung = ablehnung(DATEI_SCHREIBEN);
        assert!(!format!("{ablehnung:?}").contains(PS));
    }

    #[test]
    fn a_file_at_the_bound_is_read_whole() {
        // 65 536 bytes are within the bound of contract 2: the loader gets every byte, up to the closing brace
        let o = Ordner::neu("grenze");
        let roh = gepolstert(65_536, true);
        let d = o.datei(&roh, 0o600);
        assert_eq!(
            anwenden_mit(
                text(&d),
                &stand_wie_vorfuehrung(),
                None,
                euid(),
                &umbenennen
            ),
            Ok(true)
        );
        assert_eq!(fs::read(&d).expect("read"), kanonisch());
        assert_eq!(o.namen(), ["einst.json"]);
    }

    #[test]
    fn the_refusal_names_the_fixed_word_and_the_code() {
        for (code, text) in [
            (DATEI_UNSICHER, "Einstellungsdatei unsicher"),
            (DATEI_SCHREIBEN, "Einstellungsdatei nicht schreibbar"),
            (
                super::VORGABE_UNLESBAR,
                "Vorgabe der Einstellungen nicht lesbar",
            ),
            (
                super::DATENORDNER_UNSICHER,
                "Datenordner der Person nicht anlegbar",
            ),
            (
                "ebenen.datei_nicht_tragbar",
                "Einstellungsdatei nicht übernommen",
            ),
        ] {
            let a = ablehnung(code);
            assert_eq!(
                (a.grund.as_str(), a.code.as_str(), a.text.as_str()),
                (GRUND, code, text)
            );
        }
    }
}
