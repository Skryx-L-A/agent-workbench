//! Tests of the git part (contract 1, "Eigener Git-Ordner des Agenten"): the one bind after the working folder, the checks of
//! form and place, the check of the text with a list that lacks or spoils the bind, and the variables.

use super::*;
use crate::beschreibung::{Datei, System, Umgebung, Zustand};
use crate::profil::Profil;

const ARBEIT: &str = "/srv/arbeit/p";
const GIT: &str = "/srv/repo/.git";
const HOOKS: &str = "/opt/werkbank/hooks";
const OBJEKTE_PFAD: &str = "/srv/repo/.git/objects";
/// The words of the bind.
const N: usize = 3;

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
        mcp_socket: None,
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
            objekte: Some(PathBuf::from(OBJEKTE_PFAD)),
            hookordner: PathBuf::from(HOOKS),
            ausgabe: None,
        }),
        system: System::usr_merge(1000),
        zelle_verboten: Vec::new(),
    }
}

/// The description with the git folder `git` of the person.
fn mit_git(git: &str) -> Beschreibung {
    mit_objekten(Some(&format!("{git}/objects")))
}

fn mit_objekten(objekte: Option<&str>) -> Beschreibung {
    let mut b = muster();
    b.git.as_mut().expect("git").objekte = objekte.map(PathBuf::from);
    b
}

/// The words the contract names.
fn erwartet_teil() -> Vec<String> {
    ["--ro-bind", OBJEKTE_PFAD, OBJEKTE_PFAD]
        .map(str::to_owned)
        .to_vec()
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

/// The places for "Lauf starten" are the working folder and exactly the sources of all binds of the run, in its order; each
/// bind shows its source at the same path, so a place on the host is the place inside.
#[test]
fn the_places_of_git_are_the_working_folder_and_every_bind_of_the_run() {
    let b = muster();
    let g = b.git.as_ref().expect("git folder");
    let woerter = teil(g);
    assert_eq!(woerter, erwartet_teil());
    let mut soll = vec![PathBuf::from(ARBEIT)];
    for (i, w) in woerter.iter().enumerate() {
        if w.starts_with("--") {
            assert!(matches!(w.as_str(), "--bind" | "--ro-bind"), "{w}");
            assert_eq!(woerter[i + 1], woerter[i + 2]);
            soll.push(PathBuf::from(&woerter[i + 1]));
        }
    }
    assert_eq!(soll, [PathBuf::from(ARBEIT), PathBuf::from(OBJEKTE_PFAD)]);
    assert_eq!(git_orte(&b.arbeitsordner, g), soll);
    // a full copy binds nothing of the person: the working folder alone
    let kopie = mit_objekten(None);
    let g = kopie.git.as_ref().expect("git part");
    assert_eq!(git_orte(&kopie.arbeitsordner, g), [PathBuf::from(ARBEIT)]);
}

/// The git folder and the tool cell in one description: the run of the git folder stands after the working folder, the part
/// of the cell right before the read-only end, and the text form carries both fields.
#[test]
fn the_git_folder_and_the_tool_cell_stand_in_one_profile() {
    let mut b = muster();
    b.zelle_verboten = vec![PathBuf::from("/usr/lib/node_modules/opencode-ai")];
    let k = kopf(&b);
    let s = stelle(&k);
    assert_eq!(k[s - 3..s], ["--bind", ARBEIT, ARBEIT]);
    let zelle = crate::profil_zelle::teil_fuer(&b);
    let z = k
        .windows(zelle.len())
        .position(|w| w == zelle.as_slice())
        .expect("the part of the cell");
    assert!(s + N <= z);
    let ende = z + zelle.len();
    assert_eq!(k[ende..ende + 2], ["--remount-ro", "/dev"]);
    let text = crate::eingabe::beschreibung_schreiben(&b);
    assert_eq!(
        crate::eingabe::beschreibung_lesen(text.as_bytes(), b.system.clone()),
        Some(b)
    );
}

fn fehlt() -> Result<(), Fehler> {
    Err(Fehler::Verboten(
        "profile lacks the read-only binding of the objects of the person",
    ))
}

fn wort_fremd() -> Result<(), Fehler> {
    Err(Fehler::Verboten(
        "a word outside the binding of the objects names a path in the git folder of the person",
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
fn the_repository_of_the_agent_gets_only_the_objects_of_the_person_read_only() {
    let b = muster();
    let k = kopf(&b);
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
    assert_eq!(teil(b.git.as_ref().expect("git")), erwartet_teil());
    // no other word names a place of the repository of the person or the git folder of the agent
    let orte: Vec<&String> = k
        .iter()
        .filter(|w| w.contains("/srv/repo") || w.contains("/.git"))
        .collect();
    assert_eq!(orte, [OBJEKTE_PFAD, OBJEKTE_PFAD]);
    // a full copy and a run without a git part have no bind at all; the variables stay with the copy
    let kopie = mit_objekten(None);
    assert_eq!(teil(kopie.git.as_ref().expect("git")), Vec::<String>::new());
    let mut ohne = muster();
    ohne.git = None;
    for (b, variablen) in [(&kopie, true), (&ohne, false)] {
        let k = kopf(b);
        assert!(!k.iter().any(|w| w.contains("/srv/repo")));
        assert_eq!(k.iter().any(|w| w == "GIT_CONFIG_COUNT"), variablen);
    }
}

/// `g-profil-bindung`: the bind missing, writable, twice or at another place, and a word with a path of the person elsewhere.
#[test]
fn the_check_of_the_text_wants_the_bind_once_right_after_the_working_folder() {
    let b = muster();
    let k = kopf(&b);
    let s = stelle(&k);
    assert_eq!(text_pruefen(&k, &b), Ok(()));
    let mut ohne = k.clone();
    ohne.drain(s..s + N);
    assert_eq!(text_pruefen(&ohne, &b), fehlt());
    let mut schreibbar = k.clone();
    schreibbar[s] = "--bind".to_owned();
    assert_eq!(text_pruefen(&schreibbar, &b), fehlt());
    // the bind twice, also with the bind of the working folder before it
    for von in [s, s - 3] {
        let mut doppelt = k.clone();
        let lauf: Vec<String> = k[von..s + N].to_vec();
        doppelt.splice(s + N..s + N, lauf);
        assert_eq!(text_pruefen(&doppelt, &b), fehlt());
    }
    // not right after the bind of the working folder
    let mut spaeter = k.clone();
    spaeter.splice(s..s, ["--dir".to_owned(), "/srv/x".to_owned()]);
    assert_eq!(text_pruefen(&spaeter, &b), fehlt());
    let mut vorn = ohne.clone();
    vorn.splice(0..0, erwartet_teil());
    assert_eq!(text_pruefen(&vorn, &b), fehlt());
    // a word with another path of the git folder of the person, after the bind and before it
    for neu in [
        ["--tmpfs", "/srv/repo/.git/objects/info"],
        ["--setenv", "/srv/repo/.git/hooks"],
        ["--dir", GIT],
    ] {
        for stelle in [s + N, s - 3, 0] {
            let mut fremd = k.clone();
            fremd.splice(stelle..stelle, neu.map(str::to_owned));
            assert_eq!(text_pruefen(&fremd, &b), wort_fremd(), "{neu:?} {stelle}");
        }
    }
    // a description without the objects checks nothing
    let mut ohne_feld = b.clone();
    ohne_feld.git = None;
    for b in [ohne_feld, mit_objekten(None)] {
        assert_eq!(
            text_pruefen(&["--tmpfs".to_owned(), GIT.to_owned()], &b),
            Ok(())
        );
    }
    // the bind right after the one of the working folder at the start of a list: nothing else to refuse; the bind alone is
    // not enough
    assert_eq!(text_pruefen(&k[s - 3..s + N], &b), Ok(()));
    assert_eq!(text_pruefen(&k[s..s + N], &b), fehlt());
}

#[test]
fn the_check_of_the_text_refuses_a_mount_over_or_above_the_git_folder() {
    let b = muster();
    let k = kopf(&b);
    let s = stelle(&k);
    // a later mount above the objects covers them
    for (option, ort) in [
        ("--tmpfs", "/srv/repo"),
        ("--tmpfs", "/srv"),
        ("--dir", "/srv/repo"),
    ] {
        let mut bedeckt = k.clone();
        bedeckt.splice(s + N..s + N, [option.to_owned(), ort.to_owned()]);
        assert_eq!(
            text_pruefen(&bedeckt, &b),
            Err(Fehler::Verboten(
                "a mount after the binding of the objects covers them"
            )),
            "{option} {ort}"
        );
    }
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
                "a writable mount before the binding of the objects lies above them",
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
fn the_objects_are_a_normal_path_that_ends_in_their_name() {
    for objekte in [
        "srv/repo/.git/objects",
        "/srv/repo/.git/objects/",
        "/srv/../repo/objects",
        "/srv/repo/.git",
        "/srv/repo/.git/objects/info",
        "/",
        "",
    ] {
        assert_eq!(
            Profil::bauen(&mit_objekten(Some(objekte))),
            Err(Fehler::BeschreibungUngueltig("git.objekte")),
            "{objekte:?}"
        );
    }
    assert!(Profil::bauen(&mit_objekten(Some(OBJEKTE_PFAD))).is_ok());
    assert!(Profil::bauen(&mit_objekten(None)).is_ok());
}

#[test]
fn a_git_folder_in_a_writable_place_of_the_enclosure_is_refused() {
    for ordner in ["/tmp/repo/.git", "/tmp"] {
        assert_eq!(
            Profil::bauen(&mit_git(ordner)),
            lage_schreibbar(),
            "{ordner}"
        );
    }
    // the home below the git folder: the login stores of the home lie below it too
    let mut b = mit_git("/srv/h/.git");
    b.heim = PathBuf::from("/srv/h/.git/heim");
    b.umgebung.home = "/srv/h/.git/heim".to_owned();
    assert_eq!(
        Profil::bauen(&b),
        Err(Fehler::Verboten(
            "the git folder has a secret segment or touches a login store",
        ))
    );
    // below the home the bind is allowed, but never with another writable mount above it
    let b = mit_git("/home/u/AI/repo/.git");
    assert!(Profil::bauen(&b).is_ok());
    let k = kopf(&b);
    assert_eq!(text_pruefen(&k, &b), Ok(()));
    for teile in [
        &["--tmpfs", "/home/u/AI"][..],
        &["--bind", "/srv/q", "/home/u"],
    ] {
        let mut darueber = k.clone();
        darueber.splice(0..0, teile.iter().map(|t| (*t).to_owned()));
        assert_eq!(
            text_pruefen(&darueber, &b),
            Err(Fehler::Verboten(
                "a writable mount before the binding of the objects lies above them",
            )),
            "{teile:?}"
        );
    }
    // /var/tmp is no tmpfs of the enclosure
    assert!(Profil::bauen(&mit_git("/var/tmp/repo/.git")).is_ok());
    assert!(Profil::bauen(&mit_git("/tmpx/repo/.git")).is_ok());
}

#[test]
fn a_git_folder_with_a_secret_or_over_a_login_store_is_refused() {
    let geheim = Err(Fehler::Verboten(
        "the git folder has a secret segment or touches a login store",
    ));
    for ordner in [
        "/srv/.ssh/repo/.git",
        "/home/u/.config/repo/.git",
        // the home and above it: it covers the login stores of the account
        "/home/u",
        "/home",
    ] {
        assert_eq!(Profil::bauen(&mit_git(ordner)), geheim, "{ordner}");
    }
    // in the state folder of the harness in the home: the check of the text refuses it
    assert_eq!(
        Profil::bauen(&mit_git("/home/u/.claude/repo/.git")),
        Err(Fehler::Verboten(
            "a writable mount before the binding of the objects lies above them",
        ))
    );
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
            Profil::bauen(&mit_git(ordner)),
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
    let mut b = mit_git("/var/lib/g/repo/.git");
    assert_eq!(pruefen(&b), Ok(()));
    b.zustand.gespraech = Some(innen.clone());
    assert_eq!(pruefen(&b), ueberlappt);
    let mut b = mit_git("/var/lib/g/repo/.git");
    b.modell_socket = Some(innen.clone());
    assert_eq!(pruefen(&b), ueberlappt);
    let mut b = mit_git("/var/lib/g/repo/.git");
    b.anfordern_socket = Some(innen.clone());
    assert_eq!(pruefen(&b), ueberlappt);
    let mut b = mit_git("/var/lib/g/repo/.git");
    b.gate_socket = Some(innen.clone());
    assert_eq!(pruefen(&b), ueberlappt);
    let mut b = mit_git("/var/lib/g/repo/.git");
    b.lokal_weiter = Some(innen.clone());
    assert_eq!(pruefen(&b), ueberlappt);
    let mut b = mit_git("/var/lib/g/repo/.git");
    b.marke_vorlader = Some(innen.clone());
    assert_eq!(pruefen(&b), ueberlappt);
    let mut b = mit_git("/var/lib/g/repo/.git");
    b.dateien.push(Datei {
        quelle: innen.clone(),
        ziel: PathBuf::from("/home/u/.pi/agent/models.json"),
    });
    assert_eq!(pruefen(&b), ueberlappt);
    let mut b = mit_git("/var/lib/g/repo/.git");
    b.daten.push(crate::beschreibung::Daten {
        quelle: innen.clone(),
        ziel: PathBuf::from("/etc/x"),
    });
    assert_eq!(pruefen(&b), ueberlappt);
    let mut b = mit_git("/var/lib/g/repo/.git");
    b.paket = Some(crate::beschreibung::Paket {
        quelle: innen.clone(),
        plattform: "linux-x64".to_owned(),
        fassung: "1.0.0".to_owned(),
    });
    assert_eq!(pruefen(&b), ueberlappt);
    for teil in 0..3 {
        let mut b = mit_git("/var/lib/g/repo/.git");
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
    assert!(Profil::bauen(&mit_git("/srv/repo/.git")).is_ok());
    assert!(Profil::bauen(&mit_git("/srv/arbeit/q/.git")).is_ok());
}

/// The variables of the session: with a git folder exactly the eight in their order, right after the other variables; without
/// one none. The text must carry those of the description, and the hook folder is a normal path.
#[test]
fn the_environment_carries_the_hook_folder_of_the_description_and_only_with_a_git_folder() {
    let b = muster();
    let k = kopf(&b);
    let ist: Vec<(&str, &str)> = k
        .windows(3)
        .filter(|w| w[0] == "--setenv" && w[1].starts_with("GIT"))
        .map(|w| (w[1].as_str(), w[2].as_str()))
        .collect();
    assert_eq!(
        ist,
        [
            ("GIT_CONFIG_COUNT", "3"),
            ("GIT_CONFIG_KEY_0", "core.hooksPath"),
            ("GIT_CONFIG_VALUE_0", HOOKS),
            ("GIT_CONFIG_KEY_1", "gc.auto"),
            ("GIT_CONFIG_VALUE_1", "0"),
            ("GIT_CONFIG_KEY_2", "maintenance.auto"),
            ("GIT_CONFIG_VALUE_2", "false"),
            ("GIT_ALLOW_PROTOCOL", "https:ssh"),
        ]
    );
    let mut ohne = muster();
    ohne.git = None;
    let ohne_kopf = kopf(&ohne);
    assert!(!ohne_kopf.iter().any(|w| w.starts_with("GIT")));
    let anders = Err(Fehler::Verboten(
        "variables of git other than those of the description",
    ));
    assert_eq!(umgebung_pruefen(&k, &b), Ok(()));
    assert_eq!(umgebung_pruefen(&ohne_kopf, &ohne), Ok(()));
    // the variables without the field, the field without the variables, and another hook folder in the right form
    assert_eq!(umgebung_pruefen(&k, &ohne), anders);
    assert_eq!(umgebung_pruefen(&ohne_kopf, &b), anders);
    let mut fremd = muster();
    fremd.git.as_mut().expect("git").hookordner = PathBuf::from("/opt/anders");
    assert_eq!(umgebung_pruefen(&k, &fremd), anders);
    for h in ["hooks", "", "/opt/../hooks"] {
        let mut b = muster();
        b.git.as_mut().expect("git").hookordner = PathBuf::from(h);
        assert_eq!(
            Profil::bauen(&b),
            Err(Fehler::BeschreibungUngueltig("git.hookordner")),
            "{h:?}"
        );
    }
}

const AUSGABE: &str = "/srv/zustand/agenten/a/ausgabe";

fn mit_ausgabe(ausgabe: &str) -> Beschreibung {
    let mut b = muster();
    b.git.as_mut().expect("git").ausgabe = Some(PathBuf::from(ausgabe));
    b
}

/// Only the short enclosure for the bundle binds the folder of the host, writable and right after the objects; a full copy has it
/// alone after the working folder.
#[test]
fn the_folder_for_the_bundle_is_bound_after_the_objects_and_only_when_it_is_named() {
    let binden = ["--bind", AUSGABE, AUSGABE];
    assert!(!kopf(&muster()).iter().any(|w| w == AUSGABE));
    let mut b = mit_ausgabe(AUSGABE);
    // the state folder of the installation is a protected folder
    b.geschuetzt.push(PathBuf::from("/srv/zustand"));
    let k = kopf(&b);
    let s = stelle(&k);
    assert_eq!(k[s + N..s + N + 3], binden);
    assert_eq!(k.iter().filter(|w| *w == AUSGABE).count(), 2);
    // the words apart from each other are no part of the enclosure
    let mut ohne = k.clone();
    ohne.drain(s + N..s + N + 3);
    assert_eq!(text_pruefen(&ohne, &b), fehlt());
    b.git.as_mut().expect("git").objekte = None;
    let k = kopf(&b);
    let s = k.windows(3).position(|w| w == binden).expect("bind");
    assert_eq!(k[s - 3..s], ["--bind", ARBEIT, ARBEIT]);
    assert_eq!(text_pruefen(&k[s..], &b), fehlt());
}

#[test]
fn the_folder_for_the_bundle_lies_apart_from_everything_else() {
    for ort in [
        ARBEIT,
        "/srv/repo/.git/neu",
        "/srv/repo",
        "/var/tmp/z/s-1/a",
        "/var/tmp/z",
        "/usr/lib/werkbank/a",
        HOOKS,
        "/srv/vault",
    ] {
        assert_eq!(
            Profil::bauen(&mit_ausgabe(ort)),
            Err(Fehler::Ueberlappt(
                "the folder for the bundle overlaps another folder or file of the description",
            )),
            "{ort}"
        );
    }
    assert_eq!(
        Profil::bauen(&mit_ausgabe("/srv/.ssh/a")),
        Err(Fehler::Verboten(
            "the git folder has a secret segment or touches a login store",
        ))
    );
    assert_eq!(
        Profil::bauen(&mit_ausgabe("/srv/a/../b")),
        Err(Fehler::BeschreibungUngueltig("git.ausgabe"))
    );
    // below a protected folder it may lie, as the state folder does
    assert!(Profil::bauen(&mit_ausgabe("/srv/vault/a")).is_ok());
}
