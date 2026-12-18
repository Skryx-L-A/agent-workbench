use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::*;

/// A host of plain entries; a name not listed is missing. The folders of `unlesbar` cannot be listed.
#[derive(Default)]
struct Baum {
    eintraege: BTreeMap<PathBuf, WirtArt>,
    unlesbar: Vec<PathBuf>,
}

impl Baum {
    fn mit(mut self, pfad: &str, art: WirtArt) -> Baum {
        self.eintraege.insert(PathBuf::from(pfad), art);
        self
    }

    fn ohne_liste(mut self, ordner: &str) -> Baum {
        self.unlesbar.push(PathBuf::from(ordner));
        self
    }
}

impl Wirt for Baum {
    fn art(&mut self, pfad: &Path) -> WirtArt {
        self.eintraege.get(pfad).cloned().unwrap_or(WirtArt::Fehlt)
    }

    fn datei(&mut self, pfad: &Path) -> Option<bool> {
        match self.art(pfad) {
            WirtArt::Unklar => None,
            a => Some(a == WirtArt::Datei),
        }
    }

    fn verweise(&mut self, ordner: &Path) -> Option<Vec<OsString>> {
        if self.unlesbar.iter().any(|u| u == ordner) {
            return None;
        }
        Some(
            self.eintraege
                .iter()
                .filter(|(p, a)| p.parent() == Some(ordner) && matches!(a, WirtArt::Verweis(_)))
                .filter_map(|(p, _)| p.file_name().map(ToOwned::to_owned))
                .collect(),
        )
    }
}

fn verweis(text: &str) -> WirtArt {
    WirtArt::Verweis(PathBuf::from(text))
}

fn w(teile: &[&str]) -> Vec<String> {
    teile.iter().map(|t| (*t).to_owned()).collect()
}

/// The shape of a profile: `/usr` and two tool folders read-only, the home a tmpfs with a program folder in it, the state
/// folder bound writable with a read-only tmpfs below it, the working folder writable, then the read-only end.
fn kopf() -> Vec<String> {
    w(&[
        "--unshare-user",
        "--ro-bind",
        "/usr",
        "/usr",
        "--symlink",
        "usr/bin",
        "/bin",
        "--proc",
        "/proc",
        "--dev",
        "/dev",
        "--size",
        "1",
        "--perms",
        "0700",
        "--tmpfs",
        "/tmp",
        "--tmpfs",
        "/run",
        "--perms",
        "0700",
        "--dir",
        "/run/user",
        "--tmpfs",
        "/home/u",
        "--ro-bind",
        "/home/u/.local/bin",
        "/home/u/.local/bin",
        "--ro-bind",
        "/opt/w",
        "/opt/w",
        "--ro-bind",
        "/opt/v",
        "/opt/v",
        "--bind",
        "/var/z/s-1",
        "/home/u/.pi",
        "--perms",
        "0500",
        "--tmpfs",
        "/home/u/.pi/agent/bin",
        "--remount-ro",
        "/home/u/.pi/agent/bin",
        "--bind",
        "/srv/a",
        "/srv/a",
        "--remount-ro",
        "/dev",
        "--remount-ro",
        "/run",
        "--remount-ro",
        "/",
        "--setenv",
        "PATH",
        "/usr/bin",
        "--",
        "/usr/bin/sh",
    ])
}

fn wirt() -> Baum {
    Baum::default()
        .mit("/usr/bin", WirtArt::Ordner)
        .mit("/usr/bin/bash", WirtArt::Datei)
        .mit("/usr/bin/sh", verweis("bash"))
        .mit("/usr/bin/git", WirtArt::Datei)
        .mit("/usr/lib", WirtArt::Ordner)
        .mit("/home/u/.local/bin", WirtArt::Ordner)
        .mit("/opt/w/bin", WirtArt::Ordner)
        .mit("/opt/w/bin/git", WirtArt::Datei)
        .mit("/opt/w/bin/tool", verweis("/srv/a/x"))
        .mit("/opt/v/bin", WirtArt::Ordner)
        .mit("/opt/v/bin/git", WirtArt::Datei)
        .mit("/opt/v/bin/gut", verweis("../../../usr/bin/bash"))
        .mit("/opt/v/bin/weg", verweis("/opt/nichts/x"))
        .mit("/opt/v/schleife", verweis("schleife"))
        .mit("/opt/v/ring", verweis("/opt/v/ring"))
        .mit("/var/z/s-1/agent", WirtArt::Ordner)
        .mit("/srv/a", WirtArt::Ordner)
}

fn p(t: &str) -> PathBuf {
    PathBuf::from(t)
}

#[test]
fn die_sicht_kennt_einbindungen_verweise_und_das_nur_lesende_ende() {
    let s = Sicht::aus(&kopf());
    let mut h = wirt();
    // the link of the profile and the link of the host: `/bin/sh` is `/usr/bin/bash`, read-only, its source the same path
    assert_eq!(
        s.aufloesen(&p("/bin/sh"), &mut h),
        Ok(Ziel {
            pfad: p("/usr/bin/bash"),
            quelle: Some(p("/usr/bin/bash")),
            art: Art::Datei,
            schreibbar: false,
        })
    );
    // a relative link with `..` leads back into `/usr`
    assert_eq!(
        s.aufloesen(&p("/opt/v/bin/gut"), &mut h).map(|z| z.pfad),
        Ok(p("/usr/bin/bash"))
    );
    // a missing place below the read-only root: nothing can come
    assert_eq!(
        s.aufloesen(&p("/opt/nichts/bin"), &mut h),
        Ok(Ziel {
            pfad: p("/opt/nichts"),
            quelle: None,
            art: Art::Fehlt,
            schreibbar: false,
        })
    );
    // a folder `bwrap` makes for a mount below it
    assert_eq!(
        s.aufloesen(&p("/run/user"), &mut h).map(|z| z.art),
        Ok(Art::Ordner)
    );
    // the working folder is a writable mount point; its content is writable
    assert_eq!(
        s.aufloesen(&p("/srv/a"), &mut h).map(|z| z.schreibbar),
        Ok(true)
    );
    // the tmpfs below the state folder is read-only after its remount
    assert_eq!(
        s.aufloesen(&p("/home/u/.pi/agent/bin"), &mut h),
        Err(p("/home/u/.pi/agent"))
    );
    // `/run` and the root are read-only at the end, `/tmp` and the home stay writable
    assert!(!s.deckend(&p("/run/x")).schreibbar);
    assert!(!s.deckend(&p("/opt")).schreibbar);
    assert!(s.deckend(&p("/tmp/x")).schreibbar);
    assert!(s.deckend(&p("/home/u/x")).schreibbar);
    // the words after `--` and the values of `--setenv` are no mounts
    assert!(s.einhaengepunkt(&p("/usr/bin/sh")).is_none());
}

#[test]
fn ein_teil_im_schreibbaren_ort_ist_tauschbar() {
    let s = Sicht::aus(&kopf());
    let mut h = wirt();
    // the program folder below the home: `.local` lies in the writable home and is no mount point
    assert_eq!(
        s.aufloesen(&p("/home/u/.local/bin"), &mut h),
        Err(p("/home/u/.local"))
    );
    // a missing place in `/tmp` could be made by the session
    assert_eq!(s.aufloesen(&p("/tmp/bin"), &mut h), Err(p("/tmp/bin")));
    // a link out of a read-only folder into the working folder
    assert_eq!(
        s.aufloesen(&p("/opt/w/bin/tool"), &mut h),
        Err(p("/srv/a/x"))
    );
    // a mount point itself cannot be renamed: the home and the working folder are no error on the way
    assert!(s.aufloesen(&p("/home/u"), &mut h).is_ok());
    assert!(s.aufloesen(&p("/srv/a"), &mut h).is_ok());
}

#[test]
fn zu_viele_verweise_enden_die_pruefung() {
    let s = Sicht::aus(&kopf());
    let mut h = wirt();
    assert_eq!(
        s.aufloesen(&p("/opt/v/schleife"), &mut h),
        Err(p("/opt/v/schleife"))
    );
    assert_eq!(
        s.aufloesen(&p("/opt/v/ring"), &mut h),
        Err(p("/opt/v/ring"))
    );
}

#[test]
fn eine_spaetere_einbindung_verdeckt_die_frueheren_darunter() {
    let s = Sicht::aus(&w(&[
        "--ro-bind",
        "/q",
        "/x/y",
        "--symlink",
        "/usr",
        "/x/l",
        "--dir",
        "/x/d",
        "--tmpfs",
        "/x",
        "--remount-ro",
        "/x",
        "--remount-ro",
        "/",
    ]));
    let mut h = Baum::default().mit("/q", WirtArt::Ordner);
    for weg in ["/x/y", "/x/l", "/x/d"] {
        assert_eq!(
            s.aufloesen(&p(weg), &mut h).map(|z| z.art),
            Ok(Art::Fehlt),
            "{weg}"
        );
    }
    // a remount of a place that is no mount point changes nothing
    let s = Sicht::aus(&w(&["--tmpfs", "/t", "--remount-ro", "/t/u"]));
    assert!(s.deckend(&p("/t/u")).schreibbar);
}

/// A writable bind takes its source and its place, and the word after them is the next option: a read-only bind below it
/// stays read-only, the writable place stays writable.
#[test]
fn eine_schreibbare_einbindung_nimmt_quelle_und_ziel() {
    // the bind stands first: a wrong step over its words goes below the start of the list
    let s = Sicht::aus(&w(&[
        "--bind",
        "/q",
        "/x",
        "--ro-bind",
        "/usr",
        "/usr",
        "--ro-bind",
        "/a",
        "/x/r",
        "--remount-ro",
        "/",
    ]));
    assert!(s.deckend(&p("/x")).schreibbar);
    assert!(!s.deckend(&p("/x/r")).schreibbar);
    assert!(!s.deckend(&p("/usr")).schreibbar);
}

/// Each option of the profile takes exactly its own words: put first, the read-only bind after it is still read as one.
#[test]
fn jede_option_nimmt_genau_ihre_woerter() {
    for erste in [
        &["--ro-bind", "/q", "/e"][..],
        &["--ro-bind-data", "6", "/e"],
        &["--bind-data", "6", "/e"],
        &["--file", "6", "/e"],
        &["--tmpfs", "/e"],
        &["--dev", "/e"],
        &["--symlink", "/usr", "/e"],
        &["--dir", "/e"],
        &["--remount-ro", "/e"],
    ] {
        let mut k = w(erste);
        k.extend(w(&[
            "--bind",
            "/q",
            "/x",
            "--ro-bind",
            "/a",
            "/x/r",
            "--remount-ro",
            "/",
        ]));
        let s = Sicht::aus(&k);
        assert!(s.deckend(&p("/x")).schreibbar, "{erste:?}");
        assert!(!s.deckend(&p("/x/r")).schreibbar, "{erste:?}");
    }
    // the same option at place 4, after the writable bind and a word without values: a step that is too long skips the
    // read-only bind below the writable place
    for erste in [
        &["--ro-bind", "/q", "/e"][..],
        &["--ro-bind-data", "6", "/e"],
        &["--bind-data", "6", "/e"],
        &["--file", "6", "/e"],
        &["--tmpfs", "/e"],
        &["--dev", "/e"],
        &["--symlink", "/usr", "/e"],
        &["--dir", "/e"],
        &["--remount-ro", "/e"],
    ] {
        let mut k = w(&["--bind", "/q", "/x", "--unshare-user"]);
        k.extend(w(erste));
        k.extend(w(&["--ro-bind", "/a", "/x/r", "--remount-ro", "/"]));
        let s = Sicht::aus(&k);
        assert!(s.deckend(&p("/x")).schreibbar, "{erste:?}");
        assert!(!s.deckend(&p("/x/r")).schreibbar, "{erste:?}");
    }
    // an option with one value never reads its value as an option again: the value `--remount-ro` with `/x` after it
    // leaves the writable bind at `/x` writable
    for erste in ["--tmpfs", "--dev", "--dir", "--remount-ro"] {
        let k = w(&["--bind", "/q", "/x", erste, "--remount-ro", "/x"]);
        assert!(Sicht::aus(&k).deckend(&p("/x")).schreibbar, "{erste}");
    }
    // each option without a place (`WERTE`, one or two values) skips its values, first in the list and after the
    // writable bind: `--remount-ro /x` after it is never read as an option
    for (option, n) in WERTE {
        assert!((1..=2).contains(&n), "{option}");
        for vorn in [&[][..], &["--bind", "/q", "/x"]] {
            let mut k = w(vorn);
            k.push(option.to_owned());
            k.extend(w(&["--remount-ro", "/x"]));
            assert!(Sicht::aus(&k).deckend(&p("/x")).schreibbar, "{option}");
        }
    }
}

/// A chain of exactly [`VERWEISE_MAX`] links resolves; one link more ends at the part where the limit is passed.
#[test]
fn hoechstens_verweise_max_verweise_werden_verfolgt() {
    let mut k = w(&["--ro-bind", "/usr", "/usr"]);
    // /l0 -> /l1 -> ... -> /l39 -> /usr: 40 links from /l0, 41 from /m
    for n in 0..VERWEISE_MAX {
        let ziel = if n + 1 == VERWEISE_MAX {
            "/usr".to_owned()
        } else {
            format!("/l{}", n + 1)
        };
        k.extend(["--symlink".to_owned(), ziel, format!("/l{n}")]);
    }
    k.extend(w(&["--symlink", "/l0", "/m", "--remount-ro", "/"]));
    let s = Sicht::aus(&k);
    let mut h = Baum::default().mit("/usr", WirtArt::Ordner);
    assert_eq!(
        s.aufloesen(&p("/l0"), &mut h).map(|z| (z.pfad, z.art)),
        Ok((p("/usr"), Art::Ordner))
    );
    // from /m the 41st link is /l39
    assert_eq!(s.aufloesen(&p("/m"), &mut h).map(|z| z.art), Err(p("/l39")));
}

#[test]
fn path_nur_lesend_mit_git() {
    let s = Sicht::aus(&kopf());
    let mut h = wirt();
    assert_eq!(
        pruefen(&s, "/usr/bin:/bin:/opt/v/bin:/opt/nichts", &mut h),
        Ok(vec![
            (p("/usr/bin/git"), Some(p("/usr/bin/git"))),
            (p("/usr/bin/git"), Some(p("/usr/bin/git"))),
            (p("/opt/v/bin/git"), Some(p("/opt/v/bin/git"))),
        ])
    );
    // a dangling link in a read-only folder that leads to a missing place below the read-only root is stable
    assert!(pruefen(&s, "/opt/v/bin", &mut h).is_ok());
}

#[test]
fn path_mit_schreibbarem_oder_tauschbarem_ordner_endet() {
    let s = Sicht::aus(&kopf());
    for (pfad, nennt) in [
        ("/usr/bin:/srv/a", "/srv/a"),
        ("/home/u/.local/bin:/usr/bin", "/home/u/.local/bin"),
        ("/home/u/.pi/agent/bin:/usr/bin", "/home/u/.pi/agent/bin"),
        ("/tmp/bin", "/tmp/bin"),
        ("/opt/w/bin", "/opt/w/bin/tool"),
        ("/usr/bin:", ""),
        ("bin", "bin"),
        // the first link of the folder in the order of the listing
        ("/opt/v", "/opt/v/ring"),
    ] {
        let mut h = wirt();
        assert_eq!(
            pruefen(&s, pfad, &mut h),
            Err(Fehler::PathSchreibbar(p(nennt))),
            "{pfad}"
        );
    }
}

#[test]
fn ein_ordner_der_kein_ordner_ist_wird_uebergangen() {
    let s = Sicht::aus(&kopf());
    let mut h = wirt();
    // `/usr/bin/bash` in `PATH` is a file: nothing can be found in it
    assert_eq!(pruefen(&s, "/usr/bin/bash", &mut h), Ok(Vec::new()));
}

#[test]
fn werte_der_optionen_sind_keine_optionen_und_daten_sind_dateien() {
    let s = Sicht::aus(&w(&[
        "--tmpfs",
        "/h",
        "--setenv",
        "X",
        "--ro-bind",
        "/h/a",
        "/h/a",
        "--perms",
        "--tmpfs",
        "--remount-ro",
        "/",
    ]));
    assert!(s.einhaengepunkt(&p("/h/a")).is_none());
    assert!(s.einhaengepunkt(&p("/h")).is_some());
    assert!(!s.deckend(&p("/x")).schreibbar);
    let s = Sicht::aus(&w(&[
        "--ro-bind",
        "/usr",
        "/usr",
        "--ro-bind-data",
        "3",
        "/usr/bin/git",
        "--remount-ro",
        "/",
    ]));
    let mut h = wirt();
    assert_eq!(
        s.aufloesen(&p("/usr/bin/git"), &mut h),
        Ok(Ziel {
            pfad: p("/usr/bin/git"),
            quelle: None,
            art: Art::Datei,
            schreibbar: false,
        })
    );
    // a bind of a host file is a file, of a host folder a folder
    let s = Sicht::aus(&w(&[
        "--ro-bind",
        "/usr/bin/bash",
        "/w/sh",
        "--ro-bind",
        "/opt/v/bin",
        "/w/b",
        "--remount-ro",
        "/",
    ]));
    assert_eq!(
        s.aufloesen(&p("/w/sh"), &mut h).map(|z| z.art),
        Ok(Art::Datei)
    );
    assert_eq!(
        s.aufloesen(&p("/w/b"), &mut h).map(|z| z.art),
        Ok(Art::Ordner)
    );
}

#[test]
fn shells_im_path_mit_ihrem_echten_ort() {
    let s = Sicht::aus(&kopf());
    let mut h = wirt()
        .mit("/opt/v/bin/bash", WirtArt::Datei)
        .mit("/opt/w/bin/sh", verweis("/usr/bin/bash"));
    assert_eq!(
        shells(
            &s,
            "/usr/bin:/bin:/opt/v/bin:/opt/w/bin:/opt/nichts",
            &mut h
        ),
        Ok(vec![
            p("/usr/bin/bash"),
            p("/usr/bin/bash"),
            p("/usr/bin/bash"),
            p("/usr/bin/bash"),
            p("/opt/v/bin/bash"),
            p("/usr/bin/bash"),
        ])
    );
    assert_eq!(
        shells(&s, "/usr/bin:bin", &mut h),
        Err(Fehler::PathSchreibbar(p("bin")))
    );
    assert_eq!(
        shells(&s, "/tmp", &mut h),
        Err(Fehler::PathSchreibbar(p("/tmp/bash")))
    );
}

/// The real host: a missing name is missing; a name that exists or cannot be read counts as a file, so a name below a
/// file (`ENOTDIR`, not `ENOENT`) is never taken as missing.
#[cfg(unix)]
#[test]
fn der_echte_wirt_nimmt_nur_einen_fehlenden_namen_als_fehlend() {
    let o = std::env::temp_dir().join(format!("einschluss-echt-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&o);
    std::fs::create_dir_all(&o).expect("folder");
    let datei = o.join("datei");
    std::fs::write(&datei, b"x").expect("file");
    std::os::unix::fs::symlink("datei", o.join("link")).expect("link");
    let mut e = Echt;
    assert_eq!(e.art(&o), WirtArt::Ordner);
    assert_eq!(e.art(&datei), WirtArt::Datei);
    assert_eq!(e.art(&o.join("link")), verweis("datei"));
    assert_eq!(e.art(&o.join("fehlt")), WirtArt::Fehlt);
    assert_eq!(e.art(&datei.join("darunter")), WirtArt::Datei);
    // a file through its link is a file; a folder or a missing name is not
    assert_eq!(e.datei(&datei), Some(true));
    assert_eq!(e.datei(&o.join("link")), Some(true));
    assert_eq!(e.datei(&o), Some(false));
    assert_eq!(e.datei(&o.join("fehlt")), Some(false));
    // the links of a folder by name, only the links
    assert_eq!(e.verweise(&o), Some(vec![OsString::from("link")]));
    assert_eq!(e.verweise(&o.join("fehlt")), Some(Vec::new()));
    std::fs::remove_dir_all(&o).expect("clean");
}

/// Sets the mode of `pfad`.
#[cfg(unix)]
fn modus(pfad: &Path, m: u32) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(pfad, std::fs::Permissions::from_mode(m)).expect("mode");
}

/// The real host fails closed (review of the orchestrator, 15.12.2026): a folder that can be searched but not read
/// (`0100`) has no list of links (`None`), and a name in a folder that cannot be searched (`0600`) is unclear, as its
/// source for a bind. Counter probe: the same folders readable. Needs an account without `CAP_DAC_READ_SEARCH`.
#[cfg(unix)]
#[test]
fn der_echte_wirt_meldet_was_er_nicht_lesen_kann() {
    let o = std::env::temp_dir().join(format!("einschluss-unlesbar-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&o);
    let bin = o.join("bin");
    let zu = o.join("zu");
    std::fs::create_dir_all(&bin).expect("folder");
    std::fs::create_dir_all(&zu).expect("folder");
    std::os::unix::fs::symlink("/nirgends/sh", bin.join("sh")).expect("link");
    std::fs::write(zu.join("x"), b"x").expect("file");
    let mut e = Echt;
    modus(&bin, 0o100);
    modus(&zu, 0o600);
    let verweise = e.verweise(&bin);
    let art = e.art(&zu.join("x"));
    let datei = e.datei(&zu.join("x"));
    let durch = e.art(&bin.join("sh"));
    modus(&bin, 0o700);
    modus(&zu, 0o700);
    assert_eq!(verweise, None);
    assert_eq!(art, WirtArt::Unklar);
    assert_eq!(datei, None);
    // searchable is enough for `lstat` and `readlink`
    assert_eq!(durch, verweis("/nirgends/sh"));
    assert_eq!(e.verweise(&bin), Some(vec![OsString::from("sh")]));
    assert_eq!(e.art(&zu.join("x")), WirtArt::Datei);
    assert_eq!(e.datei(&zu.join("x")), Some(true));
    std::fs::remove_dir_all(&o).expect("clean");
}

/// The case of the orchestrator (15.12.2026, hergeleitet before): a folder of `PATH`, bound read-only, that can be
/// searched but not read (`0100`) ends the start with the folder named, whatever its links; alt: its list was empty and
/// no link in it was checked, so a link `bash` into a writable place passed. Counter probe: the same folder readable
/// passes with a link to a missing place and ends with the link named when it leads into the writable place.
#[cfg(unix)]
#[test]
fn ein_ordner_im_path_den_der_starter_nicht_lesen_kann_endet_den_start() {
    let o = std::env::temp_dir().join(format!("einschluss-pathzu-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&o);
    std::fs::create_dir_all(&o).expect("folder");
    std::os::unix::fs::symlink("/nirgends/sh", o.join("sh")).expect("link");
    let text = o.to_str().expect("text").to_owned();
    let s = Sicht::aus(&w(&[
        "--ro-bind",
        &text,
        &text,
        "--tmpfs",
        "/schreib",
        "--remount-ro",
        "/",
    ]));
    let mut e = Echt;
    let mut sehen = |m: u32| {
        modus(&o, m);
        let r = pruefen(&s, &text, &mut e);
        modus(&o, 0o700);
        r
    };
    assert_eq!(sehen(0o100), Err(Fehler::PathSchreibbar(o.clone())));
    assert_eq!(sehen(0o500), Ok(Vec::new()));
    std::os::unix::fs::symlink("/schreib/bash", o.join("bash")).expect("link");
    assert_eq!(sehen(0o100), Err(Fehler::PathSchreibbar(o.clone())));
    assert_eq!(sehen(0o500), Err(Fehler::PathSchreibbar(o.join("bash"))));
    std::fs::remove_dir_all(&o).expect("clean");
}

/// A folder the host cannot list, a part it cannot read and a bind source it cannot read each end the check (fail
/// closed); alt: the list was empty, the part counted as a file, the source as a folder. Counter probes: the same
/// without the fault.
#[test]
fn was_der_wirt_nicht_lesen_kann_endet_die_pruefung() {
    let s = Sicht::aus(&kopf());
    let mut h = wirt().ohne_liste("/opt/v/bin");
    assert_eq!(
        pruefen(&s, "/opt/v/bin", &mut h),
        Err(Fehler::PathSchreibbar(p("/opt/v/bin")))
    );
    assert_eq!(
        pruefen(&s, "/opt/v/bin", &mut wirt()),
        Ok(vec![(p("/opt/v/bin/git"), Some(p("/opt/v/bin/git")))])
    );
    // a part that cannot be read: before, it counted as a file and the folder was passed over
    let mut h = wirt().mit("/opt/v/bin", WirtArt::Unklar);
    assert_eq!(
        s.aufloesen(&p("/opt/v/bin/x"), &mut h),
        Err(p("/opt/v/bin"))
    );
    assert_eq!(
        pruefen(&s, "/opt/v/bin", &mut h),
        Err(Fehler::PathSchreibbar(p("/opt/v/bin")))
    );
    assert_eq!(
        shells(&s, "/opt/v/bin", &mut h),
        Err(Fehler::PathSchreibbar(p("/opt/v/bin/bash")))
    );
    assert_eq!(shells(&s, "/opt/v/bin", &mut wirt()), Ok(Vec::new()));
    // a link of a listed folder that cannot be read
    let mut h = wirt()
        .mit("/opt/v/bin/zu", verweis("/opt/v/q/x"))
        .mit("/opt/v/q", WirtArt::Unklar);
    assert_eq!(
        pruefen(&s, "/opt/v/bin", &mut h),
        Err(Fehler::PathSchreibbar(p("/opt/v/bin/zu")))
    );
    // the source of a bind that cannot be read
    let s = Sicht::aus(&w(&["--ro-bind", "/q", "/w", "--remount-ro", "/"]));
    let mut h = Baum::default().mit("/q", WirtArt::Unklar);
    assert_eq!(s.aufloesen(&p("/w"), &mut h), Err(p("/w")));
    let mut h = Baum::default().mit("/q", WirtArt::Ordner);
    assert_eq!(
        s.aufloesen(&p("/w"), &mut h).map(|z| z.art),
        Ok(Art::Ordner)
    );
    let mut h = Baum::default().mit("/q", WirtArt::Datei);
    assert_eq!(s.aufloesen(&p("/w"), &mut h).map(|z| z.art), Ok(Art::Datei));
}
