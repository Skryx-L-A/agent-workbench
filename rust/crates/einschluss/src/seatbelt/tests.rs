//! Unit tests of the macOS profile. The cases of the contract run in `tests/seatbelt_faelle.rs`.

use super::*;

const T: &str = "/private/var/folders/km/q91vhlyd07g52zp_kk41t3740000gn/T/";
const HEIM: &str = "/Users/beispiel";
const ZUSTAND: &str = "/Users/beispiel/Library/Application Support/werkbank/heime/s-1";

fn beispiel() -> MacBeschreibung {
    MacBeschreibung {
        harness: "claude".into(),
        arbeitsordner: "/Users/beispiel/Projekte/projekt".into(),
        programmordner: vec!["/Users/beispiel/.local/share/claude".into()],
        sitzungsheim: ZUSTAND.into(),
        heim: HEIM.into(),
        such_socket: format!("{T}wbs/6a840baf5d8c3ff2/such.sock"),
        merkmal: "/private/var/db/werkbank/dienst/501/merkmal/s-1/kennung".into(),
        sitzungsports: Sitzungsports {
            modellweg: Some(41001),
            ausgang: None,
        },
        umgebung: MacUmgebung {
            home: ZUSTAND.into(),
            path: "/Users/beispiel/.local/share/claude:/usr/bin:/bin".into(),
            term: "xterm-256color".into(),
            lang: "de_DE.UTF-8".into(),
            tmpdir: format!("{ZUSTAND}/tmp"),
        },
        geschuetzt: vec!["/Users/beispiel/Knowledge".into()],
        argv: vec!["/Users/beispiel/.local/share/claude/claude".into()],
        git: None,
    }
}

fn mit_git(objekte: Option<&str>, ausgabe: Option<&str>) -> MacBeschreibung {
    let mut b = beispiel();
    b.umgebung.path = format!("/Users/beispiel/.local/share/claude:{CLT_BIN}:/usr/bin:/bin");
    b.git = Some(MacGit {
        repo: "/Users/beispiel/Code/repo".into(),
        objekte: objekte.map(str::to_owned),
        hookordner: "/Library/Application Support/Werkbank/hooks".into(),
        ausgabe: ausgabe.map(str::to_owned),
    });
    b
}

#[test]
fn the_profile_starts_and_ends_as_the_contract_says() {
    let p = bauen(&beispiel()).expect("valid");
    let z: Vec<&str> = p.text().lines().collect();
    assert_eq!(
        z[..3],
        ["(version 1)", "(deny default)", "(import \"system.sb\")"]
    );
    assert!(z[z.len() - 1].starts_with("(allow file-write-data (literal "));
    assert!(z[z.len() - 3].starts_with("(deny sysctl-read"));
    assert!(p.text().ends_with('\n'));
    assert!(text_pruefen(p.text(), HEIM));
    assert!(p.text().contains("(literal \"/\")"));
    assert!(
        p.text()
            .contains("(allow network-outbound (remote ip \"localhost:41001\"))\n")
    );
}

#[test]
fn version_2_refuses_link_forms_and_a_socket_outside_the_temp_folder() {
    let mut b = beispiel();
    b.arbeitsordner = "/tmp/projekt".into();
    assert!(matches!(bauen(&b), Err(Fehler::BeschreibungUngueltig(_))));
    let mut b = beispiel();
    b.such_socket = "/Users/beispiel/.wbs/s-1/such.sock".into();
    assert!(matches!(bauen(&b), Err(Fehler::BeschreibungUngueltig(_))));
    // version 1 alone takes the old place
    assert!(bauen_fassung_1(&b).is_ok());
}

#[test]
fn the_field_git_gives_exactly_the_two_lines_after_the_working_folder() {
    let p = bauen(&mit_git(
        Some("/Users/beispiel/Code/repo/.git/objects"),
        None,
    ))
    .expect("valid");
    let z: Vec<&str> = p.text().lines().collect();
    let i = z
        .iter()
        .position(|l| {
            l.starts_with("(allow file-read* file-write* (subpath \"/Users/beispiel/Projekte")
        })
        .expect("release of the working folder");
    assert_eq!(
        z[i + 1],
        "(allow file-read* (subpath \"/Users/beispiel/Code/repo/.git/objects\"))"
    );
    assert_eq!(
        z[i + 2],
        "(allow file-read-metadata (literal \"/Users/beispiel/Code/repo\") (literal \"/Users/beispiel/Code/repo/.git\"))"
    );
    assert!(z[i + 3].starts_with("(allow network-outbound"));
    // a full copy has no line, the run of the bundle one more
    let voll = bauen(&mit_git(None, None)).expect("valid");
    assert!(!voll.text().contains("Code/repo"));
    let buendel = bauen(&mit_git(
        None,
        Some("/Users/beispiel/werkbank-zustand/agenten/ausgabe"),
    ))
    .expect("valid");
    assert!(buendel
        .text()
        .contains("(allow file-read* file-write* (subpath \"/Users/beispiel/werkbank-zustand/agenten/ausgabe\"))"));
    // version 1 knows no field git
    let f1 = bauen_fassung_1(&mit_git(
        Some("/Users/beispiel/Code/repo/.git/objects"),
        None,
    ))
    .expect("valid");
    assert!(!f1.text().contains("Code/repo"));
}

#[test]
fn the_field_git_refuses_wrong_forms() {
    for b in [
        mit_git(Some("/Users/beispiel/Code/repo/.git"), None),
        mit_git(Some("/objects"), None),
        mit_git(Some("/tmp/repo/.git/objects"), None),
        {
            let mut b = mit_git(Some("/Users/beispiel/Code/repo/.git/objects"), None);
            b.umgebung.path = format!("/usr/bin:{CLT_BIN}");
            b
        },
        {
            let mut b = mit_git(Some("/Users/beispiel/Code/repo/.git/objects"), None);
            b.arbeitsordner = "/Users/beispiel/Code/repo/agent".into();
            b
        },
        {
            let mut b = mit_git(Some("/Users/beispiel/Code/repo/.git/objects"), None);
            b.git.as_mut().expect("git").hookordner = "/Users/beispiel/Code/repo/.git/hooks".into();
            b
        },
    ] {
        assert!(
            matches!(bauen(&b), Err(Fehler::BeschreibungUngueltig(_))),
            "{:?}",
            b.git
        );
    }
}

#[test]
fn the_text_check_normalizes_white_space_and_refuses_rules_without_filter() {
    let gut = bauen(&beispiel()).expect("valid").text().to_owned();
    for zusatz in [
        "(allow network-outbound )",
        "(allow\tnetwork-outbound)",
        "(allow network-outbound\n)",
        "( allow default)",
        "(allow signal )",
        "(allow file-read* (subpath \"/Users\"))",
    ] {
        let mut z: Vec<&str> = gut.lines().collect();
        let n = z.len();
        z.insert(n - 3, zusatz);
        let text = format!("{}\n", z.join("\n"));
        assert!(!text_pruefen(&text, HEIM), "{zusatz:?}");
    }
    let mut z: Vec<&str> = gut.lines().collect();
    let n = z.len();
    z.insert(
        n - 3,
        "(allow network-outbound (remote ip \"localhost:41003\"))",
    );
    assert!(text_pruefen(&format!("{}\n", z.join("\n")), HEIM));
}

#[test]
fn normalized_text_and_lines_follow_the_reference() {
    assert_eq!(normalisiert("(allow \t\n  x )"), "(allow x)");
    assert_eq!(zeilen("a\r\nb\rc\u{2028}d\n"), ["a", "b", "c", "d"]);
    assert_eq!(
        filterlose_regeln("(allow a b) (allow c (x)) (allow d)"),
        ["a b", "d"]
    );
    assert_eq!(vorfahren("/a/b"), ["/a", "/"]);
}

#[test]
fn the_barrier_has_a_direction() {
    assert_eq!(
        grenze(Richtung::Freigabe, "/Users/b/P", "/Users/b/P/x"),
        Ok(true)
    );
    assert_eq!(
        grenze(Richtung::Freigabe, "/Users/b/P", "/Users/b/p/x"),
        Ok(false)
    );
    assert_eq!(
        grenze(Richtung::Freigabe, "/Users/b/P", "/Users/b/P"),
        Ok(false)
    );
    assert_eq!(
        grenze(Richtung::Sperre, "/Users/b/K", "/Users/B/k/x"),
        Ok(true)
    );
    assert_eq!(
        grenze(
            Richtung::Sperre,
            "/Users/b/\u{dc}bung",
            "/Users/b/u\u{308}bung"
        ),
        Ok(true)
    );
    assert_eq!(
        grenze(Richtung::Sperre, "/Users/b/Know", "/Users/b/Knowledge"),
        Ok(false)
    );
    assert_eq!(
        grenze(Richtung::Sperre, "/private/tmp/x", "/tmp/x"),
        Err(Unaufgeloest)
    );
    assert_eq!(falten("Stra\u{df}e"), "strasse");
}

#[test]
fn the_search_socket_has_87_bytes_at_the_measured_temp_folder() {
    let p = such_socket_pfad(T, "s-1").expect("valid");
    assert_eq!(p, format!("{T}wbs/6a840baf5d8c3ff2/such.sock"));
    assert_eq!(p.len(), 87);
    assert_eq!(
        such_socket_pfad(&T[..T.len() - 1], "s-1"),
        Err(SockpfadFehler::OrtFremd)
    );
    assert_eq!(such_socket_pfad(T, "S-1"), Err(SockpfadFehler::SitzungForm));
    let lang = format!("/private/var/folders/km/{}/T/", "q".repeat(60));
    assert_eq!(such_socket_pfad(&lang, "s-1"), Err(SockpfadFehler::ZuLang));
}
