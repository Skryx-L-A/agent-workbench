use std::path::{Path, PathBuf};

use super::{
    COPILOT_POLICY_VORLAGE, Gate, OPENCODE_SHA256, OPENCODE_WINDOWS_SHA256, PI_HUELLE_SHA256,
    PI_RECALL_SHA256, PI_VORLADER_SHA256, argv_ergaenzen, copilot_policy_mit_kanal, datei_gut,
    marke_wert_gut, sha_form_gut, vorlauf_gut,
};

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
        pi_recall: Some(PathBuf::from("/g/brain/pi/wb-recall.js")),
        opencode_sha256: None,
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
    assert_eq!(
        g.pi_recall.as_deref(),
        Some(Path::new("/usr/lib/werkbank/brain/pi/wb-recall.js"))
    );
    assert!(sha_form_gut(PI_RECALL_SHA256));
    assert!(sha_form_gut(&g.pi_sha256));
}

#[test]
fn each_harness_needs_its_own_file_and_claude_only_the_program() {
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
    argv_ergaenzen(&mut a, "pi", &g, false);
    assert_eq!(
        a,
        w(&[
            "/x/pi",
            "--no-extensions",
            "-e",
            "/g/pi/wb-gate.js",
            "-e",
            "builtin:mcp",
            "--no-approve",
            "--provider",
            "wb-lokal",
            "--model",
            "m"
        ])
    );
    for h in ["claude", "copilot", "opencode"] {
        for recall in [false, true] {
            let mut a = w(&["/x/h", "--model", "m"]);
            argv_ergaenzen(&mut a, h, &g, recall);
            assert_eq!(a, w(&["/x/h", "--model", "m"]), "{h}");
        }
    }
    let mut leer = Vec::new();
    argv_ergaenzen(&mut leer, "pi", &g, false);
    assert_eq!(
        leer,
        w(&[
            "--no-extensions",
            "-e",
            "/g/pi/wb-gate.js",
            "-e",
            "builtin:mcp",
            "--no-approve"
        ])
    );
}

/// The recall shell stands between the shell of the gate and the MCP support, and only when the start asks for it and
/// the configuration names one.
#[test]
fn pi_gets_the_recall_shell_after_the_shell_of_the_gate_only_when_asked() {
    let g = probe();
    let mut a = w(&["/x/pi", "--provider", "wb-lokal"]);
    argv_ergaenzen(&mut a, "pi", &g, true);
    assert_eq!(
        a,
        w(&[
            "/x/pi",
            "--no-extensions",
            "-e",
            "/g/pi/wb-gate.js",
            "-e",
            "/g/brain/pi/wb-recall.js",
            "-e",
            "builtin:mcp",
            "--no-approve",
            "--provider",
            "wb-lokal"
        ])
    );
    let ohne = Gate {
        pi_recall: None,
        ..probe()
    };
    assert_eq!(ohne.pi_optionen(true), probe().pi_optionen(false));
    assert_eq!(probe().pi_optionen(false).len(), 6);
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
            "-e",
            "builtin:mcp",
            "--no-approve",
            "--offline",
            "--list-models"
        ])
    );
}

#[test]
fn the_pre_run_passes_only_with_code_0_and_exactly_one_line_of_the_mark_with_its_value() {
    let w = "0123456789abcdef0123456789abcdef";
    let anderer = "fedcba9876543210fedcba9876543210";
    let z = |text: &str| text.replace("<w>", w).into_bytes();
    assert!(vorlauf_gut(Some(0), &z("wb-gate: geladen <w>\n"), w));
    assert!(vorlauf_gut(Some(0), &z("wb-gate: geladen <w>"), w));
    assert!(vorlauf_gut(Some(0), &z("a\nwb-gate: geladen <w>\nb\n"), w));
    assert!(
        vorlauf_gut(Some(0), &z("wb-gate: geladen\nwb-gate: geladen <w>\n"), w),
        "a line without the value does not count"
    );
    assert!(
        !vorlauf_gut(Some(0), b"", w),
        "no mark: the shell was not loaded"
    );
    assert!(
        !vorlauf_gut(Some(0), b"wb-gate: geladen\n", w),
        "the line of version 2 without a value: anyone could write it"
    );
    assert!(
        !vorlauf_gut(
            Some(0),
            format!("wb-gate: geladen {anderer}\n").as_bytes(),
            w
        ),
        "the value of another pre-run"
    );
    assert!(
        !vorlauf_gut(Some(0), b"Failed to load extension\n", w),
        "a load error ends with 0"
    );
    assert!(
        !vorlauf_gut(
            Some(0),
            &z("wb-gate: geladen <w>\nwb-gate: geladen <w>\n"),
            w
        ),
        "the mark twice"
    );
    assert!(
        !vorlauf_gut(Some(1), &z("wb-gate: geladen <w>\n"), w),
        "code 1"
    );
    assert!(
        !vorlauf_gut(None, &z("wb-gate: geladen <w>\n"), w),
        "a signal"
    );
    assert!(
        !vorlauf_gut(Some(0), &z("x wb-gate: geladen <w>\n"), w),
        "the mark inside a line"
    );
    assert!(
        !vorlauf_gut(Some(0), &z("wb-gate: geladen <w> \n"), w),
        "the mark with more"
    );
    assert!(
        !vorlauf_gut(Some(0), b"wb-gate: geladen \n", ""),
        "no value: the start never passes"
    );
}

#[test]
fn a_value_of_the_mark_is_32_lower_case_hex_characters() {
    assert!(marke_wert_gut("0123456789abcdef0123456789abcdef"));
    assert!(!marke_wert_gut("0123456789abcdef0123456789abcde"));
    assert!(!marke_wert_gut("0123456789abcdef0123456789abcdef0"));
    assert!(!marke_wert_gut("0123456789ABCDEF0123456789abcdef"));
    assert!(!marke_wert_gut("0123456789abcdef0123456789abcdeg"));
    assert!(!marke_wert_gut(""));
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

/// The sha256 of the preloader of the shell of `pi` is that of its source file and that of its line in the positive list
/// of both packages (`eigen:huellen/pi/wb-gate-vorlader.cjs:<sha256>`).
#[test]
fn the_sha256_of_the_pi_preloader_is_that_of_its_file_and_of_the_list() {
    let wurzel = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let quelle = wurzel
        .join("huellen")
        .join("pi")
        .join("wb-gate-vorlader.cjs");
    let inhalt = std::fs::read(&quelle).unwrap_or_else(|e| panic!("{}: {e}", quelle.display()));
    assert_eq!(formate::kette::sha256_hex(&inhalt), PI_VORLADER_SHA256);
    let eintrag = format!("eigen:huellen/pi/wb-gate-vorlader.cjs:{PI_VORLADER_SHA256}");
    for (liste, ziel) in [
        ("ubuntu-26.04-x64", "usr/lib/werkbank/gate/pi"),
        ("windows-x64", "lib/gate/pi"),
    ] {
        let pfad = wurzel.join("paket").join(liste).join("lieferumfang.txt");
        let text =
            std::fs::read_to_string(&pfad).unwrap_or_else(|e| panic!("{}: {e}", pfad.display()));
        let zeilen: Vec<&str> = text
            .lines()
            .filter(|z| !z.starts_with('#') && z.contains("eigen:huellen/pi/wb-gate-vorlader.cjs:"))
            .collect();
        assert_eq!(
            zeilen,
            [format!("daten {ziel}/wb-gate-vorlader.cjs {eintrag}")]
        );
    }
}

/// The fixed sums of the program of `opencode` (decision of the orchestrator, 13.12.2026): the Linux sum is the one the package
/// takes for its search of the program (`LK_OPENCODE_SHA256` and `LK_OPENCODE_BASELINE_SHA256` of `postinst`, both the same in
/// 1.19.5), and both sums stand in contract `start`, section opencode. Without the key of the test build the installation and a
/// configuration want the Linux sum; only the test build takes another one.
#[test]
fn the_fixed_sums_of_opencode_are_those_of_the_package_and_of_the_contract() {
    let wurzel = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    for s in [OPENCODE_SHA256, OPENCODE_WINDOWS_SHA256] {
        assert!(sha_form_gut(s), "{s}");
    }
    assert_ne!(OPENCODE_SHA256, OPENCODE_WINDOWS_SHA256);
    let pfad = wurzel.join("paket/ubuntu-26.04-x64/postinst");
    let text = std::fs::read_to_string(&pfad).unwrap_or_else(|e| panic!("{}: {e}", pfad.display()));
    for name in ["LK_OPENCODE_SHA256", "LK_OPENCODE_BASELINE_SHA256"] {
        let zeile = format!("{name}={OPENCODE_SHA256}");
        assert_eq!(text.lines().filter(|z| *z == zeile).count(), 1, "{name}");
    }
    let pfad = wurzel.join("spec/start/README.md");
    let text = std::fs::read_to_string(&pfad).unwrap_or_else(|e| panic!("{}: {e}", pfad.display()));
    for s in [OPENCODE_SHA256, OPENCODE_WINDOWS_SHA256] {
        assert!(text.contains(&format!("`{s}`")), "{s}");
    }
    assert_eq!(Gate::installation().opencode_soll(), OPENCODE_SHA256);
    assert_eq!(probe().opencode_soll(), OPENCODE_SHA256);
    let eigen = Gate {
        opencode_sha256: Some("1".repeat(64)),
        ..probe()
    };
    assert_eq!(eigen.opencode_soll(), "1".repeat(64));
}

/// The preloader stands next to the shell of `pi`.
#[test]
fn the_preloader_of_pi_stands_next_to_its_shell() {
    let g = Gate::installation();
    assert_eq!(
        g.pi_vorlader(),
        Path::new("/usr/lib/werkbank/gate/pi/wb-gate-vorlader.cjs")
    );
}

/// The template of the policy of copilot in this crate is the file of the Linux package byte for byte.
#[test]
fn the_template_of_the_copilot_policy_is_the_file_of_the_package() {
    let pfad = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("paket")
        .join("ubuntu-26.04-x64")
        .join("copilot-policy-wb-gate.json");
    let datei =
        std::fs::read_to_string(&pfad).unwrap_or_else(|e| panic!("{}: {e}", pfad.display()));
    assert_eq!(COPILOT_POLICY_VORLAGE, datei);
}

/// Contract 1, "Meldekanal des Gate", point 3: the template with `, "--melden", "/run/brain/gate.sock"` after the last
/// member of each `args`, and nothing else changed.
#[test]
fn the_policy_with_the_channel_is_the_template_with_the_three_insertions() {
    let einfuegung = ", \"--melden\", \"/run/brain/gate.sock\"";
    let mut erwartet = COPILOT_POLICY_VORLAGE.to_owned();
    for ereignis in ["start", "vor", "nach"] {
        let alt = format!("\"--ereignis\", \"{ereignis}\"]");
        assert_eq!(erwartet.matches(&alt).count(), 1, "{ereignis}");
        erwartet = erwartet.replace(
            &alt,
            &format!("\"--ereignis\", \"{ereignis}\"{einfuegung}]"),
        );
    }
    let text = copilot_policy_mit_kanal();
    assert_eq!(text, erwartet);
    assert_eq!(text.matches(einfuegung).count(), 3);
    assert_eq!(
        text.len(),
        COPILOT_POLICY_VORLAGE.len() + 3 * einfuegung.len()
    );
    // the same text with the three insertions taken out again is the template
    assert_eq!(text.replace(einfuegung, ""), COPILOT_POLICY_VORLAGE);
}

/// Contract `gate`, section 10, "Block `env`": the policy with the report channel keeps the own block `env` of each hook
/// (`BASH_ENV`, `ENV`, `LD_PRELOAD`, `LD_LIBRARY_PATH`, `LD_AUDIT` empty, `PATH` `/usr/bin:/bin`), and the insertion lands
/// in `args`, not in `env`.
#[test]
fn the_policy_with_the_channel_keeps_the_env_block_of_each_hook() {
    let text = copilot_policy_mit_kanal();
    let wert: serde_json::Value =
        serde_json::from_str(&text).expect("the policy with the channel is JSON");
    for ereignis in ["sessionStart", "preToolUse", "postToolUse"] {
        let hook = &wert["hooks"][ereignis][0];
        let env = hook["env"].as_object().expect(ereignis);
        let mut namen: Vec<&str> = env.keys().map(String::as_str).collect();
        namen.sort_unstable();
        assert_eq!(
            namen,
            [
                "BASH_ENV",
                "ENV",
                "LD_AUDIT",
                "LD_LIBRARY_PATH",
                "LD_PRELOAD",
                "PATH"
            ],
            "{ereignis}"
        );
        for (name, inhalt) in env {
            let soll = if name == "PATH" { "/usr/bin:/bin" } else { "" };
            assert_eq!(inhalt.as_str(), Some(soll), "{ereignis} {name}");
        }
        assert_eq!(
            hook["exec"], "/usr/lib/werkbank/werkbank-gate",
            "{ereignis}"
        );
        let args = hook["args"].as_array().expect(ereignis);
        assert_eq!(
            args[args.len() - 2..],
            ["--melden", "/run/brain/gate.sock"],
            "{ereignis}"
        );
    }
}

/// The sha256 of the recall shell of `pi` is that of its source file and that of its line in both positive lists of the
/// package (`eigen:huellen/pi/wb-recall.js:<sha256>`); a changed shell without a new value fails here, not at a start.
#[test]
fn the_sha256_of_the_pi_recall_shell_is_that_of_its_file_and_of_the_lists() {
    let wurzel = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let quelle = wurzel.join("huellen").join("pi").join("wb-recall.js");
    let inhalt = std::fs::read(&quelle).unwrap_or_else(|e| panic!("{}: {e}", quelle.display()));
    assert_eq!(formate::kette::sha256_hex(&inhalt), PI_RECALL_SHA256);
    let eintrag = format!("eigen:huellen/pi/wb-recall.js:{PI_RECALL_SHA256}");
    for liste in ["ubuntu-26.04-x64", "windows-x64"] {
        let pfad = wurzel.join("paket").join(liste).join("lieferumfang.txt");
        let text =
            std::fs::read_to_string(&pfad).unwrap_or_else(|e| panic!("{}: {e}", pfad.display()));
        let zeilen: Vec<&str> = text
            .lines()
            .filter(|z| !z.starts_with('#') && z.contains("eigen:huellen/pi/wb-recall.js:"))
            .collect();
        assert_eq!(zeilen.len(), 1, "{liste}: {zeilen:?}");
        assert!(zeilen[0].ends_with(&eintrag), "{liste}: {}", zeilen[0]);
    }
}
