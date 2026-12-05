use std::path::{Path, PathBuf};

use super::{Gate, PI_HUELLE_SHA256, argv_ergaenzen, datei_gut, sha_form_gut, vorlauf_gut};

fn w(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| (*s).to_owned()).collect()
}

fn probe() -> Gate {
    Gate {
        programm: PathBuf::from("/g/werkbank-gate"),
        copilot_policy: PathBuf::from("/g/policy.json"),
        pi_huelle: PathBuf::from("/g/pi/wb-gate.js"),
        pi_sha256: "0".repeat(64),
        opencode_huelle: PathBuf::from("/g/opencode/wb-gate.js"),
    }
}

#[test]
fn the_installation_names_the_paths_of_the_package() {
    let g = Gate::installation();
    assert_eq!(g.programm, Path::new("/usr/lib/werkbank/werkbank-gate"));
    assert_eq!(
        g.copilot_policy,
        Path::new("/usr/share/werkbank/vorlage/copilot-policy-wb-gate.json")
    );
    assert_eq!(
        g.pi_huelle,
        Path::new("/usr/lib/werkbank/gate/pi/wb-gate.js")
    );
    assert_eq!(
        g.opencode_huelle,
        Path::new("/usr/lib/werkbank/gate/opencode/wb-gate.js")
    );
    assert_eq!(g.pi_sha256, PI_HUELLE_SHA256);
    assert!(sha_form_gut(&g.pi_sha256));
}

#[test]
fn each_harness_needs_its_own_file_and_claude_none() {
    let g = probe();
    assert_eq!(g.datei("copilot"), Some(Path::new("/g/policy.json")));
    assert_eq!(g.datei("pi"), Some(Path::new("/g/pi/wb-gate.js")));
    assert_eq!(
        g.datei("opencode"),
        Some(Path::new("/g/opencode/wb-gate.js"))
    );
    assert_eq!(g.datei("claude"), None);
    assert_eq!(g.datei("unbekannt"), None);
}

#[test]
fn pi_gets_the_shell_right_after_the_program_and_no_other_harness_changes() {
    let g = probe();
    let mut a = w(&["/x/pi", "--provider", "wb-lokal", "--model", "m"]);
    argv_ergaenzen(&mut a, "pi", &g);
    assert_eq!(
        a,
        w(&[
            "/x/pi",
            "--no-extensions",
            "-e",
            "/g/pi/wb-gate.js",
            "--provider",
            "wb-lokal",
            "--model",
            "m"
        ])
    );
    for h in ["claude", "copilot", "opencode"] {
        let mut a = w(&["/x/h", "--model", "m"]);
        argv_ergaenzen(&mut a, h, &g);
        assert_eq!(a, w(&["/x/h", "--model", "m"]), "{h}");
    }
    let mut leer = Vec::new();
    argv_ergaenzen(&mut leer, "pi", &g);
    assert_eq!(leer, w(&["--no-extensions", "-e", "/g/pi/wb-gate.js"]));
}

#[test]
fn the_configuration_of_opencode_names_only_the_shell_as_plugin() {
    assert_eq!(
        probe().opencode_konfig(),
        "{\"plugin\":[\"file:///g/opencode/wb-gate.js\"]}\n"
    );
}

#[test]
fn a_file_of_the_gate_is_a_plain_file_of_root_or_the_user_writable_for_no_one_else() {
    // file, mode, owner, own uid, program
    assert!(datei_gut(true, 0o644, 0, 1000, false));
    assert!(datei_gut(true, 0o600, 1000, 1000, false));
    assert!(datei_gut(true, 0o755, 0, 1000, true));
    assert!(datei_gut(true, 0o700, 1000, 1000, true));
    assert!(!datei_gut(false, 0o644, 0, 1000, false), "no plain file");
    assert!(!datei_gut(true, 0o664, 0, 1000, false), "group writes");
    assert!(!datei_gut(true, 0o646, 0, 1000, false), "others write");
    assert!(!datei_gut(true, 0o644, 1001, 1000, false), "foreign owner");
    assert!(
        !datei_gut(true, 0o644, 0, 1000, true),
        "program not executable"
    );
    assert!(
        !datei_gut(true, 0o611, 0, 1000, true),
        "only group and others execute"
    );
}

#[test]
fn the_pre_run_starts_pi_with_the_shell_offline_and_only_for_the_list_of_models() {
    assert_eq!(
        probe().vorlauf_argv("/x/pi"),
        w(&[
            "/x/pi",
            "--no-extensions",
            "-e",
            "/g/pi/wb-gate.js",
            "--offline",
            "--list-models"
        ])
    );
}

#[test]
fn the_pre_run_passes_only_with_code_0_and_exactly_one_line_of_the_mark() {
    assert!(vorlauf_gut(Some(0), b"wb-gate: geladen\n"));
    assert!(vorlauf_gut(Some(0), b"wb-gate: geladen"));
    assert!(vorlauf_gut(Some(0), b"a\nwb-gate: geladen\nb\n"));
    assert!(
        !vorlauf_gut(Some(0), b""),
        "no mark: the shell was not loaded"
    );
    assert!(
        !vorlauf_gut(Some(0), b"Failed to load extension\n"),
        "a load error ends with 0"
    );
    assert!(
        !vorlauf_gut(Some(0), b"wb-gate: geladen\nwb-gate: geladen\n"),
        "the mark twice"
    );
    assert!(!vorlauf_gut(Some(1), b"wb-gate: geladen\n"), "code 1");
    assert!(!vorlauf_gut(None, b"wb-gate: geladen\n"), "a signal");
    assert!(
        !vorlauf_gut(Some(0), b"x wb-gate: geladen\n"),
        "the mark inside a line"
    );
    assert!(
        !vorlauf_gut(Some(0), b"wb-gate: geladen \n"),
        "the mark with more"
    );
}

#[test]
fn a_sha256_is_64_digits_of_lower_case_hex() {
    assert!(sha_form_gut(&"a".repeat(64)));
    assert!(sha_form_gut(&format!("0123456789abcdef{}", "f".repeat(48))));
    assert!(!sha_form_gut(&"a".repeat(63)));
    assert!(!sha_form_gut(&"a".repeat(65)));
    assert!(!sha_form_gut(&"A".repeat(64)), "upper case");
    assert!(!sha_form_gut(&"g".repeat(64)), "no hex digit");
    assert!(!sha_form_gut(&"/".repeat(64)), "below the digits");
    assert!(!sha_form_gut(&":".repeat(64)), "above the digits");
    assert!(!sha_form_gut(&"`".repeat(64)), "below a");
    assert!(!sha_form_gut(""));
}

/// The sha256 of the shell of `pi` is that of its source file and that of its line in both positive lists of the
/// package (`eigen:huellen/pi/wb-gate.js:<sha256>`); a changed shell without a new value fails here, not at a start.
#[test]
fn the_sha256_of_the_pi_shell_is_that_of_its_file_and_of_the_lists() {
    let wurzel = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let quelle = wurzel.join("huellen").join("pi").join("wb-gate.js");
    let inhalt = std::fs::read(&quelle).unwrap_or_else(|e| panic!("{}: {e}", quelle.display()));
    assert_eq!(formate::kette::sha256_hex(&inhalt), PI_HUELLE_SHA256);
    let eintrag = format!("eigen:huellen/pi/wb-gate.js:{PI_HUELLE_SHA256}");
    for liste in ["ubuntu-26.04-x64", "windows-x64"] {
        let pfad = wurzel.join("paket").join(liste).join("lieferumfang.txt");
        let text =
            std::fs::read_to_string(&pfad).unwrap_or_else(|e| panic!("{}: {e}", pfad.display()));
        let zeilen: Vec<&str> = text
            .lines()
            .filter(|z| !z.starts_with('#') && z.contains("eigen:huellen/pi/wb-gate.js:"))
            .collect();
        assert_eq!(zeilen.len(), 1, "{liste}: {zeilen:?}");
        assert!(zeilen[0].ends_with(&eintrag), "{liste}: {}", zeilen[0]);
    }
}
