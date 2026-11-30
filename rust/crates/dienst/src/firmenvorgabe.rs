//! The file of the Firmenvorgabe at the start (contract, Nachtrag 27.11.2026, DI-E2 point 1): the calls of the file system here, the
//! rules of H3 and H4 in the crate `regelebenen`.
//!
//! SECURITY: the folder is opened with `O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC`, the file relative to it with
//! `O_RDONLY | O_NOFOLLOW | O_NONBLOCK | O_CLOEXEC`; kind, owner and mode come from `fstat` of both descriptors, the parents up to `/`
//! from `lstat`. No path text reaches a call except the folder and the name of the file. The service reads the file exactly once in a
//! run (DI-E2 point 3). Under Windows there is no helper and no check yet: every file is `firmenvorgabe.datei_unsicher` (fail closed).

use regelebenen::vorgabe::{self, Firmenvorgabe, Vorgabefehler};

/// The system user of the writing helper, the owner of folder and file (`regelebenen` 15.12.4). Under Windows there is no lookup yet.
#[cfg_attr(not(unix), allow(dead_code))]
pub(crate) const HELFERNUTZER: &str = "werkbank-vorgabe";

/// Who must own folder and file, and whether the parents count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Eigner {
    /// The uid that must own folder and file; `None` when the system has no helper user (then nothing is safe).
    pub(crate) uid: Option<u32>,
    /// Whether every parent up to `/` must be a folder of root without `& 022`.
    pub(crate) eltern: bool,
}

impl Eigner {
    /// The owner of the delivered build: the helper user from the user database, and the parents up to `/`.
    #[cfg(unix)]
    pub(crate) fn helfer() -> Self {
        let uid = nix::unistd::User::from_name(HELFERNUTZER)
            .ok()
            .flatten()
            .map(|u| u.uid.as_raw());
        Self { uid, eltern: true }
    }

    /// Under Windows there is no helper user yet (`regelebenen` OPEN 26): nothing is safe.
    #[cfg(not(unix))]
    pub(crate) fn helfer() -> Self {
        Self {
            uid: None,
            eltern: true,
        }
    }

    /// Test mode (DI9, Nachtrag 27.11.2026 in DI-E2): a case cannot make a file of another account, and its folder lies below a
    /// temporary folder that is writable for others. Folder and file must then belong to the effective user of the service; the parents
    /// do not count. Kind, mode, size and form count as always.
    pub(crate) fn pruefmodus(euid: u32) -> Self {
        Self {
            uid: Some(euid),
            eltern: false,
        }
    }
}

/// The identifier of the person of `konto` for the decision point (DI-L11 point 4): `uid-<uid>` from the user database
/// (`getpwnam_r`), never the name itself. `None` for a name the system does not know (then no pseudonym and no admin) and under
/// Windows (no lookup of a name yet, fail closed).
pub(crate) fn kennung_von(konto: &str) -> Option<String> {
    #[cfg(unix)]
    {
        if !vorgabe::ist_konto(konto) {
            return None;
        }
        let u = nix::unistd::User::from_name(konto).ok().flatten()?;
        Some(format!("uid-{}", u.uid.as_raw()))
    }
    #[cfg(not(unix))]
    {
        let _ = konto;
        None
    }
}

/// DI-E2 point 1: the whole check of `pfad` with `eigner`. `Ok` is the loaded Firmenvorgabe (with the sha256 of its bytes), `Err` the
/// code: `firmenvorgabe.datei_unsicher` for H3 (also a missing file and every failed call), `firmenvorgabe.ladefehler` for H4.
pub(crate) fn pruefen(pfad: &str, eigner: Eigner) -> Result<Firmenvorgabe, Vorgabefehler> {
    let bytes = lesen(pfad, eigner)?;
    vorgabe::laden(&bytes)
}

#[cfg(unix)]
fn lesen(pfad: &str, eigner: Eigner) -> Result<Vec<u8>, Vorgabefehler> {
    unix::lesen(pfad, eigner)
}

#[cfg(not(unix))]
fn lesen(pfad: &str, eigner: Eigner) -> Result<Vec<u8>, Vorgabefehler> {
    let _ = (pfad, eigner);
    Err(Vorgabefehler::DateiUnsicher)
}

#[cfg(unix)]
mod unix {
    use std::io::Read;
    use std::path::Path;

    use regelebenen::vorgabe::{self, Angabe, Art, GRENZE_DATEI, Lage, Vorgabefehler};
    use rustix::fs::{FileType, Mode, OFlags, Stat};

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

    /// Every parent of `ordner` up to `/`, nearest first, each from `lstat` (`None` for a failed call).
    pub(super) fn eltern(ordner: &Path) -> Vec<Option<Angabe>> {
        ordner
            .ancestors()
            .skip(1)
            .map(|p| rustix::fs::lstat(p).ok().map(|st| angabe(&st)))
            .collect()
    }

    /// See [`super::pruefen`]: H3 at the descriptors, then at most one byte more than [`GRENZE_DATEI`].
    pub(super) fn lesen(pfad: &str, eigner: Eigner) -> Result<Vec<u8>, Vorgabefehler> {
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
        let df = rustix::fs::openat(&of, name, datei_flaggen, Mode::empty()).ok();
        let lage = Lage {
            eltern: if eigner.eltern {
                eltern(ordner)
            } else {
                Vec::new()
            },
            ordner: rustix::fs::fstat(&of).ok().map(|st| angabe(&st)),
            datei: df
                .as_ref()
                .and_then(|d| rustix::fs::fstat(d).ok())
                .map(|st| angabe(&st)),
            helfer_uid,
        };
        vorgabe::h3(&lage)?;
        let Some(df) = df else {
            return Err(unsicher);
        };
        let mut roh = Vec::new();
        std::fs::File::from(df)
            .take(u64::try_from(GRENZE_DATEI).unwrap_or(u64::MAX) + 1)
            .read_to_end(&mut roh)
            .map_err(|_| Vorgabefehler::Ladefehler)?;
        Ok(roh)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::fs;
    use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
    use std::path::{Path, PathBuf};

    use regelebenen::vorgabe::{Angabe, Art, Vorgabefehler};

    use super::{Eigner, pruefen, unix};

    const GUT: &str = r#"{"admins": ["konto-admin"], "leseklassen": [{"ebene": "nutzer", "wer": "konto-nutzer", "klasse": "intern"}]}"#;

    /// A folder of its own below the temporary folder, removed at the end.
    struct Wegwerf(PathBuf);

    impl Wegwerf {
        fn neu(name: &str) -> Self {
            let p =
                std::env::temp_dir().join(format!("dienst-vorgabe-{name}-{}", std::process::id()));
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
    }

    impl Drop for Wegwerf {
        fn drop(&mut self) {
            let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o700));
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn ich() -> Eigner {
        Eigner::pruefmodus(crate::sys::euid())
    }

    #[test]
    fn eine_gute_datei_ist_geladen_mit_ihrer_pruefsumme() {
        let w = Wegwerf::neu("gut");
        let p = w.datei(GUT, 0o644);
        let fv = pruefen(&p, ich()).expect("loaded");
        assert_eq!(fv.admins, vec!["konto-admin".to_owned()]);
        // the sha256 is that of exactly the bytes of the file
        let erwartet = regelebenen::vorgabe::laden(GUT.as_bytes()).expect("form");
        assert_eq!(fv.sha256, erwartet.sha256);
        assert!(fv.sha256.is_some());
    }

    #[test]
    fn datei_und_ordner_mit_schreibrecht_fuer_andere_sind_unsicher() {
        let w = Wegwerf::neu("modus");
        for m in [0o664, 0o646, 0o666] {
            let p = w.datei(GUT, m);
            assert_eq!(
                pruefen(&p, ich()),
                Err(Vorgabefehler::DateiUnsicher),
                "{m:o}"
            );
        }
        let p = w.datei(GUT, 0o644);
        for m in [0o775, 0o757, 0o777] {
            fs::set_permissions(&w.0, fs::Permissions::from_mode(m)).expect("mode");
            assert_eq!(
                pruefen(&p, ich()),
                Err(Vorgabefehler::DateiUnsicher),
                "{m:o}"
            );
        }
    }

    #[test]
    fn verweis_fehlende_datei_und_ordnerverweis_sind_unsicher() {
        let w = Wegwerf::neu("verweis");
        let echt = w.0.join("echt.json");
        fs::write(&echt, GUT).expect("file");
        fs::set_permissions(&echt, fs::Permissions::from_mode(0o644)).expect("mode");
        let name = w.0.join("firmenvorgabe.json");
        symlink(&echt, &name).expect("link");
        assert_eq!(
            pruefen(&name.to_string_lossy(), ich()),
            Err(Vorgabefehler::DateiUnsicher)
        );
        let fehlt = w.0.join("fehlt.json");
        assert_eq!(
            pruefen(&fehlt.to_string_lossy(), ich()),
            Err(Vorgabefehler::DateiUnsicher)
        );
        let ordner_verweis = w.0.join("ordner");
        symlink(&w.0, &ordner_verweis).expect("link");
        assert_eq!(
            pruefen(&ordner_verweis.join("echt.json").to_string_lossy(), ich()),
            Err(Vorgabefehler::DateiUnsicher)
        );
    }

    #[test]
    fn fremder_eigentuemer_und_kein_helfernutzer_sind_unsicher() {
        // a case cannot make a file of another account: the same file with another expected owner stands for it
        let w = Wegwerf::neu("eigner");
        let p = w.datei(GUT, 0o644);
        let fremd = Eigner {
            uid: Some(crate::sys::euid().wrapping_add(1)),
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
    fn eltern_zaehlen_im_gelieferten_bau() {
        // the temporary folder is writable for others (or not owned by root): with the parents the same file is not safe
        let w = Wegwerf::neu("eltern");
        let p = w.datei(GUT, 0o644);
        let mit = Eigner {
            uid: Some(crate::sys::euid()),
            eltern: true,
        };
        let eltern = unix::eltern(&w.0);
        let alle_root = eltern.iter().all(|e| {
            e.as_ref()
                .is_some_and(|a| a.art == Art::Ordner && a.uid == 0 && a.modus & 0o022 == 0)
        });
        assert!(
            !alle_root,
            "the temporary folder has a parent that H3 refuses"
        );
        assert_eq!(pruefen(&p, mit), Err(Vorgabefehler::DateiUnsicher));
        assert!(pruefen(&p, ich()).is_ok());
    }

    #[test]
    fn die_eltern_reichen_bis_zur_wurzel() {
        let e = unix::eltern(Path::new("/a/b/c"));
        assert_eq!(e.len(), 3, "/a/b, /a, /");
        let wurzel = unix::eltern(Path::new("/etc"));
        assert_eq!(wurzel.len(), 1);
        // The owner of `/` as this process sees it: 0 on a normal system, the overflow uid in a user namespace that does not
        // map root (an enclosure without privileges). The parent is `/` itself, read with its owner and bits.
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
    fn groesse_und_form_sind_ladefehler() {
        let w = Wegwerf::neu("form");
        for text in [
            r#"{"admins": "konto-admin", "leseklassen": []}"#,
            "[]",
            "kein json",
            r#"{"admins": ["konto-admin"], "admins": [], "leseklassen": []}"#,
        ] {
            let p = w.datei(text, 0o644);
            assert_eq!(pruefen(&p, ich()), Err(Vorgabefehler::Ladefehler), "{text}");
        }
        let gross = format!(
            "{{\"admins\": [\"konto-admin\"], \"leseklassen\": [], \"x\": \"{}\"}}",
            "a".repeat(1_048_576)
        );
        let p = w.datei(&gross, 0o644);
        assert_eq!(pruefen(&p, ich()), Err(Vorgabefehler::Ladefehler));
        // exactly at the bound the file is read whole; one byte more is a load error, never cut to fit
        let kern = r#"{"admins": ["konto-admin"], "leseklassen": []}"#;
        let genau = format!(
            "{kern}{}",
            " ".repeat(regelebenen::vorgabe::GRENZE_DATEI - kern.len())
        );
        let p = w.datei(&genau, 0o644);
        assert!(
            pruefen(&p, ich()).is_ok(),
            "a file of exactly the bound is loaded"
        );
        let p = w.datei(&format!("{genau} "), 0o644);
        assert_eq!(pruefen(&p, ich()), Err(Vorgabefehler::Ladefehler));
    }

    #[test]
    fn die_kennung_eines_kontos_ist_seine_uid() {
        let euid = crate::sys::euid();
        let name = nix::unistd::User::from_uid(nix::unistd::Uid::from_raw(euid))
            .expect("lookup")
            .expect("own account")
            .name;
        assert_eq!(super::kennung_von(&name), Some(format!("uid-{euid}")));
        assert_eq!(super::kennung_von("kein-konto-dieses-namens"), None);
        assert_eq!(super::kennung_von("Kein Konto"), None, "no account form");
    }
}
