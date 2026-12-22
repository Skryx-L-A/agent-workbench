use std::path::{Path, PathBuf};

use super::*;
use crate::zelle::verboten_lesen;

fn w(teile: &[&str]) -> Vec<String> {
    teile.iter().map(|t| (*t).to_owned()).collect()
}

/// The real files of the shells on Ubuntu: `sh` is a link to `dash`.
fn sh() -> Vec<String> {
    w(&["/usr/bin/bash", "/usr/bin/dash"])
}

/// The real file of a shell or a `git` of the host: its text, nothing when it is missing, and an end (fail closed) for
/// any other error and for a target that is no text; alt: the path itself, or no `git`, for every error.
#[test]
fn das_ziel_einer_shell_des_hosts_endet_bei_einem_fehler() {
    use std::io::{Error, ErrorKind};
    assert_eq!(
        host_ziel(Ok(PathBuf::from("/usr/bin/dash"))),
        Ok(Some("/usr/bin/dash".to_owned()))
    );
    assert_eq!(host_ziel(Err(Error::from(ErrorKind::NotFound))), Ok(None));
    for art in [
        ErrorKind::PermissionDenied,
        ErrorKind::NotADirectory,
        ErrorKind::Other,
    ] {
        assert_eq!(
            host_ziel(Err(Error::from(art))),
            Err(Fehler::QuelleUnbrauchbar("shell of the cell")),
            "{art:?}"
        );
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        let roh = PathBuf::from(std::ffi::OsString::from_vec(b"/usr/bin/\xff".to_vec()));
        assert_eq!(
            host_ziel(Ok(roh)),
            Err(Fehler::QuelleUnbrauchbar("shell of the cell"))
        );
    }
}

fn pfade(liste: &[&str]) -> Vec<PathBuf> {
    liste.iter().map(PathBuf::from).collect()
}

#[test]
fn der_teil_bindet_erst_die_echten_shells_dann_die_zelle_dann_die_liste() {
    assert_eq!(
        zelle_teil(7, &sh()),
        w(&[
            "--ro-bind",
            "/usr/bin/bash",
            "/run/wb-zelle/usr/bin/bash",
            "--ro-bind",
            "/usr/bin/sh",
            "/run/wb-zelle/usr/bin/sh",
            "--ro-bind",
            "/usr/lib/werkbank/werkbank-zelle",
            "/usr/bin/bash",
            "--ro-bind",
            "/usr/lib/werkbank/werkbank-zelle",
            "/usr/bin/dash",
            "--perms",
            "0644",
            "--ro-bind-data",
            "7",
            "/run/wb-zelle/verboten",
        ])
    );
}

#[test]
fn der_teil_bindet_auch_das_echte_git_und_legt_die_zelle_darueber() {
    let mit_git = w(&["/usr/bin/bash", "/usr/bin/dash", "/usr/bin/git"]);
    assert_eq!(
        zelle_teil(7, &mit_git),
        w(&[
            "--ro-bind",
            "/usr/bin/bash",
            "/run/wb-zelle/usr/bin/bash",
            "--ro-bind",
            "/usr/bin/sh",
            "/run/wb-zelle/usr/bin/sh",
            "--ro-bind",
            "/usr/bin/git",
            "/run/wb-zelle/usr/bin/git",
            "--ro-bind",
            "/usr/lib/werkbank/werkbank-zelle",
            "/usr/bin/bash",
            "--ro-bind",
            "/usr/lib/werkbank/werkbank-zelle",
            "/usr/bin/dash",
            "--ro-bind",
            "/usr/lib/werkbank/werkbank-zelle",
            "/usr/bin/git",
            "--perms",
            "0644",
            "--ro-bind-data",
            "7",
            "/run/wb-zelle/verboten",
        ])
    );
    // a git behind a link into `git-core`: its real file there
    let teil = zelle_teil(7, &w(&["/usr/bin/bash", "/usr/lib/git-core/git"]));
    assert_eq!(
        teil[6..9],
        w(&[
            "--ro-bind",
            "/usr/lib/git-core/git",
            "/run/wb-zelle/usr/lib/git-core/git"
        ])
    );
    assert_eq!(
        teil[12..15],
        w(&[
            "--ro-bind",
            "/usr/lib/werkbank/werkbank-zelle",
            "/usr/lib/git-core/git"
        ])
    );
    // the text check finds the part with git, and no word of the profile may name a git of the cell outside it
    let mut k = kopf(None);
    // before the read-only end of six words
    let ende = k.len() - 6;
    let teil = zelle_teil(6, &mit_git);
    k.splice(ende..ende, teil.iter().cloned());
    assert_eq!(zelle_text_pruefen(&k, Some(6), &mit_git), Ok(()));
    assert!(zelle_text_pruefen(&k, Some(6), &sh()).is_err());
    let mut mehr = k.clone();
    mehr.extend(w(&["--ro-bind", "/x", "/usr/bin/git"]));
    assert!(zelle_text_pruefen(&mehr, Some(6), &mit_git).is_err());
    // a git the cell does not lie over is no word of the cell (a folder such as `/opt/git` may be bound); the check of
    // `PATH` before the start finds every git the harness could start
    for anders in ["/usr/lib/git-core/git", "/opt/git"] {
        let mut mehr = k.clone();
        mehr.extend(w(&["--ro-bind", anders, anders]));
        assert_eq!(
            zelle_text_pruefen(&mehr, Some(6), &mit_git),
            Ok(()),
            "{anders}"
        );
    }
}

#[test]
fn der_anker_ruft_mit_zelle_die_echte_shell() {
    assert_eq!(anker_shell(true), "/run/wb-zelle/usr/bin/sh");
    assert_eq!(anker_shell(false), "/usr/bin/sh");
}

/// A head with the private `/run` and the read-only end, the part of the cell between them when `fd` is given.
fn kopf(fd: Option<i32>) -> Vec<String> {
    let mut k = w(&[
        "--unshare-user",
        "--ro-bind",
        "/usr",
        "/usr",
        "--tmpfs",
        "/run",
        "--ro-bind",
        "/a",
        "/a",
    ]);
    if let Some(fd) = fd {
        k.extend(zelle_teil(fd, &sh()));
    }
    k.extend(w(&[
        "--remount-ro",
        "/dev",
        "--remount-ro",
        "/run",
        "--remount-ro",
        "/",
    ]));
    k
}

#[test]
fn text_mit_zelle_gilt() {
    assert_eq!(zelle_text_pruefen(&kopf(Some(6)), Some(6), &sh()), Ok(()));
    assert_eq!(zelle_text_pruefen(&kopf(None), None, &sh()), Ok(()));
}

#[test]
fn text_ohne_den_teil_oder_mit_falschem_fd() {
    assert!(zelle_text_pruefen(&kopf(None), Some(6), &sh()).is_err());
    assert!(zelle_text_pruefen(&kopf(Some(7)), Some(6), &sh()).is_err());
    // the part without the feature: a word names the cell
    assert!(zelle_text_pruefen(&kopf(Some(6)), None, &sh()).is_err());
}

#[test]
fn text_mit_dem_teil_zweimal() {
    let mut k = kopf(Some(6));
    let stelle = k.iter().position(|x| x == "--remount-ro").expect("end");
    let teil = zelle_teil(6, &sh());
    k.splice(stelle..stelle, teil);
    assert!(zelle_text_pruefen(&k, Some(6), &sh()).is_err());
}

#[test]
fn text_mit_dem_teil_vor_dem_privaten_run_oder_nach_dem_ende() {
    let mut vorher = w(&["--unshare-user", "--ro-bind", "/usr", "/usr"]);
    vorher.extend(zelle_teil(6, &sh()));
    vorher.extend(w(&[
        "--tmpfs",
        "/run",
        "--remount-ro",
        "/dev",
        "--remount-ro",
        "/run",
        "--remount-ro",
        "/",
    ]));
    assert!(zelle_text_pruefen(&vorher, Some(6), &sh()).is_err());
    let mut nachher = kopf(None);
    nachher.extend(zelle_teil(6, &sh()));
    assert!(zelle_text_pruefen(&nachher, Some(6), &sh()).is_err());
    let mut ohne_run = w(&["--unshare-user"]);
    ohne_run.extend(zelle_teil(6, &sh()));
    ohne_run.extend(w(&["--remount-ro", "/"]));
    assert!(zelle_text_pruefen(&ohne_run, Some(6), &sh()).is_err());
    let mut ohne_ende = w(&["--tmpfs", "/run"]);
    ohne_ende.extend(zelle_teil(6, &sh()));
    assert!(zelle_text_pruefen(&ohne_ende, Some(6), &sh()).is_err());
    // only the pair `--tmpfs /run` opens the private /run: another tmpfs or another option on /run before the part does not
    for frueher in [["--tmpfs", "/tmp"], ["--dir", "/run"]] {
        let mut k = w(&["--unshare-user"]);
        k.extend(w(&frueher));
        k.extend(zelle_teil(6, &sh()));
        k.extend(w(&[
            "--tmpfs",
            "/run",
            "--remount-ro",
            "/dev",
            "--remount-ro",
            "/",
        ]));
        assert_eq!(
            zelle_text_pruefen(&k, Some(6), &sh()),
            Err(Fehler::Verboten("the cell outside the private /run")),
            "{frueher:?}"
        );
    }
}

#[test]
fn text_mit_einem_frueheren_nur_lesenden_ordner_gilt() {
    // opencode: an empty folder of the home is made read-only right after the home, before the part of the cell
    let mut k = kopf(Some(6));
    let run = k.iter().position(|x| x == "/run").expect("run");
    let stelle = run + 1;
    k.splice(stelle..stelle, w(&["--remount-ro", "/home/u/.opencode"]));
    assert_eq!(zelle_text_pruefen(&k, Some(6), &sh()), Ok(()));
}

#[test]
fn text_mit_einem_fremden_wort_der_zelle() {
    for fremd in [
        w(&["--bind", "/x", "/run/wb-zelle/usr/bin/bash"]),
        w(&["--ro-bind", "/x", "/run/wb-zelle"]),
        w(&["--ro-bind", "/usr/bin/dash", "/usr/bin/bash"]),
        w(&[
            "--ro-bind",
            "/usr/lib/werkbank/werkbank-zelle",
            "/usr/bin/env",
        ]),
        w(&["--symlink", "/x", "/usr/bin/sh"]),
    ] {
        // before the private /run, so that only the foreign word makes the text fail
        let mut k = kopf(Some(6));
        k.splice(1..1, fremd.clone());
        assert_eq!(
            zelle_text_pruefen(&k, Some(6), &sh()),
            Err(Fehler::Verboten("a word of the profile names the cell")),
            "{fremd:?}"
        );
        let mut ohne = kopf(None);
        let stelle = ohne.iter().position(|x| x == "--remount-ro").expect("end");
        ohne.splice(stelle..stelle, fremd.clone());
        assert!(zelle_text_pruefen(&ohne, None, &sh()).is_err(), "{fremd:?}");
    }
}

#[test]
fn orte_unter_usr_im_programmordner_oder_im_paket() {
    let programm =
        pfade(&["/home/u/.local/share/mise/installs/node/22/lib/node_modules/opencode-ai"]);
    let paket = Path::new("/home/u/.cache/copilot/pkg/linux-x64/1.0.116");
    let gut = pfade(&[
        "/usr/lib/node_modules/@mariozechner/pi-coding-agent",
        "/usr/local/lib/node_modules/x",
        "/home/u/.local/share/mise/installs/node/22/lib/node_modules/opencode-ai",
        "/home/u/.local/share/mise/installs/node/22/lib/node_modules/opencode-ai/bin",
        "/home/u/.cache/copilot/pkg/linux-x64/1.0.116",
    ]);
    assert_eq!(orte_pruefen(&gut, &programm, Some(paket)), Ok(()));
    assert_eq!(orte_pruefen(&[], &[], None), Ok(()));
}

#[test]
fn orte_ausserhalb_oder_ueber_dem_system_werden_abgewiesen() {
    let programm = pfade(&["/opt/oc"]);
    let paket = Path::new("/home/u/.cache/copilot/pkg/linux-x64/1.0.116");
    for schlecht in [
        "/usr",
        "/usr/lib",
        "/usr/bin",
        "/usr/local",
        "/usr/lib/werkbank",
        "/usr/lib/werkbank/werkbank-zelle",
        "/opt",
        "/home/u/arbeit",
        "/home/u/.cache/copilot/pkg/linux-x64",
        "usr/lib/node_modules/x",
        "/usr/lib/node_modules/x/",
        "/usr/lib/../lib/node_modules/x",
    ] {
        assert_eq!(
            orte_pruefen(&pfade(&[schlecht]), &programm, Some(paket)),
            Err(Fehler::BeschreibungUngueltig("zelle_verboten")),
            "{schlecht}"
        );
    }
    let doppelt = pfade(&["/usr/lib/node_modules/x", "/usr/lib/node_modules/x"]);
    assert!(orte_pruefen(&doppelt, &[], None).is_err());
    // the place of the package counts only with a package
    assert!(
        orte_pruefen(
            &pfade(&["/home/u/.cache/copilot/pkg/linux-x64/1.0.116"]),
            &[],
            None
        )
        .is_err()
    );
}

#[test]
fn orte_hoechstens_so_viele_wie_die_liste_fasst() {
    let viele: Vec<PathBuf> = (0..VERBOTEN_MAX)
        .map(|i| PathBuf::from(format!("/usr/lib/node_modules/p{i}")))
        .collect();
    assert_eq!(orte_pruefen(&viele, &[], None), Ok(()));
    let paket = Path::new("/h/.cache/copilot/pkg/linux-x64/1.0.116");
    assert!(orte_pruefen(&viele, &[], Some(paket)).is_err());
    assert!(orte_pruefen(&viele[1..], &[], Some(paket)).is_ok());
}

#[test]
fn orte_mit_dem_paket_von_copilot() {
    let ziel = Path::new("/h/.cache/copilot/pkg/linux-x64/1.0.116");
    let quelle = Path::new("/var/lib/werkbank/copilot/1.0.116");
    let verboten = pfade(&[
        "/usr/lib/node_modules/x",
        "/h/.cache/copilot/pkg/linux-x64/1.0.116/prebuilds",
    ]);
    assert_eq!(
        orte(&verboten, Some((ziel, quelle))),
        vec![
            (PathBuf::from(ziel), PathBuf::from(quelle)),
            (
                PathBuf::from("/h/.cache/copilot/pkg/linux-x64/1.0.116/prebuilds"),
                PathBuf::from("/var/lib/werkbank/copilot/1.0.116/prebuilds")
            ),
            (
                PathBuf::from("/usr/lib/node_modules/x"),
                PathBuf::from("/usr/lib/node_modules/x")
            ),
        ]
    );
    // the place of the package itself takes the source as it is, as text too (no trailing slash: `PathBuf` compares by
    // segments and would not see one)
    let ort = pfade(&["/h/.cache/copilot/pkg/linux-x64/1.0.116"]);
    let alle = orte(&ort, Some((ziel, quelle)));
    assert_eq!(alle.len(), 1);
    assert_eq!(alle[0].1.to_str(), quelle.to_str());
    // without forbidden places no cell, also with a package
    assert_eq!(orte(&[], Some((ziel, quelle))), Vec::new());
    assert_eq!(
        orte(&pfade(&["/usr/lib/node_modules/x"]), None),
        vec![(
            PathBuf::from("/usr/lib/node_modules/x"),
            PathBuf::from("/usr/lib/node_modules/x")
        )]
    );
    // the place of the package named in the list too stands once
    let mit = pfade(&["/h/.cache/copilot/pkg/linux-x64/1.0.116"]);
    assert_eq!(orte(&mit, Some((ziel, quelle))).len(), 1);
}

#[test]
fn liste_mit_den_kennungen_der_quellen() {
    let orte = vec![
        (PathBuf::from("/h/pkg"), PathBuf::from("/var/q")),
        (
            PathBuf::from("/usr/lib/node_modules/fehlt"),
            PathBuf::from("/usr/lib/node_modules/fehlt"),
        ),
        (
            PathBuf::from("/usr/lib/node_modules/x"),
            PathBuf::from("/usr/lib/node_modules/x"),
        ),
    ];
    let mut gefragt = Vec::new();
    let text = liste_text(&orte, |q| {
        gefragt.push(q.to_path_buf());
        match q.to_str() {
            Some("/var/q") => Some((5, 9)),
            Some("/usr/lib/node_modules/x") => Some((2049, 77)),
            _ => None,
        }
    })
    .expect("text");
    assert_eq!(text, "5 9 /h/pkg\n2049 77 /usr/lib/node_modules/x\n");
    assert_eq!(
        gefragt,
        orte.iter().map(|(_, q)| q.clone()).collect::<Vec<_>>()
    );
    assert_eq!(verboten_lesen(text.as_bytes()).map(|l| l.len()), Ok(2));
    assert_eq!(liste_text(&[], |_| None), Ok(String::new()));
    let schlecht = vec![(PathBuf::from("x"), PathBuf::from("/q"))];
    assert_eq!(
        liste_text(&schlecht, |_| Some((1, 1))),
        Err(Fehler::QuelleUnbrauchbar("list of the cell"))
    );
}

// The wiring into the description and the profile (contract 1, "Werkzeug-Zelle").

fn muster() -> Beschreibung {
    use crate::beschreibung::{System, Umgebung, Zustand};
    Beschreibung {
        harness: "claude".to_owned(),
        arbeitsordner: PathBuf::from("/srv/arbeit/p"),
        programmordner: pfade(&["/home/u/.local/bin", "/home/u/.local/share/claude"]),
        zustand: Zustand {
            host: PathBuf::from("/var/tmp/z/s-1"),
            name: ".claude".to_owned(),
            fortsetzen: false,
            gespraech: None,
        },
        heim: PathBuf::from("/home/u"),
        such_socket: PathBuf::from("/var/tmp/k/s-1/such.sock"),
        modell_socket: Some(PathBuf::from("/var/tmp/k/s-1/modell.sock")),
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
            path: "/home/u/.local/bin:/usr/bin".to_owned(),
            term: "xterm-256color".to_owned(),
            lang: "C.UTF-8".to_owned(),
            tmpdir: "/tmp".to_owned(),
        },
        geschuetzt: pfade(&["/srv/vault"]),
        argv: w(&["/home/u/.local/bin/claude", "--model", "m"]),
        marke_vorlader: None,
        git: None,
        system: System::usr_merge(1000),
        zelle_verboten: Vec::new(),
    }
}

fn mit_zelle() -> Beschreibung {
    let mut b = muster();
    b.zelle_verboten = pfade(&[
        "/home/u/.local/share/claude/node_modules/x",
        "/usr/lib/node_modules/opencode-ai",
    ]);
    b
}

#[test]
fn ohne_verbotene_orte_hat_das_profil_kein_wort_der_zelle() {
    let b = muster();
    assert_eq!(zelle_fd(&b), None);
    assert_eq!(teil_fuer(&b), Vec::<String>::new());
    let p = crate::profil::Profil::bauen(&b).expect("valid");
    assert!(!p.argumente().iter().any(|a| a.contains("wb-zelle")));
    let gebunden = p.argumente_gebunden();
    let i = gebunden.iter().position(|a| a == "--").expect("end");
    assert_eq!(gebunden[i + 1], "/usr/bin/sh");
}

#[test]
fn mit_verbotenen_orten_steht_der_teil_vor_dem_ende_und_der_anker_ruft_die_echte_shell() {
    let b = mit_zelle();
    assert_eq!(zelle_fd(&b), Some(ZELLE_FD));
    assert_eq!(teil_fuer(&b), zelle_teil(ZELLE_FD, &b.system.zelle_shells));
    let p = crate::profil::Profil::bauen(&b).expect("valid");
    let args = p.argumente();
    let teil = zelle_teil(ZELLE_FD, &b.system.zelle_shells);
    let start = args
        .windows(teil.len())
        .position(|f| f == teil.as_slice())
        .expect("part of the cell");
    assert_eq!(
        args[start + teil.len()..start + teil.len() + 2],
        w(&["--remount-ro", "/dev"])
    );
    let ohne: Vec<String> = args[..start]
        .iter()
        .chain(&args[start + teil.len()..])
        .cloned()
        .collect();
    assert_eq!(
        ohne,
        crate::profil::Profil::bauen(&muster())
            .expect("valid")
            .argumente(),
        "the cell adds its part and nothing else"
    );
    let gebunden = p.argumente_gebunden();
    let i = gebunden.iter().position(|a| a == "--").expect("end");
    assert_eq!(gebunden[i + 1], ANKER_SHELL);
}

#[test]
fn die_liste_liegt_ueber_den_datendateien_und_dem_kanal_der_marke() {
    let mut b = mit_zelle();
    b.daten = vec![
        crate::beschreibung::Daten {
            quelle: PathBuf::from("/q/a"),
            ziel: PathBuf::from("/z/a"),
        };
        2
    ];
    // the most data files of one description end below the channel of the mark, and the list lies above it
    assert_eq!(ZELLE_FD, 9);
    assert!(
        crate::DATEN_FD + i32::try_from(crate::DATEN_JE_BESCHREIBUNG).expect("few")
            <= crate::MARKE_FD
    );
    assert_eq!(zelle_fd(&b), Some(ZELLE_FD));
    assert_eq!(teil_fuer(&b), zelle_teil(ZELLE_FD, &b.system.zelle_shells));
}

#[test]
fn ein_ort_ausserhalb_wird_beim_bauen_abgewiesen() {
    let mut b = mit_zelle();
    b.zelle_verboten.push(PathBuf::from("/srv/arbeit/p/kopie"));
    assert_eq!(
        crate::profil::Profil::bauen(&b).map(|_| ()),
        Err(Fehler::BeschreibungUngueltig("zelle_verboten"))
    );
    assert_eq!(
        beschreibung_pruefen(&b),
        Err(Fehler::BeschreibungUngueltig("zelle_verboten"))
    );
    assert_eq!(beschreibung_pruefen(&mit_zelle()), Ok(()));
}

#[test]
fn die_orte_der_beschreibung_mit_und_ohne_paket() {
    let mut b = mit_zelle();
    assert_eq!(beschreibung_orte(&b), orte(&b.zelle_verboten, None));
    b.paket = Some(crate::beschreibung::Paket {
        quelle: PathBuf::from("/home/u/.cache/copilot/pkg/linux-x64/1.0.116"),
        plattform: "linux-x64".to_owned(),
        fassung: "1.0.116".to_owned(),
    });
    let ziel = crate::beschreibung::paket_ziel(&b.heim, "linux-x64", "1.0.116");
    let quelle = PathBuf::from("/home/u/.cache/copilot/pkg/linux-x64/1.0.116");
    assert_eq!(
        beschreibung_orte(&b),
        orte(&b.zelle_verboten, Some((ziel.as_path(), quelle.as_path())))
    );
    assert!(beschreibung_orte(&b).contains(&(ziel.clone(), quelle)));
    // a place below the package is allowed only with the package
    let unten = ziel.join("index.js");
    b.zelle_verboten.push(unten.clone());
    assert_eq!(beschreibung_pruefen(&b), Ok(()));
    b.paket = None;
    assert_eq!(
        beschreibung_pruefen(&b),
        Err(Fehler::BeschreibungUngueltig("zelle_verboten"))
    );
}

#[test]
fn die_textform_traegt_die_verbotenen_orte() {
    let b = mit_zelle();
    let text = crate::eingabe::beschreibung_schreiben(&b);
    assert!(text.ends_with(
        ",\"zelle_verboten\":[\"/home/u/.local/share/claude/node_modules/x\",\"/usr/lib/node_modules/opencode-ai\"]}"
    ));
    assert_eq!(
        crate::eingabe::beschreibung_lesen(text.as_bytes(), b.system.clone()),
        Some(b.clone())
    );
    let leer = crate::eingabe::beschreibung_schreiben(&muster());
    assert!(leer.ends_with(",\"zelle_verboten\":[]}"));
    // the field is required: without it, or with a wrong type, the text is refused
    let ohne = leer.replace(",\"zelle_verboten\":[]", "");
    assert_eq!(
        crate::eingabe::beschreibung_lesen(ohne.as_bytes(), b.system.clone()),
        None
    );
    let falsch = leer.replace("\"zelle_verboten\":[]", "\"zelle_verboten\":[1]");
    assert_eq!(
        crate::eingabe::beschreibung_lesen(falsch.as_bytes(), b.system),
        None
    );
}

#[test]
fn ohne_landlock_startet_keine_sitzung_mit_zelle() {
    let gefragt = std::cell::Cell::new(0);
    let frage = |da: bool| {
        let g = &gefragt;
        move || {
            g.set(g.get() + 1);
            da
        }
    };
    assert_eq!(
        landlock_pruefen(&mit_zelle(), frage(false)),
        Err(Fehler::LandlockFehlt)
    );
    assert_eq!(landlock_pruefen(&mit_zelle(), frage(true)), Ok(()));
    assert_eq!(gefragt.get(), 2);
    // without forbidden places the kernel is not asked
    assert_eq!(landlock_pruefen(&muster(), frage(false)), Ok(()));
    assert_eq!(gefragt.get(), 2);
}

#[test]
fn die_zelle_liegt_ueber_den_echten_dateien_der_shells() {
    // Arch: `sh` is `bash`, one file
    assert_eq!(
        zelle_teil(6, &w(&["/usr/bin/bash"]))[6..9],
        w(&[
            "--ro-bind",
            "/usr/lib/werkbank/werkbank-zelle",
            "/usr/bin/bash"
        ])
    );
    assert_eq!(zelle_teil(6, &w(&["/usr/bin/bash"])).len(), 14);
    let mut b = mit_zelle();
    assert_eq!(beschreibung_pruefen(&b), Ok(()));
    for fremd in [
        w(&[]),
        w(&["/usr/bin/bash", "/usr/bin/busybox"]),
        w(&["/usr/bin/sh"]),
    ] {
        b.system.zelle_shells = fremd.clone();
        assert_eq!(
            beschreibung_pruefen(&b),
            Err(Fehler::QuelleUnbrauchbar("shell of the cell")),
            "{fremd:?}"
        );
        assert!(crate::profil::Profil::bauen(&b).is_err(), "{fremd:?}");
    }
    b.system.zelle_shells = sh();
    assert_eq!(beschreibung_pruefen(&b), Ok(()));
    // a git of the system beside the shells is allowed; git alone, or a git elsewhere, is not
    for git in [
        "/usr/bin/git",
        "/usr/lib/git-core/git",
        "/opt/werkzeug/bin/git",
    ] {
        b.system.zelle_shells = w(&["/usr/bin/bash", git]);
        assert_eq!(beschreibung_pruefen(&b), Ok(()), "{git}");
    }
    for fremd in [
        w(&["/usr/bin/git"]),
        w(&["/usr/bin/bash", "/opt/git/bin/git2"]),
        w(&["/usr/bin/bash", "git"]),
    ] {
        b.system.zelle_shells = fremd.clone();
        assert_eq!(
            beschreibung_pruefen(&b),
            Err(Fehler::QuelleUnbrauchbar("shell of the cell")),
            "{fremd:?}"
        );
    }
    b.system.zelle_shells = sh();
    // without forbidden places the shells are not asked
    let mut ohne = muster();
    ohne.system.zelle_shells = Vec::new();
    assert_eq!(beschreibung_pruefen(&ohne), Ok(()));
    assert!(crate::profil::Profil::bauen(&ohne).is_ok());
}

#[test]
fn ein_git_aus_path_kommt_in_die_zelle_wenn_seine_quelle_derselbe_pfad_ist() {
    let mut b = mit_zelle();
    b.system.zelle_shells = w(&["/usr/bin/bash", "/usr/bin/git"]);
    // already covered: nothing new, also with another source (the cell lies over it in the finished profile)
    assert_eq!(
        git_aufnehmen(
            &mut b,
            vec![(
                PathBuf::from("/usr/bin/git"),
                Some(PathBuf::from(ZELLE_PROGRAMM))
            )]
        ),
        Ok(())
    );
    assert_eq!(b.system.zelle_shells, w(&["/usr/bin/bash", "/usr/bin/git"]));
    // a git of a tool folder joins, sorted, once
    let neu = (
        PathBuf::from("/opt/werkzeug/bin/git"),
        Some(PathBuf::from("/opt/werkzeug/bin/git")),
    );
    assert_eq!(git_aufnehmen(&mut b, vec![neu.clone(), neu]), Ok(()));
    assert_eq!(
        b.system.zelle_shells,
        w(&["/opt/werkzeug/bin/git", "/usr/bin/bash", "/usr/bin/git"])
    );
    assert_eq!(beschreibung_pruefen(&b), Ok(()));
    // a source elsewhere or none, or a place that is no git, ends the start
    for (ort, quelle) in [
        ("/opt/x/bin/git", Some("/srv/anders/git")),
        ("/opt/x/bin/git", None),
        ("/opt/x/bin/git2", Some("/opt/x/bin/git2")),
    ] {
        let mut c = mit_zelle();
        assert_eq!(
            git_aufnehmen(
                &mut c,
                vec![(PathBuf::from(ort), quelle.map(PathBuf::from))]
            ),
            Err(Fehler::QuelleUnbrauchbar("git of the cell")),
            "{ort}"
        );
    }
    // the check before the start: every git found must be covered
    let gefunden = vec![(PathBuf::from("/opt/werkzeug/bin/git"), None)];
    assert_eq!(git_gedeckt(&b, &gefunden), Ok(()));
    assert_eq!(
        git_gedeckt(&mit_zelle(), &gefunden),
        Err(Fehler::QuelleUnbrauchbar("git outside the cell"))
    );
    assert_eq!(git_gedeckt(&mit_zelle(), &[]), Ok(()));
}

#[test]
fn eine_shell_im_path_muss_unter_der_zelle_liegen() {
    let mut b = mit_zelle();
    b.system.zelle_shells = w(&["/usr/bin/bash", "/usr/bin/dash", "/usr/bin/git"]);
    let p = |t: &str| PathBuf::from(t);
    assert_eq!(
        shells_gedeckt(&b, &[p("/usr/bin/bash"), p("/usr/bin/dash")]),
        Ok(())
    );
    assert_eq!(shells_gedeckt(&b, &[]), Ok(()));
    for fremd in ["/usr/local/bin/bash", "/opt/w/bin/sh", "/usr/bin/git"] {
        assert_eq!(
            shells_gedeckt(&b, &[p("/usr/bin/bash"), p(fremd)]),
            Err(Fehler::QuelleUnbrauchbar("shell outside the cell")),
            "{fremd}"
        );
    }
}

/// A bind between the part and the read-only end names no place of the cell and still hides the cell over the shells.
#[test]
fn eine_einbindung_nach_dem_teil_endet_die_pruefung() {
    for spaeter in [
        w(&["--ro-bind", "/x", "/usr"]),
        w(&["--tmpfs", "/usr/bin"]),
        w(&["--ro-bind", "/a", "/a"]),
    ] {
        let mut k = kopf(Some(6));
        let ende = k.iter().position(|x| x == "--remount-ro").expect("end");
        k.splice(ende..ende, spaeter.clone());
        assert_eq!(
            zelle_text_pruefen(&k, Some(6), &sh()),
            Err(Fehler::Verboten(
                "a word between the cell and the read-only end"
            )),
            "{spaeter:?}"
        );
        // counter probe: the same words before the part leave the text valid
        let mut vorher = kopf(Some(6));
        let run = vorher.iter().position(|x| x == "/run").expect("run");
        let stelle = run + 1;
        vorher.splice(stelle..stelle, spaeter.clone());
        assert_eq!(
            zelle_text_pruefen(&vorher, Some(6), &sh()),
            Ok(()),
            "{spaeter:?}"
        );
    }
}

/// N1: without merged `/usr` a real `/bin/bash` lies beside `/usr/bin/bash`, outside the cell; counter probes: the links
/// of Ubuntu and Arch, an absent `/sbin`, and no forbidden places.
#[test]
fn ohne_usr_merge_endet_die_zelle_den_start() {
    let mut b = mit_zelle();
    assert_eq!(beschreibung_pruefen(&b), Ok(()));
    let paar = |a: &str, z: &str| (a.to_owned(), z.to_owned());
    let links = b.system.symlinks.clone();
    for (ort, text) in [
        ("/bin", "usr/bin"),
        ("/bin", "/usr/bin"),
        ("/sbin", "usr/sbin"),
        ("/sbin", "/usr/sbin"),
        ("/sbin", "usr/bin"),
    ] {
        b.system.symlinks = links.iter().filter(|(_, z)| z != ort).cloned().collect();
        b.system.symlinks.push(paar(text, ort));
        assert_eq!(beschreibung_pruefen(&b), Ok(()), "{ort} {text}");
    }
    for ort in ["/bin", "/sbin"] {
        b.system.symlinks = links.iter().filter(|(_, z)| z != ort).cloned().collect();
        assert_eq!(beschreibung_pruefen(&b), Ok(()), "without {ort}");
        b.system.symlinks.push(paar("usr/local/bin", ort));
        assert_eq!(
            beschreibung_pruefen(&b),
            Err(Fehler::QuelleUnbrauchbar("/bin or /sbin outside /usr")),
            "link {ort}"
        );
        b.system.symlinks = links.iter().filter(|(_, z)| z != ort).cloned().collect();
        b.system.ro_binds.push(paar(ort, ort));
        assert_eq!(
            beschreibung_pruefen(&b),
            Err(Fehler::QuelleUnbrauchbar("/bin or /sbin outside /usr")),
            "folder {ort}"
        );
        assert!(crate::profil::Profil::bauen(&b).is_err(), "folder {ort}");
        b.system.ro_binds.pop();
        b.system.symlinks = links.clone();
    }
    // without forbidden places the layout is not asked
    let mut ohne = muster();
    ohne.system.symlinks.retain(|(_, z)| z != "/bin");
    ohne.system.ro_binds.push(paar("/bin", "/bin"));
    assert_eq!(beschreibung_pruefen(&ohne), Ok(()));
}
