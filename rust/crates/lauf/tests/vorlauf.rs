//! The pre-run of `pi` (contract 1, "Einrichtung des Gate"): before the start of `pi` the program runs `pi` with the shell
//! and `--offline --list-models` in the same profile, and starts it only on code 0 and exactly one line of the mark of
//! the shell on standard error. The `bwrap` is the recording one of the world: its pre-run writes the mark, or what
//! `vorlauf.fehler` and `vorlauf.rc` of the world say.

#![cfg(all(feature = "pruefbau", target_os = "linux"))]
#![allow(clippy::print_stderr)]

mod gemeinsam;

use gemeinsam::{VORLAUF_FEHLER, VORLAUF_RC, Welt, datei};

const HARNESS_FEHLT: &str = "lauf.harness_fehlt: Harness nicht startbar\n";

/// Whether a call of `bwrap` is the pre-run.
fn vorlauf(args: &[String]) -> bool {
    args.iter().any(|a| a == "--list-models")
}

/// The pre-run of the world ends with `rc` and writes `fehler` on standard error.
fn vorlauf_legen(w: &Welt, fehler: &str, rc: i32) {
    datei(&w.wurzel.join(VORLAUF_FEHLER), fehler.as_bytes(), 0o600);
    datei(
        &w.wurzel.join(VORLAUF_RC),
        format!("{rc}\n").as_bytes(),
        0o600,
    );
}

#[test]
fn pi_starts_after_a_pre_run_that_loaded_the_shell() {
    let w = Welt::neu();
    let lauf = w.lauf(&w.lokal(), &[]);
    assert_eq!(lauf.exit(), Some(0), "{}", lauf.stderr());
    let aufrufe = w.bwrap_aufrufe();
    let vor: Vec<&Vec<String>> = aufrufe
        .iter()
        .map(|(_, a)| a)
        .filter(|a| vorlauf(a))
        .collect();
    assert_eq!(vor.len(), 1, "one pre-run: {aufrufe:?}");
    let huelle = w.gate.join("pi/wb-gate.js").to_string_lossy().into_owned();
    let pi = w.bin.join("pi").to_string_lossy().into_owned();
    let i = vor[0]
        .iter()
        .rposition(|a| *a == pi)
        .expect("the program of pi");
    assert_eq!(
        vor[0][i..],
        [
            pi.clone(),
            "--no-extensions".to_owned(),
            "-e".to_owned(),
            huelle,
            "-e".to_owned(),
            "builtin:mcp".to_owned(),
            "--no-approve".to_owned(),
            "--offline".to_owned(),
            "--list-models".to_owned()
        ]
    );
    // the pre-run has its own state folder, the start its own one
    let vorlauf_zustand = w
        .sitzungen
        .join("s-1/vorlauf")
        .to_string_lossy()
        .into_owned();
    let zustand = w
        .sitzungen
        .join("s-1/zustand")
        .to_string_lossy()
        .into_owned();
    assert!(vor[0].contains(&vorlauf_zustand), "{:?}", vor[0]);
    assert!(!vor[0].contains(&zustand), "{:?}", vor[0]);
    // the start itself comes last and is no pre-run
    let letzter = &aufrufe.last().expect("the start").1;
    assert!(!vorlauf(letzter));
    assert!(letzter.contains(&pi));
    assert!(letzter.contains(&zustand));
    assert!(!letzter.contains(&vorlauf_zustand));
}

/// The channel of the mark (contract 1, addendum "Kanal der Marke"): only the pre-run carries `WB_GATE_KANAL` with
/// descriptor 8 and `NODE_OPTIONS` with the preloader next to the shell; the start after it carries neither.
#[test]
fn only_the_pre_run_carries_the_channel_of_the_mark_and_the_preloader() {
    let w = Welt::neu();
    let lauf = w.lauf(&w.lokal(), &[]);
    assert_eq!(lauf.exit(), Some(0), "{}", lauf.stderr());
    let vorlader = format!(
        "--require {}",
        w.gate.join("pi/wb-gate-vorlader.cjs").to_string_lossy()
    );
    let setenv = |a: &[String], name: &str| -> Vec<String> {
        a.windows(3)
            .filter(|f| f[0] == "--setenv" && f[1] == name)
            .map(|f| f[2].clone())
            .collect()
    };
    let aufrufe = w.bwrap_aufrufe();
    let (vor, rest): (Vec<_>, Vec<_>) = aufrufe.iter().partition(|(_, a)| vorlauf(a));
    assert_eq!(vor.len(), 1, "{aufrufe:?}");
    assert_eq!(setenv(&vor[0].1, "WB_GATE_KANAL"), ["8"]);
    assert_eq!(setenv(&vor[0].1, "NODE_OPTIONS"), [vorlader]);
    let start = rest.last().expect("the start");
    assert!(setenv(&start.1, "WB_GATE_KANAL").is_empty(), "{start:?}");
    assert!(setenv(&start.1, "NODE_OPTIONS").is_empty(), "{start:?}");
}

#[test]
fn a_harness_other_than_pi_has_no_pre_run() {
    let w = Welt::neu();
    let lauf = w.lauf(&w.cloud(), &[]);
    assert_eq!(lauf.exit(), Some(0), "{}", lauf.stderr());
    assert!(
        !w.bwrap_aufrufe().iter().any(|(_, a)| vorlauf(a)),
        "copilot"
    );
}

#[test]
fn a_pre_run_without_exactly_one_mark_or_without_code_0_ends_as_harness_missing() {
    for (fall, fehler, rc) in [
        // jiti is missing: pi names the load error of the extension and ends with 0
        ("ohne marke", "Failed to load extension\n", 0),
        ("leer", "", 0),
        ("marke doppelt", "wb-gate: geladen\nwb-gate: geladen\n", 0),
        ("code 1", "wb-gate: geladen\n", 1),
        ("marke in einer zeile", "x wb-gate: geladen\n", 0),
        // the line of version 2 of the shell carries no value: any code of the pre-run could write it
        ("alte zeile ohne wert", "wb-gate: geladen\n", 0),
        (
            "wert eines anderen vorlaufs",
            "wb-gate: geladen 0123456789abcdef0123456789abcdef\n",
            0,
        ),
    ] {
        let w = Welt::neu();
        let args = w.lokal();
        vorlauf_legen(&w, fehler, rc);
        let lauf = w.lauf(&args, &[]);
        assert_eq!(
            (lauf.exit(), lauf.stderr().as_str()),
            (Some(69), HARNESS_FEHLT),
            "{fall}"
        );
        // the pre-run was the last call: pi never started
        let aufrufe = w.bwrap_aufrufe();
        assert!(
            vorlauf(&aufrufe.last().expect("the pre-run").1),
            "{fall}: {aufrufe:?}"
        );
        assert!(
            !w.sitzungen.join("s-1").exists(),
            "{fall}: no session folder"
        );
    }
}

#[test]
fn a_shell_with_another_sha256_ends_as_harness_missing_without_a_pre_run() {
    let w = Welt::neu();
    let args = w.lokal();
    datei(&w.gate.join("pi/wb-gate.js"), b"// probe, changed\n", 0o644);
    let lauf = w.lauf(&args, &[]);
    assert_eq!(
        (lauf.exit(), lauf.stderr().as_str()),
        (Some(69), HARNESS_FEHLT)
    );
    assert!(
        w.bwrap_aufrufe().is_empty(),
        "nothing started: {:?}",
        w.bwrap_aufrufe()
    );
}
