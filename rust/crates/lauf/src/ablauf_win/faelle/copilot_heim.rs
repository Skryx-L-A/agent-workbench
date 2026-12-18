//! The home, the cache and the folder of versions of copilot under Windows (findings 2 and 3 of the review of 16.12.2026;
//! decision of the orchestrator, 17.12.2026): `COPILOT_AUTO_UPDATE=false` in its environment, no entry in
//! `<folder of the container>\.copilot\pkg`, a home of the session for `COPILOT_HOME` with three read-only files, and a new cache
//! of the session for `XDG_CACHE_HOME`, so copilot extracts its package from the checked program at every start. Before
//! 17.12.2026 copilot read and wrote `.copilot` and `.cache` in the folder of the container, which stays from start to start of
//! the project. What copilot 1.0.117 under Windows reads there is not measured (contract `start`, OPEN 84).

use std::cell::RefCell;

use super::super::sitzung::{
    COPILOT_CACHE, COPILOT_HEIM, COPILOT_HEIM_DATEIEN, COPILOT_HEIM_VARIABLE, Harnessordner,
    copilot_pkg, copilot_pkg_pruefen, copilot_umgebung,
};
use super::{
    AC_ORDNER, AC_SID, Attrappe, Ende, KONFIG_T, MODELLWEG, RANGKERN, SITZUNG_T, START, copilot,
    lauf, mit_copilot, ohne_nach, opencode, os, pi, raeumen_ruf, sockel, starter_zeile,
};
use crate::fehler::Fehler;

/// A `copilot` start of the test that reaches the starter.
fn copilot_welt() -> Attrappe {
    let mut s = Attrappe::bis_zum_starter(&copilot());
    mit_copilot(&mut s);
    s
}

/// The environment of the starter of `s`, one `name=value` per entry.
fn umgebung_im_starter(s: &Attrappe) -> Vec<String> {
    let starter = starter_zeile(s).expect("a starter");
    let (_, umgebung) = starter.split_once(" mit ").expect("environment");
    umgebung.split(";;").map(str::to_owned).collect()
}

/// How often `eintrag` stands in `umgebung`.
fn anzahl(umgebung: &[String], eintrag: &str) -> usize {
    umgebung.iter().filter(|v| *v == eintrag).count()
}

/// How many entries of `umgebung` have the name `name`.
fn mit_namen(umgebung: &[String], name: &str) -> usize {
    let vorn = format!("{name}=");
    umgebung.iter().filter(|v| v.starts_with(&vorn)).count()
}

/// The home of copilot in the session folder of the test.
fn heim() -> String {
    format!(r"{SITZUNG_T}\{COPILOT_HEIM}")
}

/// The line of the stand-in for the home, a folder the container writes in.
fn heim_zeile() -> String {
    format!("schreiber {} {AC_SID} ordner", heim())
}

/// The line of the stand-in for a read-only file of the home.
fn datei_zeile(name: &str, text: &str) -> String {
    format!(r"leser {}\{name} {AC_SID} {text}", heim())
}

/// The entries a `copilot` start makes below `sitzungen`, in order: the session folder, its empty read-only `konfig`, the home
/// the container writes in, its three read-only files, then the cache the container writes in.
fn eintraege_soll() -> Vec<String> {
    let mut v = vec![
        format!("sitzungsordner {SITZUNG_T}"),
        format!("leser {KONFIG_T} {AC_SID} ordner"),
        heim_zeile(),
    ];
    for (name, text) in COPILOT_HEIM_DATEIEN {
        v.push(datei_zeile(name, text));
    }
    let cache = format!(r"{SITZUNG_T}\{COPILOT_CACHE}");
    v.push(format!("schreiber {cache} {AC_SID} ordner"));
    v
}

/// Every start of `copilot`, also one of version 1 without a conversation, gets its session folder with its home and its cache,
/// in this order and before the starter; the environment names the home in `COPILOT_HOME` and the cache in `XDG_CACHE_HOME`,
/// each once. After the starter every entry goes again, backwards, then the tree of the session folder. Red against the state
/// before 17.12.2026: a start of version 1 made no session folder, and copilot used `.copilot` and `.cache` in the folder of the
/// container.
#[test]
fn copilot_gets_its_home_and_its_cache_in_the_session_folder_at_every_start() {
    let s = copilot_welt();
    assert_eq!(
        super::super::lauf(&s, &os(&[START]), ["PATH"]),
        Ende::Agent(0)
    );
    let dateien = ohne_nach(s.dateien());
    let soll = eintraege_soll();
    assert_eq!(dateien[..soll.len()], soll[..], "{dateien:?}");
    let umgebung = umgebung_im_starter(&s);
    let home = format!("{COPILOT_HEIM_VARIABLE}={}", heim());
    let cache = format!(r"XDG_CACHE_HOME={SITZUNG_T}\{COPILOT_CACHE}");
    assert_eq!(anzahl(&umgebung, &home), 1, "{umgebung:?}");
    assert_eq!(anzahl(&umgebung, &cache), 1, "{umgebung:?}");
    for name in [COPILOT_HEIM_VARIABLE, "XDG_CACHE_HOME"] {
        assert_eq!(mit_namen(&umgebung, name), 1, "{name}: {umgebung:?}");
    }
    // after the starter: each entry goes again, backwards, then the tree of the session folder
    let mut ende = Vec::new();
    for z in soll[1..].iter().rev() {
        let pfad = z.split(' ').nth(1).expect("a path");
        ende.push(format!("entfernen {pfad}"));
    }
    ende.push(format!("entfernen {SITZUNG_T}"));
    ende.push(format!("baum {SITZUNG_T}"));
    let rest = &dateien[dateien.len() - ende.len()..];
    assert_eq!(rest, &ende[..], "{dateien:?}");
}

/// With a conversation the home is the place of the conversation as well: it is made once, holds the same three files, and
/// `COPILOT_HOME` stands once, with the same value.
#[test]
fn with_a_conversation_copilot_has_the_same_home_once() {
    let (s, _) = super::welt_mit_vorgaenger("copilot", "null");
    assert_eq!(
        super::super::lauf(&s, &os(&[START]), ["PATH"]),
        Ende::Agent(0)
    );
    let dateien = ohne_nach(s.dateien());
    let soll = eintraege_soll();
    assert_eq!(dateien[..soll.len()], soll[..], "{dateien:?}");
    let zeile = heim_zeile();
    let n = dateien.iter().filter(|z| **z == zeile).count();
    assert_eq!(n, 1, "{dateien:?}");
    let umgebung = umgebung_im_starter(&s);
    let home = format!("{COPILOT_HEIM_VARIABLE}={}", heim());
    let n = mit_namen(&umgebung, COPILOT_HEIM_VARIABLE);
    assert_eq!(n, 1, "{umgebung:?}");
    assert_eq!(anzahl(&umgebung, &home), 1, "{umgebung:?}");
}

/// One read-only file of the home: its text is the text of the same file under Linux (`COPILOT_KONFIGSCHUTZ_UNIX`), the start
/// makes it with the container as its only reader after the home and before the starter, and it goes after the starter. When it
/// cannot be made, the start ends with 70 `lauf.intern` before the starter, the session folder goes, and the exit and the core
/// end (fail closed).
fn eine_datei_des_heims(name: &'static str, text: &'static str) {
    assert!(COPILOT_HEIM_DATEIEN.contains(&(name, text)), "{name}");
    let ziel = format!(".copilot/{name}");
    let linux = crate::harness::COPILOT_KONFIGSCHUTZ_UNIX.platzhalter;
    let unix = linux.iter().find(|(z, _)| *z == ziel);
    assert_eq!(unix.map(|(_, t)| *t), Some(text), "{name}");
    let pfad = format!(r"{}\{name}", heim());
    let s = copilot_welt();
    assert_eq!(
        super::super::lauf(&s, &os(&[START]), ["PATH"]),
        Ende::Agent(0)
    );
    let dateien = ohne_nach(s.dateien());
    let stelle = |zeile: &str| dateien.iter().position(|z| z == zeile);
    let heim_da = stelle(&heim_zeile());
    let gemacht = stelle(&datei_zeile(name, text));
    let weg = stelle(&format!("entfernen {pfad}"));
    assert!(heim_da.is_some(), "{name}: {dateien:?}");
    assert!(heim_da < gemacht && gemacht < weg, "{dateien:?}");
    // fail closed: the file cannot be made
    let s = Attrappe {
        leser_fehlt: Some(pfad.clone()),
        ..copilot_welt()
    };
    let f = lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
    assert_eq!(f, Fehler::Intern, "{name}");
    assert_eq!((f.exitcode(), f.code()), (70, "lauf.intern"), "{name}");
    let sitzung = s.sitzung();
    assert!(
        !sitzung.iter().any(|z| z.starts_with("starter ")),
        "{sitzung:?}"
    );
    let dateien = ohne_nach(s.dateien());
    let baum = format!("baum {SITZUNG_T}");
    assert_eq!(dateien.last(), Some(&baum), "{name}");
    let heim_weg = format!("entfernen {}", heim());
    assert!(dateien.contains(&heim_weg), "{name}");
    let mut ende = vec![format!("{MODELLWEG} zu")];
    ende.extend(raeumen_ruf());
    ende.push(format!("{RANGKERN} zu"));
    assert_eq!(
        sitzung[sitzung.len() - ende.len()..],
        ende,
        "{name}: {sitzung:?}"
    );
}

/// `settings.json` holds `{}`: no `statusLine.command`, `hooks`, `bashEnv`, `env` or `experimental` of the agent.
#[test]
fn copilot_gets_a_read_only_settings_json_in_its_home() {
    eine_datei_des_heims("settings.json", "{}\n");
}

/// `mcp-config.json` holds no server: no MCP server of the agent at the start of copilot.
#[test]
fn copilot_gets_a_read_only_mcp_config_json_in_its_home() {
    eine_datei_des_heims("mcp-config.json", "{\"mcpServers\":{}}\n");
}

/// `lsp-config.json` holds no language server.
#[test]
fn copilot_gets_a_read_only_lsp_config_json_in_its_home() {
    eine_datei_des_heims("lsp-config.json", "{\"lspServers\":{}}\n");
}

/// The home is the folder of the place of the conversation of copilot and its variable, and neither the home nor the cache is
/// `konfig` or each other.
#[test]
fn the_home_of_copilot_is_the_place_of_its_conversation() {
    let ort = crate::gespraech_win::ort("copilot");
    let ort = ort.expect("the place");
    assert_eq!(ort.ordner, COPILOT_HEIM);
    assert_eq!(ort.variable, COPILOT_HEIM_VARIABLE);
    assert_ne!(COPILOT_HEIM, COPILOT_CACHE);
    assert_ne!(COPILOT_CACHE, super::super::sitzung::KONFIG_ORDNER);
    assert_ne!(COPILOT_HEIM, super::super::sitzung::KONFIG_ORDNER);
}

/// Finding 2 (a): every environment of copilot under Windows has `COPILOT_AUTO_UPDATE=false`, once. Counter probe: `pi` and
/// `opencode` do not get it.
#[test]
fn copilot_under_windows_keeps_its_automatic_update_off() {
    let s = copilot_welt();
    assert_eq!(
        super::super::lauf(&s, &os(&[START]), ["PATH"]),
        Ende::Agent(0)
    );
    let umgebung = umgebung_im_starter(&s);
    let aus: Vec<&String> = umgebung
        .iter()
        .filter(|v| v.starts_with("COPILOT_AUTO_UPDATE="))
        .collect();
    assert_eq!(aus, ["COPILOT_AUTO_UPDATE=false"], "{umgebung:?}");
    for start in [pi(), opencode()] {
        let s = Attrappe::bis_zum_starter(&start);
        assert_eq!(
            super::super::lauf(&s, &os(&[START]), ["PATH"]),
            Ende::Agent(0)
        );
        let umgebung = umgebung_im_starter(&s);
        let aus = umgebung.iter().any(|v| v.starts_with("COPILOT_AUTO"));
        assert!(!aus, "{umgebung:?}");
    }
}

/// Finding 2 (b): unless `<folder of the container>\.copilot\pkg` is missing or empty, a start of `copilot` ends with 69
/// `lauf.harness_fehlt` (`schritt=8.harness`) after the places and before any file of step 8 (the files of the exit of step 7b
/// stand already and go with it); no starter, the exit and the core end. Counter probe: with the folder missing or empty the
/// start runs, after the same check. Other harnesses are not checked.
#[test]
fn a_folder_of_versions_of_copilot_in_the_container_ends_a_copilot_start() {
    let pkg = copilot_pkg(AC_ORDNER);
    assert_eq!(pkg, format!(r"{AC_ORDNER}\.copilot\pkg"));
    let leer = format!("leer {pkg}");
    let s = Attrappe {
        cache_bin_leer: false,
        ..copilot_welt()
    };
    let f = lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
    assert_eq!(f, Fehler::HarnessFehlt);
    assert_eq!(
        (f.exitcode(), f.zeile()),
        (
            69,
            "lauf.harness_fehlt: Harness nicht startbar (schritt=8.harness)\n".to_owned()
        )
    );
    assert!(s.pruefungen.borrow().contains(&leer));
    assert_eq!(s.dateien(), Vec::<String>::new());
    let sitzung = s.sitzung();
    assert!(
        !sitzung.iter().any(|z| z.starts_with("starter ")),
        "{sitzung:?}"
    );
    let mut ende = vec![format!("{MODELLWEG} zu")];
    ende.extend(raeumen_ruf());
    ende.push(format!("{RANGKERN} zu"));
    assert_eq!(sitzung[sitzung.len() - ende.len()..], ende, "{sitzung:?}");
    // counter probe: missing or empty
    let gut = copilot_welt();
    assert_eq!(
        super::super::lauf(&gut, &os(&[START]), ["PATH"]),
        Ende::Agent(0)
    );
    assert!(gut.pruefungen.borrow().contains(&leer));
    for (harness, gerufen) in [
        ("copilot", true),
        ("pi", false),
        ("opencode", false),
        ("claude", false),
    ] {
        let s = Attrappe {
            cache_bin_leer: false,
            ..Attrappe::bis_zum_starter(&opencode())
        };
        let soll = if gerufen {
            Err(Fehler::HarnessFehlt)
        } else {
            Ok(())
        };
        let ist = copilot_pkg_pruefen(&s, harness, AC_ORDNER);
        assert_eq!(ist, soll, "{harness}");
        let pruefungen = s.pruefungen.borrow().clone();
        assert_eq!(pruefungen.len(), usize::from(gerufen), "{harness}");
        assert!(pruefungen.iter().all(|z| *z == leer), "{harness}");
    }
}

/// The variables of the home and the cache come only with the session folder and never twice: without the folder, with another
/// `COPILOT_HOME`, with a second `COPILOT_HOME` or with an `XDG_CACHE_HOME` already set there is no start (`false`). Counter
/// probes: an empty environment gets both, one with the same `COPILOT_HOME` gets only the cache, and every other harness keeps
/// its environment.
#[test]
fn the_variables_of_the_home_and_the_cache_stand_once_or_there_is_no_start() {
    let h = Harnessordner {
        konfig: KONFIG_T.to_owned(),
        teile: vec![SITZUNG_T.to_owned()],
        halter: RefCell::new(None),
        gespraech: Vec::new(),
    };
    let paar = |n: &str, w: &str| (n.to_owned(), w.to_owned());
    let home = paar(COPILOT_HEIM_VARIABLE, &heim());
    let cache_pfad = format!(r"{SITZUNG_T}\{COPILOT_CACHE}");
    let beide = [home.clone(), paar("XDG_CACHE_HOME", &cache_pfad)];
    let mut v = Vec::new();
    assert!(copilot_umgebung(&mut v, "copilot", Some(&h)));
    assert_eq!(v, beide);
    let mut v = vec![home.clone()];
    assert!(copilot_umgebung(&mut v, "copilot", Some(&h)));
    assert_eq!(v, beide);
    for mut v in [
        vec![paar(COPILOT_HEIM_VARIABLE, r"C:\anders")],
        vec![home.clone(), home],
        vec![paar("XDG_CACHE_HOME", r"C:\anders")],
    ] {
        let vorher = v.clone();
        let gut = copilot_umgebung(&mut v, "copilot", Some(&h));
        assert!(!gut, "{vorher:?}");
    }
    let mut v = Vec::new();
    assert!(!copilot_umgebung(&mut v, "copilot", None));
    for harness in ["pi", "opencode", "claude"] {
        let mut v = vec![paar("A", "b")];
        assert!(copilot_umgebung(&mut v, harness, None), "{harness}");
        assert_eq!(v, [paar("A", "b")], "{harness}");
    }
}
