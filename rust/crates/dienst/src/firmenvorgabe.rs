//! The file of the Firmenvorgabe at the start (contract, Nachtrag 27.11.2026, DI-E2 point 1). The reader (path, descriptors, the
//! owner, H3 and the bound) is the crate `vorgabe-leser`, shared with "Lauf starten"; the rules of H3 and H4 stay in the crate
//! `regelebenen`. The service reads the file at the start and again after each write of the helper that it sent (DI-E2 point 3,
//! Nachtrag 16.12.2026; alt: "exactly once in a run"). Here stays the identifier of an account for the decision point.

/// DI-E2 point 1: the whole check of a path with an owner, see [`vorgabe_leser::pruefen`].
pub(crate) use vorgabe_leser::{Eigner, pruefen};

/// The owner the check expects (DI-E2 point 1): the helper user with every parent in the delivered build, the effective user without
/// the parents in the test mode. The same rule as at the start, for the reload after a write (DI-E2 point 3).
pub(crate) fn eigner(pruefmodus: bool) -> Eigner {
    if pruefmodus {
        Eigner::pruefmodus(crate::sys::euid())
    } else {
        Eigner::helfer()
    }
}

/// The identifier of the person of `konto` for the decision point (DI-L11 point 4): `uid-<uid>` from the user database
/// (`getpwnam_r`), never the name itself. Under Windows `sid-<SID in lower case>` from `LookupAccountNameW`, only for an account of
/// the kind `SidTypeUser` (`sys::konto_kennung`; decision of the orchestrator, 16.12.2026). `None` for a name the system does not
/// know: then no pseudonym and no admin (fail closed).
pub(crate) fn kennung_von(konto: &str) -> Option<String> {
    #[cfg(unix)]
    {
        if !regelebenen::vorgabe::ist_konto(konto) {
            return None;
        }
        let u = nix::unistd::User::from_name(konto).ok().flatten()?;
        Some(format!("uid-{}", u.uid.as_raw()))
    }
    #[cfg(windows)]
    {
        crate::sys::konto_kennung(konto)
    }
}

/// The parents of a folder as the reader sees them, for the tests below.
#[cfg(all(test, unix))]
mod unix {
    pub(super) use vorgabe_leser::eltern;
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
