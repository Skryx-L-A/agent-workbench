//! Tests of the binds of the common git folder (contract 1, "Git-Ordner eines verknüpften Worktrees"): the exact run of
//! words after the working folder, the checks of form and place, and the check of the text with a list that lacks or
//! spoils one bind at a time.

use super::*;
use crate::beschreibung::{Datei, System, Umgebung, Zustand};
use crate::profil::Profil;

const ARBEIT: &str = "/srv/arbeit/p";
const GIT: &str = "/srv/repo/.git";
/// The words of the run: twelve binds of three words.
const N: usize = 36;

fn muster() -> Beschreibung {
    Beschreibung {
        harness: "claude".to_owned(),
        arbeitsordner: PathBuf::from(ARBEIT),
        programmordner: vec![PathBuf::from("/usr/lib/werkbank")],
        zustand: Zustand {
            host: PathBuf::from("/var/tmp/z/s-1"),
            name: ".claude".to_owned(),
            fortsetzen: false,
            gespraech: None,
        },
        heim: PathBuf::from("/home/u"),
        such_socket: PathBuf::from("/var/tmp/k/s-1/such.sock"),
        modell_socket: None,
        anfordern_socket: None,
        gate_socket: None,
        lokal_weiter: None,
        dateien: Vec::new(),
        daten: Vec::new(),
        cloud: None,
        paket: None,
        umgebung: Umgebung {
            home: "/home/u".to_owned(),
            path: "/usr/bin".to_owned(),
            term: "xterm-256color".to_owned(),
            lang: "C.UTF-8".to_owned(),
            tmpdir: "/tmp".to_owned(),
        },
        geschuetzt: vec![PathBuf::from("/srv/vault")],
        argv: vec!["/usr/lib/werkbank/claude".to_owned()],
        marke_vorlader: None,
        git: Some(GitOrdner {
            ordner: PathBuf::from(GIT),
            name: "p".to_owned(),
        }),
        system: System::usr_merge(1000),
    }
}

fn mit_git(ordner: &str, name: &str) -> Beschreibung {
    let mut b = muster();
    b.git = Some(GitOrdner {
        ordner: PathBuf::from(ordner),
        name: name.to_owned(),
    });
    b
}

/// The run of words the contract names, in its order.
fn erwartet_teil() -> Vec<String> {
    let text = "\
        --ro-bind /srv/arbeit/p/.git /srv/arbeit/p/.git \
        --bind /srv/repo/.git /srv/repo/.git \
        --ro-bind /srv/repo/.git/worktrees /srv/repo/.git/worktrees \
        --bind /srv/repo/.git/worktrees/p /srv/repo/.git/worktrees/p \
        --ro-bind /srv/repo/.git/config /srv/repo/.git/config \
        --ro-bind /srv/repo/.git/hooks /srv/repo/.git/hooks \
        --ro-bind /srv/repo/.git/config.worktree /srv/repo/.git/config.worktree \
        --ro-bind /srv/repo/.git/info /srv/repo/.git/info \
        --ro-bind /srv/repo/.git/modules /srv/repo/.git/modules \
        --ro-bind /srv/repo/.git/worktrees/p/config.worktree /srv/repo/.git/worktrees/p/config.worktree \
        --ro-bind /srv/repo/.git/worktrees/p/commondir /srv/repo/.git/worktrees/p/commondir \
        --ro-bind /srv/repo/.git/worktrees/p/gitdir /srv/repo/.git/worktrees/p/gitdir";
    text.split_whitespace().map(str::to_owned).collect()
}

fn kopf(b: &Beschreibung) -> Vec<String> {
    Profil::bauen(b).expect("profile builds").kopf
}

/// The place of the run in a list (it stands there once).
fn stelle(kopf: &[String]) -> usize {
    let teil = erwartet_teil();
    kopf.windows(teil.len())
        .position(|w| w == teil.as_slice())
        .expect("the run of the git folder")
}

fn fehlt() -> Result<(), Fehler> {
    Err(Fehler::Verboten(
        "profile lacks the read-only binding of the git folder",
    ))
}

fn wort_fremd() -> Result<(), Fehler> {
    Err(Fehler::Verboten(
        "a word outside the binding of the git folder names a path in it",
    ))
}

fn lage_schreibbar() -> Result<Profil, Fehler> {
    Err(Fehler::Verboten(
        "the git folder lies in a writable place of the enclosure",
    ))
}

fn lage_ueberlappt() -> Result<Profil, Fehler> {
    Err(Fehler::Ueberlappt(
        "the git folder overlaps another folder or file of the description",
    ))
}

#[test]
fn a_linked_worktree_gets_its_git_folder_with_the_configuration_read_only() {
    let k = kopf(&muster());
    let s = stelle(&k);
    // right after the bind of the working folder, before the sockets
    assert_eq!(k[s - 3..s], ["--bind", ARBEIT, ARBEIT]);
    assert_eq!(
        k[s + N..s + N + 3],
        [
            "--ro-bind",
            "/var/tmp/k/s-1/such.sock",
            "/run/brain/such.sock"
        ]
    );
    assert_eq!(
        teil(Path::new(ARBEIT), muster().git.as_ref().expect("git")),
        erwartet_teil()
    );
    // without a git folder the list has none of it
    let mut ohne = muster();
    ohne.git = None;
    let k = kopf(&ohne);
    assert!(!k.iter().any(|w| w.contains("/srv/repo")));
    assert!(!k.iter().any(|w| w.ends_with("/.git")));
}

#[test]
fn the_dot_git_file_commondir_and_gitdir_are_read_only() {
    let k = kopf(&muster());
    for ort in [
        "/srv/arbeit/p/.git",
        "/srv/repo/.git/worktrees/p/commondir",
        "/srv/repo/.git/worktrees/p/gitdir",
        "/srv/repo/.git/worktrees/p/config.worktree",
        "/srv/repo/.git/config",
    ] {
        let i = k
            .windows(3)
            .position(|w| w[1] == ort && w[2] == ort)
            .expect(ort);
        assert_eq!(k[i], "--ro-bind", "{ort}");
    }
}

#[test]
fn worktrees_is_read_only_and_the_admin_folder_is_its_own_mount() {
    let k = kopf(&muster());
    let alle = k
        .windows(3)
        .position(|w| {
            w == [
                "--ro-bind",
                "/srv/repo/.git/worktrees",
                "/srv/repo/.git/worktrees",
            ]
        })
        .expect("worktrees read-only");
    let eigen = k
        .windows(3)
        .position(|w| {
            w == [
                "--bind",
                "/srv/repo/.git/worktrees/p",
                "/srv/repo/.git/worktrees/p",
            ]
        })
        .expect("own admin folder");
    let git = k
        .windows(3)
        .position(|w| w == ["--bind", GIT, GIT])
        .expect("git folder");
    assert!(git < alle && alle < eigen);
    assert_eq!(
        verwaltung(muster().git.as_ref().expect("git")),
        Path::new("/srv/repo/.git/worktrees/p")
    );
}

#[test]
fn the_hooks_and_the_configuration_of_the_main_worktree_are_read_only() {
    let k = kopf(&muster());
    assert_eq!(erwartet_teil().len(), N);
    for ort in [
        "/srv/repo/.git/hooks",
        "/srv/repo/.git/config.worktree",
        "/srv/repo/.git/info",
        "/srv/repo/.git/modules",
    ] {
        assert!(k.windows(3).any(|w| w == ["--ro-bind", ort, ort]), "{ort}");
        assert!(!k.windows(3).any(|w| w == ["--bind", ort, ort]), "{ort}");
    }
}

#[test]
fn the_check_of_the_text_wants_each_git_binding_after_the_working_folder() {
    let b = muster();
    let k = kopf(&b);
    let s = stelle(&k);
    assert_eq!(text_pruefen(&k, &b), Ok(()));
    // each bind of the run missing, one at a time
    for i in 0..N / 3 {
        let mut ohne = k.clone();
        ohne.drain(s + 3 * i..s + 3 * i + 3);
        assert_eq!(text_pruefen(&ohne, &b), fehlt(), "bind {i}");
    }
    // a read-only bind made writable
    let mut schreibbar = k.clone();
    schreibbar[s + 12] = "--bind".to_owned();
    assert_eq!(text_pruefen(&schreibbar, &b), fehlt());
    // two binds swapped
    let mut getauscht = k.clone();
    let zweite: Vec<String> = getauscht.drain(s + 3..s + 6).collect();
    getauscht.splice(s..s, zweite);
    assert_eq!(text_pruefen(&getauscht, &b), fehlt());
    // the run twice
    let mut doppelt = k.clone();
    let lauf: Vec<String> = k[s - 3..s + N].to_vec();
    doppelt.splice(s + N..s + N, lauf);
    assert_eq!(text_pruefen(&doppelt, &b), fehlt());
    // not right after the bind of the working folder
    let mut spaeter = k.clone();
    spaeter.splice(s..s, ["--dir".to_owned(), "/srv/x".to_owned()]);
    assert_eq!(text_pruefen(&spaeter, &b), fehlt());
    let mut vorn = k.clone();
    let lauf: Vec<String> = vorn.drain(s - 3..s + N).collect();
    vorn.splice(0..0, lauf[3..].iter().cloned());
    assert_eq!(text_pruefen(&vorn, &b), fehlt());
    // a later mount in the git folder, or a word with a path in it before the run
    for neu in [
        ["--tmpfs", "/srv/repo/.git/worktrees"],
        ["--setenv", "/srv/repo/.git/hooks"],
    ] {
        let mut danach = k.clone();
        danach.splice(s + N..s + N, neu.map(str::to_owned));
        assert_eq!(text_pruefen(&danach, &b), wort_fremd(), "{neu:?}");
        let mut davor = k.clone();
        davor.splice(s - 3..s - 3, neu.map(str::to_owned));
        assert_eq!(text_pruefen(&davor, &b), wort_fremd(), "{neu:?}");
        let mut ganz_vorn = k.clone();
        ganz_vorn.splice(0..0, neu.map(str::to_owned));
        assert_eq!(text_pruefen(&ganz_vorn, &b), wort_fremd(), "{neu:?}");
    }
    let mut datei = k.clone();
    datei.splice(
        0..0,
        ["--ro-bind", "/dev/null", "/srv/arbeit/p/.git"].map(str::to_owned),
    );
    assert_eq!(text_pruefen(&datei, &b), wort_fremd());
    // a description without a git folder checks nothing
    let mut ohne = b.clone();
    ohne.git = None;
    assert_eq!(
        text_pruefen(&["--tmpfs".to_owned(), GIT.to_owned()], &ohne),
        Ok(())
    );
    // the run right after the bind of the working folder at the start of a list: nothing else to refuse
    assert_eq!(text_pruefen(&k[s - 3..s + N], &b), Ok(()));
    // the run alone, at the start of a list
    assert_eq!(text_pruefen(&k[s..s + N], &b), fehlt());
}

#[test]
fn the_check_of_the_text_refuses_a_mount_over_or_above_the_git_folder() {
    let b = muster();
    let k = kopf(&b);
    let s = stelle(&k);
    // a later mount above the git folder or above the file .git covers it
    for (option, ort) in [
        ("--tmpfs", "/srv/repo"),
        ("--tmpfs", "/srv"),
        ("--dir", "/srv/repo"),
        ("--tmpfs", ARBEIT),
    ] {
        let mut bedeckt = k.clone();
        bedeckt.splice(s + N..s + N, [option.to_owned(), ort.to_owned()]);
        assert_eq!(
            text_pruefen(&bedeckt, &b),
            Err(Fehler::Verboten(
                "a mount after the binding of the git folder covers it"
            )),
            "{option} {ort}"
        );
    }
    let mut ueber_arbeit = k.clone();
    ueber_arbeit.splice(
        s + N..s + N,
        ["--bind", "/srv/x", ARBEIT].map(str::to_owned),
    );
    assert_eq!(
        text_pruefen(&ueber_arbeit, &b),
        Err(Fehler::Verboten(
            "a mount after the binding of the git folder covers it"
        ))
    );
    // a mount after the run beside the git folder covers nothing
    let mut daneben = k.clone();
    daneben.splice(s + N..s + N, ["--tmpfs", "/srv/anderes"].map(str::to_owned));
    assert_eq!(text_pruefen(&daneben, &b), Ok(()));
    // a writable mount before the run above the git folder; a read-only one or a folder is no such mount
    for (option, gut) in [
        ("--tmpfs", false),
        ("--bind", false),
        ("--bind-try", false),
        ("--ro-bind", true),
        ("--dir", true),
    ] {
        let mut darueber = k.clone();
        let teile: Vec<String> = if option.ends_with("bind") || option.ends_with("try") {
            [option, "/srv/q", "/srv"].map(str::to_owned).to_vec()
        } else {
            [option, "/srv"].map(str::to_owned).to_vec()
        };
        darueber.splice(0..0, teile);
        let erwartet = if gut {
            Ok(())
        } else {
            Err(Fehler::Verboten(
                "a writable mount before the binding of the git folder lies above it",
            ))
        };
        assert_eq!(text_pruefen(&darueber, &b), erwartet, "{option}");
    }
    let mut beiseite = k.clone();
    beiseite.splice(0..0, ["--tmpfs", "/srv/anderes"].map(str::to_owned));
    assert_eq!(text_pruefen(&beiseite, &b), Ok(()));
}

#[test]
fn the_profile_with_a_git_folder_passes_every_check_of_the_text() {
    let b = muster();
    let k = kopf(&b);
    assert!(k.iter().filter(|w| *w == "--remount-ro").count() >= 3);
    assert_eq!(text_pruefen(&k, &b), Ok(()));
}

#[test]
fn the_fields_of_the_git_folder_have_their_form() {
    for ordner in ["srv/repo/.git", "/srv/repo/.git/", "/srv/../repo", "/"] {
        assert_eq!(
            Profil::bauen(&mit_git(ordner, "p")),
            Err(Fehler::BeschreibungUngueltig("git.ordner")),
            "{ordner}"
        );
    }
    let lang = "n".repeat(256);
    for name in ["", ".", "..", "a/b", "a\nb", "a\u{7f}", lang.as_str()] {
        assert_eq!(
            Profil::bauen(&mit_git(GIT, name)),
            Err(Fehler::BeschreibungUngueltig("git.name")),
            "{name:?}"
        );
        assert!(!name_gut(name), "{name:?}");
    }
    let grenze = "n".repeat(255);
    for name in ["p", "...", ".p", "p-2", grenze.as_str()] {
        assert!(name_gut(name), "{name:?}");
        assert!(Profil::bauen(&mit_git(GIT, name)).is_ok(), "{name:?}");
    }
}

#[test]
fn a_git_folder_in_a_writable_place_of_the_enclosure_is_refused() {
    for ordner in ["/home/u/AI/repo/.git", "/tmp/repo/.git", "/tmp"] {
        assert_eq!(
            Profil::bauen(&mit_git(ordner, "p")),
            lage_schreibbar(),
            "{ordner}"
        );
    }
    // the home below the git folder: the login stores of the home lie below it too
    let mut b = mit_git("/srv/h/.git", "p");
    b.heim = PathBuf::from("/srv/h/.git/heim");
    b.umgebung.home = "/srv/h/.git/heim".to_owned();
    assert_eq!(
        Profil::bauen(&b),
        Err(Fehler::Verboten(
            "the git folder has a secret segment or touches a login store",
        ))
    );
    // /var/tmp is no tmpfs of the enclosure
    assert!(Profil::bauen(&mit_git("/var/tmp/repo/.git", "p")).is_ok());
    assert!(Profil::bauen(&mit_git("/tmpx/repo/.git", "p")).is_ok());
}

#[test]
fn a_git_folder_with_a_secret_or_over_a_login_store_is_refused() {
    let geheim = Err(Fehler::Verboten(
        "the git folder has a secret segment or touches a login store",
    ));
    assert_eq!(Profil::bauen(&mit_git("/srv/.ssh/repo/.git", "p")), geheim);
    // above the home: it covers the login stores of the account
    assert_eq!(Profil::bauen(&mit_git("/home", "p")), geheim);
}

#[test]
fn a_git_folder_overlapping_another_folder_or_file_is_refused() {
    // in or over the working folder, the state folder, a program folder, a protected folder
    for ordner in [
        "/srv/arbeit/p/.git",
        "/srv/arbeit",
        "/var/tmp/z/s-1/repo",
        "/var/tmp/z",
        "/usr/lib/werkbank/repo",
        "/srv/vault/repo",
        "/var/tmp/k",
    ] {
        assert_eq!(
            Profil::bauen(&mit_git(ordner, "p")),
            lage_ueberlappt(),
            "{ordner}"
        );
    }
    // the conversation folder, a socket, the forwarder, a configuration file, a data file, the preloader, the package and
    // the files of the cloud exit
    let pruefen = |b: &Beschreibung| lage_pruefen(b, b.git.as_ref().expect("git"));
    let ueberlappt = Err(Fehler::Ueberlappt(
        "the git folder overlaps another folder or file of the description",
    ));
    let innen = PathBuf::from("/var/lib/g/repo/.git/x");
    let mut b = mit_git("/var/lib/g/repo/.git", "p");
    assert_eq!(pruefen(&b), Ok(()));
    b.zustand.gespraech = Some(innen.clone());
    assert_eq!(pruefen(&b), ueberlappt);
    let mut b = mit_git("/var/lib/g/repo/.git", "p");
    b.modell_socket = Some(innen.clone());
    assert_eq!(pruefen(&b), ueberlappt);
    let mut b = mit_git("/var/lib/g/repo/.git", "p");
    b.anfordern_socket = Some(innen.clone());
    assert_eq!(pruefen(&b), ueberlappt);
    let mut b = mit_git("/var/lib/g/repo/.git", "p");
    b.gate_socket = Some(innen.clone());
    assert_eq!(pruefen(&b), ueberlappt);
    let mut b = mit_git("/var/lib/g/repo/.git", "p");
    b.lokal_weiter = Some(innen.clone());
    assert_eq!(pruefen(&b), ueberlappt);
    let mut b = mit_git("/var/lib/g/repo/.git", "p");
    b.marke_vorlader = Some(innen.clone());
    assert_eq!(pruefen(&b), ueberlappt);
    let mut b = mit_git("/var/lib/g/repo/.git", "p");
    b.dateien.push(Datei {
        quelle: innen.clone(),
        ziel: PathBuf::from("/home/u/.pi/agent/models.json"),
    });
    assert_eq!(pruefen(&b), ueberlappt);
    let mut b = mit_git("/var/lib/g/repo/.git", "p");
    b.daten.push(crate::beschreibung::Daten {
        quelle: innen.clone(),
        ziel: PathBuf::from("/etc/x"),
    });
    assert_eq!(pruefen(&b), ueberlappt);
    let mut b = mit_git("/var/lib/g/repo/.git", "p");
    b.paket = Some(crate::beschreibung::Paket {
        quelle: innen.clone(),
        plattform: "linux-x64".to_owned(),
        fassung: "1.0.0".to_owned(),
    });
    assert_eq!(pruefen(&b), ueberlappt);
    for teil in 0..3 {
        let mut b = mit_git("/var/lib/g/repo/.git", "p");
        let mut dateien = [
            PathBuf::from("/var/lib/c/relay.sock"),
            PathBuf::from("/var/lib/c/weiter"),
            PathBuf::from("/var/lib/c/bundle.pem"),
        ];
        dateien[teil].clone_from(&innen);
        let [weiterreicher, weiter_programm, bundle] = dateien;
        b.cloud = Some(crate::beschreibung::Cloud {
            weiterreicher,
            weiter_programm,
            bundle,
            verteilung: crate::beschreibung::Verteilung::Arch,
        });
        assert_eq!(pruefen(&b), ueberlappt, "{teil}");
    }
    // beside every folder: accepted
    assert!(Profil::bauen(&mit_git("/srv/repo/.git", "p")).is_ok());
    assert!(Profil::bauen(&mit_git("/srv/arbeit/q/.git", "p")).is_ok());
}
