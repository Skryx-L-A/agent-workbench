//! The pure parts of the macOS start, on every platform.

use super::{
    EPERM, argumente, gegen_pfad, kanarien_urteilen, merkmal_urteilen, programm_gut, umgebung,
};
use crate::Fehler;
use crate::seatbelt::{MacBeschreibung, MacGit, MacUmgebung};

fn beschreibung() -> MacBeschreibung {
    MacBeschreibung {
        umgebung: MacUmgebung {
            home: "/Users/p/s".into(),
            path: "/usr/bin:/bin".into(),
            term: "xterm-256color".into(),
            lang: "de_DE.UTF-8".into(),
            tmpdir: "/Users/p/s/tmp".into(),
        },
        ..MacBeschreibung::default()
    }
}

#[test]
fn a_fixed_program_is_good_only_as_a_file_of_root_that_only_root_can_write() {
    assert!(programm_gut(true, true, 0, 0o100_755));
    assert!(
        !programm_gut(false, true, 0, 0o100_755),
        "not at its real path"
    );
    assert!(!programm_gut(true, false, 0, 0o40_755), "no file");
    assert!(!programm_gut(true, true, 501, 0o100_755), "not of root");
    assert!(!programm_gut(true, true, 0, 0o100_757), "others can write");
    assert!(
        !programm_gut(true, true, 0, 0o100_775),
        "the group can write"
    );
    assert!(!programm_gut(true, true, 0, 0o100_644), "not executable");
}

#[test]
fn the_environment_has_the_six_variables_and_nothing_else() {
    let u = umgebung(&beschreibung(), &[]).expect("valid");
    let namen: Vec<&str> = u.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        namen,
        [
            "HOME",
            "PATH",
            "TERM",
            "LANG",
            "TMPDIR",
            "CLAUDE_CODE_TMPDIR"
        ]
    );
    assert_eq!(u[5].1, "/Users/p/s/tmp", "CLAUDE_CODE_TMPDIR is TMPDIR");
}

#[test]
fn the_field_git_adds_the_eight_variables_of_git() {
    let mut b = beschreibung();
    b.git = Some(MacGit {
        hookordner: "/Library/Werkbank/hooks".into(),
        ..MacGit::default()
    });
    let u = umgebung(&b, &[]).expect("valid");
    let git: Vec<&(String, String)> = u.iter().filter(|(n, _)| n.starts_with("GIT_")).collect();
    assert_eq!(git.len(), 8);
    assert_eq!(
        git.iter()
            .map(|(n, w)| (n.clone(), w.clone()))
            .collect::<Vec<_>>(),
        crate::git::git_umgebung("/Library/Werkbank/hooks")
    );
}

#[test]
fn only_the_variables_of_the_model_way_and_the_exit_may_be_added_once() {
    let b = beschreibung();
    let gut = [
        (
            "ANTHROPIC_BASE_URL".to_owned(),
            "http://127.0.0.1:4000".to_owned(),
        ),
        ("ANTHROPIC_AUTH_TOKEN".to_owned(), "wbs_x".to_owned()),
        ("HTTPS_PROXY".to_owned(), "http://127.0.0.1:4001".to_owned()),
    ];
    assert_eq!(umgebung(&b, &gut).expect("valid").len(), 9);
    for name in ["SSH_AUTH_SOCK", "DEVELOPER_DIR", "GIT_DIR", "HOME", "PATH"] {
        assert!(
            umgebung(&b, &[(name.to_owned(), "x".to_owned())]).is_err(),
            "{name}"
        );
    }
    let doppelt = [gut[0].clone(), gut[0].clone()];
    assert!(umgebung(&b, &doppelt).is_err(), "twice");
    for wert in ["", "a\nb", "a\u{0}b", "a\u{85}b"] {
        assert!(
            umgebung(&b, &[(gut[0].0.clone(), wert.to_owned())]).is_err(),
            "{wert:?}"
        );
    }
}

#[test]
fn the_canary_line_passes_only_with_read_and_four_times_eperm() {
    assert_eq!(kanarien_urteilen("kanarien a=0 b=1 k=1 c=1 u=1\n"), Ok(()));
    for (zeile, nummer) in [
        ("kanarien a=13 b=1 k=1 c=1 u=1", "1:"),
        ("kanarien a=0 b=0 k=1 c=1 u=1", "2:"),
        ("kanarien a=0 b=13 k=1 c=1 u=1", "2:"),
        ("kanarien a=0 b=1 k=0 c=1 u=1", "4:"),
        ("kanarien a=0 b=1 k=1 c=61 u=1", "3:"),
        ("kanarien a=0 b=1 k=1 c=1 u=2", "5:"),
        ("kanarien a=0 b=1 k=1 c=1 u=0", "5:"),
    ] {
        match kanarien_urteilen(zeile) {
            Err(Fehler::Kanarie(was)) => assert!(was.starts_with(nummer), "{zeile}: {was}"),
            other => panic!("{zeile}: {other:?}"),
        }
    }
    for zeile in [
        "",
        "kanarien",
        "kanarien a=0 b=1 k=1 c=1",
        "kanarien a=0 b=1 k=1 c=1 u=1 x=1",
        "kanarien b=1 a=0 k=1 c=1 u=1",
        "kanarien a=0 b=1 k=1 c=1 u=x",
        "anders a=0 b=1 k=1 c=1 u=1",
    ] {
        assert!(
            matches!(kanarien_urteilen(zeile), Err(Fehler::Kanarie(_))),
            "{zeile:?}"
        );
    }
    assert_eq!(EPERM, 1);
}

#[test]
fn canary_six_needs_the_sandbox_the_open_mark_and_the_closed_counter_file() {
    assert_eq!(
        merkmal_urteilen(Some(true), Some(false), Some(true)),
        Ok(())
    );
    for (s, k, g) in [
        (Some(false), Some(false), Some(true)),
        (None, Some(false), Some(true)),
        (Some(true), Some(true), Some(true)),
        (Some(true), None, Some(true)),
        (Some(true), Some(false), Some(false)),
        (Some(true), Some(false), None),
    ] {
        assert!(
            matches!(merkmal_urteilen(s, k, g), Err(Fehler::Kanarie(w)) if w.starts_with("6:")),
            "{s:?} {k:?} {g:?}"
        );
    }
}

#[test]
fn the_counter_file_lies_next_to_the_mark() {
    assert_eq!(
        gegen_pfad("/private/var/db/werkbank/dienst/501/merkmal/s1/kennung").as_deref(),
        Some("/private/var/db/werkbank/dienst/501/merkmal/s1/gegen")
    );
    assert_eq!(gegen_pfad("/kennung"), None);
    assert_eq!(gegen_pfad("kennung"), None);
}

#[test]
fn the_arguments_of_sandbox_exec_put_the_profile_before_the_separator() {
    assert_eq!(
        argumente("/s/seatbelt.sb", &["/h/claude".to_owned(), "-p".to_owned()]),
        ["-f", "/s/seatbelt.sb", "--", "/h/claude", "-p"]
    );
}
