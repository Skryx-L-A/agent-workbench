//! Tests of the data files: the judgement of a source and, on Linux, the descriptor with its content.

use super::*;
use crate::beschreibung::DATEN_MAX;

#[test]
fn a_source_is_a_plain_file_of_root_or_the_user_writable_for_no_one_else() {
    let uid = 1000;
    assert!(quelle_gut(true, 0, 0o644, uid));
    assert!(quelle_gut(true, uid, 0o600, uid));
    assert!(quelle_gut(true, uid, 0o444, uid));
    assert!(quelle_gut(true, 0, 0o100_644, uid));
    // not a plain file, another owner, writable for the group or the others
    assert!(!quelle_gut(false, 0, 0o644, uid));
    assert!(!quelle_gut(true, 1001, 0o644, uid));
    assert!(!quelle_gut(true, 0, 0o664, uid));
    assert!(!quelle_gut(true, 0, 0o646, uid));
    assert!(!quelle_gut(true, uid, 0o622, uid));
    assert_eq!(DATEN_MAX, 16_384);
}

#[test]
fn without_data_files_nothing_is_laid() {
    let gelegt = daten_legen(&[], 1000).expect("nothing to lay");
    assert!(gelegt.0.is_empty());
}

#[cfg(target_os = "linux")]
mod linux {
    use std::fs;
    use std::io::Read;
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    use super::super::eins_legen;
    use crate::fehler::Fehler;

    /// A descriptor number far above what the test runner holds: the lowest free one from there is the number itself.
    const FD: i32 = 900;

    fn ordner(name: &str) -> PathBuf {
        let o =
            std::env::temp_dir().join(format!("einschluss-daten-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&o);
        fs::create_dir_all(&o).expect("folder");
        o
    }

    fn datei(o: &std::path::Path, name: &str, inhalt: &[u8], modus: u32) -> PathBuf {
        let p = o.join(name);
        fs::write(&p, inhalt).expect("write");
        fs::set_permissions(&p, fs::Permissions::from_mode(modus)).expect("mode");
        p
    }

    fn uid() -> u32 {
        use std::os::unix::fs::MetadataExt;
        fs::metadata("/proc/self").expect("proc").uid()
    }

    #[test]
    fn the_content_stands_on_the_descriptor_at_offset_0_without_close_on_exec() {
        let o = ordner("gut");
        let p = datei(&o, "policy.json", b"{\"version\": 1}\n", 0o644);
        let mut f = eins_legen(&p, uid(), FD).expect("laid");
        assert_eq!(f.as_raw_fd(), FD);
        let flags = rustix::io::fcntl_getfd(&f).expect("flags");
        assert!(!flags.contains(rustix::io::FdFlags::CLOEXEC));
        let mut inhalt = String::new();
        f.read_to_string(&mut inhalt).expect("read");
        assert_eq!(inhalt, "{\"version\": 1}\n");
        // a file at the limit is taken, one byte more is not
        let gross = datei(&o, "gross.json", &b"x".repeat(16_384), 0o600);
        drop(f);
        let f = eins_legen(&gross, uid(), FD).expect("laid");
        assert_eq!(f.metadata().expect("meta").len(), 16_384);
        drop(f);
        let zu_gross = datei(&o, "zugross.json", &b"x".repeat(16_385), 0o600);
        assert_eq!(
            eins_legen(&zu_gross, uid(), FD).err(),
            Some(Fehler::QuelleUnbrauchbar("data file"))
        );
        let _ = fs::remove_dir_all(&o);
    }

    #[test]
    fn a_taken_number_ends_it_and_no_other_number_is_used() {
        let o = ordner("belegt");
        let p = datei(&o, "policy.json", b"{}", 0o644);
        let erst = eins_legen(&p, uid(), FD + 1).expect("laid");
        assert_eq!(
            eins_legen(&p, uid(), FD + 1).err(),
            Some(Fehler::QuelleUnbrauchbar("descriptor of a data file taken"))
        );
        drop(erst);
        assert!(eins_legen(&p, uid(), FD + 1).is_ok());
        let _ = fs::remove_dir_all(&o);
    }

    #[test]
    fn a_link_a_folder_a_missing_file_another_owner_and_a_writable_file_are_refused() {
        let o = ordner("schlecht");
        let gut = datei(&o, "gut.json", b"{}", 0o644);
        let link = o.join("link.json");
        std::os::unix::fs::symlink(&gut, &link).expect("link");
        let schreibbar = datei(&o, "schreibbar.json", b"{}", 0o664);
        let unbrauchbar = Some(Fehler::QuelleUnbrauchbar("data file"));
        for p in [link, o.clone(), o.join("fehlt.json"), schreibbar] {
            assert_eq!(
                eins_legen(&p, uid(), FD + 2).err(),
                unbrauchbar,
                "{}",
                p.display()
            );
        }
        // a file of the own user judged as the file of another one
        assert_eq!(eins_legen(&gut, uid() + 1, FD + 2).err(), unbrauchbar);
        assert!(eins_legen(&gut, uid(), FD + 2).is_ok());
        let _ = fs::remove_dir_all(&o);
    }
}
