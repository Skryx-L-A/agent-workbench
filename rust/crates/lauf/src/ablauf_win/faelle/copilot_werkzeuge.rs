//! copilot under Windows without its built-in tools (A182; contract `gate`, E3; decision of the orchestrator, 16.12.2026): the
//! argv has `--excluded-tools` and exactly [`COPILOT_EINGEBAUTE_WERKZEUGE`] right after it, then only the session options
//! (decision of the orchestrator, 17.12.2026; alt: "the argv ends with `--excluded-tools` and the list"), so copilot neither
//! runs a tool nor asks the person for one; the gate has no hook for copilot under Windows. Stand bis 16.12.2026: the argv had
//! only no `--allow-tool`.

use std::path::Path;

use super::super::uebergabe::{
    AUSSCHLUSS_OPTION, Agent, COPILOT_EINGEBAUTE_WERKZEUGE, agent_argv, copilot_ohne_werkzeuge,
};
use super::{Attrappe, Ende, START, copilot, mit_copilot, os, sockel};

const PROGRAMM: &str = r"C:\Programme\Werkbank\copilot.exe";

/// The argv of copilot of the test for `modell`, without session options.
fn argv(modell: &str) -> Option<Vec<String>> {
    argv_mit(modell, &[])
}

/// The argv of copilot of the test for `modell` with the session options `sitzung`.
fn argv_mit(modell: &str, sitzung: &[String]) -> Option<Vec<String>> {
    agent_argv(&Agent {
        harness: "copilot",
        programm: Path::new(PROGRAMM),
        kind: Path::new(super::KIND),
        modell,
        effort: Some("none"),
        recall: false,
        konfig: None,
        sitzung,
    })
}

/// Whether `argv` names the option once, exactly the built-in tools right after it, and after them only the session options
/// `sitzung`, which end the argv.
fn ohne_werkzeuge(argv: &[String], sitzung: &[String]) -> bool {
    let n = COPILOT_EINGEBAUTE_WERKZEUGE.len();
    let Some(ende) = argv.len().checked_sub(sitzung.len()) else {
        return false;
    };
    ende > n
        && argv[ende..] == *sitzung
        && argv[ende - n - 1] == AUSSCHLUSS_OPTION
        && argv[ende - n..ende] == COPILOT_EINGEBAUTE_WERKZEUGE
        && argv.iter().filter(|x| *x == AUSSCHLUSS_OPTION).count() == 1
}

/// The argv of copilot under Windows ends with `--excluded-tools` and exactly the list, for a fixed model and for `auto`.
/// Counter probe: the argv before the exclusion (the same function with the option and the list taken off) fails the check, so
/// the check is red without the option.
#[test]
fn the_argv_of_copilot_under_windows_takes_every_built_in_tool_away() {
    for modell in ["claude-sonnet-5.5", "auto"] {
        let v = argv(modell).expect("value of the test");
        assert!(ohne_werkzeuge(&v, &[]), "{modell}: {v:?}");
        assert!(!v.iter().any(|x| x.starts_with("--allow")), "{v:?}");
        let ohne = v[..v.len() - COPILOT_EINGEBAUTE_WERKZEUGE.len() - 1].to_vec();
        assert!(!ohne_werkzeuge(&ohne, &[]), "{modell}: {ohne:?}");
        assert_eq!(
            copilot_ohne_werkzeuge(ohne, &COPILOT_EINGEBAUTE_WERKZEUGE),
            Some(v)
        );
    }
}

/// With session options (a new session and a continued one) they come last, as under Unix (decision of the orchestrator,
/// 17.12.2026): the option stands once, the whole list right after it, then the session options, each once. The list of the
/// option ends at the session option, which begins with `--`. Whether copilot 1.0.117 reads the list that way is not measured
/// (contract `start`, OPEN 84). Counter probe: the same words with the session options before the option fail the check. alt:
/// name `the_list_of_tools_stays_last_with_session_options`, the session options stood before `--excluded-tools`.
#[test]
fn the_session_options_follow_the_list_of_tools() {
    let n = COPILOT_EINGEBAUTE_WERKZEUGE.len();
    for sitzung in [
        vec!["--session-id".to_owned(), "s-1".to_owned()],
        vec!["--resume=s-1".to_owned()],
    ] {
        let v = argv_mit("auto", &sitzung).expect("value of the test");
        assert!(ohne_werkzeuge(&v, &sitzung), "{v:?}");
        assert!(sitzung[0].starts_with("--"), "{sitzung:?}");
        let mal = v.iter().filter(|x| **x == sitzung[0]).count();
        assert_eq!(mal, 1, "{v:?}");
        // counter probe: the session options before the option and the list
        let k = v.len() - sitzung.len();
        let mut vorher = v[..k - n - 1].to_vec();
        vorher.extend(sitzung.iter().cloned());
        vorher.extend(v[k - n - 1..k].iter().cloned());
        assert_eq!(vorher.len(), v.len());
        assert!(!ohne_werkzeuge(&vorher, &sitzung), "{vorher:?}");
    }
}

/// A session option that does not begin with `--` or names the option itself gives no argv: the list would take it as a tool
/// name, or the option would stand twice.
#[test]
fn a_session_option_that_could_join_the_list_gives_no_argv() {
    for sitzung in [
        vec!["s-1".to_owned()],
        vec![AUSSCHLUSS_OPTION.to_owned(), "bash".to_owned()],
    ] {
        assert_eq!(argv_mit("auto", &sitzung), None, "{sitzung:?}");
    }
}

/// Without the list there is no argv, and an argv that names the option already gets none: the start would end with 69
/// `lauf.harness_fehlt` (`agent_argv` gives `None`).
#[test]
fn copilot_without_the_list_of_tools_has_no_argv() {
    let basis = vec![PROGRAMM.to_owned(), "--disable-builtin-mcps".to_owned()];
    assert_eq!(copilot_ohne_werkzeuge(basis.clone(), &[]), None);
    let mut doppelt = basis.clone();
    doppelt.extend([AUSSCHLUSS_OPTION.to_owned(), "bash".to_owned()]);
    assert_eq!(
        copilot_ohne_werkzeuge(doppelt, &COPILOT_EINGEBAUTE_WERKZEUGE),
        None
    );
    assert!(copilot_ohne_werkzeuge(basis, &COPILOT_EINGEBAUTE_WERKZEUGE).is_some());
}

/// The list holds each name once and every runtime name of table 1 of contract `gate`, section 4.1 (the source of the list),
/// with `apply_patch` and `lsp`; a name added to that table without the list fails here.
#[test]
fn the_list_holds_every_runtime_name_of_the_table_of_copilot() {
    let mut namen = COPILOT_EINGEBAUTE_WERKZEUGE.to_vec();
    namen.sort_unstable();
    namen.dedup();
    assert_eq!(namen.len(), COPILOT_EINGEBAUTE_WERKZEUGE.len());
    for w in ["apply_patch", "lsp"] {
        assert!(COPILOT_EINGEBAUTE_WERKZEUGE.contains(&w), "{w}");
    }
    let wurzel = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let pfad = wurzel.join("spec").join("gate").join("README.md");
    let text = std::fs::read_to_string(&pfad).unwrap_or_else(|e| panic!("{}: {e}", pfad.display()));
    let tabelle = text
        .split("### 4.1 copilot")
        .nth(1)
        .and_then(|t| t.split("\n\n").nth(1))
        .expect("table 1");
    let mut gefunden = 0;
    for zeile in tabelle.lines().skip(2) {
        let spalte = zeile.split('|').nth(1).expect("first column");
        for name in spalte.split('`').skip(1).step_by(2) {
            assert!(COPILOT_EINGEBAUTE_WERKZEUGE.contains(&name), "{name}");
            gefunden += 1;
        }
    }
    assert_eq!(gefunden, 14, "{tabelle}");
}

/// A `copilot` start under Windows on its cloud route hands the starter the argv with the option and the list at its end.
#[test]
fn a_copilot_start_hands_the_starter_the_argv_without_tools() {
    let mut s = Attrappe::bis_zum_starter(&copilot());
    mit_copilot(&mut s);
    assert_eq!(
        super::super::lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]),
        Ende::Agent(0)
    );
    let sitzung = s.sitzung();
    let starter = sitzung
        .iter()
        .find(|z| z.starts_with("starter "))
        .expect("a starter");
    let (argv, _) = starter.split_once(" in ").expect("the folder");
    let ende = format!(
        " {AUSSCHLUSS_OPTION} {}",
        COPILOT_EINGEBAUTE_WERKZEUGE.join(" ")
    );
    assert!(argv.ends_with(&ende), "{argv}");
    assert_eq!(argv.matches(AUSSCHLUSS_OPTION).count(), 1, "{argv}");
}
