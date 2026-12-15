//! Tests of the Unix platform: the pure rules, and the measurements and files in a folder of the test with the own uid
//! in the role of root ([`Orte::unter`]).

#![allow(
    clippy::many_single_char_names,
    reason = "short names for the paths, streams and answers of one test"
)]

use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use super::{
    Orte, Unix, admin_mitglied, entfernen, konto_art, kopieren, lies_datei, messen, name_ok,
    name_von_uid, oeffnen, ordner_sichern, rechte_aus, regulaer, schreibe_atomar, starte,
    uid_von_name, umgebung_text, vorfahr_ok, vorfahren_ok, zufall_hex,
};
use crate::orte::{self, System, Wert};
use crate::rechte::{Konten, KontoArt, root_eigen};
use crate::stamm::Ablage;

/// A folder of the test under the temp folder; removed at the end.
pub(crate) struct Ordner(pub(crate) PathBuf);

impl Ordner {
    pub(crate) fn neu(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("anker-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir(&p).expect("folder");
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).expect("mode");
        Ordner(p)
    }
}

impl Drop for Ordner {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(crate) fn eigene_uid() -> u32 {
    rustix::process::geteuid().as_raw()
}

fn modus(p: &Path, m: u32) {
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(m)).expect("mode");
}

/// Sets a mode on `pfad` that takes the rights of the own account away and puts the mode that was there back at the
/// end, also when the test panics in between: a folder of mode 0500 or 0000 would stay under the temp folder, and
/// [`Ordner`] could not remove it. A mode that cannot be put back is only reported, so a second panic cannot hide the
/// first.
pub(crate) struct ModusBis {
    pfad: PathBuf,
    alt: u32,
}

impl ModusBis {
    pub(crate) fn setzen(pfad: &Path, neu: u32) -> Self {
        let alt = std::fs::metadata(pfad).expect("mode").permissions().mode() & 0o7777;
        modus(pfad, neu);
        ModusBis {
            pfad: pfad.to_owned(),
            alt,
        }
    }
}

impl Drop for ModusBis {
    #[allow(
        clippy::print_stderr,
        reason = "the report of a mode that cannot be put back, in a test"
    )]
    fn drop(&mut self) {
        if let Err(f) =
            std::fs::set_permissions(&self.pfad, std::fs::Permissions::from_mode(self.alt))
        {
            eprintln!("mode of {} not put back: {f}", self.pfad.display());
        }
    }
}

#[test]
fn kinds_of_accounts() {
    assert_eq!(konto_art(Some(0), 0, false), KontoArt::Root);
    assert_eq!(konto_art(Some(0), 0, true), KontoArt::Root);
    assert_eq!(konto_art(Some(7), 7, false), KontoArt::Root);
    assert_eq!(konto_art(Some(501), 0, true), KontoArt::Person);
    assert_eq!(konto_art(Some(501), 0, false), KontoArt::Andere);
    assert_eq!(konto_art(None, 0, true), KontoArt::Andere);
    assert_eq!(konto_art(None, 0, false), KontoArt::Andere);
}

/// Free for a role of the root file: an entry of the user database that is another account. Unknown names, names of the
/// form `uid:<n>`, root and every listed member of an admin group are not free.
#[test]
fn free_accounts_for_the_root_file() {
    let u = Unix { orte: Orte::fest() };
    assert!(!u.frei("kein-konto-dieses-namens"));
    // unknown, yet "another account" for the rights (the stricter choice there)
    assert_eq!(u.art("kein-konto-dieses-namens"), KontoArt::Andere);
    assert!(!u.frei("uid:4000000123"));
    assert!(!u.frei("root"));
    assert!(u.frei("nobody"));
    for g in super::ADMIN_GRUPPEN {
        let Some(gruppe) = nix::unistd::Group::from_name(g).ok().flatten() else {
            continue;
        };
        for m in &gruppe.mem {
            assert!(!u.frei(m), "{g}: {m}");
        }
    }
}

#[test]
fn names_and_uids() {
    assert_eq!(name_von_uid(0), "root");
    assert_eq!(uid_von_name("root"), Some(0));
    assert_eq!(uid_von_name("uid:42"), Some(42));
    assert_eq!(uid_von_name("uid:x"), None);
    assert_eq!(uid_von_name("kein-konto-dieses-namens"), None);
    let ich = eigene_uid();
    assert_eq!(uid_von_name(&name_von_uid(ich)), Some(ich));
    // a uid without an entry keeps its number
    assert_eq!(name_von_uid(4_000_000_123), "uid:4000000123");
    assert!(!admin_mitglied("kein-konto-dieses-namens"));
    // every listed member of an admin group of this machine is a member, also when its primary group is another one
    // (the machines of the build list one: macOS `admin`, the Linux build host `wheel`; elsewhere this part checks nothing)
    for g in super::ADMIN_GRUPPEN {
        let Some(gruppe) = nix::unistd::Group::from_name(g).ok().flatten() else {
            continue;
        };
        for m in &gruppe.mem {
            assert!(admin_mitglied(m), "{g}: {m}");
        }
    }
    let u = Unix { orte: Orte::fest() };
    assert_eq!(u.art("root"), KontoArt::Root);
    assert_eq!(u.art("uid:0"), KontoArt::Root);
    assert_eq!(u.art("kein-konto-dieses-namens"), KontoArt::Andere);
    assert_eq!(u.art("gruppe:0"), KontoArt::Andere);
    assert_eq!(u.art("alle"), KontoArt::Andere);
}

#[test]
fn rights_from_the_mode() {
    let r = rechte_aus("root".into(), 0, 0o644, false, true);
    assert_eq!(r.schreibbar, ["root"]);
    assert_eq!(r.lesbar, ["root", "gruppe:0", "alle"]);
    let r = rechte_aus("a".into(), 5, 0o700, false, true);
    assert_eq!((r.schreibbar.len(), r.lesbar.len()), (1, 1));
    let r = rechte_aus("a".into(), 5, 0o620, true, false);
    assert_eq!(r.schreibbar, ["a", "gruppe:5"]);
    assert_eq!(r.lesbar, ["a", "gruppe:5"]);
    assert!(r.verweis && !r.vorfahren_ok);
    let r = rechte_aus("a".into(), 5, 0o602, false, true);
    assert_eq!(r.schreibbar, ["a", "alle"]);
    assert_eq!(r.lesbar, ["a", "alle"]);
    // only execute for group or others still counts as reading (a folder can be passed)
    let r = rechte_aus("a".into(), 5, 0o711, false, true);
    assert_eq!(r.schreibbar, ["a"]);
    assert_eq!(r.lesbar, ["a", "gruppe:5", "alle"]);
    let r = rechte_aus("a".into(), 5, 0o704, false, true);
    assert_eq!(r.lesbar, ["a", "alle"]);
    let r = rechte_aus("a".into(), 5, 0o740, false, true);
    assert_eq!(r.lesbar, ["a", "gruppe:5"]);
}

#[test]
fn rule_of_an_ancestor() {
    let dir = 0o040_000;
    assert!(vorfahr_ok(dir | 0o755, 0, 0));
    assert!(vorfahr_ok(dir | 0o700, 9, 9));
    assert!(!vorfahr_ok(dir | 0o755, 9, 0));
    assert!(!vorfahr_ok(dir | 0o775, 0, 0));
    assert!(!vorfahr_ok(dir | 0o757, 0, 0));
    assert!(!vorfahr_ok(0o120_000 | 0o755, 0, 0));
    assert!(!vorfahr_ok(0o100_000 | 0o755, 0, 0));
}

#[test]
fn places_under_a_root() {
    let o = Orte::unter(Path::new("/w"), 7);
    assert_eq!(o.pfad("/etc/x"), PathBuf::from("/w/etc/x"));
    assert_eq!(o.datei("/a/b", "c"), PathBuf::from("/w/a/b/c"));
    assert_eq!(o.root_uid(), 7);
    let v: Vec<&Path> = o.vorfahren(Path::new("/w/a/b/c")).collect();
    assert_eq!(v, [Path::new("/w/a/b"), Path::new("/w/a"), Path::new("/w")]);
    let f = Orte::fest();
    assert_eq!(f.pfad("/etc/x"), PathBuf::from("/etc/x"));
    assert_eq!(f.root_uid(), 0);
    let v: Vec<&Path> = f.vorfahren(Path::new("/a/b")).collect();
    assert_eq!(v, [Path::new("/a"), Path::new("/")]);
    assert_eq!(
        f.system(),
        if cfg!(target_os = "macos") {
            System::Macos
        } else {
            System::Linux
        }
    );
}

#[test]
fn measured_rights_and_ancestors() {
    let t = Ordner::neu("messen");
    let o = Orte::unter(&t.0, eigene_uid());
    let d = t.0.join("a/b");
    std::fs::create_dir_all(&d).expect("folders");
    modus(&t.0.join("a"), 0o755);
    modus(&d, 0o755);
    let f = d.join("f");
    std::fs::write(&f, b"x").expect("file");
    modus(&f, 0o644);
    let r = messen(&o, &f).expect("measured");
    assert_eq!(r.besitzer, name_von_uid(eigene_uid()));
    assert!(r.vorfahren_ok && !r.verweis);
    assert!(root_eigen(&r, &Unix { orte: o.clone() }));
    // a folder writable for the group breaks every path below it
    modus(&t.0.join("a"), 0o775);
    assert!(!vorfahren_ok(&o, &f));
    assert!(!messen(&o, &f).expect("measured").vorfahren_ok);
    modus(&t.0.join("a"), 0o755);
    // a link among the ancestors breaks it too
    symlink(&d, t.0.join("a/l")).expect("link");
    assert!(!vorfahren_ok(&o, &t.0.join("a/l/f")));
    // the path itself as a link is measured as a link
    symlink(&f, d.join("v")).expect("link");
    assert!(messen(&o, &d.join("v")).expect("measured").verweis);
    assert!(messen(&o, &d.join("fehlt")).is_none());
    // the root of the places with a wrong owner: under the fixed places no folder of the test is root's
    assert!(!vorfahren_ok(&Orte::unter(&t.0, eigene_uid() + 1), &f));
}

#[test]
fn reading_without_following() {
    let t = Ordner::neu("lesen");
    let f = t.0.join("f");
    std::fs::write(&f, b"12345").expect("file");
    assert_eq!(lies_datei(&f, 10).as_deref(), Some(&b"12345"[..]));
    assert_eq!(lies_datei(&f, 3).as_deref(), Some(&b"1234"[..]));
    symlink(&f, t.0.join("v")).expect("link");
    assert_eq!(lies_datei(&t.0.join("v"), 10), None);
    assert_eq!(lies_datei(&t.0, 10), None);
    assert_eq!(lies_datei(&t.0.join("fehlt"), 10), None);
    let (_, st) = oeffnen(&f).expect("open");
    assert!(regulaer(&st));
    assert!(oeffnen(&t.0.join("v")).is_err());
    // a pipe without a writer: opened without waiting, then refused as no regular file
    let fifo = t.0.join("p");
    let status = std::process::Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .expect("mkfifo");
    assert!(status.success());
    let (_, st) = oeffnen(&fifo).expect("open without waiting");
    assert!(!regulaer(&st));
    assert_eq!(lies_datei(&fifo, 10), None);
}

#[test]
fn writing_through_a_new_file() {
    let t = Ordner::neu("schreiben");
    schreibe_atomar(&t.0, "z", b"eins", 0o600).expect("write");
    schreibe_atomar(&t.0, "z", b"zwei", 0o644).expect("write");
    assert_eq!(std::fs::read(t.0.join("z")).expect("read"), b"zwei");
    let m = std::fs::metadata(t.0.join("z")).expect("meta");
    assert_eq!(m.permissions().mode() & 0o777, 0o644);
    // a leftover of a broken write is replaced
    std::fs::write(t.0.join(".z.neu"), b"alt").expect("leftover");
    schreibe_atomar(&t.0, "z", b"drei", 0o600).expect("write");
    assert_eq!(std::fs::read(t.0.join("z")).expect("read"), b"drei");
    assert!(!t.0.join(".z.neu").exists());
    // the folder as a link is refused
    symlink(&t.0, t.0.join("l")).expect("link");
    assert!(schreibe_atomar(&t.0.join("l"), "z", b"x", 0o600).is_err());
    entfernen(&t.0, "z").expect("remove");
    assert!(!t.0.join("z").exists());
    entfernen(&t.0, "z").expect("missing is fine");
    assert!(entfernen(&t.0.join("fehlt"), "z").is_err());
    // a file in the place of the folder, and a link to the folder: refused, nothing removed
    std::fs::write(t.0.join("f"), b"bleibt").expect("file");
    assert!(schreibe_atomar(&t.0.join("f"), "z", b"x", 0o600).is_err());
    assert!(entfernen(&t.0.join("f"), "z").is_err());
    assert!(entfernen(&t.0.join("l"), "f").is_err());
    assert_eq!(std::fs::read(t.0.join("f")).expect("stays"), b"bleibt");
}

#[test]
fn copying_with_the_hash_of_the_copy() {
    let t = Ordner::neu("kopie");
    let von = t.0.join("p");
    std::fs::write(&von, b"kern 42").expect("file");
    let nach = t.0.join("n");
    ordner_sichern(&nach).expect("folder");
    let sha = kopieren(&von, &nach, ".deb", 100).expect("copy");
    assert_eq!(sha, formate::kette::sha256_hex(b"kern 42"));
    assert_eq!(
        std::fs::read(nach.join(format!("{sha}.deb"))).expect("copy"),
        b"kern 42"
    );
    assert_eq!(kopieren(&von, &nach, "", 6), None);
    assert!(kopieren(&von, &nach, "", 7).is_some());
    symlink(&von, t.0.join("v")).expect("link");
    assert_eq!(kopieren(&t.0.join("v"), &nach, "", 100), None);
    // a folder that is something else is refused
    std::fs::write(t.0.join("datei"), b"").expect("file");
    assert!(ordner_sichern(&t.0.join("datei")).is_err());
    // a link to a folder is no folder, and nothing below a file can be made
    symlink(&nach, t.0.join("l")).expect("link");
    assert!(ordner_sichern(&t.0.join("l")).is_err());
    assert!(ordner_sichern(&t.0.join("datei").join("x")).is_err());
    ordner_sichern(&nach).expect("exists");
    assert_eq!(
        std::fs::metadata(&nach).expect("meta").permissions().mode() & 0o777,
        0o700
    );
}

#[test]
fn names_of_files() {
    assert!(name_ok("kern-42.deb"));
    assert!(name_ok(&"a".repeat(255)));
    for n in ["", ".", "..", ".versteckt", "a/b", "a\0b", &"a".repeat(256)] {
        assert!(!name_ok(n), "{n:?}");
    }
}

#[test]
fn programs_with_a_fixed_environment() {
    let u = umgebung_text(orte::umgebung(System::Linux)).expect("fixed");
    assert_eq!(
        u,
        [
            ("LANG", "C.UTF-8"),
            ("PATH", "/usr/sbin:/usr/bin:/sbin:/bin")
        ]
    );
    assert_eq!(
        umgebung_text(&[("SystemRoot", Wert::SystemRootAusRegistry)]),
        None
    );
    // the child sees exactly the given environment: X, and no HOME of the test
    let skript = "test \"$X\" = y && test -z \"${HOME-}\" && test \"$(pwd)\" = /";
    assert_eq!(
        starte("/bin/sh", &["-c".into(), skript.into()], &[("X", "y")]),
        0
    );
    assert_eq!(starte("/bin/sh", &["-c".into(), "exit 3".into()], &[]), 3);
    assert_eq!(starte("sh", &["-c".into(), "exit 0".into()], &[]), -1);
    assert_eq!(starte("/kein/programm", &[], &[]), -1);
    assert_eq!(
        starte("/bin/sh", &["-c".into(), "kill -9 $$".into()], &[]),
        -1
    );
}

#[test]
fn random_nonces() {
    let a = zufall_hex().expect("random");
    let b = zufall_hex().expect("random");
    assert!(crate::json::ist_hex(&a, 32));
    assert_ne!(a, b);
}

#[test]
fn the_core_view_at_the_places() {
    let t = Ordner::neu("ablage");
    let o = Orte::unter(&t.0, eigene_uid());
    let stamm = o.pfad(orte::stamm(o.system()));
    std::fs::create_dir_all(stamm.parent().expect("parent")).expect("folders");
    for a in o.vorfahren(&stamm) {
        modus(a, 0o755);
    }
    std::fs::write(&stamm, b"{}").expect("file");
    let u = Unix { orte: o };
    assert_eq!(u.system(), super::system());
    let r = u.rechte(orte::stamm(u.system())).expect("rights");
    assert!(root_eigen(&r, &u));
    assert_eq!(
        u.lies(orte::stamm(u.system()), 10).as_deref(),
        Some(&b"{}"[..])
    );
    assert!(u.rechte("/fehlt").is_none());
}

#[test]
fn modes_and_entries() {
    use super::{eintraege_messen, modus_messen};
    let t = Ordner::neu("eintraege");
    let d = t.0.join("d");
    std::fs::create_dir(&d).expect("folder");
    std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o700)).expect("mode");
    assert_eq!(modus_messen(&d), Some(0o700));
    assert_eq!(eintraege_messen(&d), Some(Vec::new()));
    std::fs::write(d.join("b"), b"").expect("file");
    std::fs::write(d.join("a"), b"").expect("file");
    std::fs::set_permissions(d.join("a"), std::fs::Permissions::from_mode(0o4600)).expect("mode");
    assert_eq!(modus_messen(&d.join("a")), Some(0o4600));
    assert_eq!(
        eintraege_messen(&d),
        Some(vec![("a".to_owned(), false), ("b".to_owned(), false)])
    );
    // any depth; a link below is listed as no folder and not followed
    std::fs::create_dir_all(d.join("c/e")).expect("folder");
    std::fs::write(d.join("c/e/f"), b"").expect("file");
    symlink(&d, d.join("c/l")).expect("link");
    assert_eq!(
        eintraege_messen(&d),
        Some(vec![
            ("a".to_owned(), false),
            ("b".to_owned(), false),
            ("c".to_owned(), true),
            ("c/e".to_owned(), true),
            ("c/e/f".to_owned(), false),
            ("c/l".to_owned(), false),
        ])
    );
    // a folder below that cannot be read: not measurable
    let gesperrt = ModusBis::setzen(&d.join("c/e"), 0o000);
    let lesbar = std::fs::read_dir(d.join("c/e")).is_ok();
    if !lesbar {
        assert_eq!(eintraege_messen(&d), None);
    }
    drop(gesperrt);
    // not measurable: missing, a file, a link to a folder
    assert_eq!(modus_messen(&t.0.join("fehlt")), None);
    assert_eq!(eintraege_messen(&t.0.join("fehlt")), None);
    assert_eq!(eintraege_messen(&d.join("a")), None);
    symlink(&d, t.0.join("v")).expect("link");
    assert_eq!(eintraege_messen(&t.0.join("v")), None);
}

/// A panic between the setting and the end of the guard leaves the folder as it was, so that it can be removed; the
/// mode that was there comes back, not a fixed one.
#[test]
fn the_mode_guard_puts_the_mode_back_after_a_panic() {
    let t = Ordner::neu("modus-wache");
    let d = t.0.join("d");
    std::fs::create_dir(&d).expect("folder");
    std::fs::write(d.join("f"), b"").expect("file");
    modus(&d, 0o750);
    let gemessen = |p: &Path| std::fs::metadata(p).expect("measure").permissions().mode() & 0o7777;
    let ende = std::panic::catch_unwind(|| {
        let _gesperrt = ModusBis::setzen(&d, 0o500);
        assert_eq!(gemessen(&d), 0o500);
        panic!("a failing check between the two modes");
    });
    assert!(ende.is_err());
    assert_eq!(gemessen(&d), 0o750);
    std::fs::remove_dir_all(&d).expect("the folder can be removed");
}

/// The guard puts the mode back at the end of the scope, and a mode that cannot be put back (the folder is gone) does
/// not panic.
#[test]
fn the_mode_guard_only_reports_a_failed_restore() {
    let t = Ordner::neu("modus-wache-weg");
    let d = t.0.join("d");
    std::fs::create_dir(&d).expect("folder");
    modus(&d, 0o700);
    drop(ModusBis::setzen(&d, 0o500));
    assert_eq!(
        std::fs::metadata(&d).expect("measure").permissions().mode() & 0o7777,
        0o700
    );
    let gesperrt = ModusBis::setzen(&d, 0o500);
    modus(&d, 0o700);
    std::fs::remove_dir(&d).expect("folder");
    drop(gesperrt);
    assert!(!d.exists());
}

/// Section 9.4: a place from the user database ends neither in `/` nor in `/.` and has no empty part, `.` or `..`. The
/// reason, measured on the system of the run: the kernel follows a link at the end of `…/` and `…/.` even with `lstat`.
#[test]
fn a_path_ending_in_a_slash_follows_a_link() {
    let t = Ordner::neu("schlussstrich");
    let ziel = t.0.join("ziel");
    std::fs::create_dir(&ziel).expect("folder");
    symlink(&ziel, t.0.join("heim")).expect("link");
    let art = |p: &str| {
        rustix::fs::FileType::from_raw_mode(super::lstat(&t.0.join(p)).expect("lstat").st_mode)
    };
    assert_eq!(art("heim"), rustix::fs::FileType::Symlink);
    assert_eq!(art("heim/"), rustix::fs::FileType::Directory);
    assert_eq!(art("heim/."), rustix::fs::FileType::Directory);
    for gut in [
        "/home/orch",
        "/run/user/1000",
        "/a",
        "/home/orch.d",
        "/home/..orch",
    ] {
        assert!(super::pfad_form_ok(gut), "{gut}");
    }
    for schlecht in [
        "",
        "/",
        "home/orch",
        "/home/orch/",
        "/home/orch/.",
        "/home/orch/..",
        "/home//orch",
        "//home",
        "/home/./orch",
        "/home/../orch",
    ] {
        assert!(!super::pfad_form_ok(schlecht), "{schlecht}");
    }
}
