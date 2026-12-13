//! The owner of the start file (contract, Nachtrag 30.11.2026 "Eigner der Startdatei", `DI1a`). Linux and macOS only; under Windows the
//! same points stand with access lists in the module `startdatei_eigner` of `sys/windows.rs` (Nachtrag "Eigner der Startdatei unter
//! Windows").
//!
//! SECURITY: the folder of the file is opened with `O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC`, the file relative to it with
//! `O_RDONLY | O_NOFOLLOW | O_NONBLOCK | O_CLOEXEC`; kind, owner and mode come from `fstat` of both descriptors, and the service reads
//! the bytes from exactly this descriptor. The folder that `lstat` of the path names must be the inode of the descriptor. The parents up
//! to `/` come from `lstat` of the literal path, outside the test mode only. The whole rule is [`sicher`]; nothing else decides.

use std::fs::File;
use std::path::{Component, Path, PathBuf};

use rustix::fs::{FileType, Mode, OFlags, Stat};
use rustix::io::Errno;

use crate::fehler::StartFehler;

/// The exit code of a start file that is not safe (contract section 2).
pub const CODE: i32 = 6;

/// What an entry is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Art {
    Datei,
    Ordner,
    Verweis,
    Andere,
}

/// Kind, owner and permission bits of one entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Angabe {
    pub(crate) art: Art,
    pub(crate) uid: u32,
    pub(crate) modus: u32,
}

/// Where an entry stands on the way to the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stelle {
    /// The start file itself.
    Datei,
    /// The folder that holds the start file.
    Ordner,
    /// Every further parent up to `/`.
    Eltern,
}

/// THE RULE (`DI1a` points 1 to 3), the one place: the owner is root or `euid`, and neither group nor others may write. A parent of
/// root with the sticky bit is safe although others may write (nobody but the owner of an entry, the owner of the folder and root
/// may rename or remove an entry in it); the file and its own folder never get this exception.
pub(crate) fn sicher(a: &Angabe, stelle: Stelle, euid: u32) -> bool {
    let art = match stelle {
        Stelle::Datei => Art::Datei,
        Stelle::Ordner | Stelle::Eltern => Art::Ordner,
    };
    // `DI1a` point 2a: in the test build a parent of the overflow account counts as one of root (never the file, never its folder)
    let root = a.uid == 0 || (stelle == Stelle::Eltern && ueberlauf() == Some(a.uid));
    if a.art != art || (!root && a.uid != euid) {
        return false;
    }
    a.modus & 0o022 == 0 || (stelle == Stelle::Eltern && root && a.modus & 0o1000 != 0)
}

/// SEAM, test build only (`DI1a` point 2a): the overflow uid of the kernel from `/proc/sys/kernel/overflowuid`. The check client
/// starts the service in a user namespace of its own (`unshare -Ur`, Kernabbild step 2a); there `/` and every other folder of an
/// account outside the namespace belongs to this uid. The delivered build has no seam: `None`, so such a parent is not safe.
fn ueberlauf() -> Option<u32> {
    if !cfg!(feature = "pruefbau") {
        return None;
    }
    std::fs::read_to_string("/proc/sys/kernel/overflowuid")
        .ok()?
        .trim()
        .parse()
        .ok()
}

fn unsicher(grund: &str) -> StartFehler {
    StartFehler::neu(CODE, &format!("Startdatei unsicher: {grund}"))
}

fn nicht_lesbar(e: Errno) -> StartFehler {
    StartFehler::neu(
        2,
        &format!(
            "Startdatei nicht lesbar: {}",
            std::io::Error::from(e).kind()
        ),
    )
}

/// Kind, owner and permission bits of a `stat`.
pub(crate) fn angabe(st: &Stat) -> Angabe {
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

/// `DI1a` point 1 for the folder and the file, in this order.
pub(crate) fn lage(ordner: &Angabe, datei: &Angabe, euid: u32) -> Result<(), StartFehler> {
    if ordner.art != Art::Ordner {
        return Err(unsicher("Ordner ist kein Ordner"));
    }
    if !sicher(ordner, Stelle::Ordner, euid) {
        return Err(unsicher(
            "Ordner gehoert nicht root oder dem Dienst oder ist fuer andere schreibbar",
        ));
    }
    if datei.art != Art::Datei {
        return Err(unsicher("keine regulaere Datei"));
    }
    if !sicher(datei, Stelle::Datei, euid) {
        return Err(unsicher(
            "Datei gehoert nicht root oder dem Dienst oder ist fuer andere schreibbar",
        ));
    }
    Ok(())
}

/// `DI1a` point 2: every parent up to `/`, nearest first (`None` is a failed `lstat`).
pub(crate) fn eltern_lage(eltern: &[Option<Angabe>], euid: u32) -> Result<(), StartFehler> {
    if eltern
        .iter()
        .all(|e| e.as_ref().is_some_and(|a| sicher(a, Stelle::Eltern, euid)))
    {
        Ok(())
    } else {
        Err(unsicher("ein Elternordner ist nicht sicher"))
    }
}

/// The opened start file, its folder and the parents still to check.
pub(crate) struct Offen {
    /// The file, read from this descriptor only.
    pub(crate) datei: File,
    /// The folder of the file as an absolute path without `.` and `..`.
    ordner: PathBuf,
    euid: u32,
}

impl Offen {
    /// `DI1a` point 2, outside the test mode: every parent of the folder up to `/` by [`sicher`].
    pub(crate) fn eltern_pruefen(&self) -> Result<(), StartFehler> {
        let eltern: Vec<Option<Angabe>> = self
            .ordner
            .ancestors()
            .skip(1)
            .map(|p| rustix::fs::lstat(p).ok().map(|st| angabe(&st)))
            .collect();
        eltern_lage(&eltern, self.euid)
    }
}

/// The path as an absolute path: a relative one is joined to the current folder. A part `..` cannot be checked against its literal
/// parents: unsafe.
fn absolut(pfad: &Path) -> Result<PathBuf, StartFehler> {
    let voll = if pfad.is_absolute() {
        pfad.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|e| StartFehler::neu(2, &format!("Startdatei nicht lesbar: {}", e.kind())))?
            .join(pfad)
    };
    if voll.components().any(|c| c == Component::ParentDir) {
        return Err(unsicher("Pfad mit .."));
    }
    Ok(voll.components().collect())
}

/// `DI1a` point 1: opens folder and file over descriptors and checks both. A path that cannot be opened stays exit code 2 ("nicht
/// lesbar", section 3); a link at the folder or the file is unsafe.
pub(crate) fn oeffnen(pfad: &Path, euid: u32) -> Result<Offen, StartFehler> {
    let voll = absolut(pfad)?;
    let (Some(ordner), Some(name)) = (voll.parent(), voll.file_name()) else {
        return Err(nicht_lesbar(Errno::ISDIR));
    };
    let of = rustix::fs::open(
        ordner,
        OFlags::from_iter([
            OFlags::RDONLY,
            OFlags::DIRECTORY,
            OFlags::NOFOLLOW,
            OFlags::CLOEXEC,
        ]),
        Mode::empty(),
    )
    .map_err(|e| fehlgeschlagen(ordner, e))?;
    let df = rustix::fs::openat(
        &of,
        name,
        OFlags::from_iter([
            OFlags::RDONLY,
            OFlags::NOFOLLOW,
            OFlags::NONBLOCK,
            OFlags::CLOEXEC,
        ]),
        Mode::empty(),
    )
    .map_err(|e| fehlgeschlagen(&voll, e))?;
    let ost = rustix::fs::fstat(&of).map_err(nicht_lesbar)?;
    let dst = rustix::fs::fstat(&df).map_err(nicht_lesbar)?;
    lage(&angabe(&ost), &angabe(&dst), euid)?;
    ordner_gleich(ordner, &ost)?;
    Ok(Offen {
        datei: File::from(df),
        ordner: ordner.to_path_buf(),
        euid,
    })
}

/// A failed open of `p`. `O_NOFOLLOW` at a link gives `ELOOP` (Linux) or, with `O_DIRECTORY`, `ENOTDIR` (macOS): a link at the path is
/// unsafe; every other failed open is "nicht lesbar" (section 3).
fn fehlgeschlagen(p: &Path, e: Errno) -> StartFehler {
    let verweis =
        e == Errno::LOOP || rustix::fs::lstat(p).is_ok_and(|st| angabe(&st).art == Art::Verweis);
    if verweis {
        unsicher("Verweis")
    } else {
        nicht_lesbar(e)
    }
}

/// The folder at the path is the folder of the descriptor (like `rechte::ordner_oeffnen`): a swap after the open is seen here.
fn ordner_gleich(ordner: &Path, ost: &Stat) -> Result<(), StartFehler> {
    match rustix::fs::lstat(ordner) {
        Ok(st) if (st.st_dev, st.st_ino) == (ost.st_dev, ost.st_ino) => Ok(()),
        _ => Err(unsicher("Ordner getauscht")),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::Read;
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::path::{Path, PathBuf};

    use super::{Angabe, Art, CODE, Stelle, eltern_lage, lage, oeffnen, sicher};

    fn ich() -> u32 {
        crate::sys::euid()
    }

    fn a(art: Art, uid: u32, modus: u32) -> Angabe {
        Angabe { art, uid, modus }
    }

    /// A folder of its own below the real temporary folder (no link on the way, so the parents of a good tree are safe), removed at
    /// the end.
    struct Wegwerf(PathBuf);

    impl Wegwerf {
        fn neu(name: &str) -> Self {
            let basis = fs::canonicalize(std::env::temp_dir()).expect("temporary folder");
            let p = basis.join(format!("dienst-eigner-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&p);
            fs::create_dir(&p).expect("folder");
            fs::set_permissions(&p, fs::Permissions::from_mode(0o700)).expect("mode");
            Self(p)
        }

        fn ordner(&self, rel: &str, modus: u32) -> PathBuf {
            let o = self.0.join(rel);
            fs::create_dir_all(&o).expect("folder");
            fs::set_permissions(&o, fs::Permissions::from_mode(modus)).expect("mode");
            o
        }

        fn datei(ordner: &Path, modus: u32) -> PathBuf {
            let d = ordner.join("start.json");
            fs::write(&d, b"{}").expect("file");
            fs::set_permissions(&d, fs::Permissions::from_mode(modus)).expect("mode");
            d
        }
    }

    impl Drop for Wegwerf {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn code(r: Result<super::Offen, crate::fehler::StartFehler>) -> i32 {
        r.map_or_else(|f| f.code, |_| 0)
    }

    fn text(r: Result<super::Offen, crate::fehler::StartFehler>) -> String {
        r.map_or_else(|f| f.text, |_| String::new())
    }

    #[test]
    fn die_regel_an_einer_stelle() {
        let e = 501;
        // file and own folder: root or euid, no write for group or others, never the sticky exception
        for stelle in [Stelle::Datei, Stelle::Ordner] {
            let art = if stelle == Stelle::Datei {
                Art::Datei
            } else {
                Art::Ordner
            };
            assert!(sicher(&a(art, e, 0o600), stelle, e));
            assert!(sicher(&a(art, 0, 0o644), stelle, e));
            assert!(!sicher(&a(art, e + 1, 0o600), stelle, e), "foreign owner");
            assert!(!sicher(&a(art, e, 0o620), stelle, e), "group");
            assert!(!sicher(&a(art, e, 0o602), stelle, e), "others");
            assert!(
                !sicher(&a(art, 0, 0o1777), stelle, e),
                "no sticky exception"
            );
            assert!(!sicher(&a(Art::Verweis, e, 0o600), stelle, e), "link");
        }
        // parents: a folder of euid with 0770 or 0707 is refused
        assert!(sicher(&a(Art::Ordner, e, 0o755), Stelle::Eltern, e));
        assert!(!sicher(&a(Art::Ordner, e, 0o770), Stelle::Eltern, e));
        assert!(!sicher(&a(Art::Ordner, e, 0o707), Stelle::Eltern, e));
        assert!(
            !sicher(&a(Art::Ordner, e + 1, 0o755), Stelle::Eltern, e),
            "foreign parent"
        );
        // the sticky bit counts only for a parent of root
        assert!(sicher(&a(Art::Ordner, 0, 0o1777), Stelle::Eltern, e));
        assert!(
            !sicher(&a(Art::Ordner, e, 0o1777), Stelle::Eltern, e),
            "sticky, not root"
        );
        assert!(!sicher(&a(Art::Ordner, e + 1, 0o1777), Stelle::Eltern, e));
        assert!(
            !sicher(&a(Art::Ordner, 0, 0o0777), Stelle::Eltern, e),
            "no sticky"
        );
        assert!(
            !sicher(&a(Art::Verweis, 0, 0o755), Stelle::Eltern, e),
            "link"
        );
        assert!(!sicher(&a(Art::Datei, 0, 0o755), Stelle::Eltern, e));
    }

    /// `DI1a` point 2a: the delivered build has no seam, a parent of the overflow account is not safe there.
    #[cfg(not(feature = "pruefbau"))]
    #[test]
    fn ueberlauf_ist_im_ausgelieferten_bau_unsicher() {
        assert_eq!(super::ueberlauf(), None);
        for uid in [65534, 65535, u32::MAX] {
            assert!(
                !sicher(&a(Art::Ordner, uid, 0o755), Stelle::Eltern, 501),
                "{uid}"
            );
            assert!(
                eltern_lage(&[Some(a(Art::Ordner, uid, 0o555))], 501).is_err(),
                "{uid}"
            );
        }
        // the real overflow uid of this kernel, where there is one
        if let Some(u) = fs::read_to_string("/proc/sys/kernel/overflowuid")
            .ok()
            .and_then(|t| t.trim().parse::<u32>().ok())
        {
            assert!(eltern_lage(&[Some(a(Art::Ordner, u, 0o555))], 501).is_err());
        }
    }

    /// `DI1a` point 2a: in the test build the overflow account counts like root for the parents only, with every other condition.
    #[cfg(all(feature = "pruefbau", target_os = "linux"))]
    #[test]
    fn ueberlauf_zaehlt_im_pruefbau_nur_bei_den_eltern_wie_root() {
        let u = super::ueberlauf().expect("overflow uid of the kernel");
        let e = 501;
        assert!(sicher(&a(Art::Ordner, u, 0o555), Stelle::Eltern, e));
        assert!(
            sicher(&a(Art::Ordner, u, 0o1777), Stelle::Eltern, e),
            "sticky like root"
        );
        assert!(
            !sicher(&a(Art::Ordner, u, 0o775), Stelle::Eltern, e),
            "group"
        );
        assert!(
            !sicher(&a(Art::Ordner, u, 0o757), Stelle::Eltern, e),
            "others"
        );
        assert!(
            !sicher(&a(Art::Verweis, u, 0o755), Stelle::Eltern, e),
            "link"
        );
        assert!(
            !sicher(&a(Art::Ordner, u, 0o700), Stelle::Ordner, e),
            "never the own folder"
        );
        assert!(
            !sicher(&a(Art::Datei, u, 0o600), Stelle::Datei, e),
            "never the file"
        );
        assert!(
            !sicher(&a(Art::Ordner, u.wrapping_sub(1), 0o755), Stelle::Eltern, e),
            "another uid"
        );
    }

    #[test]
    fn fremde_startdatei_und_fremder_ordner_sind_unsicher() {
        let e = 501;
        let gut = a(Art::Ordner, e, 0o700);
        assert!(lage(&gut, &a(Art::Datei, e, 0o600), e).is_ok());
        assert!(lage(&gut, &a(Art::Datei, 0, 0o644), e).is_ok());
        let f = lage(&gut, &a(Art::Datei, e + 1, 0o600), e).expect_err("foreign file");
        assert_eq!(f.code, CODE);
        assert_eq!(
            lage(&a(Art::Ordner, e + 1, 0o700), &a(Art::Datei, e, 0o600), e).map_err(|f| f.code),
            Err(CODE),
            "foreign own folder"
        );
        // a real file of the service, checked as another user would be: the folder is refused first, then the file
        let w = Wegwerf::neu("fremd");
        let d = Wegwerf::datei(&w.0, 0o600);
        assert_eq!(code(oeffnen(&d, ich().wrapping_add(1))), CODE);
        assert_eq!(code(oeffnen(&d, ich())), 0);
    }

    #[test]
    fn schreibbar_fuer_gruppe_oder_andere_ist_unsicher() {
        let w = Wegwerf::neu("modus");
        for m in [0o620, 0o602, 0o666, 0o664] {
            let d = Wegwerf::datei(&w.0, m);
            assert_eq!(code(oeffnen(&d, ich())), CODE, "file {m:o}");
        }
        let d = Wegwerf::datei(&w.0, 0o644);
        assert_eq!(code(oeffnen(&d, ich())), 0);
        for m in [0o770, 0o707, 0o1777, 0o777] {
            fs::set_permissions(&w.0, fs::Permissions::from_mode(m)).expect("mode");
            assert_eq!(code(oeffnen(&d, ich())), CODE, "folder {m:o}");
        }
        fs::set_permissions(&w.0, fs::Permissions::from_mode(0o700)).expect("mode");
    }

    #[test]
    fn eltern_zaehlen_mit_der_sticky_regel() {
        let w = Wegwerf::neu("eltern");
        let e = ich();
        // a good tree: every parent of the real temporary folder is safe
        let gut = w.ordner("a/b", 0o700);
        let d = Wegwerf::datei(&gut, 0o600);
        oeffnen(&d, e)
            .expect("open")
            .eltern_pruefen()
            .expect("safe parents");
        // a parent that others may write, without sticky; one of euid with 0770 or 0707; one of euid with the sticky bit
        for m in [0o777, 0o770, 0o707, 0o1777] {
            fs::set_permissions(w.0.join("a"), fs::Permissions::from_mode(m)).expect("mode");
            let o = oeffnen(&d, e).expect("file and folder are safe");
            assert_eq!(
                o.eltern_pruefen().map_err(|f| f.code),
                Err(CODE),
                "parent {m:o}"
            );
        }
        fs::set_permissions(w.0.join("a"), fs::Permissions::from_mode(0o700)).expect("mode");
        assert_eq!(
            eltern_lage(
                &[
                    Some(a(Art::Ordner, 0, 0o1777)),
                    Some(a(Art::Ordner, 0, 0o755))
                ],
                e
            )
            .map_err(|f| f.code),
            Ok(()),
            "sticky of root"
        );
        assert_eq!(
            eltern_lage(&[None], e).map_err(|f| f.code),
            Err(CODE),
            "failed lstat"
        );
    }

    #[test]
    fn verweis_als_datei_ordner_oder_eltern_ist_unsicher() {
        let w = Wegwerf::neu("verweis");
        let echt = w.ordner("echt", 0o700);
        let d = Wegwerf::datei(&echt, 0o600);
        let name = echt.join("verweis.json");
        symlink(&d, &name).expect("link");
        assert_eq!(code(oeffnen(&name, ich())), CODE, "file is a link");
        assert_eq!(text(oeffnen(&name, ich())), "Startdatei unsicher: Verweis");
        let ov = w.0.join("ov");
        symlink(&echt, &ov).expect("link");
        assert_eq!(
            code(oeffnen(&ov.join("start.json"), ich())),
            CODE,
            "folder is a link"
        );
        // the link is refused at the open (`O_NOFOLLOW`), not only later by the comparison of the inodes
        assert_eq!(
            text(oeffnen(&ov.join("start.json"), ich())),
            "Startdatei unsicher: Verweis"
        );
        // a link further up: the folder opens, the parents refuse it
        let tief = w.ordner("echt/unten", 0o700);
        Wegwerf::datei(&tief, 0o600);
        let o = oeffnen(&ov.join("unten/start.json"), ich()).expect("own folder and file");
        assert_eq!(
            o.eltern_pruefen().map_err(|f| f.code),
            Err(CODE),
            "parent is a link"
        );
        // missing stays "nicht lesbar"
        assert_eq!(code(oeffnen(&echt.join("fehlt.json"), ich())), 2);
        assert_eq!(code(oeffnen(&w.0.join("fehlt/start.json"), ich())), 2);
        assert_eq!(code(oeffnen(Path::new("/"), ich())), 2);
        // a file where the folder should be: `O_DIRECTORY` refuses it at the open ("nicht lesbar"), the file is never opened
        assert_eq!(code(oeffnen(&d.join("start.json"), ich())), 2);
        // a folder, a part ..: unsafe
        assert_eq!(code(oeffnen(&echt.join("unten"), ich())), CODE);
        assert_eq!(
            code(oeffnen(&echt.join("unten/../start.json"), ich())),
            CODE
        );
    }

    #[test]
    fn tausch_nach_der_pruefung_liest_die_gepruefte_datei() {
        let w = Wegwerf::neu("tausch");
        let d = Wegwerf::datei(&w.0, 0o600);
        let mut o = oeffnen(&d, ich()).expect("open");
        // the file at the path is replaced after the check: the service reads the checked file
        let neu = w.0.join("neu.json");
        fs::write(&neu, b"GETAUSCHT").expect("file");
        fs::rename(&neu, &d).expect("rename");
        let mut roh = Vec::new();
        o.datei.read_to_end(&mut roh).expect("read");
        assert_eq!(roh, b"{}");
        // the folder is replaced between the open and the comparison: seen as a swap
        let o2 = w.ordner("o2", 0o700);
        Wegwerf::datei(&o2, 0o600);
        let fd = rustix::fs::open(
            &o2,
            rustix::fs::OFlags::RDONLY | rustix::fs::OFlags::DIRECTORY,
            rustix::fs::Mode::empty(),
        )
        .expect("folder");
        fs::rename(&o2, w.0.join("o2-alt")).expect("rename");
        w.ordner("o2", 0o700);
        let ost = rustix::fs::fstat(&fd).expect("fstat");
        assert_eq!(
            super::ordner_gleich(&o2, &ost).map_err(|f| f.code),
            Err(CODE),
            "swapped folder"
        );
        let alt_fd = rustix::fs::open(
            w.0.join("o2-alt"),
            rustix::fs::OFlags::RDONLY,
            rustix::fs::Mode::empty(),
        )
        .expect("old");
        let alt = rustix::fs::fstat(&alt_fd).expect("fstat");
        assert_eq!(
            super::ordner_gleich(&w.0.join("o2-alt"), &alt).map_err(|f| f.code),
            Ok(())
        );
    }
}
