//! Outside tests: the start command of `copilot` and the key of a folder mark against the program cases
//! of contract 1 (form `aufruf`, `rust/spec/start/faelle`).
//!
//! The runner of `faelle.rs` skips the program cases. This file reads the part of them that the crate
//! builds: the argument list of `copilot` and the form of the key in `ordnermarken` and `marke_danach`.

use std::fs;
use std::path::PathBuf;

use einstellungen::lesen as lesen_einstellungen;
use serde_json::Value;
use start::{copilot_argv, effort, ist_marken_kennung};

/// The cases of this file use POSIX paths: the rule is named, so the tests do not depend on the system they run on.
fn posix_datei(bytes: &[u8]) -> Result<start::Startdatei, start::Fehler> {
    start::lesen_datei_nach(bytes, start::Pfadform::Posix)
}

/// `true` if `modell` carries `auto` as a part of its own, in any case; a part is the text between the separators
/// `._:/@+-` or at an end. The same rule as `modellwahl::fuehrt_auto` (contract `modellwahl`, section 4), written out here
/// because the crate `start` depends only on `einstellungen`: a dependency on `modellwahl` for one test would change
/// the dependency graph and `Cargo.lock`, which this change leaves alone.
fn fuehrt_auto(modell: &str) -> bool {
    modell
        .split(|c| "._:/@+-".contains(c))
        .any(|t| t.eq_ignore_ascii_case("auto"))
}

/// The switches of the protection of the configuration of `copilot` under Unix, which "Lauf starten" puts at the end of the
/// argv (contract 1, "Konfigurationsorte von copilot"); `copilot_argv` does not build them.
const SCHUTZ: [&str; 9] = [
    "--available-tools",
    "bash",
    "read_bash",
    "stop_bash",
    "list_bash",
    "such-mcp-brain_suche",
    "--excluded-tools",
    "lsp",
    "--no-experimental",
];

/// The three switches among [`SCHUTZ`] that may stand only once, at their place in the end.
const SCHALTER: [&str; 3] = ["--available-tools", "--excluded-tools", "--no-experimental"];

/// Checks that `argv` ends with exactly [`SCHUTZ`], in this order and whole, and that neither switch stands before it;
/// removes them. Otherwise the reason.
fn schutz_abtrennen(argv: &mut Vec<&str>) -> Result<(), String> {
    let Some(rest) = argv.len().checked_sub(SCHUTZ.len()) else {
        return Err(format!(
            "too short for the switches of the protection: {argv:?}"
        ));
    };
    if argv[rest..] != SCHUTZ {
        return Err(format!(
            "the argv does not end with exactly {SCHUTZ:?}: {:?}",
            &argv[rest..]
        ));
    }
    if let Some(s) = argv[..rest].iter().find(|a| SCHALTER.contains(*a)) {
        return Err(format!("{s} stands before the end: {argv:?}"));
    }
    argv.truncate(rest);
    Ok(())
}

fn faelle() -> Vec<(String, Value, Value)> {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/start");
    let mut namen: Vec<PathBuf> = fs::read_dir(base.join("faelle"))
        .expect("case directory exists")
        .map(|e| e.expect("entry is readable").path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    namen.sort();
    namen
        .into_iter()
        .map(|pfad| {
            let lesen = |p: &PathBuf| -> Value {
                serde_json::from_str(&fs::read_to_string(p).expect("readable")).expect("JSON")
            };
            let name = pfad
                .file_stem()
                .expect("name")
                .to_string_lossy()
                .into_owned();
            let erwartet = base
                .join("erwartet")
                .join(pfad.file_name().expect("file name"));
            (name, lesen(&pfad), lesen(&erwartet))
        })
        .filter(|(_, fall, _)| fall["form"].as_str() == Some("aufruf"))
        .collect()
}

#[test]
fn the_argument_list_of_copilot_matches_every_program_case_that_states_it() {
    let mut geprueft = 0;
    let mut mit_werkzeugen = 0;
    // contract 1, "Sperre auto" (decision of the orchestrator, 29.11.2026): no program case that starts a harness (`exec`) has
    // a model with auto as a part of its own, of any harness and any version; such a start ends with lauf.modell_auto
    let mit_auto: Vec<String> = faelle()
        .into_iter()
        .filter(|(_, fall, erwartet)| {
            !erwartet["exec"].is_null()
                && fall["lage"]["start"]["modell"]
                    .as_str()
                    .is_some_and(fuehrt_auto)
        })
        .map(|(name, _, _)| name)
        .collect();
    assert!(
        mit_auto.is_empty(),
        "program cases start a model with auto as a part: {mit_auto:?}"
    );
    for (name, fall, erwartet) in faelle() {
        if erwartet["exec"].as_str() != Some("copilot") || erwartet["harness_argv"].is_null() {
            continue;
        }
        let lage = &fall["lage"];
        // a start of version 2 adds the effort and the session option of "Lauf starten" to this list; the test of
        // `lauf` (tests/faelle.rs) checks those cases with their whole argv
        if lage["start"]["fassung"].as_u64() == Some(2) {
            continue;
        }
        let einst = lesen_einstellungen(
            serde_json::to_vec(&lage["einstellungen"])
                .expect("serializes")
                .as_slice(),
        )
        .unwrap_or_else(|f| panic!("{name}: settings rejected: {f}"));
        let modell = lage["start"]["modell"].as_str().expect("model");
        let argv = copilot_argv(
            modell,
            einst.copilot_ohne_rueckfrage(),
            "<heim>/.copilot/wb-mcp.json",
        );
        let mut erwartet_argv: Vec<&str> = erwartet["harness_argv"]
            .as_array()
            .expect("list")
            .iter()
            .map(|a| a.as_str().expect("text"))
            .collect();
        // "Lauf starten" puts the switches of the protection of the configuration at the end; the rest is `copilot_argv`
        schutz_abtrennen(&mut erwartet_argv).unwrap_or_else(|f| panic!("{name}: {f}"));
        // "Lauf starten" adds the effort it passes on right after the model (contract 1, "Effort immer ausdruecklich"):
        // for copilot always, here the fallback of a start of version 1
        let datei = posix_datei(
            serde_json::to_vec(&lage["start"])
                .expect("serializes")
                .as_slice(),
        )
        .unwrap_or_else(|f| panic!("{name}: start rejected: {f}"));
        let nach = erwartet_argv
            .iter()
            .position(|a| *a == "--model")
            .expect("model")
            + 2;
        let paar: Vec<&str> = erwartet_argv.drain(nach..nach + 2).collect();
        assert_eq!(
            paar,
            [
                "--reasoning-effort",
                effort(&datei, &einst).expect("effort")
            ],
            "{name}"
        );
        assert_eq!(argv, erwartet_argv, "{name}");
        geprueft += 1;
        mit_werkzeugen += usize::from(!einst.copilot_ohne_rueckfrage().is_empty());
    }
    assert!(geprueft >= 8, "only {geprueft} cases checked");
    assert!(
        mit_werkzeugen >= 4,
        "only {mit_werkzeugen} cases with tools"
    );
}

/// The check of the switches above refuses an argv without them, with them in another order, with something between them,
/// with one of them missing, and with one of them a second time before the end; it accepts exactly the end.
#[test]
fn the_switches_of_the_protection_are_exactly_the_end() {
    let grund = ["copilot", "--model", "m", "--disable-builtin-mcps"];
    let mit = |ende: &[&'static str]| -> Vec<&'static str> {
        grund.iter().chain(ende).copied().collect()
    };
    let mut gut = mit(&SCHUTZ);
    assert_eq!(schutz_abtrennen(&mut gut), Ok(()));
    assert_eq!(gut, grund);
    let ohne_liste = &SCHUTZ[6..];
    for falsch in [
        mit(&[]),
        mit(ohne_liste),
        mit(&SCHUTZ[..8]),
        mit(&[&SCHUTZ[..5], &SCHUTZ[6..]].concat()),
        mit(&[&["--available-tools", "view"][..], &SCHUTZ[..]].concat()),
        mit(&["--no-experimental", "--excluded-tools", "lsp"]),
        mit(&[
            "--excluded-tools",
            "lsp",
            "--allow-tool",
            "shell",
            "--no-experimental",
        ]),
        mit(&["--excluded-tools", "lsp"]),
        mit(&["--no-experimental"]),
        mit(&["--excluded-tools", "bash", "--no-experimental"]),
        mit(&[
            "--no-experimental",
            "--excluded-tools",
            "lsp",
            "--no-experimental",
        ]),
        vec!["lsp", "--no-experimental"],
    ] {
        let mut a = falsch.clone();
        let f = schutz_abtrennen(&mut a);
        assert!(f.is_err(), "{falsch:?}");
        assert_eq!(a, falsch, "unchanged on a refusal");
    }
}

/// The rule of the count above: `auto` as a part in any case, `autopilot` and `gpt-auton` not.
#[test]
fn the_rule_of_the_count_of_auto_is_the_part_rule() {
    for ja in [
        "auto",
        "Auto",
        "gpt-5.6-luna-free-auto",
        "auto-x",
        "a.auto.b",
        "x_auto",
        "x:auto",
        "x/auto",
        "x@auto",
        "x+auto",
    ] {
        assert!(fuehrt_auto(ja), "{ja}");
    }
    for nein in ["autopilot", "gpt-auton", "x-autox", "claude-sonnet-5.5", ""] {
        assert!(!fuehrt_auto(nein), "{nein}");
    }
}

#[test]
fn a_case_that_names_forbidden_arguments_gets_none_of_them() {
    let mut geprueft = 0;
    for (name, fall, erwartet) in faelle() {
        let Some(ohne) = erwartet["argv_ohne"].as_array() else {
            continue;
        };
        if erwartet["exec"].as_str() != Some("copilot") {
            continue;
        }
        let einst = lesen_einstellungen(
            serde_json::to_vec(&fall["lage"]["einstellungen"])
                .expect("serializes")
                .as_slice(),
        )
        .expect("settings valid");
        // a start without a model (missing or `null`) has the empty model (contract 1, "copilot ohne Modell")
        let modell = match &fall["lage"]["start"]["modell"] {
            Value::Null => "",
            m => m.as_str().expect("model"),
        };
        let argv = copilot_argv(modell, einst.copilot_ohne_rueckfrage(), "/x");
        for verboten in ohne {
            let verboten = verboten.as_str().expect("text");
            assert!(!argv.iter().any(|a| a == verboten), "{name}: {verboten}");
        }
        geprueft += 1;
    }
    assert!(geprueft >= 3, "only {geprueft} cases checked");
}

#[test]
fn the_keys_of_the_marks_in_the_cases_have_the_form_except_in_the_cases_about_the_key() {
    let mut gut = 0;
    let mut schlecht = 0;
    for (name, fall, erwartet) in faelle() {
        let kennungsfall = name.contains("kennung");
        let marken = fall["lage"]["ordnermarken"].as_array();
        let danach = erwartet["marke_danach"].as_array();
        for marke in marken.into_iter().chain(danach).flatten() {
            let Some(kennung) = marke["kennung"].as_str() else {
                assert!(kennungsfall, "{name}: mark without key outside a key case");
                continue;
            };
            if kennung == "<neu>" {
                continue;
            }
            if ist_marken_kennung(kennung) {
                gut += 1;
            } else {
                assert!(kennungsfall, "{name}: bad key {kennung:?}");
                schlecht += 1;
            }
        }
    }
    assert!(gut >= 20, "only {gut} good keys seen");
    assert!(schlecht >= 4, "only {schlecht} bad keys seen");
}
