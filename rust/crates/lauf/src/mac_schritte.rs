//! Step 6 under macOS (contract `rust/spec/macos-einschluss`, version 2, section 6.1): the checks of steps 6c and 6d before the
//! first child, in this order. Every fault ends the start with 69 `lauf.einschluss_fehlt`.
//!
//! - 6c: `/usr/bin/sandbox-exec` and the canary program of the self test are files only root can change
//!   (`einschluss::mac::programm_pruefen`); the folder of the mark the service made exists:
//!   `/private/var/db/werkbank/dienst/<uid>/merkmal/<sitzung>/` with `kennung` and `gegen`, each a regular file of mode 0400 of
//!   the person ([`merkmal_pruefen`]).
//! - 6d: the folder of the mark shows that the watcher of the service knows the run (section 8); without it 6c ended already.
//!
//! The start under the profile itself (steps 8a to 8e) is `einschluss::mac`. The steps between, 7 and 7a under macOS (the search
//! socket below the temp folder of the user, section 3.2, and the model way that reports its port, section 2.2), are not built in
//! this program; so step 6 ends after 6d with 69 for now ([`schritt_6`] answers the fault), before any
//! child and before any process of the harness.

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use crate::fehler::Fehler;

/// The folder of the service under macOS (contract `dienst`, part macOS, table of the folders).
pub const DIENST_WURZEL: &str = "/private/var/db/werkbank/dienst";

/// The folder of the mark of the session `sitzung` of the user `uid` below `wurzel`.
#[must_use]
pub fn merkmal_ordner(wurzel: &Path, uid: u32, sitzung: &str) -> PathBuf {
    wurzel.join(uid.to_string()).join("merkmal").join(sitzung)
}

/// The files of the mark: `kennung` and `gegen` are regular files (no link) of `uid` with mode exactly 0400.
///
/// # Errors
/// `lauf.einschluss_fehlt` for a missing file, a link, another kind, another owner or another mode.
pub fn merkmal_pruefen(ordner: &Path, uid: u32) -> Result<(), Fehler> {
    for name in [einschluss::mac::GEGEN_NAME, "kennung"] {
        let meta =
            std::fs::symlink_metadata(ordner.join(name)).map_err(|_| Fehler::EinschlussFehlt)?;
        if !meta.is_file() || meta.uid() != uid || meta.mode() & 0o7777 != 0o400 {
            return Err(Fehler::EinschlussFehlt);
        }
    }
    Ok(())
}

/// Steps 6c and 6d for the session `sitzung` of the user `uid`, with the folder of the service `wurzel`: the fault step 6 ends
/// with. After both the start ends at the first step under macOS that is not built (7a), with the same code; so the answer is
/// `lauf.einschluss_fehlt` always for now: at 6c, or after 6d at the missing step 7a.
#[cfg(target_os = "macos")]
#[must_use]
pub fn schritt_6(wurzel: &Path, uid: u32, sitzung: &str) -> Fehler {
    use einschluss::mac::{KANARIE_PROGRAMM, SANDBOX_EXEC, programm_pruefen};
    if programm_pruefen(SANDBOX_EXEC).is_err() || programm_pruefen(KANARIE_PROGRAMM).is_err() {
        return Fehler::EinschlussFehlt;
    }
    if let Err(f) = merkmal_pruefen(&merkmal_ordner(wurzel, uid, sitzung), uid) {
        return f;
    }
    // 6d: the folder of the mark shows the watcher. 7a under macOS is not built: no child, no harness.
    Fehler::EinschlussFehlt
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};

    use super::{DIENST_WURZEL, merkmal_ordner, merkmal_pruefen};
    use crate::fehler::Fehler;

    fn ordner(name: &str) -> PathBuf {
        let o = std::env::temp_dir().join(format!("lauf-mac-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&o);
        fs::create_dir_all(&o).expect("folder");
        o
    }

    fn datei(o: &Path, name: &str, modus: u32) {
        let p = o.join(name);
        fs::write(&p, "").expect("file");
        fs::set_permissions(&p, fs::Permissions::from_mode(modus)).expect("mode");
    }

    fn uid() -> u32 {
        rustix::process::getuid().as_raw()
    }

    #[test]
    fn the_folder_of_the_mark_lies_below_the_folder_of_the_person() {
        assert_eq!(
            merkmal_ordner(Path::new(DIENST_WURZEL), 501, "s-1"),
            Path::new("/private/var/db/werkbank/dienst/501/merkmal/s-1")
        );
    }

    #[test]
    fn the_mark_passes_with_two_own_files_of_mode_0400() {
        let o = ordner("gut");
        datei(&o, "kennung", 0o400);
        datei(&o, "gegen", 0o400);
        assert!(merkmal_pruefen(&o, uid()).is_ok());
        let _ = fs::remove_dir_all(&o);
    }

    #[test]
    fn a_missing_file_another_mode_a_link_or_another_owner_ends_the_start() {
        let o = ordner("fehlt");
        datei(&o, "kennung", 0o400);
        assert!(
            matches!(merkmal_pruefen(&o, uid()), Err(Fehler::EinschlussFehlt)),
            "gegen missing"
        );
        datei(&o, "gegen", 0o600);
        assert!(
            matches!(merkmal_pruefen(&o, uid()), Err(Fehler::EinschlussFehlt)),
            "mode 0600"
        );
        fs::set_permissions(o.join("gegen"), fs::Permissions::from_mode(0o400)).expect("mode");
        assert!(
            matches!(merkmal_pruefen(&o, uid() + 1), Err(Fehler::EinschlussFehlt)),
            "another owner"
        );
        fs::remove_file(o.join("kennung")).expect("remove");
        std::os::unix::fs::symlink(o.join("gegen"), o.join("kennung")).expect("link");
        assert!(
            matches!(merkmal_pruefen(&o, uid()), Err(Fehler::EinschlussFehlt)),
            "a link"
        );
        let _ = fs::remove_dir_all(&o);
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn step_6_without_the_folder_of_the_mark_ends_with_69() {
        let o = ordner("leer");
        let f = super::schritt_6(&o, uid(), "s-1");
        assert!(matches!(f, Fehler::EinschlussFehlt));
        let _ = fs::remove_dir_all(&o);
    }
}
