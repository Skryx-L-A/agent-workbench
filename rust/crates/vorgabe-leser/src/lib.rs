//! The reader of the file of the company default, shared by the service (contract `dienst`, DI-E2 point 1) and "Lauf starten"
//! (contract 2, "Vergleich in Schritt 4b", point "Bezug"): one source for the owner, the check H3 at the descriptors and the bound.
//! The rules of H3 and H4 stay in the pure crate `regelebenen` ([`regelebenen::vorgabe::h3_leser`], [`regelebenen::vorgabe::laden`]),
//! called here unchanged (the file may belong to root or the helper user, OPEN 27); this crate makes the calls of the file system for them, so that `regelebenen` opens no file.
//!
//! SECURITY: the folder is opened with `O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC`, the file relative to it with
//! `O_RDONLY | O_NOFOLLOW | O_NONBLOCK | O_CLOEXEC`; kind, owner and mode come from `fstat` of both descriptors, the parents up to `/`
//! from `lstat`. No path text reaches a call except the folder and the name of the file.
//!
//! Under Windows (regelebenen 15.12.4, Paket Teil B, row `admin\`) the file is `%ProgramData%\agent-workbench\admin\firmenvorgabe.json`,
//! with `%ProgramData%` from the system (`winsys::programmdaten`), never from the environment. The level is checked with
//! `winsys::eltern_oeffnen`, the folder `admin\` and the file are opened with `winsys::verwaltet_oeffnen` for the group of the users
//! ([`LESER_WINDOWS`]), whom the list of `admin\` gives reading. A file with an inherited list, another owner than the
//! administrators or `SYSTEM`, or an entry of another account is `firmenvorgabe.datei_unsicher` (fail closed). There is no test
//! mode under Windows: [`Eigner::pruefmodus`] is `firmenvorgabe.datei_unsicher` there, and it is not built as long as no Windows
//! test needs it (decision of the orchestrator, 04.12.2026).
//!
//! A missing file (decision of the orchestrator, 04.12.2026): [`pruefen_oder_fehlt`] gives "fehlt" (`Ok(None)`) only when exactly
//! the open of the file itself fails because the last component is missing (`ENOENT` under Unix, `ERROR_FILE_NOT_FOUND` under
//! Windows), and folder and parents have passed their checks before. Every other error stays `firmenvorgabe.datei_unsicher`.
//! [`pruefen`] keeps a missing file as `firmenvorgabe.datei_unsicher` for the service (contract `dienst`, DI-E2 point 1).

use regelebenen::vorgabe::{self, Firmenvorgabe, Vorgabefehler};

/// The system user of the writing helper, the owner of folder and file (`regelebenen` 15.12.4). Under Windows there is no lookup yet.
pub const HELFERNUTZER: &str = "werkbank-vorgabe";

/// The level below `%ProgramData%` under Windows (Paket, Teil B).
pub const EBENE_WINDOWS: &str = "agent-workbench";

/// The folder of the company default in the level under Windows (Paket, Teil B, row `admin\`).
pub const ORDNER_WINDOWS: &str = "admin";

/// The name of the file of the company default, the same on every system (contract 2, point "Bezug").
pub const NAME: &str = "firmenvorgabe.json";

/// The reader of folder and file under Windows: the group of the users (`BU`), the only account besides the administrators and
/// `SYSTEM` in the list of `admin\` (`(A;OICI;0x1200a9;;;BU)`, Paket Teil B), the same for the service and "Lauf starten".
pub const LESER_WINDOWS: &str = "S-1-5-32-545";

/// Who must own the folder, and the file besides root, and whether the parents count. Under Windows the owner comes from the rule of
/// `winsys::verwaltet_oeffnen` (the administrators or `SYSTEM`); `uid` does not count there, `eltern` tells the delivered build
/// from the test mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Eigner {
    /// The uid that must own the folder, and the file besides root; `None` when the system has no helper user (then nothing is safe).
    pub uid: Option<u32>,
    /// Whether every parent up to `/` must be a folder of root without `& 022`.
    pub eltern: bool,
}

impl Eigner {
    /// The owner of the delivered build: the helper user from the user database, and the parents up to `/`. Under Windows there is
    /// no helper user yet (`regelebenen` OPEN 26): nothing is safe. One function for both, so that the gate under Linux compiles
    /// and tests every body that cargo-mutants changes.
    #[must_use]
    pub fn helfer() -> Self {
        #[cfg(unix)]
        let uid = nix::unistd::User::from_name(HELFERNUTZER)
            .ok()
            .flatten()
            .map(|u| u.uid.as_raw());
        #[cfg(not(unix))]
        let uid = None;
        Self { uid, eltern: true }
    }

    /// Test mode (DI9, Nachtrag 27.11.2026 in DI-E2): a case cannot make a file of another account, and its folder lies below a
    /// temporary folder that is writable for others. Folder and file must then belong to the effective user of the caller; the
    /// parents do not count. Kind, mode, size and form count as always.
    #[must_use]
    pub fn pruefmodus(euid: u32) -> Self {
        Self {
            uid: Some(euid),
            eltern: false,
        }
    }
}

/// The whole check of `pfad` with `eigner`. `Ok` is the loaded company default (with the sha256 of its bytes), `Err` the code:
/// `firmenvorgabe.datei_unsicher` for H3 (also a missing file and every failed call), `firmenvorgabe.ladefehler` for H4.
///
/// # Errors
/// [`Vorgabefehler::DateiUnsicher`] if H3 refuses file, folder or a parent, or a call fails, or the file is missing;
/// [`Vorgabefehler::Ladefehler`] if the bytes fail H4 (form, size) or cannot be read.
pub fn pruefen(pfad: &str, eigner: Eigner) -> Result<Firmenvorgabe, Vorgabefehler> {
    pruefen_oder_fehlt(pfad, eigner)?.ok_or(Vorgabefehler::DateiUnsicher)
}

/// As [`pruefen`], with its own result for a missing file: `Ok(None)` ("fehlt") only when folder and parents pass their checks
/// (H3 under Unix, the level and the folder `admin\` under Windows) and then exactly the open of the file fails because it is
/// missing (`ENOENT`, `ERROR_FILE_NOT_FOUND`). A missing folder or parent, a link, `ELOOP`, `ENOTDIR`, `EACCES`,
/// `ERROR_PATH_NOT_FOUND`, and every failure after the file was opened stay `firmenvorgabe.datei_unsicher` (decision of the
/// orchestrator, 04.12.2026). "Lauf starten" maps "fehlt" to its own result; the service keeps [`pruefen`].
///
/// # Errors
/// As [`pruefen`], except for the missing file.
pub fn pruefen_oder_fehlt(
    pfad: &str,
    eigner: Eigner,
) -> Result<Option<Firmenvorgabe>, Vorgabefehler> {
    match lesen(pfad, eigner)? {
        Some(bytes) => vorgabe::laden(&bytes).map(Some),
        None => Ok(None),
    }
}

/// The bytes of the file of the identity service (`regelebenen` 15.23.2), `identitaet.json` in the folder of the company default
/// `vorgabe_pfad`, with the check of the company default (H3 of the reader: owner root or the helper user, the folder and the parents
/// as for the company default) and the bound [`regelebenen::identitaet::GRENZE_DATEI`] plus one byte. `None` when the file is missing,
/// fails the check or cannot be read: `identitaet.fehlt`, no rights from the file (fail closed). Under Windows the file is not read
/// yet (`regelebenen` 15.23.7, open): always `None`.
#[must_use]
pub fn identitaet_lesen(vorgabe_pfad: &str, eigner: Eigner) -> Option<Vec<u8>> {
    #[cfg(unix)]
    {
        let pfad = std::path::Path::new(vorgabe_pfad).with_file_name(regelebenen::identitaet::NAME);
        unix::lesen_bis(
            pfad.to_str()?,
            eigner,
            regelebenen::identitaet::GRENZE_DATEI,
        )
        .ok()
        .flatten()
    }
    #[cfg(not(unix))]
    {
        let _ = (vorgabe_pfad, eigner);
        None
    }
}

/// `ERROR_FILE_NOT_FOUND` of Win32 (`winerror.h`): "The system cannot find the file specified."
#[cfg_attr(not(windows), allow(dead_code))]
const ERROR_FILE_NOT_FOUND: i32 = 2;

/// The error code of the open of the file under Windows, after level and folder passed: `ERROR_FILE_NOT_FOUND` is "fehlt"
/// (`Ok(())`); `ERROR_PATH_NOT_FOUND`, every other code and no code are `firmenvorgabe.datei_unsicher`. Pure, so that it is
/// tested on every system.
///
/// # Errors
/// [`Vorgabefehler::DateiUnsicher`] for every code but `ERROR_FILE_NOT_FOUND`.
#[cfg_attr(not(windows), allow(dead_code))]
fn fehlt_windows(code: Option<i32>) -> Result<(), Vorgabefehler> {
    if code == Some(ERROR_FILE_NOT_FOUND) {
        Ok(())
    } else {
        Err(Vorgabefehler::DateiUnsicher)
    }
}

/// The bytes of the file after H3 (Unix) or after the checks of the list (Windows), `None` for "fehlt"; on another system
/// nothing (fail closed). One function for every system, see [`Eigner::helfer`].
fn lesen(pfad: &str, eigner: Eigner) -> Result<Option<Vec<u8>>, Vorgabefehler> {
    #[cfg(unix)]
    {
        unix::lesen(pfad, eigner)
    }
    #[cfg(windows)]
    {
        sys::windows::lesen(pfad, eigner)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (pfad, eigner);
        Err(Vorgabefehler::DateiUnsicher)
    }
}

/// The bytes of an open file, at most one byte more than `grenze`, so that the loader refuses a larger file whole and never a part
/// of it; the company default reads with [`vorgabe::GRENZE_DATEI`]. A failed read is
/// `firmenvorgabe.ladefehler`.
#[cfg_attr(not(any(unix, windows)), allow(dead_code))]
fn begrenzt_lesen_bis(datei: std::fs::File, grenze: usize) -> Result<Vec<u8>, Vorgabefehler> {
    use std::io::Read;
    let mut roh = Vec::new();
    datei
        .take(u64::try_from(grenze).unwrap_or(u64::MAX) + 1)
        .read_to_end(&mut roh)
        .map_err(|_| Vorgabefehler::Ladefehler)?;
    Ok(roh)
}

/// Under Windows: the level, the folder `admin\` and the file below `programmdaten` (`%ProgramData%` from the system), in this
/// order. `pfad` must name that file (compared as Windows compares paths, without regard to case); another path is
/// `firmenvorgabe.datei_unsicher`, so that no start file chooses another place. The test mode is `firmenvorgabe.datei_unsicher`
/// too: there is none under Windows, and it is not built as long as no Windows test needs it (decision of the orchestrator,
/// 04.12.2026).
#[cfg_attr(not(windows), allow(dead_code))]
fn orte_windows(
    pfad: &str,
    eigner: Eigner,
    programmdaten: &str,
) -> Result<[String; 3], Vorgabefehler> {
    if !eigner.eltern {
        return Err(Vorgabefehler::DateiUnsicher);
    }
    let ebene = format!("{programmdaten}\\{EBENE_WINDOWS}");
    let ordner = format!("{ebene}\\{ORDNER_WINDOWS}");
    let datei = format!("{ordner}\\{NAME}");
    if !winpfad::pfad_gleich(pfad, &datei) {
        return Err(Vorgabefehler::DateiUnsicher);
    }
    Ok([ebene, ordner, datei])
}

/// The calls of the system under Windows; the pure parts stand above and are tested on every system.
#[cfg(windows)]
mod sys {
    pub(crate) mod windows;
}

/// Every parent of `ordner` up to `/`, nearest first, each from `lstat` (`None` for a failed call).
#[cfg(unix)]
#[must_use]
pub fn eltern(ordner: &std::path::Path) -> Vec<Option<vorgabe::Angabe>> {
    unix::eltern(ordner)
}

#[cfg(unix)]
mod unix {
    use std::path::Path;

    use regelebenen::vorgabe::{self, Angabe, Art, Lage, Vorgabefehler};
    use rustix::fs::{FileType, Mode, OFlags, Stat};
    use rustix::io::Errno;

    use super::Eigner;

    /// Kind, owner and permission bits of a `stat`.
    pub(super) fn angabe(st: &Stat) -> Angabe {
        let art = match FileType::from_raw_mode(st.st_mode) {
            FileType::RegularFile => Art::Datei,
            FileType::Directory => Art::Ordner,
            FileType::Symlink => Art::Verweis,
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

    /// See [`super::eltern`].
    pub(super) fn eltern(ordner: &Path) -> Vec<Option<Angabe>> {
        ordner
            .ancestors()
            .skip(1)
            .map(|p| rustix::fs::lstat(p).ok().map(|st| angabe(&st)))
            .collect()
    }

    /// See [`super::pruefen_oder_fehlt`]: H3 at the descriptors, then [`super::begrenzt_lesen_bis`]. `None` ("fehlt") only when
    /// the open of the file relative to the folder fails with `ENOENT` and parents and folder pass H3 at the same descriptors.
    pub(super) fn lesen(pfad: &str, eigner: Eigner) -> Result<Option<Vec<u8>>, Vorgabefehler> {
        lesen_bis(pfad, eigner, vorgabe::GRENZE_DATEI)
    }

    /// As [`lesen`] with the bound `grenze` (the file of the identity service, 16 MiB).
    pub(super) fn lesen_bis(
        pfad: &str,
        eigner: Eigner,
        grenze: usize,
    ) -> Result<Option<Vec<u8>>, Vorgabefehler> {
        let unsicher = Vorgabefehler::DateiUnsicher;
        let pfad = Path::new(pfad);
        let (Some(ordner), Some(name)) = (pfad.parent(), pfad.file_name()) else {
            return Err(unsicher);
        };
        let Some(helfer_uid) = eigner.uid else {
            return Err(unsicher);
        };
        let ordner_flaggen = OFlags::from_iter([
            OFlags::RDONLY,
            OFlags::DIRECTORY,
            OFlags::NOFOLLOW,
            OFlags::CLOEXEC,
        ]);
        let of = rustix::fs::open(ordner, ordner_flaggen, Mode::empty()).map_err(|_| unsicher)?;
        let datei_flaggen = OFlags::from_iter([
            OFlags::RDONLY,
            OFlags::NOFOLLOW,
            OFlags::NONBLOCK,
            OFlags::CLOEXEC,
        ]);
        let geoeffnet = rustix::fs::openat(&of, name, datei_flaggen, Mode::empty());
        let fehlt = matches!(geoeffnet, Err(Errno::NOENT));
        let df = geoeffnet.ok();
        let datei = if fehlt {
            // H3 of parents and folder alone: the same rule with a safe file of the helper user in place of the missing one
            Some(Angabe {
                art: Art::Datei,
                uid: helfer_uid,
                modus: 0o644,
            })
        } else {
            df.as_ref()
                .and_then(|d| rustix::fs::fstat(d).ok())
                .map(|st| angabe(&st))
        };
        let lage = Lage {
            eltern: if eigner.eltern {
                eltern(ordner)
            } else {
                Vec::new()
            },
            ordner: rustix::fs::fstat(&of).ok().map(|st| angabe(&st)),
            datei,
            helfer_uid,
        };
        vorgabe::h3_leser(&lage)?;
        if fehlt {
            return Ok(None);
        }
        let Some(df) = df else {
            return Err(unsicher);
        };
        super::begrenzt_lesen_bis(std::fs::File::from(df), grenze).map(Some)
    }
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use std::fs;
    use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
    use std::path::{Path, PathBuf};

    use regelebenen::vorgabe::{self, Angabe, Art, GRENZE_DATEI, Vorgabefehler};

    use super::{
        EBENE_WINDOWS, ERROR_FILE_NOT_FOUND, Eigner, HELFERNUTZER, LESER_WINDOWS, NAME,
        ORDNER_WINDOWS, eltern, fehlt_windows, identitaet_lesen, orte_windows, pruefen,
        pruefen_oder_fehlt,
    };

    const GUT: &str = r#"{"admins": ["konto-admin"], "leseklassen": [{"ebene": "nutzer", "wer": "konto-nutzer", "klasse": "intern"}]}"#;

    /// A folder 0755 of its own below the temporary folder, removed at the end.
    struct Wegwerf(PathBuf);

    impl Wegwerf {
        fn neu(name: &str) -> Self {
            let p = std::env::temp_dir()
                .join(format!("regelebenen-vorgabe-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&p);
            fs::create_dir(&p).expect("folder");
            fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).expect("mode");
            Self(p)
        }

        fn datei(&self, text: &str, modus: u32) -> String {
            let d = self.0.join("firmenvorgabe.json");
            fs::write(&d, text).expect("file");
            fs::set_permissions(&d, fs::Permissions::from_mode(modus)).expect("mode");
            d.to_string_lossy().into_owned()
        }

        /// The test mode with the owner of the folder: the account the test runs under.
        fn ich(&self) -> Eigner {
            Eigner::pruefmodus(fs::metadata(&self.0).expect("meta").uid())
        }
    }

    impl Drop for Wegwerf {
        fn drop(&mut self) {
            let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o700));
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_good_file_is_loaded_with_its_checksum() {
        let w = Wegwerf::neu("gut");
        let p = w.datei(GUT, 0o644);
        let fv = pruefen(&p, w.ich()).expect("loaded");
        assert_eq!(fv.admins, vec!["konto-admin".to_owned()]);
        let erwartet = vorgabe::laden(GUT.as_bytes()).expect("form");
        assert_eq!(fv.sha256, erwartet.sha256);
        assert!(fv.sha256.is_some());
        // mode 0600 is safe as well: H3 refuses only write rights of others
        let p = w.datei(GUT, 0o600);
        assert!(pruefen(&p, w.ich()).is_ok());
    }

    #[test]
    fn file_and_folder_writable_for_others_are_unsafe() {
        let w = Wegwerf::neu("modus");
        for m in [0o664, 0o646, 0o666] {
            let p = w.datei(GUT, m);
            assert_eq!(
                pruefen(&p, w.ich()),
                Err(Vorgabefehler::DateiUnsicher),
                "{m:o}"
            );
        }
        let p = w.datei(GUT, 0o644);
        let ich = w.ich();
        for m in [0o775, 0o757, 0o777] {
            fs::set_permissions(&w.0, fs::Permissions::from_mode(m)).expect("mode");
            assert_eq!(pruefen(&p, ich), Err(Vorgabefehler::DateiUnsicher), "{m:o}");
        }
    }

    #[test]
    fn a_link_a_missing_file_and_a_folder_link_are_unsafe() {
        let w = Wegwerf::neu("verweis");
        let echt = w.0.join("echt.json");
        fs::write(&echt, GUT).expect("file");
        fs::set_permissions(&echt, fs::Permissions::from_mode(0o644)).expect("mode");
        assert!(pruefen(&echt.to_string_lossy(), w.ich()).is_ok());
        let name = w.0.join("firmenvorgabe.json");
        symlink(&echt, &name).expect("link");
        assert_eq!(
            pruefen(&name.to_string_lossy(), w.ich()),
            Err(Vorgabefehler::DateiUnsicher)
        );
        let fehlt = w.0.join("fehlt.json");
        assert_eq!(
            pruefen(&fehlt.to_string_lossy(), w.ich()),
            Err(Vorgabefehler::DateiUnsicher)
        );
        let ordner_verweis = w.0.join("ordner");
        symlink(&w.0, &ordner_verweis).expect("link");
        assert_eq!(
            pruefen(&ordner_verweis.join("echt.json").to_string_lossy(), w.ich()),
            Err(Vorgabefehler::DateiUnsicher)
        );
        // a path without a file name
        assert_eq!(pruefen("/", w.ich()), Err(Vorgabefehler::DateiUnsicher));
    }

    #[test]
    fn another_owner_and_no_helper_user_are_unsafe() {
        // a test cannot make a file of another account: the same file with another expected owner stands for it
        let w = Wegwerf::neu("eigner");
        let p = w.datei(GUT, 0o644);
        let mein = w.ich().uid.expect("uid");
        let fremd = Eigner {
            uid: Some(mein.wrapping_add(1)),
            eltern: false,
        };
        assert_eq!(pruefen(&p, fremd), Err(Vorgabefehler::DateiUnsicher));
        let ohne = Eigner {
            uid: None,
            eltern: false,
        };
        assert_eq!(pruefen(&p, ohne), Err(Vorgabefehler::DateiUnsicher));
    }

    #[test]
    fn the_parents_count_in_the_delivered_build() {
        // the temporary folder is writable for others (or not owned by root): with the parents the same file is not safe
        let w = Wegwerf::neu("eltern");
        let p = w.datei(GUT, 0o644);
        let mit = Eigner {
            uid: w.ich().uid,
            eltern: true,
        };
        let alle_root = eltern(&w.0).iter().all(|e| {
            e.as_ref()
                .is_some_and(|a| a.art == Art::Ordner && a.uid == 0 && a.modus & 0o022 == 0)
        });
        assert!(
            !alle_root,
            "the temporary folder has a parent that H3 refuses"
        );
        assert_eq!(pruefen(&p, mit), Err(Vorgabefehler::DateiUnsicher));
        assert!(pruefen(&p, w.ich()).is_ok());
    }

    #[test]
    fn the_parents_reach_up_to_the_root() {
        let e = eltern(Path::new("/a/b/c"));
        assert_eq!(e.len(), 3, "/a/b, /a, /");
        let wurzel = eltern(Path::new("/etc"));
        assert_eq!(wurzel.len(), 1);
        // The owner of `/` as this process sees it: 0 on a normal system, the overflow uid in a user namespace that does not
        // map root (an enclosure without privileges).
        let echt = fs::symlink_metadata("/").expect("lstat of /");
        assert_eq!(
            wurzel[0],
            Some(Angabe {
                art: Art::Ordner,
                uid: echt.uid(),
                modus: echt.mode() & 0o7777,
            })
        );
    }

    #[test]
    fn the_kinds_of_a_parent_come_from_lstat() {
        // a file, a link and a missing entry among the parents: each with its own kind, never followed
        let w = Wegwerf::neu("arten");
        let datei = w.0.join("datei");
        fs::write(&datei, "x").expect("file");
        let verweis = w.0.join("verweis");
        symlink(&w.0, &verweis).expect("link");
        let art = |p: &Path| eltern(&p.join("kind"))[0].map(|a| a.art);
        assert_eq!(art(&datei), Some(Art::Datei));
        assert_eq!(art(&verweis), Some(Art::Verweis));
        assert_eq!(art(&w.0), Some(Art::Ordner));
        assert_eq!(art(&w.0.join("fehlt")), None);
        assert_eq!(art(Path::new("/dev/null")), Some(Art::Andere));
    }

    #[test]
    fn size_and_form_are_load_errors() {
        let w = Wegwerf::neu("form");
        for text in [
            r#"{"admins": "konto-admin", "leseklassen": []}"#,
            "[]",
            "kein json",
            r#"{"admins": ["konto-admin"], "admins": [], "leseklassen": []}"#,
        ] {
            let p = w.datei(text, 0o644);
            assert_eq!(
                pruefen(&p, w.ich()),
                Err(Vorgabefehler::Ladefehler),
                "{text}"
            );
        }
        // exactly at the bound the file is read whole; one byte more is a load error, never cut to fit
        let kern = r#"{"admins": ["konto-admin"], "leseklassen": []}"#;
        let genau = format!("{kern}{}", " ".repeat(GRENZE_DATEI - kern.len()));
        let p = w.datei(&genau, 0o644);
        assert!(
            pruefen(&p, w.ich()).is_ok(),
            "a file of exactly the bound is loaded"
        );
        let p = w.datei(&format!("{genau} "), 0o644);
        assert_eq!(pruefen(&p, w.ich()), Err(Vorgabefehler::Ladefehler));
    }

    #[test]
    fn the_owners_of_both_builds() {
        assert_eq!(
            Eigner::pruefmodus(7),
            Eigner {
                uid: Some(7),
                eltern: false
            }
        );
        let h = Eigner::helfer();
        assert!(h.eltern, "the delivered build checks the parents");
        let erwartet = nix::unistd::User::from_name(HELFERNUTZER)
            .ok()
            .flatten()
            .map(|u| u.uid.as_raw());
        assert_eq!(h.uid, erwartet);
        assert_eq!(HELFERNUTZER, "werkbank-vorgabe");
    }
    /// The file of the identity service next to the company default (`regelebenen` 15.23.2): read with the same check and its own
    /// bound of 16 MiB; missing, writable for others or a link give `None` (`identitaet.fehlt`).
    #[test]
    fn the_file_of_the_identity_service_is_read_with_the_same_check() {
        use regelebenen::identitaet::{GRENZE_DATEI as GRENZE_ID, NAME as NAME_ID};
        let w = Wegwerf::neu("identitaet");
        let vorgabe = w.datei(GUT, 0o644);
        assert_eq!(identitaet_lesen(&vorgabe, w.ich()), None, "missing");
        let d = w.0.join(NAME_ID);
        fs::write(&d, "{}").expect("file");
        fs::set_permissions(&d, fs::Permissions::from_mode(0o644)).expect("mode");
        assert_eq!(identitaet_lesen(&vorgabe, w.ich()), Some(b"{}".to_vec()));
        // larger than the company default may be, within its own bound: read whole; one byte more is read and refused by the loader
        let gross = vec![b' '; GRENZE_DATEI + 10];
        fs::write(&d, &gross).expect("file");
        assert_eq!(
            identitaet_lesen(&vorgabe, w.ich()).map(|b| b.len()),
            Some(gross.len())
        );
        const { assert!(GRENZE_ID > GRENZE_DATEI) };
        fs::set_permissions(&d, fs::Permissions::from_mode(0o666)).expect("mode");
        assert_eq!(
            identitaet_lesen(&vorgabe, w.ich()),
            None,
            "writable for others"
        );
        fs::remove_file(&d).expect("remove");
        symlink(&vorgabe, &d).expect("link");
        assert_eq!(identitaet_lesen(&vorgabe, w.ich()), None, "a link");
        let ohne = Eigner {
            uid: None,
            eltern: false,
        };
        assert_eq!(identitaet_lesen(&vorgabe, ohne), None, "no helper user");
    }

    #[test]
    fn a_missing_file_in_a_good_folder_is_missing() {
        let w = Wegwerf::neu("fehlt");
        let p = w.0.join(NAME).to_string_lossy().into_owned();
        assert_eq!(pruefen_oder_fehlt(&p, w.ich()), Ok(None));
        // the service keeps its code: a missing file is no regular file
        assert_eq!(pruefen(&p, w.ich()), Err(Vorgabefehler::DateiUnsicher));
        // the parents count before "fehlt" in the delivered build: the temporary folder has one that H3 refuses
        let mit = Eigner {
            uid: w.ich().uid,
            eltern: true,
        };
        assert_eq!(
            pruefen_oder_fehlt(&p, mit),
            Err(Vorgabefehler::DateiUnsicher)
        );
        // no helper user: nothing is safe, not even a missing file
        let ohne = Eigner {
            uid: None,
            eltern: false,
        };
        assert_eq!(
            pruefen_oder_fehlt(&p, ohne),
            Err(Vorgabefehler::DateiUnsicher)
        );
    }

    #[test]
    fn a_missing_folder_is_unsafe_not_missing() {
        let w = Wegwerf::neu("ordner-fehlt");
        let p = w.0.join("fehlt").join(NAME);
        assert_eq!(
            pruefen_oder_fehlt(&p.to_string_lossy(), w.ich()),
            Err(Vorgabefehler::DateiUnsicher)
        );
        // a file in place of the folder (`ENOTDIR`) and a path without a file name
        let datei = w.0.join("datei");
        fs::write(&datei, "x").expect("file");
        assert_eq!(
            pruefen_oder_fehlt(&datei.join(NAME).to_string_lossy(), w.ich()),
            Err(Vorgabefehler::DateiUnsicher)
        );
        assert_eq!(
            pruefen_oder_fehlt("/", w.ich()),
            Err(Vorgabefehler::DateiUnsicher)
        );
    }

    #[test]
    fn a_link_to_a_missing_file_is_unsafe_not_missing() {
        let w = Wegwerf::neu("verweis-fehlt");
        let name = w.0.join(NAME);
        symlink(w.0.join("fehlt.json"), &name).expect("link");
        assert_eq!(
            pruefen_oder_fehlt(&name.to_string_lossy(), w.ich()),
            Err(Vorgabefehler::DateiUnsicher)
        );
        // a link to a folder that leads to a missing file: the folder is refused first
        let ordner_verweis = w.0.join("ordner");
        symlink(&w.0, &ordner_verweis).expect("link");
        assert_eq!(
            pruefen_oder_fehlt(
                &ordner_verweis.join("fehlt.json").to_string_lossy(),
                w.ich()
            ),
            Err(Vorgabefehler::DateiUnsicher)
        );
    }

    #[test]
    fn a_folder_writable_for_others_is_unsafe_before_missing() {
        let w = Wegwerf::neu("modus-fehlt");
        let p = w.0.join(NAME).to_string_lossy().into_owned();
        let ich = w.ich();
        for m in [0o775, 0o757, 0o777] {
            fs::set_permissions(&w.0, fs::Permissions::from_mode(m)).expect("mode");
            assert_eq!(
                pruefen_oder_fehlt(&p, ich),
                Err(Vorgabefehler::DateiUnsicher),
                "{m:o}"
            );
        }
        fs::set_permissions(&w.0, fs::Permissions::from_mode(0o755)).expect("mode");
        assert_eq!(pruefen_oder_fehlt(&p, ich), Ok(None));
    }

    #[test]
    fn a_folder_of_another_owner_is_unsafe_before_missing() {
        // a test cannot make a folder of another account: the same folder with another expected owner stands for it
        let w = Wegwerf::neu("eigner-fehlt");
        let p = w.0.join(NAME).to_string_lossy().into_owned();
        let mein = w.ich().uid.expect("uid");
        let fremd = Eigner {
            uid: Some(mein.wrapping_add(1)),
            eltern: false,
        };
        assert_eq!(
            pruefen_oder_fehlt(&p, fremd),
            Err(Vorgabefehler::DateiUnsicher)
        );
    }

    #[test]
    fn a_present_file_gives_the_same_as_pruefen() {
        let w = Wegwerf::neu("da");
        let p = w.datei(GUT, 0o644);
        let fv = pruefen_oder_fehlt(&p, w.ich())
            .expect("checked")
            .expect("present");
        assert_eq!(Ok(fv), pruefen(&p, w.ich()));
        // an unsafe and a malformed file keep their codes
        let p = w.datei(GUT, 0o666);
        assert_eq!(
            pruefen_oder_fehlt(&p, w.ich()),
            Err(Vorgabefehler::DateiUnsicher)
        );
        let p = w.datei("[]", 0o644);
        assert_eq!(
            pruefen_oder_fehlt(&p, w.ich()),
            Err(Vorgabefehler::Ladefehler)
        );
        // a folder in place of the file is no regular file
        let w2 = Wegwerf::neu("da-ordner");
        fs::create_dir(w2.0.join(NAME)).expect("folder");
        assert_eq!(
            pruefen_oder_fehlt(&w2.0.join(NAME).to_string_lossy(), w2.ich()),
            Err(Vorgabefehler::DateiUnsicher)
        );
    }

    #[test]
    fn only_file_not_found_is_missing_under_windows() {
        assert_eq!(ERROR_FILE_NOT_FOUND, 2);
        assert_eq!(fehlt_windows(Some(2)), Ok(()));
        // `ERROR_PATH_NOT_FOUND`, `ERROR_ACCESS_DENIED`, a sharing violation, another code and no code
        for code in [Some(3), Some(5), Some(32), Some(0), Some(-2), None] {
            assert_eq!(
                fehlt_windows(code),
                Err(Vorgabefehler::DateiUnsicher),
                "{code:?}"
            );
        }
    }

    #[test]
    fn the_places_under_windows_come_from_programdata_alone() {
        let helfer = Eigner {
            uid: None,
            eltern: true,
        };
        let datei = r"C:\ProgramData\agent-workbench\admin\firmenvorgabe.json";
        assert_eq!(
            orte_windows(datei, helfer, r"C:\ProgramData"),
            Ok([
                r"C:\ProgramData\agent-workbench".to_owned(),
                r"C:\ProgramData\agent-workbench\admin".to_owned(),
                datei.to_owned(),
            ])
        );
        // Windows compares paths without regard to case
        assert!(
            orte_windows(
                r"c:\programdata\AGENT-WORKBENCH\Admin\FirmenVorgabe.JSON",
                helfer,
                r"C:\ProgramData"
            )
            .is_ok()
        );
        // another place, another name or another `%ProgramData%` is no company default
        for anders in [
            r"C:\ProgramData\agent-workbench\lauf\firmenvorgabe.json",
            r"C:\ProgramData\agent-workbench\admin\einstellungen.json",
            r"D:\ProgramData\agent-workbench\admin\firmenvorgabe.json",
            r"C:\ProgramData\agent-workbench\admin\firmenvorgabe.json\x",
            "/etc/werkbank/vorgabe/firmenvorgabe.json",
            "",
        ] {
            assert_eq!(
                orte_windows(anders, helfer, r"C:\ProgramData"),
                Err(Vorgabefehler::DateiUnsicher),
                "{anders}"
            );
        }
        // no test mode under Windows yet
        assert_eq!(
            orte_windows(datei, Eigner::pruefmodus(1000), r"C:\ProgramData"),
            Err(Vorgabefehler::DateiUnsicher)
        );
        assert_eq!(
            (EBENE_WINDOWS, ORDNER_WINDOWS, NAME, LESER_WINDOWS),
            (
                "agent-workbench",
                "admin",
                "firmenvorgabe.json",
                "S-1-5-32-545"
            )
        );
    }
}
